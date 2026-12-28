//! The Roman block (insula) generator.
//!
//! A block is a rectangle of tiles between streets. The generator rings it
//! with houses 6 m deep around a courtyard, and gives back the kit modules
//! that build them, each with its place and its turn. The same block and
//! seed always give the same plan.
//!
//! The rules come from a survey of the kit (docs/ROMAN.md):
//!
//! * Everything sits on a **2 m grid**; a tile is 10 m, so five bays.
//! * A full storey is 4 m (3.75 m of wall and a 0.25 m moulding), a low
//!   one 2.5 m. Windows stand 1.5 m (0.5 m in a low storey) above the floor.
//! * Two kinds of house share the 6 m depth, so they stand in one row:
//!   the kit's own **8 m house** (a whole storey per module: a shop or a
//!   house front below, one or two low storeys above) and a **house of
//!   6 m bays** built from wall modules, with full or low storeys.
//! * Roofs rise 1 m in 2. A 6 m deep house takes an eaves course on each
//!   side and a ridge course between them; an 8 m house turns its gable
//!   to the street, or has a flat roof.
//! * Shops (tabernae) only open onto streets. A shop on a street corner
//!   opens on both sides.
//!
//! Coordinates are metres from the block's north-west corner: `x` east,
//! `z` south, `y` up. A piece's `quarter` turns it clockwise seen from
//! above: 0 looks south (+z), 1 west, 2 north, 3 east.

use crate::modules::{self, Class, ModuleId};
use crate::Rng;

/// Metres to a tile.
pub const TILE: f32 = 10.0;
/// The houses stand this far inside the block's edge, which leaves the
/// shops room for their awnings and wares.
pub const SETBACK: f32 = 1.0;
/// Depth of every house of the ring.
pub const DEPTH: f32 = 6.0;
/// Height of a full storey and of a low one.
pub const STOREY: f32 = 4.0;
pub const ATTIC: f32 = 2.5;
/// Spacing of the grid walls and storeys snap to.
pub const GRID: f32 = 2.0;

/// Wall finishes a house may take instead of the kit's brick, by the name
/// of the kit's material. Finish 0 is the modules' own.
pub const WALL_FINISHES: [&str; 4] = ["BrickHorizontal", "Plaster", "BasePlasterB", "PlasterBrickB"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Quarter turns of a facade that looks out of this side.
    pub const fn quarter(self) -> u8 {
        match self {
            Side::South => 0,
            Side::West => 1,
            Side::North => 2,
            Side::East => 3,
        }
    }

    pub const fn from_quarter(q: u8) -> Side {
        match q % 4 {
            0 => Side::South,
            1 => Side::West,
            2 => Side::North,
            _ => Side::East,
        }
    }
}

/// The directions of a piece's own `+x` (along the facade) and `+z` (out
/// of the wall) after `quarter` turns, as (x, z) steps.
pub const fn axes(quarter: u8) -> ([f32; 2], [f32; 2]) {
    match quarter % 4 {
        0 => ([1.0, 0.0], [0.0, 1.0]),
        1 => ([0.0, 1.0], [-1.0, 0.0]),
        2 => ([-1.0, 0.0], [0.0, -1.0]),
        _ => ([0.0, -1.0], [1.0, 0.0]),
    }
}

/// What the generator is told about a block.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockSpec {
    /// Size in tiles (east-west, north-south).
    pub tiles: (u32, u32),
    /// Which sides look onto a street, by [`Side::index`].
    pub street: [bool; 4],
    /// Share of the block's plots that are commercial, 0 to 1: more of it
    /// makes more shops.
    pub commerce: f32,
    /// How far the plots have grown, 0 to 3: more of it adds storeys.
    pub wealth: u8,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LotKind {
    /// The kit's 8 m house: a shop or a house front, low storeys above.
    Taberna,
    /// A house of 6 m bays built from wall modules.
    House,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storey {
    Full,
    Low,
}

impl Storey {
    pub const fn height(self) -> f32 {
        match self {
            Storey::Full => STOREY,
            Storey::Low => ATTIC,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Flat,
    /// A gable over the street front, the ridge running back from it.
    GableToStreet,
    /// The ridge along the street, eaves over the street and the courtyard.
    RidgeAlongStreet,
}

/// One house of the ring.
#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    /// The side its front looks out of.
    pub side: Side,
    pub kind: LotKind,
    /// The ground floor is a shop open to the street.
    pub shop: bool,
    /// The shop also opens onto the street at the left end of its row.
    pub corner_shop: bool,
    /// Footprint in block metres: x0, z0, x1, z1.
    pub rect: [f32; 4],
    pub width: f32,
    pub storeys: Vec<Storey>,
    /// Height of the walls, under the roof.
    pub height: f32,
    pub roof: Roof,
    /// Wall finishes of the ground floor and of the storeys above
    /// (indices into [`WALL_FINISHES`]).
    pub finish: [u8; 2],
}

/// A kit module put in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub module: ModuleId,
    /// Wall finish, an index into [`WALL_FINISHES`] (0: the module's own).
    pub finish: u8,
    /// Where the module's pivot goes, in block metres.
    pub pos: [f32; 3],
    pub quarter: u8,
    /// The lot it belongs to; none for what stands in the courtyard.
    pub lot: Option<u16>,
}

impl Piece {
    pub fn class(&self) -> Class {
        modules::get(self.module).class
    }

    /// The box the module fills once placed: (min, max) in block metres.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let m = modules::get(self.module);
        let (r, n) = axes(self.quarter);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for x in [m.lo[0], m.hi[0]] {
            for z in [m.lo[2], m.hi[2]] {
                let p = [self.pos[0] + r[0] * x + n[0] * z, self.pos[2] + r[1] * x + n[1] * z];
                lo[0] = lo[0].min(p[0]);
                hi[0] = hi[0].max(p[0]);
                lo[2] = lo[2].min(p[1]);
                hi[2] = hi[2].max(p[1]);
            }
        }
        lo[1] = self.pos[1] + m.lo[1];
        hi[1] = self.pos[1] + m.hi[1];
        (lo, hi)
    }
}

/// A generated block.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockPlan {
    /// Size in metres (east-west, north-south).
    pub size: [f32; 2],
    pub lots: Vec<Lot>,
    pub pieces: Vec<Piece>,
    /// The open ground inside the ring: x0, z0, x1, z1.
    pub courtyard: Option<[f32; 4]>,
}

/// Counts of a plan, for reports and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub lots: usize,
    pub shops: usize,
    pub pieces: usize,
    pub structure: usize,
    pub roof: usize,
    pub openings: usize,
    pub props: usize,
    /// Different modules used.
    pub modules: usize,
    /// Triangles at full detail and at the coarsest the kit offers.
    pub triangles: usize,
    pub triangles_far: usize,
}

impl BlockPlan {
    pub fn stats(&self) -> Stats {
        let mut s = Stats { lots: self.lots.len(), shops: self.lots.iter().filter(|l| l.shop).count(), pieces: self.pieces.len(), ..Stats::default() };
        let mut used = std::collections::BTreeSet::new();
        for p in &self.pieces {
            let m = modules::get(p.module);
            used.insert(p.module);
            match m.class {
                Class::Roof => s.roof += 1,
                Class::Opening => s.openings += 1,
                Class::Prop => s.props += 1,
                _ => s.structure += 1,
            }
            s.triangles += m.tris[0] as usize;
            if !far_hidden(m.class) {
                s.triangles_far += *m.tris.last().unwrap() as usize;
            }
        }
        s.modules = used.len();
        s
    }
}

/// Classes left out of the far level of detail (see [`lod_for`]).
pub const fn far_hidden(class: Class) -> bool {
    matches!(class, Class::Prop | Class::Opening | Class::Interior | Class::Trim | Class::Base)
}

/// Distances, in tiles, at which a block steps down a level of detail.
///
/// The first three are the kit's own: its roof pieces change to a coarser
/// mesh when a 6 m piece is 60%, 30% and 10% of the screen high, which
/// with citysim's camera is 1.2, 2.4 and 7.2 tiles away. So from 8 tiles
/// roofs are the kit's flat, painted ones, as its author meant them to be
/// seen from afar. The last two are where the small things go.
pub const LEVEL_DISTANCES: [f32; 5] = [1.5, 3.0, 8.0, 30.0, 70.0];

/// The furthest level.
pub const LEVELS: usize = LEVEL_DISTANCES.len() + 1;

/// The level of detail of a block `distance` tiles from the eye: 0 close
/// up, 5 far away. A block that is already at `current` keeps it until it
/// is a tenth past the distance where it would change, so it does not
/// flicker between two levels.
pub fn level_at(distance: f32, current: Option<u8>) -> u8 {
    let plain = |d: f32| LEVEL_DISTANCES.iter().filter(|t| d >= **t).count() as u8;
    match current {
        Some(c) if plain(distance * 1.1) >= c && plain(distance / 1.1) <= c => c,
        _ => plain(distance),
    }
}

/// The mesh a module is drawn with at a level of detail: `None` when it
/// is not drawn at all. Levels 0 to 3 are the kit's meshes from the full
/// one to the coarsest (`lods` is how many coarser ones a module has).
/// From level 4 street furniture goes, from level 5 windows, doors,
/// mouldings and what is under the walls.
pub fn lod_for(class: Class, lods: usize, level: u8) -> Option<usize> {
    if (level >= 4 && class == Class::Prop) || (level >= 5 && far_hidden(class)) {
        return None;
    }
    Some((level as usize).min(3).min(lods))
}

/// Two of the kit's four windows have no coarser mesh. Past the point
/// where the others change to theirs (level 2), they borrow them: each
/// has a twin with the same frame (A and B, C and D).
pub fn stand_in(module: ModuleId, level: u8) -> ModuleId {
    if level < 2 {
        return module;
    }
    match modules::get(module).name {
        "I_WindowA" => modules::id("I_WindowB"),
        "I_WindowC" => modules::id("I_WindowD"),
        _ => module,
    }
}

/// A facade line: its left end as seen from the street and the way it faces.
#[derive(Clone, Copy, Debug)]
struct Frame {
    o: [f32; 2],
    q: u8,
}

impl Frame {
    /// The point `a` metres along the facade and `d` metres out of it.
    fn point(&self, a: f32, d: f32) -> [f32; 2] {
        let (r, n) = axes(self.q);
        [self.o[0] + r[0] * a + n[0] * d, self.o[1] + r[1] * a + n[1] * d]
    }

    /// A frame at that point, turned `turn` quarters.
    fn sub(&self, a: f32, d: f32, turn: u8) -> Frame {
        Frame { o: self.point(a, d), q: (self.q + turn) % 4 }
    }
}

struct Row {
    side: Side,
    frame: Frame,
    street: bool,
    /// The side at the row's left end is a street too (rows that reach
    /// the block's corners only).
    corner_street: bool,
    /// The row runs between two others and ends against their backs.
    short: bool,
    lots: std::ops::Range<usize>,
}

/// What a lot knows of the house beside it.
#[derive(Clone, Copy)]
struct Beside {
    height: f32,
    /// A house with its ridge along the same street.
    ridge: bool,
}

const WINDOWS: [&str; 4] = ["I_WindowA", "I_WindowB", "I_WindowC", "I_WindowD"];
const CLUTTER: [&str; 14] = [
    "Barrel",
    "BarrelClosed",
    "BasketA",
    "BasketAClosed",
    "BasketB",
    "BasketC",
    "CrateB",
    "CrateSmallA",
    "CrateThickA",
    "SackA",
    "PotA",
    "PotB",
    "PotC",
    "Pot_Wine",
];
const POTS: [&str; 4] = ["PotA", "PotC", "PotD", "PotB"];

struct Builder {
    rng: Rng,
    pieces: Vec<Piece>,
    lot: Option<u16>,
}

impl Builder {
    fn put(&mut self, f: &Frame, name: &str, a: f32, d: f32, y: f32) {
        self.put_finish(f, name, a, d, y, 0);
    }

    fn put_finish(&mut self, f: &Frame, name: &str, a: f32, d: f32, y: f32, finish: u8) {
        let p = f.point(a, d);
        self.pieces.push(Piece { module: modules::id(name), finish, pos: [p[0], y, p[1]], quarter: f.q, lot: self.lot });
    }

    /// Windows in the openings of a wall or storey module, `sill` above `y`.
    fn windows(&mut self, f: &Frame, style: usize, at: &[f32], d: f32, y: f32) {
        for (i, a) in at.iter().enumerate() {
            // Two styles alternate along a front, as in the kit's own houses.
            let name = WINDOWS[(style + i % 2 * 2) % WINDOWS.len()];
            self.put(f, name, *a, d, y);
        }
    }
}

/// Lot widths that fill a row `len` metres long: 8 m houses and 6 m bays.
/// `eights` is how many 8 m houses to aim for; the nearest number that
/// fills the row is taken.
fn split_row(len: i32, eights: i32) -> (i32, i32) {
    let fits: Vec<i32> = (0..=len / 8).filter(|b| (len - 8 * b) % 6 == 0).collect();
    let b = *fits.iter().min_by_key(|b| (**b - eights).abs()).expect("row lengths are sums of 6 and 8");
    ((len - 8 * b) / 6, b)
}

/// Builds the plan of a block.
pub fn generate(spec: &BlockSpec) -> BlockPlan {
    let size = [spec.tiles.0.max(1) as f32 * TILE, spec.tiles.1.max(1) as f32 * TILE];
    let (x0, z0, x1, z1) = (SETBACK, SETBACK, size[0] - SETBACK, size[1] - SETBACK);
    let (across, along) = (x1 - x0, z1 - z0);
    let mut b = Builder { rng: Rng::new(spec.seed), pieces: Vec::new(), lot: None };
    let street = |s: Side| spec.street[s.index()];

    // The left end of each side's facade line, seen from outside.
    let corner = |s: Side| match s {
        Side::South => [x0, z1],
        Side::West => [x0, z0],
        Side::North => [x1, z0],
        Side::East => [x1, z1],
    };
    let length = |s: Side| if matches!(s, Side::North | Side::South) { across } else { along };
    let left_of = |s: Side| Side::from_quarter(s.quarter() + 1);
    let full_row = |s: Side| Row {
        side: s,
        frame: Frame { o: corner(s), q: s.quarter() },
        street: street(s),
        corner_street: street(left_of(s)),
        short: false,
        lots: 0..0,
    };

    // Which sides get a row, and how long.
    let mut rows: Vec<(Row, f32)> = Vec::new();
    let mut courtyard = None;
    let thin = across.min(along) < 2.0 * DEPTH + 4.0;
    if thin {
        // One row along the block, looking onto a street if there is one.
        let pair = if across >= along { [Side::South, Side::North] } else { [Side::East, Side::West] };
        let side = *pair.iter().find(|s| street(**s)).unwrap_or(&pair[0]);
        rows.push((full_row(side), length(side)));
    } else {
        // Two rows from corner to corner and two between them. The rows
        // that reach the corners are the pair with more street to face.
        let ns = street(Side::North) as u8 + street(Side::South) as u8;
        let ew = street(Side::East) as u8 + street(Side::West) as u8;
        let long = if ns > ew || (ns == ew && across >= along) { [Side::South, Side::North] } else { [Side::West, Side::East] };
        for s in long {
            rows.push((full_row(s), length(s)));
        }
        for s in long.map(left_of) {
            let f = Frame { o: corner(s), q: s.quarter() };
            let row = Row { side: s, frame: f.sub(DEPTH, 0.0, 0), street: street(s), corner_street: false, short: true, lots: 0..0 };
            rows.push((row, length(s) - 2.0 * DEPTH));
        }
        courtyard = Some([x0 + DEPTH, z0 + DEPTH, x1 - DEPTH, z1 - DEPTH]);
    }

    // Lots: widths first, then what stands on each.
    let mut lots: Vec<Lot> = Vec::new();
    let mut offsets: Vec<f32> = Vec::new();
    for (row, len) in &mut rows {
        let len_i = len.round() as i32;
        let start = lots.len();
        // Streets want shops: more 8 m houses the more commerce there is.
        let want = if row.street { (len_i as f32 * (0.25 + 0.55 * spec.commerce.clamp(0.0, 1.0)) / 8.0 + b.rng.unit() - 0.5).round() as i32 } else { 0 };
        let (sixes, eights) = split_row(len_i, want);
        let mut widths: Vec<i32> = std::iter::repeat_n(8, eights as usize).chain(std::iter::repeat_n(6, sixes as usize)).collect();
        for i in (1..widths.len()).rev() {
            widths.swap(i, b.rng.below(i + 1));
        }
        // A corner on two streets is the place for a shop open on both.
        if row.street && row.corner_street {
            if let Some(i) = widths.iter().position(|w| *w == 8) {
                widths.swap(0, i);
            }
        }
        // Neighbouring bays join into wider houses.
        let mut joined: Vec<i32> = Vec::new();
        for w in widths {
            match joined.last_mut() {
                Some(last) if w == 6 && *last % 6 == 0 && *last < 18 && b.rng.chance(0.45) => *last += 6,
                _ => joined.push(w),
            }
        }
        let mut a0 = 0.0f32;
        for (i, w) in joined.into_iter().enumerate() {
            let width = w as f32;
            let kind = if w == 8 { LotKind::Taberna } else { LotKind::House };
            let shop = kind == LotKind::Taberna && row.street && b.rng.chance(0.6 + 0.4 * spec.commerce);
            let corner_shop = shop && i == 0 && row.corner_street;
            let wealth = spec.wealth.min(3) as f32;
            let (storeys, roof) = match kind {
                LotKind::Taberna => {
                    let mut s = vec![Storey::Full, Storey::Low];
                    if b.rng.chance(0.3 + 0.15 * wealth) {
                        s.push(Storey::Low);
                    }
                    (s, if b.rng.chance(0.6) { Roof::GableToStreet } else { Roof::Flat })
                }
                LotKind::House => {
                    let mut s = vec![Storey::Full];
                    let above = 1 + b.rng.below(2) + (b.rng.chance(0.2 * wealth)) as usize;
                    for _ in 0..above {
                        s.push(if b.rng.chance(0.65) { Storey::Full } else { Storey::Low });
                    }
                    (s, Roof::RidgeAlongStreet)
                }
            };
            let ground = *b.rng.pick(&[0u8, 0, 0, 1, 2, 3]);
            let upper = if b.rng.chance(0.5) { ground } else { *b.rng.pick(&[1u8, 2, 1, 0]) };
            let (p, q) = (row.frame.point(a0, 0.0), row.frame.point(a0 + width, -DEPTH));
            lots.push(Lot {
                side: row.side,
                kind,
                shop,
                corner_shop,
                rect: [p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])],
                width,
                height: storeys.iter().map(|s| s.height()).sum(),
                storeys,
                roof,
                finish: [ground, upper],
            });
            offsets.push(a0);
            a0 += width;
        }
        row.lots = start..lots.len();
    }

    // The houses, each knowing how tall its neighbours are.
    let beside = |l: &Lot| Beside { height: l.height, ridge: l.roof == Roof::RidgeAlongStreet };
    for (row, _) in &rows {
        for i in row.lots.clone() {
            let lot = &lots[i];
            // Beside it in its row; at the ends of a short row, the house
            // of the long row it stands against.
            let end = |turn: u8, first: bool| {
                let q = (row.side.quarter() + turn) % 4;
                rows.iter().find(|(r, _)| !r.short && r.side.quarter() == q).map(|(r, _)| beside(&lots[if first { r.lots.start } else { r.lots.end - 1 }]))
            };
            let left = if i > row.lots.start {
                Some(beside(&lots[i - 1]))
            } else if row.short {
                end(1, false)
            } else {
                None
            };
            let right = if i + 1 < row.lots.end {
                Some(beside(&lots[i + 1]))
            } else if row.short {
                end(3, true)
            } else {
                None
            };
            // A neighbour from another row is never part of the same roof.
            let same_row = [i > row.lots.start, i + 1 < row.lots.end];
            b.lot = Some(i as u16);
            let f = row.frame.sub(offsets[i], 0.0, 0);
            match lot.kind {
                LotKind::Taberna => taberna(&mut b, &f, lot, row, [left.is_none(), right.is_none()], courtyard.is_some() && i == row.lots.start),
                LotKind::House => house(&mut b, &f, lot, row, [left, right], same_row),
            }
            if row.street {
                street_props(&mut b, &f, lot);
            }
        }
    }
    b.lot = None;
    if let Some(c) = courtyard {
        yard_props(&mut b, c);
    }
    BlockPlan { size, lots, pieces: b.pieces, courtyard }
}

/// The kit's 8 × 6 m house: one module per storey, with its windows, its
/// back wall (the storeys have none) and its roof.
fn taberna(b: &mut Builder, f: &Frame, lot: &Lot, row: &Row, open_end: [bool; 2], door_first: bool) {
    let back = f.sub(lot.width, -DEPTH, 2);
    // Along the back: 6 m of wall and a 2 m piece, the door on the ground
    // floor. The door comes first in the house at the head of a row: the
    // far end of its back is built against, or is in a corner of the
    // courtyard where the next row's door would meet it.
    let (six, two) = if door_first { (2.0, 0.0) } else { (0.0, 6.0) };
    let [ground, upper] = lot.finish;
    let style = b.rng.below(WINDOWS.len());
    b.put(f, "I_FoundationFacade8x6", 0.0, -DEPTH, 0.0);
    // Ground floor. Two of the house fronts have a window opening in a
    // side wall (B on the right, D on the left): they keep away from the
    // open end of a row, where it would show.
    let front = if lot.corner_shop {
        'E'
    } else if lot.shop {
        'A'
    } else {
        let mut fronts = vec!['C'];
        if !open_end[1] {
            fronts.push('B');
        }
        if !open_end[0] {
            fronts.push('D');
        }
        *b.rng.pick(&fronts)
    };
    b.put_finish(f, &format!("I_FacadeFloor8x6_{front}"), 0.0, -DEPTH, 0.0, ground);
    match front {
        'A' => b.put(f, "I_6mIntA", 1.0, 0.0, 0.0),
        'E' => b.put(f, "I_CornerIntA", 0.0, 0.0, 0.0),
        'B' => {
            b.put(f, "I_2mDoorIntC", 3.0, 0.0, 0.0);
            b.windows(f, style, &[5.5], 0.0, 1.5);
        }
        'C' => {
            b.put(f, "I_2mDoorIntA", 5.0, 0.0, 0.0);
            b.put(f, "I_2mDoorWallAThreshold", 5.0, 0.0, 0.0);
            b.put(f, "I_DoorOld", 6.615, 0.05, 0.125);
            b.windows(f, style, &[1.5, 3.5], 0.0, 1.5);
        }
        _ => {
            b.put(f, "I_2mDoorIntB", 3.0, 0.0, 0.0);
            b.windows(f, style, &[3.5, 5.5], 0.0, 1.5);
        }
    }
    // The back of the ground floor: a wall and a door to the courtyard.
    b.put_finish(&back, "I_WallA6m", six, 0.0, 0.0, ground);
    b.put_finish(&back, "I_2mDoorWallC", two, 0.0, 0.0, ground);
    b.put(&back, "I_2mDoorIntC", two, 0.0, 0.0);
    b.put(&back, "I_WallBase4m", 0.0, 0.0, 0.0);
    b.put(&back, "I_WallBase4m", 4.0, 0.0, 0.0);
    let trim = *b.rng.pick(&['A', 'B', 'C']);
    let mut y = STOREY;
    b.put(f, &format!("I_TrimFacade8x6_{trim}"), 0.0, -DEPTH, 0.0);
    b.put(&back, "I_TrimA6m", six, 0.0, 0.0);
    b.put(&back, "I_TrimA2m", two, 0.0, 0.0);
    // Low storeys above, with two or three windows or none (not on a
    // street: every street front has windows).
    for _ in 1..lot.storeys.len() {
        let kind = *b.rng.pick(if row.street { &['A', 'B', 'B'][..] } else { &['A', 'B', 'C'][..] });
        b.put_finish(f, &format!("I_FacadeFloorSecondB8x6_{kind}"), 0.0, -DEPTH, y, upper);
        match kind {
            'A' => b.windows(f, style, &[1.5, 5.5], 0.0, y + 0.5),
            'B' => b.windows(f, style, &[1.5, 3.5, 5.5], 0.0, y + 0.5),
            _ => {}
        }
        if b.rng.chance(0.6) {
            b.put_finish(&back, "I_WallWindowB6m", six, 0.0, y, upper);
            b.windows(&back, style, &[six + 0.5, six + 2.5, six + 4.5], 0.0, y + 0.5);
        } else {
            b.put_finish(&back, "I_WallB6m", six, 0.0, y, upper);
        }
        b.put_finish(&back, "I_WallB2m", two, 0.0, y, upper);
        y += ATTIC;
        b.put(f, &format!("I_TrimFacade8x6_{trim}"), 0.0, -DEPTH, y - STOREY);
        b.put(&back, "I_TrimA6m", six, 0.0, y - STOREY);
        b.put(&back, "I_TrimA2m", two, 0.0, y - STOREY);
    }
    match lot.roof {
        Roof::Flat => b.put(f, "I_FacadeRoof", 0.0, -DEPTH, y),
        _ => {
            // Eaves along both side walls, a course of tiles above each
            // and the ridge down the middle; a gable at the front and back.
            b.put(&f.sub(0.0, 0.0, 1), "I_RoofTileEdge6m", 0.0, 0.0, y);
            b.put(&f.sub(2.0, 0.0, 1), "I_RoofTile6m", 0.0, 0.0, y + 1.0);
            b.put(&f.sub(3.0, 0.0, 1), "I_RoofTopA6m", 0.0, 0.0, y + 1.5);
            b.put(&f.sub(lot.width, -DEPTH, 3), "I_RoofTileEdge6m", 0.0, 0.0, y);
            b.put(&f.sub(lot.width - 2.0, -DEPTH, 3), "I_RoofTile6m", 0.0, 0.0, y + 1.0);
            b.put(f, "I_RoofEnd8m", 0.0, 0.0, y);
            b.put(&back, "I_RoofEnd8m", 0.0, 0.0, y);
        }
    }
}

/// A house of 6 m bays: walls with windows front and back, a door, side
/// walls where it stands clear of its neighbours, a roof with the ridge
/// along the street.
fn house(b: &mut Builder, f: &Frame, lot: &Lot, row: &Row, beside: [Option<Beside>; 2], same_row: [bool; 2]) {
    let bays = (lot.width / 6.0).round() as usize;
    let back = f.sub(lot.width, -DEPTH, 2);
    let sides = [f.sub(0.0, -DEPTH, 1), f.sub(lot.width, 0.0, 3)];
    let style = b.rng.below(WINDOWS.len());
    let door = b.rng.below(bays);
    // Blank stretches of wall are for sides nobody walks past.
    let blank = if row.street { 0.0 } else { 0.35 };
    let mut y = 0.0;
    for (s, storey) in lot.storeys.iter().enumerate() {
        let finish = lot.finish[(s > 0) as usize];
        let (wall, pierced, sill) = match storey {
            Storey::Full => ("I_WallA6m", "I_WallWindowA6m", 1.5),
            Storey::Low => ("I_WallB6m", "I_WallWindowB6m", 0.5),
        };
        let top = y + storey.height();
        for bay in 0..bays {
            let a = bay as f32 * 6.0;
            for (side, frame) in [f, &back].into_iter().enumerate() {
                if side == 0 && s == 0 && bay == door {
                    // The door: a stone surround on a plain wall.
                    b.put_finish(frame, wall, a, 0.0, y, finish);
                    b.put(frame, "I_2mDoorWallB", a + 4.0, 0.0, 0.0);
                    b.put(frame, "I_DoorOld", a + 3.6, 0.13, 0.0);
                } else if b.rng.chance(if side == 0 { blank } else { 0.3 }) {
                    b.put_finish(frame, wall, a, 0.0, y, finish);
                } else {
                    b.put_finish(frame, pierced, a, 0.0, y, finish);
                    b.windows(frame, style, &[a + 0.5, a + 2.5, a + 4.5], 0.0, y + sill);
                }
                b.put(frame, "I_TrimA6m", a, 0.0, top - STOREY);
                if s == 0 {
                    b.put(frame, "I_WallBase4m", a, 0.0, 0.0);
                    b.put(frame, "I_WallBase2m", a + 4.0, 0.0, 0.0);
                }
            }
        }
        // Side walls, where the house rises above the one beside it.
        for (side, frame) in sides.iter().enumerate() {
            if beside[side].is_none_or(|n| top > n.height + 0.01) {
                b.put_finish(frame, wall, 0.0, 0.0, y, finish);
                b.put(frame, "I_TrimA6m", 0.0, 0.0, top - STOREY);
                if s == 0 {
                    b.put(frame, "I_WallBase4m", 0.0, 0.0, 0.0);
                    b.put(frame, "I_WallBase2m", 4.0, 0.0, 0.0);
                }
            }
        }
        y = top;
    }
    // The roof: eaves over the street and the courtyard, the ridge between.
    for bay in 0..bays {
        let a = (bay + 1) as f32 * 6.0;
        b.put(f, "I_RoofTileEdge6m", a, 0.0, y);
        b.put(f, "I_RoofTopB6m", a, -2.0, y + 1.0);
        b.put(&back, "I_RoofTileEdge6m", a, 0.0, y);
    }
    // Gable ends, unless the roof carries on next door or a taller house
    // hides them.
    for (side, frame) in sides.iter().enumerate() {
        let hidden = beside[side].is_some_and(|n| (same_row[side] && n.ridge && (n.height - y).abs() < 0.01) || n.height >= y + 1.5);
        if !hidden {
            b.put(frame, "I_RoofEnd6m", 0.0, 0.0, y);
        }
    }
}

/// What stands in the street in front of a house: awnings and stalls at
/// the shops, wares by their door posts, pots and benches by the houses.
/// As with citysim's street lamps, the spacing follows the length of
/// street: about one group to every shop front (8 m), one to every other
/// house bay (12 m). Nothing stands further out than the footway.
fn street_props(b: &mut Builder, f: &Frame, lot: &Lot) {
    match (lot.kind, lot.shop) {
        (LotKind::Taberna, true) => {
            // The shop opening and the posts beside it.
            let (mid, mut posts) = if lot.corner_shop { (3.0, vec![5.6, 6.5, 7.4]) } else { (4.0, vec![0.45, 1.3, 6.7, 7.55]) };
            let roll = b.rng.unit();
            if roll < 0.5 {
                let name = *b.rng.pick(&["ShopShadeA4m", "ShopShadeB4m"]);
                b.put(f, name, mid, 0.03, 3.6);
            } else if roll < 0.75 && !lot.corner_shop {
                let name = *b.rng.pick(&["ShopTableShadeA", "ShopTableShadeB"]);
                b.put(f, name, 6.55, 0.2, 0.0);
                posts.truncate(2);
            }
            if lot.corner_shop && b.rng.chance(0.6) {
                // Over the opening in the side street too.
                let name = *b.rng.pick(&["ShopShadeA4m", "ShopShadeB4m"]);
                b.put(&f.sub(0.0, -DEPTH, 1), name, 3.0, 0.03, 3.6);
            }
            for a in posts {
                if b.rng.chance(0.45) {
                    let name = *b.rng.pick(&CLUTTER);
                    let d = 0.5 + 0.1 * b.rng.unit();
                    b.put(f, name, a, d, 0.0);
                }
            }
        }
        (LotKind::Taberna, false) => {
            if b.rng.chance(0.35) {
                let name = *b.rng.pick(&POTS);
                b.put(f, name, 7.4, 0.5, 0.0);
            }
        }
        (LotKind::House, _) => {
            // The door was placed first: find it again by its surround.
            let surround = modules::id("I_2mDoorWallB");
            let lot_id = b.lot;
            let door = b.pieces.iter().rev().find(|p| p.lot == lot_id && p.module == surround).copied();
            let bays = (lot.width / 6.0).round() as usize;
            for bay in 0..bays {
                let a = bay as f32 * 6.0;
                let has_door = door.is_some_and(|p| {
                    let o = f.point(a + 4.0, 0.0);
                    (p.pos[0] - o[0]).abs() < 0.01 && (p.pos[2] - o[1]).abs() < 0.01
                });
                if has_door {
                    for at in [1.35, 4.65] {
                        if b.rng.chance(0.4) {
                            let name = *b.rng.pick(&POTS);
                            b.put(f, name, a + at, 0.5, 0.0);
                        }
                    }
                } else if b.rng.chance(0.3) {
                    b.put(f, "BenchA", a + 3.0, 0.36, 0.0);
                }
            }
        }
    }
}

/// What stands in the courtyard: a cypress or two, a cart, hay, washing
/// lines and stores along the walls, none of it touching.
fn yard_props(b: &mut Builder, c: [f32; 4]) {
    let (w, l) = (c[2] - c[0], c[3] - c[1]);
    if w < 4.0 || l < 4.0 {
        return;
    }
    let mut taken: Vec<([f32; 3], [f32; 3])> = Vec::new();
    // Tries a few places for a prop; keeps the first that is inside the
    // yard and clear of the others.
    let mut place = |b: &mut Builder, name: &str, y: f32, margin: f32, tries: usize, along_wall: bool| -> bool {
        let id = modules::id(name);
        for _ in 0..tries {
            let q = b.rng.below(4) as u8;
            let (mut x, mut z) = (c[0] + b.rng.unit() * w, c[1] + b.rng.unit() * l);
            if along_wall {
                // Hug one of the four walls.
                match b.rng.below(4) {
                    0 => z = c[1] + margin + 0.6,
                    1 => z = c[3] - margin - 0.6,
                    2 => x = c[0] + margin + 0.6,
                    _ => x = c[2] - margin - 0.6,
                }
            }
            let piece = Piece { module: id, finish: 0, pos: [(x * 4.0).round() / 4.0, y, (z * 4.0).round() / 4.0], quarter: q, lot: None };
            let (lo, hi) = piece.bounds();
            let inside = lo[0] >= c[0] + margin && lo[2] >= c[1] + margin && hi[0] <= c[2] - margin && hi[2] <= c[3] - margin;
            let clear = taken.iter().all(|(a, z)| !overlap((lo, hi), (*a, *z), -0.1));
            if inside && clear {
                taken.push((lo, hi));
                b.pieces.push(piece);
                return true;
            }
        }
        false
    };
    let area = w * l;
    if w.max(l) >= 8.0 && b.rng.chance(0.7) {
        let name = *b.rng.pick(&["ClotheslineA", "ClotheslineD"]);
        place(b, name, 3.4, 0.15, 12, true);
    }
    for _ in 0..(1 + b.rng.below(2)).min((area / 60.0) as usize + 1) {
        place(b, "TreeCypressA", 0.0, 1.0, 8, false);
    }
    if w.min(l) >= 8.0 && b.rng.chance(0.6) {
        place(b, "CartSmall", 0.0, 0.5, 8, false);
    }
    if w.min(l) >= 10.0 && b.rng.chance(0.4) {
        place(b, "HayPileB", 0.0, 0.5, 6, false);
    }
    // Stores along the walls: about one to every 8 m of wall.
    for _ in 0..((2.0 * (w + l) / 8.0) as usize) {
        if b.rng.chance(0.6) {
            let name = *b.rng.pick(&CLUTTER);
            place(b, name, 0.0, 0.2, 6, true);
        }
    }
}

/// Whether two boxes share more than their surface. `slack` shrinks
/// (positive) or grows (negative) the first on every side, so boxes that
/// only touch do not count, or boxes too close do.
pub fn overlap(a: ([f32; 3], [f32; 3]), b: ([f32; 3], [f32; 3]), slack: f32) -> bool {
    (0..3).all(|i| a.0[i] + slack < b.1[i] && a.1[i] - slack > b.0[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(w: u32, l: u32, street: [bool; 4], seed: u64) -> BlockSpec {
        BlockSpec { tiles: (w, l), street, commerce: 0.5, wealth: (seed % 4) as u8, seed }
    }

    /// Blocks of every size from 1 × 1 to 6 × 6 tiles, with a few street
    /// layouts and seeds each.
    fn many() -> Vec<(BlockSpec, BlockPlan)> {
        let streets = [[true; 4], [true, false, true, false], [false, true, false, false], [false; 4], [true, true, false, false]];
        let mut out = Vec::new();
        for w in 1..=6 {
            for l in 1..=6 {
                for (i, st) in streets.iter().enumerate() {
                    for seed in 0..3 {
                        let s = spec(w, l, *st, crate::mix(seed, (w * 100 + l * 10) as u64 + i as u64));
                        let plan = generate(&s);
                        out.push((s, plan));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn the_same_seed_gives_the_same_block() {
        let a = spec(4, 3, [true; 4], 7);
        assert_eq!(generate(&a), generate(&a));
        assert_ne!(generate(&a), generate(&BlockSpec { seed: 8, ..a.clone() }));
        // A plan does not depend on what was generated before it.
        let before = generate(&a);
        let _ = generate(&spec(5, 5, [false; 4], 99));
        assert_eq!(before, generate(&a));
    }

    #[test]
    fn rows_are_filled_from_end_to_end() {
        for len in [6, 8, 16, 18, 26, 28, 36, 38, 46, 48, 56, 58] {
            for want in 0..8 {
                let (sixes, eights) = split_row(len, want);
                assert_eq!(sixes * 6 + eights * 8, len, "row of {len} m");
            }
        }
    }

    #[test]
    fn every_lot_is_filled_and_the_ring_is_whole() {
        for (s, plan) in many() {
            let ring = (plan.size[0] - 2.0 * SETBACK) * (plan.size[1] - 2.0 * SETBACK);
            let yard = plan.courtyard.map_or(0.0, |c| (c[2] - c[0]) * (c[3] - c[1]));
            let built: f32 = plan.lots.iter().map(|l| (l.rect[2] - l.rect[0]) * (l.rect[3] - l.rect[1])).sum();
            if plan.courtyard.is_some() {
                assert!((built - (ring - yard)).abs() < 0.01, "{s:?}: {built} m² built of {}", ring - yard);
            } else {
                // One row along a thin block: as long as the block.
                let long = plan.size[0].max(plan.size[1]) - 2.0 * SETBACK;
                assert!((built - long * DEPTH).abs() < 0.01, "{s:?}");
            }
            // Lots keep inside the block and off each other.
            for (i, a) in plan.lots.iter().enumerate() {
                assert!(a.rect[0] >= SETBACK - 0.01 && a.rect[1] >= SETBACK - 0.01, "{s:?}");
                assert!(a.rect[2] <= plan.size[0] - SETBACK + 0.01 && a.rect[3] <= plan.size[1] - SETBACK + 0.01, "{s:?}");
                for b in &plan.lots[i + 1..] {
                    let apart =
                        a.rect[2] <= b.rect[0] + 0.01 || b.rect[2] <= a.rect[0] + 0.01 || a.rect[3] <= b.rect[1] + 0.01 || b.rect[3] <= a.rect[1] + 0.01;
                    assert!(apart, "{s:?}: lots {:?} and {:?} overlap", a.rect, b.rect);
                }
            }
            // Every lot has a ground floor over its whole width, every
            // storey it claims, and a roof.
            for (i, lot) in plan.lots.iter().enumerate() {
                let mine: Vec<&Piece> = plan.pieces.iter().filter(|p| p.lot == Some(i as u16)).collect();
                let front: f32 = mine
                    .iter()
                    .filter(|p| p.pos[1] == 0.0 && p.quarter == lot.side.quarter() && matches!(p.class(), Class::Wall | Class::Floor))
                    .map(|p| modules::get(p.module).hi[0] - modules::get(p.module).lo[0])
                    .sum();
                assert!((front - lot.width).abs() < 0.01, "{s:?}: lot {i} has {front} m of ground floor for {} m", lot.width);
                let mut y = 0.0;
                for st in &lot.storeys {
                    assert!(mine.iter().any(|p| p.pos[1] == y && matches!(p.class(), Class::Wall | Class::Floor)), "{s:?}: lot {i} has no storey at {y} m");
                    y += st.height();
                }
                assert_eq!(y, lot.height);
                assert!(mine.iter().any(|p| p.class() == Class::Roof && p.pos[1] >= lot.height), "{s:?}: lot {i} has no roof");
            }
        }
    }

    #[test]
    fn modules_snap_to_the_grid() {
        let on = |v: f32, step: f32| ((v / step) - (v / step).round()).abs() < 1e-3;
        for (s, plan) in many() {
            for p in &plan.pieces {
                let name = modules::get(p.module).name;
                match p.class() {
                    Class::Wall | Class::Floor | Class::Trim | Class::Base => {
                        assert!(on(p.pos[0] - SETBACK, GRID) && on(p.pos[2] - SETBACK, GRID), "{s:?}: {name} at {:?}", p.pos);
                        assert!(on(p.pos[1], 0.5), "{s:?}: {name} at height {}", p.pos[1]);
                    }
                    Class::Roof => assert!(on(p.pos[0] - SETBACK, 1.0) && on(p.pos[2] - SETBACK, 1.0) && on(p.pos[1], 0.5), "{s:?}: {name} at {:?}", p.pos),
                    _ => {}
                }
                assert!(p.quarter < 4);
            }
        }
    }

    #[test]
    fn walls_and_storeys_do_not_overlap() {
        for (s, plan) in many() {
            let solid: Vec<&Piece> = plan.pieces.iter().filter(|p| matches!(p.class(), Class::Wall | Class::Floor)).collect();
            for (i, a) in solid.iter().enumerate() {
                for b in &solid[i + 1..] {
                    // A storey module is a shell: its own lot's back wall
                    // stands in its open back.
                    if a.lot == b.lot && (a.class() == Class::Floor) != (b.class() == Class::Floor) {
                        continue;
                    }
                    assert!(
                        !overlap(a.bounds(), b.bounds(), 0.02),
                        "{s:?}: {} at {:?} and {} at {:?} overlap",
                        modules::get(a.module).name,
                        a.pos,
                        modules::get(b.module).name,
                        b.pos
                    );
                }
            }
            // No two pieces are the same module in the same place.
            for (i, a) in plan.pieces.iter().enumerate() {
                assert!(!plan.pieces[i + 1..].iter().any(|b| b.module == a.module && b.pos == a.pos && b.quarter == a.quarter), "{s:?}: twice {a:?}");
            }
        }
    }

    #[test]
    fn pieces_keep_to_their_lot_and_the_block() {
        for (s, plan) in many() {
            for p in &plan.pieces {
                let (lo, hi) = p.bounds();
                let name = modules::get(p.module).name;
                // Nothing leaves the block but awnings, stalls and eaves,
                // and those stay over the footway.
                let out = 1.2;
                assert!(lo[0] >= -out && lo[2] >= -out && hi[0] <= plan.size[0] + out && hi[2] <= plan.size[1] + out, "{s:?}: {name} at {:?}", p.pos);
                if let (Some(i), Class::Wall | Class::Floor) = (p.lot, p.class()) {
                    let r = plan.lots[i as usize].rect;
                    let slack = 0.3;
                    assert!(
                        lo[0] >= r[0] - slack && lo[2] >= r[1] - slack && hi[0] <= r[2] + slack && hi[2] <= r[3] + slack,
                        "{s:?}: {name} leaves its lot {r:?}: {lo:?} {hi:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn props_stand_clear_of_walls_and_of_each_other() {
        for (s, plan) in many() {
            let props: Vec<&Piece> = plan.pieces.iter().filter(|p| p.class() == Class::Prop).collect();
            for (i, a) in props.iter().enumerate() {
                for b in &props[i + 1..] {
                    assert!(!overlap(a.bounds(), b.bounds(), 0.01), "{s:?}: {a:?} and {b:?}");
                }
                // Not inside any house.
                for lot in &plan.lots {
                    let house = ([lot.rect[0], 0.0, lot.rect[1]], [lot.rect[2], lot.height, lot.rect[3]]);
                    assert!(!overlap(a.bounds(), house, 0.01), "{s:?}: {} at {:?} stands in a house", modules::get(a.module).name, a.pos);
                }
            }
            // Props of a lot are in the street in front of it, never on a
            // side without a street.
            for p in props.iter().filter(|p| p.lot.is_some()) {
                assert!(s.street[plan.lots[p.lot.unwrap() as usize].side.index()], "{s:?}");
            }
        }
    }

    #[test]
    fn shop_fronts_face_the_street() {
        let mut shops = 0;
        for (s, plan) in many() {
            for (i, lot) in plan.lots.iter().enumerate() {
                if !lot.shop {
                    continue;
                }
                shops += 1;
                assert!(s.street[lot.side.index()], "{s:?}: a shop on a side without a street");
                assert_eq!(lot.kind, LotKind::Taberna);
                // Its shop front module looks out of that side.
                let front = plan
                    .pieces
                    .iter()
                    .find(|p| p.lot == Some(i as u16) && p.class() == Class::Floor && p.pos[1] == 0.0)
                    .unwrap_or_else(|| panic!("{s:?}: shop {i} has no front"));
                assert_eq!(front.quarter, lot.side.quarter());
                let name = modules::get(front.module).name;
                assert!(name.ends_with(if lot.corner_shop { "_E" } else { "_A" }), "{name}");
                // The open front is on the block's edge: the street is
                // one setback away.
                let (_, n) = axes(front.quarter);
                let (lo, hi) = front.bounds();
                let edge = if n[0] > 0.0 {
                    plan.size[0] - hi[0]
                } else if n[0] < 0.0 {
                    lo[0]
                } else if n[1] > 0.0 {
                    plan.size[1] - hi[2]
                } else {
                    lo[2]
                };
                assert!((edge - SETBACK).abs() < 0.01, "{s:?}: shop front {edge} m from the block's edge");
                if lot.corner_shop {
                    let left = Side::from_quarter(lot.side.quarter() + 1);
                    assert!(s.street[left.index()], "{s:?}: a corner shop opens onto no street");
                }
            }
            if !s.street.iter().any(|x| *x) {
                assert!(plan.lots.iter().all(|l| !l.shop));
                assert!(plan.pieces.iter().all(|p| p.class() != Class::Prop || p.lot.is_none()));
            }
        }
        assert!(shops > 200, "only {shops} shops in all the test blocks");
    }

    #[test]
    fn detail_falls_with_distance() {
        assert_eq!([1.0, 2.0, 5.0, 20.0, 50.0, 400.0].map(|d| level_at(d, None)), [0, 1, 2, 3, 4, 5]);
        // A block keeps its level just past a threshold, either way.
        assert_eq!((level_at(8.5, Some(2)), level_at(7.5, Some(3)), level_at(10.0, Some(2)), level_at(6.0, Some(3))), (2, 3, 3, 2));
        assert_eq!([0, 1, 2, 3, 4, 5].map(|l| lod_for(Class::Roof, 3, l)), [Some(0), Some(1), Some(2), Some(3), Some(3), Some(3)]);
        assert_eq!(lod_for(Class::Wall, 0, 5), Some(0));
        assert_eq!((lod_for(Class::Prop, 0, 3), lod_for(Class::Prop, 0, 4)), (Some(0), None));
        assert_eq!((lod_for(Class::Opening, 2, 4), lod_for(Class::Opening, 2, 5)), (Some(2), None));
        // Windows without a coarser mesh borrow their twin's, far enough away.
        let (a, b) = (modules::id("I_WindowA"), modules::id("I_WindowB"));
        assert_eq!((stand_in(a, 1), stand_in(a, 2), stand_in(b, 3)), (a, b, b));
        assert_eq!((modules::get(a).lo, modules::get(a).hi), (modules::get(b).lo, modules::get(b).hi));
        let plan = generate(&spec(4, 3, [true; 4], 3));
        let s = plan.stats();
        assert!(s.triangles_far * 10 < s.triangles, "{s:?}");
        assert_eq!(s.pieces, s.structure + s.roof + s.openings + s.props);
    }
}
