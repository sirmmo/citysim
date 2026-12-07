//! Identifiers shared by the simulation, the asset catalog and the renderer.
//!
//! These mirror the enums of the original C++ code (`enum.h`,
//! `opencity_direction.h`, `opencity_structure_type.h`). Graphic codes keep
//! their legacy numeric values because the asset catalog (`graphism.conf`)
//! and legacy save files refer to them by number.

use serde::{Deserialize, Serialize};

/// What a tile *is*, gameplay-wise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u16)]
pub enum StructureCode {
    Test = 1,
    /// A non-origin tile of a multi-tile structure.
    Part = 3,
    Residential = 10,
    Commercial = 11,
    Industrial = 12,
    Park = 13,
    Flora = 14,
    Road = 20,
    PowerLine = 31,
    CoalPlant = 32,
    /// A water main across open land (streets carry their own).
    WaterPipe = 33,
    NuclearPlant = 35,
    FireDept = 36,
    PoliceDept = 37,
    Hospital = 38,
    School = 40,
    /// Railway station: joins a rail line to the streets around it.
    Station = 41,
    /// Harbour: boats call here, linking the places along one body of water.
    Harbour = 42,
    /// Pumps water into the mains.
    PumpingStation = 43,
    /// Stores water up high and feeds the mains around it.
    WaterTower = 44,
    /// Cleans the sewage of the buildings on its mains.
    WaterTreatment = 45,
    /// Landfill: where the rubbish trucks take what they collect.
    Dump = 46,
    /// Recycling centre: collects rubbish and sorts out materials.
    Recycling = 47,
    /// Burns rubbish, making some power.
    Incinerator = 48,
    /// Bus stop: buses link the stops along one street network.
    BusStop = 49,
    /// Tram stop: trams link the stops along one tram line.
    TramStop = 50,
    /// Metro station: the entrance to a metro line underground.
    MetroStation = 51,
    /// Flights to the rest of the world.
    Airport = 52,
    /// Cargo ships to the rest of the world.
    Seaport = 53,
    /// Secondary school: more research than a school, over a wider area.
    HighSchool = 54,
    /// University: the most research, and education for the whole town.
    University = 55,
    /// Stadium: crowds on match days, takings for the city, noise next door.
    Stadium = 56,
    /// Shopping mall: a great many shops under one roof, with its car park.
    Mall = 57,
    /// Museum: visitors, ideas, and a better address around it.
    Museum = 58,
    /// Modern art museum: more ideas than a museum, and a landmark.
    ModernArtMuseum = 59,
    /// Opera house: the best address in town.
    OperaHouse = 60,
    /// Archaeology museum: the town's past; ideas, and some schooling.
    ArchaeologyMuseum = 61,
    /// Solar farm: clean power from a field of panels; little of it per tile.
    SolarPlant = 62,
    /// Fusion plant: the most power there is, with no smoke and no waste.
    FusionPlant = 63,
    /// Wind turbine: a little clean power from one tile, more when the weather is rough.
    WindTurbine = 64,
    /// Waterworks: filters what it draws; clean water from any ground.
    Waterworks = 65,
    /// Sewage outfall: lets the sewage of its mains out untreated.
    SewageOutfall = 66,
    /// Reed bed: a planted pond that cleans the ground water around it.
    Wetland = 67,
    /// Resort hotel: rooms around a pool; it lives on tourists.
    ResortHotel = 68,
    /// Observation tower: a view over the town that visitors come for.
    ObservationTower = 69,
    /// Amusement park: a big wheel and a roller coaster; tourists, families and noise.
    AmusementPark = 70,
    /// The mayor's office: where the mayor can be found (one to a city).
    MayorsOffice = 71,
    /// City hall: the council and its clerks (one to a city).
    CityHall = 72,
    /// Neighbourhood office: the city's counter close to home.
    NeighbourhoodOffice = 73,
    /// A building the city earned (a reward) or a business deal brought:
    /// its unit says which, and its model.
    Landmark = 74,
}

impl StructureCode {
    pub const fn legacy_id(self) -> u16 {
        self as u16
    }

    pub fn from_legacy_id(id: u16) -> Option<Self> {
        use StructureCode::*;
        Some(match id {
            1 => Test,
            3 => Part,
            10 => Residential,
            11 => Commercial,
            12 => Industrial,
            13 => Park,
            14 => Flora,
            20 => Road,
            31 => PowerLine,
            32 => CoalPlant,
            33 => WaterPipe,
            35 => NuclearPlant,
            36 => FireDept,
            37 => PoliceDept,
            38 => Hospital,
            40 => School,
            41 => Station,
            42 => Harbour,
            43 => PumpingStation,
            44 => WaterTower,
            45 => WaterTreatment,
            46 => Dump,
            47 => Recycling,
            48 => Incinerator,
            49 => BusStop,
            50 => TramStop,
            51 => MetroStation,
            52 => Airport,
            53 => Seaport,
            54 => HighSchool,
            55 => University,
            56 => Stadium,
            57 => Mall,
            58 => Museum,
            59 => ModernArtMuseum,
            60 => OperaHouse,
            61 => ArchaeologyMuseum,
            62 => SolarPlant,
            63 => FusionPlant,
            64 => WindTurbine,
            65 => Waterworks,
            66 => SewageOutfall,
            67 => Wetland,
            68 => ResortHotel,
            69 => ObservationTower,
            70 => AmusementPark,
            71 => MayorsOffice,
            72 => CityHall,
            73 => NeighbourhoodOffice,
            74 => Landmark,
            _ => return None,
        })
    }

    pub const fn is_zone(self) -> bool {
        matches!(self, Self::Residential | Self::Commercial | Self::Industrial)
    }

    pub const fn is_path(self) -> bool {
        matches!(self, Self::Road | Self::PowerLine | Self::WaterPipe)
    }

    pub const fn is_power_plant(self) -> bool {
        matches!(self, Self::CoalPlant | Self::NuclearPlant | Self::SolarPlant | Self::FusionPlant | Self::WindTurbine)
    }

    /// Places people go to: stadium, mall, museums, opera house.
    pub const fn is_amenity(self) -> bool {
        matches!(
            self,
            Self::Stadium
                | Self::Mall
                | Self::Museum
                | Self::ModernArtMuseum
                | Self::OperaHouse
                | Self::ArchaeologyMuseum
                | Self::ResortHotel
                | Self::ObservationTower
                | Self::AmusementPark
        )
    }

    /// The city's own offices.
    pub const fn is_government(self) -> bool {
        matches!(self, Self::MayorsOffice | Self::CityHall | Self::NeighbourhoodOffice | Self::Landmark)
    }

    pub const fn is_public_service(self) -> bool {
        matches!(self, Self::FireDept | Self::PoliceDept | Self::Hospital | Self::School | Self::HighSchool | Self::University | Self::Station | Self::Harbour)
            || self.is_amenity()
            || self.is_government()
    }

    /// Water and waste buildings.
    pub const fn is_utility(self) -> bool {
        matches!(
            self,
            Self::PumpingStation
                | Self::WaterTower
                | Self::WaterTreatment
                | Self::Dump
                | Self::Recycling
                | Self::Incinerator
                | Self::Waterworks
                | Self::SewageOutfall
                | Self::Wetland
        )
    }

    /// Bus and tram stops.
    pub const fn is_stop(self) -> bool {
        matches!(self, Self::BusStop | Self::TramStop | Self::MetroStation)
    }

    /// Gateways to the rest of the world.
    pub const fn is_port(self) -> bool {
        matches!(self, Self::Airport | Self::Seaport)
    }

    /// Structures placed as one fixed-size block (the size comes from the model).
    pub const fn is_block(self) -> bool {
        self.is_power_plant() || self.is_public_service() || self.is_utility() || self.is_stop() || self.is_port()
    }

    /// Default graphic code of a freshly built structure.
    pub const fn base_graphic(self) -> GraphicCode {
        use StructureCode::*;
        match self {
            Test => GraphicCode::TEST_BUILDING,
            Part => GraphicCode::EMPTY,
            Residential => GraphicCode::RES_ZONE0,
            Commercial => GraphicCode::COM_ZONE0,
            Industrial => GraphicCode::IND_ZONE0,
            Park => GraphicCode::PARK0,
            Flora => GraphicCode::TREE_BEGIN,
            Road => GraphicCode::ROAD_BASE,
            PowerLine => GraphicCode::ELINE_BASE,
            CoalPlant => GraphicCode::EPLANT_COAL,
            NuclearPlant => GraphicCode::EPLANT_NUCLEAR,
            FireDept => GraphicCode::FIRE_DEPT,
            PoliceDept => GraphicCode::POLICE_DEPT,
            Hospital => GraphicCode::HOSPITAL_DEPT,
            School => GraphicCode::EDUCATION_DEPT,
            Station => GraphicCode::RAIL_STATION,
            Harbour => GraphicCode::HARBOUR,
            WaterPipe => GraphicCode::PIPE_BASE,
            PumpingStation => GraphicCode::PUMPING_STATION,
            WaterTower => GraphicCode::WATER_TOWER,
            WaterTreatment => GraphicCode::WATER_TREATMENT,
            Dump => GraphicCode::DUMP,
            Recycling => GraphicCode::RECYCLING,
            Incinerator => GraphicCode::INCINERATOR,
            BusStop => GraphicCode::BUS_STOP,
            TramStop => GraphicCode::TRAM_STOP,
            MetroStation => GraphicCode::METRO_STATION,
            Airport => GraphicCode::AIRPORT,
            Seaport => GraphicCode::SEAPORT,
            HighSchool => GraphicCode::HIGH_SCHOOL,
            University => GraphicCode::UNIVERSITY,
            Stadium => GraphicCode::STADIUM,
            Mall => GraphicCode::MALL,
            Museum => GraphicCode::MUSEUM,
            ModernArtMuseum => GraphicCode::MODERN_ART_MUSEUM,
            OperaHouse => GraphicCode::OPERA_HOUSE,
            ArchaeologyMuseum => GraphicCode::ARCHAEOLOGY_MUSEUM,
            SolarPlant => GraphicCode::EPLANT_SOLAR,
            FusionPlant => GraphicCode::EPLANT_FUSION,
            WindTurbine => GraphicCode::EPLANT_WIND,
            Waterworks => GraphicCode::WATERWORKS,
            SewageOutfall => GraphicCode::SEWAGE_OUTFALL,
            Wetland => GraphicCode::WETLAND,
            ResortHotel => GraphicCode::RESORT_HOTEL,
            ObservationTower => GraphicCode::OBSERVATION_TOWER,
            AmusementPark => GraphicCode::AMUSEMENT_PARK,
            MayorsOffice => GraphicCode::MAYORS_OFFICE,
            CityHall => GraphicCode::CITY_HALL,
            NeighbourhoodOffice => GraphicCode::NEIGHBOURHOOD_OFFICE,
            Landmark => GraphicCode::LANDMARK,
        }
    }

    pub const fn structure_type(self) -> StructureType {
        use StructureCode::*;
        match self {
            Residential | Park => StructureType::Residence,
            Commercial => StructureType::Commerce,
            Industrial => StructureType::Industry,
            CoalPlant | NuclearPlant | SolarPlant | FusionPlant | WindTurbine => StructureType::Electricity,
            Road | PowerLine | WaterPipe => StructureType::Path,
            PumpingStation | WaterTower | WaterTreatment | Waterworks | SewageOutfall | Wetland => StructureType::Water,
            Dump | Recycling | Incinerator | BusStop | TramStop | MetroStation | Airport | Seaport => StructureType::Government,
            FireDept | PoliceDept | Hospital | School | HighSchool | University | Station | Harbour => StructureType::Government,
            MayorsOffice | CityHall | NeighbourhoodOffice | Landmark => StructureType::Government,
            Stadium | Mall | Museum | ModernArtMuseum | OperaHouse | ArchaeologyMuseum | ResortHotel | ObservationTower | AmusementPark => {
                StructureType::Government
            }
            Flora => StructureType::Tree,
            Part | Test => StructureType::Undefined,
        }
    }

    /// Cost to build one tile (or one block for plants/services).
    pub const fn build_cost(self) -> u32 {
        use StructureCode::*;
        match self {
            Residential | Commercial | Road | Flora => 5,
            Industrial => 8,
            Park => 100,
            PowerLine => 3,
            CoalPlant => 2000,
            NuclearPlant => 5000,
            FireDept | PoliceDept | Hospital | School => 1500,
            Station => 3000,
            Harbour => 2500,
            WaterPipe => 4,
            PumpingStation => 1800,
            WaterTower => 400,
            WaterTreatment => 3000,
            Dump => 600,
            Recycling => 1500,
            Incinerator => 2500,
            BusStop => 150,
            TramStop => 400,
            MetroStation => 2500,
            Airport => 12000,
            Seaport => 6000,
            HighSchool => 3000,
            University => 8000,
            Stadium => 9000,
            Mall => 7000,
            Museum => 2500,
            ModernArtMuseum => 3500,
            OperaHouse => 6000,
            ArchaeologyMuseum => 3000,
            SolarPlant => 1800,
            FusionPlant => 40000,
            WindTurbine => 600,
            Waterworks => 2600,
            SewageOutfall => 300,
            Wetland => 400,
            ResortHotel => 6000,
            ObservationTower => 3500,
            AmusementPark => 12000,
            MayorsOffice => 2500,
            CityHall => 6000,
            NeighbourhoodOffice => 800,
            Landmark => 1000,
            Test | Part => 0,
        }
    }

    /// Monthly upkeep per tile.
    pub const fn maintenance_cost(self) -> u32 {
        use StructureCode::*;
        match self {
            Residential | Commercial | Industrial | Part | Test => 0,
            Park | PowerLine | Road | Flora => 1,
            CoalPlant => 20,
            NuclearPlant => 80,
            FireDept | PoliceDept | Hospital | School => 15,
            Station => 25,
            Harbour => 20,
            WaterPipe => 1,
            PumpingStation => 15,
            WaterTower => 4,
            WaterTreatment => 25,
            Dump => 6,
            Recycling => 15,
            Incinerator => 25,
            BusStop => 3,
            TramStop => 5,
            MetroStation => 20,
            Airport => 80,
            Seaport => 40,
            HighSchool => 30,
            University => 70,
            Stadium => 60,
            Mall => 20,
            Museum => 20,
            ModernArtMuseum => 25,
            OperaHouse => 45,
            ArchaeologyMuseum => 20,
            SolarPlant => 5,
            FusionPlant => 200,
            WindTurbine => 2,
            Waterworks => 20,
            SewageOutfall => 2,
            Wetland => 2,
            ResortHotel => 40,
            ObservationTower => 25,
            AmusementPark => 80,
            MayorsOffice => 20,
            CityHall => 40,
            NeighbourhoodOffice => 8,
            Landmark => 10,
        }
    }

    /// Cost to bulldoze one tile carrying this code at the given level.
    pub const fn destroy_cost(self, level: u8) -> u32 {
        use StructureCode::*;
        let level = level as u32;
        match self {
            Residential | Commercial => 2 * (level + 1),
            Industrial => 3 * (level + 1),
            Park => 10,
            PowerLine | WaterPipe => 1,
            Road | Flora => 4,
            PumpingStation | WaterTower | WaterTreatment | Dump | Recycling | Incinerator => 200,
            Part | CoalPlant | FireDept | PoliceDept | Hospital | School | Station | Harbour => 200,
            NuclearPlant => 800,
            BusStop | TramStop => 20,
            MetroStation => 200,
            Airport | Seaport | University => 400,
            HighSchool => 200,
            Stadium => 400,
            Mall => 400,
            Museum => 200,
            ModernArtMuseum => 200,
            OperaHouse => 400,
            ArchaeologyMuseum => 200,
            SolarPlant => 100,
            FusionPlant => 2000,
            WindTurbine => 40,
            Waterworks => 200,
            SewageOutfall => 50,
            Wetland => 50,
            ResortHotel => 300,
            ObservationTower => 200,
            AmusementPark => 500,
            MayorsOffice => 200,
            CityHall => 300,
            NeighbourhoodOffice => 100,
            Landmark => 200,
            Test => 0,
        }
    }
}

/// Broad structure family, used by the legacy save format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum StructureType {
    Undefined = 0,
    Residence,
    Commerce,
    Industry,
    Water,
    Electricity,
    Gas,
    Government,
    Path,
    Tree,
    Vehicle,
}

/// Index of a 3D model in the asset catalog (legacy `OPENCITY_GRAPHIC_CODE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GraphicCode(pub u16);

impl GraphicCode {
    pub const EMPTY: Self = Self(0);
    pub const TEST_BUILDING: Self = Self(1);
    pub const RES_ZONE0: Self = Self(10);
    pub const COM_ZONE0: Self = Self(20);
    pub const IND_ZONE0: Self = Self(30);
    /// First of 15 road pieces, see [`path_graphic`].
    pub const ROAD_BASE: Self = Self(150);
    /// First of 15 power line pieces, see [`path_graphic`].
    pub const ELINE_BASE: Self = Self(170);
    pub const EPLANT_COAL: Self = Self(300);
    pub const EPLANT_NUCLEAR: Self = Self(303);
    pub const EPLANT_SOLAR: Self = Self(304);
    pub const EPLANT_FUSION: Self = Self(305);
    pub const AMUSEMENT_PARK: Self = Self(348);
    pub const MAYORS_OFFICE: Self = Self(351);
    pub const CITY_HALL: Self = Self(352);
    pub const NEIGHBOURHOOD_OFFICE: Self = Self(353);
    pub const OBSERVATION_TOWER: Self = Self(347);
    pub const RESORT_HOTEL: Self = Self(346);
    pub const WETLAND: Self = Self(378);
    pub const SEWAGE_OUTFALL: Self = Self(377);
    pub const WATERWORKS: Self = Self(376);
    pub const EPLANT_WIND: Self = Self(306);
    pub const PARK0: Self = Self(320);
    pub const TREE_BEGIN: Self = Self(330);
    pub const TREE_END: Self = Self(334);
    pub const FIRE_DEPT: Self = Self(350);
    pub const POLICE_DEPT: Self = Self(360);
    pub const HOSPITAL_DEPT: Self = Self(370);
    pub const EDUCATION_DEPT: Self = Self(390);
    pub const HIGH_SCHOOL: Self = Self(391);
    /// The 5 x 4 university built before 0.2.58 (saves keep it).
    pub const UNIVERSITY_OLD: Self = Self(392);
    /// The university campus, 7 x 5.
    pub const UNIVERSITY: Self = Self(393);
    pub const STADIUM: Self = Self(340);
    pub const MALL: Self = Self(341);
    pub const MUSEUM: Self = Self(342);
    pub const MODERN_ART_MUSEUM: Self = Self(343);
    pub const OPERA_HOUSE: Self = Self(344);
    pub const ARCHAEOLOGY_MUSEUM: Self = Self(345);
    pub const RAIL_STATION: Self = Self(395);
    pub const HARBOUR: Self = Self(396);
    /// Surface pipe pieces of 0.2.33 (pipes now run underground, unseen).
    pub const PIPE_BASE: Self = Self(190);
    pub const PUMPING_STATION: Self = Self(380);
    pub const WATER_TOWER: Self = Self(381);
    pub const WATER_TREATMENT: Self = Self(382);
    pub const DUMP: Self = Self(383);
    pub const RECYCLING: Self = Self(384);
    pub const INCINERATOR: Self = Self(385);
    pub const BUS_STOP: Self = Self(386);
    pub const TRAM_STOP: Self = Self(387);
    pub const METRO_STATION: Self = Self(388);
    pub const AIRPORT: Self = Self(397);
    pub const SEAPORT: Self = Self(398);
    pub const VEHICLE_STD: Self = Self(400);
    pub const VEHICLE_PICKUP: Self = Self(440);
    pub const VEHICLE_SPORT: Self = Self(441);
    /// A tent: where a plot starts in city builder mode (the `tent` unit of
    /// the shipped rules).
    pub const TENT: Self = Self(40);
    /// Kinds of industry and business (0.2.91): farms (41-43), high-tech
    /// works (44-46) and offices (47-49).
    pub const FARM_SMALL: Self = Self(41);
    pub const FARM_DAIRY: Self = Self(42);
    pub const FARM_ARABLE: Self = Self(43);
    pub const TECH_STUDIO: Self = Self(44);
    pub const TECH_PLANT: Self = Self(45);
    pub const TECH_PARK: Self = Self(46);
    pub const OFFICE_SMALL: Self = Self(47);
    pub const OFFICE_BANK: Self = Self(48);
    pub const OFFICE_BLOCK: Self = Self(49);
    /// Landmarks: reward buildings and business deals (0.2.91), 354 to 369.
    pub const LANDMARK: Self = Self(354);
    pub const MAX: u16 = 491;

    pub const fn offset(self, n: u16) -> Self {
        Self(self.0 + n)
    }
}

/// Bit set of path connections.
pub mod connect {
    pub const NORTH: u8 = 1;
    pub const EAST: u8 = 2;
    pub const SOUTH: u8 = 4;
    pub const WEST: u8 = 8;
}

/// Graphic code of a road/power-line piece connected towards `mask`
/// (see [`connect`]). Replaces the 300-line state machine of
/// `PathStructure::AddNeighbour/RemoveNeighbour` with a lookup table that
/// follows the legacy model order (`OC_ROAD_O_N` .. `OC_ROAD_S_N_W_E`).
pub fn path_graphic(base: GraphicCode, mask: u8) -> GraphicCode {
    // index: bit0=N, bit1=E, bit2=S, bit3=W
    const OFFSET: [u16; 16] = [
        0,  // none -> O_N
        0,  // N    -> O_N
        1,  // E    -> O_E
        6,  // N E  -> N_E
        2,  // S    -> O_S
        4,  // N S  -> S_N
        8,  // E S  -> S_E
        10, // N E S -> S_N_E
        3,  // W    -> O_W
        7,  // N W  -> N_W
        5,  // E W  -> W_E
        13, // N E W -> N_W_E
        9,  // S W  -> S_W
        12, // N S W -> S_N_W
        11, // E S W -> S_W_E
        14, // all  -> S_N_W_E
    ];
    base.offset(OFFSET[(mask & 0xF) as usize])
}

/// Cardinal directions on the map grid (`w` grows east, `l` grows south).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub const ALL: [Direction; 4] = [Self::North, Self::East, Self::South, Self::West];

    pub const fn delta(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
        }
    }

    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }

    pub const fn mask(self) -> u8 {
        match self {
            Self::North => connect::NORTH,
            Self::East => connect::EAST,
            Self::South => connect::SOUTH,
            Self::West => connect::WEST,
        }
    }
}

/// Kinds of road. They share the road network (they connect to each other
/// and carry the same traffic) but differ in cost, speed, capacity and width,
/// and in whether buildings can open onto them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadKind {
    /// Modern asphalt city street.
    #[default]
    Street,
    /// Fast, wide, high-capacity road with no access for buildings.
    Highway,
    /// Beaten earth: cheap, slow, narrow.
    DirtRoad,
    /// Cobbled or flagstone street of pre-industrial towns.
    PavedStreet,
    /// Railway track: trains only, fast, no access for buildings. Stations
    /// join it to the streets.
    Rail,
    /// A street with tram tracks: cars use it like a street, and trams run
    /// on it between tram stops.
    Tram,
}

impl RoadKind {
    pub const ALL: [RoadKind; 6] = [RoadKind::Street, RoadKind::Highway, RoadKind::DirtRoad, RoadKind::PavedStreet, RoadKind::Rail, RoadKind::Tram];

    /// Stable identifier (saves, rules, skins).
    pub const fn id(self) -> &'static str {
        match self {
            Self::Street => "street",
            Self::Highway => "highway",
            Self::DirtRoad => "dirt_road",
            Self::PavedStreet => "paved_street",
            Self::Rail => "rail",
            Self::Tram => "tram",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Street => "Street",
            Self::Highway => "Highway",
            Self::DirtRoad => "Dirt road",
            Self::PavedStreet => "Paved street",
            Self::Rail => "Railway",
            Self::Tram => "Tram street",
        }
    }

    /// Cost to build one tile.
    pub const fn build_cost(self) -> u32 {
        match self {
            Self::Street => 5,
            Self::Highway => 25,
            Self::DirtRoad => 1,
            Self::PavedStreet => 3,
            Self::Rail => 20,
            Self::Tram => 15,
        }
    }

    /// Monthly upkeep per tile.
    pub const fn maintenance_cost(self) -> u32 {
        match self {
            Self::Street | Self::PavedStreet => 1,
            Self::Highway | Self::Rail => 4,
            Self::Tram => 2,
            Self::DirtRoad => 0,
        }
    }

    /// Travel speed relative to a street: trips cover `speed` tiles in the
    /// time a street takes for one.
    pub const fn speed(self) -> f32 {
        match self {
            Self::Street | Self::Tram => 1.0,
            Self::Highway => 2.5,
            Self::DirtRoad => 0.5,
            Self::PavedStreet => 0.8,
            Self::Rail => 4.0,
        }
    }

    /// Traffic it carries before slowing down, relative to a street.
    pub const fn capacity(self) -> f32 {
        match self {
            Self::Street | Self::Tram => 1.0,
            Self::Highway => 3.0,
            Self::DirtRoad => 0.4,
            Self::PavedStreet => 0.7,
            Self::Rail => 4.0,
        }
    }

    /// Whether buildings can open onto it (and plots next to it develop).
    pub const fn access(self) -> bool {
        !matches!(self, Self::Highway | Self::Rail)
    }

    /// Whether it is track rather than road: cars never use it, and it is
    /// not part of the street network.
    pub const fn is_rail(self) -> bool {
        matches!(self, Self::Rail)
    }

    /// Lanes, for display.
    pub const fn lanes(self) -> u8 {
        match self {
            Self::Highway => 4,
            Self::DirtRoad | Self::Rail => 1,
            Self::Street | Self::PavedStreet | Self::Tram => 2,
        }
    }

    /// Paved width in tiles, for display (highways spill over their verges).
    pub const fn width(self) -> f32 {
        match self {
            Self::Street | Self::Tram => 1.0,
            Self::Highway => 1.3,
            Self::DirtRoad => 0.5,
            Self::PavedStreet => 0.75,
            Self::Rail => 0.6,
        }
    }

    /// The tool that builds it.
    pub const fn tool(self) -> Tool {
        match self {
            Self::Street => Tool::Road,
            Self::Highway => Tool::Highway,
            Self::DirtRoad => Tool::DirtRoad,
            Self::PavedStreet => Tool::PavedStreet,
            Self::Rail => Tool::Rail,
            Self::Tram => Tool::TramLine,
        }
    }
}

/// Player tools (legacy `OPENCITY_TOOL_CODE`, minus the experimental agents).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    Destroy,
    ZoneResidential,
    ZoneCommercial,
    ZoneIndustrial,
    RaiseTerrain,
    LowerTerrain,
    Road,
    Highway,
    DirtRoad,
    PavedStreet,
    PowerLine,
    CoalPlant,
    NuclearPlant,
    Park,
    Trees,
    FireDept,
    PoliceDept,
    Hospital,
    School,
    TestBuilding,
    Rail,
    Station,
    Harbour,
    Canal,
    WaterPipe,
    PumpingStation,
    WaterTower,
    WaterTreatment,
    Dump,
    Recycling,
    Incinerator,
    TramLine,
    BusStop,
    TramStop,
    MetroLine,
    MetroStation,
    Airport,
    Seaport,
    HighSchool,
    University,
    Stadium,
    Mall,
    Museum,
    ModernArtMuseum,
    OperaHouse,
    ArchaeologyMuseum,
    SolarPlant,
    FusionPlant,
    WindTurbine,
    Waterworks,
    SewageOutfall,
    Wetland,
    ResortHotel,
    ObservationTower,
    AmusementPark,
    MayorsOffice,
    CityHall,
    NeighbourhoodOffice,
    /// Places the building of an earned reward or a signed business deal
    /// (the one picked in the Rewards and deals window, `City::landmark`).
    Landmark,
}

impl Tool {
    pub const ALL: [Tool; 59] = [
        Tool::Destroy,
        Tool::ZoneResidential,
        Tool::ZoneCommercial,
        Tool::ZoneIndustrial,
        Tool::RaiseTerrain,
        Tool::LowerTerrain,
        Tool::Road,
        Tool::Highway,
        Tool::DirtRoad,
        Tool::PavedStreet,
        Tool::PowerLine,
        Tool::CoalPlant,
        Tool::NuclearPlant,
        Tool::Park,
        Tool::Trees,
        Tool::FireDept,
        Tool::PoliceDept,
        Tool::Hospital,
        Tool::School,
        Tool::TestBuilding,
        Tool::Rail,
        Tool::Station,
        Tool::Harbour,
        Tool::Canal,
        Tool::WaterPipe,
        Tool::PumpingStation,
        Tool::WaterTower,
        Tool::WaterTreatment,
        Tool::Dump,
        Tool::Recycling,
        Tool::Incinerator,
        Tool::TramLine,
        Tool::BusStop,
        Tool::TramStop,
        Tool::MetroLine,
        Tool::MetroStation,
        Tool::Airport,
        Tool::Seaport,
        Tool::HighSchool,
        Tool::University,
        Tool::Stadium,
        Tool::Mall,
        Tool::Museum,
        Tool::ModernArtMuseum,
        Tool::OperaHouse,
        Tool::ArchaeologyMuseum,
        Tool::SolarPlant,
        Tool::FusionPlant,
        Tool::WindTurbine,
        Tool::Waterworks,
        Tool::SewageOutfall,
        Tool::Wetland,
        Tool::ResortHotel,
        Tool::ObservationTower,
        Tool::AmusementPark,
        Tool::MayorsOffice,
        Tool::CityHall,
        Tool::NeighbourhoodOffice,
        Tool::Landmark,
    ];

    /// Stable identifier, used by skins and GeoJSON rules.
    pub const fn id(self) -> &'static str {
        match self {
            Tool::Destroy => "bulldozer",
            Tool::ZoneResidential => "residential",
            Tool::ZoneCommercial => "commercial",
            Tool::ZoneIndustrial => "industrial",
            Tool::RaiseTerrain => "raise",
            Tool::LowerTerrain => "lower",
            Tool::Road => "road",
            Tool::Highway => "highway",
            Tool::DirtRoad => "dirt_road",
            Tool::PavedStreet => "paved_street",
            Tool::PowerLine => "power_line",
            Tool::CoalPlant => "coal_plant",
            Tool::NuclearPlant => "nuclear_plant",
            Tool::Park => "park",
            Tool::Trees => "trees",
            Tool::FireDept => "fire_station",
            Tool::PoliceDept => "police",
            Tool::Hospital => "hospital",
            Tool::School => "school",
            Tool::TestBuilding => "test_building",
            Tool::Rail => "rail",
            Tool::Station => "station",
            Tool::Harbour => "harbour",
            Tool::Canal => "canal",
            Tool::WaterPipe => "water_pipe",
            Tool::PumpingStation => "pumping_station",
            Tool::WaterTower => "water_tower",
            Tool::WaterTreatment => "water_treatment",
            Tool::Dump => "dump",
            Tool::Recycling => "recycling",
            Tool::Incinerator => "incinerator",
            Tool::TramLine => "tram",
            Tool::BusStop => "bus_stop",
            Tool::TramStop => "tram_stop",
            Tool::MetroLine => "metro",
            Tool::MetroStation => "metro_station",
            Tool::Airport => "airport",
            Tool::Seaport => "seaport",
            Tool::HighSchool => "high_school",
            Tool::University => "university",
            Tool::Stadium => "stadium",
            Tool::Mall => "mall",
            Tool::Museum => "museum",
            Tool::ModernArtMuseum => "modern_art_museum",
            Tool::OperaHouse => "opera_house",
            Tool::ArchaeologyMuseum => "archaeology_museum",
            Tool::SolarPlant => "solar_plant",
            Tool::FusionPlant => "fusion_plant",
            Tool::WindTurbine => "wind_turbine",
            Tool::Waterworks => "waterworks",
            Tool::SewageOutfall => "sewage_outfall",
            Tool::Wetland => "wetland",
            Tool::ResortHotel => "resort_hotel",
            Tool::ObservationTower => "observation_tower",
            Tool::AmusementPark => "amusement_park",
            Tool::MayorsOffice => "mayors_office",
            Tool::CityHall => "city_hall",
            Tool::NeighbourhoodOffice => "neighbourhood_office",
            Tool::Landmark => "landmark",
        }
    }

    /// Structure this tool builds, if any.
    pub const fn structure(self) -> Option<StructureCode> {
        use StructureCode as S;
        Some(match self {
            Tool::ZoneResidential => S::Residential,
            Tool::ZoneCommercial => S::Commercial,
            Tool::ZoneIndustrial => S::Industrial,
            Tool::Road | Tool::Highway | Tool::DirtRoad | Tool::PavedStreet | Tool::Rail | Tool::TramLine => S::Road,
            Tool::PowerLine => S::PowerLine,
            Tool::CoalPlant => S::CoalPlant,
            Tool::NuclearPlant => S::NuclearPlant,
            Tool::Park => S::Park,
            Tool::Trees => S::Flora,
            Tool::FireDept => S::FireDept,
            Tool::PoliceDept => S::PoliceDept,
            Tool::Hospital => S::Hospital,
            Tool::School => S::School,
            Tool::TestBuilding => S::Test,
            Tool::Station => S::Station,
            Tool::Harbour => S::Harbour,
            Tool::WaterPipe => S::WaterPipe,
            Tool::PumpingStation => S::PumpingStation,
            Tool::WaterTower => S::WaterTower,
            Tool::WaterTreatment => S::WaterTreatment,
            Tool::Dump => S::Dump,
            Tool::Recycling => S::Recycling,
            Tool::Incinerator => S::Incinerator,
            Tool::BusStop => S::BusStop,
            Tool::TramStop => S::TramStop,
            Tool::MetroStation => S::MetroStation,
            Tool::Airport => S::Airport,
            Tool::Seaport => S::Seaport,
            Tool::HighSchool => S::HighSchool,
            Tool::University => S::University,
            Tool::Stadium => S::Stadium,
            Tool::Mall => S::Mall,
            Tool::Museum => S::Museum,
            Tool::ModernArtMuseum => S::ModernArtMuseum,
            Tool::OperaHouse => S::OperaHouse,
            Tool::ArchaeologyMuseum => S::ArchaeologyMuseum,
            Tool::SolarPlant => S::SolarPlant,
            Tool::FusionPlant => S::FusionPlant,
            Tool::WindTurbine => S::WindTurbine,
            Tool::Waterworks => S::Waterworks,
            Tool::SewageOutfall => S::SewageOutfall,
            Tool::Wetland => S::Wetland,
            Tool::ResortHotel => S::ResortHotel,
            Tool::ObservationTower => S::ObservationTower,
            Tool::AmusementPark => S::AmusementPark,
            Tool::MayorsOffice => S::MayorsOffice,
            Tool::CityHall => S::CityHall,
            Tool::NeighbourhoodOffice => S::NeighbourhoodOffice,
            Tool::Landmark => S::Landmark,
            // Metro tunnels run underground, under whatever stands there.
            Tool::Destroy | Tool::RaiseTerrain | Tool::LowerTerrain | Tool::Canal | Tool::MetroLine => return None,
        })
    }

    /// The kind of road a road tool lays.
    pub const fn road_kind(self) -> Option<RoadKind> {
        Some(match self {
            Tool::Road => RoadKind::Street,
            Tool::Highway => RoadKind::Highway,
            Tool::DirtRoad => RoadKind::DirtRoad,
            Tool::PavedStreet => RoadKind::PavedStreet,
            Tool::Rail => RoadKind::Rail,
            Tool::TramLine => RoadKind::Tram,
            _ => return None,
        })
    }

    /// Whether the tool acts on a dragged rectangle (vs. a single anchor tile).
    pub const fn is_area(self) -> bool {
        match self.structure() {
            Some(s) => !s.is_block(),
            None => matches!(self, Tool::Destroy | Tool::Canal | Tool::MetroLine),
        }
    }

    pub const fn sound(self) -> Sound {
        match self {
            Tool::Destroy => Sound::Destroy,
            Tool::ZoneResidential | Tool::ZoneCommercial | Tool::ZoneIndustrial => Sound::Zone,
            Tool::RaiseTerrain | Tool::LowerTerrain | Tool::Canal => Sound::Terrain,
            Tool::Road | Tool::Highway | Tool::DirtRoad | Tool::PavedStreet | Tool::Rail | Tool::TramLine => Sound::Road,
            Tool::PowerLine => Sound::PowerLine,
            Tool::Park | Tool::Trees => Sound::Park,
            _ => Sound::Plant,
        }
    }
}

/// Sound effects the game can request (legacy `OPENCITY_SOUND_EFFECT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Destroy,
    PowerLine,
    Plant,
    Park,
    Zone,
    Road,
    Terrain,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_table_matches_legacy_order() {
        use connect::*;
        let b = GraphicCode::ROAD_BASE;
        assert_eq!(path_graphic(b, 0), GraphicCode(150));
        assert_eq!(path_graphic(b, EAST), GraphicCode(151));
        assert_eq!(path_graphic(b, SOUTH), GraphicCode(152));
        assert_eq!(path_graphic(b, WEST), GraphicCode(153));
        assert_eq!(path_graphic(b, NORTH | SOUTH), GraphicCode(154));
        assert_eq!(path_graphic(b, WEST | EAST), GraphicCode(155));
        assert_eq!(path_graphic(b, NORTH | EAST), GraphicCode(156));
        assert_eq!(path_graphic(b, NORTH | WEST), GraphicCode(157));
        assert_eq!(path_graphic(b, SOUTH | EAST), GraphicCode(158));
        assert_eq!(path_graphic(b, SOUTH | WEST), GraphicCode(159));
        assert_eq!(path_graphic(b, SOUTH | NORTH | EAST), GraphicCode(160));
        assert_eq!(path_graphic(b, SOUTH | WEST | EAST), GraphicCode(161));
        assert_eq!(path_graphic(b, SOUTH | NORTH | WEST), GraphicCode(162));
        assert_eq!(path_graphic(b, NORTH | WEST | EAST), GraphicCode(163));
        assert_eq!(path_graphic(b, 15), GraphicCode(164));
    }

    #[test]
    fn road_kinds_have_tools_and_ids() {
        for k in RoadKind::ALL {
            assert_eq!(k.tool().road_kind(), Some(k));
            assert_eq!(RoadKind::from_id(k.id()), Some(k));
            assert_eq!(k.tool().structure(), Some(StructureCode::Road));
        }
        assert!(!RoadKind::Highway.access() && RoadKind::DirtRoad.access());
    }

    #[test]
    fn legacy_ids_round_trip() {
        for id in 0..100 {
            if let Some(code) = StructureCode::from_legacy_id(id) {
                assert_eq!(code.legacy_id(), id);
            }
        }
    }
}
