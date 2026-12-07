//! The mechanics of 0.2.91: kinds of industry and business, deals with the
//! neighbours, rewards and business deals, jails, fire risk, ageing
//! utilities and historic preservation. Each can be off, and a city with
//! them off runs exactly as before.

use std::sync::Arc;

use opencity_core::{deals::Stage, region::Region, rules::Ruleset, society::Mechanics, City, Footprints, StructureCode, Terrain, Tool};

fn rules_named(id: &str) -> Ruleset {
    let dir = format!("{}/../../assets/rules", env!("CARGO_MANIFEST_DIR"));
    let mut r: Ruleset = toml::from_str(&std::fs::read_to_string(format!("{dir}/{id}.toml")).unwrap()).unwrap();
    for script in r.scripts.clone() {
        opencity_core::gbx::compile(&mut r, &script, &std::fs::read_to_string(format!("{dir}/{script}")).unwrap()).unwrap();
    }
    if let Some(tree) = r.tech_tree.clone() {
        let text = std::fs::read_to_string(format!("{dir}/../techs/{tree}.toml")).unwrap();
        r.add_tech_tree(toml::from_str(&text).unwrap());
    }
    if let Some(set) = r.policy_set.clone() {
        let text = std::fs::read_to_string(format!("{dir}/../policies/{set}.toml")).unwrap();
        r.add_policy_set(toml::from_str(&text).unwrap());
    }
    r.validate().unwrap();
    r
}

/// The rules as they were in 0.2.90: without the sections of 0.2.91 (the
/// units they add stay: nothing builds them).
fn as_in_0290(mut r: Ruleset) -> Ruleset {
    r.branches.clear();
    r.branch_rules = Default::default();
    r.neighbour_deals = None;
    r.rewards.clear();
    r.business.clear();
    r.jails = None;
    r.fire_risk = None;
    r.ageing = None;
    r.preservation = None;
    for c in &mut r.caps {
        c.branches.clear();
    }
    let deals: Vec<String> = r.events.iter().filter(|e| e.choices.iter().any(|c| !c.effect.deal.is_empty())).map(|e| e.id.clone()).collect();
    r.events.retain(|e| !deals.contains(&e.id));
    r
}

/// The four mechanics of 0.2.90.
const SOCIETY: Mechanics = Mechanics { classes: true, caps: true, commute: true, cohorts: true, ..NONE };
const NONE: Mechanics = Mechanics {
    classes: false,
    caps: false,
    commute: false,
    cohorts: false,
    branches: false,
    deals: false,
    rewards: false,
    jails: false,
    fire: false,
    ageing: false,
    preservation: false,
};

/// A town of homes, works and shops along five streets, with a power plant,
/// water, a police station and a fire station.
fn town(rules: Ruleset, mechanics: Mechanics, seed: u64) -> City {
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), seed);
    c.use_rules(Arc::new(rules));
    c.glassbox.as_mut().unwrap().set_mechanics(mechanics);
    c.research_all();
    c.fund = 200_000;
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    for l in [8, 12, 16, 20, 24] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
        let _ = c.apply_tool(Tool::WaterPipe, (2, l), (44, l));
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap();
    let _ = c.apply_tool(Tool::WaterPipe, (7, 2), (7, 8));
    let _ = c.apply_tool(Tool::PumpingStation, (12, 4), (12, 4));
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneResidential, (2, 17), (20, 19)).unwrap();
    c.zone_density = 0;
    c.apply_tool(Tool::ZoneCommercial, (21, 17), (44, 19)).unwrap();
    c
}

fn save_json(c: &City) -> String {
    let mut out = Vec::new();
    opencity_core::save::save(c, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

fn run(c: &mut City, ticks: usize) {
    for _ in 0..ticks {
        c.simulate_round();
    }
}

/// Days of the calendar (month ends: events, rewards, deals).
fn days(c: &mut City, n: usize) {
    for _ in 0..n {
        c.update(opencity_core::city::MS_PER_DAY);
    }
}

fn same(a: &City, b: &City) {
    let (ja, jb) = (save_json(a), save_json(b));
    if ja != jb {
        let at = ja.bytes().zip(jb.bytes()).position(|(x, y)| x != y).unwrap_or(0);
        panic!("differ at {at}: {} | {}", &ja[at.saturating_sub(300)..(at + 200).min(ja.len())], &jb[at.saturating_sub(300)..(at + 200).min(jb.len())]);
    }
}

#[test]
fn shipped_rules_describe_the_new_mechanics() {
    let r = rules_named("glassbox");
    assert_eq!(r.supports(), Mechanics::ALL);
    assert_eq!(r.branches.len(), 6);
    assert!(r.rewards.len() >= 5 && r.business.len() == 5);
    let p = rules_named("pre-industrial");
    assert_eq!(p.supports(), Mechanics { jails: false, ..Mechanics::ALL }, "no crime map before 1800, so no jails");
    assert_eq!(p.branches.len(), 7);
    assert!(p.rewards.len() >= 5 && p.business.len() == 4);
    // Every zone unit belongs to a kind, so a city switching kinds on knows
    // the kind of every building it has.
    for r in [&r, &p] {
        for z in r.zones.iter().filter(|z| z.id != "residential") {
            for u in z.densities.iter().flat_map(|d| &d.units) {
                assert!(r.branch_of_unit(u).is_some(), "{}: {u} has no kind", r.id);
            }
        }
    }
}

#[test]
fn new_mechanics_off_run_exactly_as_before() {
    // The same town on the rules with and without the 0.2.91 sections:
    // with the new mechanics off, nothing differs, down to the last byte,
    // whether the mechanics of 0.2.90 are off or on.
    for (m, seed) in [(NONE, 7), (SOCIETY, 8)] {
        let mut a = town(rules_named("glassbox"), m, seed);
        let mut b = town(as_in_0290(rules_named("glassbox")), m, seed);
        days(&mut a, 120);
        days(&mut b, 120);
        assert!(a.population > 50);
        same(&a, &b);
        let text = save_json(&a);
        for key in ["\"branch\"", "\"civic\"", "\"rewards\"", "\"historic\"", "\"condition\"", "\"deal\"", "\"branches\""] {
            assert!(!text.contains(key), "{key} in a save without the new mechanics");
        }
    }
    // Rules that describe none of them ignore the switches.
    let mut d = town(as_in_0290(rules_named("glassbox")), Mechanics { classes: false, caps: false, commute: false, cohorts: false, ..Mechanics::ALL }, 7);
    let mut e = town(as_in_0290(rules_named("glassbox")), NONE, 7);
    days(&mut d, 60);
    days(&mut e, 60);
    d.glassbox.as_mut().unwrap().mechanics = NONE;
    same(&d, &e);
}

#[test]
fn old_saves_load_with_the_new_mechanics_off() {
    let path = format!("{}/tests/fixtures/pre-0290.ocsave.json", env!("CARGO_MANIFEST_DIR"));
    let mut c = opencity_core::save::load(std::fs::File::open(path).unwrap(), Footprints::builtin()).unwrap();
    c.use_rules(Arc::new(rules_named("glassbox")));
    assert!(c.glassbox.as_ref().unwrap().mechanics.is_off());
    run(&mut c, 20);
    // A 0.2.90 save with its four mechanics on keeps them, and no more.
    let mut s = c.clone();
    s.glassbox.as_mut().unwrap().set_mechanics(SOCIETY);
    run(&mut s, 20);
    let text = save_json(&s);
    let back = opencity_core::save::load(text.as_bytes(), Footprints::builtin()).unwrap();
    assert_eq!(back.glassbox.unwrap().mechanics, SOCIETY);
    assert!(!text.contains("\"branches\":") && !text.contains("\"jails\":"), "the new switches are not written while off");
    // Switched on, they are saved and come back.
    c.glassbox.as_mut().unwrap().set_mechanics(Mechanics::ALL);
    run(&mut c, 30);
    let text = save_json(&c);
    let back = opencity_core::save::load(text.as_bytes(), Footprints::builtin()).unwrap();
    assert_eq!(back.glassbox.unwrap().mechanics, Mechanics::ALL);
}

// ------------------------------------------------------------------ kinds

#[test]
fn industry_and_business_come_in_kinds() {
    let on = Mechanics { branches: true, classes: true, ..NONE };
    let mut c = town(rules_named("glassbox"), on, 3);
    c.zone_density = 2;
    c.apply_tool(Tool::ZoneCommercial, (21, 21), (44, 23)).unwrap();
    c.zone_density = 0;
    run(&mut c, 500);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let w = c.width();
    let mut by_kind = vec![0u32; rules.branches.len()];
    for (p, s) in c.layer.structures().filter(|(_, s)| s.unit.is_some() && s.code.is_zone() && s.code != StructureCode::Residential) {
        let b = gb.branch_at(&rules, p.0, p.1, w).unwrap_or_else(|| panic!("{p:?} has no kind"));
        let def = &rules.branches[b];
        // Each grows its own units, on its own zone.
        assert!(
            def.units.iter().flatten().any(|u| rules.unit(u) == s.unit.map(|u| u as usize)),
            "{p:?}: {} is not a unit of {}",
            rules.units[s.unit.unwrap() as usize].id,
            def.id
        );
        assert_eq!(rules.zone_for(s.code).map(|z| &rules.zones[z].id), Some(&def.zone));
        // Its staff are of its classes.
        if !def.classes.is_empty() {
            let class = gb.class_at(&rules, p.0, p.1, w).unwrap();
            assert!(def.classes.iter().any(|k| rules.class(k) == Some(class)), "{p:?} of {} is {}", def.id, rules.classes[class].id);
        }
        by_kind[b] += 1;
    }
    println!("buildings by kind {by_kind:?}, demand {:?}", gb.society.branch_capped);
    let id = |k: &str| rules.branch(k).unwrap();
    assert!(by_kind[id("heavy")] > 0 && by_kind[id("services")] > 0, "{by_kind:?}");
    assert!(by_kind[id("offices")] > 0, "offices grow on commercial land too: {by_kind:?}");
    // Demand per kind, and the map of kinds and their desirability.
    assert_eq!(gb.society.branch_demand.len(), rules.branches.len());
    let maps = gb.society_maps(&rules);
    assert!(maps.iter().any(|m| m.id == "branches" && m.palette.len() == rules.branches.len()));
    assert!(maps.iter().any(|m| m.id == "desire.hightech"));
    // Without the mechanic, the zones grow their own densities.
    let mut plain = town(rules_named("glassbox"), NONE, 3);
    run(&mut plain, 300);
    assert!(plain.glassbox.as_ref().unwrap().units.values().all(|u| u.branch.is_none()));
}

#[test]
fn high_tech_takes_over_dirty_industry_as_schooling_rises() {
    let mut r = rules_named("glassbox");
    r.branch_rules.every = 5;
    r.branch_rules.patience = 3;
    let on = Mechanics { branches: true, cohorts: true, classes: true, ..NONE };
    let mut c = town(r, on, 5);
    run(&mut c, 400);
    let rules = c.rules().unwrap().clone();
    let (heavy, tech) = (rules.branch("heavy").unwrap(), rules.branch("hightech").unwrap());
    let count = |c: &City, b: usize| c.glassbox.as_ref().unwrap().units.values().filter(|u| u.branch == Some(b as u8)).count();
    let before = (count(&c, heavy), count(&c, tech));
    // Schooled people move in and the works clean up: the air clears.
    let pollution = rules.layer("pollution").unwrap();
    for _ in 0..300 {
        let gb = c.glassbox.as_mut().unwrap();
        for u in gb.units.values_mut() {
            if let Some(f) = u.folk.as_mut() {
                f.schooling = [90.0, 90.0];
            }
        }
        gb.layers[pollution].iter_mut().for_each(|v| *v = 0.0);
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    let after = (count(&c, heavy), count(&c, tech));
    println!("dirty/high-tech before {before:?}, after {after:?}, turned {}, demand {:?}", gb.society.stats.turned, gb.society.branch_capped);
    assert!(before.0 > 0);
    assert!(gb.society.stats.turned > 0, "buildings turned over");
    assert!(after.1 > before.1, "high-tech grew: {before:?} -> {after:?}");
    assert!(after.0 < before.0, "dirty industry gave way: {before:?} -> {after:?}");
}

#[test]
fn caps_hold_the_kinds_they_name() {
    let mut r = rules_named("glassbox");
    // Freight holds farms, dirty industry and manufacturing, tightly.
    r.caps.retain(|c| c.id == "freight");
    r.caps[0].base = 30.0;
    let on = Mechanics { branches: true, caps: true, ..NONE };
    let mut c = town(r, on, 9);
    run(&mut c, 400);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let (heavy, tech) = (rules.branch("heavy").unwrap(), rules.branch("hightech").unwrap());
    println!("caps by kind {:?}", gb.society.branch_caps);
    assert_eq!(gb.society.branch_caps[heavy].cap, Some(0));
    assert!(gb.society.branch_caps[heavy].factor < 0.5, "{:?}", gb.society.branch_caps[heavy]);
    assert_eq!(gb.society.branch_caps[tech].cap, None, "high-tech does not ship by the lorryload");
    // The industrial zone as a whole is not held by it.
    let ind = rules.zones.iter().position(|z| z.id == "industrial").unwrap();
    assert!(gb.society.caps[ind].iter().all(|s| s.cap.is_none()));
}

// ------------------------------------------------------------------ deals

/// Two towns side by side: a power plant and pumps in the west one, with a
/// power line, a water main and a road to the shared edge; homes and no
/// plant in the east one, with the same crossings.
fn two_towns() -> (Region, City, City) {
    let rules = Arc::new(rules_named("glassbox"));
    let mut region = Region::new("Valley", [2, 1], 40, 1, Some("glassbox".into()));
    let make = |seed| {
        let mut c = City::new(Terrain::flat(40, 40), None, Footprints::builtin(), seed);
        c.use_rules(rules.clone());
        c.glassbox.as_mut().unwrap().set_mechanics(Mechanics::ALL);
        c.research_all();
        c.fund = 100_000;
        c.affairs.on = false;
        c
    };
    let mut west = make(1);
    west.apply_tool(Tool::CoalPlant, (4, 4), (4, 4)).unwrap();
    west.apply_tool(Tool::PumpingStation, (12, 4), (12, 4)).unwrap();
    west.apply_tool(Tool::Road, (2, 12), (39, 12)).unwrap();
    west.apply_tool(Tool::WaterPipe, (2, 12), (39, 12)).unwrap();
    west.apply_tool(Tool::Road, (6, 9), (6, 12)).unwrap();
    west.apply_tool(Tool::WaterPipe, (12, 6), (12, 12)).unwrap();
    west.apply_tool(Tool::PowerLine, (6, 7), (39, 7)).unwrap();
    let mut east = make(2);
    east.apply_tool(Tool::Road, (0, 12), (36, 12)).unwrap();
    east.apply_tool(Tool::WaterPipe, (0, 12), (36, 12)).unwrap();
    east.apply_tool(Tool::PowerLine, (0, 7), (10, 7)).unwrap();
    east.apply_tool(Tool::PowerLine, (10, 8), (10, 11)).unwrap();
    east.apply_tool(Tool::ZoneResidential, (2, 13), (30, 15)).unwrap();
    // A month for the west town to have power and water to spare.
    days(&mut west, 30);
    region.summarize([0, 0], "Westby", "w.json", &west);
    region.summarize([1, 0], "Eastholm", "e.json", &east);
    (region, west, east)
}

#[test]
fn towns_deal_in_power_water_and_rubbish() {
    let (mut region, mut west, mut east) = two_towns();
    let rules = west.rules().unwrap().clone();
    let w = region.city([0, 0]).unwrap();
    println!("west spare {:?}, crossings {:?}", w.surplus, w.crossings);
    assert!(w.crossings.iter().any(|c| c.is_pipe()), "a water main crosses the border");
    assert!(w.surplus["power"] > 50.0);
    // East asks to buy power at a fair fee; the west town (nobody plays
    // it) accepts. A mean fee is turned down.
    let ticks = east.ticks_a_month();
    let fair = (rules.deal_price("power") * 40.0 * ticks) as i64;
    let cheap = region.offer(&rules, [1, 0], [0, 0], "power", 40.0, fair / 4, 12, false).unwrap();
    assert!(matches!(region.consider(&rules, cheap, ticks), opencity_core::deals::Answer::Declined(_)));
    let id = region.offer(&rules, [1, 0], [0, 0], "power", 40.0, fair, 12, false).unwrap();
    assert_eq!(region.consider(&rules, id, ticks), opencity_core::deals::Answer::Accepted);
    // Its power comes through the power line: homes that had none get it.
    east.apply_contracts(&region, [1, 0]);
    let through: f32 = east.glassbox.as_ref().unwrap().gates.iter().filter(|g| g.deal == Some(id)).map(|g| g.import.get("power").copied().unwrap_or(0.0)).sum();
    assert!((through - 40.0).abs() < 0.1, "{through}");
    let before = east.fund;
    days(&mut east, 30);
    let power = rules.resource("power").unwrap();
    let gb = east.glassbox.as_ref().unwrap();
    println!("east: imported {}, unmet {}, pop {}", gb.balances.imported[power], gb.balances.unmet[power], east.population);
    assert!(gb.balances.imported[power] > 0.0);
    let out = east.settle_deals(&mut region, [1, 0]);
    println!("{out:?}");
    assert_eq!(out.len(), 1);
    assert!(out[0].money < 0 && east.fund < before + 1, "the buyer paid");
    // The seller falls short (its summary has little to spare): penalties,
    // and after three months the deal is over.
    region.cities.iter_mut().find(|c| c.slot == [0, 0]).unwrap().surplus.insert("power".into(), 8.0);
    for _ in 0..3 {
        let s = east.settle_deals(&mut region, [1, 0]);
        assert!(s.iter().any(|s| s.text.contains("penalty")), "{s:?}");
    }
    assert!(matches!(&region.contracts.iter().find(|c| c.id == id).unwrap().stage, Stage::Ended { why } if why.contains("short")));
    // A deal cancelled costs the side that cancels, and the other collects.
    region.summarize([0, 0], "Westby", "w.json", &west);
    let water = region.offer(&rules, [0, 0], [1, 0], "water", 20.0, 100, 0, true).unwrap();
    region.accept(water, [1, 0]).unwrap();
    let fee = region.cancel(&rules, water, [1, 0]).unwrap();
    assert_eq!(fee, 200);
    east.pay_break_fee(fee, "Westby");
    let got = west.settle_deals(&mut region, [0, 0]);
    assert!(got.iter().any(|s| s.money == 200), "{got:?}");
    // The seller's side: it sends what it sold and is paid for it.
    let sale = region.offer(&rules, [0, 0], [1, 0], "power", 30.0, 300, 0, true).unwrap();
    region.accept(sale, [1, 0]).unwrap();
    west.apply_contracts(&region, [0, 0]);
    let before = west.fund;
    days(&mut west, 30);
    let gb = west.glassbox.as_ref().unwrap();
    println!("west exported {}", gb.balances.exported[power]);
    assert!(gb.balances.exported[power] > 0.0);
    let s = west.settle_deals(&mut region, [0, 0]);
    assert!(s.iter().any(|s| s.id == sale && s.money > 0), "{s:?}");
    assert!(west.fund > before - 5000);
    // Rubbish trucks across the road, too: a deal in it opens a gate on the road.
    let rubbish = region.offer(&rules, [1, 0], [0, 0], "waste", 5.0, 50, 0, false).unwrap();
    region.accept(rubbish, [0, 0]).unwrap();
    let (gates, unlinked) = region.contract_gates(&rules, [1, 0], &east);
    assert!(unlinked.is_empty());
    assert!(gates.iter().any(|g| g.deal == Some(rubbish) && g.link == "street"));
    // A town that plays without the mechanic opens no gates for its deals.
    east.glassbox.as_mut().unwrap().set_mechanics(NONE);
    east.apply_contracts(&region, [1, 0]);
    assert!(east.glassbox.as_ref().unwrap().gates.iter().all(|g| g.deal.is_none()));
}

#[test]
fn towns_nobody_plays_offer_what_they_have_to_spare() {
    let (mut region, _west, mut east) = two_towns();
    let rules = east.rules().unwrap().clone();
    days(&mut east, 60);
    let ticks = east.ticks_a_month();
    let mut offers = Vec::new();
    for _ in 0..6 {
        offers.extend(region.neighbour_offers(&rules, [1, 0], &east, ticks));
        east.date.month = east.date.month % 12 + 1;
    }
    println!("{:?}", region.contracts);
    assert!(!offers.is_empty(), "the west town offers to sell what east lacks");
    let c = region.contracts.iter().find(|c| c.id == offers[0]).unwrap();
    assert_eq!((c.seller, c.buyer), ([0, 0], [1, 0]));
    assert!(matches!(c.stage, Stage::Offered { by } if by == [0, 0]));
}

// ------------------------------------------------------------------ rewards

#[test]
fn rewards_are_earned_and_built() {
    let on = Mechanics { rewards: true, ..NONE };
    let mut r = rules_named("glassbox");
    let statue = r.rewards.iter_mut().find(|x| x.id == "statue").unwrap();
    (statue.population, statue.approval) = (100, 0.2);
    let mut c = town(r, on, 4);
    c.affairs.on = false;
    // The university waits for its reward.
    assert!(c.tool_locked_by(Tool::University).is_some_and(|t| t.contains("University")));
    assert!(c.apply_tool(Tool::University, (30, 30), (30, 30)).is_err());
    let p = c.rewards();
    let statue = p.iter().find(|p| p.id == "statue").unwrap();
    println!("{statue:?}");
    assert!(!statue.earned && statue.share < 1.0);
    // The city grows and its mayor is liked: the statue is earned at a month's end.
    days(&mut c, 120);
    println!("{:?} people {}", c.rewards().iter().find(|p| p.id == "statue"), c.population);
    assert!(c.rewards().iter().any(|p| p.id == "statue" && p.earned));
    assert!(c.news.iter().any(|n| n.text.contains("statue")), "the news says so");
    // Built with the Landmark tool, once.
    c.landmark = Some("statue".into());
    let fund = c.fund;
    c.apply_tool(Tool::Landmark, (30, 26), (30, 26)).unwrap();
    assert_eq!(c.fund, fund - 1500);
    let unit = c.rules().unwrap().unit("founders_statue").unwrap() as u16;
    assert!(c.layer.structures().any(|(_, s)| s.unit == Some(unit) && s.code == StructureCode::Landmark));
    assert!(c.apply_tool(Tool::Landmark, (34, 26), (34, 26)).is_err(), "one statue only");
    // Its effects are its unit's: approval for the mayor.
    run(&mut c, 30);
    assert!(c.approval_factors().iter().any(|(n, p)| n.contains("statue") && *p > 0.0));
    // Without the mechanic nothing is held back.
    let free = town(rules_named("glassbox"), NONE, 4);
    assert!(free.tool_locked_by(Tool::University).is_none());
}

#[test]
fn business_deals_pay_until_they_are_broken() {
    let on = Mechanics { rewards: true, ..NONE };
    let mut c = town(rules_named("glassbox"), on, 6);
    c.affairs.on = false;
    // An event offers the casino; the mayor signs.
    c.trigger_event("casino_offer").unwrap();
    let q = c.question().unwrap();
    assert!(q.options[0].does.contains("Casino"), "{:?}", q.options);
    c.decide(0).unwrap();
    assert_eq!(c.business_deals().len(), 1);
    // Placed, it pays every month.
    c.landmark = Some("casino".into());
    c.apply_tool(Tool::Landmark, (30, 26), (30, 26)).unwrap();
    c.date.day = 30;
    days(&mut c, 1);
    let paid = c.budget().get("Deals: Casino").copied().unwrap_or(0.0);
    assert_eq!(paid, 900.0);
    // Crime around it.
    run(&mut c, 20);
    let crime = c.rules().unwrap().layer("crime").unwrap();
    let at = c.business_deals()[0].at.unwrap();
    assert!(c.glassbox.as_ref().unwrap().layer_value(crime, at.0, at.1, c.width()) > 1.0);
    // Pulled down, the deal is broken and the city pays.
    c.apply_tool(Tool::Destroy, at, (at.0 + 1, at.1 + 1)).unwrap();
    c.date.day = 30;
    days(&mut c, 1);
    assert!(c.business_deals().is_empty());
    let penalty = c.budget().get("Deals: Casino (penalty)").copied().unwrap_or(0.0);
    assert_eq!(penalty, -5400.0, "penalty paid");
    // Ending one early does the same.
    c.trigger_event("data_centre_offer").unwrap();
    c.decide(0).unwrap();
    c.landmark = Some("data_centre".into());
    c.apply_tool(Tool::Landmark, (30, 26), (30, 26)).unwrap();
    let fund = c.fund;
    c.end_deal("data_centre").unwrap();
    assert_eq!(c.fund, fund - 7200);
    // Without the mechanic, such events never come up and sign nothing.
    let mut off = town(rules_named("glassbox"), NONE, 6);
    off.trigger_event("casino_offer").unwrap();
    off.decide(0).unwrap();
    assert!(off.business_deals().is_empty());
}

// ------------------------------------------------------------------ smaller pieces

#[test]
fn full_jails_make_the_police_weaker() {
    let run_with = |cells: f32| {
        let mut r = rules_named("glassbox");
        for u in r.units.iter_mut().filter(|u| u.id == "police_station") {
            u.jail = cells;
        }
        let mut c = town(r, Mechanics { jails: true, ..NONE }, 12);
        c.apply_tool(Tool::PoliceDept, (24, 21), (24, 21)).unwrap();
        // Crime: people with no work to go to.
        let crime = c.rules().unwrap().layer("crime").unwrap();
        for _ in 0..400 {
            c.glassbox.as_mut().unwrap().layers[crime].iter_mut().for_each(|v| *v += 0.5);
            c.simulate_round();
        }
        let gb = c.glassbox.as_ref().unwrap();
        let cover = c.rules().unwrap().layer("police_safety").unwrap();
        println!("caught {} a tick, police cover {}", gb.civic.caught, gb.layers[cover].iter().sum::<f32>());
        (gb.civic.held, gb.civic.cells, gb.civic.police, gb.layers[crime].iter().sum::<f32>())
    };
    let (held, cells, police, crime) = run_with(2.0);
    let (held2, cells2, police2, crime2) = run_with(5000.0);
    println!("tiny jail: {held:.0}/{cells:.0} police {police:.2} crime {crime:.0}; big: {held2:.0}/{cells2:.0} police {police2:.2} crime {crime2:.0}");
    assert!(held <= cells + 1e-3 && held > cells * 0.8, "the cells fill");
    assert!(police < 0.6, "full jails: the police lose their grip");
    assert!(police2 > 0.99 && held2 > held);
    assert!(crime > crime2, "more crime with full jails");
}

#[test]
fn fire_risk_grows_with_age_size_and_kind() {
    let on = Mechanics { fire: true, branches: true, ..NONE };
    let mut c = town(rules_named("glassbox"), on, 14);
    c.glassbox.as_mut().unwrap().disasters_off = true;
    run(&mut c, 300);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let w = c.width();
    let risk = |p: (u32, u32)| {
        let s = c.layer.structure_at(p.0, p.1).unwrap();
        gb.fire_risk(&rules, s.unit.unwrap() as usize, s.level, p.1 * w + p.0)
    };
    let of = |code: StructureCode| -> Vec<f32> { c.layer.structures().filter(|(_, s)| s.code == code && s.unit.is_some()).map(|(p, _)| risk(p)).collect() };
    let (homes, works) = (of(StructureCode::Residential), of(StructureCode::Industrial));
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    println!("homes {:.2}, works {:.2}", mean(&homes), mean(&works));
    assert!(mean(&works) > mean(&homes) * 1.3, "dirty works burn more easily");
    // Older is riskier.
    let p = c.layer.structures().find(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some()).unwrap().0;
    let young = risk(p);
    c.glassbox.as_mut().unwrap().units.get_mut(&(p.1 * w + p.0)).unwrap().age += 1200 * 10;
    let gb = c.glassbox.as_ref().unwrap();
    let s = c.layer.structure_at(p.0, p.1).unwrap();
    let old = gb.fire_risk(&rules, s.unit.unwrap() as usize, s.level, p.1 * w + p.0);
    assert!(old > young * 1.8, "{young} -> {old}");
    // It is a map, and fires break out where the risk is.
    assert!(gb.society_maps(&rules).iter().any(|m| m.id == "fire.risk"));
    let mut hits_works = 0;
    let mut d = c.clone();
    for _ in 0..200 {
        let e = d.strike("fire").unwrap();
        hits_works += (c.layer.structure_at(e.at.0, e.at.1).map(|s| s.code) == Some(StructureCode::Industrial)) as u32;
    }
    let all = c.layer.structures().filter(|(_, s)| s.code.is_zone() && s.unit.is_some()).count();
    let share_works = works.len() as f32 / all as f32;
    println!("fires at works {hits_works}/200, works are {:.0}% of buildings", share_works * 100.0);
    assert!(hits_works as f32 / 200.0 > share_works, "fires prefer the risky works");
}

#[test]
fn utilities_wear_and_are_refurbished() {
    let on = Mechanics { ageing: true, ..NONE };
    let mut c = town(rules_named("glassbox"), on, 15);
    let power = c.rules().unwrap().resource("power").unwrap();
    run(&mut c, 60);
    let fresh = c.glassbox.as_ref().unwrap().balances.produced[power];
    // Years of wear, at once.
    let w = c.width();
    let key = 2 * w + 2;
    c.glassbox.as_mut().unwrap().units.get_mut(&key).unwrap().condition = Some(0.2);
    run(&mut c, 3);
    let worn = c.glassbox.as_ref().unwrap().balances.produced[power];
    println!("power made: new {fresh:.0}, worn {worn:.0}");
    assert!(worn < fresh * 0.75);
    // It wears by itself, too.
    run(&mut c, 100);
    assert!(c.glassbox.as_ref().unwrap().units[&key].condition.unwrap() < 0.2);
    // Refurbished, it is as good as new, for a price.
    let (cost, cond) = c.refurbish_cost(2, 2).unwrap();
    assert!(cost > 0 && cond < 0.2);
    let fund = c.fund;
    assert_eq!(c.refurbish(3, 3).unwrap(), cost, "any tile of it will do");
    assert_eq!(c.fund, fund - cost as i64);
    run(&mut c, 3);
    assert!(c.glassbox.as_ref().unwrap().balances.produced[power] > worn * 1.3);
    // The mains leak as they wear, and are renewed.
    c.glassbox.as_mut().unwrap().civic.mains = Some(0.1);
    let (cost, _) = c.mains_cost().unwrap();
    assert!(cost > 0);
    c.renew_mains().unwrap();
    assert!(c.glassbox.as_ref().unwrap().civic.mains.is_none());
    // A road is not a utility.
    assert!(c.refurbish_cost(10, 8).is_none());
}

#[test]
fn worn_utilities_are_announced_with_a_button() {
    let on = Mechanics { ageing: true, ..NONE };
    let mut c = town(rules_named("glassbox"), on, 15);
    days(&mut c, 5);
    // As new: nothing to say.
    assert!(c.advice().iter().all(|a| a.action.is_none()));
    assert!(c.worn_utilities(0.75).is_empty());
    // Just above the first warning, the coal plant wears past it: the news
    // says so, with what refurbishing costs.
    let w = c.width();
    let key = 2 * w + 2;
    c.glassbox.as_mut().unwrap().units.get_mut(&key).unwrap().condition = Some(0.7502);
    days(&mut c, 10);
    let said: Vec<&str> = c.news.iter().map(|n| n.text.as_str()).filter(|t| t.contains("worn to 75%")).collect();
    println!("{said:?}");
    assert_eq!(said.len(), 1, "one warning, once");
    assert!(said[0].contains("coal") && said[0].contains("Refurbish it for $"), "{}", said[0]);
    // The advice lists it with a button that refurbishes it.
    let advice = c.advice();
    let a = advice.iter().find(|a| matches!(a.action, Some(opencity_core::mayor::AdviceAction::Refurbish { .. }))).expect("advice to refurbish");
    println!("{}", a.text);
    assert_eq!(a.at, Some((2, 2)));
    let Some(opencity_core::mayor::AdviceAction::Refurbish { at, cost }) = a.action else { unreachable!() };
    assert_eq!(c.refurbish(at.0, at.1).unwrap(), cost);
    assert!(c.advice().iter().all(|a| a.action.is_none()), "refurbished, nothing left to do");
    // Worn mains: advice to renew them.
    c.glassbox.as_mut().unwrap().civic.mains = Some(0.6);
    assert!(c.advice().iter().any(|a| matches!(a.action, Some(opencity_core::mayor::AdviceAction::RenewMains { .. })) && a.text.contains("mains")));
    // Without the mechanic, nothing wears and nothing is said.
    let mut off = town(rules_named("glassbox"), NONE, 15);
    days(&mut off, 5);
    assert!(off.worn_utilities(1.1).is_empty() && off.advice().iter().all(|a| a.action.is_none()));
}

#[test]
fn historic_buildings_are_never_redeveloped() {
    let on = Mechanics { preservation: true, ..NONE };
    let mut c = town(rules_named("glassbox"), on, 16);
    run(&mut c, 120);
    let w = c.width();
    let (p, s) = c.layer.structures().find(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some()).map(|(p, s)| (p, s.clone())).unwrap();
    let land = c.rules().unwrap().layer("land_value").unwrap();
    let before_value = c.glassbox.as_ref().unwrap().layer_value(land, p.0, p.1, w);
    let fund = c.fund;
    let cost = c.set_historic(p.0, p.1, true).unwrap();
    assert_eq!(cost, 40);
    assert_eq!(c.fund, fund - 40);
    assert!(c.set_historic(2, 8, true).is_err(), "a road cannot be historic");
    // Whatever happens around it, it stays as it is.
    run(&mut c, 600);
    let now = c.layer.structure_at(p.0, p.1).unwrap();
    assert_eq!((now.unit, now.level, now.graphic), (s.unit, s.level, s.graphic));
    assert!(c.glassbox.as_ref().unwrap().units[&(p.1 * w + p.0)].historic);
    // A landmark: the land around is worth more.
    let after_value = c.glassbox.as_ref().unwrap().layer_value(land, p.0, p.1, w);
    println!("land value {before_value:.1} -> {after_value:.1}");
    assert!(after_value > before_value);
    assert!(c.glassbox.as_ref().unwrap().society_maps(c.rules().unwrap()).iter().any(|m| m.id == "historic"));
}

#[test]
fn a_pre_industrial_town_plays_with_its_kinds() {
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 4);
    c.use_rules(Arc::new(rules_named("pre-industrial")));
    c.glassbox.as_mut().unwrap().set_mechanics(Mechanics::ALL);
    opencity_core::scenario::demo_town(&mut c);
    run(&mut c, 600);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    println!("kinds {:?} demand {:?}", gb.society.stats.branch_buildings, gb.society.branch_capped);
    assert!(c.population > 50);
    assert!(gb.society.stats.branch_buildings.iter().sum::<u32>() > 5);
    assert!(!gb.on(&rules).jails, "no jails before 1800");
    assert!(gb.society_maps(&rules).iter().any(|m| m.id == "fire.risk"));
}

// ------------------------------------------------------------------ balance

/// A planned town (works north, shops, then homes down to parks and a
/// lake; schools, a hospital, police and fire on the east side), `scale`
/// times as many rows of blocks. Run the report with
/// `cargo test --release -p opencity-core --test mechanics -- --ignored --nocapture`.
fn planned_town(mechanics: Mechanics, rows: u32) -> City {
    let len = 13 + rows * 12 + 6;
    let mut t = Terrain::flat(44, len);
    t.level_area(0, len - 3, 43, len - 1, -1); // the lake
    let mut c = City::new(t, None, Footprints::builtin(), 21);
    c.use_rules(Arc::new(rules_named("glassbox")));
    c.glassbox.as_mut().unwrap().set_mechanics(mechanics);
    c.research_all();
    c.fund = 500_000;
    c.affairs.on = false;
    // The report follows approval; a vote would stop the clock.
    c.mayor.elections = false;
    let bottom = len - 5;
    c.apply_tool(Tool::Road, (0, 4), (43, 4)).unwrap();
    for l in (8..=bottom).step_by(4) {
        c.apply_tool(Tool::Road, (2, l), (42, l)).unwrap();
        let _ = c.apply_tool(Tool::WaterPipe, (2, l), (42, l));
    }
    for w in [2, 21, 42] {
        c.apply_tool(Tool::Road, (w, 4), (w, bottom)).unwrap();
        let _ = c.apply_tool(Tool::WaterPipe, (w, 4), (w, bottom));
    }
    let _ = c.apply_tool(Tool::WaterPipe, (2, 4), (42, 4));
    c.apply_tool(Tool::CoalPlant, (4, 1), (4, 1)).unwrap();
    let _ = c.apply_tool(Tool::PumpingStation, (12, 1), (12, 1));
    let _ = c.apply_tool(Tool::WaterTreatment, (16, 1), (16, 1));
    let _ = c.apply_tool(Tool::Dump, (24, 1), (24, 1));
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneIndustrial, (3, 5), (41, 7)).unwrap();
    c.zone_density = 0;
    c.apply_tool(Tool::ZoneCommercial, (3, 9), (41, 11)).unwrap();
    for k in 0..rows * 3 {
        let l = 13 + k * 4;
        if k % 3 == 2 {
            c.zone_density = 1;
            c.apply_tool(Tool::ZoneCommercial, (3, l), (20, l + 2)).unwrap();
            c.zone_density = 0;
        } else {
            c.apply_tool(Tool::ZoneResidential, (3, l), (20, l + 2)).unwrap();
        }
        c.apply_tool(Tool::ZoneResidential, (22, l), (30, l + 2)).unwrap();
        // Services on the east side.
        let tools = [Tool::School, Tool::Hospital, Tool::PoliceDept, Tool::FireDept, Tool::HighSchool, Tool::Park];
        let _ = c.apply_tool(tools[k as usize % tools.len()], (33, l), (33, l));
        let _ = c.apply_tool(Tool::Park, (39, l), (39, l));
    }
    for w in (3..28).step_by(2) {
        let _ = c.apply_tool(Tool::Park, (w, bottom + 1), (w, bottom + 1));
    }
    c
}

/// The bigger services of the city town, by band and block.
fn city_service(k: u32, b: u32) -> Option<Tool> {
    Some(match (k, b) {
        (2, 0) => Tool::CityHall,
        (2, 5) | (11, 2) => Tool::Museum,
        (6, 2) | (15, 3) => Tool::HighSchool,
        (3 | 8 | 12 | 17, 1 | 4) => Tool::Hospital,
        (4 | 13, 0 | 2 | 4) | (7 | 16, 1 | 3 | 5) => Tool::School,
        _ => return None,
    })
}

/// The tech park of a city town (or a district): blocks among the homes
/// and schools, left empty when the town is laid out.
fn tech_blocks(bands: usize, blocks: u32) -> Vec<(u32, u32)> {
    if bands > 16 {
        vec![(15, blocks - 2), (15, blocks - 1), (16, blocks - 2), (16, blocks - 1)]
    } else {
        vec![(7, blocks - 1)]
    }
}

/// The player zones the tech park, once the people are schooled: works on
/// clean land, where high-tech can settle.
fn zone_tech_park(c: &mut City) {
    let blocks = (c.width() - 6) / 11;
    let bands = ((c.length() - 17) / 4) as usize;
    for (k, b) in tech_blocks(bands, blocks) {
        let (w0, l) = (2 + 11 * b, 9 + 4 * k);
        let end = match city_service(k, b) {
            Some(Tool::Hospital) => w0 + 4,
            Some(Tool::CityHall | Tool::HighSchool) => w0 + 6,
            Some(_) => w0 + 7,
            None => w0 + 8,
        };
        c.zone_density = 0;
        c.apply_tool(Tool::ZoneIndustrial, (w0 + 1, l), (end, l + 2)).unwrap();
    }
}

/// What each band of a city town is: zone and density.
const CITY_BANDS: [(Tool, u8); 18] = [
    (Tool::ZoneIndustrial, 0),
    (Tool::ZoneIndustrial, 1),
    (Tool::ZoneCommercial, 1),
    (Tool::ZoneResidential, 0),
    (Tool::ZoneResidential, 1),
    (Tool::ZoneCommercial, 0),
    (Tool::ZoneResidential, 0),
    (Tool::ZoneResidential, 1),
    (Tool::ZoneCommercial, 0),
    (Tool::ZoneIndustrial, 0),
    (Tool::ZoneIndustrial, 1),
    (Tool::ZoneCommercial, 1),
    (Tool::ZoneResidential, 0),
    (Tool::ZoneResidential, 1),
    (Tool::ZoneCommercial, 0),
    (Tool::ZoneResidential, 0),
    (Tool::ZoneResidential, 1),
    (Tool::ZoneResidential, 0),
];

/// A city laid out as a player would for a few thousand people: the plants
/// and utilities along the north edge, then two districts, each with its
/// works (behind a band of shops and offices) within a commute of its
/// neighbourhoods of homes, which have shops every third band. Avenues
/// every eleven tiles; at the end of every block a police station, a fire
/// station or a park, so that the trucks and cars reach every street;
/// schools every other block, hospitals, two high schools, a city hall, a
/// museum, bus stops, a nuclear plant by each district's works, and the main
/// road off the map to the neighbours both ways; land for a tech park
/// among the homes in the south-east. With `short`, the works
/// are a quarter of that (the land for the rest left empty): a city short
/// of jobs and goods.
fn city_town(mechanics: Mechanics, short: bool, seed: u64) -> City {
    city_town_sized(mechanics, short, seed, CITY_BANDS.len(), 6)
}

/// The city town with its first `bands` bands and `blocks` blocks (of six)
/// from the west: `(9, 3)` is one district, a quarter of the city.
fn city_town_sized(mechanics: Mechanics, short: bool, seed: u64, bands: usize, blocks: u32) -> City {
    let width = 6 + 11 * blocks;
    let top = 8u32;
    let bottom = top + 4 * bands as u32;
    // Six rows of parkland by the lake, room for a university.
    let len = bottom + 9;
    let mut t = Terrain::flat(width, len);
    t.level_area(0, len - 2, width - 1, len - 1, -1); // the lake
    let mut c = City::new(t, None, Footprints::builtin(), seed);
    c.use_rules(Arc::new(rules_named("glassbox")));
    c.glassbox.as_mut().unwrap().set_mechanics(mechanics);
    c.research_all();
    c.fund = 2_000_000;
    c.affairs.on = false;
    c.mayor.elections = false;
    let mut failed = Vec::new();
    let mut try_tool = |c: &mut City, tool: Tool, a: (u32, u32), b: (u32, u32)| {
        if c.apply_tool(tool, a, b).is_err() {
            failed.push(format!("{tool:?}@{a:?}"));
        }
    };
    // The plants and works between two roads along the north edge.
    try_tool(&mut c, Tool::Road, (0, 0), (width - 1, 0));
    for w in [7, 25, 38, 47, 62].into_iter().filter(|&w| w < width) {
        try_tool(&mut c, Tool::Road, (w, 0), (w, top));
    }
    for (tool, at) in [
        (Tool::CoalPlant, (1, 1)),
        (Tool::CoalPlant, (8, 1)),
        (Tool::Recycling, (14, 1)),
        (Tool::Incinerator, (14, 4)),
        (Tool::Waterworks, (17, 1)),
        (Tool::Waterworks, (17, 4)),
        (Tool::WaterTreatment, (21, 1)),
        (Tool::WaterTreatment, (21, 4)),
        (Tool::Station, (26, 1)),
        (Tool::Station, (26, 4)),
        (Tool::WaterTreatment, (30, 1)),
        (Tool::CoalPlant, (40, 1)),
        (Tool::Dump, (64, 1)),
    ] {
        if at.0 + 5 < width {
            try_tool(&mut c, tool, at, at);
        }
    }
    let _ = c.apply_tool(Tool::WaterPipe, (16, 1), (16, top));
    let _ = c.apply_tool(Tool::WaterPipe, (20, 1), (20, top));
    let _ = c.apply_tool(Tool::WaterPipe, (29, 1), (29, top));
    // Streets: one every four rows, the first off the map at both ends;
    // avenues every eleven tiles; water mains under all of them.
    try_tool(&mut c, Tool::Road, (0, top), (width - 1, top));
    let _ = c.apply_tool(Tool::WaterPipe, (1, top), (width - 2, top));
    for l in (top + 4..=bottom).step_by(4) {
        // Between the two bands of each district's works, the street
        // leaves room for its nuclear plant in the west.
        let from = if l == top + 4 || l == top + 40 { 13 } else { 2 };
        try_tool(&mut c, Tool::Road, (from, l), (2 + 11 * blocks, l));
        let _ = c.apply_tool(Tool::WaterPipe, (from, l), (2 + 11 * blocks, l));
    }
    for w in (2..=2 + 11 * blocks).step_by(11) {
        try_tool(&mut c, Tool::Road, (w, top), (w, bottom));
        let _ = c.apply_tool(Tool::WaterPipe, (w, top), (w, bottom));
    }
    let big = city_service;
    for (k, &(tool, density)) in CITY_BANDS.iter().enumerate().take(bands) {
        let k = k as u32;
        let l = top + 1 + k * 4;
        if k == 0 || k == 9 {
            // Each district's works have their nuclear plant, within a
            // commute of the homes.
            try_tool(&mut c, Tool::NuclearPlant, (3, l), (3, l));
        }
        if short && tool == Tool::ZoneIndustrial && k != 0 {
            continue; // land left for the works the city is short of
        }
        let works = tool == Tool::ZoneIndustrial;
        for b in 0..blocks {
            let w0 = 2 + 11 * b;
            if works && b == 0 {
                continue;
            }
            let w1 = w0 + 1;
            // A big service takes the east of the block, from its size.
            let mut zone_end = w0 + 8;
            if let Some(s) = big(k, b).filter(|_| !works) {
                let wide = match s {
                    Tool::Hospital => 6,
                    Tool::CityHall | Tool::HighSchool => 4,
                    _ => 3,
                };
                zone_end = w0 + 10 - wide;
                try_tool(&mut c, s, (zone_end + 1, l), (zone_end + 1, l));
            } else {
                // A small one at the east end: police, fire or a park.
                let s = match (k + b) % 3 {
                    0 => Tool::PoliceDept,
                    1 => Tool::FireDept,
                    _ if works => Tool::FireDept,
                    _ => Tool::Park,
                };
                let s = if (k, b) == (2, 1) { Tool::MayorsOffice } else { s };
                try_tool(&mut c, s, (w0 + 9, l), (w0 + 9, l));
            }
            let _ = c.apply_tool(Tool::Park, (w0 + 9, l + 2), (w0 + 10, l + 2));
            // The tech park is left empty for now (see `zone_tech_park`).
            if tech_blocks(bands, blocks).contains(&(k, b)) {
                continue;
            }
            c.zone_density = density;
            try_tool(&mut c, tool, (w1, l), (zone_end, l + 2));
            c.zone_density = 0;
        }
        if k % 4 == 1 {
            for w in [2, 24, 46].into_iter().filter(|&w| w < 11 * blocks) {
                let _ = c.apply_tool(Tool::BusStop, (w + 1, l), (w + 1, l));
            }
        }
    }
    // Parks by the lake, with room between them for what the city earns
    // (and in the middle for a university).
    for w in (3..2 + 11 * blocks).step_by(4).filter(|w| !(24..36).contains(w)) {
        let _ = c.apply_tool(Tool::Park, (w, bottom + 1), (w, bottom + 1));
    }
    if !failed.is_empty() {
        eprintln!("city town: could not build {}", failed.join(", "));
    }
    c
}

/// One district of the city town, a quarter of it: its works with their
/// nuclear plant, shops and offices, homes with their services.
fn district(mechanics: Mechanics, seed: u64) -> City {
    city_town_sized(mechanics, false, seed, 9, 3)
}

#[test]
#[cfg_attr(debug_assertions, ignore = "a few minutes unoptimised: run with --release")]
fn a_well_laid_out_district_stays_content_with_every_mechanic() {
    // The same district with the mechanics off and with those a new city
    // plays with: the mechanics must not drag a well-run place down.
    let mut off = district(NONE, 31);
    let mut on = district(Mechanics::NEW_CITY, 31);
    days(&mut off, 150);
    days(&mut on, 150);
    let gb = on.glassbox.as_ref().unwrap();
    let s = &gb.society.stats;
    println!(
        "off: {} people, approval {:.0}% (now {:.0}%); on: {} people, approval {:.0}% (now {:.0}%), jobless {:.0}%, kinds {:?}, residents by class {:?}, jobs by class {:?}",
        off.population,
        off.approval_target() * 100.0,
        off.mayor.approval * 100.0,
        on.population,
        on.approval_target() * 100.0,
        on.mayor.approval * 100.0,
        gb.jobless * 100.0,
        s.branch_buildings,
        s.residents,
        s.jobs
    );
    assert!(off.population > 800 && on.population > 800, "{} {}", off.population, on.population);
    assert!(on.population as f32 > off.population as f32 * 0.75);
    assert!(on.approval_target() > 0.6, "{}", on.approval_target());
    assert!(on.approval_target() > off.approval_target() - 0.15);
    let off_jobless = off.glassbox.as_ref().unwrap().jobless;
    println!("jobless: off {:.0}%, on {:.0}%", off_jobless * 100.0, gb.jobless * 100.0);
    assert!(gb.jobless < off_jobless + 0.25, "jobs for the classes that live here: {} against {off_jobless}", gb.jobless);
    // Every kind of works has its goods to the shops: no shortage of goods.
    let goods = on.rules().unwrap().resource("goods").unwrap();
    let (got, missing) = (gb.balances.delivered[goods], gb.balances.unmet[goods]);
    assert!(missing < (got + missing) * 0.15, "goods short: {got} delivered, {missing} missing");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "a few minutes unoptimised: run with --release")]
fn high_tech_emerges_where_people_are_schooled() {
    // A district grows with classes, the people and kinds of industry.
    // Then its grown-ups are as schooled as a university town's (55, what
    // the 12-year run reaches) and the player zones a tech park among the
    // homes: high-tech takes a share of the works, on that clean land,
    // while dirty industry still stands where the air is not.
    let on = Mechanics { classes: true, cohorts: true, branches: true, ..NONE };
    let mut c = district(on, 33);
    days(&mut c, 60);
    let rules = c.rules().unwrap().clone();
    let tech = rules.branch("hightech").unwrap();
    let share = |c: &City| {
        let s = &c.glassbox.as_ref().unwrap().society.stats;
        let ind: f32 = rules.branches.iter().enumerate().filter(|(_, d)| d.zone == "industrial").map(|(b, _)| s.branch_jobs[b]).sum();
        (s.branch_buildings[tech], s.branch_jobs[tech] / ind.max(1.0))
    };
    let mut plain = c.clone();
    for st in c.glassbox.as_mut().unwrap().units.values_mut() {
        if let Some(f) = st.folk.as_mut() {
            f.schooling = [70.0, 55.0];
        }
    }
    // The player zones the tech park, in both.
    zone_tech_park(&mut c);
    zone_tech_park(&mut plain);
    days(&mut c, 90);
    days(&mut plain, 90);
    let (after, before) = (share(&c), share(&plain));
    let heavy = rules.branch("heavy").unwrap();
    let s = &c.glassbox.as_ref().unwrap().society.stats;
    println!(
        "high-tech: schooled {after:?}, as it was {before:?}; kinds {:?} (as it was {:?}), turned {}, adults' schooling {:.0}, people {} ({}), approval {:.0}% ({:.0}%)",
        s.branch_buildings,
        plain.glassbox.as_ref().unwrap().society.stats.branch_buildings,
        s.turned,
        s.schooling[1],
        c.population,
        plain.population,
        c.approval_target() * 100.0,
        plain.approval_target() * 100.0
    );
    assert!(after.0 >= 8 && after.1 > 0.1, "high-tech grows: {after:?}");
    assert!(after.1 > before.1 * 2.0, "far more than without the schooling: {after:?} {before:?}");
    assert!(s.branch_buildings[heavy] > 0 || s.branch_buildings[rules.branch("manufacturing").unwrap()] > 0, "a share, not a takeover of everything");
}

/// Where a town builds what it earns: free tiles by the lake or east.
fn landmark_spots(c: &City, id: &str) -> Vec<(u32, u32)> {
    if c.width() != 44 {
        // By the lake, then down the east edge; the university in the
        // middle of the lakeside.
        let lake = (0..c.width()).flat_map(|w| [(w, c.length() - 8), (w, c.length() - 7)]);
        let big = if c.width() > 60 { vec![(27, c.length() - 8)] } else { Vec::new() };
        big.into_iter().filter(|_| id == "university").chain(lake).chain((9..c.length()).map(|l| (c.width() - 2, l))).collect()
    } else {
        (0..c.length()).flat_map(|l| [(34, l), (36, l), (38, l), (40, l)]).collect()
    }
}

/// One line on a town: people, zones, kinds, rewards and deals, jails,
/// fire, wear, caps; and a second on what is short.
fn report(year: u32, c: &City, fires: u32) -> String {
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let on = gb.on(&rules);
    let s = &gb.society.stats;
    let mut line = format!(
        "{year:>2} people {:>5} R/C/I {:>4}/{:>3}/{:>3} fund {:>7} approval {:.0}%",
        c.population,
        c.values.residential,
        c.values.commercial,
        c.values.industrial,
        c.fund,
        c.mayor.approval * 100.0
    );
    let why: Vec<String> = c.approval_factors().iter().map(|(n, p)| format!("{} {p:.0}", n.split(' ').take(3).collect::<Vec<_>>().join(" "))).collect();
    line += &format!(" ({})", why.join(", "));
    if on.classes {
        let res: Vec<String> = s.residents.iter().map(|r| format!("{r:.0}")).collect();
        let jobs: Vec<String> = s.jobs.iter().map(|r| format!("{r:.0}")).collect();
        line += &format!(" | classes res {} jobs {}", res.join("/"), jobs.join("/"));
    }
    if on.cohorts {
        line += &format!(" | school {:.0}/{:.0}", s.schooling[0], s.schooling[1]);
    }
    if on.branches {
        let k: Vec<String> = rules.branches.iter().enumerate().map(|(b, d)| format!("{} {}", d.id, s.branch_buildings.get(b).copied().unwrap_or(0))).collect();
        let jobs: f32 = s.branch_jobs.iter().sum();
        let tech = rules.branch("hightech").map_or(0.0, |b| s.branch_jobs.get(b).copied().unwrap_or(0.0));
        let ind: f32 =
            rules.branches.iter().enumerate().filter(|(_, d)| d.zone == "industrial").map(|(b, _)| s.branch_jobs.get(b).copied().unwrap_or(0.0)).sum();
        line += &format!(" | kinds {} turned {} hightech {:.0}% of industrial jobs", k.join(" "), s.turned, tech / ind.max(1.0) * 100.0);
        let _ = jobs;
    }
    if on.caps {
        let capped: Vec<String> = gb
            .capped_by(&rules)
            .iter()
            .map(|(z, _, k, st)| format!("{}:{} {:.0}/{:.0}", &rules.zones[*z].id[..1], rules.caps[*k].id, st.size, st.limit))
            .collect();
        let kinds: Vec<String> = gb
            .society
            .branch_caps
            .iter()
            .enumerate()
            .filter(|(_, st)| st.factor < 0.999 && st.cap.is_some())
            .map(|(b, st)| format!("{}:{} {:.0}/{:.0}", rules.branches[b].id, rules.caps[st.cap.unwrap()].id, st.size, st.limit))
            .collect();
        line += &format!(" | capped [{}]", capped.into_iter().chain(kinds).collect::<Vec<_>>().join(", "));
    }
    if on.rewards {
        line += &format!(
            " | rewards [{}] deals [{}]",
            gb.rewards.earned.iter().cloned().collect::<Vec<_>>().join(","),
            gb.rewards.signed.iter().map(|d| d.id.clone()).collect::<Vec<_>>().join(",")
        );
    }
    if on.jails {
        line += &format!(" | jails {:.0}/{:.0} police {:.0}%", gb.civic.held, gb.civic.cells, gb.civic.police * 100.0);
    }
    if on.fire {
        line += &format!(" | fire risk {:.2}", gb.civic.fire);
    }
    line += &format!(" fires {fires}");
    if on.ageing {
        let worst = gb.units.values().filter_map(|u| u.condition).fold(1.0f32, f32::min);
        line += &format!(" | wear worst {:.0}% mains {:.0}%", worst * 100.0, gb.civic.mains.unwrap_or(1.0) * 100.0);
    }
    // What is short: satisfaction by zone, and the flows of the agents.
    let w = c.width();
    let mut sat = [(0.0f32, 0u32); 3];
    for (p, st) in c.layer.structures().filter(|(_, s)| s.code.is_zone() && s.unit.is_some()) {
        let z = match st.code {
            StructureCode::Residential => 0,
            StructureCode::Commercial => 1,
            _ => 2,
        };
        if let Some(u) = gb.units.get(&(p.1 * w + p.0)) {
            sat[z].0 += u.satisfaction;
            sat[z].1 += 1;
        }
    }
    let b = &gb.balances;
    let flow: Vec<String> = ["workers", "shoppers", "goods", "power", "water"]
        .iter()
        .filter_map(|id| {
            rules.resource(id).map(|r| format!("{id} {:.0}/{:.0} unmet {:.0} left {:.0}", b.delivered[r], b.produced[r], b.unmet[r], b.undelivered[r]))
        })
        .collect();
    // The plants and services: how well they are staffed.
    let mut svc: std::collections::BTreeMap<String, (f32, u32)> = Default::default();
    for (p, st) in c.layer.structures().filter(|(_, s)| !s.code.is_zone() && s.unit.is_some()) {
        let u = &rules.units[st.unit.unwrap() as usize];
        if let Some(x) = gb.units.get(&(p.1 * w + p.0)) {
            let e = svc.entry(u.id.clone()).or_default();
            e.0 += x.satisfaction;
            e.1 += 1;
        }
    }
    let svc: Vec<String> = svc.iter().filter(|(_, v)| v.0 / (v.1 as f32) < 0.9).map(|(k, v)| format!("{k} {:.2}", v.0 / v.1 as f32)).collect();
    line += &format!("\n      services short [{}] jobless {:.0}%", svc.join(", "), gb.jobless * 100.0);
    line += &format!(
        "\n      sat R/C/I {:.2}/{:.2}/{:.2} | {} | homeless {:.0}",
        sat[0].0 / sat[0].1.max(1) as f32,
        sat[1].0 / sat[1].1.max(1) as f32,
        sat[2].0 / sat[2].1.max(1) as f32,
        flow.join(", "),
        gb.homeless
    );
    line
}

/// Buildings to place later: a tool and a tile.
type Later = Vec<(Tool, (u32, u32))>;

/// Without parks, museums and stations, and what to build in the fourth
/// year to lift the caps: a city of the right size held back by its caps.
fn bare(mut c: City) -> (City, Later) {
    let tool_of = |id: &str| match id {
        "park" => Some(Tool::Park),
        "station" => Some(Tool::Station),
        "museum" => Some(Tool::Museum),
        _ => None,
    };
    let rules = c.rules().unwrap().clone();
    let later: Later = c.layer.structures().filter_map(|(p, s)| Some((tool_of(&rules.units.get(s.unit? as usize)?.id)?, p))).collect();
    for (_, at) in &later {
        c.apply_tool(Tool::Destroy, *at, *at).unwrap();
    }
    (c, later)
}

/// Runs a town for some years: earned rewards are built, a casino is
/// signed in the third year, worn utilities are refurbished when the
/// advice says so, one home in twenty is marked historic, and `later` is
/// built at the start of the fourth year.
fn play(mut c: City, years: u32, name: &str, later: Later) -> Vec<String> {
    let start = c.date.year;
    let mut lines = Vec::new();
    let (t0, mut ticks, mut fires) = (std::time::Instant::now(), 0u64, 0u32);
    let mut disasters: std::collections::BTreeMap<String, u32> = Default::default();
    let w = c.width();
    while c.date.year < start + years && !c.ousted() {
        let y = c.date.year;
        let before = c.glassbox.as_ref().unwrap().tick;
        c.update(opencity_core::city::MS_PER_DAY);
        let gb = c.glassbox.as_ref().unwrap();
        ticks += gb.tick - before;
        for e in c.notices.drain(..) {
            fires += (e.id == "fire") as u32;
            *disasters.entry(e.id).or_insert(0u32) += 1;
        }
        if c.date.day == 2 && c.date.year == start + 3 && c.date.month == 1 && c.width() != 44 && !name.starts_with("short") {
            // With a university and good schools, the player zones the tech park.
            zone_tech_park(&mut c);
        }
        if c.date.day == 2 && c.date.year == start + 3 && c.date.month == 1 && !later.is_empty() {
            for (tool, at) in &later {
                let _ = c.apply_tool(*tool, *at, *at);
            }
            eprintln!("[{name}] parks, museums and stations built");
        }
        if c.date.day == 2 && name == "big-fixed" && c.date.year == start + 3 && c.date.month == 1 {
            // The long town of one strip of works, short of power: the
            // player builds two more plants.
            for at in [(28, 1), (34, 1)] {
                let _ = c.apply_tool(Tool::CoalPlant, at, at);
            }
            eprintln!("[{name}] two more power plants");
        }
        if c.date.day == 2 && name == "short-fixed" && c.date.year == start + 3 && c.date.month == 1 {
            // The player sees the works are short and zones the empty land.
            for (k, &(tool, density)) in CITY_BANDS.iter().enumerate().skip(1).filter(|b| b.1 .0 == Tool::ZoneIndustrial) {
                let l = 9 + k as u32 * 4;
                c.zone_density = density;
                for b in 0..6u32 {
                    let w0 = 2 + 11 * b;
                    if b == 0 {
                        continue;
                    }
                    let w1 = w0 + 1;
                    let _ = c.apply_tool(Tool::FireDept, (w0 + 9, l), (w0 + 9, l));
                    let _ = c.apply_tool(tool, (w1, l), (w0 + 8, l + 2));
                }
                c.zone_density = 0;
            }
            eprintln!("[{name}] more works zoned");
        }
        if c.date.day == 2 {
            // Rewards earned are built at the first spot that takes them.
            for p in c.rewards().into_iter().filter(|p| p.earned && p.built < p.limit) {
                let spot = landmark_spots(&c, &p.id).into_iter().find(|&at| c.build_landmark(&p.id, at).is_ok());
                if spot.is_none() {
                    eprintln!("[{name}] no room for {}", p.id);
                }
            }
            if c.rewards_on() && c.date.year == start + 2 && c.date.month == 1 && c.business_deals().is_empty() {
                c.trigger_event("casino_offer").unwrap();
                c.decide(0).unwrap();
                let _ = landmark_spots(&c, "casino").into_iter().rev().find(|&at| c.build_landmark("casino", at).is_ok());
            }
            // The player follows the advice: refurbish what it says is worn.
            for a in c.advice() {
                match a.action {
                    Some(opencity_core::mayor::AdviceAction::Refurbish { at, .. }) => {
                        let _ = c.refurbish(at.0, at.1);
                    }
                    Some(opencity_core::mayor::AdviceAction::RenewMains { .. }) => {
                        let _ = c.renew_mains();
                    }
                    None => {}
                }
            }
            if c.date.month == 6 && c.date.year == start + 1 {
                let homes: Vec<(u32, u32)> =
                    c.layer.structures().filter(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some()).map(|(p, _)| p).collect();
                for p in homes.iter().step_by(20) {
                    let _ = c.set_historic(p.0, p.1, true);
                }
            }
        }
        if c.date.year != y {
            let mut line = report(c.date.year - start, &c, fires);
            line += &format!(" disasters {disasters:?}");
            eprintln!("[{name}] {}", line.replace('\n', &format!("\n[{name}] ")));
            lines.push(line);
        }
    }
    let _ = w;
    lines.push(format!("{:.2} ms a tick over {ticks} ticks", t0.elapsed().as_secs_f64() * 1000.0 / ticks.max(1) as f64));
    if let Ok(dir) = std::env::var("BALANCE_SAVE") {
        opencity_core::save::save(&c, std::fs::File::create(format!("{dir}/planned-{name}.ocsave.json")).unwrap()).unwrap();
    }
    lines
}

#[test]
#[ignore = "a long balance run; prints a report"]
fn balance_report_0291() {
    let years: u32 = std::env::var("BALANCE_YEARS").ok().and_then(|y| y.parse().ok()).unwrap_or(8);
    // The planned town off, with the mechanics of 0.2.90, and with all;
    // the same town four times as long on its one strip of works; and a
    // city laid out for a few thousand people, and the same city with one
    // band of works where it needs three.
    // "all" is what a new city plays with (all but ageing); "city-ageing"
    // adds ageing utilities.
    let all = Mechanics::NEW_CITY;
    let runs: [(&str, Mechanics, &str); 14] = [
        ("off", NONE, "small"),
        ("society", SOCIETY, "small"),
        ("all", all, "small"),
        ("ageing", Mechanics::ALL, "small"),
        ("big-society", SOCIETY, "strip"),
        ("big-all", all, "strip"),
        ("city-off", NONE, "city"),
        ("city-society", SOCIETY, "city"),
        ("city-all", all, "city"),
        ("city-ageing", Mechanics::ALL, "city"),
        ("short-all", all, "short"),
        ("short-fixed", all, "short-fixed"),
        ("bare-lifted", all, "bare"),
        ("big-fixed", all, "strip"),
    ];
    // `BALANCE_RUNS=all,big-all` runs only those.
    let only = std::env::var("BALANCE_RUNS").ok();
    let runs: Vec<_> = runs.iter().filter(|r| only.as_deref().is_none_or(|o| o.split(',').any(|x| x == r.0))).collect();
    let reports: Vec<(String, Vec<String>)> = std::thread::scope(|s| {
        let handles: Vec<_> = runs
            .iter()
            .map(|(name, m, town)| {
                s.spawn(move || {
                    let (c, later) = match *town {
                        "small" => (planned_town(*m, 2), Vec::new()),
                        "strip" => (planned_town(*m, 8), Vec::new()),
                        "city" => (city_town(*m, false, 21), Vec::new()),
                        "bare" => bare(city_town(*m, false, 21)),
                        _ => (city_town(*m, true, 21), Vec::new()),
                    };
                    (name.to_string(), play(c, years, name, later))
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (name, lines) in reports {
        println!("=== {name}");
        for l in lines {
            println!("{l}");
        }
    }
}
