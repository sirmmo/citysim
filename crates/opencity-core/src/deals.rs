//! Deals with the neighbours (docs/RULES.md#deals-with-the-neighbours).
//!
//! Towns of a region sell one another power, water and rubbish disposal
//! (whatever `[neighbour_deals] resources` lists): so much every tick, for
//! a fee every month, for some months or until cancelled. A deal goes
//! through a crossing on both sides of the shared edge that carries what
//! is sold: a power line (or a street) for power, a water main for water,
//! a road for the rubbish trucks.
//!
//! * One town **offers** (to sell or to buy), the other **accepts** or
//!   declines; a town nobody plays answers by itself, from what it has to
//!   spare or lacks.
//! * Every month each side **settles** its own side: the seller is paid
//!   for the share it delivered, and pays a penalty for what it did not;
//!   the buyer pays the fee for what it was sent. A seller that falls
//!   short `strikes` months in a row loses the deal.
//! * Either side may **cancel**, paying the other `break_fee` months of
//!   fees.
//!
//! The deals live in the region (`region.json`, on the region server when
//! playing with others). A town that plays without the mechanic neither
//! offers nor takes deals, and those it has are left alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    glassbox::Gate,
    region::{Crossing, Region},
    rules::{Ruleset, Transport},
    City,
};

/// Deals with the neighbours (`[neighbour_deals]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeighbourDealsDef {
    /// Resources towns may deal in.
    pub resources: Vec<String>,
    /// Price per unit for the fee a town suggests (and a town nobody plays
    /// accepts), by resource; the resource's own `price` otherwise.
    #[serde(default)]
    pub prices: BTreeMap<String, f32>,
    /// What a seller pays for each month it falls short, as a share of the
    /// month's fee times the share it did not deliver.
    #[serde(default = "default_penalty")]
    pub penalty: f32,
    /// Months in a row a seller may fall short before the deal ends.
    #[serde(default = "default_strikes")]
    pub strikes: u32,
    /// Months of fees the side that cancels pays the other.
    #[serde(default = "default_break_fee")]
    pub break_fee: f32,
}

fn default_penalty() -> f32 {
    0.5
}
fn default_strikes() -> u32 {
    3
}
fn default_break_fee() -> f32 {
    2.0
}

impl Ruleset {
    pub(crate) fn validate_deals(&self) -> Result<(), String> {
        let Some(d) = &self.neighbour_deals else { return Ok(()) };
        for r in d.resources.iter().chain(d.prices.keys()) {
            let Some(i) = self.resource(r) else { return Err(format!("neighbour_deals: unknown resource {r}")) };
            if !matches!(self.resources[i].transport, Transport::Agents | Transport::Grid) {
                return Err(format!("neighbour_deals: {r} must travel by agents or grid"));
            }
        }
        if d.penalty < 0.0 || d.break_fee < 0.0 || d.strikes == 0 {
            return Err("neighbour_deals: numbers out of range".into());
        }
        Ok(())
    }

    /// The price per unit a deal in a resource is reckoned at.
    pub fn deal_price(&self, resource: &str) -> f32 {
        self.neighbour_deals
            .as_ref()
            .and_then(|d| d.prices.get(resource))
            .copied()
            .or_else(|| self.resource(resource).map(|i| self.resources[i].price))
            .unwrap_or(0.0)
    }
}

/// Where a deal stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Offered by one side (its slot), waiting for the other.
    Offered {
        by: [u32; 2],
    },
    Active,
    /// Over: why, in words.
    Ended {
        why: String,
    },
}

/// A deal between two towns of a region.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contract {
    pub id: u32,
    pub seller: [u32; 2],
    pub buyer: [u32; 2],
    pub resource: String,
    /// Per tick.
    pub amount: f32,
    /// Per month, from the buyer to the seller (for all of it delivered).
    pub fee: i64,
    /// Months it runs (0: until cancelled).
    pub months: u32,
    pub stage: Stage,
    /// Months it has run.
    #[serde(default)]
    pub age: u32,
    /// Months in a row the seller fell short.
    #[serde(default)]
    pub short: u32,
    /// The share delivered last month, as the seller's town saw it.
    #[serde(default = "full")]
    pub delivered: f32,
    /// Money owed to a town for a deal the other cancelled: (to, how
    /// much), until that town collects it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owed: Option<([u32; 2], i64)>,
}

fn full() -> f32 {
    1.0
}

impl Contract {
    pub fn is_active(&self) -> bool {
        self.stage == Stage::Active
    }

    pub fn involves(&self, slot: [u32; 2]) -> bool {
        self.seller == slot || self.buyer == slot
    }

    pub fn partner(&self, slot: [u32; 2]) -> [u32; 2] {
        if self.seller == slot {
            self.buyer
        } else {
            self.seller
        }
    }
}

/// The side of the border between two slots that are neighbours, seen
/// from `from` (0 north, 1 east, 2 south, 3 west).
pub fn side_towards(from: [u32; 2], to: [u32; 2]) -> Option<u8> {
    let (dx, dy) = (to[0] as i64 - from[0] as i64, to[1] as i64 - from[1] as i64);
    match (dx, dy) {
        (0, -1) => Some(0),
        (1, 0) => Some(1),
        (0, 1) => Some(2),
        (-1, 0) => Some(3),
        _ => None,
    }
}

/// What a town says of a deal it was offered.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Accepted,
    Declined(String),
    /// Somebody plays that town: they will answer.
    Waiting,
}

impl Region {
    fn contract_mut(&mut self, id: u32) -> Result<&mut Contract, String> {
        self.contracts.iter_mut().find(|c| c.id == id).ok_or_else(|| format!("no deal {id}"))
    }

    /// Offers a deal to a neighbour: `sells` when the town offering sells.
    #[allow(clippy::too_many_arguments)]
    pub fn offer(
        &mut self,
        rules: &Ruleset,
        from: [u32; 2],
        to: [u32; 2],
        resource: &str,
        amount: f32,
        fee: i64,
        months: u32,
        sells: bool,
    ) -> Result<u32, String> {
        let d = rules.neighbour_deals.as_ref().ok_or("these rules have no deals between towns")?;
        if !d.resources.iter().any(|r| r == resource) {
            return Err(format!("towns do not deal in {resource}"));
        }
        if side_towards(from, to).is_none() || self.city(to).is_none() {
            return Err("deals are made with a neighbour across a border".into());
        }
        if !(amount.is_finite() && amount > 0.0) || fee < 0 {
            return Err("the amount must be above 0 and the fee 0 or more".into());
        }
        let busy = self.contracts.iter().any(|c| !matches!(c.stage, Stage::Ended { .. }) && c.involves(from) && c.involves(to) && c.resource == resource);
        if busy {
            return Err("there is already a deal in that with that town".into());
        }
        let id = self.contracts.iter().map(|c| c.id + 1).max().unwrap_or(1);
        let (seller, buyer) = if sells { (from, to) } else { (to, from) };
        self.contracts.push(Contract {
            id,
            seller,
            buyer,
            resource: resource.to_string(),
            amount,
            fee,
            months,
            stage: Stage::Offered { by: from },
            age: 0,
            short: 0,
            delivered: 1.0,
            owed: None,
        });
        Ok(id)
    }

    /// The other side accepts an offer.
    pub fn accept(&mut self, id: u32, by: [u32; 2]) -> Result<(), String> {
        let c = self.contract_mut(id)?;
        match c.stage {
            Stage::Offered { by: from } if from != by && c.involves(by) => {
                c.stage = Stage::Active;
                Ok(())
            }
            _ => Err("that deal is not waiting for this town".into()),
        }
    }

    /// The other side declines an offer (or the side offering withdraws it).
    pub fn decline(&mut self, id: u32, by: [u32; 2]) -> Result<(), String> {
        let c = self.contract_mut(id)?;
        match c.stage {
            Stage::Offered { .. } if c.involves(by) => {
                c.stage = Stage::Ended { why: "declined".into() };
                Ok(())
            }
            _ => Err("that deal is not on offer".into()),
        }
    }

    /// One side cancels a deal in force; returns what it owes the other.
    pub fn cancel(&mut self, rules: &Ruleset, id: u32, by: [u32; 2]) -> Result<i64, String> {
        let fee_months = rules.neighbour_deals.as_ref().map_or(2.0, |d| d.break_fee);
        let name = self.city(by).map(|c| c.name.clone()).unwrap_or_default();
        let c = self.contract_mut(id)?;
        if !c.is_active() || !c.involves(by) {
            return Err("that deal is not in force for this town".into());
        }
        c.stage = Stage::Ended { why: format!("cancelled by {name}") };
        let fee = (c.fee as f32 * fee_months).round() as i64;
        c.owed = Some((c.partner(by), fee));
        Ok(fee)
    }

    /// A town collects what it is owed for deals the other side cancelled.
    pub fn collect(&mut self, slot: [u32; 2]) -> Vec<(u32, i64)> {
        let mut got = Vec::new();
        for c in self.contracts.iter_mut() {
            if let Some((to, fee)) = c.owed.filter(|(to, _)| *to == slot) {
                c.owed = None;
                let _ = to;
                got.push((c.id, fee));
            }
        }
        got
    }

    /// The seller's town reports a month: the share it delivered, and
    /// whether that ended the deal.
    pub fn report(&mut self, rules: &Ruleset, id: u32, delivered: f32) -> Result<(), String> {
        let strikes = rules.neighbour_deals.as_ref().map_or(3, |d| d.strikes);
        let c = self.contract_mut(id)?;
        if !c.is_active() {
            return Ok(());
        }
        c.delivered = delivered.clamp(0.0, 1.0);
        c.short = if c.delivered < 0.9 { c.short + 1 } else { 0 };
        c.age += 1;
        if c.short >= strikes {
            c.stage = Stage::Ended { why: "the seller fell short".into() };
        } else if c.months > 0 && c.age >= c.months {
            c.stage = Stage::Ended { why: "ran its course".into() };
        }
        Ok(())
    }

    /// The deals of a town that are not over.
    pub fn deals_of(&self, slot: [u32; 2]) -> Vec<&Contract> {
        self.contracts.iter().filter(|c| c.involves(slot) && !matches!(c.stage, Stage::Ended { .. })).collect()
    }

    /// Whether somebody else plays a town (on a region server): it then
    /// answers and reports for itself.
    fn played(&self, slot: [u32; 2], me: [u32; 2]) -> bool {
        slot != me && self.city(slot).is_some_and(|c| c.player.is_some())
    }

    /// The share of a deal a seller can deliver, judged from its summary
    /// (what it has to spare, against all it sells of that).
    pub fn can_deliver(&self, c: &Contract) -> f32 {
        let Some(s) = self.city(c.seller) else { return 0.0 };
        let spare = s.surplus.get(&c.resource).copied().unwrap_or(0.0);
        let sold: f32 = self.contracts.iter().filter(|o| o.is_active() && o.seller == c.seller && o.resource == c.resource).map(|o| o.amount).sum();
        (spare / sold.max(1e-3)).clamp(0.0, 1.0)
    }

    /// A town nobody plays answers an offer made to it, by what it has to
    /// spare or lacks and the fee.
    pub fn consider(&mut self, rules: &Ruleset, id: u32, ticks_a_month: f32) -> Answer {
        let Some(c) = self.contracts.iter().find(|c| c.id == id).cloned() else { return Answer::Declined("no such deal".into()) };
        let Stage::Offered { by } = c.stage else { return Answer::Declined("not on offer".into()) };
        let them = c.partner(by);
        if self.played(them, by) {
            return Answer::Waiting;
        }
        let Some(t) = self.city(them) else { return Answer::Declined("nobody lives there".into()) };
        let fair = rules.deal_price(&c.resource) * c.amount * ticks_a_month;
        let (ok, why) = if t.slot == c.seller {
            let spare = t.surplus.get(&c.resource).copied().unwrap_or(0.0);
            let sold: f32 = self.contracts.iter().filter(|o| o.is_active() && o.seller == them && o.resource == c.resource).map(|o| o.amount).sum();
            if spare - sold < c.amount * 0.8 {
                (false, format!("{} has not that much to spare", t.name))
            } else if (c.fee as f32) < fair * 0.8 {
                (false, format!("{} wants at least ${:.0} a month", t.name, (fair * 0.8).ceil()))
            } else {
                (true, String::new())
            }
        } else {
            let lack = t.deficit.get(&c.resource).copied().unwrap_or(0.0);
            if lack < c.amount * 0.3 {
                (false, format!("{} does not need it", t.name))
            } else if (c.fee as f32) > fair * 1.3 {
                (false, format!("{} pays at most ${:.0} a month", t.name, (fair * 1.3).floor()))
            } else {
                (true, String::new())
            }
        };
        if ok {
            let _ = self.accept(id, them);
            Answer::Accepted
        } else {
            let _ = self.decline(id, them);
            Answer::Declined(why)
        }
    }

    /// Offers the towns nobody plays make to the town in `slot` this
    /// month: to sell what they have to spare and it lacks, at a fair fee.
    pub fn neighbour_offers(&mut self, rules: &Ruleset, slot: [u32; 2], city: &City, ticks_a_month: f32) -> Vec<u32> {
        let (Some(d), Some(gb)) = (rules.neighbour_deals.as_ref(), city.glassbox.as_ref()) else { return Vec::new() };
        let mut made = Vec::new();
        for side in 0..4 {
            let Some(n) = self.neighbour(slot, side).cloned() else { continue };
            if self.played(n.slot, slot) {
                continue;
            }
            for r in &d.resources {
                let Some(ri) = rules.resource(r) else { continue };
                let lack = gb.deficit.get(ri).copied().unwrap_or(0.0);
                let spare = n.surplus.get(r).copied().unwrap_or(0.0);
                let pending =
                    self.contracts.iter().any(|c| !matches!(c.stage, Stage::Ended { .. }) && c.involves(slot) && c.involves(n.slot) && &c.resource == r);
                // Once in a while, not every month: a town has its own business.
                let turn = (city.month_index() as usize + side + r.len()) % 6 == 0;
                if pending || !turn || lack < 1.0 || spare < lack * 0.5 {
                    continue;
                }
                let amount = lack.min(spare * 0.8).max(1.0).round();
                let fee = (rules.deal_price(r) * amount * ticks_a_month * 1.1).round() as i64;
                if let Ok(id) = self.offer(rules, n.slot, slot, r, amount, fee, 12, true) {
                    made.push(id);
                }
            }
        }
        made
    }

    /// The gates of the open town's deals in force: through the crossings
    /// on both sides of the shared edge that carry what is sold (a seller
    /// sends all of it, a buyer takes what the seller can deliver).
    pub fn contract_gates(&self, rules: &Ruleset, slot: [u32; 2], city: &City) -> (Vec<Gate>, Vec<u32>) {
        let mine = city.crossings();
        let (w, l) = (city.width(), city.length());
        let mut gates = Vec::new();
        let mut unlinked = Vec::new();
        for c in self.contracts.iter().filter(|c| c.is_active() && c.involves(slot)) {
            let Some(ri) = rules.resource(&c.resource) else { continue };
            let partner = c.partner(slot);
            let (Some(side), Some(n)) = (side_towards(slot, partner), self.city(partner)) else { continue };
            let through: Vec<&Crossing> =
                mine.iter().filter(|x| x.side == side && x.carries(rules, ri) && n.crossings.iter().any(|o| x.joins(o) && o.carries(rules, ri))).collect();
            if through.is_empty() {
                unlinked.push(c.id);
                continue;
            }
            let selling = c.seller == slot;
            let share = if selling {
                1.0
            } else if self.played(c.seller, slot) {
                c.delivered
            } else {
                self.can_deliver(c)
            };
            let each = c.amount * share / through.len() as f32;
            for x in through {
                let mut g = Gate { at: x.tile(w, l), link: x.link.clone(), partner, deal: Some(c.id), ..Default::default() };
                let book = if selling { &mut g.export } else { &mut g.import };
                book.insert(c.resource.clone(), each);
                gates.push(g);
            }
        }
        (gates, unlinked)
    }
}

/// What one month of a deal came to, for the open town.
#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
    pub id: u32,
    /// The share delivered.
    pub share: f32,
    /// Money in (positive) or out.
    pub money: i64,
    pub text: String,
}

impl City {
    /// Whether the city plays with deals between towns.
    pub fn deals_on(&self) -> bool {
        self.glassbox.as_ref().zip(self.rules()).is_some_and(|(g, r)| g.on(r).deals && r.neighbour_deals.is_some())
    }

    /// Ticks in a month at the city's pace.
    pub fn ticks_a_month(&self) -> f32 {
        (crate::city::MS_PER_DAY * 30.0 / self.sim_interval_ms()) as f32
    }

    /// Settles the month of the town's deals (at `slot` of `region`): each
    /// side books its own money; the seller's town also reports what it
    /// delivered. Then the gates are opened afresh for the coming month.
    pub fn settle_deals(&mut self, region: &mut Region, slot: [u32; 2]) -> Vec<Settled> {
        let mut out = Vec::new();
        if !self.deals_on() {
            return out;
        }
        let Some(rules) = self.rules().cloned() else { return out };
        let d = rules.neighbour_deals.clone().unwrap();
        // What went through each deal's gates this month.
        let mut moved: BTreeMap<u32, (f32, u32)> = BTreeMap::new();
        if let Some(gb) = self.glassbox.as_mut() {
            for g in gb.gates.iter_mut() {
                if let Some(id) = g.deal {
                    let e = moved.entry(id).or_default();
                    e.0 += g.month[0] + g.month[1];
                    e.1 = e.1.max(g.ticks);
                    g.month = [0.0; 2];
                    g.ticks = 0;
                }
            }
        }
        let partner_name = |region: &Region, s: [u32; 2]| region.city(s).map_or_else(|| "the neighbour".to_string(), |c| c.name.clone());
        for (id, fee) in region.collect(slot) {
            let who = region.contracts.iter().find(|c| c.id == id).map(|c| partner_name(region, c.partner(slot))).unwrap_or_default();
            self.fund += fee;
            self.book(&format!("Deals: cancelled by {who}"), fee as f64);
            out.push(Settled { id, share: 0.0, money: fee, text: format!("{who} cancelled a deal and pays ${fee} for breaking it.") });
        }
        let ids: Vec<u32> = region.contracts.iter().filter(|c| c.is_active() && c.involves(slot)).map(|c| c.id).collect();
        for id in ids {
            let Some(c) = region.contracts.iter().find(|c| c.id == id).cloned() else { continue };
            let (went, ticks) = moved.get(&id).copied().unwrap_or((0.0, 0));
            let due = c.amount * ticks as f32;
            let name = partner_name(region, c.partner(slot));
            let res = rules.resource(&c.resource).map_or(c.resource.clone(), |i| rules.resources[i].name.to_lowercase());
            if c.seller == slot {
                // A month the gates did not run (just opened) counts as delivered.
                let share = if due > 1e-3 { (went / due).clamp(0.0, 1.0) } else { 1.0 };
                let mut money = (c.fee as f32 * share).round() as i64;
                let mut text = format!("Deal with {name}: {res} delivered {:.0}%, ${money} earned", share * 100.0);
                if share < 0.9 {
                    let penalty = (c.fee as f32 * d.penalty * (1.0 - share)).round() as i64;
                    money -= penalty;
                    text.push_str(&format!(", ${penalty} penalty for falling short"));
                }
                let _ = region.report(&rules, id, share);
                self.fund += money;
                self.book(&format!("Deals: {res} to {name}"), money as f64);
                if let Some(Stage::Ended { why }) = region.contracts.iter().find(|c| c.id == id).map(|c| c.stage.clone()) {
                    text.push_str(&format!(". The deal is over: {why}"));
                }
                out.push(Settled { id, share, money, text: text + "." });
            } else {
                // The seller's share: as it reported, or as its summary says.
                let played = region.city(c.seller).is_some_and(|s| s.player.is_some());
                let share = if played { c.delivered } else { region.can_deliver(&c) };
                let mut money = -((c.fee as f32 * share).round() as i64);
                let mut text = format!("Deal with {name}: {res} {:.0}% delivered, ${} paid", share * 100.0, -money);
                if share < 0.9 {
                    let penalty = (c.fee as f32 * d.penalty * (1.0 - share)).round() as i64;
                    money += penalty;
                    text.push_str(&format!(", ${penalty} penalty received"));
                }
                // A town nobody plays cannot report: its summary stands in.
                if !played {
                    let _ = region.report(&rules, id, share);
                }
                self.fund += money;
                self.book(&format!("Deals: {res} from {name}"), money as f64);
                if let Some(Stage::Ended { why }) = region.contracts.iter().find(|c| c.id == id).map(|c| c.stage.clone()) {
                    text.push_str(&format!(". The deal is over: {why}"));
                }
                let _ = went;
                out.push(Settled { id, share, money, text: text + "." });
            }
        }
        for s in &out {
            self.messages.push(s.text.clone());
        }
        self.apply_contracts(region, slot);
        out
    }

    /// Opens the gates of the town's deals in force (keeping the gates of
    /// the month's trade).
    pub fn apply_contracts(&mut self, region: &Region, slot: [u32; 2]) {
        let Some(rules) = self.rules().cloned() else { return };
        let (gates, _) = if self.deals_on() { region.contract_gates(&rules, slot, self) } else { (Vec::new(), Vec::new()) };
        let Some(gb) = self.glassbox.as_mut() else { return };
        gb.gates.retain(|g| g.deal.is_none());
        gb.gates.extend(gates);
    }

    /// Pays what cancelling a deal costs (to the other side).
    pub fn pay_break_fee(&mut self, fee: i64, partner: &str) {
        self.fund -= fee;
        self.book(&format!("Deals: cancelled with {partner}"), -(fee as f64));
        self.messages.push(format!("Deal with {partner} cancelled: ${fee} paid for breaking it."));
    }
}
