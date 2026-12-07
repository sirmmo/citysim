//! The society mechanics: wealth classes and desirability, demand caps,
//! commutes and the people's age, schooling and health. Each can be off,
//! and a city with them off runs exactly as before.

use std::sync::Arc;

use opencity_core::{
    rules::Ruleset,
    society::{Mechanics, MODES},
    City, Footprints, StructureCode, Terrain, Tool,
};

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

/// The rules as they were before the society mechanics.
fn without_society(mut r: Ruleset) -> Ruleset {
    r.classes.clear();
    r.class_rules = Default::default();
    r.caps.clear();
    r.commute = None;
    r.cohorts = None;
    for u in &mut r.units {
        u.teaches.clear();
        u.heals = 0.0;
    }
    // And without those of 0.2.91.
    r.branches.clear();
    r.branch_rules = Default::default();
    r.neighbour_deals = None;
    r.rewards.clear();
    r.business.clear();
    r.jails = None;
    r.fire_risk = None;
    r.ageing = None;
    r.preservation = None;
    r
}

/// A town of homes, works and shops along five streets, with a power plant.
fn town(rules: Ruleset, mechanics: Mechanics, seed: u64) -> City {
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), seed);
    c.use_rules(Arc::new(rules));
    c.glassbox.as_mut().unwrap().set_mechanics(mechanics);
    c.research_all();
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    for l in [8, 12, 16, 20, 24] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap();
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

#[test]
fn shipped_rules_describe_every_mechanic() {
    for id in ["glassbox", "pre-industrial"] {
        let r = rules_named(id);
        // Before 1800 there is no crime map, so no jails.
        let all = Mechanics { jails: id == "glassbox", ..Mechanics::ALL };
        assert_eq!(r.supports(), all, "{id}");
        assert_eq!(r.classes.len(), 3, "{id}");
        assert!(r.units.iter().any(|u| !u.teaches.is_empty()) && r.units.iter().any(|u| u.heals > 0.0), "{id}");
    }
}

#[test]
fn mechanics_off_run_exactly_as_before() {
    // The same town on the rules with and without the society sections:
    // with the mechanics off, nothing differs, down to the last byte.
    let mut a = town(rules_named("glassbox"), Mechanics::default(), 7);
    let mut b = town(without_society(rules_named("glassbox")), Mechanics::default(), 7);
    run(&mut a, 400);
    run(&mut b, 400);
    assert!(a.population > 50);
    let (ja, jb) = (save_json(&a), save_json(&b));
    if ja != jb {
        let at = ja.bytes().zip(jb.bytes()).position(|(x, y)| x != y).unwrap_or(0);
        panic!("differ at {at}: {} | {}", &ja[at.saturating_sub(300)..(at + 200).min(ja.len())], &jb[at.saturating_sub(300)..(at + 200).min(jb.len())]);
    }
    // Rules that describe none of them ignore the switches.
    let mut d = town(without_society(rules_named("glassbox")), Mechanics::ALL, 7);
    run(&mut d, 400);
    d.glassbox.as_mut().unwrap().mechanics = Mechanics::default();
    assert_eq!(save_json(&d), save_json(&b));
    // And a save with them off says nothing of them.
    let text = save_json(&a);
    assert!(!text.contains("\"mechanics\"") && !text.contains("\"society\"") && !text.contains("\"folk\""));
}

#[test]
fn old_saves_load_with_the_mechanics_off() {
    let path = format!("{}/tests/fixtures/pre-0290.ocsave.json", env!("CARGO_MANIFEST_DIR"));
    let mut c = opencity_core::save::load(std::fs::File::open(path).unwrap(), Footprints::builtin()).unwrap();
    c.use_rules(Arc::new(rules_named("glassbox")));
    let gb = c.glassbox.as_ref().unwrap();
    assert!(gb.mechanics.is_off());
    run(&mut c, 30);
    assert!(c.population > 0);
    assert!(!save_json(&c).contains("\"mechanics\""));
    // Switched on, they are saved and come back.
    c.glassbox.as_mut().unwrap().set_mechanics(Mechanics::ALL);
    run(&mut c, 30);
    let text = save_json(&c);
    let back = opencity_core::save::load(text.as_bytes(), Footprints::builtin()).unwrap();
    assert_eq!(back.glassbox.unwrap().mechanics, Mechanics::ALL);
}

#[test]
fn every_building_has_a_class_and_jobs_hire_their_own() {
    let mut r = rules_named("glassbox");
    r.class_rules.patience = 100; // nobody moves during the test
    let mut c = town(r, Mechanics { classes: true, ..Default::default() }, 3);
    run(&mut c, 300);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let w = c.width();
    let zone_buildings: Vec<(u32, u32)> = c.layer.structures().filter(|(_, s)| s.unit.is_some() && s.code.is_zone()).map(|(p, _)| p).collect();
    assert!(zone_buildings.len() > 20);
    assert!(zone_buildings.iter().all(|p| gb.class_at(&rules, p.0, p.1, w).is_some()));
    // Make every works rich and every home poor: the rich jobs find nobody,
    // so homes for the rich are wanted, and the poor want works of their own.
    {
        let gb = c.glassbox.as_mut().unwrap();
        for (p, s) in c.layer.structures().filter(|(_, s)| s.unit.is_some()) {
            if let Some(st) = gb.units.get_mut(&(p.1 * w + p.0)) {
                st.class = match s.code {
                    StructureCode::Industrial | StructureCode::Commercial => Some(2),
                    StructureCode::Residential => Some(0),
                    _ => st.class,
                };
            }
        }
    }
    // Class demand follows within a few ticks, before the mismatch empties
    // homes and works.
    run(&mut c, 8);
    let gb = c.glassbox.as_ref().unwrap();
    let (res, ind) = (rules.zones.iter().position(|z| z.id == "residential").unwrap(), rules.zones.iter().position(|z| z.id == "industrial").unwrap());
    let d = &gb.society.class_demand;
    println!("residential {:?} industrial {:?}", d[res], d[ind]);
    assert!(d[res][2] > d[res][0], "homes for the rich are wanted: {:?}", d[res]);
    assert!(d[ind][0] > d[ind][2], "works for the poor are wanted: {:?}", d[ind]);
    // The poor find no work: jobs hire their own class (or richer).
    assert!(gb.society.stats.jobs[2] > 0.0 && gb.society.stats.residents[2] == 0.0);
}

#[test]
fn the_rich_want_clean_land_and_the_poor_take_what_is_left() {
    let mut c = town(rules_named("glassbox"), Mechanics { classes: true, ..Default::default() }, 5);
    // Parks along the south street, away from the works.
    for x in (4..44).step_by(3) {
        let _ = c.apply_tool(Tool::Park, (x, 25), (x, 25));
        let _ = c.apply_tool(Tool::Park, (x, 26), (x, 26));
    }
    run(&mut c, 400);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let (low, high) = (0, 2);
    let at = |x: u32, y: u32| (y * c.width() + x) as usize;
    // Beside the works (row 13) and by the parks (row 26), on empty land.
    let by_works: f32 = (10..40).map(|x| gb.desire(&rules, high, at(x, 14)) - gb.desire(&rules, low, at(x, 14))).sum::<f32>() / 30.0;
    let by_parks: f32 = (10..40).map(|x| gb.desire(&rules, high, at(x, 27)) - gb.desire(&rules, low, at(x, 27))).sum::<f32>() / 30.0;
    println!("rich minus poor: by the works {by_works:.2}, by the parks {by_parks:.2}");
    assert!(by_parks > by_works + 0.1, "{by_parks} vs {by_works}");
    assert!(by_works < 0.0, "the poor want the land by the works more than the rich do");
    // The maps are there to show.
    assert!(gb.society_maps(&rules).iter().any(|m| m.id == "desire.high"));
}

#[test]
fn caps_hold_demand_until_amenities_lift_them() {
    let mut r = rules_named("glassbox");
    // One cap on homes, low enough to bite at once, lifted by parks.
    r.caps.retain(|c| c.id == "recreation");
    r.caps[0].base = 40.0;
    r.caps[0].lifts = [("park".to_string(), 2000.0)].into();
    let mut c = town(r, Mechanics { caps: true, ..Default::default() }, 9);
    run(&mut c, 400);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let res = rules.zones.iter().position(|z| z.id == "residential").unwrap();
    let st = gb.society.caps[res][0].clone();
    println!("capped: {:?}, demand {} (raw {})", st, gb.wants(&rules, res, None), gb.society.class_demand[res][0]);
    assert_eq!(st.cap, Some(0));
    assert!(st.size >= st.limit * 0.85, "the homes reached the cap: {st:?}");
    assert!(gb.wants(&rules, res, None) <= gb.society.class_demand[res][0] * st.factor + 1e-3);
    assert!(!gb.capped_by(&rules).is_empty() || st.factor >= 0.999);
    let homes_before = c.layer.structures().filter(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some()).count();
    // A park lifts it.
    c.apply_tool(Tool::Park, (30, 21), (30, 21)).unwrap();
    run(&mut c, 300);
    let gb = c.glassbox.as_ref().unwrap();
    let after = gb.society.caps[res][0].clone();
    println!("lifted: {after:?}");
    assert!(after.limit > st.limit + 1000.0);
    assert!(after.factor > 0.99);
    let homes_after = c.layer.structures().filter(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some()).count();
    assert!(homes_after >= homes_before);
    // Without the mechanic the same rules cap nothing.
    let mut free = town(rules.as_ref().clone(), Mechanics::default(), 9);
    run(&mut free, 400);
    assert!(free.glassbox.as_ref().unwrap().society.caps.is_empty());
}

#[test]
fn commutes_are_timed_and_people_walk_when_it_is_quicker() {
    let mut c = town(rules_named("glassbox"), Mechanics { commute: true, ..Default::default() }, 11);
    run(&mut c, 400);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let w = c.width();
    let homes: Vec<f32> = c
        .layer
        .structures()
        .filter(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some())
        .filter_map(|(p, _)| gb.unit_state(p.0, p.1, w).map(|st| st.commute))
        .collect();
    let timed = homes.iter().filter(|m| **m > 0.0).count();
    println!("{timed} of {} homes timed, mean {:.1} min, modes {:?}", homes.len(), gb.society.stats.commute, gb.society.stats.modes);
    assert!(timed * 2 > homes.len());
    // A trip of a few street tiles, at a minute and a half each, plus parking.
    let mean = gb.society.stats.commute;
    assert!(mean > 3.0 && mean < 60.0, "{mean}");
    assert!((gb.society.stats.modes.iter().sum::<f32>() - 1.0).abs() < 0.05);
    assert!(gb.society_maps(&rules).iter().any(|m| m.id == "people.commute"));
    // Mode choice: where walking is about as quick as driving, many walk,
    // and the roads carry less.
    let mut r = rules.as_ref().clone();
    r.commute.as_mut().unwrap().walk = 0.9;
    let mut walkers = town(r.clone(), Mechanics { commute: true, ..Default::default() }, 11);
    run(&mut walkers, 400);
    r.commute.as_mut().unwrap().walk = 0.0;
    let mut cars = town(r, Mechanics { commute: true, ..Default::default() }, 11);
    run(&mut cars, 400);
    let (g1, g2) = (walkers.glassbox.as_ref().unwrap(), cars.glassbox.as_ref().unwrap());
    let foot = MODES.iter().position(|m| *m == "On foot").unwrap();
    let (jam, jam_cars): (f32, f32) = (g1.congestion.iter().sum(), g2.congestion.iter().sum());
    println!(
        "on foot {:.0}% against {:.0}%, congestion {jam:.2} against {jam_cars:.2}",
        g1.society.stats.modes[foot] * 100.0,
        g2.society.stats.modes[foot] * 100.0
    );
    assert!(g1.society.stats.modes[foot] > 0.2);
    assert!(g2.society.stats.modes[foot] == 0.0);
    assert!(jam < jam_cars);
}

#[test]
fn schools_raise_schooling_and_hospitals_health() {
    let r = rules_named("glassbox");
    let on = Mechanics { cohorts: true, ..Default::default() };
    let mut plain = town(r.clone(), on, 13);
    let mut served = town(r, on, 13);
    for (tool, at) in [(Tool::School, (12, 21)), (Tool::School, (30, 21)), (Tool::Hospital, (20, 21)), (Tool::HighSchool, (38, 21))] {
        served.apply_tool(tool, at, at).unwrap();
    }
    // About two years at this town's pace.
    for c in [&mut plain, &mut served] {
        run(c, 1800);
    }
    let (a, b) = (&plain.glassbox.as_ref().unwrap().society.stats, &served.glassbox.as_ref().unwrap().society.stats);
    println!("without schools: schooling {:?} health {:.0}; with: {:?} {:.0}", a.schooling, a.health, b.schooling, b.health);
    assert!(b.schooling[0] > a.schooling[0] + 20.0);
    assert!(b.schooling[1] > a.schooling[1] + 2.0);
    assert!(b.health > a.health + 10.0);
    assert!(b.life > a.life);
    let total: f32 = b.cohorts.iter().sum();
    assert!(total > 50.0 && b.cohorts.iter().all(|n| *n > 0.0));
}

#[test]
fn class_taxes_are_set_per_class() {
    let mut c = town(rules_named("glassbox"), Mechanics { classes: true, ..Default::default() }, 3);
    let gb = c.glassbox.as_mut().unwrap();
    let rules = gb.rules().unwrap().clone();
    assert!(gb.set_class_tax_rate("property", 2, 15.0));
    assert_eq!(gb.class_tax_rate(&rules, "property", 2), 15.0);
    assert_eq!(gb.class_tax_rate(&rules, "property", 0), 9.0);
    assert!(gb.set_class_tax_rate("property", 2, 99.0));
    assert_eq!(gb.class_tax_rate(&rules, "property", 2), 20.0, "kept within the range");
    assert!(gb.set_class_tax_rate("property", 2, 9.0));
    assert!(gb.society.class_taxes.is_empty(), "back at the default: nothing to keep");
    assert!(!gb.set_class_tax_rate("property", 7, 9.0));
}

#[test]
fn a_pre_industrial_town_plays_with_its_orders() {
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 4);
    c.use_rules(Arc::new(rules_named("pre-industrial")));
    c.glassbox.as_mut().unwrap().set_mechanics(Mechanics::ALL);
    opencity_core::scenario::demo_town(&mut c);
    run(&mut c, 600);
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    println!("{:?} {:?} commute {:.0}", gb.society.stats.residents, gb.society.stats.cohorts, gb.society.stats.commute);
    assert!(c.population > 50);
    assert!(gb.society.stats.residents.iter().sum::<f32>() > 50.0);
    assert!(rules.classes.iter().any(|k| k.id == "gentry"));
    assert!(gb.society.stats.commute > 0.0);
}

/// A planned town to see the mechanics at work: works in the north, shops,
/// then homes down to parks and a lake in the south; schools, a high
/// school, a hospital and a university on the east side. Run with
/// `cargo test --release -p opencity-core --test society -- --ignored --nocapture`.
fn planned_town(mechanics: Mechanics, schools: bool) -> City {
    let mut t = Terrain::flat(44, 35);
    t.level_area(0, 32, 43, 34, -1); // the lake
    let mut c = City::new(t, None, Footprints::builtin(), 21);
    c.use_rules(Arc::new(rules_named("glassbox")));
    c.glassbox.as_mut().unwrap().set_mechanics(mechanics);
    c.research_all();
    c.fund = 500_000;
    c.affairs.on = false;
    // Streets every four rows, and three across; the top one runs off the map both ways.
    c.apply_tool(Tool::Road, (0, 4), (43, 4)).unwrap();
    for l in (8..=24).step_by(4) {
        c.apply_tool(Tool::Road, (2, l), (42, l)).unwrap();
    }
    for w in [2, 21, 42] {
        c.apply_tool(Tool::Road, (w, 4), (w, 25)).unwrap();
    }
    c.apply_tool(Tool::Road, (2, 25), (42, 25)).unwrap();
    c.apply_tool(Tool::CoalPlant, (4, 1), (4, 1)).unwrap();
    // Water: pumps and a treatment plant north, mains under every street.
    let _ = c.apply_tool(Tool::PumpingStation, (12, 1), (12, 1));
    let _ = c.apply_tool(Tool::WaterTreatment, (16, 1), (16, 1));
    for l in (4..=24).step_by(4) {
        let _ = c.apply_tool(Tool::WaterPipe, (2, l), (42, l));
    }
    for w in [2, 21, 42] {
        let _ = c.apply_tool(Tool::WaterPipe, (w, 4), (w, 25));
    }
    // Works, then shops, then homes down to the lake; services on the east side.
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneIndustrial, (3, 5), (41, 7)).unwrap();
    c.zone_density = 0;
    c.apply_tool(Tool::ZoneCommercial, (3, 9), (41, 11)).unwrap();
    for l in [13, 17, 21] {
        c.apply_tool(Tool::ZoneResidential, (3, l), (20, l + 2)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (22, l), (30, l + 2)).unwrap();
    }
    // Parks along the lake.
    for w in (3..28).step_by(2) {
        let _ = c.apply_tool(Tool::Park, (w, 26), (w, 26));
    }
    if schools {
        for (tool, at) in [
            (Tool::School, (32, 13)),
            (Tool::School, (32, 21)),
            (Tool::HighSchool, (36, 13)),
            (Tool::Hospital, (32, 17)),
            (Tool::PoliceDept, (36, 21)),
            (Tool::FireDept, (39, 21)),
        ] {
            if let Err(e) = c.apply_tool(tool, at, at) {
                println!("{tool:?} at {at:?}: {e:?}");
            }
        }
    }
    c
}

/// One line on a planned town: people, classes by where they live, caps,
/// commutes, schooling and health.
fn report(year: u32, c: &City) -> String {
    let gb = c.glassbox.as_ref().unwrap();
    let rules = gb.rules().unwrap().clone();
    let w = c.width();
    // Mean class of homes near the works (rows 13-15) and near the lake (rows 21-23).
    let band = |a: u32, b: u32| {
        let homes: Vec<f32> = c
            .layer
            .structures()
            .filter(|(p, s)| s.code == StructureCode::Residential && s.unit.is_some() && (a..=b).contains(&p.1))
            .filter_map(|(p, _)| gb.class_at(&rules, p.0, p.1, w).map(|k| k as f32))
            .collect();
        if homes.is_empty() {
            f32::NAN
        } else {
            homes.iter().sum::<f32>() / homes.len() as f32
        }
    };
    let s = &gb.society.stats;
    let caps: Vec<String> = gb
        .capped_by(&rules)
        .iter()
        .map(|(z, k, cap, st)| {
            format!(
                "{}{} {:.0}/{:.0}",
                &rules.zones[*z].id[..1],
                k.map_or(String::new(), |k| format!(":{}", rules.classes[k].id)),
                st.size,
                rules.caps[*cap].base.max(st.limit)
            )
        })
        .collect();
    format!(
        "{year:>3} people {:>5} R/C/I {:>4}/{:>3}/{:>3} | res L/M/H {:?} jobs {:?} | class by works {:.2} by lake {:.2} | capped [{}] | commute {:.0} min, on foot {:.0}% | school {:.0}/{:.0} health {:.0} life {:.0} | approval {:.0}%",
        c.population,
        c.values.residential,
        c.values.commercial,
        c.values.industrial,
        s.residents.iter().map(|x| x.round() as i32).collect::<Vec<_>>(),
        s.jobs.iter().map(|x| x.round() as i32).collect::<Vec<_>>(),
        band(13, 15),
        band(21, 23),
        caps.join(", "),
        s.commute,
        s.modes[7] * 100.0,
        s.schooling[1],
        s.schooling[0],
        s.health,
        s.life,
        c.mayor.approval * 100.0
    )
}

#[test]
#[ignore = "a long balance run; prints a report"]
fn balance_report() {
    let years: u32 = std::env::var("BALANCE_YEARS").ok().and_then(|y| y.parse().ok()).unwrap_or(8);
    let runs = [("off", Mechanics::default(), true), ("all, no schools", Mechanics::ALL, false), ("all", Mechanics::ALL, true)];
    let reports: Vec<(String, Vec<String>)> = std::thread::scope(|s| {
        let handles: Vec<_> = runs
            .iter()
            .map(|(name, m, schools)| {
                s.spawn(move || {
                    let mut c = planned_town(*m, *schools);
                    let start = c.date.year;
                    let mut lines = Vec::new();
                    let t0 = std::time::Instant::now();
                    let mut ticks = 0u64;
                    while c.date.year < start + years {
                        let y = c.date.year;
                        let before = c.glassbox.as_ref().unwrap().tick;
                        c.update(opencity_core::city::MS_PER_DAY);
                        ticks += c.glassbox.as_ref().unwrap().tick - before;
                        if c.date.year != y {
                            let line = report(c.date.year - start, &c);
                            eprintln!("[{name}] {line}");
                            lines.push(line);
                        }
                        // Halfway, a stadium and an airport: caps lift.
                        if c.date.year == start + years / 2 && c.date.month == 1 && c.date.day == 1 {
                            for (tool, at) in [(Tool::Stadium, (30, 26)), (Tool::Airport, (24, 0))] {
                                if let Err(e) = c.apply_tool(tool, at, at) {
                                    eprintln!("[{name}] {tool:?} at {at:?}: {e:?}");
                                }
                            }
                        }
                    }
                    lines.push(format!("{:.2} ms a tick over {ticks} ticks", t0.elapsed().as_secs_f64() * 1000.0 / ticks.max(1) as f64));
                    // Keep the town for screenshots (`BALANCE_SAVE=dir`).
                    if let Ok(dir) = std::env::var("BALANCE_SAVE") {
                        let file = format!("{dir}/planned-{}.ocsave.json", name.replace([' ', ','], ""));
                        opencity_core::save::save(&c, std::fs::File::create(file).unwrap()).unwrap();
                    }
                    (name.to_string(), lines)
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

#[test]
fn colleges_and_a_university_school_the_grown_ups() {
    // The shipped cohorts: grown-ups who have colleges around (a high
    // school and a university: places for most of them) get their
    // schooling well past what people bring when they move in; without,
    // only the schooled children growing up raise it, slowly.
    use opencity_core::society::{grow_older, newcomers, Place};
    let r = rules_named("glassbox");
    let c = r.cohorts.clone().unwrap();
    let run = |college: f32, years: u32| {
        let mut f = newcomers(&c);
        for _ in 0..years * 4 {
            // A schooled city draws schooled people (`follow`).
            let arriving = c.newcomers.max(c.newcomers + c.follow * (f.schooling[1] - c.newcomers));
            f = grow_older(f, &c, 0.25, Place { schooling: 0.9, college, care: 0.8, dirt: 0.0, newcomers: arriving });
        }
        f.schooling[1]
    };
    let (none, high_school, university) = (run(0.15, 8), run(0.35, 8), run(0.85, 8));
    println!("adults' schooling after 8 years: no college {none:.0}, a high school {high_school:.0}, a university {university:.0}");
    assert!(none < 45.0, "schooled children grow up, slowly: {none}");
    assert!(university > 55.0, "a university: {university}");
    assert!(run(0.85, 3) > 40.0, "within three years the high-tech threshold is in reach");
    assert!(none < high_school && high_school < university);
}
