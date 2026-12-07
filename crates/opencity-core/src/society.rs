//! Society: wealth classes and desirability, demand caps, commuting, and the
//! age, schooling and health of the people (docs/RULES.md#society).
//!
//! Each is a **mechanic** a city plays with or without ([`Mechanics`]), and
//! each is described by the rules: `[[class]]` and `[classes]`, `[[cap]]`,
//! `[commute]` and `[cohorts]`. A city whose mechanics are all off (every
//! save made before they existed) runs exactly as before: the engine asks
//! nothing of this module.

use std::collections::BTreeMap;

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::{
    glassbox::GlassBox,
    layer::{BuildingLayer, Rect},
    rules::{structure_code, Bound, Ruleset, Transport},
    Direction, StructureCode, Terrain,
};

// ------------------------------------------------------------------ rules

/// A wealth class (`[[class]]`): homes and jobs come in classes, each with
/// its own demand, taxes, needs and taste in places.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Colour of the class on maps and charts.
    #[serde(default = "default_class_colour")]
    pub colour: [f32; 3],
    /// Its part of what a zone's demand does not tell apart by class (the
    /// base demand, policies, resources nobody sends by class).
    #[serde(default = "one")]
    pub share: f32,
    /// Factors on what its buildings make, by resource (`{ taxes = 1.8 }`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub produce: BTreeMap<String, f32>,
    /// Factors on what its buildings need, by resource.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub needs: BTreeMap<String, f32>,
    /// Map conditions its buildings need on top of their unit's: each unmet
    /// one halves satisfaction. Society maps (`people.schooling`) count too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub requires: BTreeMap<String, Bound>,
    /// How it scores a place, by zone id: a weight per term (`base`, a map
    /// layer, `people.commute`, `people.schooling`, `people.health`,
    /// `workforce`, `customers`). See [`ClassRules::scale`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub desirability: BTreeMap<String, BTreeMap<String, f32>>,
    /// How strongly its taxes bite: a factor on each tax's demand and
    /// satisfaction per point.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub tax_sensitivity: f32,
}

fn default_class_colour() -> [f32; 3] {
    [0.8, 0.8, 0.8]
}
fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// How classes settle and move (`[classes]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClassRules {
    /// Agent resources that jobs take only from homes of their own class
    /// (`["workers"]`: a firm of a class hires people of that class).
    /// Services, which have no class, take any.
    pub matched: Vec<String>,
    /// Jobs also take people of richer classes (after their own) when
    /// their own are short: the educated can do simpler work.
    pub overqualified: bool,
    /// The share of a job's places that poorer people may fill when its
    /// own class (and richer) are short (0: none).
    pub underqualified: f32,
    /// Zones whose buildings have a class (empty: every zone).
    pub zones: Vec<String>,
    /// The value of a desirability term that counts as full (1). Layers
    /// default to their `max`, `people.commute` to `[commute] max`, the
    /// people's schooling and health to 100.
    pub scale: BTreeMap<String, f32>,
    /// Desirability (0 to 1) a class needs to settle on a plot.
    pub settle: f32,
    /// How much more than `settle` a richer class must find a plot to move
    /// in (gentrify).
    pub margin: f32,
    /// Checks in a row before a building changes class.
    pub patience: u32,
    /// Ticks between checks.
    pub every: u32,
}

impl Default for ClassRules {
    fn default() -> Self {
        Self {
            matched: Vec::new(),
            overqualified: true,
            underqualified: 0.0,
            zones: Vec::new(),
            scale: BTreeMap::new(),
            settle: 0.35,
            margin: 0.1,
            patience: 6,
            every: 25,
        }
    }
}

impl ClassRules {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A demand cap (`[[cap]]`): a zone (or some of its classes) stops growing
/// at `base` until amenities lift it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapDef {
    pub id: String,
    pub name: String,
    pub zones: Vec<String>,
    /// Classes it applies to (empty: all). Caps naming classes are left out
    /// when a city plays without classes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    /// What it measures: a resource the zone's buildings make (residents) or
    /// need (workers, i.e. jobs). Left out: residents for the zone making
    /// the population, jobs for the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<String>,
    /// What the zone may hold with nothing that lifts the cap.
    pub base: f32,
    /// How much each working building of a unit lifts it (times its
    /// satisfaction), by unit id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lifts: BTreeMap<String, f32>,
    /// How much each connection to the neighbours (a road or railway
    /// leaving the map) lifts it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub connections: f32,
    /// What to do about it, for the news window.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub advice: String,
    /// Kinds of industry or business it holds (with `[[branch]]`): it
    /// then holds those alone, the buildings of all of them together.
    /// Without kinds it holds its whole zones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<String>,
    /// Its `base` when it holds the kinds it names (fewer buildings than
    /// the whole zone); left out, `base`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branches_base: Option<f32>,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Commuting (`[commute]`): how long the trips of a resource take, and
/// whether people walk when it is quicker than driving.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommuteDef {
    /// The agent resource whose trips are commutes (workers).
    pub resource: String,
    /// Minutes a street tile of trip takes.
    #[serde(default = "default_minutes")]
    pub minutes: f32,
    /// Minutes shown at full colour, and the worst for desirability.
    #[serde(default = "default_commute_max")]
    pub max: f32,
    /// Speed on foot, in street speeds (0: nobody chooses to walk).
    #[serde(default)]
    pub walk: f32,
    /// Street tiles' worth of time lost getting the car out and parking it.
    #[serde(default)]
    pub park: f32,
}

fn default_minutes() -> f32 {
    2.0
}
fn default_commute_max() -> f32 {
    60.0
}

/// Age, schooling and health of the people (`[cohorts]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CohortDef {
    /// Ticks in a year.
    pub year: u32,
    /// Ticks between steps.
    pub every: u32,
    /// Shares of children, adults and elderly among newcomers.
    pub start: [f32; 3],
    /// Years of childhood, and of working life.
    pub childhood: f32,
    pub working: f32,
    /// Life expectancy at health 0 and at health 100.
    pub life: [f32; 2],
    /// Children born per adult and year.
    pub births: f32,
    /// Share of the people who move house each year (to and from town).
    pub turnover: f32,
    /// Schooling (0 to 100) of the people who move in.
    pub newcomers: f32,
    /// How far the schooling of the people moving in follows the city's
    /// own when it is higher (0: always `newcomers`; 1: the city's):
    /// schooled towns draw schooled people.
    pub follow: f32,
    /// How fast adults learn at college: the share of the gap to what
    /// the colleges around can teach, closed in a year.
    pub study: f32,
    /// Map layer of school coverage (full at the layer's `max`).
    pub schooling: String,
    /// Map layer of health care coverage.
    pub care: String,
    /// Health (0 to 100) lost where a map layer is at its `max`, by layer.
    pub air: BTreeMap<String, f32>,
    /// Health with no care at all.
    pub base_health: f32,
    /// The resource homes make that is their working people (workers).
    pub workers: String,
    /// Share of the elderly who still work.
    pub elderly_work: f32,
}

impl Default for CohortDef {
    fn default() -> Self {
        Self {
            year: 1200,
            every: 20,
            start: [0.22, 0.62, 0.16],
            childhood: 18.0,
            working: 45.0,
            life: [62.0, 86.0],
            births: 0.025,
            turnover: 0.06,
            newcomers: 25.0,
            follow: 0.0,
            study: 0.25,
            schooling: "education".into(),
            care: "health".into(),
            air: BTreeMap::new(),
            base_health: 35.0,
            workers: "workers".into(),
            elderly_work: 0.2,
        }
    }
}

/// Which mechanics a city plays with. Saves made before they existed load
/// with all of them off and play exactly as before; the ones added in
/// 0.2.91 are written only when on, so a 0.2.90 save comes back unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mechanics {
    /// Wealth classes, with desirability per class.
    pub classes: bool,
    /// Demand caps lifted by amenities.
    pub caps: bool,
    /// Commute times, and walking when it is quicker.
    pub commute: bool,
    /// Age, schooling and health of the people.
    pub cohorts: bool,
    /// Kinds of industry and business (`[[branch]]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub branches: bool,
    /// Deals with the neighbouring towns of a region (power, water, rubbish).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deals: bool,
    /// Reward buildings and business deals (`[[reward]]`, `[[deal]]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rewards: bool,
    /// Jails: police hold the criminals they catch (`[jails]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub jails: bool,
    /// Fire risk per building (`[fire_risk]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fire: bool,
    /// Ageing utilities that need refurbishing (`[ageing]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ageing: bool,
    /// Historic buildings that are never redeveloped (`[preservation]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub preservation: bool,
}

impl Mechanics {
    pub const ALL: Mechanics = Mechanics {
        classes: true,
        caps: true,
        commute: true,
        cohorts: true,
        branches: true,
        deals: true,
        rewards: true,
        jails: true,
        fire: true,
        ageing: true,
        preservation: true,
    };
    /// What a new city plays with: every mechanic but ageing utilities,
    /// which a player switches on when they want the upkeep (⚙ Mechanics).
    pub const NEW_CITY: Mechanics = Mechanics { ageing: false, ..Mechanics::ALL };
    pub const NAMES: [&'static str; 11] = ["classes", "caps", "commute", "cohorts", "branches", "deals", "rewards", "jails", "fire", "ageing", "preservation"];

    pub fn is_off(&self) -> bool {
        *self == Mechanics::default()
    }

    /// Whether any of the society mechanics of 0.2.90 (or kinds of
    /// industry) is on: what needs the society maps and tick figures.
    pub fn society(&self) -> bool {
        self.classes || self.caps || self.commute || self.cohorts || self.branches
    }

    /// Both on.
    pub fn and(self, o: Mechanics) -> Mechanics {
        Mechanics {
            classes: self.classes && o.classes,
            caps: self.caps && o.caps,
            commute: self.commute && o.commute,
            cohorts: self.cohorts && o.cohorts,
            branches: self.branches && o.branches,
            deals: self.deals && o.deals,
            rewards: self.rewards && o.rewards,
            jails: self.jails && o.jails,
            fire: self.fire && o.fire,
            ageing: self.ageing && o.ageing,
            preservation: self.preservation && o.preservation,
        }
    }

    pub fn get(&self, name: &str) -> bool {
        match name {
            "classes" => self.classes,
            "caps" => self.caps,
            "commute" => self.commute,
            "cohorts" => self.cohorts,
            "branches" => self.branches,
            "deals" => self.deals,
            "rewards" => self.rewards,
            "jails" => self.jails,
            "fire" => self.fire,
            "ageing" => self.ageing,
            "preservation" => self.preservation,
            _ => false,
        }
    }

    pub fn set(&mut self, name: &str, on: bool) {
        match name {
            "classes" => self.classes = on,
            "caps" => self.caps = on,
            "commute" => self.commute = on,
            "cohorts" => self.cohorts = on,
            "branches" => self.branches = on,
            "deals" => self.deals = on,
            "rewards" => self.rewards = on,
            "jails" => self.jails = on,
            "fire" => self.fire = on,
            "ageing" => self.ageing = on,
            "preservation" => self.preservation = on,
            _ => {}
        }
    }

    /// What a mechanic is called in menus.
    pub fn label(name: &str) -> &'static str {
        match name {
            "classes" => "Wealth classes",
            "caps" => "Demand caps",
            "commute" => "Commute times",
            "cohorts" => "Education, health and age",
            "branches" => "Kinds of industry and business",
            "deals" => "Deals with the neighbours",
            "rewards" => "Rewards and business deals",
            "jails" => "Jails",
            "fire" => "Fire risk",
            "ageing" => "Ageing utilities",
            "preservation" => "Historic preservation",
            _ => "",
        }
    }

    /// `all`, `default` (a new city's: all but ageing), `none`, or a list
    /// such as `classes,commute` (`default,ageing` adds to the default).
    pub fn parse(text: &str) -> Result<Mechanics, String> {
        let mut m = Mechanics::default();
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            match part {
                "all" => m = Mechanics::ALL,
                "default" => m = Mechanics::NEW_CITY,
                "none" => m = Mechanics::default(),
                p if Self::NAMES.contains(&p) => m.set(p, true),
                p => return Err(format!("unknown mechanic {p:?} (all, default, none, {})", Self::NAMES.join(", "))),
            }
        }
        Ok(m)
    }

    /// The ones on, by name, joined.
    pub fn list(&self) -> String {
        let on: Vec<&str> = Self::NAMES.into_iter().filter(|n| self.get(n)).collect();
        if on.is_empty() {
            "none".into()
        } else {
            on.join(",")
        }
    }
}

/// Teaching seats by age group (`teaches` on a unit).
pub const TEACH_GROUPS: [&str; 3] = ["children", "adults", "all"];

/// Whether a name is a society map rather than a map layer: what the
/// people are like where they live (`people.commute`, `people.schooling`,
/// `people.health`) and how much each class wants a place (`desire.<id>`).
pub fn is_society_map(id: &str) -> bool {
    matches!(id, "people.commute" | "people.schooling" | "people.health") || id.starts_with("desire.")
}

impl Ruleset {
    /// The mechanics these rules describe.
    pub fn supports(&self) -> Mechanics {
        Mechanics {
            classes: !self.classes.is_empty(),
            caps: !self.caps.is_empty(),
            commute: self.commute.is_some(),
            cohorts: self.cohorts.is_some(),
            branches: !self.branches.is_empty(),
            deals: self.neighbour_deals.is_some(),
            rewards: !self.rewards.is_empty() || !self.business.is_empty(),
            jails: self.jails.is_some(),
            fire: self.fire_risk.is_some(),
            ageing: self.ageing.is_some(),
            preservation: self.preservation.is_some(),
        }
    }

    pub fn class(&self, id: &str) -> Option<usize> {
        self.classes.iter().position(|c| c.id == id)
    }

    /// Whether the buildings of a zone have a class.
    pub fn classed_zone(&self, zone: usize) -> bool {
        !self.classes.is_empty() && (self.class_rules.zones.is_empty() || self.class_rules.zones.contains(&self.zones[zone].id))
    }

    /// A map layer or a society map these rules can have.
    pub fn knows_map(&self, id: &str) -> bool {
        self.layer(id).is_some()
            || match id.strip_prefix("desire.") {
                Some(c) => self.class(c).is_some() || self.branch(c).is_some(),
                None => is_society_map(id),
            }
    }

    /// The resource a cap counts in a zone.
    pub fn cap_measure(&self, cap: &CapDef, zone: usize) -> Option<usize> {
        if let Some(r) = &cap.counts {
            return self.resource(r);
        }
        let pop = self.population.as_deref().and_then(|p| self.resource(p));
        let makes_people = pop.is_some_and(|p| {
            let id = &self.resources[p].id;
            self.zones[zone].densities.iter().flat_map(|d| &d.units).any(|u| self.unit(u).is_some_and(|u| self.units[u].produce.contains_key(id)))
        });
        if makes_people {
            return pop;
        }
        let jobs =
            self.people.as_ref().and_then(|p| p.workers.clone()).or_else(|| self.class_rules.matched.first().cloned()).unwrap_or_else(|| "workers".into());
        self.resource(&jobs)
    }

    /// Checks the society sections (called by `validate`).
    pub(crate) fn validate_society(&self) -> Result<(), String> {
        let resource = |r: &str, what: &str| if self.resource(r).is_some() { Ok(()) } else { Err(format!("{what}: unknown resource {r}")) };
        if self.classes.len() > 8 {
            return Err("at most 8 classes".into());
        }
        for (i, c) in self.classes.iter().enumerate() {
            let at = format!("class {}", c.id);
            if self.classes[..i].iter().any(|o| o.id == c.id) {
                return Err(format!("{at}: defined twice"));
            }
            for r in c.produce.keys().chain(c.needs.keys()) {
                resource(r, &at)?;
            }
            if c.produce.values().chain(c.needs.values()).any(|v| !v.is_finite() || *v < 0.0)
                || c.share.is_nan()
                || c.share < 0.0
                || c.tax_sensitivity.is_nan()
                || c.tax_sensitivity < 0.0
            {
                return Err(format!("{at}: factors cannot be negative"));
            }
            if let Some(m) = c.requires.keys().find(|m| !self.knows_map(m)) {
                return Err(format!("{at}: requires unknown map {m}"));
            }
            for (z, terms) in &c.desirability {
                if !self.zones.iter().any(|x| &x.id == z) {
                    return Err(format!("{at}: desirability for unknown zone {z}"));
                }
                if let Some(t) = terms.keys().find(|t| !self.desirability_term(t)) {
                    return Err(format!("{at}: unknown desirability term {t}"));
                }
            }
        }
        let cr = &self.class_rules;
        for r in &cr.matched {
            resource(r, "classes")?;
            if self.resources[self.resource(r).unwrap()].transport != Transport::Agents {
                return Err(format!("classes: {r} must travel by agents to be matched"));
            }
        }
        if let Some(z) = cr.zones.iter().find(|z| !self.zones.iter().any(|x| &x.id == *z)) {
            return Err(format!("classes: unknown zone {z}"));
        }
        if let Some(t) = cr.scale.keys().find(|t| !self.desirability_term(t)) {
            return Err(format!("classes: scale of unknown term {t}"));
        }
        for cap in &self.caps {
            let at = format!("cap {}", cap.id);
            if let Some(z) = cap.zones.iter().find(|z| !self.zones.iter().any(|x| &x.id == *z)) {
                return Err(format!("{at}: unknown zone {z}"));
            }
            if let Some(c) = cap.classes.iter().find(|c| self.class(c).is_none()) {
                return Err(format!("{at}: unknown class {c}"));
            }
            if let Some(u) = cap.lifts.keys().find(|u| self.unit(u).is_none()) {
                return Err(format!("{at}: unknown unit {u}"));
            }
            if let Some(r) = &cap.counts {
                resource(r, &at)?;
            }
            if cap.branches_base.is_some_and(|b| !(b.is_finite() && b >= 0.0)) {
                return Err(format!("{at}: branches_base must be 0 or more"));
            }
        }
        if let Some(c) = &self.commute {
            resource(&c.resource, "commute")?;
            if self.resources[self.resource(&c.resource).unwrap()].transport != Transport::Agents {
                return Err(format!("commute: {} must travel by agents", c.resource));
            }
            if !(c.minutes > 0.0 && c.max > 0.0 && c.walk >= 0.0 && c.park >= 0.0) {
                return Err("commute: numbers out of range".into());
            }
        }
        if let Some(c) = &self.cohorts {
            for l in [&c.schooling, &c.care].into_iter().chain(c.air.keys()) {
                if self.layer(l).is_none() {
                    return Err(format!("cohorts: unknown layer {l}"));
                }
            }
            resource(&c.workers, "cohorts")?;
            if c.year == 0 || c.every == 0 || c.childhood <= 0.0 || c.working <= 0.0 || c.life[1] <= c.childhood + c.working {
                return Err("cohorts: numbers out of range".into());
            }
        }
        for u in &self.units {
            if let Some(g) = u.teaches.keys().find(|g| !TEACH_GROUPS.contains(&g.as_str())) {
                return Err(format!("unit {}: teaches unknown group {g} (children, adults, all)", u.id));
            }
        }
        Ok(())
    }

    pub(crate) fn desirability_term(&self, t: &str) -> bool {
        matches!(t, "base" | "waterside" | "workforce" | "customers" | "people.commute" | "people.schooling" | "people.health") || self.layer(t).is_some()
    }
}

// ------------------------------------------------------------------ state

/// The people of a home: their ages, schooling and health.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Folk {
    /// Shares of the residents who are children, adults and elderly.
    pub ages: [f32; 3],
    /// Schooling of the children and of the adults, 0 to 100.
    pub schooling: [f32; 2],
    /// Health, 0 to 100.
    pub health: f32,
}

/// The cap a zone's demand (of one class) meets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CapStatus {
    /// The cap that binds (index into the rules' caps), if any applies.
    pub cap: Option<usize>,
    /// What the zone may hold, and what it holds.
    pub limit: f32,
    pub size: f32,
    /// The share of positive demand left (1: not capped, 0: at the cap).
    pub factor: f32,
}

/// City-wide figures of the society mechanics, for panels and graphs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SocietyStats {
    /// Residents and jobs by class.
    pub residents: Vec<f32>,
    pub jobs: Vec<f32>,
    /// Buildings by zone and class.
    pub buildings: Vec<Vec<u32>>,
    /// Children, adults and elderly.
    pub cohorts: [f32; 3],
    /// Mean schooling of the children and of the adults, and mean health.
    pub schooling: [f32; 2],
    pub health: f32,
    /// Life expectancy at birth, in years.
    pub life: f32,
    /// School places for children and for adults, against the people of
    /// those ages, and hospital places against everyone (0..1, 1: enough).
    pub seats: [f32; 3],
    /// Average commute, in minutes, and the share of commuters by mode
    /// (see [`MODES`]).
    pub commute: f32,
    pub modes: [f32; MODES.len()],
    /// Connections to the neighbours: roads and railways off the map.
    pub connections: u32,
    /// Buildings and jobs by kind of industry or business.
    pub branch_buildings: Vec<u32>,
    pub branch_jobs: Vec<f32>,
    /// Buildings that turned over to another kind since the city opened.
    pub turned: u32,
}

/// How people commute, as counted in [`SocietyStats::modes`].
pub const MODES: [&str; 8] = ["By car", "By highway", "By train", "By boat", "By tram", "By bus", "By metro", "On foot"];

/// The society mechanics' state in a city.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Society {
    /// Tax rates set per class, by tax id (one per class).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub class_taxes: BTreeMap<String, Vec<f32>>,
    /// Demand by zone and class, smoothed (before caps). Without classes,
    /// one per zone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_demand: Vec<Vec<f32>>,
    /// The same after the caps: what decides growth.
    #[serde(skip)]
    pub capped: Vec<Vec<f32>>,
    /// The cap each zone and class meets.
    #[serde(skip)]
    pub caps: Vec<Vec<CapStatus>>,
    /// Maps worked out from the city every few ticks (see
    /// [`is_society_map`]), by id.
    #[serde(skip)]
    pub maps: BTreeMap<String, Vec<f32>>,
    /// The desirability maps again, by class index (quick to read).
    #[serde(skip)]
    pub desire: Vec<Vec<f32>>,
    #[serde(skip)]
    pub stats: SocietyStats,
    /// Demand by kind of industry or business, smoothed (before caps).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branch_demand: Vec<f32>,
    /// The same after the caps that name kinds.
    #[serde(skip)]
    pub branch_capped: Vec<f32>,
    #[serde(skip)]
    pub branch_caps: Vec<CapStatus>,
    /// The desirability maps of the kinds, by kind index.
    #[serde(skip)]
    pub branch_desire: Vec<Vec<f32>>,
    /// What each cap allows this tick (by cap index).
    #[serde(skip)]
    pub cap_limits: Vec<f32>,
}

impl Society {
    pub fn is_empty(&self) -> bool {
        self.class_taxes.is_empty() && self.class_demand.is_empty() && self.branch_demand.is_empty()
    }
}

/// A map shown in View > Data layer next to the rules' layers.
#[derive(Clone, Debug, PartialEq)]
pub struct SocietyMap {
    pub id: String,
    pub name: String,
    pub colour: [f32; 3],
    /// Drawn on zoned land only (where people live and work).
    pub zoned: bool,
    /// The values shown with no colour and at full colour.
    pub min: f32,
    pub max: f32,
    /// A map of categories: value `k` (from 1) is drawn in colour `k - 1`.
    pub palette: Vec<[f32; 3]>,
}

/// What View > Data layer draws: a layer of the rules or a society map.
pub struct Overlay<'a> {
    pub colour: [f32; 3],
    /// The values shown with no colour and at full colour.
    pub min: f32,
    pub max: f32,
    pub values: &'a [f32],
    /// Drawn on zoned land only.
    pub zoned: bool,
    /// A map of categories: value `k` (from 1) is drawn in colour `k - 1`.
    pub palette: Vec<[f32; 3]>,
}

/// Ticks between two workings-out of the society maps.
const MAP_EVERY: u64 = 10;
/// Share of the cap below it where demand starts to fall.
pub(crate) const CAP_SOFT: f32 = 0.15;
/// The trip modes of [`MODES`], as the agent step numbers them.
pub(crate) const WALK: usize = 7;

/// What the society mechanics need during one tick (built by
/// [`GlassBox::society_begin`]): factors by class and unit, and what the
/// tick adds up by class.
pub(crate) struct Tickwise {
    pub on: Mechanics,
    /// Jobs take richer people when their own class is short, and poorer
    /// ones for this share of their places.
    pub overqualified: bool,
    pub underqualified: f32,
    /// Zone of each unit of the rules.
    pub unit_zone: Vec<Option<usize>>,
    pub nclass: usize,
    /// Class of each unit of the tick, in its order.
    pub class_of: Vec<Option<u8>>,
    /// Factors on production and needs, by class and resource.
    pub produce: Vec<Vec<f32>>,
    pub needs: Vec<Vec<f32>>,
    /// Agent resources (roots) jobs take by class.
    pub matched: Vec<bool>,
    /// The workforce of each unit (a factor on `workers`).
    pub workforce: Vec<f32>,
    pub workers: Option<usize>,
    /// The commuting resource (root), and walking and parking.
    pub commute: Option<usize>,
    pub walk: f32,
    pub park: f32,
    /// Made, lacking and left over this tick, by class (one more row for
    /// buildings without a class) and resource.
    pub produced: Vec<Vec<f32>>,
    pub unmet: Vec<Vec<f32>>,
    pub undelivered: Vec<Vec<f32>>,
    /// Trip time (street tiles) and amount of commutes, by unit.
    pub trips: Vec<(f32, f32)>,
    /// Commuters by mode.
    pub modes: [f32; MODES.len()],
    /// Kind of industry or business of each unit of the tick.
    pub branch_of: Vec<Option<u8>>,
}

impl Tickwise {
    fn off(units: usize) -> Self {
        Tickwise {
            on: Mechanics::default(),
            overqualified: false,
            underqualified: 0.0,
            unit_zone: Vec::new(),
            nclass: 0,
            class_of: vec![None; units],
            produce: Vec::new(),
            needs: Vec::new(),
            matched: Vec::new(),
            workforce: Vec::new(),
            workers: None,
            commute: None,
            walk: 0.0,
            park: 0.0,
            produced: Vec::new(),
            unmet: Vec::new(),
            undelivered: Vec::new(),
            trips: Vec::new(),
            modes: [0.0; MODES.len()],
            branch_of: Vec::new(),
        }
    }

    /// Row of the class balances for a unit.
    pub fn row(&self, i: usize) -> usize {
        self.class_of[i].map_or(self.nclass, |c| c as usize)
    }

    /// Factor on what unit `i` makes of resource `ri` (a kind of `root`).
    pub fn made(&self, i: usize, ri: usize, root: usize) -> f32 {
        let mut f = 1.0;
        if let Some(c) = self.class_of[i] {
            let p = &self.produce[c as usize];
            f *= if p[ri] != 1.0 { p[ri] } else { p[root] };
        }
        if self.workers == Some(root) {
            f *= self.workforce[i];
        }
        f
    }

    /// Bucket key of a sender of `root` for the agent step: its class when
    /// jobs take that resource by class.
    pub fn sender_key(&self, i: usize, root: usize) -> u8 {
        if self.on.classes && self.matched.get(root).copied().unwrap_or(false) {
            self.class_of[i].map_or(0, |c| c + 1)
        } else {
            0
        }
    }

    /// The bucket keys a receiver may take `root` from.
    pub fn receiver_keys(&self, i: usize, root: usize) -> std::ops::Range<u8> {
        if !(self.on.classes && self.matched.get(root).copied().unwrap_or(false)) {
            return 0..1;
        }
        match self.class_of[i] {
            Some(c) if self.overqualified => c + 1..self.nclass as u8 + 1,
            Some(c) => c + 1..c + 2,
            None => 0..self.nclass as u8 + 1,
        }
    }

    /// The bucket keys a receiver searches for `root`, nearest first, and
    /// for jobs that hire by class the first key of its own class and the
    /// most of its need poorer people may fill: (keys, Some((own, cap))).
    pub fn search(&self, i: usize, root: usize, need: f32) -> (std::ops::Range<u8>, Option<(u8, f32)>) {
        match self.class_of[i] {
            Some(c) if c > 0 && self.underqualified > 0.0 && self.on.classes && self.matched.get(root).copied().unwrap_or(false) => {
                let top = if self.overqualified { self.nclass as u8 + 1 } else { c + 2 };
                (1..top, Some((c + 1, need * self.underqualified)))
            }
            _ => (self.receiver_keys(i, root), None),
        }
    }

    /// Notes a commute: `take` people from unit `s` to unit `i`, a trip of
    /// `time` street tiles by mode `how`.
    pub fn commuted(&mut self, s: usize, i: usize, take: f32, time: f32, how: usize) {
        for u in [s, i] {
            self.trips[u].0 += take * time;
            self.trips[u].1 += take;
        }
        if let Some(m) = self.modes.get_mut(how) {
            *m += take;
        }
    }
}

// ------------------------------------------------------------------ engine

impl GlassBox {
    /// The mechanics in play: those switched on that the rules describe.
    pub fn on(&self, rules: &Ruleset) -> Mechanics {
        self.mechanics.and(rules.supports())
    }

    /// Switches mechanics on or off.
    pub fn set_mechanics(&mut self, m: Mechanics) {
        self.mechanics = m;
        let rules = self.rules().cloned();
        if let Some(r) = rules {
            if !self.on(&r).classes && !self.on(&r).caps {
                self.society.class_demand.clear();
                self.society.capped.clear();
                self.society.caps.clear();
            }
            if !self.on(&r).branches {
                self.society.branch_demand.clear();
                self.society.branch_capped.clear();
                self.society.branch_caps.clear();
            }
        }
        self.society.maps.clear();
        self.society.desire.clear();
        self.society.branch_desire.clear();
        self.society.stats = SocietyStats::default();
    }

    /// The value of a map layer or a society map at a tile (by index).
    /// `None` for a society map not worked out (its mechanic is off): a
    /// condition on it holds.
    pub fn map_at(&self, rules: &Ruleset, id: &str, i: usize) -> Option<f32> {
        match rules.layer(id) {
            Some(li) => self.layers.get(li).and_then(|v| v.get(i)).copied(),
            None => self.society.maps.get(id).or_else(|| self.civic.maps.get(id)).and_then(|m| m.get(i)).copied(),
        }
    }

    /// The class of the building at an origin tile, when classes are on.
    pub fn class_at(&self, rules: &Ruleset, w: u32, l: u32, width: u32) -> Option<usize> {
        self.on(rules).classes.then(|| self.units.get(&(l * width + w))?.class.map(|c| c as usize)).flatten().filter(|&c| c < rules.classes.len())
    }

    /// The demand that decides growth in a zone: of one class, or (without
    /// a class) the most any class has, after the caps.
    pub fn wants(&self, rules: &Ruleset, zone: usize, class: Option<usize>) -> f32 {
        let on = self.on(rules);
        if !(on.classes || on.caps) {
            return self.demand[zone];
        }
        let Some(row) = self.society.capped.get(zone).filter(|r| !r.is_empty()) else { return self.demand[zone] };
        match class {
            Some(c) if on.classes => row.get(c).copied().unwrap_or(0.0),
            _ => row.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        }
    }

    /// A tax's rate for one class (the tax's own rate until set).
    pub fn class_tax_rate(&self, rules: &Ruleset, tax: &str, class: usize) -> f32 {
        self.society.class_taxes.get(tax).and_then(|v| v.get(class)).copied().unwrap_or_else(|| self.tax_rate(rules, tax))
    }

    /// Sets a tax's rate for one class, within its range.
    pub fn set_class_tax_rate(&mut self, tax: &str, class: usize, rate: f32) -> bool {
        let Some(rules) = self.rules().cloned() else { return false };
        let Some(t) = rules.tax(tax) else { return false };
        if class >= rules.classes.len() {
            return false;
        }
        let rate = if rate.is_finite() { rate.clamp(t.range[0], t.range[1]) } else { t.rate };
        let current: Vec<f32> = (0..rules.classes.len()).map(|c| self.class_tax_rate(&rules, tax, c)).collect();
        let v = self.society.class_taxes.entry(tax.to_string()).or_insert(current);
        v.resize(rules.classes.len(), t.rate);
        v[class] = rate;
        if v.iter().all(|r| (r - t.rate).abs() < 1e-4) {
            self.society.class_taxes.remove(tax);
        }
        true
    }

    /// Share of the written amount a building of `class` in `zone` makes
    /// of `resource` under the class's tax rates.
    pub(crate) fn class_tax_factor(&self, rules: &Ruleset, zone: Option<usize>, resource: &str, class: usize) -> f32 {
        let mut f = 1.0;
        for t in rules.taxes.iter().filter(|t| t.resource == resource && crate::glassbox::taxes_zone(t, rules, zone)) {
            f *= self.class_tax_rate(rules, &t.id, class) / t.rate;
        }
        f
    }

    /// The maps the society mechanics in play add to View > Data layer.
    pub fn society_maps(&self, rules: &Ruleset) -> Vec<SocietyMap> {
        let on = self.on(rules);
        let mut v = Vec::new();
        if on.classes {
            for c in &rules.classes {
                v.push(SocietyMap {
                    id: format!("desire.{}", c.id),
                    name: format!("Desirability: {}", c.name),
                    colour: c.colour,
                    zoned: true,
                    min: 0.25,
                    max: 1.0,
                    palette: Vec::new(),
                });
            }
        }
        if on.commute {
            let max = rules.commute.as_ref().map_or(60.0, |c| c.max);
            v.push(SocietyMap {
                id: "people.commute".into(),
                name: "Commute time".into(),
                colour: [0.95, 0.45, 0.2],
                zoned: true,
                min: 0.0,
                max,
                palette: Vec::new(),
            });
        }
        if on.cohorts {
            let gradient = |id: &str, name: &str, colour: [f32; 3]| SocietyMap {
                id: id.into(),
                name: name.into(),
                colour,
                zoned: true,
                min: 0.0,
                max: 100.0,
                palette: Vec::new(),
            };
            v.push(gradient("people.schooling", "Schooling", [0.35, 0.55, 1.0]));
            v.push(gradient("people.health", "Health of the people", [0.3, 0.9, 0.55]));
        }
        if on.branches {
            v.push(SocietyMap {
                id: "branches".into(),
                name: "Kinds of industry and business".into(),
                colour: [1.0, 1.0, 1.0],
                zoned: true,
                min: 0.0,
                max: 1.0,
                palette: rules.branches.iter().map(|b| b.colour).collect(),
            });
            for b in &rules.branches {
                v.push(SocietyMap {
                    id: format!("desire.{}", b.id),
                    name: format!("Desirability: {}", b.name),
                    colour: b.colour,
                    zoned: true,
                    min: 0.25,
                    max: 1.0,
                    palette: Vec::new(),
                });
            }
        }
        self.civic_maps(rules, &mut v);
        v
    }

    /// What View > Data layer draws for an overlay index: a map layer of
    /// the rules, or (after them) a society map: (colour, the values shown
    /// with no colour and at full colour, values, zoned land only).
    pub fn overlay(&self, rules: &Ruleset, idx: usize) -> Option<Overlay<'_>> {
        if let Some(def) = rules.layers.get(idx) {
            return Some(Overlay {
                colour: def.colour,
                min: 0.0,
                max: def.max.max(1e-3),
                values: self.layers.get(idx)?.as_slice(),
                zoned: false,
                palette: Vec::new(),
            });
        }
        let m = self.society_maps(rules).into_iter().nth(idx - rules.layers.len())?;
        let values = self.society.maps.get(&m.id).or_else(|| self.civic.maps.get(&m.id))?.as_slice();
        Some(Overlay { colour: m.colour, min: m.min, max: m.max.max(m.min + 1e-3), values, zoned: m.zoned, palette: m.palette })
    }

    /// Works the society maps out now (they are otherwise every few ticks).
    pub fn refresh_society(&mut self, layer: &BuildingLayer, terrain: &Terrain) {
        if let Some(rules) = self.rules().cloned() {
            if let Some(c) = rules.cohorts.as_ref().filter(|_| self.on(&rules).cohorts) {
                let units: Vec<((u32, u32), usize, Rect)> = layer
                    .structures()
                    .filter_map(|(p, s)| Some((p, s.unit? as usize, Rect::sized(p.0, p.1, 1, 1))))
                    .filter(|u| u.1 < rules.units.len())
                    .collect();
                self.age_people(&rules, c, &units, layer.width(), false);
            }
            if self.on(&rules).society() {
                self.work_out_maps(&rules, layer, terrain);
            }
            self.refresh_civic(&rules, layer);
        }
    }

    /// Prepares a tick: the class of each unit (a building that has none
    /// yet gets the one that wants its place most), and its factors.
    pub(crate) fn society_begin(&mut self, rules: &Ruleset, layer: &BuildingLayer, terrain: &Terrain, units: &[((u32, u32), usize, Rect)]) -> Tickwise {
        let mut tw = Tickwise::off(units.len());
        let on = self.on(rules);
        tw.on = on;
        if !on.society() {
            return tw;
        }
        let nres = rules.resources.len();
        let width = layer.width();
        if self.society.maps.is_empty() {
            self.work_out_maps(rules, layer, terrain);
        }
        tw.unit_zone = rules.units.iter().map(|u| rules.zone_of_unit(&u.id)).collect();
        // Kinds of industry and business first: they say who works there.
        if on.branches {
            tw.branch_of = self.assign_branches(rules, units, &tw.unit_zone, width);
        }
        let unit_zone = &tw.unit_zone;
        if on.classes {
            let n = rules.classes.len();
            tw.nclass = n;
            tw.overqualified = rules.class_rules.overqualified;
            tw.underqualified = rules.class_rules.underqualified.clamp(0.0, 1.0);
            let factors = |m: &BTreeMap<String, f32>| -> Vec<f32> {
                let mut f = vec![1.0; nres];
                for (r, v) in m {
                    if let Some(i) = rules.resource(r) {
                        for k in rules.family(i) {
                            f[k] = *v;
                        }
                    }
                }
                f
            };
            tw.produce = rules.classes.iter().map(|c| factors(&c.produce)).collect();
            tw.needs = rules.classes.iter().map(|c| factors(&c.needs)).collect();
            tw.matched = vec![false; nres];
            for r in &rules.class_rules.matched {
                if let Some(i) = rules.resource(r) {
                    tw.matched[rules.root(i)] = true;
                }
            }
            for (i, (p, u, _)) in units.iter().enumerate() {
                let Some(z) = unit_zone[*u].filter(|&z| rules.classed_zone(z)) else { continue };
                let key = p.1 * width + p.0;
                let _ = z;
                let allowed = self.allowed_classes(rules, key);
                let class = match self.units.get(&key).and_then(|st| st.class).filter(|&c| (c as usize) < n && allowed.contains(&(c as usize))) {
                    Some(c) => c,
                    None => {
                        let c = self.best_class(rules, &allowed, key as usize) as u8;
                        if let Some(st) = self.units.get_mut(&key) {
                            st.class = Some(c);
                        }
                        c
                    }
                };
                tw.class_of[i] = Some(class);
            }
            tw.produced = vec![vec![0.0; nres]; n + 1];
            tw.unmet = tw.produced.clone();
            tw.undelivered = tw.produced.clone();
        }
        if let Some(c) = rules.cohorts.as_ref().filter(|_| on.cohorts) {
            tw.workers = rules.resource(&c.workers).map(|r| rules.root(r));
            let base = c.start[1] + c.elderly_work * c.start[2];
            tw.workforce = units
                .iter()
                .map(|(p, _, _)| {
                    self.units.get(&(p.1 * width + p.0)).and_then(|st| st.folk).map_or(1.0, |f| {
                        let hands = (f.ages[1] + c.elderly_work * f.ages[2]) / base.max(1e-3);
                        (hands * (0.8 + 0.4 * f.health / 100.0)).clamp(0.5, 1.5)
                    })
                })
                .collect();
        }
        if let Some(c) = rules.commute.as_ref().filter(|_| on.commute) {
            tw.commute = rules.resource(&c.resource).map(|r| rules.root(r));
            tw.walk = c.walk;
            tw.park = c.park;
            tw.trips = vec![(0.0, 0.0); units.len()];
        }
        tw
    }

    /// The class that wants a place most (by desirability), among those
    /// whose conditions hold there if any does.
    fn best_class(&self, rules: &Ruleset, allowed: &[usize], i: usize) -> usize {
        let any_fits = allowed.iter().any(|&c| self.class_fits(rules, c, i));
        allowed
            .iter()
            .copied()
            .filter(|&c| !any_fits || self.class_fits(rules, c, i))
            .map(|c| (c, self.desire(rules, c, i)))
            .fold((allowed.first().copied().unwrap_or(0), f32::NEG_INFINITY), |best, (c, d)| if d > best.1 + 1e-6 { (c, d) } else { best })
            .0
    }

    /// Whether a class's own map conditions (`requires`) hold at a place.
    pub fn class_fits(&self, rules: &Ruleset, class: usize, i: usize) -> bool {
        rules.classes[class].requires.iter().all(|(m, b)| match self.map_at(rules, m, i) {
            Some(v) => !(b.min.is_some_and(|x| v < x) || b.max.is_some_and(|x| v > x)),
            None => true,
        })
    }

    /// How much a class wants the place at tile index `i` (0..1).
    pub fn desire(&self, _rules: &Ruleset, class: usize, i: usize) -> f32 {
        self.society.desire.get(class).and_then(|m| m.get(i)).copied().unwrap_or(0.5)
    }

    /// Picks the class that builds on an empty plot: among those wanting
    /// to come (demand) that find the place good enough, by how much they
    /// want it. `None`: nobody wants it.
    pub(crate) fn pick_class(&self, rules: &Ruleset, zone: usize, i: usize, allowed: &[usize], rng: &mut impl Rng) -> Option<u8> {
        let settle = rules.class_rules.settle;
        let fit: Vec<(usize, f32)> = allowed
            .iter()
            .copied()
            .filter_map(|c| {
                let d = self.wants(rules, zone, Some(c));
                let want = self.desire(rules, c, i);
                (d > 0.5 && want >= settle && self.class_fits(rules, c, i)).then_some((c, d.min(10.0) * want * want))
            })
            .collect();
        let total: f32 = fit.iter().map(|f| f.1).sum();
        if total <= 0.0 {
            return None;
        }
        let mut x = rng.gen_range(0.0..total);
        for (c, w) in &fit {
            x -= w;
            if x < 0.0 {
                return Some(*c as u8);
            }
        }
        fit.last().map(|f| f.0 as u8)
    }

    /// What the class of a building does to its satisfaction: `(factor,
    /// added)`. Its own map conditions (each unmet one halves it), its tax
    /// rates, and a place no class wants any more.
    pub(crate) fn class_mood(&self, rules: &Ruleset, tw: &Tickwise, n: usize, i: usize, zone: Option<usize>, makes: &dyn Fn(&str) -> bool) -> (f32, f32) {
        let Some(c) = tw.class_of[n].map(|c| c as usize) else { return (1.0, 0.0) };
        let def = &rules.classes[c];
        let mut f = 1.0;
        // A class whose conditions fail here moves out for another (see
        // `drift`); only where no class's conditions hold do they hurt.
        if !(0..rules.classes.len()).any(|k| k != c && self.class_fits(rules, k, i)) {
            for (m, b) in &def.requires {
                if let Some(v) = self.map_at(rules, m, i) {
                    if b.min.is_some_and(|x| v < x) || b.max.is_some_and(|x| v > x) {
                        f *= 0.5;
                    }
                }
            }
        }
        let settle = rules.class_rules.settle;
        let best = (0..rules.classes.len()).filter(|&k| self.class_fits(rules, k, i)).map(|k| self.desire(rules, k, i)).fold(0.0f32, f32::max);
        if best < settle {
            f *= 0.5 + 0.5 * best / settle.max(1e-3);
        }
        let mut add = 0.0;
        for t in rules.taxes.iter().filter(|t| crate::glassbox::taxes_zone(t, rules, zone) && makes(&t.resource)) {
            add += t.mood(self.class_tax_rate(rules, &t.id, c)) * def.tax_sensitivity;
        }
        (f, add)
    }

    /// Ends a tick's share of the society mechanics: commute times, demand
    /// by class and the caps, then (now and then) the maps, buildings
    /// changing class and the people growing up and old.
    pub(crate) fn society_end(&mut self, rules: &Ruleset, layer: &BuildingLayer, terrain: &Terrain, units: &[((u32, u32), usize, Rect)], tw: Tickwise) {
        let on = tw.on;
        if !on.society() {
            return;
        }
        let width = layer.width();
        // Commutes: each building's average trip, smoothed.
        if let (Some(c), Some(_)) = (rules.commute.as_ref(), tw.commute) {
            let (mut time, mut people) = (0.0, 0.0);
            for (n, (p, _, _)) in units.iter().enumerate() {
                let (t, k) = tw.trips[n];
                if k <= 1e-4 {
                    continue;
                }
                let minutes = t / k * c.minutes;
                if let Some(st) = self.units.get_mut(&(p.1 * width + p.0)) {
                    st.commute = if st.commute <= 0.0 { minutes } else { st.commute * 0.9 + minutes * 0.1 };
                }
            }
            for &(t, k) in &tw.trips {
                time += t;
                people += k;
            }
            // Each trip was noted at both ends.
            let s = &mut self.society.stats;
            if people > 0.0 {
                let mean = time / people * c.minutes;
                s.commute = if s.commute <= 0.0 { mean } else { s.commute * 0.95 + mean * 0.05 };
            }
            let all: f32 = tw.modes.iter().sum();
            if all > 0.0 {
                let fresh = s.modes.iter().sum::<f32>() <= 0.0;
                for (m, v) in s.modes.iter_mut().zip(tw.modes) {
                    *m = if fresh { v / all } else { *m * 0.95 + v / all * 0.05 };
                }
            }
        }
        if on.classes || on.caps {
            let t = profile::start();
            self.demand_by_class(rules, layer, units, &tw);
            profile::add("demand by class", t);
        }
        if on.branches {
            let t = profile::start();
            self.demand_by_branch(rules, layer, units, &tw);
            if self.tick % rules.branch_rules.every.max(1) as u64 == 0 {
                self.branch_drift(rules, units, &tw, width);
            }
            profile::add("branches", t);
        }
        if self.tick % MAP_EVERY == 0 {
            let t = profile::start();
            self.work_out_maps(rules, layer, terrain);
            profile::add("maps", t);
        }
        if on.classes && self.tick % rules.class_rules.every.max(1) as u64 == 0 {
            let t = profile::start();
            self.drift(rules, units, &tw.unit_zone, width);
            profile::add("drift", t);
        }
        if let Some(c) = rules.cohorts.as_ref().filter(|_| on.cohorts) {
            if self.tick % c.every.max(1) as u64 == 0 {
                let t = profile::start();
                self.age_people(rules, c, units, width, true);
                profile::add("cohorts", t);
            }
        }
    }

    /// Demand by zone and class: the zone's own terms, with each class's
    /// balances of the resources sent by agents and a share of the rest;
    /// then the caps.
    fn demand_by_class(&mut self, rules: &Ruleset, layer: &BuildingLayer, units: &[((u32, u32), usize, Rect)], tw: &Tickwise) {
        let on = tw.on;
        let n = if on.classes { rules.classes.len() } else { 1 };
        let total_share: f32 = if on.classes { rules.classes.iter().map(|c| c.share).sum::<f32>().max(1e-6) } else { 1.0 };
        let share = |c: usize| if on.classes { rules.classes[c].share / total_share } else { 1.0 };
        let bal = &self.balances;
        let nres = rules.resources.len();
        // Region trade comes after the class balances were made: what the
        // gates brought or took is spread over the classes in proportion.
        let scale = |rows: &Vec<Vec<f32>>, city: &[f32], ri: usize| -> f32 {
            let sum: f32 = rows.iter().map(|r| r[ri]).sum();
            if sum > 1e-6 {
                (city.get(ri).copied().unwrap_or(0.0) / sum).max(0.0)
            } else {
                1.0
            }
        };
        let by_class = |ri: usize| on.classes && ri < nres && rules.resources[rules.root(ri)].transport == Transport::Agents;
        let stances: Vec<&crate::rules::StanceDef> = self.active_stances(rules).collect();
        let mut rows = vec![vec![0.0f32; n]; rules.zones.len()];
        for (zi, z) in rules.zones.iter().enumerate() {
            let classed = on.classes && rules.classed_zone(zi);
            for (c, d) in rows[zi].iter_mut().enumerate() {
                let sh = if classed {
                    share(c)
                } else if c == 0 {
                    1.0
                } else {
                    0.0
                };
                let mut v = sh * z.base_demand;
                for t in &z.demand {
                    let ri = rules.resource(&t.resource).unwrap();
                    let (rows_of, city) = match t.from {
                        crate::rules::DemandSource::Unmet => (&tw.unmet, &bal.unmet),
                        crate::rules::DemandSource::Undelivered => (&tw.undelivered, &bal.undelivered),
                    };
                    let x = if classed && by_class(ri) {
                        let k = scale(rows_of, city, ri);
                        (rows_of[c][ri] + sh * rows_of[rules.classes.len()][ri]) * k
                    } else {
                        sh * city.get(ri).copied().unwrap_or(0.0)
                    };
                    v += t.weight * x;
                }
                for st in &stances {
                    v += sh * st.demand.get(&z.id).copied().unwrap_or(0.0);
                }
                for t in rules.taxes.iter().filter(|t| crate::glassbox::taxes_zone(t, rules, Some(zi))) {
                    v += if classed {
                        t.demand * rules.classes[c].tax_sensitivity * (self.class_tax_rate(rules, &t.id, c) - t.rate)
                    } else {
                        sh * t.demand * (self.tax_rate(rules, &t.id) - t.rate)
                    };
                }
                *d = v;
            }
        }
        let cd = &mut self.society.class_demand;
        if cd.len() != rules.zones.len() || cd.iter().any(|r| r.len() != n) {
            *cd = rows.clone();
        }
        for (old, new) in cd.iter_mut().zip(&rows) {
            for (o, v) in old.iter_mut().zip(new) {
                *o = *o * 0.8 + v * 0.2;
            }
        }
        // What each zone and class holds, by what the caps measure.
        let width = layer.width();
        let mut size: BTreeMap<(usize, usize, usize), f32> = BTreeMap::new();
        let mut stats_res = vec![0.0f32; rules.classes.len()];
        let mut stats_jobs = vec![0.0f32; rules.classes.len()];
        let mut buildings = vec![vec![0u32; rules.classes.len().max(1)]; rules.zones.len()];
        let pop = rules.population.as_deref().and_then(|p| rules.resource(p));
        let jobs = rules.people.as_ref().and_then(|p| p.workers.as_deref()).and_then(|w| rules.resource(w));
        let measures: Vec<Vec<Option<usize>>> = rules.caps.iter().map(|cap| (0..rules.zones.len()).map(|z| rules.cap_measure(cap, z)).collect()).collect();
        let written = |u: usize, class: Option<u8>, r: usize| -> f32 {
            let def = &rules.units[u];
            let id = &rules.resources[r].id;
            let (amount, made) = match (def.produce.get(id), def.needs.get(id)) {
                (Some(a), _) => (*a, true),
                (None, Some(a)) => (*a, false),
                _ => return 0.0,
            };
            let f = class.map_or(1.0, |c| if made { tw.produce[c as usize][r] } else { tw.needs[c as usize][r] });
            amount * f
        };
        let mut lift_units: BTreeMap<usize, f32> = BTreeMap::new();
        for (i, (p, u, _)) in units.iter().enumerate() {
            let class = tw.class_of[i];
            if let Some(z) = tw.unit_zone[*u] {
                let c = class.map_or(0, |c| c as usize);
                if let Some(b) = buildings.get_mut(z).and_then(|r| r.get_mut(c)) {
                    *b += 1;
                }
                for (k, m) in measures.iter().enumerate() {
                    if let Some(r) = m[z] {
                        *size.entry((k, z, c)).or_default() += written(*u, class, r);
                    }
                }
                if let Some(c) = class {
                    if let Some(r) = pop {
                        stats_res[c as usize] += written(*u, class, r);
                    }
                    if let Some(r) = jobs.filter(|&r| rules.units[*u].needs.contains_key(&rules.resources[r].id)) {
                        stats_jobs[c as usize] += written(*u, class, r);
                    }
                }
            }
            let sat = self.units.get(&(p.1 * width + p.0)).map_or(0.0, |st| st.satisfaction);
            *lift_units.entry(*u).or_default() += sat;
        }
        let connections = neighbour_connections(layer);
        let limits: Vec<f32> = rules
            .caps
            .iter()
            .map(|cap| {
                cap.base
                    + cap.lifts.iter().map(|(u, v)| rules.unit(u).and_then(|u| lift_units.get(&u)).copied().unwrap_or(0.0) * v).sum::<f32>()
                    + cap.connections * connections as f32
            })
            .collect();
        self.society.cap_limits.clone_from(&limits);
        let mut capped = vec![vec![0.0f32; n]; rules.zones.len()];
        let mut status = vec![vec![CapStatus::default(); n]; rules.zones.len()];
        for zi in 0..rules.zones.len() {
            for c in 0..n {
                let d = self.society.class_demand[zi][c];
                // The cap that binds most: the least demand left, then the
                // least room (what would bind next).
                let mut best: Option<(f32, f32, usize, f32)> = None;
                if on.caps {
                    for (k, cap) in rules.caps.iter().enumerate() {
                        // Caps naming kinds of business hold those kinds
                        // (see `demand_by_branch`) when the city has them.
                        let by_kind = on.branches && !cap.branches.is_empty() && rules.branched_zone(zi);
                        let applies = !by_kind
                            && cap.zones.contains(&rules.zones[zi].id)
                            && if on.classes && rules.classed_zone(zi) {
                                cap.classes.is_empty() || cap.classes.iter().any(|x| rules.class(x) == Some(c))
                            } else {
                                cap.classes.is_empty()
                            };
                        if !applies {
                            continue;
                        }
                        // A cap naming classes counts those classes alone;
                        // one naming none, the whole zone.
                        let held: f32 = if cap.classes.is_empty() || !on.classes {
                            (0..n).map(|k2| size.get(&(k, zi, k2)).copied().unwrap_or(0.0)).sum()
                        } else {
                            cap.classes.iter().filter_map(|x| rules.class(x)).map(|k2| size.get(&(k, zi, k2)).copied().unwrap_or(0.0)).sum()
                        };
                        let f = ((limits[k] - held) / (limits[k] * CAP_SOFT).max(1.0)).clamp(0.0, 1.0);
                        let room = limits[k] - held;
                        if best.is_none_or(|b| f < b.0 || (f == b.0 && room < b.1)) {
                            best = Some((f, room, k, held));
                        }
                    }
                }
                let st = match best {
                    Some((f, _, k, held)) => CapStatus { cap: Some(k), limit: limits[k], size: held, factor: f },
                    None => CapStatus { cap: None, limit: f32::INFINITY, size: 0.0, factor: 1.0 },
                };
                capped[zi][c] = if d > 0.0 { d * st.factor } else { d };
                status[zi][c] = st;
            }
        }
        self.society.capped = capped;
        self.society.caps = status;
        let s = &mut self.society.stats;
        s.residents = stats_res;
        s.jobs = stats_jobs;
        s.buildings = buildings;
        s.connections = connections;
    }

    /// Works out the society maps: desirability by class, and what the
    /// people are like around each place (commute, schooling, health).
    pub(crate) fn work_out_maps(&mut self, rules: &Ruleset, layer: &BuildingLayer, terrain: &Terrain) {
        let on = self.on(rules);
        let (width, length) = (layer.width(), layer.length());
        let n = (width * length) as usize;
        let cw = width.div_ceil(CELL);
        let cells = (cw * length.div_ceil(CELL)) as usize;
        let cell = |i: usize| ((i as u32 / width / CELL) * cw + (i as u32 % width) / CELL) as usize;
        let pop = rules.population.as_deref().and_then(|p| rules.resource(p));
        // Homes: their people, and what they are like, painted on their
        // footprint and averaged per cell for the places between.
        let mut own: BTreeMap<&str, Vec<f32>> = BTreeMap::new();
        let mut sums: BTreeMap<&str, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
        let wanted: Vec<&str> = [("people.commute", on.commute), ("people.schooling", on.cohorts), ("people.health", on.cohorts)]
            .into_iter()
            .filter(|(_, b)| *b || on.classes || on.branches)
            .map(|(k, _)| k)
            .collect();
        for k in &wanted {
            own.insert(k, vec![f32::NAN; n]);
            sums.insert(k, (vec![0.0; cells], vec![0.0; cells]));
        }
        let classes = rules.classes.len();
        let mut workforce = vec![vec![0.0f32; cells]; classes.max(1)];
        let mut customers = vec![0.0f32; cells];
        let workers = rules.people.as_ref().and_then(|p| p.workers.as_deref()).and_then(|w| rules.resource(w));
        let shoppers = rules.resource("shoppers");
        for ((w, l), s) in layer.structures() {
            let Some(u) = s.unit.map(|u| u as usize).filter(|&u| u < rules.units.len()) else { continue };
            let key = l * width + w;
            let Some(st) = self.units.get(&key) else { continue };
            let def = &rules.units[u];
            let people = pop.map_or(0.0, |r| def.produce.get(&rules.resources[r].id).copied().unwrap_or(0.0));
            let c0 = cell(key as usize);
            if let Some(r) = workers {
                let made = def.produce.get(&rules.resources[r].id).copied().unwrap_or(0.0);
                if made > 0.0 {
                    let c = st.class.map_or(0, |c| c as usize).min(workforce.len() - 1);
                    workforce[c][c0] += made;
                }
            }
            if let Some(r) = shoppers {
                customers[c0] += def.produce.get(&rules.resources[r].id).copied().unwrap_or(0.0);
            }
            if people <= 0.0 {
                continue;
            }
            let values: [(&str, Option<f32>); 3] = [
                ("people.commute", (st.commute > 0.0).then_some(st.commute)),
                ("people.schooling", st.folk.map(|f| f.schooling[1])),
                ("people.health", st.folk.map(|f| f.health)),
            ];
            for (k, v) in values {
                let (Some(v), Some(map)) = (v, own.get_mut(k)) else { continue };
                map[key as usize] = v;
                let (s, wsum) = sums.get_mut(k).unwrap();
                s[c0] += v * people;
                wsum[c0] += people;
            }
        }
        // Tiles a building covers carry the value of its origin.
        for map in own.values_mut() {
            for i in 0..n {
                if map[i].is_nan() {
                    if let Some((ow, ol)) = layer.origin_of(i as u32 % width, i as u32 / width) {
                        let o = (ol * width + ow) as usize;
                        if o != i && !map[o].is_nan() {
                            map[i] = map[o];
                        }
                    }
                }
            }
        }
        let blur = |v: &[f32], r: i64| -> Vec<f32> {
            let ch = length.div_ceil(CELL) as i64;
            let cwi = cw as i64;
            let mut out = vec![0.0; v.len()];
            for cz in 0..ch {
                for cx in 0..cwi {
                    let mut s = 0.0;
                    for dz in -r..=r {
                        for dx in -r..=r {
                            let (x, z) = (cx + dx, cz + dz);
                            if x >= 0 && z >= 0 && x < cwi && z < ch {
                                s += v[(z * cwi + x) as usize];
                            }
                        }
                    }
                    out[(cz * cwi + cx) as usize] = s;
                }
            }
            out
        };
        let mut maps: BTreeMap<String, Vec<f32>> = BTreeMap::new();
        for (k, map) in own {
            let (s, wsum) = &sums[k];
            let (bs, bw) = (blur(s, 1), blur(wsum, 1));
            let city = if wsum.iter().sum::<f32>() > 0.0 { s.iter().sum::<f32>() / wsum.iter().sum::<f32>() } else { f32::NAN };
            let full: Vec<f32> = (0..n)
                .map(|i| {
                    if !map[i].is_nan() {
                        return map[i];
                    }
                    let c = cell(i);
                    if bw[c] > 0.0 {
                        bs[c] / bw[c]
                    } else {
                        city
                    }
                })
                .collect();
            maps.insert(k.to_string(), full);
        }
        // Who is within reach: workers by class and shoppers, a few cells around.
        let reach = rules.resource("workers").map_or(4, |r| (rules.resources[r].max_trip / CELL / 2).max(1) as i64);
        let norm = |v: Vec<f32>| -> Vec<f32> {
            let m = v.iter().copied().fold(0.0f32, f32::max);
            v.into_iter().map(|x| if m > 0.0 { x / m } else { 0.0 }).collect()
        };
        let workforce: Vec<Vec<f32>> = workforce.iter().map(|w| norm(blur(w, reach))).collect();
        let customers = norm(blur(&customers, reach));
        if on.classes || on.branches {
            let waterside = waterside(terrain);
            let residential = rules.zones.iter().position(|z| structure_code(&z.structure) == Some(StructureCode::Residential)).unwrap_or(0);
            let zone_at: Vec<usize> = (0..n)
                .map(|i| {
                    layer
                        .structure_at(i as u32 % width, i as u32 / width)
                        .and_then(|s| s.code.is_zone().then(|| rules.zone_for(s.code)).flatten())
                        .unwrap_or(residential)
                })
                .collect();
            let scale_of = |t: &str| -> f32 {
                if let Some(s) = rules.class_rules.scale.get(t) {
                    return s.max(1e-3);
                }
                match t {
                    "people.commute" => rules.commute.as_ref().map_or(60.0, |c| c.max),
                    "people.schooling" | "people.health" => 100.0,
                    _ => rules.layer(t).map_or(1.0, |l| rules.layers[l].max.max(1e-3)),
                }
            };
            // Terms resolved once: (layer or society map, weight, scale).
            let resolve = |terms: Option<&BTreeMap<String, f32>>| -> Vec<(Term, f32, f32)> {
                terms
                    .into_iter()
                    .flatten()
                    .map(|(t, w)| {
                        let term = match t.as_str() {
                            "base" => Term::Base,
                            "waterside" => Term::Waterside,
                            "workforce" => Term::Workforce,
                            "customers" => Term::Customers,
                            m if is_society_map(m) => Term::Society(m.to_string()),
                            l => Term::Layer(rules.layer(l).unwrap_or(0)),
                        };
                        (term, *w, scale_of(t))
                    })
                    .collect()
            };
            // The desirability of a place from its terms, with the
            // workforce within reach of the classes given.
            let score = |terms: &[(Term, f32, f32)], i: usize, workers: &[usize], maps: &BTreeMap<String, Vec<f32>>| -> f32 {
                let mut v = 0.0;
                for (term, w, s) in terms {
                    let x = match term {
                        Term::Base => 1.0,
                        Term::Waterside => waterside[i],
                        Term::Layer(li) => self.layers[*li][i] / s,
                        Term::Workforce => {
                            if workers.is_empty() {
                                workforce.iter().map(|w| w[cell(i)]).fold(0.0f32, f32::max)
                            } else {
                                workers.iter().map(|&c| workforce[c.min(workforce.len() - 1)][cell(i)]).fold(0.0f32, f32::max)
                            }
                        }
                        Term::Customers => customers[cell(i)],
                        // A map of a mechanic that is off counts as middling.
                        Term::Society(m) => maps.get(m).map_or(0.5, |v| if v[i].is_nan() { 0.5 } else { v[i] / s }),
                    };
                    v += w * x.clamp(0.0, 1.0);
                }
                v.clamp(0.0, 1.0)
            };
            if on.classes {
                for (c, def) in rules.classes.iter().enumerate() {
                    let terms: Vec<Vec<(Term, f32, f32)>> = rules.zones.iter().map(|z| resolve(def.desirability.get(&z.id))).collect();
                    let out: Vec<f32> = (0..n).map(|i| score(&terms[zone_at[i]], i, &[c], &maps)).collect();
                    maps.insert(format!("desire.{}", def.id), out);
                }
            }
            if on.branches {
                let mut kinds = vec![0.0f32; n];
                for (b, def) in rules.branches.iter().enumerate() {
                    let terms = resolve(Some(&def.desirability));
                    let workers: Vec<usize> = if on.classes { def.classes.iter().filter_map(|c| rules.class(c)).collect() } else { Vec::new() };
                    let Some(zone) = rules.zones.iter().position(|z| z.id == def.zone) else { continue };
                    // Scored on the branch's own zone (and on open land).
                    let out: Vec<f32> =
                        (0..n).map(|i| if zone_at[i] == zone || zone_at[i] == residential { score(&terms, i, &workers, &maps) } else { 0.0 }).collect();
                    maps.insert(format!("desire.{}", def.id), out);
                    let _ = b;
                }
                // Which kind stands where, painted over each building.
                for (i, k) in kinds.iter_mut().enumerate() {
                    let Some((ow, ol)) = layer.origin_of(i as u32 % width, i as u32 / width) else { continue };
                    if let Some(b) = self.units.get(&(ol * width + ow)).and_then(|u| u.branch) {
                        *k = b as f32 + 1.0;
                    }
                }
                maps.insert("branches".into(), kinds);
            }
        }
        for m in maps.values_mut() {
            m.iter_mut().filter(|v| v.is_nan()).for_each(|v| *v = 0.0);
        }
        self.society.desire = rules.classes.iter().map(|c| maps.get(&format!("desire.{}", c.id)).cloned().unwrap_or_default()).collect();
        self.society.branch_desire = rules.branches.iter().map(|b| maps.get(&format!("desire.{}", b.id)).cloned().unwrap_or_default()).collect();
        maps.retain(|k, _| match k.as_str() {
            "people.commute" => on.commute,
            "people.schooling" | "people.health" => on.cohorts,
            _ => true,
        });
        self.society.maps = maps;
    }

    /// Buildings change class, slowly: a richer class moves in where it
    /// wants the place enough and wants to come (gentrification); where the
    /// class living there no longer wants it, a poorer one takes over.
    fn drift(&mut self, rules: &Ruleset, units: &[((u32, u32), usize, Rect)], unit_zone: &[Option<usize>], width: u32) {
        let cr = &rules.class_rules;
        let n = rules.classes.len();
        for (p, u, _) in units {
            let Some(z) = unit_zone[*u].filter(|&z| rules.classed_zone(z)) else { continue };
            let key = p.1 * width + p.0;
            let i = key as usize;
            let Some(c) = self.units.get(&key).and_then(|st| st.class).map(|c| c as usize) else { continue };
            // A historic building keeps its class.
            if self.units.get(&key).is_some_and(|st| st.historic) {
                continue;
            }
            // A kind of business hires its own classes only.
            let allowed = self.allowed_classes(rules, key);
            let here = self.desire(rules, c, i);
            let up = c + 1 < n
                && allowed.contains(&(c + 1))
                && self.class_fits(rules, c + 1, i)
                && self.desire(rules, c + 1, i) >= cr.settle + cr.margin
                && self.wants(rules, z, Some(c + 1)) > 0.5;
            let down = c > 0
                && allowed.contains(&(c - 1))
                && (here < cr.settle || !self.class_fits(rules, c, i))
                && self.class_fits(rules, c - 1, i)
                && self.desire(rules, c - 1, i) >= cr.settle;
            // A class that cannot live here at all goes twice as fast.
            let urgent = down && !self.class_fits(rules, c, i);
            let Some(st) = self.units.get_mut(&key) else { continue };
            st.drift = match (up, down) {
                (true, _) => st.drift.saturating_add(1),
                (_, true) => st.drift.saturating_sub(1 + urgent as i8),
                _ => st.drift - st.drift.signum(),
            };
            let patience = cr.patience.clamp(1, 100) as i8;
            if st.drift >= patience {
                st.class = Some(c as u8 + 1);
                st.drift = 0;
            } else if st.drift <= -patience {
                st.class = Some(c as u8 - 1);
                st.drift = 0;
            }
        }
    }

    /// The people grow up, grow old, are born and die; schools teach them
    /// within their places, care keeps them well.
    fn age_people(&mut self, rules: &Ruleset, c: &CohortDef, units: &[((u32, u32), usize, Rect)], width: u32, advance: bool) {
        let pop = rules.population.as_deref().and_then(|p| rules.resource(p));
        let Some(pop) = pop else { return };
        // Not advancing (a refresh): the figures, with no time passing.
        let dt = if advance { c.every as f32 / self.ticks_a_year.unwrap_or(c.year as f32).max(1.0) } else { 0.0 };
        let (school, care) = (rules.layer(&c.schooling), rules.layer(&c.care));
        let full = |li: Option<usize>| li.map_or(10.0, |l| rules.layers[l].max.max(1e-3));
        let air: Vec<(usize, f32, f32)> = c.air.iter().filter_map(|(l, h)| rules.layer(l).map(|li| (li, *h, rules.layers[li].max.max(1e-3)))).collect();
        // Places to learn and be cared for, by how well each building works.
        let mut seats = [0.0f32; 3];
        let mut beds = 0.0;
        let mut homes: Vec<(u32, f32)> = Vec::new();
        for (p, u, _) in units {
            let def = &rules.units[*u];
            let key = p.1 * width + p.0;
            let Some(st) = self.units.get(&key) else { continue };
            let works = st.satisfaction.clamp(0.0, 1.0) * self.funding_of(&def.id).min(1.5);
            for (g, v) in &def.teaches {
                if let Some(k) = TEACH_GROUPS.iter().position(|x| x == g) {
                    seats[k] += v * works;
                }
            }
            beds += def.heals * works;
            let people = st.stock.get(pop).copied().unwrap_or(0.0);
            if people > 0.0 && def.produce.contains_key(&rules.resources[pop].id) {
                homes.push((key, people));
            }
        }
        let mut people = [0.0f32; 3];
        for (key, n) in &homes {
            let f = self.units[key].folk.unwrap_or(Folk { ages: c.start, ..Default::default() });
            for (p, a) in people.iter_mut().zip(f.ages) {
                *p += n * a;
            }
        }
        let everyone: f32 = people.iter().sum();
        let ratio = |s: f32, n: f32| if n > 1e-3 { (s / n).min(1.0) } else { 1.0 };
        let r_children = ratio(seats[0] + seats[2] * 0.5, people[0]);
        let r_adults = ratio(seats[1] + seats[2] * 0.5, people[1] + people[2]);
        let r_care = ratio(beds, everyone);
        // People moving in bring the schooling of the city they come to,
        // as far as `follow` says, when it is higher than `newcomers`.
        let (mut taught, mut grown) = (0.0f32, 0.0f32);
        for (key, n) in &homes {
            if let Some(f) = self.units[key].folk {
                taught += f.schooling[1] * n * (f.ages[1] + f.ages[2]);
                grown += n * (f.ages[1] + f.ages[2]);
            }
        }
        let arriving = if grown > 0.0 { c.newcomers.max(c.newcomers + c.follow * (taught / grown - c.newcomers)) } else { c.newcomers };
        let mut totals = [0.0f32; 3];
        let (mut learn, mut health, mut life, mut weight) = ([0.0f32; 2], 0.0f32, 0.0f32, 0.0f32);
        for (key, n) in homes {
            let i = key as usize;
            let cover = |li: Option<usize>| li.map_or(0.0, |l| (self.layers[l][i] / full(li)).clamp(0.0, 1.0));
            let (cs, cc) = (cover(school), cover(care));
            let dirt: f32 = air.iter().map(|&(li, h, m)| h * (self.layers[li][i] / m).clamp(0.0, 1.0)).sum();
            let st = self.units.get_mut(&key).unwrap();
            let place = Place { schooling: cs * r_children, college: cs * r_adults, care: cc * r_care, dirt, newcomers: arriving };
            let f = grow_older(st.folk.unwrap_or_else(|| Folk { schooling: [arriving; 2], ..newcomers(c) }), c, dt, place);
            let ages = f.ages;
            st.folk = Some(f);
            for (t, a) in totals.iter_mut().zip(ages) {
                *t += n * a;
            }
            learn[0] += f.schooling[0] * n * ages[0];
            learn[1] += f.schooling[1] * n * (ages[1] + ages[2]);
            health += f.health * n;
            life += (c.life[0] + (c.life[1] - c.life[0]) * f.health / 100.0) * n;
            weight += n;
        }
        let s = &mut self.society.stats;
        s.cohorts = totals;
        s.schooling = [learn[0] / totals[0].max(1e-3), learn[1] / (totals[1] + totals[2]).max(1e-3)];
        s.health = health / weight.max(1e-3);
        s.life = life / weight.max(1e-3);
        s.seats = [r_children, r_adults, r_care];
    }

    /// Where a cap holds demand back now: (zone, class, cap, the cap's
    /// status), for zones (and classes) that would grow without it.
    pub fn capped_by(&self, rules: &Ruleset) -> Vec<(usize, Option<usize>, usize, CapStatus)> {
        let on = self.on(rules);
        if !on.caps {
            return Vec::new();
        }
        let mut v = Vec::new();
        for (zi, row) in self.society.caps.iter().enumerate() {
            for (c, st) in row.iter().enumerate() {
                let raw = self.society.class_demand.get(zi).and_then(|r| r.get(c)).copied().unwrap_or(0.0);
                if let Some(k) = st.cap.filter(|_| st.factor < 0.999 && raw > 0.5) {
                    let class = (on.classes && rules.classed_zone(zi)).then_some(c);
                    v.push((zi, class, k, st.clone()));
                }
            }
        }
        v
    }

    /// Series the society mechanics in play add to the graphs.
    pub(crate) fn society_series(&self, rules: &Ruleset, v: &mut Vec<(String, f32)>) {
        self.classes_series(rules, v);
        self.branch_series(rules, v);
        self.civic_series(rules, v);
    }

    fn classes_series(&self, rules: &Ruleset, v: &mut Vec<(String, f32)>) {
        let on = self.on(rules);
        if !on.society() {
            return;
        }
        let s = &self.society.stats;
        if on.classes || on.caps {
            for (zi, z) in rules.zones.iter().enumerate() {
                let Some(row) = self.society.capped.get(zi) else { continue };
                for (c, d) in row.iter().enumerate() {
                    let name = if on.classes && rules.classed_zone(zi) {
                        format!("Demand by class/{}: {}", z.name, rules.classes[c].name)
                    } else {
                        format!("Demand capped/{}", z.name)
                    };
                    if on.classes && !rules.classed_zone(zi) && c > 0 {
                        continue;
                    }
                    v.push((name, *d));
                }
            }
        }
        if on.classes {
            for (c, def) in rules.classes.iter().enumerate() {
                v.push((format!("Classes/{} residents", def.name), s.residents.get(c).copied().unwrap_or(0.0)));
                v.push((format!("Classes/{} jobs", def.name), s.jobs.get(c).copied().unwrap_or(0.0)));
            }
        }
        if on.caps {
            let mut seen = std::collections::BTreeSet::new();
            for row in &self.society.caps {
                for st in row {
                    if let Some(k) = st.cap.filter(|k| seen.insert(*k)) {
                        v.push((format!("Caps/{}", rules.caps[k].name), st.limit));
                    }
                }
            }
        }
        if on.commute {
            v.push(("Commute/Average minutes".into(), s.commute));
            for (m, share) in MODES.iter().zip(s.modes) {
                v.push((format!("Commute/{m} %"), share * 100.0));
            }
        }
        if on.cohorts {
            v.push(("People/Children".into(), s.cohorts[0]));
            v.push(("People/Adults".into(), s.cohorts[1]));
            v.push(("People/Elderly".into(), s.cohorts[2]));
            v.push(("People/Schooling of children".into(), s.schooling[0]));
            v.push(("People/Schooling of adults".into(), s.schooling[1]));
            v.push(("People/Health".into(), s.health));
            v.push(("People/Life expectancy".into(), s.life));
        }
    }
}

/// A desirability term resolved against the rules.
enum Term {
    Base,
    Waterside,
    Layer(usize),
    Workforce,
    Customers,
    Society(String),
}

/// Cells (tiles a side) the society maps average over.
const CELL: u32 = 8;

/// How near the water each tile is: 1 on the shore, falling to 0 seven
/// tiles inland.
pub fn waterside(terrain: &Terrain) -> Vec<f32> {
    let (width, length) = (terrain.width(), terrain.length());
    let mut far = vec![u32::MAX; (width * length) as usize];
    let mut queue = std::collections::VecDeque::new();
    for l in 0..length {
        for w in 0..width {
            if terrain.is_water(w, l) {
                far[(l * width + w) as usize] = 0;
                queue.push_back((w, l));
            }
        }
    }
    while let Some((w, l)) = queue.pop_front() {
        let d = far[(l * width + w) as usize];
        if d >= 7 {
            continue;
        }
        for dir in Direction::ALL {
            let Some((nw, nl)) = terrain.neighbour(w, l, dir) else { continue };
            let j = (nl * width + nw) as usize;
            if far[j] == u32::MAX {
                far[j] = d + 1;
                queue.push_back((nw, nl));
            }
        }
    }
    far.into_iter().map(|d| if d == 0 || d > 7 { 0.0 } else { (8 - d) as f32 / 7.0 }).collect()
}

/// Neighbour connections: roads and railways that leave the map,
/// each run of them along an edge counted once.
pub fn neighbour_connections(layer: &BuildingLayer) -> u32 {
    let (w, l) = (layer.width(), layer.length());
    let way = |x: u32, y: u32| layer.structure_at(x, y).is_some_and(|s| s.code == StructureCode::Road);
    let mut n = 0;
    let mut runs = |tiles: &mut dyn Iterator<Item = (u32, u32)>| {
        let mut inside = false;
        for (x, y) in tiles {
            let on = way(x, y);
            if on && !inside {
                n += 1;
            }
            inside = on;
        }
    };
    runs(&mut (0..w).map(|x| (x, 0)));
    runs(&mut (0..w).map(|x| (x, l - 1)));
    runs(&mut (1..l.saturating_sub(1)).map(|y| (0, y)));
    runs(&mut (1..l.saturating_sub(1)).map(|y| (w - 1, y)));
    n
}

/// What a home's place gives its people: school and college places within
/// reach (0..1: coverage times the share of places to go round), care
/// likewise, the health dirty air takes, and the schooling of the people
/// who move in (0: the rules' `newcomers`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub schooling: f32,
    pub college: f32,
    pub care: f32,
    pub dirt: f32,
    pub newcomers: f32,
}

/// One step (`dt` years) in the life of a home's people: children grow up,
/// adults grow old, the old die and adults have children (the home keeps
/// its size: shares); children learn as far as the place lets them, grown
/// children bring it into the adults, colleges teach adults and people
/// moving house bring their own; care keeps them well, dirty air harms.
pub fn grow_older(mut f: Folk, c: &CohortDef, dt: f32, place: Place) -> Folk {
    let step = |rate: f32| (dt * rate).min(1.0);
    let elderly_years = (c.life[0] + (c.life[1] - c.life[0]) * f.health / 100.0 - c.childhood - c.working).max(1.0);
    let [ch, ad, el] = f.ages;
    let grown = ch * step(1.0 / c.childhood);
    let aged = ad * step(1.0 / c.working);
    let died = el * step(1.0 / elderly_years);
    let born = ad * c.births * dt;
    let mut ages = [ch - grown + born, ad + grown - aged, el + aged - died];
    let sum: f32 = ages.iter().sum::<f32>().max(1e-6);
    ages.iter_mut().for_each(|a| *a /= sum);
    let target = 100.0 * place.schooling;
    f.schooling[0] += (target - f.schooling[0]) * step(0.5);
    if ad + grown > 0.0 {
        f.schooling[1] = (f.schooling[1] * ad + f.schooling[0] * grown) / (ad + grown);
    }
    let college = 100.0 * place.college;
    if college > f.schooling[1] {
        f.schooling[1] += (college - f.schooling[1]) * step(c.study);
    }
    f.schooling[1] += (c.newcomers.max(place.newcomers) - f.schooling[1]) * step(c.turnover);
    let target = (c.base_health + (100.0 - c.base_health) * place.care - place.dirt).clamp(0.0, 100.0);
    f.health += (target - f.health) * step(0.7);
    f.ages = ages;
    f
}

/// The default state of a newly settled home's people.
pub fn newcomers(c: &CohortDef) -> Folk {
    Folk { ages: c.start, schooling: [c.newcomers; 2], health: 50.0 }
}

/// Time spent in parts of the tick, when `CITYSIM_PROFILE` is set (for
/// measuring the cost of the mechanics).
pub mod profile {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::sync::OnceLock;
    use std::time::Instant;

    thread_local! {
        static SPENT: RefCell<BTreeMap<&'static str, f64>> = const { RefCell::new(BTreeMap::new()) };
    }

    pub fn on() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("CITYSIM_PROFILE").is_some())
    }

    /// Starts timing (None when profiling is off).
    pub fn start() -> Option<Instant> {
        on().then(Instant::now)
    }

    /// Adds the time since `t` to a part.
    pub fn add(part: &'static str, t: Option<Instant>) {
        if let Some(t) = t {
            SPENT.with(|s| *s.borrow_mut().entry(part).or_default() += t.elapsed().as_secs_f64());
        }
    }

    /// Time per part so far, in seconds.
    pub fn report() -> Vec<(&'static str, f64)> {
        SPENT.with(|s| s.borrow().iter().map(|(k, v)| (*k, *v)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_settle_where_births_and_deaths_balance() {
        let c = CohortDef::default();
        let mut f = newcomers(&c);
        let place = Place { schooling: 1.0, college: 0.0, care: 1.0, dirt: 0.0, newcomers: 0.0 };
        for _ in 0..400 {
            f = grow_older(f, &c, 0.5, place);
        }
        assert!((f.ages.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        // Stationary: children : adults : elderly = births × childhood : 1 : elderly years / working years.
        let life = c.life[0] + (c.life[1] - c.life[0]) * f.health / 100.0;
        let el = life - c.childhood - c.working;
        let expect = [c.births * c.childhood, 1.0, el / c.working];
        let total: f32 = expect.iter().sum();
        for k in 0..3 {
            assert!((f.ages[k] - expect[k] / total).abs() < 0.03, "{:?} vs {:?}", f.ages, expect.map(|e| e / total));
        }
        // Full care: health near the top; full schools: children near 100,
        // and the adults follow as they grow up.
        assert!(f.health > 95.0, "{}", f.health);
        assert!(f.schooling[0] > 95.0 && f.schooling[1] > 40.0, "{:?}", f.schooling);
    }

    #[test]
    fn schooling_follows_school_places() {
        let c = CohortDef::default();
        let run = |schooling: f32| {
            let mut f = newcomers(&c);
            for _ in 0..80 {
                f = grow_older(f, &c, 0.5, Place { schooling, college: 0.0, care: 0.5, dirt: 0.0, newcomers: 0.0 });
            }
            f.schooling
        };
        let (none, half, full) = (run(0.0), run(0.5), run(1.0));
        assert!(none[0] < 1.0 && (half[0] - 50.0).abs() < 2.0 && full[0] > 98.0, "{none:?} {half:?} {full:?}");
        assert!(none[1] < half[1] && half[1] < full[1], "{none:?} {half:?} {full:?}");
    }

    #[test]
    fn dirty_air_shortens_lives() {
        let c = CohortDef::default();
        let run = |dirt: f32| {
            let mut f = newcomers(&c);
            for _ in 0..40 {
                f = grow_older(f, &c, 0.5, Place { schooling: 0.5, college: 0.0, care: 0.8, dirt, newcomers: 0.0 });
            }
            f
        };
        let (clean, dirty) = (run(0.0), run(30.0));
        assert!(clean.health > dirty.health + 25.0);
        assert!(clean.ages[2] > dirty.ages[2], "the healthy live longer: {:?} {:?}", clean.ages, dirty.ages);
    }

    #[test]
    fn mechanics_parse_and_list() {
        assert_eq!(Mechanics::parse("all").unwrap(), Mechanics::ALL);
        assert_eq!(Mechanics::parse("default").unwrap(), Mechanics::NEW_CITY);
        let new_city = Mechanics::NEW_CITY;
        assert_eq!(new_city.list(), "classes,caps,commute,cohorts,branches,deals,rewards,jails,fire,preservation", "a new city plays without ageing utilities");
        assert_eq!(Mechanics::parse("default,ageing").unwrap(), Mechanics::ALL);
        assert!(Mechanics::parse("none").unwrap().is_off());
        let m = Mechanics::parse("classes, commute").unwrap();
        assert!(m.classes && m.commute && !m.caps && !m.cohorts);
        assert_eq!(m.list(), "classes,commute");
        assert!(Mechanics::parse("wealth").is_err());
    }
}
