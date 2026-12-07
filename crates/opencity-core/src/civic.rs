//! The smaller pieces of running a city (docs/RULES.md#jails-fire-risk-ageing-and-preservation):
//!
//! * **Jails** (`[jails]`): police stations hold the criminals they catch,
//!   up to their cells (`jail` on a unit); a prison adds many. Full jails
//!   make the police less effective against crime.
//! * **Fire risk** (`[fire_risk]`): every building runs its own risk of
//!   fire, by its age, its size, its kind (`fire_risk` on a unit or a
//!   kind of industry) and the fire coverage it has. It decides where
//!   fires break out, how fast they spread and how often they come.
//! * **Ageing utilities** (`[ageing]`): power plants, pumps and the like
//!   wear (`wear` per year), make less as they do, and are refurbished
//!   (a cost) or replaced; the water mains wear too, and leak.
//! * **Historic preservation** (`[preservation]`): a building marked
//!   historic is never redeveloped, and raises the land value around it.
//!
//! Each is a mechanic a city plays with or without: with all of them off
//! (every save made before them) nothing here is asked.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{glassbox::GlassBox, layer::BuildingLayer, rules::Ruleset, society::SocietyMap};

// ------------------------------------------------------------------ rules

/// Jails (`[jails]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JailsDef {
    /// The map of crime the police catch criminals from.
    pub layer: String,
    /// The map of police coverage: where they catch them.
    pub coverage: String,
    /// Criminals caught each tick for each point of crime in the town,
    /// times the share of the town the police cover.
    pub arrests: f32,
    /// Share of those held who have served their time each tick.
    pub release: f32,
    /// How much of their effect on crime the police lose when the jails
    /// are full (0 to 1); they start losing it at `crowded`.
    pub crowding: f32,
    /// Share of the cells taken where the police start to feel it.
    #[serde(default = "default_crowded")]
    pub crowded: f32,
}

fn default_crowded() -> f32 {
    0.8
}

/// Fire risk per building (`[fire_risk]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireRiskDef {
    /// The disaster that is fire (it must destroy and last).
    pub disaster: String,
    /// Added to the risk for each year a building has stood as it is.
    pub age: f32,
    /// Added to the risk for each level above the first.
    pub level: f32,
    /// How much of the risk full fire coverage takes away (0 to 1).
    pub coverage: f32,
    /// The most a building's risk can be (1 is an average new house).
    pub max: f32,
}

/// Ageing utilities (`[ageing]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgeingDef {
    /// Condition lost each year (from 1, new), by unit id.
    pub wear: BTreeMap<String, f32>,
    /// What a unit worn right out still makes: its output falls from 1
    /// at condition 1 to `1 - loss` at condition 0.
    pub loss: f32,
    /// What refurbishing costs, as a share of building it new.
    pub refurbish: f32,
    /// What building a unit costs when the rules do not say
    /// (`build_cost`), for the refurbishing bill.
    #[serde(default = "default_new")]
    pub new: u32,
    /// The water mains: condition lost each year (0: they never wear).
    #[serde(default)]
    pub mains: f32,
    /// The resource the mains carry, and the share of it lost through
    /// leaks when they are worn right out.
    #[serde(default)]
    pub mains_resource: String,
    #[serde(default)]
    pub leaks: f32,
    /// What renewing the mains costs per tile of pipe.
    #[serde(default)]
    pub renew: u32,
    /// The condition at which the news and the advice first warn of a
    /// worn utility (and again at half of it, and a quarter).
    #[serde(default = "default_warn")]
    pub warn: f32,
}

fn default_new() -> u32 {
    2000
}

fn default_warn() -> f32 {
    0.75
}

impl AgeingDef {
    /// The conditions at which the news warns: `warn`, then half way to
    /// nothing, then a quarter of the way.
    pub fn warnings(&self) -> [f32; 3] {
        [self.warn, self.warn * 0.66, self.warn * 0.33]
    }
}

/// Historic buildings (`[preservation]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreservationDef {
    /// What marking a building historic costs, per tile it stands on.
    pub cost: u32,
    /// What a historic building adds to a map around it (a landmark):
    /// `land_value = { amount = 1.5, radius = 4 }`.
    pub emits: BTreeMap<String, crate::rules::Emission>,
}

impl Ruleset {
    pub(crate) fn validate_civic(&self) -> Result<(), String> {
        if let Some(j) = &self.jails {
            for l in [&j.layer, &j.coverage] {
                if self.layer(l).is_none() {
                    return Err(format!("jails: unknown layer {l}"));
                }
            }
            if !(j.arrests >= 0.0 && (0.0..=1.0).contains(&j.release) && (0.0..=1.0).contains(&j.crowding) && (0.0..1.0).contains(&j.crowded)) {
                return Err("jails: numbers out of range".into());
            }
        }
        if let Some(f) = &self.fire_risk {
            if self.disaster(&f.disaster).is_none() {
                return Err(format!("fire_risk: unknown disaster {}", f.disaster));
            }
            if !(f.age >= 0.0 && f.level >= 0.0 && (0.0..=1.0).contains(&f.coverage) && f.max >= 1.0) {
                return Err("fire_risk: numbers out of range".into());
            }
        }
        if let Some(a) = &self.ageing {
            if let Some(u) = a.wear.keys().find(|u| self.unit(u).is_none()) {
                return Err(format!("ageing: unknown unit {u}"));
            }
            if a.wear.values().any(|w| !(0.0..=1.0).contains(w)) || !(0.0..=1.0).contains(&a.loss) || a.refurbish < 0.0 {
                return Err("ageing: numbers out of range".into());
            }
            if a.mains > 0.0 && self.resource(&a.mains_resource).is_none() {
                return Err(format!("ageing: unknown mains resource {}", a.mains_resource));
            }
            if !(0.0..=1.0).contains(&a.mains) || !(0.0..=1.0).contains(&a.leaks) || !(0.0..=1.0).contains(&a.warn) {
                return Err("ageing: mains or warn numbers out of range".into());
            }
        }
        if let Some(p) = &self.preservation {
            if let Some(l) = p.emits.keys().find(|l| self.layer(l).is_none()) {
                return Err(format!("preservation: unknown layer {l}"));
            }
        }
        for u in &self.units {
            if !(u.jail >= 0.0 && u.fire_risk >= 0.0) {
                return Err(format!("unit {}: jail and fire_risk cannot be negative", u.id));
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ state

/// The state of the smaller mechanics in a city.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Civic {
    /// Criminals in the jails.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub held: f32,
    /// Condition of the water mains (`None`: as new).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mains: Option<f32>,
    /// Cells in the jails, criminals caught last tick, and how much of
    /// their effect the police keep.
    #[serde(skip)]
    pub cells: f32,
    #[serde(skip)]
    pub caught: f32,
    #[serde(skip)]
    pub police: f32,
    /// Mean fire risk of the city's buildings (1: a new house).
    #[serde(skip)]
    pub fire: f32,
    /// Maps of these mechanics (fire risk, wear), by id.
    #[serde(skip)]
    pub maps: BTreeMap<String, Vec<f32>>,
    /// Utilities that wore past a warning this tick: the unit's key (or
    /// [`Civic::MAINS`]) and the condition passed, for the news.
    #[serde(skip)]
    pub worn: Vec<(u32, f32)>,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Civic {
    /// The key of the water mains in [`Civic::worn`].
    pub const MAINS: u32 = u32::MAX;

    pub fn is_default(&self) -> bool {
        self.held == 0.0 && self.mains.is_none()
    }
}

/// What the smaller mechanics need during one tick.
#[derive(Clone, Debug, Default)]
pub(crate) struct CivicTick {
    /// Factor on the emissions of jail-keeping units on the crime map.
    pub police: f32,
    /// The crime map, when jails are on.
    pub crime: Option<usize>,
    /// Output factor of each unit of the tick (its condition).
    pub output: Vec<f32>,
    /// Output factor of the units making what the mains carry (leaks).
    pub leaks: f32,
    pub mains_resource: Option<usize>,
}

// ------------------------------------------------------------------ engine

impl GlassBox {
    /// Fire risk of a building (1 is an average new house), by its unit,
    /// its kind, its age, its level and the fire coverage it has.
    pub fn fire_risk(&self, rules: &Ruleset, unit: usize, level: u8, key: u32) -> f32 {
        let Some(f) = rules.fire_risk.as_ref() else { return 1.0 };
        let def = &rules.units[unit];
        let st = self.units.get(&key);
        let years = st.map_or(0.0, |s| s.age as f32) / self.ticks_a_year.unwrap_or(1200.0).max(1.0);
        let kind = st.and_then(|s| s.branch).and_then(|b| rules.branches.get(b as usize)).map_or(1.0, |b| b.fire_risk);
        let cover = rules
            .disaster(&f.disaster)
            .and_then(|d| Some((rules.layer(d.protection.as_deref()?)?, d.full)))
            .map_or(0.0, |(li, full)| (self.layers[li].get(key as usize).copied().unwrap_or(0.0) / full.max(1e-3)).clamp(0.0, 1.0));
        let risk = def.fire_risk * kind * (1.0 + f.age * years) * (1.0 + f.level * level.saturating_sub(1) as f32) * (1.0 - f.coverage * cover);
        risk.clamp(0.05, f.max)
    }

    /// Prepares the smaller mechanics for a tick: the police's strength
    /// with the jails as they are, each unit's condition.
    pub(crate) fn civic_begin(&mut self, rules: &Ruleset, units: &[((u32, u32), usize, crate::layer::Rect)], width: u32) -> CivicTick {
        let on = self.on(rules);
        let mut ct = CivicTick { police: 1.0, leaks: 1.0, ..Default::default() };
        if let (true, Some(j)) = (on.jails, rules.jails.as_ref()) {
            ct.crime = rules.layer(&j.layer);
            let full = if self.civic.cells > 0.0 {
                self.civic.held / self.civic.cells
            } else if self.civic.held > 0.0 {
                1.0
            } else {
                0.0
            };
            let over = ((full - j.crowded) / (1.0 - j.crowded).max(1e-3)).clamp(0.0, 1.0);
            ct.police = 1.0 - j.crowding * over;
            self.civic.police = ct.police;
        }
        if let (true, Some(a)) = (on.ageing, rules.ageing.as_ref()) {
            ct.output = units
                .iter()
                .map(|(p, _, _)| {
                    let c = self.units.get(&(p.1 * width + p.0)).and_then(|st| st.condition).unwrap_or(1.0);
                    1.0 - a.loss * (1.0 - c)
                })
                .collect();
            if a.mains > 0.0 {
                ct.mains_resource = rules.resource(&a.mains_resource);
                ct.leaks = 1.0 - a.leaks * (1.0 - self.civic.mains.unwrap_or(1.0));
            }
        }
        ct
    }

    /// Ends a tick of the smaller mechanics: the police catch criminals
    /// and some go free, utilities wear.
    pub(crate) fn civic_end(&mut self, rules: &Ruleset, units: &[((u32, u32), usize, crate::layer::Rect)], width: u32) {
        let on = self.on(rules);
        let per_year = 1.0 / self.ticks_a_year.unwrap_or(1200.0).max(1.0);
        if let (true, Some(j)) = (on.jails, rules.jails.as_ref()) {
            let (Some(crime), Some(cover)) = (rules.layer(&j.layer), rules.layer(&j.coverage)) else { return };
            let full = rules.layers[cover].max.max(1e-3);
            let mut cells = 0.0;
            for (p, u, _) in units {
                let def = &rules.units[*u];
                if def.jail > 0.0 {
                    let works = self.units.get(&(p.1 * width + p.0)).map_or(0.0, |st| st.satisfaction.clamp(0.0, 1.0));
                    cells += def.jail * (0.5 + 0.5 * works);
                }
            }
            // Crime anywhere, caught as far as the police cover the town
            // (where they are, there is little left to catch).
            let n = self.layers[cover].len().max(1) as f32;
            let reach = self.layers[cover].iter().map(|p| (p / full).clamp(0.0, 1.0)).sum::<f32>() / n;
            let caught = self.layers[crime].iter().sum::<f32>() * reach * j.arrests * self.civic.police.max(0.2);
            let room = (cells - self.civic.held).max(0.0);
            self.civic.held = (self.civic.held + caught.min(room)) * (1.0 - j.release);
            if self.civic.held < 1e-3 {
                self.civic.held = 0.0;
            }
            self.civic.cells = cells;
            self.civic.caught = caught;
        }
        self.civic.worn.clear();
        if let (true, Some(a)) = (on.ageing, rules.ageing.as_ref()) {
            let warnings = a.warnings();
            let passed = |before: f32, after: f32| warnings.iter().copied().find(|&t| before > t && after <= t);
            for (p, u, _) in units {
                let Some(w) = a.wear.get(&rules.units[*u].id) else { continue };
                let key = p.1 * width + p.0;
                if let Some(st) = self.units.get_mut(&key) {
                    let before = st.condition.unwrap_or(1.0);
                    let after = (before - w * per_year).max(0.0);
                    st.condition = Some(after);
                    if let Some(t) = passed(before, after) {
                        self.civic.worn.push((key, t));
                    }
                }
            }
            if a.mains > 0.0 {
                let before = self.civic.mains.unwrap_or(1.0);
                let after = (before - a.mains * per_year).max(0.0);
                self.civic.mains = Some(after);
                if let Some(t) = passed(before, after) {
                    self.civic.worn.push((Civic::MAINS, t));
                }
            }
        }
    }

    /// Works out the maps of the smaller mechanics (fire risk, wear).
    pub fn refresh_civic(&mut self, rules: &Ruleset, layer: &BuildingLayer) {
        let on = self.on(rules);
        self.civic.maps.clear();
        let width = layer.width();
        let n = (width * layer.length()) as usize;
        let paint = |values: &mut Vec<f32>, pick: &dyn Fn(u32, &crate::layer::Structure) -> Option<f32>| {
            for (i, value) in values.iter_mut().enumerate().take(n) {
                let Some((ow, ol)) = layer.origin_of(i as u32 % width, i as u32 / width) else { continue };
                if let Some(v) = layer.structure_at(ow, ol).and_then(|s| pick(ol * width + ow, s)) {
                    *value = v;
                }
            }
        };
        if on.fire && rules.fire_risk.is_some() {
            let mut risk = vec![0.0f32; n];
            let (mut sum, mut count) = (0.0f32, 0u32);
            for ((w, l), s) in layer.structures() {
                if let Some(u) = s.unit.filter(|_| s.code.is_zone()).map(|u| u as usize).filter(|&u| u < rules.units.len()) {
                    sum += self.fire_risk(rules, u, s.level, l * width + w);
                    count += 1;
                }
            }
            self.civic.fire = if count > 0 { sum / count as f32 } else { 1.0 };
            paint(&mut risk, &|key, s| {
                let u = s.unit.filter(|_| s.code.is_zone()).map(|u| u as usize).filter(|&u| u < rules.units.len())?;
                Some(self.fire_risk(rules, u, s.level, key))
            });
            self.civic.maps.insert("fire.risk".into(), risk);
        }
        if let (true, Some(a)) = (on.ageing, rules.ageing.as_ref()) {
            let mut wear = vec![0.0f32; n];
            paint(&mut wear, &|key, s| {
                let u = s.unit.map(|u| u as usize).filter(|&u| u < rules.units.len())?;
                a.wear.contains_key(&rules.units[u].id).then(|| 1.0 - self.units.get(&key).and_then(|st| st.condition).unwrap_or(1.0) + 0.02)
            });
            self.civic.maps.insert("utilities.wear".into(), wear);
        }
        if on.preservation && rules.preservation.is_some() {
            let mut historic = vec![0.0f32; n];
            paint(&mut historic, &|key, _| self.units.get(&key).filter(|st| st.historic).map(|_| 1.0));
            self.civic.maps.insert("historic".into(), historic);
        }
    }

    /// The maps the smaller mechanics in play add to View > Data layer.
    pub(crate) fn civic_maps(&self, rules: &Ruleset, v: &mut Vec<SocietyMap>) {
        let on = self.on(rules);
        let map = |id: &str, name: &str, colour: [f32; 3], max: f32| SocietyMap {
            id: id.into(),
            name: name.into(),
            colour,
            zoned: false,
            min: 0.0,
            max,
            palette: Vec::new(),
        };
        if on.fire && rules.fire_risk.is_some() {
            v.push(map("fire.risk", "Fire risk", [1.0, 0.35, 0.1], rules.fire_risk.as_ref().map_or(4.0, |f| f.max.min(4.0))));
        }
        if on.ageing && rules.ageing.is_some() {
            v.push(map("utilities.wear", "Wear of utilities", [0.85, 0.6, 0.2], 1.0));
        }
        if on.preservation && rules.preservation.is_some() {
            v.push(map("historic", "Historic buildings", [0.85, 0.7, 0.35], 1.0));
        }
    }

    /// Series of the smaller mechanics for the graphs.
    pub(crate) fn civic_series(&self, rules: &Ruleset, v: &mut Vec<(String, f32)>) {
        let on = self.on(rules);
        if on.jails && rules.jails.is_some() {
            v.push(("Jails/Held".into(), self.civic.held));
            v.push(("Jails/Cells".into(), self.civic.cells));
            v.push(("Jails/Police strength %".into(), self.civic.police * 100.0));
        }
        if on.fire && rules.fire_risk.is_some() {
            v.push(("Fire/Mean risk".into(), self.civic.fire));
        }
        if on.ageing && rules.ageing.as_ref().is_some_and(|a| a.mains > 0.0) {
            v.push(("Utilities/Mains condition %".into(), self.civic.mains.unwrap_or(1.0) * 100.0));
        }
    }
}

// ------------------------------------------------------------------ actions

/// A worn utility, for the advice, the City panel and MCP.
#[derive(Clone, Debug, PartialEq)]
pub struct WornUtility {
    /// Its origin tile.
    pub at: (u32, u32),
    pub name: String,
    /// 1 new, 0 worn right out.
    pub condition: f32,
    /// What refurbishing it costs now.
    pub cost: u32,
    /// What it makes, against new.
    pub output: f32,
}

impl crate::City {
    fn civic_rules(&self) -> Option<(std::sync::Arc<Ruleset>, crate::society::Mechanics)> {
        let gb = self.glassbox.as_ref()?;
        let rules = gb.rules()?.clone();
        let on = gb.on(&rules);
        Some((rules, on))
    }

    /// Marks the building at a tile historic (or no longer): Ok with what
    /// it cost.
    pub fn set_historic(&mut self, w: u32, l: u32, historic: bool) -> Result<u32, String> {
        let (rules, on) = self.civic_rules().ok_or("only cities on GlassBox rules have historic buildings")?;
        let p = rules.preservation.as_ref().filter(|_| on.preservation).ok_or("this city plays without historic preservation")?;
        let o = self.layer.origin_of(w, l).ok_or("there is no building there")?;
        let s = self.layer.structure_at(o.0, o.1).filter(|s| s.unit.is_some() && s.code.is_zone()).ok_or("only homes, shops and works can be historic")?;
        let (sw, sl) = s.size(self.footprints());
        let cost = if historic { p.cost * sw * sl } else { 0 };
        if historic && self.fund < cost as i64 {
            return Err("not enough money".into());
        }
        let width = self.width();
        let st = self.glassbox.as_mut().and_then(|g| g.units.get_mut(&(o.1 * width + o.0))).ok_or("the building has not opened yet")?;
        if st.historic == historic {
            return Ok(0);
        }
        st.historic = historic;
        self.fund -= cost as i64;
        if cost > 0 {
            self.book("Historic preservation", -(cost as f64));
        }
        if let Some(gb) = self.glassbox.as_mut() {
            gb.refresh_civic(&rules, &self.layer);
        }
        Ok(cost)
    }

    /// The worn utilities (ageing): each one under `below` condition, worst
    /// first, with what refurbishing it costs.
    pub fn worn_utilities(&self, below: f32) -> Vec<WornUtility> {
        let Some((rules, on)) = self.civic_rules() else { return Vec::new() };
        let Some(a) = rules.ageing.as_ref().filter(|_| on.ageing) else { return Vec::new() };
        let mut v: Vec<WornUtility> = self
            .layer
            .structures()
            .filter_map(|(p, s)| {
                let def = &rules.units[s.unit? as usize];
                a.wear.contains_key(&def.id).then_some(())?;
                let (cost, condition) = self.refurbish_cost(p.0, p.1)?;
                (condition < below).then(|| WornUtility { at: p, name: def.name.clone(), condition, cost, output: 1.0 - a.loss * (1.0 - condition) })
            })
            .collect();
        v.sort_by(|x, y| x.condition.total_cmp(&y.condition));
        v
    }

    /// News of the utilities that wore past a warning this tick.
    pub(crate) fn wear_news(&mut self) {
        let Some(gb) = self.glassbox.as_ref() else { return };
        if gb.civic.worn.is_empty() {
            return;
        }
        let width = self.width();
        for (key, t) in gb.civic.worn.clone() {
            let text = if key == Civic::MAINS {
                let Some((cost, c)) = self.mains_cost() else { continue };
                let leaks = self.glassbox.as_ref().and_then(|g| g.rules()).and_then(|r| r.ageing.as_ref()).map_or(0.0, |a| a.leaks * (1.0 - c));
                format!(
                    "The water mains are worn to {:.0}%: they leak {:.0}% of the water. Renew them for ${cost} (News and advice, or the City panel).",
                    t * 100.0,
                    leaks * 100.0
                )
            } else {
                let at = (key % width, key / width);
                let Some(u) = self.worn_utilities(1.01).into_iter().find(|u| u.at == at) else { continue };
                format!(
                    "The {} at {}, {} is worn to {:.0}%: it makes {:.0}% less. Refurbish it for ${} (News and advice, or its inspector).",
                    u.name.to_lowercase(),
                    at.0,
                    at.1,
                    t * 100.0,
                    (1.0 - u.output) * 100.0,
                    u.cost
                )
            };
            self.messages.push(text);
        }
    }

    /// What refurbishing the utility at a tile would cost, and its condition.
    pub fn refurbish_cost(&self, w: u32, l: u32) -> Option<(u32, f32)> {
        let (rules, on) = self.civic_rules()?;
        let a = rules.ageing.as_ref().filter(|_| on.ageing)?;
        let o = self.layer.origin_of(w, l)?;
        let s = self.layer.structure_at(o.0, o.1)?;
        let def = &rules.units[s.unit? as usize];
        a.wear.contains_key(&def.id).then_some(())?;
        let new = if def.build_cost > 0 { def.build_cost } else { s.code.build_cost().max(a.new) };
        let condition = self.glassbox.as_ref()?.units.get(&(o.1 * self.width() + o.0)).and_then(|st| st.condition).unwrap_or(1.0);
        Some(((new as f32 * a.refurbish * (1.0 - condition).max(0.1)).round() as u32, condition))
    }

    /// Refurbishes a worn utility: it is as good as new. Ok with the cost.
    pub fn refurbish(&mut self, w: u32, l: u32) -> Result<u32, String> {
        let (cost, _) = self.refurbish_cost(w, l).ok_or("nothing to refurbish there")?;
        if self.fund < cost as i64 {
            return Err("not enough money".into());
        }
        let o = self.layer.origin_of(w, l).ok_or("nothing there")?;
        let width = self.width();
        if let Some(st) = self.glassbox.as_mut().and_then(|g| g.units.get_mut(&(o.1 * width + o.0))) {
            st.condition = None;
        }
        self.fund -= cost as i64;
        self.book("Refurbishing", -(cost as f64));
        Ok(cost)
    }

    /// What renewing the water mains would cost, and their condition.
    pub fn mains_cost(&self) -> Option<(u32, f32)> {
        let (rules, on) = self.civic_rules()?;
        let a = rules.ageing.as_ref().filter(|_| on.ageing && rules.ageing.as_ref().is_some_and(|a| a.mains > 0.0))?;
        let tiles = self.layer.pipes().count() as u32;
        let condition = self.glassbox.as_ref()?.civic.mains.unwrap_or(1.0);
        Some(((tiles as f32 * a.renew as f32 * (1.0 - condition).max(0.1)).round() as u32, condition))
    }

    /// Renews the water mains: no more leaks. Ok with the cost.
    pub fn renew_mains(&mut self) -> Result<u32, String> {
        let (cost, _) = self.mains_cost().ok_or("this city plays without ageing mains")?;
        if self.fund < cost as i64 {
            return Err("not enough money".into());
        }
        if let Some(gb) = self.glassbox.as_mut() {
            gb.civic.mains = None;
        }
        self.fund -= cost as i64;
        self.book("Renewing the mains", -(cost as f64));
        Ok(cost)
    }
}
