//! Kinds of industry and business (docs/RULES.md#kinds-of-industry-and-business).
//!
//! A zone's buildings come in **branches** (`[[branch]]`): farms, dirty
//! works, manufacturing and high-tech on industrial land, shops and offices
//! on commercial land. Each branch grows its own buildings (its `units`,
//! density by density), has its own demand (a share of the zone's, plus its
//! own terms), its own taste in places (`desirability`, as for classes),
//! the classes it hires (`classes`) and the map conditions it needs
//! (`requires`). Where a branch that `replaces` another finds a place
//! better than the one standing there, the buildings turn over to it, a
//! few checks in a row later: high-tech takes over from dirty industry as
//! schooling rises and the air clears.
//!
//! A city that plays without branches (every save made before them) grows
//! its zones' own densities as before: nothing here is asked.

use std::collections::BTreeMap;

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::{
    glassbox::GlassBox,
    layer::{BuildingLayer, Rect},
    rules::{Bound, DemandSource, Ruleset},
    society::{CapStatus, Tickwise},
    Footprints, Terrain,
};

// ------------------------------------------------------------------ rules

/// A kind of industry or business (`[[branch]]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Colour on maps and charts.
    #[serde(default = "default_colour")]
    pub colour: [f32; 3],
    /// The zone (by id) it grows on.
    pub zone: String,
    /// Its part of the zone's demand, against the zone's other branches.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub share: f32,
    /// Units it grows, level by level, for each density of its zone (as
    /// many lists as the zone has densities).
    pub units: Vec<Vec<String>>,
    /// Demand of its own, on top of its share of the zone's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub demand: Vec<BranchDemand>,
    /// How it scores a place: a weight per term, as a class does
    /// (`base`, a map layer, `waterside`, `workforce`, `customers`,
    /// `people.commute`, `people.schooling`, `people.health`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub desirability: BTreeMap<String, f32>,
    /// Map conditions a place must meet for it to settle or take over
    /// there (society maps count: `people.schooling`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub requires: BTreeMap<String, Bound>,
    /// The classes its buildings are (with wealth classes): who works
    /// there. Empty: any, by desirability.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    /// Branches (of its zone) whose buildings it takes over where it
    /// wants the place more and fits there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
    /// A factor on the fire risk of its buildings (`[fire_risk]`).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub fire_risk: f32,
}

/// A term of a branch's own demand: like a zone's, and optionally the
/// balance of one class only (educated people out of work want offices).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchDemand {
    pub resource: String,
    pub from: DemandSource,
    #[serde(default = "one")]
    pub weight: f32,
    /// A class (with wealth classes): that class's balance. Without
    /// classes, the city's balance times the class's share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

/// How branches settle and take over (`[branches]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BranchRules {
    /// Desirability (0 to 1) a branch needs to settle on a plot.
    pub settle: f32,
    /// How much more a branch must want a place than the one there, to
    /// take it over.
    pub margin: f32,
    /// Checks in a row before a building turns over.
    pub patience: u32,
    /// Ticks between checks.
    pub every: u32,
}

impl Default for BranchRules {
    fn default() -> Self {
        Self { settle: 0.3, margin: 0.1, patience: 6, every: 25 }
    }
}

impl BranchRules {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

fn default_colour() -> [f32; 3] {
    [0.7, 0.7, 0.7]
}
fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

impl Ruleset {
    pub fn branch(&self, id: &str) -> Option<usize> {
        self.branches.iter().position(|b| b.id == id)
    }

    /// Whether a zone's buildings come in branches.
    pub fn branched_zone(&self, zone: usize) -> bool {
        self.branches.iter().any(|b| b.zone == self.zones[zone].id)
    }

    /// The branches of a zone.
    pub fn branches_of(&self, zone: usize) -> Vec<usize> {
        (0..self.branches.len()).filter(|&b| self.branches[b].zone == self.zones[zone].id).collect()
    }

    /// The branch whose buildings a unit is, if any.
    pub fn branch_of_unit(&self, unit: &str) -> Option<usize> {
        self.branches.iter().position(|b| b.units.iter().flatten().any(|u| u == unit))
    }

    /// The units a building of a branch grows through on a plot of a
    /// density (in city builder mode on a ladder zone, every density's,
    /// low to high).
    pub fn branch_chain(&self, branch: usize, density: u8, builder: bool) -> Vec<&str> {
        let b = &self.branches[branch];
        let climbs = self.zones.iter().position(|z| z.id == b.zone).is_some_and(|z| self.climbs(z, builder));
        if climbs {
            let mut v: Vec<&str> = Vec::new();
            for u in b.units.iter().flatten() {
                if !v.contains(&u.as_str()) {
                    v.push(u);
                }
            }
            v
        } else {
            b.units[(density as usize).min(b.units.len() - 1)].iter().map(String::as_str).collect()
        }
    }

    pub(crate) fn validate_branches(&self) -> Result<(), String> {
        for (i, b) in self.branches.iter().enumerate() {
            let at = format!("branch {}", b.id);
            if self.branches[..i].iter().any(|o| o.id == b.id) || self.class(&b.id).is_some() {
                return Err(format!("{at}: its id is taken (by a branch or a class)"));
            }
            let Some(z) = self.zones.iter().position(|z| z.id == b.zone) else { return Err(format!("{at}: unknown zone {}", b.zone)) };
            if b.units.len() != self.zones[z].densities.len() || b.units.iter().any(Vec::is_empty) {
                return Err(format!("{at}: one list of units for each density of {} ({})", b.zone, self.zones[z].densities.len()));
            }
            for u in b.units.iter().flatten() {
                if self.unit(u).is_none() {
                    return Err(format!("{at}: unknown unit {u}"));
                }
                if self.branches[..i].iter().any(|o| o.units.iter().flatten().any(|x| x == u)) {
                    return Err(format!("{at}: unit {u} belongs to another branch"));
                }
                if let Some(oz) = self.zones.iter().position(|o| o.densities.iter().any(|d| d.units.contains(u))) {
                    if oz != z {
                        return Err(format!("{at}: unit {u} grows on another zone"));
                    }
                }
            }
            if !(b.share.is_finite() && b.share >= 0.0 && b.fire_risk.is_finite() && b.fire_risk >= 0.0) {
                return Err(format!("{at}: share and fire_risk must be 0 or more"));
            }
            for t in &b.demand {
                if self.resource(&t.resource).is_none() {
                    return Err(format!("{at}: unknown resource {}", t.resource));
                }
                if let Some(c) = t.class.as_ref().filter(|c| self.class(c).is_none()) {
                    return Err(format!("{at}: unknown class {c}"));
                }
            }
            if let Some(c) = b.classes.iter().find(|c| self.class(c).is_none()) {
                return Err(format!("{at}: unknown class {c}"));
            }
            if let Some(t) = b.desirability.keys().find(|t| !self.desirability_term(t)) {
                return Err(format!("{at}: unknown desirability term {t}"));
            }
            if let Some(m) = b.requires.keys().find(|m| !self.knows_map(m)) {
                return Err(format!("{at}: requires unknown map {m}"));
            }
            for r in &b.replaces {
                match self.branches.iter().find(|o| &o.id == r) {
                    Some(o) if o.zone == b.zone && o.id != b.id => {}
                    _ => return Err(format!("{at}: replaces {r}, which is not another branch of its zone")),
                }
            }
        }
        for cap in &self.caps {
            if let Some(b) = cap.branches.iter().find(|b| self.branch(b).is_none()) {
                return Err(format!("cap {}: unknown branch {b}", cap.id));
            }
        }
        let r = &self.branch_rules;
        if !(r.settle.is_finite() && r.margin.is_finite() && r.every > 0 && r.patience > 0) {
            return Err("branches: numbers out of range".into());
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ engine

impl GlassBox {
    /// The branch of the building at an origin tile, when branches are on.
    pub fn branch_at(&self, rules: &Ruleset, w: u32, l: u32, width: u32) -> Option<usize> {
        self.on(rules).branches.then(|| self.units.get(&(l * width + w))?.branch.map(|b| b as usize)).flatten().filter(|&b| b < rules.branches.len())
    }

    /// The demand that decides growth for a branch (after its caps).
    pub fn branch_wants(&self, branch: usize) -> f32 {
        self.society.branch_capped.get(branch).or(self.society.branch_demand.get(branch)).copied().unwrap_or(0.0)
    }

    /// How much a branch wants the place at tile index `i` (0..1).
    pub fn branch_desire(&self, branch: usize, i: usize) -> f32 {
        self.society.branch_desire.get(branch).and_then(|m| m.get(i)).copied().unwrap_or(0.5)
    }

    /// Whether a branch's own map conditions hold at a place.
    pub fn branch_fits(&self, rules: &Ruleset, branch: usize, i: usize) -> bool {
        rules.branches[branch].requires.iter().all(|(m, b)| match self.map_at(rules, m, i) {
            Some(v) => !(b.min.is_some_and(|x| v < x) || b.max.is_some_and(|x| v > x)),
            None => true,
        })
    }

    /// The classes a building may be: its branch's, or any.
    pub(crate) fn allowed_classes(&self, rules: &Ruleset, key: u32) -> Vec<usize> {
        let all = || (0..rules.classes.len()).collect();
        if !self.on(rules).branches {
            return all();
        }
        match self.units.get(&key).and_then(|st| st.branch).and_then(|b| rules.branches.get(b as usize)) {
            Some(b) if !b.classes.is_empty() => b.classes.iter().filter_map(|c| rules.class(c)).collect(),
            _ => all(),
        }
    }

    /// The units a building grows through: its branch's when it has one,
    /// else its zone's.
    pub fn chain_for<'a>(&self, rules: &'a Ruleset, zone: usize, density: u8, key: u32) -> Vec<&'a str> {
        if self.on(rules).branches {
            if let Some(b) = self.units.get(&key).and_then(|st| st.branch).map(|b| b as usize).filter(|&b| b < rules.branches.len()) {
                if rules.branches[b].zone == rules.zones[zone].id {
                    return rules.branch_chain(b, density, self.builder);
                }
            }
        }
        rules.chain(zone, density, self.builder)
    }

    /// The unit a building would grow into next.
    pub(crate) fn next_unit_for(&self, rules: &Ruleset, unit: usize, density: u8, key: u32) -> Option<usize> {
        let id = &rules.units.get(unit)?.id;
        let chain = self.chain_for(rules, rules.zone_of_unit(id)?, density, key);
        let k = chain.iter().position(|u| u == id)?;
        rules.unit(chain.get(k + 1)?)
    }

    /// Picks the branch that builds on an empty plot: among the branches
    /// of the zone in demand that want the place enough and fit there, by
    /// how much they want it. `None`: none does.
    pub(crate) fn pick_branch(&self, rules: &Ruleset, zone: usize, i: usize, rng: &mut impl Rng) -> Option<u8> {
        let settle = rules.branch_rules.settle;
        let fit: Vec<(usize, f32)> = rules
            .branches_of(zone)
            .into_iter()
            .filter_map(|b| {
                let d = self.branch_wants(b);
                let want = self.branch_desire(b, i);
                (d > 0.05 && want >= settle && self.branch_fits(rules, b, i)).then_some((b, d * want * want))
            })
            .collect();
        let total: f32 = fit.iter().map(|f| f.1).sum();
        if total <= 0.0 {
            return None;
        }
        let mut x = rng.gen_range(0.0..total);
        for (b, w) in &fit {
            x -= w;
            if x < 0.0 {
                return Some(*b as u8);
            }
        }
        fit.last().map(|f| f.0 as u8)
    }

    /// The branch that wants a place most among those that fit (any, when
    /// none fits): for a building that has none yet.
    fn best_branch(&self, rules: &Ruleset, zone: usize, i: usize) -> Option<usize> {
        let all = rules.branches_of(zone);
        let fitting: Vec<usize> = all.iter().copied().filter(|&b| self.branch_fits(rules, b, i)).collect();
        let from = if fitting.is_empty() { all } else { fitting };
        from.into_iter()
            .map(|b| (b, self.branch_desire(b, i)))
            .fold(None, |best: Option<(usize, f32)>, (b, d)| match best {
                Some((_, bd)) if bd >= d - 1e-6 => best,
                _ => Some((b, d)),
            })
            .map(|(b, _)| b)
    }

    /// Gives every building of a branched zone its branch (the one its unit
    /// belongs to, or the one that wants its place most): the branch of
    /// each unit of the tick, in its order.
    pub(crate) fn assign_branches(&mut self, rules: &Ruleset, units: &[((u32, u32), usize, Rect)], unit_zone: &[Option<usize>], width: u32) -> Vec<Option<u8>> {
        units
            .iter()
            .map(|(p, u, _)| {
                let z = unit_zone[*u].filter(|&z| rules.branched_zone(z))?;
                let key = p.1 * width + p.0;
                let known =
                    self.units.get(&key).and_then(|st| st.branch).filter(|&b| rules.branches.get(b as usize).is_some_and(|d| d.zone == rules.zones[z].id));
                let b = match known {
                    Some(b) => b,
                    None => {
                        let b = rules.branch_of_unit(&rules.units[*u].id).or_else(|| self.best_branch(rules, z, key as usize))? as u8;
                        if let Some(st) = self.units.get_mut(&key) {
                            st.branch = Some(b);
                        }
                        b
                    }
                };
                Some(b)
            })
            .collect()
    }

    /// Demand by branch: its share of its zone's demand and its own terms,
    /// smoothed; then the caps that name it.
    pub(crate) fn demand_by_branch(&mut self, rules: &Ruleset, layer: &BuildingLayer, units: &[((u32, u32), usize, Rect)], tw: &Tickwise) {
        let on = tw.on;
        let n = rules.branches.len();
        let bal = &self.balances;
        let class_share = |c: usize| rules.classes[c].share / rules.classes.iter().map(|c| c.share).sum::<f32>().max(1e-6);
        let mut fresh = vec![0.0f32; n];
        for (zi, z) in rules.zones.iter().enumerate() {
            let mine = rules.branches_of(zi);
            if mine.is_empty() {
                continue;
            }
            let total: f32 = mine.iter().map(|&b| rules.branches[b].share).sum::<f32>().max(1e-6);
            let zone_d = self.wants(rules, zi, None);
            for b in mine {
                let def = &rules.branches[b];
                let mut v = zone_d * def.share / total;
                for t in &def.demand {
                    let Some(ri) = rules.resource(&t.resource) else { continue };
                    let (rows, city) = match t.from {
                        DemandSource::Unmet => (&tw.unmet, &bal.unmet),
                        DemandSource::Undelivered => (&tw.undelivered, &bal.undelivered),
                    };
                    let all = city.get(ri).copied().unwrap_or(0.0);
                    let x = match t.class.as_deref().and_then(|c| rules.class(c)) {
                        Some(c) if on.classes && !rows.is_empty() => rows[c][ri],
                        Some(c) => all * class_share(c),
                        None => all,
                    };
                    v += t.weight * x;
                }
                fresh[b] = v;
                let _ = z;
            }
        }
        let bd = &mut self.society.branch_demand;
        if bd.len() != n {
            *bd = fresh.clone();
        }
        for (o, v) in bd.iter_mut().zip(&fresh) {
            *o = *o * 0.8 + v * 0.2;
        }
        // Caps that name branches hold the branches they name.
        let width = layer.width();
        let mut capped = self.society.branch_demand.clone();
        let mut status = vec![CapStatus { cap: None, limit: f32::INFINITY, size: 0.0, factor: 1.0 }; n];
        if on.caps {
            let limits = self.society.cap_limits.clone();
            let mut held = vec![0.0f32; rules.caps.len() * n.max(1)];
            for (i, (_, u, _)) in units.iter().enumerate() {
                let Some(b) = tw.branch_of.get(i).copied().flatten() else { continue };
                let Some(z) = tw.unit_zone[*u] else { continue };
                for (k, cap) in rules.caps.iter().enumerate() {
                    if cap.branches.is_empty() || !cap.branches.iter().any(|x| rules.branch(x) == Some(b as usize)) {
                        continue;
                    }
                    if let Some(r) = rules.cap_measure(cap, z) {
                        let def = &rules.units[*u];
                        let id = &rules.resources[r].id;
                        held[k * n + b as usize] += def.produce.get(id).or(def.needs.get(id)).copied().unwrap_or(0.0);
                    }
                }
            }
            for b in 0..n {
                let zone = &rules.branches[b].zone;
                for (k, cap) in rules.caps.iter().enumerate() {
                    if !cap.zones.contains(zone) || !cap.branches.iter().any(|x| rules.branch(x) == Some(b)) {
                        continue;
                    }
                    let Some(&limit) = limits.get(k) else { continue };
                    // Holding a few kinds, it may start lower than for a zone.
                    let limit = cap.branches_base.map_or(limit, |b| limit - cap.base + b);
                    // A cap naming several branches holds them together.
                    let size: f32 = cap.branches.iter().filter_map(|x| rules.branch(x)).map(|x| held[k * n + x]).sum();
                    let f = ((limit - size) / (limit * crate::society::CAP_SOFT).max(1.0)).clamp(0.0, 1.0);
                    if f < status[b].factor || status[b].cap.is_none() {
                        status[b] = CapStatus { cap: Some(k), limit, size, factor: f };
                    }
                }
                if capped[b] > 0.0 {
                    capped[b] *= status[b].factor;
                }
            }
        }
        let _ = width;
        self.society.branch_capped = capped;
        self.society.branch_caps = status;
        // Buildings and jobs by branch.
        let jobs = rules.people.as_ref().and_then(|p| p.workers.as_deref()).and_then(|w| rules.resource(w));
        let mut buildings = vec![0u32; n];
        let mut staff = vec![0.0f32; n];
        for (i, (_, u, _)) in units.iter().enumerate() {
            if let Some(b) = tw.branch_of.get(i).copied().flatten() {
                buildings[b as usize] += 1;
                if let Some(r) = jobs {
                    staff[b as usize] += rules.units[*u].needs.get(&rules.resources[r].id).copied().unwrap_or(0.0);
                }
            }
        }
        self.society.stats.branch_buildings = buildings;
        self.society.stats.branch_jobs = staff;
    }

    /// Every few ticks: buildings whose place another branch wants more
    /// (one that replaces theirs, fits there and is in demand) count a
    /// check towards turning over; the others drift back.
    pub(crate) fn branch_drift(&mut self, rules: &Ruleset, units: &[((u32, u32), usize, Rect)], tw: &Tickwise, width: u32) {
        let br = &rules.branch_rules;
        for (n, (p, _, _)) in units.iter().enumerate() {
            let Some(b) = tw.branch_of.get(n).copied().flatten().map(|b| b as usize) else { continue };
            let key = p.1 * width + p.0;
            let i = key as usize;
            if self.units.get(&key).is_some_and(|st| st.historic) {
                continue;
            }
            let pressed = self.takeover(rules, b, i).is_some();
            let Some(st) = self.units.get_mut(&key) else { continue };
            st.branch_drift = if pressed { st.branch_drift.saturating_add(1) } else { st.branch_drift - st.branch_drift.signum() };
            st.branch_drift = st.branch_drift.min(br.patience.clamp(1, 100) as i8);
        }
    }

    /// The branch that would take a place over from branch `b`, if any.
    fn takeover(&self, rules: &Ruleset, b: usize, i: usize) -> Option<usize> {
        let br = &rules.branch_rules;
        let here = self.branch_desire(b, i);
        let id = &rules.branches[b].id;
        (0..rules.branches.len())
            .filter(|&j| rules.branches[j].replaces.contains(id))
            .filter(|&j| self.branch_fits(rules, j, i) && self.branch_wants(j) > 0.05)
            .map(|j| (j, self.branch_desire(j, i)))
            .filter(|&(_, d)| d >= br.settle + br.margin && d >= here + br.margin)
            .fold(None, |best: Option<(usize, f32)>, (j, d)| if best.is_none_or(|x| d > x.1) { Some((j, d)) } else { best })
            .map(|(j, _)| j)
    }

    /// Buildings whose checks have run out turn over to the branch that
    /// wanted their place: the same rung of its ladder (or the first, if
    /// that does not fit). Called while the zone grows.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn turn_over(
        &mut self,
        rules: &Ruleset,
        layer: &mut BuildingLayer,
        terrain: &Terrain,
        footprints: &Footprints,
        rng: &mut impl Rng,
        zone: usize,
    ) {
        let patience = rules.branch_rules.patience.clamp(1, 100) as i8;
        let width = layer.width();
        let code = crate::rules::structure_code(&rules.zones[zone].structure);
        let due: Vec<((u32, u32), u16, u8)> = layer
            .structures()
            .filter(|(_, s)| Some(s.code) == code)
            .filter_map(|(p, s)| Some((p, s.unit?, s.density)))
            .filter(|(p, _, _)| self.units.get(&(p.1 * width + p.0)).is_some_and(|st| st.branch_drift >= patience && !st.historic))
            .collect();
        for (p, u, density) in due {
            let key = p.1 * width + p.0;
            let Some(b) = self.units.get(&key).and_then(|st| st.branch).map(|b| b as usize) else { continue };
            let Some(j) = self.takeover(rules, b, key as usize) else {
                if let Some(st) = self.units.get_mut(&key) {
                    st.branch_drift = 0;
                }
                continue;
            };
            let old = self.chain_for(rules, zone, density, key);
            let k = old.iter().position(|x| rules.unit(x) == Some(u as usize)).unwrap_or(0);
            let new = rules.branch_chain(j, density, self.builder);
            let rung = k.min(new.len() - 1);
            let ok = crate::glassbox::set_rung(layer, terrain, footprints, rng, p, rules, zone, &new, rung, self.builder)
                || (rung > 0 && crate::glassbox::set_rung(layer, terrain, footprints, rng, p, rules, zone, &new, 0, self.builder));
            let Some(st) = self.units.get_mut(&key) else { continue };
            st.branch_drift = 0;
            if !ok {
                continue;
            }
            st.branch = Some(j as u8);
            (st.age, st.thriving, st.struggling, st.starved) = (0, 0, 0, 0);
            // Its staff are the new branch's classes.
            if self.on(rules).classes {
                let allowed = self.allowed_classes(rules, key);
                if let Some(c) = self.units.get(&key).and_then(|st| st.class).filter(|c| !allowed.contains(&(*c as usize))) {
                    let best = allowed.iter().copied().min_by_key(|a| (*a as i32 - c as i32).abs()).unwrap_or(c as usize);
                    if let Some(st) = self.units.get_mut(&key) {
                        st.class = Some(best as u8);
                    }
                }
            }
            let names = (rules.branches[b].name.clone(), rules.branches[j].name.clone());
            match self.turned.iter_mut().find(|t| t.0 == names.0 && t.1 == names.1) {
                Some(t) => t.2 += 1,
                None => self.turned.push((names.0, names.1, 1)),
            }
            self.society.stats.turned += 1;
        }
    }

    /// Series of the branches for the graphs.
    pub(crate) fn branch_series(&self, rules: &Ruleset, v: &mut Vec<(String, f32)>) {
        if !self.on(rules).branches {
            return;
        }
        let s = &self.society.stats;
        for (b, def) in rules.branches.iter().enumerate() {
            v.push((format!("Demand by kind/{}", def.name), self.branch_wants(b)));
            v.push((format!("Kinds/{} buildings", def.name), s.branch_buildings.get(b).copied().unwrap_or(0) as f32));
            v.push((format!("Kinds/{} jobs", def.name), s.branch_jobs.get(b).copied().unwrap_or(0.0)));
        }
    }
}
