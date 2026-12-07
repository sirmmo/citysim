//! Road art: the textures streets are drawn with, painted procedurally for
//! every kind of road in every skin's style (no image files, nothing taken
//! from other games).
//!
//! Two textures per style:
//!
//! * a **ribbon** texture for the stretches between junctions: `u` runs
//!   across the road (footway, kerb, carriageway, kerb, footway) and `v`
//!   along it, repeating every [`RIBBON_TILES`] tiles so manholes, patches
//!   and stepping stones do not line up tile after tile;
//! * an **atlas of junction cells**, one per set of connections (16) and
//!   per kind of junction control (give way or stop lines and zebras):
//!   dead ends with turning heads, bends, T-junctions and crossroads, with
//!   rounded kerbs at the corners.
//!
//! Distances are in tiles; a tile is about 10 m, so a street is a 6.5 m
//! carriageway between two 1.7 m footways.

use opencity_assets::{RoadLook, Sidewalk, Surface};
use opencity_core::{Direction, RoadKind};

/// Tiles of road the ribbon texture covers before it repeats.
pub const RIBBON_TILES: u32 = 4;
/// Columns and rows of the junction atlas: 16 masks by 2 variants.
pub const ATLAS_COLS: u32 = 8;
pub const ATLAS_ROWS: u32 = 4;

/// Everything that changes how a kind of road looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Style {
    pub kind: RoadKind,
    pub surface: Surface,
    pub sidewalk: Sidewalk,
    pub markings: bool,
    pub stepping_stones: bool,
    pub gutter: bool,
}

/// Cross-section of a road: half widths from the centre line, in tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    /// Half the drawn width: the ribbon texture spans `-half..half`.
    pub half: f32,
    /// Half the width of the carriageway.
    pub carriage: f32,
    /// Width of the kerb between the carriageway and the footway (0: none).
    pub kerb: f32,
    /// Radius of the rounded kerbs at junction corners.
    pub fillet: f32,
}

impl Profile {
    /// Width of each footway (or verge).
    pub fn footway(&self) -> f32 {
        (self.half - self.carriage - self.kerb).max(0.0)
    }
}

impl Style {
    /// The style of a kind of road under a skin's road look.
    pub fn of(kind: RoadKind, look: &RoadLook) -> Self {
        let surface = match kind {
            RoadKind::Highway | RoadKind::Rail => Surface::Asphalt,
            _ => look.surface(kind.id()),
        };
        let sidewalk = match kind {
            RoadKind::Street | RoadKind::Tram | RoadKind::PavedStreet if surface != Surface::Earth => look.sidewalk,
            _ => Sidewalk::None,
        };
        Self {
            kind,
            surface,
            sidewalk,
            markings: kind == RoadKind::Highway || (look.markings && surface == Surface::Asphalt && kind != RoadKind::Rail),
            stepping_stones: look.stepping_stones && surface == Surface::Basalt,
            gutter: look.gutter && matches!(surface, Surface::Cobbles | Surface::Setts) && sidewalk == Sidewalk::None,
        }
    }

    pub fn profile(&self) -> Profile {
        match self.kind {
            RoadKind::Rail => return Profile { half: 0.32, carriage: 0.32, kerb: 0.0, fillet: 0.1 },
            RoadKind::Highway => return Profile { half: 0.65, carriage: 0.65, kerb: 0.0, fillet: 0.12 },
            _ => {}
        }
        if self.surface == Surface::Earth {
            // A track with grassy, ragged verges.
            return Profile { half: 0.36, carriage: 0.27, kerb: 0.0, fillet: 0.1 };
        }
        let (kerb, footway) = match self.sidewalk {
            Sidewalk::None => (0.0, 0.0),
            Sidewalk::Concrete if self.kind == RoadKind::Tram => (0.018, 0.13),
            Sidewalk::Concrete => (0.018, 0.16),
            Sidewalk::Flagstones => (0.02, 0.15),
            Sidewalk::Crepido => (0.028, 0.16),
        };
        Profile { half: 0.5, carriage: 0.5 - kerb - footway, kerb, fillet: if footway > 0.0 { 0.05 } else { 0.0 } }
    }

    /// Side of a junction cell in tiles: the road's width, at least a tile
    /// (so its arms reach the tile's edges).
    pub fn cell_span(&self) -> f32 {
        (self.profile().half * 2.0).max(1.0)
    }

    /// Lamps, trees and kerbside furniture make sense on it.
    pub fn has_footway(&self) -> bool {
        self.profile().footway() > 0.0 && self.surface != Surface::Earth
    }
}

/// An RGBA image.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

// ---------------------------------------------------------------- noise --

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// Deterministic noise in 0..1 per lattice point.
fn rnd(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xffff) as f32 / 65535.0
}

/// Lattice index along `y`, wrapped when the texture repeats every `wrap` tiles.
fn wrap_index(j: i32, cells_per_tile: f32, wrap: Option<f32>) -> i32 {
    match wrap {
        Some(w) => j.rem_euclid(((w * cells_per_tile).round() as i32).max(1)),
        None => j,
    }
}

/// Smooth value noise in 0..1, `freq` lattice cells per tile.
fn vnoise(x: f32, y: f32, freq: f32, wrap: Option<f32>, seed: u32) -> f32 {
    let (fx, fy) = (x * freq, y * freq);
    let (ix, iy) = (fx.floor(), fy.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (s(fx - ix), s(fy - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    let at = |a: i32, b: i32| rnd(ix + a, wrap_index(iy + b, freq, wrap), seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// A few octaves of value noise, 0..1.
fn fbm(x: f32, y: f32, base: f32, wrap: Option<f32>, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = base;
    for k in 0..3 {
        sum += vnoise(x, y, freq, wrap, seed + k) * amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / 0.875
}

/// Nearest features of a jittered grid of `size` tiles: distance to the
/// nearest and second nearest, the nearest's id and its offset to the point.
struct Voronoi {
    d1: f32,
    d2: f32,
    id: u32,
    off: [f32; 2],
}

fn voronoi(x: f32, y: f32, size: f32, jitter: f32, wrap: Option<f32>, seed: u32) -> Voronoi {
    let (gx, gy) = ((x / size).floor() as i32, (y / size).floor() as i32);
    let mut best = Voronoi { d1: f32::MAX, d2: f32::MAX, id: 0, off: [0.0; 2] };
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (gx + i, gy + j);
            let wy = wrap_index(cy, 1.0 / size, wrap);
            let fx = (cx as f32 + 0.5 + (rnd(cx, wy, seed) - 0.5) * jitter) * size;
            let fy = (cy as f32 + 0.5 + (rnd(cx, wy, seed + 1) - 0.5) * jitter) * size;
            let (dx, dy) = (x - fx, y - fy);
            let d = (dx * dx + dy * dy).sqrt();
            if d < best.d1 {
                best.d2 = best.d1;
                best = Voronoi { d1: d, d2: best.d2, id: hash(cx, wy, seed + 2), off: [dx, dy] };
            } else if d < best.d2 {
                best.d2 = d;
            }
        }
    }
    best
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn scale(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn grey(k: f32) -> [f32; 3] {
    [k, k, k]
}

const PAINT: [f32; 3] = [0.88, 0.88, 0.84];
const STEEL: [f32; 3] = [0.66, 0.66, 0.70];

// -------------------------------------------------------------- painter --

/// Paints one style: materials (`base`), then what lies on them.
struct Painter {
    style: Style,
    p: Profile,
    /// Texture repeat along `y`, for seamless ribbons.
    wrap: Option<f32>,
}

impl Painter {
    fn new(style: Style, wrap: Option<f32>) -> Self {
        Self { style, p: style.profile(), wrap }
    }

    /// The colour at `(x, y)` (tiles; `x` across a ribbon) whose distance
    /// outside the carriageway is `e` (negative inside it).
    fn base(&self, x: f32, y: f32, e: f32) -> [f32; 4] {
        let p = &self.p;
        if self.style.kind == RoadKind::Rail {
            return if e <= 0.0 { self.ballast(x, y, e) } else { [0.0; 4] };
        }
        if self.style.surface == Surface::Earth || (self.style.kind == RoadKind::Highway && e > 0.0) {
            // Ragged verges: the boundary wanders, and grass thins out.
            let ragged = e + (vnoise(x, y, 18.0, self.wrap, 41) - 0.5) * 0.05;
            if ragged <= 0.0 {
                return self.carriage(x, y, e).map_or([0.0; 4], |c| [c[0], c[1], c[2], 1.0]);
            }
            let grass = mix([0.36, 0.42, 0.22], [0.47, 0.47, 0.27], vnoise(x, y, 30.0, self.wrap, 42));
            let alpha = if ragged < p.footway() * 0.7 * vnoise(x, y, 9.0, self.wrap, 43) + 0.012 { 1.0 } else { 0.0 };
            return [grass[0], grass[1], grass[2], alpha];
        }
        let c = if e <= 0.0 {
            match self.carriage(x, y, e) {
                Some(c) => c,
                None => return [0.0; 4],
            }
        } else if e < p.kerb {
            self.kerb(x, y, e)
        } else if e < p.kerb + p.footway() {
            self.footway(x, y, e - p.kerb)
        } else {
            return [0.0; 4];
        };
        [c[0], c[1], c[2], 1.0]
    }

    fn grain(&self, x: f32, y: f32) -> f32 {
        // Per texel, at the ribbon's resolution or finer.
        rnd((x * 512.0) as i32, wrap_index((y * 512.0) as i32, 512.0, self.wrap), 5) - 0.5
    }

    fn carriage(&self, x: f32, y: f32, e: f32) -> Option<[f32; 3]> {
        let w = self.wrap;
        let g = self.grain(x, y);
        let mut c = match self.style.surface {
            Surface::Asphalt => {
                let k = 0.33 + (fbm(x, y, 3.0, w, 11) - 0.5) * 0.07 + g * 0.05;
                let mut c = [k * 0.98, k, k * 1.04];
                // Aggregate glinting in the binder.
                if rnd((x * 700.0) as i32, wrap_index((y * 700.0) as i32, 700.0, w), 6) > 0.965 {
                    c = scale(c, 1.25);
                }
                // Repairs: patches of darker, newer asphalt.
                let v = voronoi(x, y, 0.25, 0.9, w, 12);
                if v.id % 13 == 0 && v.d2 - v.d1 > 0.03 {
                    c = scale(c, 0.9);
                }
                // Cracks.
                let n = vnoise(x, y, 7.0, w, 13);
                if (n - 0.5).abs() < 0.005 && fbm(x, y, 2.0, w, 14) > 0.55 {
                    c = scale(c, 0.62);
                }
                c
            }
            Surface::Basalt => {
                // Polygonal slabs of dark lava stone, worn smooth.
                let v = voronoi(x, y, 0.08, 0.95, w, 21);
                let edge = v.d2 - v.d1;
                if edge < 0.0055 {
                    [0.25, 0.24, 0.21]
                } else {
                    let k = 0.31 + (v.id % 97) as f32 / 97.0 * 0.1 + g * 0.035 + (fbm(x, y, 6.0, w, 22) - 0.5) * 0.05;
                    let polish = (1.0 - v.d1 / 0.06).clamp(0.0, 1.0) * 0.035;
                    let bevel = if edge < 0.012 { 0.88 } else { 1.0 };
                    scale([k * 0.97 + polish, k + polish, k * 1.02 + polish], bevel)
                }
            }
            Surface::Cobbles => {
                let v = voronoi(x, y, 0.036, 0.8, w, 31);
                if v.d2 - v.d1 < 0.0045 {
                    [0.34, 0.30, 0.24]
                } else {
                    let tone = (v.id % 89) as f32 / 89.0;
                    let stone = mix([0.50, 0.48, 0.45], [0.58, 0.52, 0.44], tone);
                    // Domed: lit from the north-west, shaded away from it.
                    let r = (v.d1 / 0.022).min(1.0);
                    let lit = 1.0 - 0.25 * r * r - (v.off[0] + v.off[1]) / 0.036 * 0.18;
                    scale(stone, lit + g * 0.08)
                }
            }
            Surface::Setts => {
                // Squared granite in courses across the street.
                let course = 0.04;
                let row = (y / course).floor();
                let rowi = wrap_index(row as i32, 1.0 / course, w);
                let len = 0.07;
                let shift = if rowi % 2 == 0 { 0.0 } else { len * 0.5 } + rnd(rowi, 0, 32) * 0.02;
                let col = ((x + shift) / len).floor();
                let (fu, fv) = (((x + shift) / len).fract(), (y / course).fract());
                if fu < 0.08 || fv < 0.14 {
                    [0.30, 0.29, 0.28]
                } else {
                    let k = 0.45 + rnd(col as i32, rowi, 33) * 0.1 + g * 0.05;
                    let bevel = if fu > 0.9 || fv > 0.86 { 0.88 } else { 1.0 };
                    scale([k, k * 0.98, k * 0.97], bevel)
                }
            }
            Surface::Earth => {
                let k = (fbm(x, y, 5.0, w, 51) - 0.5) * 0.1 + g * 0.06;
                let mut c = [0.55 + k, 0.44 + k, 0.31 + k * 0.8];
                if rnd((x * 300.0) as i32, wrap_index((y * 300.0) as i32, 300.0, w), 52) > 0.97 {
                    c = scale(c, 1.18); // pebbles
                }
                // Grass creeping in towards the verges.
                let edge = (e + 0.06).max(0.0) / 0.06;
                mix(c, [0.40, 0.44, 0.24], (edge * vnoise(x, y, 20.0, w, 53)).min(1.0) * 0.8)
            }
        };
        // The shadow of a raised kerb on the gutter.
        if self.p.kerb > 0.0 && e > -0.012 {
            c = scale(c, 0.8);
        }
        Some(c)
    }

    fn kerb(&self, x: f32, y: f32, e: f32) -> [f32; 3] {
        let g = self.grain(x, y) * 0.05;
        let crepido = self.style.sidewalk == Sidewalk::Crepido;
        let stone = if crepido { [0.72, 0.68, 0.58] } else { [0.70, 0.70, 0.68] };
        // The face towards the road catches less light than the top.
        let face = e < self.p.kerb * 0.35;
        let joint = (y / if crepido { 0.12 } else { 0.1 }).fract() < 0.05;
        scale(
            stone,
            if face {
                0.62
            } else if joint {
                0.8
            } else {
                1.0 + g
            },
        )
    }

    /// `d` is the distance from the kerb.
    fn footway(&self, x: f32, y: f32, d: f32) -> [f32; 3] {
        let w = self.wrap;
        let g = self.grain(x, y) * 0.05;
        match self.style.sidewalk {
            Sidewalk::Concrete | Sidewalk::None => {
                let s = 0.08;
                let (fu, fv) = ((x / s).rem_euclid(1.0), (y / s).rem_euclid(1.0));
                if fu < 0.06 || fv < 0.06 {
                    [0.50, 0.49, 0.47]
                } else {
                    let k = 0.64 + rnd((x / s).floor() as i32, wrap_index((y / s).floor() as i32, 1.0 / s, w), 61) * 0.05 + g;
                    // A strip of darker paving along the plots.
                    let k = if d > self.p.footway() - 0.025 { k * 0.9 } else { k };
                    [k, k * 0.99, k * 0.96]
                }
            }
            Sidewalk::Flagstones => {
                let row = (y / 0.1).floor();
                let rowi = wrap_index(row as i32, 10.0, w);
                let len = 0.07 + rnd(rowi, 1, 62) * 0.06;
                let col = ((x + rnd(rowi, 2, 62) * 0.1) / len).floor();
                let (fu, fv) = (((x + rnd(rowi, 2, 62) * 0.1) / len).rem_euclid(1.0), (y / 0.1).rem_euclid(1.0));
                if fu < 0.06 || fv < 0.05 {
                    [0.36, 0.34, 0.31]
                } else {
                    let k = 0.56 + rnd(col as i32, rowi, 63) * 0.09 + g;
                    [k * 1.02, k * 0.98, k * 0.9]
                }
            }
            Sidewalk::Crepido => {
                let (bw, bh) = (0.11, 0.125);
                let row = (y / bh).floor();
                let rowi = wrap_index(row as i32, 1.0 / bh, w);
                let shift = if rowi % 2 == 0 { 0.0 } else { bw * 0.5 };
                let (fu, fv) = (((x + shift) / bw).rem_euclid(1.0), (y / bh).rem_euclid(1.0));
                if fu < 0.05 || fv < 0.04 {
                    [0.42, 0.39, 0.33]
                } else {
                    let k = 0.70 + rnd(((x + shift) / bw).floor() as i32, rowi, 64) * 0.08 + g + (fbm(x, y, 8.0, w, 65) - 0.5) * 0.06;
                    [k, k * 0.95, k * 0.82]
                }
            }
        }
    }

    fn ballast(&self, x: f32, y: f32, e: f32) -> [f32; 4] {
        let v = voronoi(x, y, 0.016, 0.9, self.wrap, 71);
        let k = 0.44 + (v.id % 53) as f32 / 53.0 * 0.14 - (v.d1 / 0.012).min(1.0) * 0.08;
        // The shoulders slope away: darker towards the edge.
        let k = k * (1.0 - ((e + 0.06).max(0.0) / 0.06) * 0.25);
        [k * 1.02, k, k * 0.96, 1.0]
    }

    // ----------------------------------------------------------- things --

    /// A raised stone (Roman stepping stone) at `c`, radii `r`: its colour
    /// or its shadow, if `(x, y)` is on either.
    fn stone(x: f32, y: f32, c: [f32; 2], r: [f32; 2], under: [f32; 3]) -> Option<[f32; 3]> {
        let q = |ox: f32, oy: f32| ((x - c[0] - ox) / r[0]).powi(2) + ((y - c[1] - oy) / r[1]).powi(2);
        let top = q(0.0, 0.0);
        if top <= 1.0 {
            let k = 0.66 - top * 0.12 + (rnd((x * 400.0) as i32, (y * 400.0) as i32, 81) - 0.5) * 0.05;
            return Some([k, k * 0.97, k * 0.9]);
        }
        (q(0.012, 0.014) <= 1.0).then(|| scale(under, 0.55))
    }

    /// Two rails of a track centred on `t` (lateral), seen from above.
    fn rails(t: f32, gauge: f32) -> Option<[f32; 3]> {
        let d = (t.abs() - gauge * 0.5).abs();
        if d < 0.006 {
            Some(STEEL)
        } else if d < 0.011 {
            Some(grey(0.16)) // the groove (or the rail's shadow)
        } else {
            None
        }
    }
}

// --------------------------------------------------------------- ribbon --

/// The ribbon texture of a style, `px` texels per tile across and along.
pub fn ribbon(style: Style, px: u32) -> Image {
    let p = style.profile();
    let painter = Painter::new(style, Some(RIBBON_TILES as f32));
    let (w, h) = (px, px * RIBBON_TILES);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for j in 0..h {
        for i in 0..w {
            let x = ((i as f32 + 0.5) / w as f32 * 2.0 - 1.0) * p.half;
            let y = (j as f32 + 0.5) / px as f32;
            let c = ribbon_texel(&painter, x, y);
            rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    Image { width: w, height: h, rgba }
}

fn ribbon_texel(painter: &Painter, x: f32, y: f32) -> [f32; 4] {
    let (s, p) = (&painter.style, &painter.p);
    let e = x.abs() - p.carriage;
    let mut c = painter.base(x, y, e);
    if c[3] == 0.0 {
        return c;
    }
    let mut rgb = [c[0], c[1], c[2]];
    let on = e <= 0.0;
    if s.gutter && on && x.abs() < 0.035 {
        rgb = scale(rgb, 0.78);
    }
    match s.kind {
        RoadKind::Rail => {
            let sleeper = x.abs() < 0.16 && (y * 8.0).fract() < 0.36;
            if sleeper {
                let k = 0.34 + painter.grain(x, y) * 0.06;
                rgb = [k, k * 0.76, k * 0.52];
            }
            if let Some(r) = Painter::rails(x, 0.137) {
                rgb = if sleeper && r != STEEL { scale(rgb, 0.7) } else { r };
            }
        }
        RoadKind::Highway if on => {
            let ax = x.abs();
            let solid = |a: f32, b: f32| (a..b).contains(&ax);
            if ax < 0.03 {
                rgb = grey(0.58 + painter.grain(x, y) * 0.05); // the median strip
            } else if solid(0.045, 0.058) || solid(p.carriage - 0.075, p.carriage - 0.06) || ((ax - 0.32).abs() < 0.007 && y.fract() < 0.3) {
                // Edge lines, and the dashes between the lanes.
                rgb = PAINT;
            } else if ax > p.carriage - 0.06 {
                rgb = scale(rgb, 1.12); // the hard shoulder
            }
            // Darker where the wheels run.
            if ((ax - 0.18).abs() < 0.03 || (ax - 0.46).abs() < 0.03) && ax < p.carriage - 0.08 {
                rgb = scale(rgb, 0.95);
            }
        }
        _ if on => {
            let lane = (x.abs() - p.carriage * 0.5).abs();
            if s.surface == Surface::Asphalt {
                // Oil down the middle of each lane.
                if lane < 0.035 && s.kind != RoadKind::Tram {
                    rgb = scale(rgb, 0.93);
                }
                // A manhole and a drain grating every few tiles.
                let manhole = ((x - 0.12).powi(2) + (y - 1.3).powi(2)).sqrt();
                if manhole < 0.03 {
                    rgb = if manhole > 0.024 || ((x * 60.0).fract() < 0.3) { grey(0.22) } else { grey(0.3) };
                }
                if (x + p.carriage - 0.022).abs() < 0.012 && (y - 2.55).abs() < 0.03 {
                    rgb = if (y * 120.0).fract() < 0.5 { grey(0.12) } else { grey(0.35) };
                }
            }
            if s.kind == RoadKind::Tram {
                // A track down each lane, its bed paler than the asphalt.
                let t = x.abs() - p.carriage * 0.5;
                if t.abs() < 0.085 {
                    rgb = scale(rgb, 1.12);
                }
                if let Some(r) = Painter::rails(t, 0.137) {
                    rgb = r;
                }
            } else if s.markings && x.abs() < 0.008 && (y * 2.0).fract() < 0.5 {
                rgb = mix(rgb, PAINT, 0.75 + vnoise(x, y, 40.0, painter.wrap, 91) * 0.25);
            }
            if s.stepping_stones && p.carriage > 0.2 {
                for sx in [-0.15, 0.0, 0.15] {
                    if let Some(st) = Painter::stone(x, y, [sx, 2.0], [0.048, 0.034], rgb) {
                        rgb = st;
                    }
                }
            }
            // Roman wheel ruts, worn into the slabs.
            if s.surface == Surface::Basalt && (x.abs() - 0.11).abs() < 0.012 {
                rgb = scale(rgb, 0.9);
            }
        }
        _ => {}
    }
    c[0] = rgb[0];
    c[1] = rgb[1];
    c[2] = rgb[2];
    c
}

// ---------------------------------------------------------------- cells --

/// Which junction cell variant: give way on the stem of a T, or stop lines
/// and zebra crossings on every arm (crossroads, busy junctions).
pub fn variant(all_arms: bool) -> u32 {
    all_arms as u32
}

/// Index of the cell for a connection mask and variant.
pub fn cell_index(mask: u8, variant: u32) -> u32 {
    (mask as u32 & 15) + 16 * variant.min(1)
}

/// The atlas UV of a point of a cell (`f` from 0 to 1 across the cell,
/// x east, y south), for an atlas of `px`-texel cells.
pub fn cell_uv(index: u32, f: [f32; 2], px: u32) -> [f32; 2] {
    let g = gutter(px) as f32;
    let (col, row) = ((index % ATLAS_COLS) as f32, (index / ATLAS_COLS) as f32);
    let inner = px as f32 - 2.0 * g;
    let (aw, ah) = ((ATLAS_COLS * px) as f32, (ATLAS_ROWS * px) as f32);
    [(col * px as f32 + g + f[0] * inner) / aw, (row * px as f32 + g + f[1] * inner) / ah]
}

/// Texels repeated around each cell so mipmaps do not bleed between cells.
fn gutter(px: u32) -> u32 {
    (px / 16).max(1)
}

/// Distance outside the carriageway of a junction (negative inside) at
/// `(x, z)` from the tile centre, for connections `mask`.
pub fn junction_distance(x: f32, z: f32, mask: u8, p: &Profile) -> f32 {
    let c = p.carriage;
    let connected = |d: Direction| mask & d.mask() != 0;
    let degree = mask.count_ones();
    if degree <= 1 {
        // A dead end (or a lone tile): a turning head, and the arm.
        let head = if p.footway() > 0.0 { (c + 0.07).min(p.half - p.kerb - 0.06) } else { c };
        let mut e = (x * x + z * z).sqrt() - head;
        for d in Direction::ALL.into_iter().filter(|d| connected(*d)) {
            let (dx, dz) = d.delta();
            let (a, t) = (x * dx as f32 + z * dz as f32, (x * dz as f32 - z * dx as f32).abs());
            // A box from the centre to past the edge.
            let qa = (a - 0.4).abs() - 0.4;
            let qt = t - c;
            let outside = (qa.max(0.0).powi(2) + qt.max(0.0).powi(2)).sqrt();
            e = e.min(outside + qa.max(qt).min(0.0));
        }
        return e;
    }
    let (ax, az) = (x.abs(), z.abs());
    let east_west = if x >= 0.0 { Direction::East } else { Direction::West };
    let north_south = if z >= 0.0 { Direction::South } else { Direction::North };
    let (cx, cz) = (connected(east_west), connected(north_south));
    if ax <= c && az <= c {
        return -(c - ax).min(c - az);
    }
    if az <= c {
        return if cx { -(c - az) } else { ax - c };
    }
    if ax <= c {
        return if cz { -(c - ax) } else { az - c };
    }
    let (dx, dz) = (ax - c, az - c);
    let r = p.fillet;
    match (cx, cz) {
        (true, true) if dx < r && dz < r => r - ((r - dx).powi(2) + (r - dz).powi(2)).sqrt(),
        (true, true) => dx.min(dz),
        (true, false) => dz,
        (false, true) => dx,
        (false, false) => (dx * dx + dz * dz).sqrt(),
    }
}

/// The atlas of junction cells of a style, `px` texels per cell side.
pub fn atlas(style: Style, px: u32) -> Image {
    let painter = Painter::new(style, None);
    let (w, h) = (ATLAS_COLS * px, ATLAS_ROWS * px);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let g = gutter(px);
    let inner = px - 2 * g;
    let span = style.cell_span();
    for index in 0..ATLAS_COLS * ATLAS_ROWS {
        let (mask, var) = ((index % 16) as u8, index / 16);
        let (ox, oy) = ((index % ATLAS_COLS) * px, (index / ATLAS_COLS) * px);
        for j in 0..px {
            for i in 0..px {
                // Gutter texels repeat the cell's edge.
                let (ci, cj) = (i.clamp(g, g + inner - 1) - g, j.clamp(g, g + inner - 1) - g);
                let x = ((ci as f32 + 0.5) / inner as f32 - 0.5) * span;
                let z = ((cj as f32 + 0.5) / inner as f32 - 0.5) * span;
                let c = cell_texel(&painter, mask, var, x, z);
                let at = (((oy + j) * w + ox + i) * 4) as usize;
                for (k, v) in c.iter().enumerate() {
                    rgba[at + k] = (v.clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
        }
    }
    Image { width: w, height: h, rgba }
}

/// The cell that holds the bus stop marking instead of a junction (a
/// straight north-south stretch is never a junction): a yellow box on the
/// east lane with BUS in it, transparent elsewhere, laid over the street
/// beside a bus stop.
pub const BUS_BAY: u32 = 16 + 5;

fn bus_bay(p: &Profile, x: f32, z: f32) -> [f32; 4] {
    const YELLOW: [f32; 4] = [0.93, 0.76, 0.16, 1.0];
    let (x0, x1, z0, z1) = (p.carriage - 0.135, p.carriage - 0.02, -0.4, 0.4);
    if !(x0..=x1).contains(&x) || !(z0..=z1).contains(&z) {
        return [0.0; 4];
    }
    let edge = (x - x0).min(x1 - x).min(z - z0).min(z1 - z);
    if edge < 0.012 && ((z * 12.0).rem_euclid(1.0) < 0.6 || x - x0 > 0.01 && x1 - x > 0.01) {
        return YELLOW;
    }
    // BUS, read by drivers heading north in that lane.
    const GLYPHS: [[&str; 5]; 3] = [["110", "101", "110", "101", "110"], ["101", "101", "101", "101", "111"], ["111", "100", "111", "001", "111"]];
    let px = 0.022;
    let left = (x0 + x1) * 0.5 - 1.5 * px;
    for (k, glyph) in GLYPHS.iter().enumerate() {
        let top = 0.2 - (k as f32 + 1.0) * 6.0 * px + px;
        let (gx, gy) = (((x - left) / px).floor(), ((z - top) / px).floor());
        if (0.0..3.0).contains(&gx) && (0.0..5.0).contains(&gy) && glyph[gy as usize].as_bytes()[gx as usize] == b'1' {
            return YELLOW;
        }
    }
    [0.0; 4]
}

fn cell_texel(painter: &Painter, mask: u8, var: u32, x: f32, z: f32) -> [f32; 4] {
    let (s, p) = (&painter.style, &painter.p);
    if cell_index(mask, var) == BUS_BAY {
        return if s.markings && s.kind != RoadKind::Highway { bus_bay(p, x, z) } else { [0.0; 4] };
    }
    let e = junction_distance(x, z, mask, p);
    // Streets fill their tile to the plots, whatever the shape: footways
    // round a turning head, paving round a lone tile.
    let e = if p.half >= 0.5 && x.abs() <= 0.5 && z.abs() <= 0.5 { e.min(p.footway() + p.kerb - 0.001) } else { e };
    // Each cell has its own stretch of noise, so patches and cracks do not
    // repeat from junction to junction.
    let mut c = painter.base(x + (mask as f32 + 16.0 * var as f32) * 2.0, z, e);
    if c[3] == 0.0 {
        return c;
    }
    let mut rgb = [c[0], c[1], c[2]];
    let degree = mask.count_ones();
    let arms: Vec<Direction> = Direction::ALL.into_iter().filter(|d| mask & d.mask() != 0).collect();
    // The stem of a T: the arm opposite the missing one.
    let stem = (degree == 3).then(|| Direction::ALL.into_iter().find(|d| mask & d.mask() == 0).map(Direction::opposite)).flatten();
    for &d in &arms {
        let (dx, dz) = d.delta();
        // Along the arm from the centre, and across it (positive on the
        // side of the traffic coming in, driving on the right).
        let a = x * dx as f32 + z * dz as f32;
        let t = x * dz as f32 - z * dx as f32;
        if a < 0.0 {
            continue;
        }
        // Sleepers along each arm of a railway junction.
        if s.kind == RoadKind::Rail && t.abs() < 0.16 && (a * 8.0).fract() < 0.36 && e <= 0.0 {
            rgb = [0.34, 0.34 * 0.76, 0.34 * 0.52];
        }
        let quiet_arm = var == 0 && degree == 3 && Some(d) != stem;
        if s.markings && s.kind != RoadKind::Highway && degree >= 3 && e <= 0.0 && !quiet_arm {
            let zebra = a > p.carriage + 0.015 && a < 0.455 && t.abs() < p.carriage - 0.025;
            if zebra && (t / 0.09).rem_euclid(1.0) < 0.5 {
                rgb = mix(rgb, PAINT, 0.9);
            }
            let line = a > 0.47 && a < 0.49 && t > 0.004 && t < p.carriage - 0.01;
            if line {
                if var == 0 && Some(d) == stem {
                    // Give way: a double dashed line.
                    if (t / 0.04).rem_euclid(1.0) < 0.55 && !(0.477..0.483).contains(&a) {
                        rgb = PAINT;
                    }
                } else {
                    rgb = PAINT;
                }
            }
        }
        if s.stepping_stones && degree >= 3 && p.carriage > 0.2 {
            for k in [-0.15, 0.0, 0.15] {
                if let Some(st) = Painter::stone(a, t, [0.43, k], [0.034, 0.048], rgb) {
                    rgb = st;
                }
            }
        }
        if s.gutter && t.abs() < 0.035 && e <= 0.0 {
            rgb = scale(rgb, 0.78);
        }
    }
    // Rails run on through the junction, over the sleepers (tram rails
    // are laid by the renderer, only towards tram streets).
    if s.kind == RoadKind::Rail && e <= 0.0 {
        for &d in &arms {
            let (dx, dz) = d.delta();
            let a = x * dx as f32 + z * dz as f32;
            let t = x * dz as f32 - z * dx as f32;
            let reach = if degree <= 1 { a > -0.02 } else { a > -p.carriage };
            if !reach {
                continue;
            }
            if let Some(r) = Painter::rails(t, 0.137) {
                rgb = r;
            }
        }
        // A buffer stop at the end of the line.
        if degree == 1 {
            let d = arms[0];
            let (dx, dz) = d.delta();
            let a = x * dx as f32 + z * dz as f32;
            let t = x * dz as f32 - z * dx as f32;
            if (-0.06..-0.02).contains(&a) && t.abs() < 0.1 {
                rgb = if (t / 0.04).rem_euclid(1.0) < 0.5 { [0.75, 0.15, 0.1] } else { grey(0.9) };
            }
        }
    }
    // Highway junctions keep their edge lines round the corners.
    if s.kind == RoadKind::Highway && (-0.075..-0.06).contains(&e) {
        rgb = PAINT;
    }
    c[0] = rgb[0];
    c[1] = rgb[1];
    c[2] = rgb[2];
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(kind: RoadKind, look: &RoadLook) -> Style {
        Style::of(kind, look)
    }

    #[test]
    fn styles_follow_the_skin() {
        let modern = RoadLook::modern();
        let rome = RoadLook::for_era("Antiquity");
        let s = style(RoadKind::Street, &modern);
        assert_eq!((s.surface, s.sidewalk, s.markings), (Surface::Asphalt, Sidewalk::Concrete, true));
        let r = style(RoadKind::Street, &rome);
        assert_eq!((r.surface, r.sidewalk), (Surface::Basalt, Sidewalk::Crepido));
        assert!(r.stepping_stones && !r.markings);
        // Highways are always asphalt with lines; dirt roads have no footways.
        assert!(style(RoadKind::Highway, &rome).markings);
        assert_eq!(style(RoadKind::DirtRoad, &modern).sidewalk, Sidewalk::None);
        // A street fills its tile: footways meet the plots.
        let p = s.profile();
        assert!((p.carriage + p.kerb + p.footway() - 0.5).abs() < 1e-6);
        assert!(p.carriage > 0.25 && p.footway() > 0.1);
    }

    #[test]
    fn junction_shapes() {
        let p = style(RoadKind::Street, &RoadLook::modern()).profile();
        let (n, e, s, w) = (1u8, 2u8, 4u8, 8u8);
        // The centre of any junction is carriageway.
        for mask in [n | s, e | w | s, n | e | s | w, s, 0] {
            assert!(junction_distance(0.0, 0.0, mask, &p) < 0.0, "mask {mask}");
        }
        // Arms reach the edge only where connected.
        let cross = n | e | s | w;
        assert!(junction_distance(0.49, 0.0, cross, &p) < 0.0);
        let tee = e | w | s;
        assert!(junction_distance(0.0, -0.49, tee, &p) > 0.0, "no arm north of a T");
        assert!(junction_distance(0.0, 0.49, tee, &p) < 0.0);
        // Corners between two arms are footway, with rounded kerbs.
        let corner = junction_distance(0.45, 0.45, cross, &p);
        assert!(corner > p.kerb);
        let fillet = p.carriage + p.fillet * 0.25;
        assert!(junction_distance(fillet, fillet, cross, &p) < 0.0, "the kerb is rounded");
        // A dead end opens into a turning head wider than the street.
        let head = junction_distance(p.carriage + 0.03, 0.0, s, &p);
        assert!(head < 0.0);
        assert!(junction_distance(0.0, 0.49, s, &p) < 0.0 && junction_distance(0.0, -0.49, s, &p) > 0.0);
    }

    #[test]
    fn textures_have_their_sizes_and_tile() {
        let look = RoadLook::modern();
        for kind in RoadKind::ALL {
            let s = style(kind, &look);
            let r = ribbon(s, 32);
            assert_eq!((r.width, r.height, r.rgba.len() as u32), (32, 32 * RIBBON_TILES, 32 * 32 * RIBBON_TILES * 4));
            let a = atlas(s, 32);
            assert_eq!((a.width, a.height), (32 * ATLAS_COLS, 32 * ATLAS_ROWS));
            // The middle of a ribbon is opaque.
            let mid = ((r.height / 2 * r.width + r.width / 2) * 4 + 3) as usize;
            assert_eq!(r.rgba[mid], 255, "{kind:?}");
        }
        // The ribbon repeats seamlessly: its first and last rows are alike.
        let r = ribbon(style(RoadKind::Street, &RoadLook::for_era("Antiquity")), 64);
        let row = |j: u32| &r.rgba[(j * r.width * 4) as usize..((j + 1) * r.width * 4) as usize];
        let diff: u32 = row(0).iter().zip(row(r.height - 1)).map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs()).sum();
        let across: u32 = row(0).iter().zip(row(r.height / 2)).map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs()).sum();
        assert!(diff < across, "seam {diff} vs {across}");
    }

    #[test]
    fn markings_stop_at_junctions_and_zebras_cross_busy_arms() {
        let s = style(RoadKind::Street, &RoadLook::modern());
        let px = 64;
        let a = atlas(s, px);
        let texel = |index: u32, x: f32, z: f32| {
            let uv = cell_uv(index, [x / s.cell_span() + 0.5, z / s.cell_span() + 0.5], px);
            let (i, j) = ((uv[0] * a.width as f32) as u32, (uv[1] * a.height as f32) as u32);
            let at = ((j * a.width + i) * 4) as usize;
            [a.rgba[at], a.rgba[at + 1], a.rgba[at + 2]]
        };
        let white = |c: [u8; 3]| c.iter().all(|v| *v > 190);
        let cross = cell_index(15, 1);
        // No centre line through the middle of a crossroads.
        assert!(!white(texel(cross, 0.0, 0.0)));
        // Zebra stripes across the south arm.
        let stripes = (0..40).filter(|k| white(texel(cross, -0.25 + *k as f32 * 0.0125, 0.4))).count();
        assert!(stripes > 5 && stripes < 35, "{stripes}");
        // A quiet T: zebra only on its stem (south), none on the bar.
        let tee = cell_index(2 | 4 | 8, variant(false));
        let bar = (0..40).filter(|k| white(texel(tee, 0.4, -0.25 + *k as f32 * 0.0125))).count();
        let stem = (0..40).filter(|k| white(texel(tee, -0.25 + *k as f32 * 0.0125, 0.4))).count();
        assert_eq!(bar, 0);
        assert!(stem > 5);
    }

    #[test]
    fn the_bus_bay_is_paint_on_the_east_lane_only() {
        let p = style(RoadKind::Street, &RoadLook::modern()).profile();
        assert_eq!(bus_bay(&p, 0.0, 0.0)[3], 0.0, "nothing in the middle of the street");
        assert_eq!(bus_bay(&p, -p.carriage + 0.05, 0.0)[3], 0.0, "nothing on the west lane");
        let lane = p.carriage - 0.07;
        let yellow = (0..80).filter(|k| bus_bay(&p, lane, -0.4 + *k as f32 * 0.01)[3] > 0.0).count();
        assert!(yellow > 5, "{yellow}");
    }

    /// Writes every style's textures as PNGs into `$ROAD_ART_DIR`, to look at:
    /// `ROAD_ART_DIR=/tmp/art cargo test -p opencity -- --ignored road_art`.
    #[test]
    #[ignore]
    fn dump_road_art() {
        let Some(dir) = std::env::var_os("ROAD_ART_DIR").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&dir).unwrap();
        for era in ["Modern", "Antiquity", "Middle Ages", "Renaissance", "Industrial age"] {
            let look = RoadLook::for_era(era);
            for kind in RoadKind::ALL {
                let s = style(kind, &look);
                for (what, img) in [("ribbon", ribbon(s, 128)), ("atlas", atlas(s, 128))] {
                    let name = format!("{}-{}-{what}.png", era.split(' ').next().unwrap().to_lowercase(), kind.id());
                    image::save_buffer(dir.join(name), &img.rgba, img.width, img.height, image::ColorType::Rgba8).unwrap();
                }
            }
        }
    }
}
