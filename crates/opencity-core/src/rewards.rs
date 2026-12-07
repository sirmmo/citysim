//! Reward buildings and business deals (docs/RULES.md#rewards-and-business-deals).
//!
//! * **Rewards** (`[[reward]]`): a building the city earns by how it does
//!   (people, approval, years, money, schooling, buildings standing). Once
//!   earned it stays earned; the mayor builds it with the Landmark tool
//!   (Rewards and deals window). Its effects are its unit's: approval,
//!   land value, school places, cells, a lift to a cap.
//! * **Business deals** (`[[deal]]`): an event offers money every month
//!   for something nobody wants next door: a casino, a military base, a
//!   waste importer, a prison, a data centre. Signed (an event choice with
//!   `deal = …`), its building is placed by the mayor; it pays while it
//!   stands. Ending it early (or pulling it down) costs a penalty.
//!
//! Both are one mechanic (`rewards`) a city plays with or without.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{rules::Ruleset, City, StructureCode};

// ------------------------------------------------------------------ rules

/// A reward building (`[[reward]]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The building it lets the city build (a unit of the rules).
    pub unit: String,
    /// What it takes. People living in the city…
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub population: u32,
    /// …the mayor's approval (0 to 1)…
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub approval: f32,
    /// …years since the city was founded…
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub years: u32,
    /// …money in the bank…
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub funds: i64,
    /// …the adults' schooling (0 to 100; with the people's schooling)…
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub schooling: f32,
    /// …and buildings standing, by unit id (`{ school = 2, park = 6 }`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub buildings: BTreeMap<String, u32>,
    /// How many the city may build (default one).
    #[serde(default = "one_u32")]
    pub limit: u32,
    /// What it costs to build (0: the unit's `build_cost`, or 1,000).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub cost: u32,
    /// What the news says when it is earned.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub news: String,
}

/// A business deal (`[[deal]]`), offered by an event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The building that comes with it (a unit), placed by the mayor.
    pub unit: String,
    /// Money a month while it stands.
    pub monthly: i64,
    /// Months of that money the city pays to end the deal early (or for
    /// pulling the building down).
    #[serde(default)]
    pub penalty: f32,
    /// Months it runs (0: until ended).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub months: u32,
    /// Months to place the building before the offer lapses.
    #[serde(default = "six")]
    pub place_within: u32,
    /// The downside, in words, for the window.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub downside: String,
}

fn one_u32() -> u32 {
    1
}
fn six() -> u32 {
    6
}
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero_i64(v: &i64) -> bool {
    *v == 0
}

impl Ruleset {
    pub fn reward(&self, id: &str) -> Option<&RewardDef> {
        self.rewards.iter().find(|r| r.id == id)
    }

    pub fn business_deal(&self, id: &str) -> Option<&BusinessDef> {
        self.business.iter().find(|d| d.id == id)
    }

    /// Whether an event offers a business deal (in any of its effects).
    pub fn offers_deal(&self, e: &crate::rules::EventDef) -> bool {
        !e.effect.deal.is_empty() || e.choices.iter().any(|c| !c.effect.deal.is_empty() || !c.else_effect.deal.is_empty())
    }

    pub(crate) fn validate_rewards(&self) -> Result<(), String> {
        for (i, r) in self.rewards.iter().enumerate() {
            let at = format!("reward {}", r.id);
            if self.rewards[..i].iter().any(|o| o.id == r.id) {
                return Err(format!("{at}: defined twice"));
            }
            if self.unit(&r.unit).is_none() {
                return Err(format!("{at}: unknown unit {}", r.unit));
            }
            if let Some(u) = r.buildings.keys().find(|u| self.unit(u).is_none()) {
                return Err(format!("{at}: unknown unit {u}"));
            }
            if !(0.0..=1.0).contains(&r.approval) || r.limit == 0 {
                return Err(format!("{at}: approval is a share (0 to 1), limit at least 1"));
            }
        }
        for (i, d) in self.business.iter().enumerate() {
            let at = format!("deal {}", d.id);
            if self.business[..i].iter().any(|o| o.id == d.id) {
                return Err(format!("{at}: defined twice"));
            }
            if self.unit(&d.unit).is_none() {
                return Err(format!("{at}: unknown unit {}", d.unit));
            }
            if d.penalty < 0.0 {
                return Err(format!("{at}: penalty cannot be negative"));
            }
        }
        for e in &self.events {
            let effects = std::iter::once(&e.effect).chain(e.choices.iter().flat_map(|c| [&c.effect, &c.else_effect]));
            for f in effects.filter(|f| !f.deal.is_empty()) {
                if self.business_deal(&f.deal).is_none() {
                    return Err(format!("event {}: unknown deal {}", e.id, f.deal));
                }
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ state

/// A business deal the city signed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signed {
    /// The deal's id in the rules.
    pub id: String,
    /// Months since it was signed.
    pub months: u32,
    /// Where its building stands (its origin tile), once placed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<(u32, u32)>,
    /// Money it has paid so far.
    #[serde(default)]
    pub paid: i64,
}

/// Rewards earned and deals signed (saved with the city).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rewards {
    /// Rewards earned, by id.
    pub earned: BTreeSet<String>,
    /// Business deals in force.
    pub signed: Vec<Signed>,
    /// Business deals that ended: (id, how).
    pub ended: Vec<(String, String)>,
}

impl Rewards {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// How far a city is towards a reward: each condition, in words, with
/// what it has and what it takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub id: String,
    pub name: String,
    pub description: String,
    pub unit: String,
    pub earned: bool,
    /// Built so far, and how many may be.
    pub built: u32,
    pub limit: u32,
    /// (what, have, need, met).
    pub conditions: Vec<(String, f32, f32, bool)>,
    /// 0 to 1: the share of the way there (the least met condition).
    pub share: f32,
}

/// A business deal as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct DealView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub downside: String,
    pub monthly: i64,
    pub penalty: i64,
    pub months: u32,
    /// Months left to place it, while it is not.
    pub place_left: Option<u32>,
    pub at: Option<(u32, u32)>,
    pub paid: i64,
}

impl City {
    /// Whether the city plays with rewards and business deals.
    pub fn rewards_on(&self) -> bool {
        self.glassbox.as_ref().zip(self.rules()).is_some_and(|(g, r)| g.on(r).rewards)
    }

    fn standing(&self, unit: &str) -> u32 {
        let Some(u) = self.rules().and_then(|r| r.unit(unit)) else { return 0 };
        self.layer.structures().filter(|(_, s)| s.unit == Some(u as u16)).count() as u32
    }

    /// How far the city is towards each reward.
    pub fn rewards(&self) -> Vec<Progress> {
        let (Some(gb), Some(rules)) = (&self.glassbox, self.rules()) else { return Vec::new() };
        let cohorts = gb.on(rules).cohorts && rules.cohorts.is_some();
        rules
            .rewards
            .iter()
            .map(|r| {
                let mut c: Vec<(String, f32, f32, bool)> = Vec::new();
                let mut need = |what: String, have: f32, want: f32| c.push((what, have, want, have >= want));
                if r.population > 0 {
                    need("People".into(), self.population as f32, r.population as f32);
                }
                if r.approval > 0.0 {
                    need("Approval %".into(), self.mayor.approval * 100.0, r.approval * 100.0);
                }
                if r.years > 0 {
                    need("Years".into(), self.date.year as f32, r.years as f32);
                }
                if r.funds != 0 {
                    need("Funds".into(), self.fund as f32, r.funds as f32);
                }
                if r.schooling > 0.0 && cohorts {
                    need("Schooling".into(), gb.society.stats.schooling[1], r.schooling);
                }
                for (u, n) in &r.buildings {
                    let name = rules.unit(u).map_or(u.clone(), |i| rules.units[i].name.clone());
                    need(name, self.standing(u) as f32, *n as f32);
                }
                let share = c.iter().map(|x| if x.2 > 0.0 { (x.1 / x.2).clamp(0.0, 1.0) } else { 1.0 }).fold(1.0f32, f32::min);
                Progress {
                    id: r.id.clone(),
                    name: r.name.clone(),
                    description: r.description.clone(),
                    unit: r.unit.clone(),
                    earned: gb.rewards.earned.contains(&r.id),
                    built: self.standing(&r.unit),
                    limit: r.limit,
                    conditions: c,
                    share,
                }
            })
            .collect()
    }

    /// The business deals in force, as the window shows them.
    pub fn business_deals(&self) -> Vec<DealView> {
        let (Some(gb), Some(rules)) = (&self.glassbox, self.rules()) else { return Vec::new() };
        gb.rewards
            .signed
            .iter()
            .filter_map(|s| {
                let d = rules.business_deal(&s.id)?;
                Some(DealView {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    description: d.description.clone(),
                    downside: d.downside.clone(),
                    monthly: d.monthly,
                    penalty: (d.monthly as f32 * d.penalty).round() as i64,
                    months: s.months,
                    place_left: s.at.is_none().then(|| d.place_within.saturating_sub(s.months)),
                    at: s.at,
                    paid: s.paid,
                })
            })
            .collect()
    }

    /// The reward or deal (by id) a building of `unit` would be placed for
    /// now, if any: an earned reward with room for one more, or a signed
    /// deal still to place.
    pub fn landmark_for(&self, id: &str) -> Option<(String, u32)> {
        let (gb, rules) = (self.glassbox.as_ref()?, self.rules()?);
        if !gb.on(rules).rewards {
            return None;
        }
        if let Some(r) = rules.reward(id) {
            if gb.rewards.earned.contains(id) && self.standing(&r.unit) < r.limit {
                let cost = if r.cost > 0 { r.cost } else { rules.unit(&r.unit).map(|u| rules.units[u].build_cost).filter(|c| *c > 0).unwrap_or(1000) };
                return Some((r.unit.clone(), cost));
            }
            return None;
        }
        let d = rules.business_deal(id)?;
        gb.rewards.signed.iter().any(|s| s.id == id && s.at.is_none()).then(|| (d.unit.clone(), 0))
    }

    /// The reward a unit is held back for, by name, when the city plays
    /// with rewards and has not earned it.
    pub fn reward_locked(&self, unit: &str) -> Option<String> {
        let (gb, rules) = (self.glassbox.as_ref()?, self.rules()?);
        if !gb.on(rules).rewards {
            return None;
        }
        let naming: Vec<&RewardDef> = rules.rewards.iter().filter(|r| r.unit == unit).collect();
        if naming.is_empty() || naming.iter().any(|r| gb.rewards.earned.contains(&r.id)) {
            return None;
        }
        naming.first().map(|r| format!("the reward {}", r.name))
    }

    /// Places the building of an earned reward or a signed deal at a tile
    /// (the Landmark tool): Ok with its cost.
    pub fn build_landmark(&mut self, id: &str, at: (u32, u32)) -> Result<crate::ToolOutcome, crate::ToolError> {
        if self.ousted() {
            return Err(crate::ToolError::VotedOut);
        }
        let (unit, cost) = self.landmark_for(id).ok_or_else(|| crate::ToolError::Locked(format!("{id}: not earned, or all built")))?;
        if self.fund < cost as i64 {
            return Err(crate::ToolError::Bankrupt);
        }
        let rules = self.rules().cloned().ok_or(crate::ToolError::Locked(id.to_string()))?;
        let u = rules.unit(&unit).ok_or(crate::ToolError::Locked(unit.clone()))?;
        let graphic = crate::GraphicCode(rules.units[u].graphic);
        let (layer, terrain, footprints, _) = self.parts_mut();
        let r = layer.build_landmark(at.0, at.1, graphic, terrain, footprints)?;
        if let Some(s) = self.layer.structure_mut(r.w1, r.l1) {
            s.unit = Some(u as u16);
            s.level = 1;
        }
        self.fund -= cost as i64;
        if cost > 0 {
            self.book(&format!("Landmarks: {}", rules.units[u].name), -(cost as f64));
        }
        if let Some(s) = self.glassbox.as_mut().and_then(|g| g.rewards.signed.iter_mut().find(|s| s.id == id && s.at.is_none())) {
            s.at = Some((r.w1, r.l1));
        }
        Ok(crate::ToolOutcome { cost, sound: crate::Sound::Plant })
    }

    /// Signs a business deal (an event's choice): its building can now be
    /// placed.
    pub(crate) fn sign_deal(&mut self, id: &str) {
        let Some(d) = self.rules().and_then(|r| r.business_deal(id)).cloned() else { return };
        let Some(gb) = self.glassbox.as_mut() else { return };
        if gb.rewards.signed.iter().any(|s| s.id == id) {
            return;
        }
        gb.rewards.signed.push(Signed { id: id.to_string(), months: 0, at: None, paid: 0 });
        self.messages.push(format!(
            "Signed: {}. Place its building from Rewards and deals within {} months; it pays ${} a month while it stands.",
            d.name, d.place_within, d.monthly
        ));
    }

    /// Ends a business deal early: the penalty is paid and its building
    /// pulled down.
    pub fn end_deal(&mut self, id: &str) -> Result<String, String> {
        let rules = self.rules().cloned().ok_or("no rules")?;
        let d = rules.business_deal(id).ok_or_else(|| format!("no deal {id}"))?;
        let gb = self.glassbox.as_mut().ok_or("no rules")?;
        let i = gb.rewards.signed.iter().position(|s| s.id == id).ok_or_else(|| format!("{} is not signed", d.name))?;
        let s = gb.rewards.signed.remove(i);
        gb.rewards.ended.push((id.to_string(), "ended early".into()));
        let penalty = if s.at.is_some() { (d.monthly as f32 * d.penalty).round() as i64 } else { 0 };
        if let Some(at) = s.at {
            let r = crate::layer::Rect::tile(at.0, at.1);
            let _ = self.layer.destroy(r);
        }
        self.fund -= penalty;
        self.book(&format!("Deals: {} (penalty)", d.name), -(penalty as f64));
        let said = if penalty > 0 { format!("{} ended: the city pays ${penalty} for breaking it.", d.name) } else { format!("{} called off.", d.name) };
        self.messages.push(said.clone());
        Ok(said)
    }

    /// Month end: rewards earned, deals paid, lapsed or broken.
    pub(crate) fn rewards_month(&mut self) {
        let Some(rules) = self.rules().cloned() else { return };
        if !self.rewards_on() {
            return;
        }
        let progress = self.rewards();
        for p in progress.iter().filter(|p| !p.earned && p.share >= 1.0) {
            let Some(r) = rules.reward(&p.id) else { continue };
            if let Some(gb) = self.glassbox.as_mut() {
                gb.rewards.earned.insert(p.id.clone());
            }
            let news = if r.news.is_empty() { format!("The city has earned the {}.", r.name) } else { r.news.clone() };
            self.messages.push(format!("Reward: {news} Build it from Rewards and deals."));
        }
        let Some(gb) = self.glassbox.as_ref() else { return };
        let signed = gb.rewards.signed.clone();
        let mut keep = Vec::new();
        for mut s in signed {
            let Some(d) = rules.business_deal(&s.id) else { continue };
            s.months += 1;
            match s.at {
                None if s.months > d.place_within => {
                    self.messages.push(format!("{}: the offer lapsed, nothing was built.", d.name));
                    if let Some(gb) = self.glassbox.as_mut() {
                        gb.rewards.ended.push((s.id.clone(), "lapsed".into()));
                    }
                    continue;
                }
                None => {}
                Some(at) => {
                    let unit = rules.unit(&d.unit).map(|u| u as u16);
                    let stands = self.layer.structure_at(at.0, at.1).is_some_and(|x| x.unit == unit && x.code == StructureCode::Landmark);
                    if !stands {
                        let penalty = (d.monthly as f32 * d.penalty).round() as i64;
                        self.fund -= penalty;
                        self.book(&format!("Deals: {} (penalty)", d.name), -(penalty as f64));
                        self.messages.push(format!("{}: its building is gone, the deal is broken; the city pays ${penalty}.", d.name));
                        if let Some(gb) = self.glassbox.as_mut() {
                            gb.rewards.ended.push((s.id.clone(), "broken".into()));
                        }
                        continue;
                    }
                    self.fund += d.monthly;
                    s.paid += d.monthly;
                    self.book(&format!("Deals: {}", d.name), d.monthly as f64);
                    if d.months > 0 && s.months >= d.months {
                        self.messages.push(format!("{}: the deal has run its course. The building stays.", d.name));
                        if let Some(gb) = self.glassbox.as_mut() {
                            gb.rewards.ended.push((s.id.clone(), "ran its course".into()));
                        }
                        continue;
                    }
                }
            }
            keep.push(s);
        }
        if let Some(gb) = self.glassbox.as_mut() {
            gb.rewards.signed = keep;
        }
    }
}
