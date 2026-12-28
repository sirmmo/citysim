//! The blocks of a city: rectangles of homes and shops between its
//! streets, each handed to the block generator as one [`BlockSpec`].

use opencity_core::layer::LEVEL_MAX;
use opencity_core::{City, RoadKind, StructureCode};

use crate::roman::{BlockSpec, Side};

/// The longest side of a block, in tiles; bigger stretches of homes are
/// cut into several blocks.
pub const MAX_SIDE: u32 = 6;

/// A block and where it lies.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Its north-west tile.
    pub origin: (u32, u32),
    pub spec: BlockSpec,
}

impl Block {
    pub fn contains(&self, w: u32, l: u32) -> bool {
        w >= self.origin.0 && l >= self.origin.1 && w < self.origin.0 + self.spec.tiles.0 && l < self.origin.1 + self.spec.tiles.1
    }
}

fn is_plot(city: &City, w: u32, l: u32) -> bool {
    matches!(city.layer.code_at(w, l), Some(StructureCode::Residential | StructureCode::Commercial))
}

/// A street people walk along: not a highway, not a railway.
fn is_street(city: &City, w: i64, l: i64) -> bool {
    if w < 0 || l < 0 {
        return false;
    }
    let (w, l) = (w as u32, l as u32);
    city.layer.code_at(w, l) == Some(StructureCode::Road)
        && city.layer.structure_at(w, l).is_some_and(|s| !matches!(s.road, RoadKind::Highway | RoadKind::Rail))
}

/// Cuts the city's residential and commercial plots into blocks, the
/// biggest rectangle first from the north-west. The same city gives the
/// same blocks, and each block's seed comes from `seed` (the city's own,
/// `CityMeta::seed`) and its place.
pub fn find_blocks(city: &City, seed: u64) -> Vec<Block> {
    let (width, length) = (city.width(), city.length());
    let mut taken = vec![false; (width * length) as usize];
    let at = |w: u32, l: u32| (l * width + w) as usize;
    let mut blocks = Vec::new();
    for l in 0..length {
        for w in 0..width {
            if taken[at(w, l)] || !is_plot(city, w, l) {
                continue;
            }
            let free = |taken: &[bool], w: u32, l: u32| w < width && l < length && !taken[at(w, l)] && is_plot(city, w, l);
            let mut bw = 1;
            while bw < MAX_SIDE && free(&taken, w + bw, l) {
                bw += 1;
            }
            let mut bl = 1;
            while bl < MAX_SIDE && (0..bw).all(|i| free(&taken, w + i, l + bl)) {
                bl += 1;
            }
            let (mut shops, mut level) = (0u32, 0u32);
            for dl in 0..bl {
                for dw in 0..bw {
                    taken[at(w + dw, l + dl)] = true;
                    shops += (city.layer.code_at(w + dw, l + dl) == Some(StructureCode::Commercial)) as u32;
                    level += city.layer.structure_at(w + dw, l + dl).map_or(0, |s| s.level as u32);
                }
            }
            // A side is on a street when at least half the tiles along it are.
            let (w0, l0, w1, l1) = (w as i64, l as i64, (w + bw) as i64, (l + bl) as i64);
            let mut street = [false; 4];
            for side in Side::ALL {
                let tiles: Vec<(i64, i64)> = match side {
                    Side::North => (w0..w1).map(|x| (x, l0 - 1)).collect(),
                    Side::South => (w0..w1).map(|x| (x, l1)).collect(),
                    Side::West => (l0..l1).map(|z| (w0 - 1, z)).collect(),
                    Side::East => (l0..l1).map(|z| (w1, z)).collect(),
                };
                let roads = tiles.iter().filter(|t| is_street(city, t.0, t.1)).count();
                street[side.index()] = roads * 2 >= tiles.len();
            }
            let n = bw * bl;
            blocks.push(Block {
                origin: (w, l),
                spec: BlockSpec {
                    tiles: (bw, bl),
                    street,
                    commerce: shops as f32 / n as f32,
                    wealth: ((level * 4) / (n * (LEVEL_MAX as u32 + 1))).min(3) as u8,
                    seed: crate::mix(seed, ((w as u64) << 32) | l as u64),
                },
            });
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use opencity_core::{Footprints, Terrain, Tool};

    fn town() -> City {
        let mut c = City::new(Terrain::flat(40, 40), None, Footprints::builtin(), 3);
        c.research_all();
        opencity_core::scenario::roman_demo(&mut c);
        c
    }

    #[test]
    fn the_demo_town_is_cut_into_blocks_between_its_streets() {
        let c = town();
        let blocks = find_blocks(&c, 1);
        assert!(blocks.len() >= 6, "{} blocks", blocks.len());
        // Every plot is in exactly one block, and blocks hold only plots.
        for l in 0..c.length() {
            for w in 0..c.width() {
                let n = blocks.iter().filter(|b| b.contains(w, l)).count();
                assert_eq!(n, is_plot(&c, w, l) as usize, "tile {w},{l}");
            }
        }
        // The town's blocks are all between streets.
        assert!(blocks.iter().filter(|b| b.spec.street.iter().all(|s| *s)).count() >= 4);
        assert!(blocks.iter().all(|b| b.spec.street.iter().any(|s| *s)));
        assert!(blocks.iter().any(|b| b.spec.commerce > 0.5) && blocks.iter().any(|b| b.spec.commerce < 0.5));
        assert_eq!(blocks, find_blocks(&c, 1));
        assert_ne!(blocks[0].spec.seed, find_blocks(&c, 2)[0].spec.seed);
        // The city keeps the seed it was made with, for its blocks.
        assert_eq!(c.meta.seed, Some(3));
    }

    /// Prints what the demo town is made of, by level of detail:
    /// `cargo test -p opencity-kit -- --ignored --nocapture figures`.
    #[test]
    #[ignore = "prints figures"]
    fn figures_of_the_demo_town() {
        use crate::modules::{self, Class};
        use crate::roman::{generate, lod_for, stand_in, LEVELS};
        let plans: Vec<_> = find_blocks(&town(), 0).iter().map(|b| generate(&b.spec)).collect();
        for level in 0..LEVELS as u8 {
            let mut by_class: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
            let mut by_module: std::collections::BTreeMap<&str, (usize, usize)> = Default::default();
            for p in plans.iter().flat_map(|p| &p.pieces) {
                let m = modules::get(stand_in(p.module, level));
                let Some(lod) = lod_for(m.class, m.lods(), level) else { continue };
                let class = format!("{:?}", if m.class == Class::Floor { Class::Wall } else { m.class });
                for e in [by_class.entry(class).or_default(), by_module.entry(m.name).or_default()] {
                    e.0 += 1;
                    e.1 += m.tris[lod] as usize;
                }
            }
            let total: usize = by_class.values().map(|v| v.1).sum();
            let mut top: Vec<_> = by_module.into_iter().collect();
            top.sort_by_key(|(_, v)| std::cmp::Reverse(v.1));
            println!("level {level}: {total} triangles; by class (pieces, triangles) {by_class:?}");
            println!("  most: {:?}", &top[..top.len().min(8)]);
        }
    }

    #[test]
    fn big_zones_are_cut_and_lone_plots_are_blocks_too() {
        let mut c = City::new(Terrain::flat(40, 40), None, Footprints::builtin(), 3);
        c.apply_tool(Tool::ZoneResidential, (2, 2), (14, 9)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (30, 30), (30, 30)).unwrap();
        let blocks = find_blocks(&c, 0);
        assert!(blocks.iter().all(|b| b.spec.tiles.0 <= MAX_SIDE && b.spec.tiles.1 <= MAX_SIDE));
        assert_eq!(blocks.iter().map(|b| b.spec.tiles.0 * b.spec.tiles.1).sum::<u32>(), 13 * 8 + 1);
        let lone = blocks.iter().find(|b| b.origin == (30, 30)).unwrap();
        assert_eq!((lone.spec.tiles, lone.spec.street, lone.spec.commerce), ((1, 1), [false; 4], 1.0));
    }
}
