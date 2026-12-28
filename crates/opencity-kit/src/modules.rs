//! The kit modules the block generator uses: names, classes and bounding
//! boxes.
//!
//! Sizes are in metres in the **module frame**: `+x` runs along the facade
//! to the right as seen from the street, `+y` is up and `+z` points out of
//! the wall. It is the kit's own frame with x mirrored (the kit was made
//! for a left-handed engine), which is also what a glTF export of a module
//! holds. A box says where a module sits around its pivot, which differs
//! from one family to the next: walls start at their pivot and run to +x,
//! roof tiles end at it, the 8 × 6 m storeys have their street front 6 m
//! in front of it.
//!
//! `tris` lists the triangles of the module and of the kit's own coarser
//! versions (`<name>LOD1` ...), when it has any.

/// What a module is, which decides where it may go and how far away it
/// is still drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// A stretch of wall, one storey high.
    Wall,
    /// A whole storey of an 8 × 6 m house: front and both sides.
    Floor,
    /// The moulding that ends a storey.
    Trim,
    /// What stands under a wall where the ground falls away.
    Base,
    /// The room seen through a shop front or a door.
    Interior,
    /// Windows, doors and door surrounds.
    Opening,
    /// Roof tiles, ridges, gable ends and flat roofs.
    Roof,
    /// Street and courtyard furniture.
    Prop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Module {
    pub name: &'static str,
    pub class: Class,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub tris: &'static [u32],
}

impl Module {
    /// Coarser versions the kit ships besides the module itself.
    pub fn lods(&self) -> usize {
        self.tris.len() - 1
    }

    /// The name of the mesh of a level of detail (0 is the module itself).
    pub fn mesh_name(&self, lod: usize) -> String {
        if lod == 0 {
            self.name.to_string()
        } else {
            format!("{}LOD{lod}", self.name)
        }
    }
}

/// Index of a module in [`MODULES`].
pub type ModuleId = u16;

/// The module called `name`. Panics on a name that is not in the table:
/// the generator only asks for modules it knows.
pub fn id(name: &str) -> ModuleId {
    MODULES.iter().position(|m| m.name == name).unwrap_or_else(|| panic!("no kit module {name}")) as ModuleId
}

pub fn get(id: ModuleId) -> &'static Module {
    &MODULES[id as usize]
}

pub const MODULES: &[Module] = &[
    Module { name: "I_WallA6m", class: Class::Wall, lo: [0.00, 0.00, 0.00], hi: [6.00, 3.75, 0.00], tris: &[2] },
    Module { name: "I_WallB6m", class: Class::Wall, lo: [0.00, 0.00, 0.00], hi: [6.00, 2.25, 0.00], tris: &[2] },
    Module { name: "I_WallB2m", class: Class::Wall, lo: [0.00, 0.00, 0.00], hi: [2.00, 2.25, 0.00], tris: &[2] },
    Module { name: "I_WallWindowA6m", class: Class::Wall, lo: [0.00, 0.00, -0.34], hi: [6.00, 3.75, 0.00], tris: &[92, 20] },
    Module { name: "I_WallWindowB6m", class: Class::Wall, lo: [0.00, 0.00, -0.34], hi: [6.00, 2.25, 0.00], tris: &[92, 20] },
    Module { name: "I_WallWindowB2m", class: Class::Wall, lo: [0.00, 0.00, -0.34], hi: [2.00, 2.25, 0.00], tris: &[32] },
    Module { name: "I_2mDoorWallC", class: Class::Wall, lo: [0.00, 0.00, 0.00], hi: [2.00, 3.75, 0.12], tris: &[94] },
    Module { name: "I_FacadeFloor8x6_A", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.00], tris: &[26] },
    Module { name: "I_FacadeFloor8x6_B", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.12], tris: &[180] },
    Module { name: "I_FacadeFloor8x6_C", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.00], tris: &[88] },
    Module { name: "I_FacadeFloor8x6_D", class: Class::Floor, lo: [0.00, -0.50, 0.00], hi: [8.00, 3.75, 6.25], tris: &[322] },
    Module { name: "I_FacadeFloor8x6_E", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.00], tris: &[26] },
    Module { name: "I_FacadeFloorSecond8x6_A", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.00], tris: &[86] },
    Module { name: "I_FacadeFloorSecond8x6_B", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.00], tris: &[232] },
    Module { name: "I_FacadeFloorSecond8x6_C", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 3.75, 6.00], tris: &[22] },
    Module { name: "I_FacadeFloorSecondB8x6_A", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 2.25, 6.00], tris: &[86] },
    Module { name: "I_FacadeFloorSecondB8x6_B", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 2.25, 6.00], tris: &[112] },
    Module { name: "I_FacadeFloorSecondB8x6_C", class: Class::Floor, lo: [0.00, 0.00, 0.00], hi: [8.00, 2.25, 6.00], tris: &[22] },
    Module { name: "I_TrimA6m", class: Class::Trim, lo: [0.00, 3.75, 0.00], hi: [6.00, 4.00, 0.25], tris: &[24] },
    Module { name: "I_TrimC6m", class: Class::Trim, lo: [0.00, 3.75, 0.00], hi: [6.00, 4.00, 0.25], tris: &[18] },
    Module { name: "I_TrimA2m", class: Class::Trim, lo: [0.00, 3.75, 0.00], hi: [2.00, 4.00, 0.25], tris: &[24] },
    Module { name: "I_TrimC2m", class: Class::Trim, lo: [0.00, 3.75, 0.00], hi: [2.00, 4.00, 0.25], tris: &[18] },
    Module { name: "I_TrimFacade8x6_A", class: Class::Trim, lo: [-0.25, 3.75, 0.00], hi: [8.25, 4.00, 6.25], tris: &[220] },
    Module { name: "I_TrimFacade8x6_B", class: Class::Trim, lo: [-0.25, 3.75, 0.00], hi: [8.25, 4.00, 6.25], tris: &[308] },
    Module { name: "I_TrimFacade8x6_C", class: Class::Trim, lo: [-0.25, 3.75, 0.00], hi: [8.25, 4.00, 6.25], tris: &[198] },
    Module { name: "I_WallBase2m", class: Class::Base, lo: [0.00, -1.75, 0.00], hi: [2.00, 0.00, 0.25], tris: &[8] },
    Module { name: "I_WallBase4m", class: Class::Base, lo: [0.00, -1.75, 0.00], hi: [4.00, 0.00, 0.25], tris: &[8] },
    Module { name: "I_FoundationFacade8x6", class: Class::Base, lo: [-0.15, -2.00, 0.00], hi: [8.15, 0.00, 6.15], tris: &[88] },
    Module { name: "I_6mIntA", class: Class::Interior, lo: [0.70, 0.00, -2.56], hi: [5.30, 3.31, 0.12], tris: &[134] },
    Module { name: "I_CornerIntA", class: Class::Interior, lo: [-0.12, 0.00, -5.29], hi: [5.30, 3.31, 0.12], tris: &[108] },
    Module { name: "I_2mDoorIntA", class: Class::Interior, lo: [0.00, 0.00, -1.94], hi: [2.00, 2.86, 0.00], tris: &[38] },
    Module { name: "I_2mDoorIntB", class: Class::Interior, lo: [-1.65, 0.00, -2.51], hi: [-0.10, 2.55, 0.01], tris: &[62] },
    Module { name: "I_2mDoorIntC", class: Class::Interior, lo: [0.00, 0.00, -2.00], hi: [2.00, 2.50, 0.00], tris: &[39] },
    Module { name: "I_WindowA", class: Class::Opening, lo: [0.00, 0.00, -0.28], hi: [1.00, 1.31, 0.02], tris: &[222] },
    Module { name: "I_WindowB", class: Class::Opening, lo: [0.00, 0.00, -0.28], hi: [1.00, 1.31, 0.02], tris: &[222, 62, 34] },
    Module { name: "I_WindowC", class: Class::Opening, lo: [0.00, 0.00, -0.28], hi: [1.00, 1.31, 0.02], tris: &[194] },
    Module { name: "I_WindowD", class: Class::Opening, lo: [0.00, 0.00, -0.28], hi: [1.00, 1.31, 0.02], tris: &[194, 74, 34] },
    Module { name: "I_DoorOld", class: Class::Opening, lo: [-1.20, 0.00, -0.20], hi: [0.05, 2.11, 0.03], tris: &[668] },
    Module { name: "I_DoorOldB", class: Class::Opening, lo: [-1.30, 0.00, -0.13], hi: [0.00, 2.34, 0.13], tris: &[622] },
    Module { name: "I_2mDoorWallB", class: Class::Opening, lo: [-2.13, -0.50, -0.09], hi: [0.13, 3.75, 0.25], tris: &[208] },
    Module { name: "I_2mDoorWallAThreshold", class: Class::Opening, lo: [0.07, 0.00, -0.24], hi: [1.94, 2.58, 0.08], tris: &[438] },
    Module { name: "I_FacadeRoof", class: Class::Roof, lo: [0.00, 0.00, 0.00], hi: [8.00, 0.00, 6.00], tris: &[2] },
    Module { name: "I_RoofTileEdge6m", class: Class::Roof, lo: [-6.00, 0.00, -2.00], hi: [0.00, 1.36, 0.53], tris: &[1542, 954, 486, 4] },
    Module { name: "I_RoofTile6m", class: Class::Roof, lo: [-6.00, 0.30, -2.00], hi: [0.00, 1.36, 0.03], tris: &[1008, 624, 312, 6] },
    Module { name: "I_RoofTopA6m", class: Class::Roof, lo: [-6.00, 0.69, -1.19], hi: [0.00, 0.92, -0.81], tris: &[288, 192, 4] },
    Module { name: "I_RoofTopB6m", class: Class::Roof, lo: [-6.00, 0.30, -2.03], hi: [0.00, 0.92, 0.03], tris: &[1296, 816, 316, 12] },
    Module { name: "I_RoofEnd6m", class: Class::Roof, lo: [-0.51, 0.00, 0.00], hi: [6.51, 1.86, 0.25], tris: &[190] },
    Module { name: "I_RoofEnd8m", class: Class::Roof, lo: [-0.51, 0.00, 0.00], hi: [8.51, 2.36, 0.25], tris: &[198] },
    Module { name: "Barrel", class: Class::Prop, lo: [-0.34, -0.01, -0.33], hi: [0.36, 0.99, 0.36], tris: &[500] },
    Module { name: "BarrelClosed", class: Class::Prop, lo: [-0.34, -0.01, -0.33], hi: [0.36, 0.99, 0.36], tris: &[444] },
    Module { name: "BasketA", class: Class::Prop, lo: [-0.29, 0.00, -0.29], hi: [0.29, 0.81, 0.29], tris: &[286] },
    Module { name: "BasketAClosed", class: Class::Prop, lo: [-0.29, 0.00, -0.29], hi: [0.29, 0.81, 0.29], tris: &[238] },
    Module { name: "BasketB", class: Class::Prop, lo: [-0.26, 0.00, -0.26], hi: [0.26, 0.96, 0.26], tris: &[286] },
    Module { name: "BasketC", class: Class::Prop, lo: [-0.35, 0.00, -0.35], hi: [0.35, 0.35, 0.35], tris: &[316] },
    Module { name: "CrateB", class: Class::Prop, lo: [-0.38, 0.00, -0.29], hi: [0.38, 0.38, 0.29], tris: &[436] },
    Module { name: "CrateSmallA", class: Class::Prop, lo: [-0.40, 0.00, -0.38], hi: [0.40, 0.58, 0.38], tris: &[196] },
    Module { name: "CrateThickA", class: Class::Prop, lo: [-0.40, 0.00, -0.40], hi: [0.40, 0.75, 0.40], tris: &[884] },
    Module { name: "SackA", class: Class::Prop, lo: [-0.21, 0.00, -0.19], hi: [0.21, 0.62, 0.19], tris: &[484] },
    Module { name: "SackB", class: Class::Prop, lo: [-0.28, 0.00, -0.35], hi: [0.28, 0.19, 0.35], tris: &[180] },
    Module { name: "CaskA", class: Class::Prop, lo: [-0.70, 0.00, -0.70], hi: [0.70, 0.57, 0.70], tris: &[256] },
    Module { name: "PotA", class: Class::Prop, lo: [-0.41, 0.00, -0.40], hi: [0.41, 0.85, 0.40], tris: &[796] },
    Module { name: "PotB", class: Class::Prop, lo: [-0.22, 0.00, -0.20], hi: [0.22, 0.78, 0.20], tris: &[462] },
    Module { name: "PotC", class: Class::Prop, lo: [-0.20, 0.00, -0.21], hi: [0.20, 0.95, 0.21], tris: &[336] },
    Module { name: "PotD", class: Class::Prop, lo: [-0.28, 0.00, -0.23], hi: [0.28, 0.92, 0.23], tris: &[618] },
    Module { name: "Pot_Wine", class: Class::Prop, lo: [-0.19, 0.00, -0.19], hi: [0.19, 0.47, 0.19], tris: &[404] },
    Module { name: "BenchA", class: Class::Prop, lo: [-0.68, 0.00, -0.26], hi: [0.68, 0.44, 0.26], tris: &[252] },
    Module { name: "Table_150cm", class: Class::Prop, lo: [-0.75, 0.00, -0.56], hi: [0.75, 0.75, 0.56], tris: &[500] },
    Module { name: "ShopShadeA2m", class: Class::Prop, lo: [-1.03, -1.71, 0.00], hi: [1.03, 0.00, 1.80], tris: &[548] },
    Module { name: "ShopShadeA4m", class: Class::Prop, lo: [-2.27, -1.71, 0.00], hi: [2.27, 0.00, 1.76], tris: &[688] },
    Module { name: "ShopShadeB2m", class: Class::Prop, lo: [-1.05, -1.08, 0.00], hi: [1.05, 0.00, 1.82], tris: &[500] },
    Module { name: "ShopShadeB4m", class: Class::Prop, lo: [-2.27, -1.08, 0.00], hi: [2.27, 0.00, 1.82], tris: &[716] },
    Module { name: "ShopTableShadeA", class: Class::Prop, lo: [-1.26, 0.00, -0.10], hi: [1.26, 3.18, 1.66], tris: &[1198] },
    Module { name: "ShopTableShadeB", class: Class::Prop, lo: [-1.26, -0.07, 0.00], hi: [1.26, 2.60, 1.71], tris: &[888] },
    Module { name: "CartSmall", class: Class::Prop, lo: [-3.37, -0.02, -1.28], hi: [0.84, 1.82, 1.28], tris: &[2334] },
    Module { name: "HayPileB", class: Class::Prop, lo: [-1.89, 0.02, -1.89], hi: [1.89, 0.98, 1.89], tris: &[264] },
    Module { name: "ClotheslineA", class: Class::Prop, lo: [-3.82, -1.13, -0.05], hi: [3.82, 1.13, 0.05], tris: &[152] },
    Module { name: "ClotheslineD", class: Class::Prop, lo: [-3.80, -1.36, -0.03], hi: [3.80, 1.36, 0.03], tris: &[144] },
    Module { name: "TreeCypressA", class: Class::Prop, lo: [-1.05, 0.01, -0.95], hi: [1.01, 6.26, 0.97], tris: &[2432] },
    Module { name: "Anvil", class: Class::Prop, lo: [-0.18, 0.00, -0.42], hi: [0.18, 0.44, 0.42], tris: &[454] },
    Module { name: "GrindingWheel", class: Class::Prop, lo: [-0.97, 0.00, -0.49], hi: [0.97, 1.12, 0.49], tris: &[922] },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_boxes_are_sound() {
        for (i, m) in MODULES.iter().enumerate() {
            assert_eq!(id(m.name) as usize, i, "{} is listed twice", m.name);
            assert!((0..3).all(|a| m.lo[a] <= m.hi[a]), "{}", m.name);
            assert!(!m.tris.is_empty() && m.tris.windows(2).all(|w| w[1] <= w[0]), "{}: coarser versions have fewer triangles", m.name);
        }
    }

    #[test]
    fn walls_and_storeys_fit_the_grid() {
        for m in MODULES.iter().filter(|m| matches!(m.class, Class::Wall | Class::Floor)) {
            let width = m.hi[0] - m.lo[0];
            assert!((width / 2.0 - (width / 2.0).round()).abs() < 1e-3, "{} is {width} m wide", m.name);
            assert!(m.lo[0] == 0.0, "{} starts at its pivot", m.name);
        }
    }
}
