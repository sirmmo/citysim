//! The shipped GlassBox rules produce a working economy.

use std::sync::Arc;

use opencity_core::{rules::Ruleset, City, Footprints, RoadKind, StructureCode, Terrain, Tool};

fn rules() -> Arc<Ruleset> {
    rules_named("glassbox")
}

fn rules_named(id: &str) -> Arc<Ruleset> {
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
    Arc::new(r)
}

fn units(c: &City, code: StructureCode) -> usize {
    c.layer.structures().filter(|(_, s)| s.code == code && s.unit.is_some()).count()
}

#[test]
fn shipped_rules_are_valid() {
    let r = rules();
    assert!(r.units.len() >= 30);
    assert_eq!(r.zones.len(), 3);
    assert!(r.zones.iter().all(|z| z.densities.len() == 3));
}

#[test]
fn a_town_develops_from_resource_flows() {
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(rules());
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    // Roads every 4 rows, zones between them.
    for l in [8, 12, 16, 20, 24] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap(); // plant to the grid
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneResidential, (2, 17), (20, 19)).unwrap();
    c.zone_density = 0;
    c.apply_tool(Tool::ZoneCommercial, (21, 17), (44, 19)).unwrap();
    c.apply_tool(Tool::FireDept, (10, 21), (10, 21)).unwrap();
    let fund0 = c.fund;
    for _ in 0..600 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    let r = gb.rules().unwrap().clone();
    let res = |id: &str| r.resource(id).unwrap();
    println!("demand {:?}", gb.demand);
    println!("produced {:?}\ndelivered {:?}", gb.balances.produced, gb.balances.delivered);
    let (houses, shops, factories) = (units(&c, StructureCode::Residential), units(&c, StructureCode::Commercial), units(&c, StructureCode::Industrial));
    println!("houses {houses} shops {shops} factories {factories} population {} fund {} -> {}", c.population, fund0, c.fund);
    assert!(houses > 20, "houses {houses}");
    assert!(factories > 5, "factories {factories}");
    assert!(shops > 3, "shops {shops}");
    assert!(gb.balances.delivered[res("power")] > 0.0);
    assert!(gb.balances.delivered[res("workers")] > 0.0);
    assert!(gb.balances.delivered[res("goods")] > 0.0);
    assert!(c.population > 100);
    // Medium density plots grow medium-density buildings.
    assert!(c.layer.structures().any(|(_, s)| s.code == StructureCode::Residential && s.density == 1 && s.unit.is_some()));
    // Pollution near industry, fire coverage around the station.
    let w = c.width();
    assert!(gb.layer_value(r.layer("pollution").unwrap(), 20, 14, w) > 0.5);
    assert!(gb.layer_value(r.layer("fire_safety").unwrap(), 10, 21, w) > 1.0);
    // GlassBox script: metrics are logged with timestamps, traffic dirties the air.
    assert!(gb.metrics.get("Households").copied().unwrap_or(0.0) > 1.0, "{:?}", gb.metrics);
    assert!(gb.metric_history.len() > 100 && gb.metric_history.back().unwrap().0 == gb.tick);
    let air = r.layer("AirQuality.pm10").unwrap();
    assert!((0..48).flat_map(|l| (0..48).map(move |x| (x, l))).any(|(x, l)| gb.layer_value(air, x, l, w) > 0.5));
    assert!(!r.agent_rules.is_empty() && !r.map_rules.is_empty() && !r.zone_rules.is_empty());
    // Resource kinds: both kinds of car fill parking slots; their trips ask
    // other networks of the homes (fuel by road, power from the grid).
    for id in ["car.gasoline", "car.electric", "fuel"] {
        assert!(gb.balances.delivered[res(id)] > 0.0, "no {id} delivered");
    }
    assert!((gb.balances.delivered[res("car")] - gb.balances.delivered[res("car.gasoline")] - gb.balances.delivered[res("car.electric")]).abs() < 0.01);
    let homes: Vec<_> = c
        .layer
        .structures()
        .filter(|(_, s)| s.code == StructureCode::Residential)
        .filter_map(|(p, s)| Some((r.units[s.unit? as usize].needs.get("power").copied().unwrap_or(0.0), gb.unit_state(p.0, p.1, w)?)))
        .collect();
    assert!(homes.iter().any(|(own, st)| st.needs[res("power")] > own + 0.01), "electric cars should charge at home");
    assert!(homes.iter().any(|(_, st)| st.needs[res("fuel")] > 0.0), "petrol cars should need fuel");
    // The resource network: road links for agents, grid links from the plant.
    for id in ["workers", "goods", "power"] {
        assert!(gb.flows.keys().any(|k| k.resource == res(id)), "no {id} links");
    }
    assert!(gb.flows.iter().all(|(k, v)| *v > 0.0 && k.from != k.to));
    assert!(gb.flows.keys().filter(|k| k.resource == res("power")).all(|k| k.from == (2, 2)));
    // A save keeps the engine state; rules are re-attached on load.
    let mut buf = Vec::new();
    opencity_core::save::save(&c, &mut buf).unwrap();
    let mut d = opencity_core::save::load(buf.as_slice(), Footprints::builtin()).unwrap();
    assert!(d.glassbox.is_some() && d.rules().is_none());
    d.use_rules(rules());
    d.simulate_round();
    assert!(units(&d, StructureCode::Residential) > 0);
}

#[test]
fn without_power_nothing_thrives() {
    let mut c = City::new(Terrain::flat(30, 30), None, Footprints::builtin(), 3);
    c.use_rules(rules());
    c.apply_tool(Tool::Road, (2, 10), (28, 10)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 11), (28, 12)).unwrap();
    for _ in 0..300 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    assert!(gb.units.values().all(|u| u.satisfaction < 0.5));
}

/// High-density zones grow multi-tile buildings that swallow their
/// neighbours during a growth pass; this used to panic in `set_unit`.
#[test]
fn dense_growth_over_neighbours_does_not_panic() {
    for seed in 0..6 {
        let mut c = City::new(Terrain::flat(40, 40), None, Footprints::builtin(), seed);
        c.use_rules(rules());
        c.research_all();
        c.fund = 1_000_000;
        c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
        c.apply_tool(Tool::NuclearPlant, (30, 0), (30, 0)).unwrap();
        for l in [9, 15, 21, 27] {
            c.apply_tool(Tool::Road, (2, l), (38, l)).unwrap();
        }
        c.apply_tool(Tool::Road, (2, 7), (38, 7)).unwrap();
        c.apply_tool(Tool::Road, (20, 7), (20, 27)).unwrap();
        c.apply_tool(Tool::FireDept, (10, 28), (10, 28)).unwrap();
        c.apply_tool(Tool::PoliceDept, (14, 28), (14, 28)).unwrap();
        c.apply_tool(Tool::Hospital, (24, 28), (24, 28)).unwrap();
        c.zone_density = 2;
        c.apply_tool(Tool::ZoneResidential, (2, 10), (19, 14)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (21, 10), (38, 14)).unwrap();
        c.zone_density = 1;
        c.apply_tool(Tool::ZoneIndustrial, (2, 22), (38, 26)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (2, 16), (38, 20)).unwrap();
        c.fund = 1_000_000;
        for _ in 0..800 {
            c.simulate_round();
        }
        // Every unit is on an origin tile.
        for ((w, l), s) in c.layer.structures() {
            if s.unit.is_some() {
                assert_eq!(c.layer.origin_of(w, l), Some((w, l)));
            }
        }
    }
}

/// Buildings must not flicker: once the town has grown, plots stop being
/// built and abandoned over and over.
#[test]
fn growth_settles_without_flicker() {
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(rules());
    c.research_all();
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    // Enough power that the town is limited by its plots, not its grid.
    c.apply_tool(Tool::NuclearPlant, (30, 0), (30, 0)).unwrap();
    c.apply_tool(Tool::Road, (32, 6), (32, 8)).unwrap();
    for l in [8, 12, 16, 20, 24] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap();
    // Cross streets: people reach jobs and shops on the other streets.
    for w in [1, 45] {
        c.apply_tool(Tool::Road, (w, 8), (w, 24)).unwrap();
    }
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneResidential, (2, 17), (20, 19)).unwrap();
    c.zone_density = 0;
    c.apply_tool(Tool::ZoneCommercial, (21, 17), (44, 19)).unwrap();
    let snapshot = |c: &City| c.layer.structures().filter_map(|(p, s)| Some((p, s.unit?))).collect::<std::collections::BTreeMap<_, _>>();
    // Two years: the last plots fill slowly, as jobs and customers allow.
    for _ in 0..2400 {
        c.simulate_round();
    }
    let mut before = snapshot(&c);
    let mut changes = 0;
    for _ in 0..300 {
        c.simulate_round();
        let now = snapshot(&c);
        changes += now.iter().filter(|(p, u)| before.get(p) != Some(u)).count() + before.keys().filter(|p| !now.contains_key(p)).count();
        before = now;
    }
    assert!(before.len() > 300, "the town shrank to {}", before.len());
    assert!(changes < 15, "{changes} building changes in 300 settled ticks");
}

/// A walled town of the past: paved and dirt streets, a granary, wells, carts.
#[test]
fn a_pre_industrial_town_lives_on_food_and_carts() {
    let r = rules_named("pre-industrial");
    assert!(!r.allows("power_line") && !r.allows("road") && r.allows("dirt_road"));
    assert!(r.fits_year(1200) && !r.fits_year(1900));
    assert!(!rules().fits_year(1200));
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 11);
    c.use_rules(r.clone());
    c.research_all();
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap(); // the granary
    for l in [8, 16, 24] {
        c.apply_tool(Tool::PavedStreet, (2, l), (44, l)).unwrap();
    }
    for l in [12, 20] {
        c.apply_tool(Tool::DirtRoad, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::DirtRoad, (7, 2), (7, 8)).unwrap();
    for w in [2, 23, 44] {
        c.apply_tool(Tool::PavedStreet, (w, 8), (w, 24)).unwrap();
    }
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (30, 15)).unwrap();
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneIndustrial, (31, 13), (44, 15)).unwrap();
    c.zone_density = 0;
    c.apply_tool(Tool::ZoneCommercial, (21, 17), (44, 19)).unwrap();
    c.zone_density = 1;
    c.apply_tool(Tool::ZoneResidential, (2, 17), (20, 19)).unwrap();
    for w in [6, 16, 26, 36] {
        c.apply_tool(Tool::Park, (w, 21), (w, 21)).unwrap(); // wells
    }
    c.apply_tool(Tool::FireDept, (10, 22), (10, 22)).unwrap();
    assert_eq!(c.layer.structure_at(4, 12).unwrap().road, RoadKind::DirtRoad);
    for _ in 0..800 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    let res = |id: &str| r.resource(id).unwrap();
    let (houses, shops, crafts) = (units(&c, StructureCode::Residential), units(&c, StructureCode::Commercial), units(&c, StructureCode::Industrial));
    println!("houses {houses} shops {shops} crafts {crafts} population {}", c.population);
    println!("delivered {:?}", gb.balances.delivered);
    assert!(houses > 20, "houses {houses}");
    assert!(crafts > 5, "crafts {crafts}");
    assert!(shops > 3, "shops {shops}");
    for id in ["food", "workers", "cart", "cart.handcart", "cart.horse", "fodder"] {
        assert!(gb.balances.delivered[res(id)] > 0.0, "{id} delivered");
    }
    // Water from the wells lets houses grow past the first level.
    let watered = c.layer.structures().filter(|(_, s)| s.unit.is_some_and(|u| r.units[u as usize].requires.contains_key("water"))).count();
    assert!(watered > 0, "no house needing water was built");
}

/// Plots along a highway alone do not develop: buildings cannot open onto it.
#[test]
fn highways_give_no_access() {
    let mut c = City::new(Terrain::flat(40, 30), None, Footprints::builtin(), 5);
    c.use_rules(rules());
    c.research_all();
    c.apply_tool(Tool::NuclearPlant, (2, 2), (2, 2)).unwrap();
    c.apply_tool(Tool::Highway, (2, 14), (38, 14)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 15), (38, 16)).unwrap();
    for _ in 0..200 {
        c.simulate_round();
    }
    assert_eq!(units(&c, StructureCode::Residential), 0);
    // A street next to them opens the plots.
    c.apply_tool(Tool::Road, (2, 17), (38, 17)).unwrap();
    // With workshops across it: homes without jobs or shops empty again.
    c.apply_tool(Tool::ZoneIndustrial, (2, 18), (38, 19)).unwrap();
    for _ in 0..200 {
        c.simulate_round();
    }
    assert!(units(&c, StructureCode::Residential) > 0);
}

#[test]
fn rules_choose_the_vehicles_of_each_age() {
    use opencity_core::traffic::VehicleKind;
    let old = rules_named("pre-industrial");
    // Road vehicles (trains and boats run apart).
    let kinds = |r: &Ruleset, id: &str| -> Vec<VehicleKind> {
        r.vehicles_for(r.resource(id).unwrap()).iter().filter(|v| !v.ways().sails() && !v.ways().allows(RoadKind::Rail)).map(|v| v.kind()).collect()
    };
    // No cars before 1800: people walk, carts carry the loads.
    for id in ["workers", "shoppers", "food", "goods", "cart", "cart.horse", "fodder"] {
        let k = kinds(&old, id);
        assert!(!k.is_empty() && k.iter().all(|k| k.graphic().is_none()), "{id}: {k:?}");
    }
    assert_eq!(kinds(&old, "workers"), [VehicleKind::Walker]);
    assert_eq!(kinds(&old, "cart.handcart"), [VehicleKind::Handcart]);
    assert!(old.vehicles_for(old.resource("goods").unwrap()).iter().all(|v| !v.ways().allows(RoadKind::Highway)));
    let new = rules_named("glassbox");
    assert!(kinds(&new, "goods").contains(&VehicleKind::Pickup));
    assert!(kinds(&new, "car.electric").contains(&VehicleKind::Car));

    // A bad model or way is refused.
    let mut bad = (*old).clone();
    bad.networks[0].vehicles[0].model = "spaceship".into();
    assert!(bad.validate().is_err());
    let mut bad = (*old).clone();
    bad.networks[0].vehicles[0].ways = vec!["canal".into()];
    assert!(bad.validate().is_err());

    // The medieval demo town only ever shows walkers and carts.
    let mut c = City::new(Terrain::flat(60, 60), None, Footprints::builtin(), 5);
    c.use_rules(old);
    opencity_core::scenario::demo_town(&mut c);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..600 {
        c.simulate_round();
        for v in &c.vehicles {
            assert!(v.kind.graphic().is_none() && v.top_speed.is_some_and(|t| t <= 1.0), "{:?}", v.kind);
            seen.insert(v.kind.id());
        }
        c.vehicles.clear();
    }
    assert!(seen.contains("walker") && seen.len() >= 2, "{seen:?}");
}

/// Ideas from cafés and restaurants become research points at schools, and
/// research unlocks tools and buildings.
#[test]
fn ideas_become_research_that_unlocks() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(r.clone());
    // Locked from the start: the highway tool, nuclear plants, and the top
    // residential levels.
    assert!(matches!(c.apply_tool(Tool::Highway, (2, 30), (20, 30)), Err(opencity_core::city::ToolError::Locked(_))));
    assert_eq!(c.tool_locked_by(Tool::NuclearPlant).as_deref(), Some("Nuclear fission"));
    {
        let gb = c.glassbox.as_mut().unwrap();
        assert!(!gb.unlocked(&r, "tower_2") && gb.unlocked(&r, "tower_1"));
        assert!(!gb.can_research(&r, "fission"), "needs steel-frame towers first");
        assert!(gb.set_research(Some("motorways")));
    }
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    c.apply_tool(Tool::School, (10, 2), (10, 2)).unwrap();
    for l in [8, 12, 16, 20] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap();
    c.apply_tool(Tool::Road, (13, 2), (13, 8)).unwrap();
    // Cross streets, so customers reach the cafés.
    for w in [1, 45] {
        c.apply_tool(Tool::Road, (w, 8), (w, 20)).unwrap();
    }
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 17), (44, 19)).unwrap();
    let mut done_at = None;
    for t in 0..2500 {
        c.simulate_round();
        if done_at.is_none() && c.glassbox.as_ref().unwrap().researched.contains("motorways") {
            done_at = Some(t);
        }
    }
    let gb = c.glassbox.as_ref().unwrap();
    let ideas = r.resource("ideas").unwrap();
    let research = r.resource("research").unwrap();
    println!("ideas made {} research made {} done at {done_at:?}", gb.balances.produced[ideas], gb.balances.produced[research]);
    assert!(gb.balances.produced[ideas] > 0.0 && gb.balances.produced[research] > 0.0);
    assert!(done_at.is_some(), "motorways never researched");
    assert!(gb.research.is_none() && gb.pools[research] > 0.0, "points keep pooling once the project is done");
    c.apply_tool(Tool::Highway, (2, 30), (20, 30)).unwrap();
    // Nothing research has not unlocked grew.
    let tower2 = r.unit("tower_2").unwrap() as u16;
    assert!(c.layer.structures().all(|(_, s)| s.unit != Some(tower2)));
    // Saves keep the research.
    let mut saved = Vec::new();
    opencity_core::save::save(&c, &mut saved).unwrap();
    let back = opencity_core::save::load(saved.as_slice(), Footprints::builtin()).unwrap();
    assert!(back.glassbox.as_ref().unwrap().researched.contains("motorways"));
}

#[test]
fn tech_trees_choose_a_charter_and_pay_bonuses() {
    // The projects come from techs/pre-industrial.toml, outside the rules.
    let r = rules_named("pre-industrial");
    assert_eq!(r.tech_tree.as_deref(), Some("pre-industrial"));
    assert!(r.tech("free_market").is_some() && r.tech("printing").is_some());
    let mut c = City::new(Terrain::flat(32, 32), None, Footprints::builtin(), 3);
    c.use_rules(r.clone());
    let gb = c.glassbox.as_mut().unwrap();
    assert!(gb.can_research(&r, "free_market") && gb.can_research(&r, "guild_charter"));
    assert!(!gb.unlocked(&r, "market_square") && !gb.unlocked(&r, "craft_hall"));
    // Choosing the guild charter rules the free market out for good.
    gb.researched.insert("guild_charter".into());
    assert!(gb.unlocked(&r, "craft_hall") && !gb.unlocked(&r, "market_square"));
    assert!(!gb.can_research(&r, "free_market") && gb.ruled_out(&r, "free_market"));
    assert!(!gb.set_research(Some("free_market")));
    assert!((gb.research_bonus(&r)[r.resource("goods").unwrap()] - 0.2).abs() < 1e-6);
    // Researching everything still picks one charter: the first listed.
    let mut d = City::new(Terrain::flat(32, 32), None, Footprints::builtin(), 3);
    d.use_rules(r.clone());
    d.research_all();
    let done = &d.glassbox.as_ref().unwrap().researched;
    assert!(done.contains("free_market") && !done.contains("guild_charter") && done.contains("banking"));
}

#[test]
fn research_bonuses_raise_production() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(r.clone());
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    for l in [8, 12, 16] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
    for _ in 0..300 {
        c.simulate_round();
    }
    let goods = r.resource("goods").unwrap();
    let mut boosted = c.clone();
    boosted.glassbox.as_mut().unwrap().researched.insert("industrial_policy".into());
    c.simulate_round();
    boosted.simulate_round();
    let (a, b) = (c.glassbox.as_ref().unwrap().balances.produced[goods], boosted.glassbox.as_ref().unwrap().balances.produced[goods]);
    assert!(a > 0.0, "no goods made");
    assert!((b / a - 1.2).abs() < 1e-3, "goods {a} -> {b}");
}

#[test]
fn services_face_the_street_and_turn() {
    use opencity_core::layer::Structure;
    let mut c = City::new(Terrain::flat(24, 24), None, Footprints::builtin(), 1);
    // A street along the west side of where the school goes, one north of it.
    c.apply_tool(Tool::Road, (5, 2), (5, 20)).unwrap();
    c.apply_tool(Tool::School, (6, 8), (6, 8)).unwrap();
    let s = c.layer.structure_at(6, 8).unwrap().clone();
    assert_eq!(Structure::front(s.facing), (-1, 0), "the school looks onto the street to its west");
    // Turning swaps a long footprint and keeps the origin.
    let (w0, l0) = s.size(c.footprints());
    let f = c.turn_building(6, 8).unwrap();
    assert_eq!(f, (s.facing + 1) % 4);
    let t = c.layer.structure_at(6, 8).unwrap().clone();
    assert_eq!(t.size(c.footprints()), (l0, w0));
    assert!(c.layer.structure_at(6 + t.size(c.footprints()).0 - 1, 8 + t.size(c.footprints()).1 - 1).is_some());
    // Turned buildings survive a save.
    let mut saved = Vec::new();
    opencity_core::save::save(&c, &mut saved).unwrap();
    let back = opencity_core::save::load(saved.as_slice(), Footprints::builtin()).unwrap();
    assert_eq!(back.layer.structure_at(6, 8).unwrap().facing, t.facing);
    // Roads are not turned.
    assert!(c.turn_building(5, 3).is_err());
}

#[test]
fn taxes_and_policies_steer_the_city() {
    let r = rules();
    assert_eq!(r.policy_set.as_deref(), Some("modern"));
    assert!(r.tax("property").is_some() && r.policy("energy").is_some());
    let build = || {
        let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
        c.use_rules(r.clone());
        c.research_all();
        c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
        for l in [8, 12, 16, 20] {
            c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
        }
        c.apply_tool(Tool::Road, (7, 2), (7, 8)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (2, 17), (44, 19)).unwrap();
        for _ in 0..300 {
            c.simulate_round();
        }
        c
    };
    let mut c = build();
    let taxes = r.resource("taxes").unwrap();
    {
        let gb = c.glassbox.as_mut().unwrap();
        assert_eq!(gb.tax_rate(&r, "property"), 9.0);
        // Rates stay within range.
        assert!(gb.set_tax_rate("property", 50.0));
        assert_eq!(gb.tax_rate(&r, "property"), 20.0);
        assert!(gb.set_tax_rate("property", 9.0) && gb.tax_rates.is_empty());
    }
    // Doubling every tax doubles the taxes made, and cuts demand.
    let mut doubled = c.clone();
    for t in ["property", "sales", "business"] {
        doubled.glassbox.as_mut().unwrap().set_tax_rate(t, 18.0);
    }
    c.simulate_round();
    doubled.simulate_round();
    let (a, b) = (c.glassbox.as_ref().unwrap(), doubled.glassbox.as_ref().unwrap());
    assert!((b.balances.produced[taxes] / a.balances.produced[taxes] - 2.0).abs() < 1e-3, "{} -> {}", a.balances.produced[taxes], b.balances.produced[taxes]);
    assert!(b.demand[0] < a.demand[0]);
    // A stance that needs research waits for it; an open one takes effect.
    let gb = c.glassbox.as_mut().unwrap();
    gb.researched.remove("fission");
    assert!(!gb.set_stance("energy", "atomic_age"));
    assert!(gb.set_stance("growth", "open_city"));
    assert_eq!(gb.stance(&r, "growth").unwrap().id, "open_city");
    assert_eq!(gb.stance(&r, "energy").unwrap().id, "balanced");
    let before = c.glassbox.as_ref().unwrap().demand[0];
    c.simulate_round();
    assert!(c.glassbox.as_ref().unwrap().demand[0] > before);
    // Saves keep rates and stances.
    c.glassbox.as_mut().unwrap().set_tax_rate("sales", 4.0);
    let mut saved = Vec::new();
    opencity_core::save::save(&c, &mut saved).unwrap();
    let back = opencity_core::save::load(saved.as_slice(), Footprints::builtin()).unwrap();
    let gb = back.glassbox.as_ref().unwrap();
    assert_eq!(gb.tax_rates.get("sales"), Some(&4.0));
    assert_eq!(gb.stances.get("growth").map(String::as_str), Some("open_city"));
}

#[test]
fn railways_link_towns_no_road_joins() {
    let r = rules();
    let build = |rail: bool| {
        let mut c = City::new(Terrain::flat(64, 24), None, Footprints::builtin(), 5);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        // West: houses. East: workshops and shops. No road between them.
        for (w1, w2, zone) in [(2, 16, Tool::ZoneResidential), (46, 60, Tool::ZoneIndustrial)] {
            c.apply_tool(Tool::Road, (w1, 8), (w2, 8)).unwrap();
            c.apply_tool(Tool::Road, (w1, 12), (w2, 12)).unwrap();
            c.apply_tool(Tool::Road, (w1, 8), (w1, 12)).unwrap();
            c.apply_tool(zone, (w1 + 1, 9), (w2, 11)).unwrap();
            // The plant touches the street, which carries its power.
            c.apply_tool(Tool::CoalPlant, (w1 + 2, 5), (w1 + 2, 5)).unwrap();
        }
        if rail {
            c.apply_tool(Tool::Rail, (5, 18), (58, 18)).unwrap();
            c.apply_tool(Tool::Station, (6, 16), (6, 16)).unwrap();
            c.apply_tool(Tool::Station, (50, 16), (50, 16)).unwrap();
            c.apply_tool(Tool::Road, (6, 13), (6, 15)).unwrap();
            c.apply_tool(Tool::Road, (50, 13), (50, 15)).unwrap();
        }
        for _ in 0..400 {
            c.simulate_round();
        }
        c
    };
    let crossing = |c: &City| -> f32 {
        let gb = c.glassbox.as_ref().unwrap();
        gb.flows.iter().filter(|(l, _)| (l.from.0 < 30) != (l.to.0 < 30)).map(|(_, v)| *v).sum()
    };
    let (without, with) = (build(false), build(true));
    let rail = opencity_core::rail::Railways::find(&with.layer, &with.terrain, with.footprints());
    assert_eq!(rail.stations.len(), 2, "both stations stand by the track");
    assert_eq!(crossing(&without), 0.0, "no road, no trips between the towns");
    assert!(crossing(&with) > 0.0, "the railway carries trips between the towns");
    // Cars never drive on the track; trains run between the stations.
    assert!(with.vehicles.iter().filter(|v| v.on_rail()).all(|v| v.mesh.as_deref().is_some_and(|m| m.contains("train"))));
}

#[test]
fn trams_and_buses_carry_people_farther() {
    let r = rules();
    // Two towns on one long street, too far apart to drive to work.
    let workers = r.resource("workers").unwrap();
    let build = |line: Option<Tool>| {
        let mut c = City::new(Terrain::flat(64, 24), None, Footprints::builtin(), 5);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        for (w1, w2, zone) in [(2, 12, Tool::ZoneResidential), (44, 58, Tool::ZoneIndustrial)] {
            c.apply_tool(Tool::Road, (w1, 8), (w2, 8)).unwrap();
            c.apply_tool(Tool::Road, (w1, 8), (w1, 12)).unwrap();
            c.apply_tool(zone, (w1 + 1, 9), (w2, 11)).unwrap();
            c.apply_tool(Tool::CoalPlant, (w1 + 2, 5), (w1 + 2, 5)).unwrap();
        }
        c.apply_tool(Tool::Road, (2, 12), (58, 12)).unwrap();
        match line {
            Some(Tool::MetroStation) => {
                // Under the houses and the workshops, then up to the stations.
                c.apply_tool(Tool::MetroLine, (11, 10), (45, 13)).unwrap();
                c.apply_tool(Tool::MetroLine, (11, 10), (11, 13)).unwrap();
                c.apply_tool(Tool::MetroStation, (11, 13), (11, 13)).unwrap();
                c.apply_tool(Tool::MetroStation, (45, 13), (45, 13)).unwrap();
            }
            Some(Tool::TramStop) => {
                c.apply_tool(Tool::TramLine, (2, 12), (58, 12)).unwrap();
                c.apply_tool(Tool::TramStop, (11, 13), (11, 13)).unwrap();
                c.apply_tool(Tool::TramStop, (45, 13), (45, 13)).unwrap();
            }
            Some(stop) => {
                c.apply_tool(stop, (11, 13), (11, 13)).unwrap();
                c.apply_tool(stop, (45, 13), (45, 13)).unwrap();
            }
            None => {}
        }
        // Commuters between the two towns, at the busiest moment: homes
        // whose people find no work empty again, and so do idle workshops.
        let mut busiest = 0f32;
        for _ in 0..400 {
            c.simulate_round();
            let gb = c.glassbox.as_ref().unwrap();
            busiest = busiest.max(gb.flows.iter().filter(|(l, _)| l.resource == workers && (l.from.0 < 30) != (l.to.0 < 30)).map(|(_, v)| *v).sum());
        }
        (c, busiest)
    };
    let crossing = |c: &(City, f32)| c.1;
    let (none, tram, bus, metro) = (build(None), build(Some(Tool::TramStop)), build(Some(Tool::BusStop)), build(Some(Tool::MetroStation)));
    let (tram_trip, bus_trip, metro_trip) = (crossing(&tram), crossing(&bus), crossing(&metro));
    let (tram, bus, metro) = (tram.0, bus.0, metro.0);
    assert_eq!(crossing(&none), 0.0, "too far to drive to work");
    let trams = opencity_core::rail::Railways::trams(&tram.layer, &tram.terrain, tram.footprints());
    assert_eq!(trams.stations.len(), 2, "both stops stand by the tram line");
    assert!(tram_trip > 0.0, "the tram carries people to work");
    assert!(bus_trip > 0.0, "so does the bus");
    let m = opencity_core::rail::Railways::metro(&metro.layer, &metro.terrain, metro.footprints());
    assert_eq!(m.stations.len(), 2, "both stations stand over the tunnel");
    assert!(metro.layer.has_tunnel(12, 10) && metro.layer.structure_at(12, 10).is_some(), "the tunnel runs under the buildings");
    assert!(metro_trip > 0.0, "and so does the metro");
    // Cars still use the tram street; trams and buses run between the stops.
    assert_eq!(tram.layer.structure_at(30, 12).map(|s| s.road), Some(RoadKind::Tram));
    assert!(tram.vehicles.iter().filter(|v| v.line.as_deref() == Some("tram")).all(|v| v.mesh.as_deref().is_some_and(|m| m.contains("tram"))));
    assert!(tram.vehicles.iter().any(|v| v.line.as_deref() == Some("tram")), "trams run");
    assert!(bus.vehicles.iter().any(|v| v.line.as_deref() == Some("bus") && v.kind == opencity_core::traffic::VehicleKind::Bus), "buses run");
}

#[test]
fn routes_the_player_draws_carry_people() {
    let r = rules();
    let workers = r.resource("workers").unwrap();
    // The two towns of the test above, with a bus stop each.
    let build = |route: bool| {
        let mut c = City::new(Terrain::flat(64, 24), None, Footprints::builtin(), 5);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        for (w1, w2, zone) in [(2, 12, Tool::ZoneResidential), (44, 58, Tool::ZoneIndustrial)] {
            c.apply_tool(Tool::Road, (w1, 8), (w2, 8)).unwrap();
            c.apply_tool(Tool::Road, (w1, 8), (w1, 12)).unwrap();
            c.apply_tool(zone, (w1 + 1, 9), (w2, 11)).unwrap();
            c.apply_tool(Tool::CoalPlant, (w1 + 2, 5), (w1 + 2, 5)).unwrap();
        }
        c.apply_tool(Tool::Road, (2, 12), (58, 12)).unwrap();
        c.apply_tool(Tool::BusStop, (11, 13), (11, 13)).unwrap();
        c.apply_tool(Tool::BusStop, (45, 13), (45, 13)).unwrap();
        // The player takes over: the city's own route is written down.
        c.set_manual_routes(true).unwrap();
        assert_eq!(c.transit().unwrap().routes.len(), 1);
        if !route {
            let id = c.transit().unwrap().routes[0].id;
            c.delete_route(id).unwrap();
        }
        let (mut busiest, mut riders) = (0f32, 0f32);
        for _ in 0..400 {
            c.simulate_round();
            let gb = c.glassbox.as_ref().unwrap();
            busiest = busiest.max(gb.flows.iter().filter(|(l, _)| l.resource == workers && (l.from.0 < 30) != (l.to.0 < 30)).map(|(_, v)| *v).sum());
            riders = riders.max(c.routes().first().map_or(0.0, |(_, i)| i.riders));
        }
        (c, busiest, riders)
    };
    let (with, crossing, riders) = build(true);
    assert!(crossing > 0.0, "the route carries people to work");
    assert!(riders > 0.0, "and counts them");
    assert!(with.vehicles.iter().any(|v| v.line.as_deref() == Some("bus")), "its buses run");
    let (without, crossing, _) = build(false);
    assert_eq!(crossing, 0.0, "two stops and no route: nobody rides");
    assert!(without.vehicles.iter().all(|v| v.line.as_deref() != Some("bus")), "and no bus runs");
}

#[test]
fn services_cover_what_they_can_drive_to_and_send_vehicles() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), 3);
    c.fund = 10_000_000;
    c.use_rules(r.clone());
    c.research_all();
    // A street with the fire station and houses on it; a second street just
    // as near, but not joined to the first.
    c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
    c.apply_tool(Tool::Road, (2, 16), (40, 16)).unwrap();
    c.apply_tool(Tool::CoalPlant, (2, 5), (2, 5)).unwrap();
    c.apply_tool(Tool::CoalPlant, (2, 17), (2, 17)).unwrap();
    c.apply_tool(Tool::FireDept, (20, 8), (20, 8)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (8, 11), (34, 11)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (8, 15), (34, 15)).unwrap();
    for _ in 0..200 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    let fire = r.layer("fire_safety").unwrap();
    let at = |w: u32, l: u32| gb.layer_value(fire, w, l, c.width());
    // Same distance from the station as the crow flies, very different by road.
    assert!(at(21, 11) > 1.0, "on the station's street: {}", at(21, 11));
    assert!(at(21, 15) < at(21, 11) / 2.0, "the other street cannot be driven to: {} vs {}", at(21, 15), at(21, 11));
    // Fire trucks go out along the streets.
    let trucks = c.vehicles.iter().filter(|v| v.mesh.as_deref() == Some("kenney/car-kit/firetruck")).count();
    let mut seen = trucks;
    let mut c2 = c.clone();
    for _ in 0..100 {
        // Without real time passing vehicles never arrive: make room.
        c2.vehicles.clear();
        c2.simulate_round();
        seen += c2.vehicles.iter().filter(|v| v.mesh.as_deref() == Some("kenney/car-kit/firetruck")).count();
    }
    assert!(seen > 0, "no fire truck was sent");
}

/// How far from a street a building may stand (its walk to the network).
fn rules_reach(r: &opencity_core::rules::Ruleset) -> u32 {
    r.growth.road_access.max(1) * 2 + 3
}

#[test]
fn commuters_ride_lines_across_the_border() {
    use opencity_core::region::Crossing;
    let r = rules();
    let workers = r.resource("workers").unwrap();
    // Workshops far from the west edge: too far to drive from the border,
    // unless a metro line comes over it.
    let run = |line: Option<Tool>| {
        let mut c = City::new(Terrain::flat(80, 24), None, Footprints::builtin(), 9);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.apply_tool(Tool::Road, (0, 10), (76, 10)).unwrap();
        c.apply_tool(Tool::Road, (40, 14), (66, 14)).unwrap();
        c.apply_tool(Tool::Road, (40, 10), (40, 14)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (41, 11), (65, 13)).unwrap();
        c.apply_tool(Tool::CoalPlant, (45, 5), (45, 5)).unwrap();
        let mut gates = vec![("street", (0, 10))];
        match line {
            Some(Tool::MetroLine) => {
                c.apply_tool(Tool::MetroLine, (0, 16), (60, 16)).unwrap();
                c.apply_tool(Tool::MetroStation, (46, 15), (46, 15)).unwrap();
                gates.push(("metro", (0, 16)));
            }
            Some(Tool::TramLine) => {
                // The border street becomes a tram line, with a stop by the workshops.
                c.apply_tool(Tool::TramLine, (0, 10), (60, 10)).unwrap();
                c.apply_tool(Tool::TramStop, (44, 9), (44, 9)).unwrap();
            }
            _ => {}
        }
        let mut imported = 0.0;
        for t in 0..300 {
            if t == 0 {
                let gb = c.glassbox.as_mut().unwrap();
                gb.gates = gates
                    .iter()
                    .map(|(link, at)| opencity_core::glassbox::Gate {
                        at: *at,
                        link: link.to_string(),
                        partner: [0, 0],
                        import: [("workers".to_string(), 40.0)].into(),
                        ..Default::default()
                    })
                    .collect();
            }
            c.simulate_round();
            imported += c.glassbox.as_ref().unwrap().balances.imported[workers];
        }
        (c, imported)
    };
    let (_, by_road) = run(None);
    assert_eq!(by_road, 0.0, "too far to commute by road from the border");
    let (metro, by_metro) = run(Some(Tool::MetroLine));
    assert!(by_metro > 0.0, "the metro brings commuters over the border");
    assert!(metro.crossings().iter().any(|c| c.is_metro() && c.side == 3 && c.at == 16), "the tunnel is a crossing");
    let (_, by_tram) = run(Some(Tool::TramLine));
    assert!(by_tram > 0.0, "so does a tram line");
    // Tunnels join tunnels; a neighbour gets its end bored free.
    let tunnel = Crossing { side: 1, at: 16, link: "metro".into() };
    assert!(tunnel.joins(&Crossing { side: 3, at: 16, link: "metro".into() }));
    assert!(!tunnel.joins(&Crossing { side: 3, at: 16, link: "street".into() }));
    let mut east = City::new(Terrain::flat(40, 24), None, Footprints::builtin(), 9);
    east.use_rules(r.clone());
    assert_eq!(east.connect_border(&tunnel.opposite()), Ok(true));
    assert!(east.layer.has_tunnel(0, 16));
}

#[test]
fn neighbouring_cities_trade_across_their_borders() {
    use opencity_core::region::Region;
    let r = rules();
    // `joined`: the border road meets the town's streets; `plant`: the town
    // makes its own power.
    let town = |zone: Tool, edge_west: bool, joined: bool, plant: bool| {
        let mut c = City::new(Terrain::flat(40, 24), None, Footprints::builtin(), 9);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.apply_tool(Tool::Road, (4, 8), (35, 8)).unwrap();
        c.apply_tool(Tool::Road, (4, 12), (35, 12)).unwrap();
        c.apply_tool(Tool::Road, (4, 8), (4, 12)).unwrap();
        c.apply_tool(zone, (5, 9), (33, 11)).unwrap();
        if plant {
            c.apply_tool(Tool::CoalPlant, (6, 5), (6, 5)).unwrap();
        }
        // A road out to the shared edge: the border crossing.
        let end = if joined { 4 } else { 2 };
        if edge_west {
            c.apply_tool(Tool::Road, (0, 10), (end, 10)).unwrap();
        } else {
            c.apply_tool(Tool::Road, (35, 10), (39, 10)).unwrap();
        }
        c
    };
    // West: a commuter town with workers and power to spare.
    let mut west = town(Tool::ZoneResidential, false, true, true);
    for _ in 0..300 {
        west.simulate_round();
    }
    let mut region = Region::new("Test", [2, 1], 40, 1, Some("glassbox".into()));
    region.summarize([0, 0], "Westville", "west.ocsave.json", &west);
    assert_eq!(region.cities[0].borders, [false, true, false, false]);
    let workers = r.resource("workers").unwrap();
    assert!(region.cities[0].surplus["workers"] > 1.0, "{:?}", region.cities[0].surplus);
    // East: workshops short of workers, trading month by month.
    let run = |trade: bool, joined: bool, plant: bool| {
        let mut east = town(Tool::ZoneIndustrial, true, joined, plant);
        let mut imported = vec![0.0; r.resources.len()];
        for t in 0..300 {
            if trade && t % 30 == 29 {
                let deals = region.trade([1, 0], &east);
                assert!(deals.iter().all(|d| d.gates.iter().all(|g| g.side == 3 && g.at == 10)), "{deals:?}");
                east.apply_trade(&deals);
            }
            east.simulate_round();
            let gb = east.glassbox.as_ref().unwrap();
            imported.iter_mut().zip(&gb.balances.imported).for_each(|(a, b)| *a += b);
        }
        // The network view: links out of the crossing's tile.
        let from_gate = east.glassbox.as_ref().unwrap().flows.keys().filter(|l| l.from == (0, 10) && l.resource == workers).count();
        (east, imported, from_gate)
    };
    let (alone, none, _) = run(false, true, true);
    let (trading, imported, from_gate) = run(true, true, true);
    assert!(none.iter().all(|v| *v == 0.0));
    assert!(imported[workers] > 0.0, "commuters came over the border");
    assert!(from_gate > 0, "commuters set out from the crossing");
    let gb = trading.glassbox.as_ref().unwrap();
    assert!(gb.gates.iter().any(|g| g.at == (0, 10) && g.import.contains_key("workers")), "{:?}", gb.gates);
    let fill = |c: &City| {
        let gb = c.glassbox.as_ref().unwrap();
        gb.units.values().map(|u| u.satisfaction).sum::<f32>() / gb.units.len().max(1) as f32
    };
    assert!(fill(&trading) > fill(&alone), "workshops are better staffed: {} vs {}", fill(&trading), fill(&alone));
    // The network view follows the streets: commuters leave the gate along
    // the border road, tile by tile, and every street stretch joins
    // neighbouring tiles.
    use opencity_core::netmap::Way;
    let links: Vec<_> = gb.flows.iter().map(|(k, v)| (*k, *v)).collect();
    let stretches = trading.network_stretches(&links);
    assert!(
        stretches.iter().any(|s| s.from == (0, 10) && s.to == (1, 10) && s.resource == workers && s.way == Way::Street),
        "commuters drive in along the border road"
    );
    assert!(stretches.iter().filter(|s| s.way == Way::Street).all(|s| s.tiles() <= rules_reach(&r) + 2), "street stretches are short steps");
    // A crossing the town's streets do not reach carries nothing.
    let (_, cut, _) = run(true, false, true);
    assert_eq!(cut[workers], 0.0, "no road from the crossing to the town");
    // Power comes over the border along the street into a town without a plant.
    let power = r.resource("power").unwrap();
    let (dark, unpowered, _) = run(true, true, false);
    assert!(unpowered[power] > 0.0, "power bought from the neighbour: {:?}", dark.glassbox.as_ref().unwrap().deficit[power]);
    let gb = dark.glassbox.as_ref().unwrap();
    let links: Vec<_> = gb.flows.iter().filter(|(k, _)| k.resource == power).map(|(k, v)| (*k, *v)).collect();
    let grid = dark.network_stretches(&links);
    assert!(grid.iter().any(|s| s.from == (0, 10) && s.way == Way::Grid), "power runs in from the gate through the grid: {:?}", &grid[..grid.len().min(5)]);
    // The region file round-trips.
    assert_eq!(Region::from_json(&region.to_json()).unwrap(), region);
}

#[test]
fn harbours_link_towns_across_a_lake() {
    let r = rules();
    let build = |harbours: bool| {
        let mut t = Terrain::flat(64, 24);
        for w in 22..=42 {
            for l in 0..=24 {
                t.set_corner(w, l, -1);
            }
        }
        let mut c = City::new(t, None, Footprints::builtin(), 5);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        for (w1, w2, zone) in [(2, 16, Tool::ZoneResidential), (47, 60, Tool::ZoneIndustrial)] {
            c.apply_tool(Tool::Road, (w1, 8), (w2, 8)).unwrap();
            c.apply_tool(Tool::Road, (w1, 12), (w2, 12)).unwrap();
            c.apply_tool(Tool::Road, (w1, 8), (w1, 12)).unwrap();
            c.apply_tool(zone, (w1 + 1, 9), (w2, 11)).unwrap();
            c.apply_tool(Tool::CoalPlant, (w1 + 2, 5), (w1 + 2, 5)).unwrap();
        }
        if harbours {
            c.apply_tool(Tool::Road, (16, 14), (20, 14)).unwrap();
            c.apply_tool(Tool::Road, (16, 12), (16, 14)).unwrap();
            c.apply_tool(Tool::Harbour, (19, 15), (19, 15)).unwrap();
            c.apply_tool(Tool::Road, (43, 14), (47, 14)).unwrap();
            c.apply_tool(Tool::Road, (47, 12), (47, 14)).unwrap();
            c.apply_tool(Tool::Harbour, (43, 15), (43, 15)).unwrap();
        }
        for _ in 0..400 {
            c.simulate_round();
        }
        c
    };
    let crossing = |c: &City| -> f32 {
        let gb = c.glassbox.as_ref().unwrap();
        gb.flows.iter().filter(|(l, _)| (l.from.0 < 30) != (l.to.0 < 30)).map(|(_, v)| *v).sum()
    };
    let (without, with) = (build(false), build(true));
    let water = opencity_core::rail::Railways::water(&with.layer, &with.terrain, with.footprints());
    assert_eq!(water.stations.len(), 2, "both harbours stand on the shore: {:?}", water.stations);
    assert_eq!(crossing(&without), 0.0);
    assert!(crossing(&with) > 0.0, "boats carry trips across the lake");
    assert!(with.vehicles.iter().filter(|v| v.water).all(|v| v.route.iter().all(|w| with.terrain.is_water(w.w, w.l))));
}

#[test]
fn canals_dig_water_through_empty_land() {
    let mut c = City::new(Terrain::flat(30, 20), None, Footprints::builtin(), 1);
    c.fund = 100_000;
    let before = c.fund;
    c.apply_tool(Tool::Canal, (2, 10), (20, 10)).unwrap();
    assert!((2..=20).all(|w| c.terrain.is_water(w, 10)));
    assert!(c.fund < before);
    // Not next to buildings.
    c.apply_tool(Tool::Road, (5, 15), (12, 15)).unwrap();
    assert!(c.apply_tool(Tool::Canal, (4, 14), (12, 14)).is_err());
}

#[test]
fn disasters_strike_and_coverage_protects() {
    let r = rules();
    assert!(r.disaster("fire").is_some() && r.disaster("flood").is_some_and(|d| d.near_water));
    let town = |station: bool| {
        let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), 3);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.glassbox.as_mut().unwrap().disasters_off = true;
        c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
        c.apply_tool(Tool::Road, (2, 14), (40, 14)).unwrap();
        c.apply_tool(Tool::Road, (2, 10), (2, 14)).unwrap();
        c.apply_tool(Tool::CoalPlant, (4, 5), (4, 5)).unwrap();
        // Homes, with jobs and shops along the far street.
        c.apply_tool(Tool::ZoneResidential, (3, 11), (40, 12)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (3, 13), (20, 13)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (24, 13), (40, 13)).unwrap();
        if station {
            c.apply_tool(Tool::FireDept, (20, 8), (20, 8)).unwrap();
        }
        for _ in 0..300 {
            c.simulate_round();
        }
        c
    };
    // Switched off, nothing strikes by chance.
    let quiet = town(false);
    assert!(quiet.notices.is_empty());
    let losses = |c: &City| -> u32 {
        (0..12u64)
            .map(|i| {
                let mut c = c.clone();
                let gb = c.glassbox.as_mut().unwrap();
                let mut rng = <rand_pcg::Pcg32 as rand::SeedableRng>::seed_from_u64(i);
                gb.strike("fire", Some((21, 12)), &mut c.layer, &c.terrain, &Footprints::builtin(), &mut rng).unwrap().hit
            })
            .sum()
    };
    let (bare, covered) = (losses(&quiet), losses(&town(true)));
    assert!(bare > 0, "fires burn houses");
    assert!(covered < bare, "a fire station nearby saves houses: {covered} vs {bare}");
    // By hand: a notice, and the fire trucks roll.
    let mut c = town(true);
    let e = c.strike("fire").unwrap();
    assert_eq!(c.notices.last(), Some(&e));
    assert!(c.vehicles.iter().any(|v| v.mesh.as_deref() == Some("kenney/car-kit/firetruck")));
    // Floods need water nearby: none on this dry map.
    assert!(c.strike("flood").is_none());
}

#[test]
fn fires_burn_on_spread_and_are_put_out() {
    let r = rules();
    let fire = r.disaster("fire").unwrap().clone();
    assert!(fire.lasts > 0 && fire.spread > 0.0 && fire.relief > 0.0, "the shipped fire burns on");
    let town = |station: bool, seed: u64| {
        let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), seed);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.glassbox.as_mut().unwrap().disasters_off = true;
        c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
        c.apply_tool(Tool::Road, (2, 14), (40, 14)).unwrap();
        c.apply_tool(Tool::Road, (2, 10), (2, 14)).unwrap();
        c.apply_tool(Tool::CoalPlant, (4, 5), (4, 5)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (3, 11), (40, 12)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (3, 13), (20, 13)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (24, 13), (40, 13)).unwrap();
        if station {
            c.apply_tool(Tool::FireDept, (20, 8), (20, 8)).unwrap();
        }
        for _ in 0..300 {
            c.simulate_round();
        }
        c
    };
    // Sets a house alight near the middle and lets the fire run its course:
    // (buildings lost, buildings that burnt at some time).
    let run = |mut c: City| -> (usize, usize, bool) {
        let width = c.width();
        let built = |c: &City| c.layer.structures().filter(|(_, s)| s.unit.is_some() && s.code.is_zone()).map(|(p, _)| p).collect::<Vec<_>>();
        let before = built(&c);
        // The house doing best near the middle (where the fire station is,
        // when there is one), so that little but the fire would empty it.
        let gb = c.glassbox.as_mut().unwrap();
        let mood = |p: &(u32, u32)| gb.unit_state(p.0, p.1, width).map_or(0.0, |u| u.satisfaction);
        let home = |p: &&(u32, u32)| c.layer.structure_at(p.0, p.1).is_some_and(|s| s.code == StructureCode::Residential) && p.0.abs_diff(21) <= 5;
        let at = *before.iter().filter(home).max_by(|a, b| mood(a).total_cmp(&mood(b))).unwrap();
        let tick = gb.tick;
        gb.afflictions
            .insert(at.1 * width + at.0, opencity_core::glassbox::Affliction { disaster: "fire".into(), since: tick, until: tick + fire.lasts as u64 });
        // It burns, and still stands.
        c.simulate_round();
        let mut burnt = std::collections::BTreeSet::new();
        for _ in 0..400 {
            burnt.extend(c.glassbox.as_ref().unwrap().afflictions.keys().copied());
            if c.glassbox.as_ref().unwrap().afflictions.is_empty() {
                break;
            }
            c.simulate_round();
        }
        assert!(c.glassbox.as_ref().unwrap().afflictions.is_empty(), "every fire ends");
        let after = built(&c);
        let lost = burnt.iter().filter(|k| !after.contains(&(*k % width, *k / width))).count();
        (lost, burnt.len().max(1), c.messages.iter().any(|m| m.contains("fire")))
    };
    let (mut bare, mut covered) = ((0, 0), (0, 0));
    for seed in 0..6 {
        let (l, b, told) = run(town(false, seed));
        assert!(told, "the outcome is reported");
        bare = (bare.0 + l, bare.1 + b);
        let (l, b, _) = run(town(true, seed));
        covered = (covered.0 + l, covered.1 + b);
    }
    assert!(bare.0 >= 6, "with no fire station what burns is lost: {bare:?}");
    assert!(bare.1 > 6, "and the fire passes next door at times: {bare:?}");
    assert!(covered.0 * 3 < bare.0, "a fire station puts most fires out: {covered:?} vs {bare:?}");
    assert!(covered.1 <= bare.1, "and they spread less: {covered:?} vs {bare:?}");
}

#[test]
fn amenities_take_visitors_and_raise_land_value() {
    let r = rules();
    for (tool, unit) in [
        (Tool::Stadium, "stadium"),
        (Tool::Mall, "shopping_mall"),
        (Tool::Museum, "museum"),
        (Tool::ModernArtMuseum, "modern_art_museum"),
        (Tool::OperaHouse, "opera_house"),
        (Tool::ArchaeologyMuseum, "archaeology_museum"),
    ] {
        assert_eq!(r.services.get(tool.id()).map(String::as_str), Some(unit), "{} builds {unit}", tool.id());
        let u = &r.units[r.unit(unit).unwrap()];
        assert!(u.needs.contains_key("shoppers") && u.emits.contains_key("land_value"), "{unit} takes visitors and lifts land value");
    }
    let town = |museum: bool| {
        let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), 3);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.glassbox.as_mut().unwrap().disasters_off = true;
        c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
        c.apply_tool(Tool::Road, (2, 14), (40, 14)).unwrap();
        c.apply_tool(Tool::Road, (2, 10), (2, 14)).unwrap();
        c.apply_tool(Tool::CoalPlant, (4, 5), (4, 5)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (3, 11), (40, 12)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (3, 13), (20, 13)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (24, 13), (40, 13)).unwrap();
        if museum {
            c.apply_tool(Tool::Museum, (20, 7), (20, 7)).unwrap();
        }
        for _ in 0..300 {
            c.simulate_round();
        }
        c
    };
    let (plain, with) = (town(false), town(true));
    let lv = r.layer("land_value").unwrap();
    let value = |c: &City| c.glassbox.as_ref().unwrap().layers[lv][(11 * c.width() + 21) as usize];
    assert!(value(&with) > value(&plain) + 1.0, "land value by the museum: {} vs {}", value(&with), value(&plain));
    let ideas = r.resource("ideas").unwrap();
    let made = |c: &City| c.glassbox.as_ref().unwrap().balances.produced[ideas];
    assert!(made(&with) > made(&plain), "a museum adds ideas: {} vs {}", made(&with), made(&plain));
}

#[test]
fn solar_and_fusion_plants_make_power_and_the_campus_is_big() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), 3);
    c.fund = 10_000_000;
    c.use_rules(r.clone());
    assert_eq!(c.tool_locked_by(Tool::SolarPlant).as_deref(), Some("Photovoltaics"));
    assert_eq!(c.tool_locked_by(Tool::FusionPlant).as_deref(), Some("Nuclear fusion"));
    let fusion = &r.techs[r.tech("fusion").unwrap()];
    assert!(fusion.regional && fusion.cost["research"] >= 10.0 * r.techs[r.tech("fission").unwrap()].cost["research"], "fusion is the biggest project");
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
    c.apply_tool(Tool::SolarPlant, (4, 5), (4, 5)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (3, 11), (20, 12)).unwrap();
    for _ in 0..40 {
        c.simulate_round();
    }
    let power = r.resource("power").unwrap();
    let made = |c: &City| c.glassbox.as_ref().unwrap().balances.produced[power];
    let sun = c.sky()[0];
    assert!((made(&c) - 120.0 * sun).abs() < 1.0, "a solar farm makes 120 on an average day: {} under {sun}", made(&c));
    assert!(c.layer.structures().any(|(_, s)| s.code == StructureCode::Residential && s.level > 0), "homes grow on solar power");
    c.apply_tool(Tool::FusionPlant, (24, 2), (24, 2)).unwrap();
    for _ in 0..5 {
        c.simulate_round();
    }
    assert!(made(&c) > 1000.0, "a fusion plant makes far more: {}", made(&c));
    // The university is a 7 x 5 campus; those built before keep their model.
    c.apply_tool(Tool::University, (24, 14), (24, 14)).unwrap();
    let (_, s) = c.layer.structures().find(|(_, s)| s.code == StructureCode::University).unwrap();
    assert_eq!(s.graphic, opencity_core::GraphicCode::UNIVERSITY);
    let mut size = c.footprints().size(s.graphic);
    if size.0 < size.1 {
        size = (size.1, size.0);
    }
    assert_eq!(size, (7, 5));
    assert_eq!(c.footprints().size(opencity_core::GraphicCode::UNIVERSITY_OLD), (5, 4));
}

#[test]
fn sun_and_wind_power_follow_the_sky() {
    use opencity_core::city::{Speed, Weather};
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), 3);
    c.fund = 10_000_000;
    c.use_rules(r.clone());
    assert_eq!(c.tool_locked_by(Tool::WindTurbine).as_deref(), Some("Wind power"));
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
    c.apply_tool(Tool::WindTurbine, (12, 9), (12, 9)).unwrap();
    let power = r.resource("power").unwrap();
    let made = |c: &City| c.glassbox.as_ref().unwrap().balances.produced[power];
    let under = |c: &mut City, w: Weather| {
        c.weather = w;
        for _ in 0..15 {
            c.simulate_round();
        }
        made(c)
    };
    // A turbine makes its 25 times what the wind gives: more in a storm.
    let calm = under(&mut c, Weather::Clear);
    assert!((calm - 25.0 * c.sky()[1]).abs() < 1.5, "a turbine in fine weather: {calm} under {:?}", c.sky());
    let storm = under(&mut c, Weather::Storm);
    assert!(storm > 2.0 * calm, "a storm turns the blades faster: {storm} against {calm}");
    // A solar farm makes less under clouds, and nothing at night.
    c.apply_tool(Tool::Destroy, (12, 9), (12, 9)).unwrap();
    c.apply_tool(Tool::SolarPlant, (4, 5), (4, 5)).unwrap();
    let clear = under(&mut c, Weather::Clear);
    let rain = under(&mut c, Weather::Rain);
    assert!(clear > 0.0 && rain < 0.5 * clear, "clouds dim the panels: {rain} against {clear}");
    // With the clock running the sun follows the hour: the 16th of the
    // month is the evening, the 6th noon.
    c.speed = Speed::Normal;
    c.update(0.001);
    c.date.day = 16;
    assert!((c.hour() - 20.0).abs() < 0.1, "{}", c.hour());
    assert_eq!(under(&mut c, Weather::Clear), 0.0, "no sun at night");
    c.date.day = 6;
    assert!(under(&mut c, Weather::Clear) > 2.0 * clear, "the most at noon");
}

#[test]
fn electric_car_policies_clear_the_air() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(r.clone());
    c.fund = 1_000_000;
    // The stances wait for their research.
    assert!(!c.glassbox.as_mut().unwrap().set_stance("vehicles", "combustion_ban"));
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
    for l in [8, 12, 16, 20] {
        c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (7, 2), (7, 20)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 17), (44, 19)).unwrap();
    for _ in 0..300 {
        c.simulate_round();
    }
    let (petrol, electric) = (r.resource("car.gasoline").unwrap(), r.resource("car.electric").unwrap());
    let (pm10, noise) = (r.layer("AirQuality.pm10").unwrap(), r.layer("Noise.level").unwrap());
    let read = |c: &City| {
        let gb = c.glassbox.as_ref().unwrap();
        let sum = |l: usize| gb.layers[l].iter().sum::<f32>();
        (gb.balances.produced[petrol], gb.balances.produced[electric], sum(pm10), sum(noise))
    };
    let mut banned = c.clone();
    assert!(banned.glassbox.as_mut().unwrap().set_stance("vehicles", "combustion_ban"));
    let mut grants = c.clone();
    assert!(grants.glassbox.as_mut().unwrap().set_stance("vehicles", "ev_grants"));
    for _ in 0..40 {
        c.simulate_round();
        banned.simulate_round();
        grants.simulate_round();
    }
    let (a, g, b) = (read(&c), read(&grants), read(&banned));
    assert!(a.0 > 0.0 && (a.1 / (a.0 + a.1) - 0.25).abs() < 0.01, "one car in four is electric: {a:?}");
    assert!((g.1 / (g.0 + g.1) - 0.6).abs() < 0.01, "six in ten with grants: {g:?}");
    assert!(b.0 == 0.0 && b.1 > 0.0, "none burns fuel under the ban: {b:?}");
    assert!(g.2 < 0.85 * a.2 && b.2 < 0.4 * a.2, "the air clears: {} {} {}", a.2, g.2, b.2);
    assert!(g.3 < a.3 && b.3 < 0.8 * a.3, "the streets are quieter: {} {} {}", a.3, g.3, b.3);
}

#[test]
fn a_nuclear_accident_empties_the_land_around_the_plant() {
    let r = rules();
    let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 11);
    c.use_rules(r.clone());
    c.fund = 1_000_000;
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    // No plant, no accident.
    assert!(c.strike("meltdown").is_none());
    c.apply_tool(Tool::CoalPlant, (40, 2), (40, 2)).unwrap();
    for l in [8, 12, 16, 20] {
        c.apply_tool(Tool::Road, (2, l), (60, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (45, 2), (45, 20)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 9), (60, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (60, 15)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 17), (60, 19)).unwrap();
    c.apply_tool(Tool::NuclearPlant, (6, 21), (6, 21)).unwrap();
    for _ in 0..300 {
        c.simulate_round();
    }
    let built = |c: &City, near: bool| c.layer.structures().filter(|(p, s)| s.code.is_zone() && s.unit.is_some() && (p.0 < 22) == near).count();
    let (near, far) = (built(&c, true), built(&c, false));
    assert!(near > 10 && far > 20, "a town on both sides: {near} {far}");
    let e = c.strike("meltdown").expect("the plant has an accident");
    assert!(e.hit > 0 && !e.burning);
    assert_eq!(units(&c, StructureCode::NuclearPlant), 0, "the plant is lost");
    assert!(built(&c, true) < near, "the blocks around it are evacuated");
    let radiation = r.layer("radiation").unwrap();
    let at = |c: &City, w: u32, l: u32| c.glassbox.as_ref().unwrap().layers[radiation][(l * 64 + w) as usize];
    let centre = at(&c, e.at.0, e.at.1);
    assert!(centre > 50.0 && at(&c, 50, 18) == 0.0, "fallout around the plant only: {centre}");
    for _ in 0..400 {
        c.simulate_round();
    }
    let hot = c.layer.structures().filter(|(p, s)| s.code.is_zone() && s.unit.is_some() && at(&c, p.0, p.1) > 4.5).count();
    assert_eq!(hot, 0, "nobody stays on contaminated land");
    assert!(built(&c, false) >= far / 2, "the far side of town lives on: {} of {far}", built(&c, false));
    assert!(at(&c, e.at.0, e.at.1) < centre * 0.75, "it fades");
}

#[test]
fn untreated_sewage_dirties_the_ground_water() {
    let r = rules();
    let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 5);
    c.use_rules(r.clone());
    c.fund = 1_000_000;
    assert_eq!(c.tool_locked_by(Tool::Waterworks).as_deref(), Some("Water purification"));
    assert!(c.tool_locked_by(Tool::SewageOutfall).is_none() && c.tool_locked_by(Tool::Wetland).is_none());
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.apply_tool(Tool::Road, (2, 10), (60, 10)).unwrap();
    // A mall makes sewage; with no plant on its mains it runs into the ground.
    c.apply_tool(Tool::Mall, (4, 11), (4, 11)).unwrap();
    let dirt = r.layer("water_pollution").unwrap();
    let at = |c: &City, w: u32, l: u32| c.glassbox.as_ref().unwrap().layers[dirt][(l * 64 + w) as usize];
    let run = |c: &mut City, n: u32| (0..n).for_each(|_| c.simulate_round());
    run(&mut c, 80);
    let spilt = at(&c, 6, 12);
    assert!(spilt > 1.0 && at(&c, 41, 9) < 0.01, "sewage in the ground under the mall: {spilt}");
    // An outfall on its mains takes the sewage away, and lets it out there.
    c.apply_tool(Tool::SewageOutfall, (41, 11), (41, 11)).unwrap();
    c.apply_tool(Tool::WaterPipe, (6, 13), (41, 13)).unwrap();
    c.apply_tool(Tool::WaterPipe, (41, 11), (41, 13)).unwrap();
    // Two pumping stations, one by the outfall and one far from it.
    c.apply_tool(Tool::PumpingStation, (43, 8), (43, 8)).unwrap();
    c.apply_tool(Tool::PumpingStation, (20, 8), (20, 8)).unwrap();
    run(&mut c, 150);
    assert!(at(&c, 6, 12) < spilt * 0.3, "the mall's ground is clean again: {} from {spilt}", at(&c, 6, 12));
    assert!(at(&c, 43, 8) > 8.0, "and the outfall's is not: {}", at(&c, 43, 8));
    let mood = |c: &City, w: u32, l: u32| c.glassbox.as_ref().unwrap().unit_state(w, l, 64).unwrap().satisfaction;
    assert!(mood(&c, 43, 8) < 0.7 * mood(&c, 20, 8), "a pump on dirty ground gives less: {} against {}", mood(&c, 43, 8), mood(&c, 20, 8));
    // A waterworks there does not mind, and reed beds clean the ground.
    let mut reeds = c.clone();
    reeds.apply_tool(Tool::Wetland, (43, 11), (43, 11)).unwrap();
    reeds.apply_tool(Tool::Wetland, (38, 11), (38, 11)).unwrap();
    reeds.apply_tool(Tool::Wetland, (40, 7), (40, 7)).unwrap();
    run(&mut c, 100);
    run(&mut reeds, 100);
    assert!(at(&reeds, 43, 8) < 0.7 * at(&c, 43, 8), "reed beds clean it: {} against {}", at(&reeds, 43, 8), at(&c, 43, 8));
    let waterworks = &r.units[r.unit("waterworks").unwrap()];
    assert!(waterworks.requires.is_empty() && waterworks.produce["water"] > r.units[r.unit("pumping_station").unwrap()].produce["water"]);
}

#[test]
fn tourists_come_through_the_gateways_to_what_there_is_to_see() {
    let r = rules();
    let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 9);
    c.use_rules(r.clone());
    c.fund = 1_000_000;
    assert_eq!(c.tool_locked_by(Tool::ResortHotel).as_deref(), Some("Tourism"));
    assert_eq!(c.tool_locked_by(Tool::AmusementPark).as_deref(), Some("Tourism"));
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.apply_tool(Tool::CoalPlant, (40, 2), (40, 2)).unwrap();
    for l in [8, 12, 16, 20] {
        c.apply_tool(Tool::Road, (2, l), (60, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (45, 2), (45, 20)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 9), (60, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (60, 15)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 17), (60, 19)).unwrap();
    // A tower with a view, and nobody to come and see it.
    c.apply_tool(Tool::ObservationTower, (4, 21), (4, 21)).unwrap();
    let run = |c: &mut City, n: u32| (0..n).for_each(|_| c.simulate_round());
    run(&mut c, 250);
    let tourists = r.resource("tourists").unwrap();
    let mood = |c: &City| c.glassbox.as_ref().unwrap().unit_state(4, 21, 64).unwrap().satisfaction;
    let lonely = mood(&c);
    assert_eq!(c.glassbox.as_ref().unwrap().balances.delivered[tourists], 0.0);
    assert!(lonely < 0.5, "an attraction without visitors all but closes: {lonely}");
    // A railway station brings them.
    c.apply_tool(Tool::Station, (12, 21), (12, 21)).unwrap();
    run(&mut c, 120);
    let gb = c.glassbox.as_ref().unwrap();
    assert!(gb.balances.delivered[tourists] > 8.0, "visitors arrive by train: {}", gb.balances.delivered[tourists]);
    assert!(mood(&c) > lonely + 0.3, "and the tower lives: {} from {lonely}", mood(&c));
    // Advertising brings a third more through the same station.
    let before = gb.balances.produced[tourists];
    assert!(c.glassbox.as_mut().unwrap().set_stance("tourism", "advertising"));
    run(&mut c, 3);
    let after = c.glassbox.as_ref().unwrap().balances.produced[tourists];
    assert!(after > before * 1.2, "{before} -> {after}");
}

#[test]
fn a_region_researches_fusion_together() {
    use opencity_core::region::Region;
    let r = rules();
    let town = |seed| {
        let mut c = City::new(Terrain::flat(32, 32), None, Footprints::builtin(), seed);
        c.use_rules(r.clone());
        let gb = c.glassbox.as_mut().unwrap();
        gb.disasters_off = true;
        for t in ["steel_frame", "fission", "computing"] {
            gb.researched.insert(t.to_string());
        }
        c
    };
    let research = r.resource("research").unwrap();
    let cost = r.techs[r.tech("fusion").unwrap()].cost["research"];
    let (mut west, mut east) = (town(1), town(2));
    let mut region = Region::new("Test", [2, 1], 32, 1, Some("glassbox".into()));
    // West pays 60% of it, then its player moves on.
    {
        let gb = west.glassbox.as_mut().unwrap();
        gb.pools[research] = cost * 0.6;
        assert!(gb.set_research(Some("fusion")));
    }
    west.simulate_round();
    assert!((west.glassbox.as_ref().unwrap().research_progress(&r, "fusion") - 0.6).abs() < 0.01);
    region.summarize([0, 0], "Westville", "west.ocsave.json", &west);
    // East sees what was paid, and pays only the rest.
    east.apply_joint(&region.joint_for([1, 0]));
    {
        let gb = east.glassbox.as_mut().unwrap();
        assert!((gb.joint_progress(&r, "fusion") - 0.6).abs() < 0.01);
        gb.pools[research] = cost * 0.5;
        assert!(gb.set_research(Some("fusion")));
    }
    east.simulate_round();
    let gb = east.glassbox.as_ref().unwrap();
    assert!(gb.researched.contains("fusion"), "the region's 60% and the town's 40% finish it");
    assert!((gb.pools[research] - cost * 0.1).abs() < cost * 0.01, "the town paid 40%, not 50%: {}", gb.pools[research]);
    assert!(east.tool_locked_by(Tool::FusionPlant).is_none());
    // Back in the west, the discovery is theirs too.
    region.summarize([1, 0], "Eastville", "east.ocsave.json", &east);
    assert_eq!(region.city([1, 0]).unwrap().joint_done, ["fusion"]);
    west.apply_joint(&region.joint_for([0, 0]));
    assert!(west.glassbox.as_ref().unwrap().researched.contains("fusion"));
    assert!(west.messages.iter().any(|m| m.contains("Nuclear fusion")));
    // A project that is not region-wide stays the town's own business.
    assert!(!west.glassbox.as_ref().unwrap().researched.contains("photovoltaics"));
}

#[test]
fn cousin_vinnie_brings_money_and_the_family() {
    let r = rules();
    let mut c = City::new(Terrain::flat(32, 24), None, Footprints::builtin(), 3);
    c.use_rules(r.clone());
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    let before = c.fund;
    assert!(c.cheat("give me money").is_none());
    assert!(c.cheat("CallCousinVinnie;").is_some());
    assert_eq!(c.fund, before + 1_000_000);
    assert!(c.mafia.as_ref().is_some_and(|m| m.heat == 1.0));
    // A month later the family collects.
    let fund = c.fund;
    for _ in 0..31 {
        c.update(opencity_core::city::MS_PER_DAY);
    }
    let m = c.mafia.as_ref().unwrap();
    assert!(m.collected > 0 && c.fund < fund, "protection money: {}", m.collected);
    assert!(c.messages.iter().any(|t| t.contains("protection money")));
    // Police stations drive them out over the months.
    c.fund = 10_000_000;
    c.apply_tool(Tool::Road, (2, 10), (30, 10)).unwrap();
    for x in [4, 10, 16, 22] {
        c.apply_tool(Tool::PoliceDept, (x, 11), (x, 11)).unwrap();
    }
    for _ in 0..(30 * 12) {
        c.update(opencity_core::city::MS_PER_DAY);
    }
    assert!(c.mafia.is_none(), "the family left: {:?}", c.mafia);
    // Saved and loaded, the family stays.
    c.cheat("callcousinvinnie");
    let mut saved = Vec::new();
    opencity_core::save::save(&c, &mut saved).unwrap();
    let back = opencity_core::save::load(saved.as_slice(), Footprints::builtin()).unwrap();
    assert!(back.mafia.is_some());
}

#[test]
fn the_budget_books_every_line_and_funding_matters() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 32), None, Footprints::builtin(), 3);
    c.fund = 1_000_000;
    c.use_rules(r.clone());
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
    c.apply_tool(Tool::Road, (2, 14), (40, 14)).unwrap();
    c.apply_tool(Tool::Road, (2, 10), (2, 14)).unwrap();
    c.apply_tool(Tool::CoalPlant, (4, 5), (4, 5)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (3, 11), (40, 13)).unwrap();
    c.apply_tool(Tool::FireDept, (20, 8), (20, 8)).unwrap();
    for _ in 0..(30 * 3) {
        c.update(opencity_core::city::MS_PER_DAY);
    }
    let last = c.last_ledger.clone();
    assert!(last.keys().any(|k| k.starts_with("Taxes: Property")), "{last:?}");
    assert!(last.keys().any(|k| k == "Upkeep: Fire station"), "{last:?}");
    // Loans: money now, monthly repayments booked.
    let fund = c.fund;
    let loan = c.take_loan(50_000).unwrap();
    assert_eq!(c.fund, fund + 50_000);
    assert!(loan.payment * loan.months_left as i64 > 50_000, "interest is charged");
    for _ in 0..31 {
        c.update(opencity_core::city::MS_PER_DAY);
    }
    assert!(c.last_ledger.get("Loans: repayments").is_some_and(|v| *v < 0.0));
    assert!(c.take_loan(1).is_ok() && c.take_loan(1).is_ok() && c.take_loan(1).is_err(), "three loans at most");
    // Funding: half-funded fire stations cost less and cover less.
    let fire = r.layer("fire_safety").unwrap();
    let mut half = c.clone();
    half.glassbox.as_mut().unwrap().set_funding("fire_station", 0.5);
    for _ in 0..60 {
        c.simulate_round();
        half.simulate_round();
    }
    let cover = |c: &City| c.glassbox.as_ref().unwrap().layer_value(fire, 21, 11, c.width());
    assert!(cover(&half) < cover(&c), "{} vs {}", cover(&half), cover(&c));
    let upkeep = |c: &City| c.glassbox.as_ref().unwrap().ledger.get("Upkeep: Fire station").copied().unwrap_or(0.0);
    assert!(upkeep(&half) > upkeep(&c), "half the cost: {} vs {}", upkeep(&half), upkeep(&c));
}

#[test]
fn goals_are_won_and_lost() {
    use opencity_core::goals::{GoalDef, GoalStatus, Scenario};
    let goal = |name: &str, metric: &str, at_least: f64, within: Option<u32>, always: bool| GoalDef {
        name: name.into(),
        metric: metric.into(),
        at_least: Some(at_least),
        at_most: None,
        within_years: within,
        always,
        hint: String::new(),
    };
    let scenario = |goals| Scenario { id: "t".into(), name: "Test".into(), goals, ..Default::default() };
    let month = |c: &mut City| {
        for _ in 0..31 {
            c.update(opencity_core::city::MS_PER_DAY);
        }
    };
    // Won: money in hand, and kept out of debt.
    let mut c = City::new(Terrain::flat(24, 24), None, Footprints::builtin(), 1);
    c.set_goals(&scenario(vec![goal("Rich", "fund", 1000.0, Some(2), false), goal("No debt", "fund", 0.0, None, true)]));
    month(&mut c);
    assert_eq!(c.goals.as_ref().unwrap().status, GoalStatus::Won);
    assert!(c.messages.iter().any(|m| m.contains("won")));
    // Lost: in debt.
    let mut c = City::new(Terrain::flat(24, 24), None, Footprints::builtin(), 1);
    c.set_goals(&scenario(vec![goal("Big", "population", 1e9, None, false), goal("No debt", "fund", 0.0, None, true)]));
    c.fund = -5;
    month(&mut c);
    assert!(matches!(c.goals.as_ref().unwrap().status, GoalStatus::Lost(_)));
    // Lost: out of time.
    let mut c = City::new(Terrain::flat(24, 24), None, Footprints::builtin(), 1);
    c.set_goals(&scenario(vec![goal("Big", "population", 1e9, Some(1), false)]));
    for _ in 0..13 {
        month(&mut c);
    }
    assert_eq!(c.goals.as_ref().unwrap().status, GoalStatus::Lost("Big: out of time".into()));
    // Saves keep the goals.
    let mut saved = Vec::new();
    opencity_core::save::save(&c, &mut saved).unwrap();
    assert!(opencity_core::save::load(saved.as_slice(), Footprints::builtin()).unwrap().goals.is_some());
}

#[test]
fn ideas_spread_across_a_region() {
    use opencity_core::region::{Region, RegionCity};
    let r = rules();
    assert!(r.resources[r.resource("ideas").unwrap()].shared);
    let mut region = Region::new("R", [2, 1], 32, 1, Some("glassbox".into()));
    let mut thinker = RegionCity { slot: [1, 0], name: "Athens".into(), ..Default::default() };
    thinker.culture.insert("ideas".into(), 20.0);
    region.cities.push(thinker);
    let mut c = City::new(Terrain::flat(24, 24), None, Footprints::builtin(), 1);
    c.use_rules(r.clone());
    let ideas = r.resource("ideas").unwrap();
    let inflow = region.culture_for([0, 0]);
    assert!((inflow["ideas"] - 2.0).abs() < 1e-6, "a tenth of the rest of the region");
    c.apply_culture(&inflow);
    for _ in 0..10 {
        c.simulate_round();
    }
    assert!(c.glassbox.as_ref().unwrap().pools[ideas] >= 19.0, "ideas arrived: {}", c.glassbox.as_ref().unwrap().pools[ideas]);
}

#[test]
fn seasons_and_weather_turn() {
    use opencity_core::city::{Season, Weather};
    let mut c = City::new(Terrain::flat(16, 16), None, Footprints::builtin(), 4);
    assert!((6.0..18.0).contains(&c.hour()), "a new city opens in daylight, not at {}", c.hour());
    let mut seen: Vec<(Season, Weather)> = Vec::new();
    for _ in 0..(30 * 24) {
        c.update(opencity_core::city::MS_PER_DAY);
        seen.push((c.season(), c.weather));
        assert!((0.0..24.0).contains(&c.hour()));
    }
    assert!(seen.iter().any(|(s, w)| *s == Season::Winter && *w == Weather::Snow), "snow in winter");
    assert!(!seen.iter().any(|(s, w)| *s == Season::Summer && *w == Weather::Snow), "never in summer");
    assert!(seen.iter().any(|(_, w)| *w == Weather::Rain));
    // Weather lasts a week.
    let changes = seen.windows(2).filter(|w| w[0].1 != w[1].1).count();
    assert!(changes < seen.len() / 5, "{changes} changes in {} days", seen.len());
}

#[test]
fn border_crossings_join_neighbouring_maps() {
    use opencity_core::region::{Crossing, Region};
    let mut west = City::new(Terrain::flat(32, 32), None, Footprints::builtin(), 3);
    west.fund = 1_000_000;
    west.apply_tool(Tool::Road, (20, 10), (31, 10)).unwrap();
    west.apply_tool(Tool::PowerLine, (25, 3), (31, 3)).unwrap();
    let out: Vec<_> = west.crossings().into_iter().filter(|c| c.side == 1).collect();
    assert_eq!(out, vec![Crossing { side: 1, at: 3, link: "power_line".into() }, Crossing { side: 1, at: 10, link: "street".into() },]);
    let mut region = Region::new("Test", [2, 1], 32, 1, None);
    region.summarize([0, 0], "Westville", "west.ocsave.json", &west);
    assert!(region.has_slot([0, 0], 1) && !region.has_slot([0, 0], 3) && !region.has_slot([0, 0], 0));
    // East sees them on its west edge, at the same rows.
    let incoming = region.incoming([1, 0]);
    assert_eq!(incoming.len(), 2);
    assert!(incoming.iter().all(|(from, c)| from == "Westville" && c.side == 3));
    let mut east = City::new(Terrain::flat(32, 32), None, Footprints::builtin(), 4);
    east.fund = 0;
    for (_, c) in &incoming {
        assert_eq!(east.connect_border(c), Ok(true), "{c:?}");
        assert_eq!(east.connect_border(c), Ok(false), "built once");
    }
    assert_eq!(east.fund, 0, "the neighbour's crossing is free");
    let back: Vec<_> = east.crossings().into_iter().map(|c| c.opposite()).collect();
    assert_eq!(back, out, "both maps have the same crossings");
    assert!(east.layer.structure_at(0, 10).is_some_and(|s| s.code == opencity_core::StructureCode::Road));
    // Bulldozed, a neighbour's crossing stays gone.
    east.fund = 1_000;
    east.apply_tool(Tool::Destroy, (0, 3), (0, 3)).unwrap();
    assert_eq!(east.connect_border(&incoming[0].1), Ok(false));
    assert!(east.layer.structure_at(0, 3).is_none());
    // A railway is not joined by a street.
    let rail = Crossing { side: 3, at: 10, link: "rail".into() };
    assert!(east.connect_border(&rail).is_err(), "the street is in the way");
}

#[test]
fn water_and_waste_serve_the_buildings() {
    let r = rules();
    let water = r.resource("water").unwrap();
    let sewage = r.resource("sewage").unwrap();
    let waste = r.resource("waste").unwrap();
    // The demo town has a pumping station, a treatment plant, a water tower
    // and a dump: the bigger buildings get water, sewage treatment and
    // rubbish trucks.
    let mut c = City::new(Terrain::flat(60, 60), None, Footprints::builtin(), 5);
    c.use_rules(r.clone());
    opencity_core::scenario::demo_town(&mut c);
    for code in [StructureCode::PumpingStation, StructureCode::WaterTreatment, StructureCode::WaterTower, StructureCode::Dump] {
        assert!(c.layer.structures().any(|(_, s)| s.code == code), "{code:?} placed");
    }
    let (mut got, mut made) = (vec![0.0f32; r.resources.len()], vec![0.0f32; r.resources.len()]);
    for _ in 0..800 {
        c.simulate_round();
        let gb = c.glassbox.as_ref().unwrap();
        got.iter_mut().zip(&gb.balances.delivered).for_each(|(a, b)| *a += b);
        made.iter_mut().zip(&gb.balances.produced).for_each(|(a, b)| *a += b);
    }
    // Low-density towns need water and rubbish collection; sewage treatment
    // waits for denser buildings, but the plant runs.
    assert!(got[water] > 0.0 && got[waste] > 0.0, "water {} waste {}", got[water], got[waste]);
    assert!(made[sewage] > 0.0, "the treatment plant works");
    let gb = c.glassbox.as_ref().unwrap();
    assert!(gb.flows.keys().any(|l| l.resource == waste), "rubbish trucks make rounds");

    // A pump off the streets reaches them only along a water pipe.
    let run = |pipe: bool| {
        let mut c = City::new(Terrain::flat(40, 24), None, Footprints::builtin(), 3);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.apply_tool(Tool::Road, (4, 8), (35, 8)).unwrap();
        c.apply_tool(Tool::Road, (4, 12), (35, 12)).unwrap();
        c.apply_tool(Tool::Road, (4, 8), (4, 12)).unwrap();
        // Homes with jobs and shops: only thriving houses grow to want water.
        c.apply_tool(Tool::ZoneResidential, (5, 9), (16, 11)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (17, 9), (24, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (25, 9), (33, 11)).unwrap();
        c.apply_tool(Tool::CoalPlant, (6, 3), (6, 3)).unwrap();
        c.apply_tool(Tool::Road, (6, 6), (12, 6)).unwrap();
        c.apply_tool(Tool::Road, (12, 6), (12, 8)).unwrap();
        // The pump stands in a field to the south, with a road for its workers
        // that does not join the town's streets.
        c.apply_tool(Tool::PumpingStation, (20, 17), (20, 17)).unwrap();
        c.apply_tool(Tool::Road, (19, 19), (25, 19)).unwrap();
        // Mains under the southern street serve the houses along it.
        c.apply_tool(Tool::WaterPipe, (4, 12), (35, 12)).unwrap();
        if pipe {
            // Under the street and out across the field to the pump.
            c.apply_tool(Tool::WaterPipe, (20, 12), (20, 16)).unwrap();
        }
        let mut water_in = 0.0;
        for _ in 0..300 {
            c.simulate_round();
            water_in += c.glassbox.as_ref().unwrap().balances.delivered[water];
        }
        water_in
    };
    let (dry, piped) = (run(false), run(true));
    // Pipes lie under whatever stands on them, and the bulldozer's
    // underground mode digs them up without touching the street.
    let mut c = City::new(Terrain::flat(20, 20), None, Footprints::builtin(), 3);
    c.fund = 1_000_000;
    c.use_rules(r.clone());
    c.research_all();
    c.apply_tool(Tool::Road, (2, 5), (15, 5)).unwrap();
    c.apply_tool(Tool::WaterPipe, (2, 5), (15, 5)).unwrap();
    assert!(c.layer.has_pipe(8, 5) && c.layer.code_at(8, 5) == Some(StructureCode::Road));
    assert!(c.apply_tool(Tool::WaterPipe, (2, 5), (15, 5)).is_err(), "already piped");
    c.apply_tool(Tool::Destroy, (8, 5), (8, 5)).unwrap();
    assert!(c.layer.has_pipe(8, 5), "the bulldozer leaves the pipe under a street");
    c.dig_up((6, 5), (9, 5)).unwrap();
    assert!(!c.layer.has_pipe(7, 5) && c.layer.code_at(7, 5) == Some(StructureCode::Road));
    // Metro tunnels too: under the street, dug up the same way.
    c.apply_tool(Tool::MetroLine, (2, 5), (15, 5)).unwrap();
    assert!(c.layer.has_tunnel(3, 5) && c.layer.has_pipe(3, 5));
    c.dig_up((3, 5), (3, 5)).unwrap();
    assert!(!c.layer.has_tunnel(3, 5) && !c.layer.has_pipe(3, 5) && c.layer.code_at(3, 5) == Some(StructureCode::Road));
    assert_eq!(dry, 0.0, "no pipe, no water");
    assert!(piped > 0.0, "the pipe carries the pump's water to the town");
}

#[test]
fn traffic_slows_road_trips() {
    let r = rules();
    let mut c = City::new(Terrain::flat(60, 60), None, Footprints::builtin(), 5);
    c.use_rules(r.clone());
    opencity_core::scenario::demo_town(&mut c);
    for _ in 0..600 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    let busiest = gb.congestion.iter().copied().fold(0.0, f32::max);
    assert!(busiest > 0.1, "a town loads its streets: {busiest}");
    assert!(c.layer.structures().any(|(_, s)| s.code == StructureCode::Road && s.traffic > 0), "roads show their traffic");
    // The same tick on gridlocked roads: fewer trips are short enough.
    let workers = r.resource("workers").unwrap();
    let delivered = |jam: f32| {
        let mut c = c.clone();
        c.glassbox.as_mut().unwrap().congestion.iter_mut().for_each(|x| *x = jam);
        c.simulate_round();
        c.glassbox.as_ref().unwrap().balances.delivered[workers]
    };
    let (free, jammed) = (delivered(0.0), delivered(2.0));
    assert!(jammed < free, "jams keep people from work: {jammed} vs {free}");
}

#[test]
fn ports_trade_with_the_rest_of_the_world() {
    // A lake along the west edge; shops but no factories, so goods can only
    // come from the world, through a seaport on the shore.
    let mut heights = vec![0i32; 41 * 41];
    for l in 0..=40 {
        for w in 0..=8 {
            heights[l * 41 + w] = -2;
        }
    }
    let mut c = City::new(Terrain::from_corner_heights(40, 40, &heights), None, Footprints::builtin(), 3);
    c.use_rules(rules());
    c.research_all();
    c.fund = 200_000;
    c.apply_tool(Tool::CoalPlant, (20, 2), (20, 2)).unwrap();
    c.apply_tool(Tool::Road, (22, 6), (22, 13)).unwrap();
    c.apply_tool(Tool::Road, (9, 13), (36, 13)).unwrap();
    c.apply_tool(Tool::Road, (9, 20), (36, 20)).unwrap();
    c.apply_tool(Tool::Road, (16, 13), (16, 20)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (14, 14), (36, 16)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (9, 17), (36, 19)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (9, 21), (36, 23)).unwrap();
    c.apply_tool(Tool::Seaport, (9, 9), (9, 9)).unwrap();
    assert_eq!(units(&c, StructureCode::Seaport), 1);
    assert!(c.apply_tool(Tool::Seaport, (24, 9), (24, 9)).is_err(), "seaports need water alongside");
    let mut imported = 0.0;
    for _ in 0..500 {
        c.simulate_round();
        if let Some(g) = c.glassbox.as_ref().and_then(|gb| gb.gates.iter().find(|g| g.is_world())) {
            imported += g.carried_in.get("goods").copied().unwrap_or(0.0);
        }
    }
    let gb = c.glassbox.as_ref().unwrap();
    let gate = gb.gates.iter().find(|g| g.is_world()).expect("a world gate at the seaport");
    assert_eq!(gate.owner, Some((9, 9)));
    assert!(gate.import.get("goods").is_some_and(|&v| v > 0.0));
    assert!(imported > 50.0, "goods came in from the world: {imported}");
    assert!(units(&c, StructureCode::Commercial) > 0);
}

/// Homes want jobs and shops for their people: a dormitory with neither
/// empties, while the same streets with workshops and shops fill.
#[test]
fn homes_need_jobs_and_shops() {
    let town = |mixed: bool| {
        let mut c = City::new(Terrain::flat(40, 24), None, Footprints::builtin(), 3);
        c.fund = 10_000_000;
        c.use_rules(rules());
        c.research_all();
        c.apply_tool(Tool::CoalPlant, (6, 3), (6, 3)).unwrap();
        c.apply_tool(Tool::Road, (4, 8), (35, 8)).unwrap();
        c.apply_tool(Tool::Road, (4, 12), (35, 12)).unwrap();
        c.apply_tool(Tool::Road, (4, 8), (4, 12)).unwrap();
        c.apply_tool(Tool::Road, (6, 6), (6, 8)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (5, 9), (16, 11)).unwrap();
        if mixed {
            c.apply_tool(Tool::ZoneCommercial, (17, 9), (24, 11)).unwrap();
            c.apply_tool(Tool::ZoneIndustrial, (25, 9), (33, 11)).unwrap();
        }
        for _ in 0..600 {
            c.simulate_round();
        }
        c
    };
    let (dormitory, mixed) = (town(false), town(true));
    let homes = |c: &City| units(c, StructureCode::Residential);
    // The plant's ten jobs keep a few homes; the rest find nothing.
    assert!(homes(&mixed) > 2 * homes(&dormitory).max(1), "mixed {} dormitory {}", homes(&mixed), homes(&dormitory));
    let r = rules();
    let gb = dormitory.glassbox.as_ref().unwrap();
    // People looking for work keep newcomers away.
    assert!(gb.demand[0] < r.zones[0].base_demand, "residential demand {}", gb.demand[0]);
    // No home thrives without shops: none grew past the first level.
    assert!(dormitory.layer.structures().filter(|(_, s)| s.code == StructureCode::Residential).all(|(_, s)| s.level <= 1));
}

/// Buildings do not level up into needs their networks cannot supply: a
/// town without waterworks stays at the levels that need no water.
#[test]
fn buildings_grow_only_into_what_is_supplied() {
    let r = rules();
    let water = r.resource("water").unwrap();
    let town = |waterworks: bool| {
        let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.apply_tool(Tool::NuclearPlant, (30, 0), (30, 0)).unwrap();
        c.apply_tool(Tool::Road, (32, 6), (32, 8)).unwrap();
        for l in [8, 12, 16, 20] {
            c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
        }
        for w in [1, 45] {
            c.apply_tool(Tool::Road, (w, 8), (w, 20)).unwrap();
        }
        c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (2, 17), (44, 19)).unwrap();
        if waterworks {
            c.apply_tool(Tool::PumpingStation, (10, 22), (10, 22)).unwrap();
            c.apply_tool(Tool::Road, (10, 21), (14, 21)).unwrap();
            c.apply_tool(Tool::Road, (14, 20), (14, 21)).unwrap();
            for l in [8, 12, 16, 20] {
                c.apply_tool(Tool::WaterPipe, (2, l), (44, l)).unwrap();
            }
            c.apply_tool(Tool::WaterPipe, (10, 8), (10, 22)).unwrap();
        }
        let mut unmet = 0.0;
        for _ in 0..900 {
            c.simulate_round();
            unmet += c.glassbox.as_ref().unwrap().balances.unmet[water];
        }
        (c, unmet)
    };
    let thirsty = |c: &City| c.layer.structures().filter(|(_, s)| s.unit.is_some_and(|u| r.units[u as usize].needs.contains_key("water"))).count();
    let ((dry, dry_unmet), (wet, _)) = (town(false), town(true));
    assert_eq!(thirsty(&dry), 0, "no building grew to need water where there is none");
    assert_eq!(dry_unmet, 0.0);
    assert!(thirsty(&wet) > 0, "with waterworks they do");
}

/// The new rule keys: steep taxes, stances that change needs, the cost of
/// running the city.
#[test]
fn taxes_bite_and_the_city_costs_money() {
    let r = rules();
    let tax = r.tax("property").unwrap();
    // A point or two is shrugged off; the top rate drives people out.
    assert!(tax.mood(tax.rate + 1.0) > -0.03);
    assert!(tax.mood(tax.range[1]) < -0.5, "{}", tax.mood(tax.range[1]));
    assert!(tax.mood(tax.rate - 3.0) > 0.0);
    // Walkable centres: fewer cars, and shops that need half the parking.
    let mut c = City::new(Terrain::flat(24, 24), None, Footprints::builtin(), 3);
    c.use_rules(r.clone());
    let car = r.resource("car").unwrap();
    let gb = c.glassbox.as_mut().unwrap();
    assert_eq!(gb.need_factors(&r)[car], 1.0);
    assert!(gb.set_stance("transport", "walkable_centres"));
    let f = gb.need_factors(&r);
    assert_eq!(f[car], 0.5);
    assert!(r.kinds(car).iter().all(|&k| f[k] == 0.5), "kinds follow their resource");
    // Administration: more per head as the city grows.
    let a = r.administration.as_ref().unwrap();
    assert!(a.cost_for(20_000.0) > 2.0 * 20.0 * a.cost_for(1_000.0) * 0.9);
    c.research_all();
    opencity_core::scenario::demo_town(&mut c);
    for _ in 0..200 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    assert!(c.population > 0 && gb.ledger.get("Upkeep: Administration").is_some_and(|v| *v < 0.0), "{:?}", gb.ledger);
}

/// Agent rules emit per unit carried: a busy route is louder than a quiet one.
#[test]
fn traffic_emissions_scale_with_what_is_carried() {
    let r = rules();
    let rule = r.agent_rules.iter().find(|a| a.name == "commuterTraffic").unwrap();
    // Per commuter: well under what a whole trip used to emit.
    assert!(rule.areas.iter().all(|a| a.amount < 0.2), "{:?}", rule.areas);
    let mut c = City::new(Terrain::flat(60, 60), None, Footprints::builtin(), 5);
    c.use_rules(r.clone());
    opencity_core::scenario::demo_town(&mut c);
    for _ in 0..600 {
        c.simulate_round();
    }
    let gb = c.glassbox.as_ref().unwrap();
    for id in ["AirQuality.pm10", "Noise.level"] {
        let li = r.layer(id).unwrap();
        let top = gb.layers[li].iter().cloned().fold(0.0, f32::max);
        assert!(top > 0.0 && top <= r.layers[li].max, "{id} peaks at {top}, scale {}", r.layers[li].max);
    }
}

#[test]
fn tides_keep_the_days_traffic_and_shifts_spread_it() {
    let r = rules();
    use opencity_core::rules::TideDef;
    // Over a day a tide moves as much as no tide at all.
    for res in r.resources.iter().filter(|x| x.tide.is_some()) {
        let t = res.tide.as_ref().unwrap();
        let day: f32 = (0..240).map(|k| t.flow(k as f32 / 10.0)).map(|(o, b)| o + b).sum::<f32>() / 240.0;
        assert!((day - 1.0).abs() < 0.02, "{}: {day}", res.id);
    }
    let workers = r.resources[r.resource("workers").unwrap()].tide.clone().unwrap();
    let (out8, back8) = workers.flow(8.0);
    let (out18, back18) = workers.flow(18.0);
    let (out3, back3) = workers.flow(3.0);
    assert!(out8 > 2.0 && back8 < 0.01 && back18 > 2.0 && out18 < 0.01 && out3 + back3 < 0.02, "{out8} {back8} {out18} {back18} {out3} {back3}");
    assert!((TideDef::density(&[23.0], 1.0, 0.5) - TideDef::density(&[23.0], 1.0, 21.5)).abs() < 1e-3, "the day wraps at midnight");
    // Hospitals, police and fire stations work round the clock, and one
    // shop or workshop in twenty.
    for id in ["hospital", "police_station", "fire_station"] {
        assert!(r.round_the_clock(r.unit(id).unwrap(), 7), "{id}");
    }
    assert!(!r.round_the_clock(r.unit("house_1").unwrap(), 7) && !r.round_the_clock(r.unit("school").unwrap(), 7));
    for id in ["shop_1", "factory_2"] {
        let n = (0..20_000).filter(|&k| r.round_the_clock(r.unit(id).unwrap(), k)).count();
        assert!((700..1300).contains(&n), "{id}: {n} of 20000");
    }
    // Their staff change at the shifts: some are on the road at 22, none at noon.
    let sh = r.shifts.clone().unwrap();
    assert!(sh.flow(22.0).0 > 1.0 && sh.flow(10.0).0 < 0.01);
}

#[test]
fn sensors_count_the_tide_of_traffic() {
    use opencity_core::city::MS_PER_DAY;
    let r = rules();
    let mut c = City::new(Terrain::flat(60, 60), None, Footprints::builtin(), 5);
    c.use_rules(r.clone());
    opencity_core::scenario::demo_town(&mut c);
    for _ in 0..240 {
        c.update(MS_PER_DAY);
    }
    // Sensors at eight crossings and on eight homes.
    let road = |c: &City, w: u32, l: u32| c.layer.structure_at(w, l).is_some_and(|s| s.code == StructureCode::Road);
    let crossings: Vec<(u32, u32)> = c
        .layer
        .structures()
        .filter(|(_, s)| s.code == StructureCode::Road)
        .map(|(p, _)| p)
        .filter(|&(w, l)| w > 0 && l > 0 && [(w - 1, l), (w + 1, l), (w, l - 1), (w, l + 1)].iter().filter(|t| road(&c, t.0, t.1)).count() >= 3)
        .collect();
    let homes: Vec<(u32, u32)> = c.layer.structures().filter(|(_, s)| s.code == StructureCode::Residential && s.unit.is_some()).map(|(p, _)| p).collect();
    assert!(crossings.len() >= 8 && homes.len() >= 8, "{} crossings, {} homes", crossings.len(), homes.len());
    let gb = c.glassbox.as_mut().unwrap();
    for (k, p) in crossings.iter().step_by(crossings.len() / 8).take(8).enumerate() {
        gb.add_sensor(Some(&format!("Crossing {k}")), *p).unwrap();
    }
    for (k, p) in homes.iter().step_by(homes.len() / 8).take(8).enumerate() {
        gb.add_sensor(Some(&format!("Home {k}")), *p).unwrap();
    }
    assert!(gb.add_sensor(Some("Home 0"), (1, 1)).is_err(), "names are unique");
    // Two days of the clock (a game month each).
    for _ in 0..60 {
        c.update(MS_PER_DAY);
    }
    let gb = c.glassbox.as_ref().unwrap();
    let hours = gb.series.column("City/Hour").unwrap();
    // Mean of a reading over the sensors and the ticks of some hours.
    let mean = |kind: &str, what: &str, from: f32, to: f32| -> f32 {
        let (mut sum, mut n) = (0.0, 0);
        for k in 0..8 {
            let col = gb.series.column(&format!("Sensor/{kind} {k}/{what}")).unwrap_or_else(|| panic!("no series for {kind} {k}/{what}"));
            for (h, v) in hours.iter().zip(col).filter(|(h, v)| **h >= from && **h < to && v.is_finite()) {
                let _ = h;
                sum += v;
                n += 1;
            }
        }
        sum / n.max(1) as f32
    };
    let (rush, noon, night) = (mean("Crossing", "Trips", 7.0, 9.0), mean("Crossing", "Trips", 11.0, 14.0), mean("Crossing", "Trips", 1.0, 4.0));
    // Shoppers and deliveries keep midday busy; the nights are quiet.
    assert!(rush > 1.0 && rush > noon * 1.1 && night < rush * 0.1, "rush {rush}, noon {noon}, night {night}");
    assert!(mean("Crossing", "Workers", 7.0, 9.0) > mean("Crossing", "Workers", 11.0, 14.0) * 5.0);
    // Homes empty in the morning and fill in the evening.
    let (out_am, in_am) = (mean("Home", "Leaving", 7.0, 9.0), mean("Home", "Arriving", 7.0, 9.0));
    let (out_pm, in_pm) = (mean("Home", "Leaving", 17.0, 19.0), mean("Home", "Arriving", 17.0, 19.0));
    assert!(out_am > in_am * 3.0 && in_pm > out_pm * 3.0 && out_am > 0.5, "morning {out_am} out {in_am} in, evening {out_pm} out {in_pm} in");
    // The maps are read at the sensor too, and it all comes out as CSV.
    assert!(gb.series.column("Sensor/Crossing 0/Noise").is_some());
    let csv = gb.sensor_csv("Crossing 0").unwrap();
    let head = csv.lines().next().unwrap();
    assert!(head.starts_with("tick,hour,Trips,Workers,Shoppers"), "{head}");
    assert!(csv.lines().count() > 60 && csv.lines().nth(1).unwrap().split(',').count() == head.split(',').count());
    assert!(gb.sensor_csv("Nowhere").is_none());
    // A saved city keeps its sensors.
    let saved = serde_json::to_string(&c).unwrap();
    let back: City = serde_json::from_str(&saved).unwrap();
    assert_eq!(back.glassbox.as_ref().unwrap().sensors.len(), 16);
    // Without tides the same crossings see the same traffic at any hour.
    c.tides = false;
    for _ in 0..60 {
        c.update(MS_PER_DAY);
    }
    let gb = c.glassbox.as_ref().unwrap();
    let col = gb.series.column("Sensor/Crossing 0/Trips").unwrap();
    let last: Vec<f32> = col.iter().rev().take(60).cloned().collect();
    let (lo, hi) = last.iter().fold((f32::MAX, 0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    assert!(hi > 0.0 && hi - lo <= hi * 0.5 + 1.0, "flat traffic swings from {lo} to {hi}");
    assert!(c.glassbox.as_mut().unwrap().remove_sensor("Crossing 0"));
}

#[test]
fn higher_schools_make_research_faster() {
    let r = rules();
    // Each waits for its research: the high school first, then the university.
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(r.clone());
    assert_eq!(c.tool_locked_by(Tool::HighSchool).as_deref(), Some("Secondary education"));
    assert_eq!(c.tool_locked_by(Tool::University).as_deref(), Some("Higher education"));
    assert!(c.tool_locked_by(Tool::School).is_none());
    let gb = c.glassbox.as_ref().unwrap();
    assert!(gb.can_research(&r, "secondary_education") && !gb.can_research(&r, "higher_education"));
    // The same town around a school, a high school and a university.
    let research = r.resource("research").unwrap();
    let town = |tool: Tool| {
        let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap();
        // East of the road at 13: the campus is 7 x 5.
        c.apply_tool(tool, (14, 2), (14, 2)).unwrap();
        for l in [8, 12, 16, 20] {
            c.apply_tool(Tool::Road, (2, l), (44, l)).unwrap();
        }
        for w in [1, 7, 13, 45] {
            c.apply_tool(Tool::Road, (w, if w == 7 || w == 13 { 2 } else { 8 }), (w, 20)).unwrap();
        }
        c.apply_tool(Tool::ZoneResidential, (2, 9), (44, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (2, 13), (44, 15)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (2, 17), (44, 19)).unwrap();
        let mut made = 0.0;
        for t in 0..2000 {
            c.simulate_round();
            if t >= 1500 {
                made += c.glassbox.as_ref().unwrap().balances.produced[research] / 500.0;
            }
        }
        made
    };
    let (school, high, university) = (town(Tool::School), town(Tool::HighSchool), town(Tool::University));
    assert!(school > 1.0 && high > school * 2.0 && university > high * 1.5, "research per tick: school {school}, high school {high}, university {university}");
    // More comes out of each idea, too.
    let per_idea = |id: &str| {
        let u = &r.units[r.unit(id).unwrap()];
        u.produce["research"] / u.needs["ideas"]
    };
    assert!(per_idea("school") < per_idea("high_school") && per_idea("high_school") < per_idea("university"));
    // Before the printing press, a studium outdoes an academy.
    let old = rules_named("pre-industrial");
    assert!(old.units[old.unit("studium").unwrap()].produce["research"] > 2.0 * old.units[old.unit("academy").unwrap()].produce["research"]);
    assert!(!old.allows("high_school") && old.allows("university"));
}

#[test]
fn empty_lots_pass_power_and_coverage() {
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 24), None, Footprints::builtin(), 3);
    c.fund = 10_000_000;
    c.use_rules(r.clone());
    c.research_all();
    // The plant stands apart; only a strip of zoned land, too far from any
    // street to be built on, joins it to the town.
    c.apply_tool(Tool::CoalPlant, (2, 1), (2, 1)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (7, 2), (20, 2)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (20, 3), (20, 5)).unwrap();
    c.apply_tool(Tool::Road, (15, 10), (44, 10)).unwrap();
    // A block four plots deep: the back row is out of a street's reach.
    c.apply_tool(Tool::ZoneResidential, (15, 6), (40, 9)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (15, 11), (22, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (23, 11), (30, 11)).unwrap();
    c.apply_tool(Tool::FireDept, (33, 11), (33, 11)).unwrap();
    for _ in 0..300 {
        c.simulate_round();
    }
    assert!(c.layer.structure_at(12, 2).is_some_and(|s| s.unit.is_none()), "the strip stays empty");
    let gb = c.glassbox.as_ref().unwrap();
    let power = r.resource("power").unwrap();
    assert!(gb.balances.delivered[power] > 5.0, "power crosses the empty strip: {}", gb.balances.delivered[power]);
    assert!(units(&c, StructureCode::Residential) > 5);
    // Fire cover reaches the back row through the plots in front, built on
    // or not, and stops at open land as far from the street.
    let fire = r.layer("fire_safety").unwrap();
    let at = |w: u32, l: u32| gb.layers[fire][(l * 48 + w) as usize];
    assert!(c.layer.structure_at(30, 6).is_some_and(|s| s.unit.is_none()));
    assert!(at(30, 6) > 0.5 && at(30, 7) > at(30, 6) && at(30, 9) > at(30, 7), "{} {} {}", at(30, 6), at(30, 7), at(30, 9));
    assert!(at(40, 14) < 0.01, "open land four tiles off the street: {}", at(40, 14));
}

#[test]
fn saves_survive_rules_that_gain_units() {
    let r = rules();
    // Units added since 0.2.53 stand at the end, so older saves (which
    // number units by their place in the rules) still mean what they meant.
    let ids: Vec<&str> = r.units.iter().map(|u| u.id.as_str()).collect();
    let park = ids.iter().position(|i| *i == "park").unwrap();
    assert_eq!(&ids[park..park + 4], ["park", "high_school", "university", "museum"], "new units follow the old ones");
    // The kinds of business, rewards and deals of 0.2.91 come after the tent.
    let new = 20;
    let end = ids.len() - new;
    assert_eq!(&ids[end - 12..end - 10], ["old_power_station", "capped_landfill"], "relics, in 0.2.77");
    assert_eq!(&ids[end - 10..end - 7], ["mayors_office", "city_hall", "neighbourhood_office"], "government, in 0.2.78");
    assert_eq!(ids[end - 2], "citizens_committee", "what follows a fallen government, in 0.2.79");
    assert_eq!(ids[end - 1], "tent", "the city builder's start came next");
    assert_eq!(&ids[end..end + 3], ["market_garden", "dairy_farm", "arable_farm"], "farms, in 0.2.91");
    assert_eq!(ids[ids.len() - 1], "data_centre", "the business deals of 0.2.91 came last");
    assert_eq!(ids.len(), park + 30 + new, "a unit added to the shipped rules goes at the end, and this test learns its name");
    let old = rules_named("pre-industrial");
    let old_ids: Vec<&str> = old.units.iter().map(|u| u.id.as_str()).collect();
    let end = old_ids.len() - 18;
    assert_eq!(&old_ids[end - 13..end - 7], ["studium", "arena", "theatre", "magistrate", "town_hall", "ward_house"]);
    assert_eq!(old_ids[end - 1], "tent");
    assert_eq!(old_ids[end], "smithy", "the crafts of 0.2.91 follow it");
    assert_eq!(old_ids[old_ids.len() - 1], "gaol");
    // From now on a save names its units, and is renumbered on loading
    // under rules that list them otherwise.
    let mut c = City::new(Terrain::flat(40, 24), None, Footprints::builtin(), 3);
    c.fund = 10_000_000;
    c.use_rules(r.clone());
    c.research_all();
    c.apply_tool(Tool::CoalPlant, (6, 3), (6, 3)).unwrap();
    c.apply_tool(Tool::Road, (4, 8), (35, 8)).unwrap();
    c.apply_tool(Tool::Dump, (20, 4), (20, 4)).unwrap();
    c.apply_tool(Tool::School, (26, 4), (26, 4)).unwrap();
    let unit_at = |c: &City, rules: &Ruleset, w: u32, l: u32| rules.units[c.layer.structure_at(w, l).unwrap().unit.unwrap() as usize].id.clone();
    assert_eq!(unit_at(&c, &r, 20, 4), "dump");
    let saved = serde_json::to_string(&c).unwrap();
    // The same rules with a unit put in front and one taken out.
    let mut changed = (*r).clone();
    let mut extra = changed.units[changed.unit("park").unwrap()].clone();
    extra.id = "folly".into();
    changed.units.insert(0, extra);
    changed.units.retain(|u| u.id != "school");
    changed.services.remove("school");
    let changed = Arc::new(changed);
    let mut back: City = serde_json::from_str(&saved).unwrap();
    back.use_rules(changed.clone());
    assert_eq!(unit_at(&back, &changed, 20, 4), "dump");
    assert_eq!(unit_at(&back, &changed, 6, 3), "coal_plant");
    assert!(back.layer.structure_at(26, 4).unwrap().unit.is_none(), "a unit the rules dropped");
    back.simulate_round();
    // Unchanged rules: nothing to renumber.
    let mut same: City = serde_json::from_str(&saved).unwrap();
    same.use_rules(r.clone());
    assert_eq!(unit_at(&same, &r, 26, 4), "school");
}

#[test]
fn a_badly_run_city_votes_its_mayor_out() {
    use opencity_core::city::MS_PER_DAY;
    let r = rules();
    let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 11);
    c.use_rules(r.clone());
    c.fund = 5_000_000;
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    assert_eq!(c.mayor.approval, 0.6, "a new mayor's welcome");
    c.apply_tool(Tool::CoalPlant, (40, 2), (40, 2)).unwrap();
    for l in [8, 12, 16, 20, 24, 28, 32] {
        c.apply_tool(Tool::Road, (2, l), (60, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (45, 2), (45, 32)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 9), (60, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (60, 15)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 17), (60, 19)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 21), (60, 23)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 25), (60, 27)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 29), (60, 31)).unwrap();
    let years = |c: &mut City, n: u32| {
        for _ in 0..n * 360 {
            c.update(MS_PER_DAY);
        }
    };
    years(&mut c, 2);
    eprintln!("well run: pop {} approval {:.2} {:?}", c.population, c.mayor.approval, c.approval_factors());
    assert!(c.population >= 500, "a city big enough to vote: {}", c.population);
    assert!(c.mayor.approval > 0.4 && !c.ousted(), "a city that works, even with no services, keeps its mayor: {}", c.mayor.approval);
    assert_eq!(c.goal_value("approval") as f32, c.mayor.approval * 100.0);
    // The power plant goes, and taxes go up as far as they can.
    let plant = c.layer.structures().find(|(_, s)| s.code == StructureCode::CoalPlant).map(|(p, _)| p).unwrap();
    c.apply_tool(Tool::Destroy, plant, plant).unwrap();
    for t in &r.taxes {
        c.glassbox.as_mut().unwrap().set_tax_rate(&t.id, 100.0);
    }
    let before = c.date;
    for _ in 0..8 {
        if !c.ousted() {
            for _ in 0..180 {
                c.update(MS_PER_DAY);
            }
            eprintln!("{} pop {} approval {:.2} low {} {:?}", c.date, c.population, c.mayor.approval, c.mayor.low_months, c.approval_factors());
        }
    }
    eprintln!("badly run: pop {} approval {:.2} {:?} out {:?}", c.population, c.mayor.approval, c.approval_factors(), c.mayor.ousted);
    let out = c.mayor.ousted.expect("voted out");
    assert!(c.mayor.approval < 0.3);
    assert!(out.year > before.year, "after a year of warnings at least: {out:?}");
    assert_eq!(c.date, out, "the city stands still");
    assert_eq!(c.apply_tool(Tool::Road, (2, 40), (9, 40)), Err(opencity_core::ToolError::VotedOut));
    // Mayor for life: the days pass again, and nobody votes.
    c.stay_in_office(true);
    years(&mut c, 1);
    assert!(c.date.year > out.year && !c.ousted() && !c.mayor.elections);
}

#[test]
fn the_jobless_turn_to_crime_and_the_homeless_wait_for_room() {
    let r = rules();
    // Two towns of homes with hardly a job; one has a police station.
    let town = |police: bool| {
        let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 11);
        c.use_rules(r.clone());
        c.fund = 1_000_000;
        c.research_all();
        c.glassbox.as_mut().unwrap().disasters_off = true;
        c.apply_tool(Tool::CoalPlant, (40, 2), (40, 2)).unwrap();
        for l in [8, 12, 16, 20] {
            c.apply_tool(Tool::Road, (2, l), (60, l)).unwrap();
        }
        c.apply_tool(Tool::Road, (45, 2), (45, 20)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (2, 9), (60, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (2, 13), (60, 15)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (2, 17), (60, 19)).unwrap();
        if police {
            c.apply_tool(Tool::PoliceDept, (20, 5), (20, 5)).unwrap();
        }
        for _ in 0..300 {
            c.simulate_round();
        }
        c
    };
    let crime = r.layer("crime").unwrap();
    let worst = |c: &City| c.glassbox.as_ref().unwrap().layers[crime].iter().cloned().fold(0.0, f32::max);
    let mut c = town(false);
    let gb = c.glassbox.as_ref().unwrap();
    eprintln!("working town: jobless {:.3} crime {:.2} homeless {:.1} pop {}", gb.jobless, worst(&c), gb.homeless, c.population);
    assert!(gb.jobless < 0.1 && worst(&c) < 3.0, "a town with work is quiet: {} {}", gb.jobless, worst(&c));
    // The works and the shops close: nobody has a job.
    let mut p = town(true);
    for c in [&mut c, &mut p] {
        c.apply_tool(Tool::Destroy, (2, 13), (60, 15)).unwrap();
        c.apply_tool(Tool::Destroy, (2, 17), (60, 19)).unwrap();
    }
    // Crime among the homes near where the station stands (or would).
    let near = |c: &City| (9..12).flat_map(|l| (12..30).map(move |w| l * 64 + w)).map(|i| c.glassbox.as_ref().unwrap().layers[crime][i]).sum::<f32>() / 54.0;
    let (mut peak, mut free, mut policed) = (0.0f32, 0.0f32, 0.0f32);
    for _ in 0..40 {
        c.simulate_round();
        p.simulate_round();
        peak = peak.max(worst(&c));
        free = free.max(near(&c));
        policed = policed.max(near(&p));
    }
    let gb = c.glassbox.as_ref().unwrap();
    eprintln!("no jobs: jobless {:.3} crime peak {peak:.2}, near {free:.2}, with police {policed:.2}", gb.jobless);
    assert!(gb.jobless > 0.3, "most are out of work: {}", gb.jobless);
    assert!(peak > 6.0, "crime where the jobless live: {peak}");
    assert!(policed < free * 0.8, "less of it with the police around: {policed} against {free}");
    // Homes pulled down leave their people on the street.
    let mut c = town(false);
    let before = c.population as f32;
    c.apply_tool(Tool::Destroy, (2, 9), (30, 11)).unwrap();
    c.simulate_round();
    let out = c.glassbox.as_ref().unwrap().homeless;
    eprintln!("homeless {out:.1} of {before}");
    assert!(out > before * 0.2 && out < before, "the people of the homes that went: {out} of {before}");
    for _ in 0..250 {
        c.simulate_round();
    }
    let later = c.glassbox.as_ref().unwrap().homeless;
    eprintln!("later {later:.1}");
    assert!(later < out * 0.6, "they find room or leave: {later} of {out}");
}

#[test]
fn residents_complain_and_the_news_is_kept() {
    let r = rules();
    let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 11);
    c.use_rules(r.clone());
    c.fund = 1_000_000;
    c.research_all();
    c.glassbox.as_mut().unwrap().disasters_off = true;
    assert!(c.complaints().is_empty() && c.news.is_empty(), "nobody lives here yet");
    c.apply_tool(Tool::CoalPlant, (40, 2), (40, 2)).unwrap();
    for l in [8, 12, 16, 20] {
        c.apply_tool(Tool::Road, (2, l), (60, l)).unwrap();
    }
    c.apply_tool(Tool::Road, (45, 2), (45, 20)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (2, 9), (60, 11)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (2, 13), (60, 15)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (2, 17), (60, 19)).unwrap();
    for _ in 0..300 {
        c.simulate_round();
    }
    let of = |c: &City, name: &str| c.complaints().into_iter().find(|x| x.name == name).unwrap();
    let fire = of(&c, "No fire station near");
    assert!(fire.share > 0.99 && fire.at.is_some(), "no fire station anywhere: {fire:?}");
    assert_eq!(fire.points, 6.0);
    let before = c.approval_target();
    assert!(c.approval_factors().iter().any(|(what, p)| what.starts_with("No fire station near") && *p == -6.0));
    assert!(c.advice().iter().any(|a| a.text.starts_with("No fire station near") && a.at == fire.at));
    // A fire station on the homes' street: those it reaches stop complaining.
    c.apply_tool(Tool::FireDept, (20, 5), (20, 5)).unwrap();
    for _ in 0..30 {
        c.simulate_round();
    }
    let fire = of(&c, "No fire station near");
    assert!(fire.share < 0.85, "the station covers part of town: {}", fire.share);
    assert!(c.approval_target() > before, "and the mayor is liked better for it");
    // What happens is kept as news, once.
    let e = c.strike("fire").expect("a fire");
    assert_eq!(c.news.len(), 1);
    assert!(c.news[0].text.starts_with(&e.name), "{:?}", c.news);
    c.update(opencity_core::city::MS_PER_DAY);
    assert_eq!(c.news.iter().filter(|n| n.text.starts_with(&e.name)).count(), 1, "{:?}", c.news);
}

#[test]
fn terms_of_office_end_in_an_election_decided_by_approval_and_promises() {
    use opencity_core::city::MS_PER_DAY;
    let mut c = City::new(Terrain::flat(32, 32), None, Footprints::builtin(), 3);
    c.use_rules(rules());
    c.glassbox.as_mut().unwrap().disasters_off = true;
    assert!(c.years_to_election().is_none() && c.promise(c.promise_offers().remove(0)).is_err(), "terms are opt-in");
    c.set_terms(true);
    assert_eq!(c.years_to_election(), Some(4));
    // Two promises at most, in the first year: one easy to keep, one not.
    let offers = c.promise_offers();
    let people = offers.iter().find(|g| g.metric == "population").unwrap().clone();
    let money = offers.iter().find(|g| g.metric == "fund").unwrap().clone();
    c.promise(people).unwrap();
    assert!(c.promise_offers().iter().all(|g| g.metric != "population"), "not offered twice");
    c.promise(money.clone()).unwrap();
    assert!(c.promise(money).is_err(), "two at most");
    // An empty town: 60% approval, both promises broken.
    assert_eq!(c.vote_forecast().round(), 40.0);
    c.fund = 1_000_000;
    assert_eq!(c.vote_forecast().round(), 56.0, "the treasury promise is kept");
    let years = |c: &mut City, n: u32| {
        for _ in 0..n * 360 {
            c.update(MS_PER_DAY);
        }
    };
    years(&mut c, 4);
    assert!(!c.ousted() && c.mayor.terms_won == 1 && c.mayor.last_vote.is_some_and(|v| v.round() == 56.0), "{:?}", c.mayor);
    assert!(c.mayor.promises.is_empty() && c.years_to_election() == Some(4) && c.can_promise());
    assert!(c.news.iter().any(|n| n.text.starts_with("Election won with 56%")), "{:?}", c.news);
    // The next term: a promise broken and a term served cost the election.
    let people = c.promise_offers().into_iter().find(|g| g.metric == "population").unwrap();
    c.promise(people).unwrap();
    c.mayor.approval = 0.6;
    assert_eq!(c.vote_forecast().round(), 47.0);
    years(&mut c, 5);
    let out = c.mayor.ousted.expect("the election is lost");
    assert!(c.mayor.by_election && out.year == 8 && out.month == 1 && out.day == 1, "{out:?}");
    // Back for a new term, or without terms at all.
    c.stay_in_office(false);
    assert!(!c.ousted() && c.years_to_election() == Some(4) && c.mayor.terms_won == 0);
    c.set_terms(false);
    assert!(c.years_to_election().is_none());
}

#[test]
fn ordinances_change_what_buildings_leave_on_the_map() {
    let r = rules();
    for (policy, stance) in [
        ("policing", "curfew"),
        ("industry", "clean_air_act"),
        ("road_pricing", "congestion_charge"),
        ("rubbish", "recycling"),
        ("public_health", "vaccination"),
    ] {
        assert!(r.policy(policy).is_some_and(|p| p.stances.iter().any(|s| s.id == stance)), "{policy}/{stance}");
    }
    let town = |stance: Option<&str>| {
        let mut c = City::new(Terrain::flat(64, 48), None, Footprints::builtin(), 11);
        c.use_rules(r.clone());
        c.fund = 1_000_000;
        c.research_all();
        c.glassbox.as_mut().unwrap().disasters_off = true;
        if let Some(s) = stance {
            assert!(c.glassbox.as_mut().unwrap().set_stance("industry", s));
        }
        c.apply_tool(Tool::CoalPlant, (40, 2), (40, 2)).unwrap();
        for l in [8, 12, 16, 20] {
            c.apply_tool(Tool::Road, (2, l), (60, l)).unwrap();
        }
        c.apply_tool(Tool::Road, (45, 2), (45, 20)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (2, 9), (60, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (2, 13), (60, 15)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (2, 17), (60, 19)).unwrap();
        for _ in 0..200 {
            c.simulate_round();
        }
        // Smoke at the power plant, which stands whatever grows around it.
        c.glassbox.as_ref().unwrap().layer_value(r.layer("pollution").unwrap(), 41, 3, 64)
    };
    let (usual, clean, free) = (town(None), town(Some("clean_air_act")), town(Some("free_enterprise")));
    assert!(usual > 5.0, "the plant smokes: {usual}");
    assert!(clean < usual * 0.8 && free > usual * 1.2, "less under the clean air act, more in a free enterprise zone: {clean} {usual} {free}");
}

#[test]
fn the_tutorial_goes_step_by_step() {
    use opencity_core::goals::{GoalStatus, Scenario};
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenarios/tutorial.toml")).unwrap();
    let s: Scenario = toml::from_str(&text).unwrap();
    assert!(s.ordered && s.goals.len() == 11 && s.goals.iter().all(|g| !g.hint.is_empty()));
    let mut c = City::new(Terrain::flat(64, 64), None, Footprints::builtin(), 11);
    c.use_rules(rules());
    c.fund = 60_000;
    c.glassbox.as_mut().unwrap().disasters_off = true;
    c.set_goals(&s);
    let day = |c: &mut City| c.update(opencity_core::city::MS_PER_DAY);
    let done = |c: &City| c.goals.as_ref().unwrap().reached.iter().filter(|r| **r).count();
    // Steps done out of order wait for their turn.
    c.apply_tool(Tool::Road, (8, 10), (40, 10)).unwrap();
    day(&mut c);
    assert_eq!(done(&c), 0, "the street is the second step");
    c.apply_tool(Tool::CoalPlant, (2, 7), (2, 7)).unwrap();
    day(&mut c);
    assert_eq!(done(&c), 1);
    assert!(c.news.back().is_some_and(|n| n.text == "Done: Build a power plant. Next: Lay a street."), "{:?}", c.news);
    day(&mut c);
    assert_eq!(done(&c), 2, "a step a day");
    c.apply_tool(Tool::Road, (2, 10), (8, 10)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (20, 11), (40, 12)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (9, 8), (22, 9)).unwrap();
    c.apply_tool(Tool::ZoneCommercial, (8, 11), (18, 12)).unwrap();
    for _ in 0..4 {
        day(&mut c);
    }
    assert!(done(&c) >= 5, "the three zones: {}", done(&c));
    // More of what is in demand, and the town grows through the next two.
    c.apply_tool(Tool::Road, (40, 10), (60, 10)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (41, 11), (60, 12)).unwrap();
    c.apply_tool(Tool::ZoneResidential, (30, 8), (60, 9)).unwrap();
    c.apply_tool(Tool::ZoneIndustrial, (23, 8), (29, 9)).unwrap();
    for _ in 0..720 {
        day(&mut c);
    }
    eprintln!("after two years: {} steps, {} people, {} buildings", done(&c), c.population, c.goal_value("buildings"));
    assert!(done(&c) >= 7, "it grows past 120 people: {} steps, {} people", done(&c), c.population);
    assert_eq!(c.goals.as_ref().unwrap().status, GoalStatus::Playing);
}

#[test]
fn fields_and_mines_make_more_on_the_right_land() {
    use opencity_core::glassbox::ground_layer;
    use opencity_core::rules::Ground;
    // A plain with a lake in one corner and a hill in the other.
    let (w, l) = (32u32, 32u32);
    let mut heights = vec![1i32; ((w + 1) * (l + 1)) as usize];
    for y in 0..=l {
        for x in 0..=w {
            let i = (y * (w + 1) + x) as usize;
            if x < 6 && y < 6 {
                heights[i] = -2;
            }
            if x > 24 && y > 24 {
                heights[i] = 1 + (x - 24).min(y - 24) as i32;
            }
        }
    }
    let t = Terrain::from_corner_heights(w, l, &heights);
    let at = |v: &[f32], x: u32, y: u32| v[(y * w + x) as usize];
    let fertile = ground_layer(Ground::Fertile, &t);
    assert_eq!(at(&fertile, 2, 2), 0.0, "water");
    assert!(
        at(&fertile, 7, 3) > at(&fertile, 11, 3) && at(&fertile, 11, 3) > at(&fertile, 16, 16),
        "best by the shore: {} {} {}",
        at(&fertile, 7, 3),
        at(&fertile, 11, 3),
        at(&fertile, 16, 16)
    );
    assert_eq!(at(&fertile, 16, 16), 3.0, "plain land far from water");
    let ore = ground_layer(Ground::Ore, &t);
    assert_eq!(at(&ore, 16, 16), 0.0, "none in the plain");
    assert!(at(&ore, 30, 30) > at(&ore, 27, 27) && at(&ore, 27, 27) > 0.0, "more the higher: {} {}", at(&ore, 27, 27), at(&ore, 30, 30));
    // The shipped fields and mines read them.
    let r = rules_named("pre-industrial");
    let (field, mine) = (&r.units[r.unit("grain_field").unwrap()], &r.units[r.unit("mine").unwrap()]);
    let (f, m) = (field.yields.as_ref().unwrap(), mine.yields.as_ref().unwrap());
    assert_eq!((f.layer.as_str(), m.layer.as_str()), ("fertility", "ore"));
    assert!((f.factor(3.0) - 1.0).abs() < 0.01, "plain land gives what the rules write: {}", f.factor(3.0));
    assert_eq!((f.factor(0.0), f.factor(9.0), f.factor(10.0)), (0.75, 1.5, 1.5));
    // In a city the layers are filled from its land, and the field makes by it.
    let mut c = City::new(t, None, Footprints::builtin(), 3);
    c.use_rules(r.clone());
    c.simulate_round();
    let gb = c.glassbox.as_ref().unwrap();
    let (near, far) = (gb.yield_at(&r, field, 7, 3, w).unwrap().0, gb.yield_at(&r, field, 16, 16, w).unwrap().0);
    assert!(near > 1.3 && (far - 1.0).abs() < 0.01, "{near} {far}");
    assert_eq!(gb.yield_at(&r, mine, 16, 16, w).unwrap().0, 0.75);
}

#[test]
fn tourists_go_on_to_the_town_next_door() {
    use opencity_core::region::Region;
    let r = rules();
    let tourists = r.resource("tourists").unwrap();
    let town = |edge_west: bool| {
        let mut c = City::new(Terrain::flat(40, 28), None, Footprints::builtin(), 9);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        c.glassbox.as_mut().unwrap().disasters_off = true;
        c.apply_tool(Tool::Road, (4, 8), (35, 8)).unwrap();
        c.apply_tool(Tool::Road, (4, 12), (35, 12)).unwrap();
        c.apply_tool(Tool::Road, (4, 8), (4, 12)).unwrap();
        c.apply_tool(Tool::Road, (4, 16), (35, 16)).unwrap();
        c.apply_tool(Tool::Road, (35, 8), (35, 16)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (5, 9), (20, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (21, 9), (33, 9)).unwrap();
        c.apply_tool(Tool::ZoneCommercial, (21, 11), (33, 11)).unwrap();
        c.apply_tool(Tool::CoalPlant, (6, 3), (6, 3)).unwrap();
        if edge_west {
            c.apply_tool(Tool::Road, (0, 10), (4, 10)).unwrap();
        } else {
            c.apply_tool(Tool::Road, (35, 10), (39, 10)).unwrap();
        }
        c
    };
    // West: a railway station, and nothing for its visitors to see.
    let mut west = town(false);
    west.apply_tool(Tool::Station, (10, 17), (10, 17)).unwrap();
    for _ in 0..300 {
        west.simulate_round();
    }
    let mut region = Region::new("Test", [2, 1], 40, 1, Some("glassbox".into()));
    region.summarize([0, 0], "Westville", "west.ocsave.json", &west);
    assert!(region.cities[0].surplus.get("tourists").is_some_and(|v| *v > 1.0), "visitors nobody takes in: {:?}", region.cities[0].surplus);
    // East: an observation tower and no way in but the road from the west.
    let run = |trade: bool| {
        let mut east = town(true);
        east.apply_tool(Tool::ObservationTower, (10, 17), (10, 17)).unwrap();
        let mut came = 0.0;
        for t in 0..300 {
            if trade && t % 30 == 29 {
                let deals = region.trade([1, 0], &east);
                east.apply_trade(&deals);
            }
            east.simulate_round();
            came += east.glassbox.as_ref().unwrap().balances.imported[tourists];
        }
        let mood = east.glassbox.as_ref().unwrap().unit_state(10, 17, 40).unwrap().satisfaction;
        (came, mood)
    };
    let (none, lonely) = run(false);
    let (came, visited) = run(true);
    eprintln!("tourists over the border: {came}, tower {lonely} -> {visited}");
    assert_eq!(none, 0.0);
    assert!(came > 0.0, "visitors drive on from the neighbour's station");
    assert!(visited > lonely + 0.1, "and the tower has its visitors: {visited} from {lonely}");
}

#[test]
fn rules_set_when_a_town_turns_on_its_mayor() {
    let mut c = City::new(Terrain::flat(16, 16), None, Footprints::builtin(), 1);
    let usual = c.vote_rules();
    assert_eq!((usual.oust_below, usual.oust_months, usual.voters, usual.term_years), (0.30, 12, 500, 4), "classic rules");
    c.use_rules(rules());
    assert_eq!(c.vote_rules(), usual, "the modern rules keep them");
    c.set_terms(true);
    assert_eq!(c.years_to_election(), Some(4));
    let mut old = City::new(Terrain::flat(16, 16), None, Footprints::builtin(), 1);
    old.use_rules(rules_named("pre-industrial"));
    let v = old.vote_rules();
    assert_eq!((v.oust_below, v.oust_months, v.voters, v.term_years), (0.25, 24, 200, 5));
    old.set_terms(true);
    assert_eq!(old.years_to_election(), Some(5));
    old.mayor.low_months = 4;
    assert_eq!(old.months_to_vote(), Some(20));
}

/// Research can retire buildings: no more are built, and a year later the
/// ones standing close and stay as relics that pay something when pulled down.
#[test]
fn research_makes_buildings_obsolete() {
    use opencity_core::glassbox::OBSOLETE_GRACE;
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(r.clone());
    c.fund = 100_000;
    c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
    c.apply_tool(Tool::Dump, (4, 11), (4, 11)).unwrap();
    c.apply_tool(Tool::CoalPlant, (12, 11), (12, 11)).unwrap();
    let unit_at = |c: &City, w, l| c.layer.structure_at(w, l).and_then(|s| s.unit).map(|u| r.units[u as usize].id.clone());
    assert_eq!(unit_at(&c, 4, 11).as_deref(), Some("dump"));
    {
        let gb = c.glassbox.as_mut().unwrap();
        gb.researched.insert("computing".into());
        gb.pools[r.resource("research").unwrap()] = 10_000.0;
        assert!(gb.set_research(Some("circular_economy")));
    }
    c.simulate_round();
    let gb = c.glassbox.as_ref().unwrap();
    assert!(gb.researched.contains("circular_economy"));
    assert_eq!(gb.obsolete_by(&r, "dump").map(|t| t.id.as_str()), Some("circular_economy"));
    assert!(gb.closes_in("dump").is_some_and(|t| t > OBSOLETE_GRACE - 5) && gb.closes_in("coal_plant").is_none());
    assert!(c.messages.iter().any(|m| m.contains("Landfill is obsolete")), "{:?}", c.messages);
    // No more landfills, but the one standing works for a year.
    assert!(matches!(c.apply_tool(Tool::Dump, (8, 11), (8, 11)), Err(opencity_core::city::ToolError::Obsolete(_))));
    assert_eq!(c.tool_obsolete(Tool::Dump).as_deref(), Some("Circular economy"));
    assert_eq!(unit_at(&c, 4, 11).as_deref(), Some("dump"));
    for _ in 0..OBSOLETE_GRACE + 2 {
        c.simulate_round();
    }
    assert_eq!(unit_at(&c, 4, 11).as_deref(), Some("capped_landfill"));
    assert_eq!(unit_at(&c, 12, 11).as_deref(), Some("coal_plant"), "fusion retires coal, not this");
    assert!(c.messages.iter().any(|m| m.contains("landfill has closed")), "{:?}", c.messages);
    // A relic pays its salvage when it goes.
    let gb = c.glassbox.as_mut().unwrap();
    gb.obsolete.insert("coal_plant".into(), gb.tick);
    c.simulate_round();
    assert_eq!(unit_at(&c, 12, 11).as_deref(), Some("old_power_station"));
    let before = c.fund;
    let cost = c.apply_tool(Tool::Destroy, (12, 11), (12, 11)).unwrap().cost as i64;
    assert_eq!(c.fund, before - cost + 1500);
    assert!(c.layer.structure_at(12, 11).is_none());
    // Saved and loaded, the countdown is kept.
    let mut buf = Vec::new();
    opencity_core::save::save(&c, &mut buf).unwrap();
    let d = opencity_core::save::load(std::io::Cursor::new(buf), Footprints::builtin()).unwrap();
    assert!(d.glassbox.unwrap().obsolete.contains_key("dump"));
}

/// The city's own offices: one mayor's office and one city hall, any number
/// of neighbourhood offices; they earn approval and cut the administration bill.
#[test]
fn government_offices_help_run_the_city() {
    let r = rules();
    let town = || {
        let mut c = City::new(Terrain::flat(72, 64), None, Footprints::builtin(), 3);
        c.use_rules(r.clone());
        opencity_core::scenario::demo_town(&mut c);
        c.fund = 200_000;
        c
    };
    // A free spot whose street side (+l) is a street.
    let place = |c: &mut City, tool: Tool| -> (u32, u32) {
        for l in 2..60 {
            for w in 2..68 {
                let (sw, sl) = c.footprints().size(tool.structure().unwrap().base_graphic());
                let street = (w..w + sw).all(|x| c.layer.structure_at(x, l + sl).is_some_and(|s| s.code == StructureCode::Road && s.road == RoadKind::Street));
                if street && c.apply_tool(tool, (w, l), (w, l)).is_ok() {
                    return (w, l);
                }
            }
        }
        panic!("no room for {tool:?}");
    };
    let (mut plain, mut run) = (town(), town());
    place(&mut run, Tool::CityHall);
    place(&mut run, Tool::MayorsOffice);
    place(&mut run, Tool::NeighbourhoodOffice);
    place(&mut run, Tool::NeighbourhoodOffice);
    assert_eq!(run.tool_at_limit(Tool::CityHall).as_deref(), Some("City hall"));
    assert_eq!(run.tool_at_limit(Tool::NeighbourhoodOffice), None);
    assert!(matches!(run.apply_tool(Tool::MayorsOffice, (2, 2), (2, 2)), Err(opencity_core::city::ToolError::Limit(_))));
    for _ in 0..400 {
        plain.simulate_round();
        run.simulate_round();
    }
    let points = |c: &City, name: &str| c.approval_factors().iter().find(|(n, _)| n == name).map_or(0.0, |(_, p)| *p);
    assert!(points(&run, "Mayor's office") > 1.5, "{:?}", run.approval_factors());
    assert!(points(&run, "Neighbourhood office") > 0.4, "{:?}", run.approval_factors());
    assert_eq!(points(&plain, "Mayor's office"), 0.0);
    // The bill for running the city, a head.
    let bill = |c: &City| -c.glassbox.as_ref().unwrap().ledger.get("Upkeep: Administration").copied().unwrap_or(0.0) / c.population.max(1) as f64;
    assert!(bill(&plain) > 0.0 && bill(&run) < bill(&plain) * 0.85, "{} vs {}", bill(&run), bill(&plain));
}

/// Events of the rules: a question with choices, an answer taken by
/// default, and an event from outside that closes the city's offices and
/// puts others in their place.
#[test]
fn events_ask_and_change_what_is_built() {
    use opencity_core::city::MS_PER_DAY;
    let r = rules();
    let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 7);
    c.use_rules(r.clone());
    c.fund = 100_000;
    c.affairs.on = false;
    assert!(c.trigger_event("no_such_event").is_err());
    c.trigger_event("festival").unwrap();
    let q = c.question().unwrap();
    assert_eq!((q.options.len(), q.months_left), (3, 3));
    // Sums are for a thousand residents; a small town counts as 500.
    assert_eq!(q.options[0].does, "-$900 · approval +5");
    let before = c.fund;
    assert!(c.decide(0).unwrap().contains("fireworks"));
    assert_eq!((c.fund, c.affairs.mood), (before - 900, 5.0));
    assert!(c.question().is_none() && c.decide(0).is_err());
    assert!(c.approval_factors().iter().any(|(n, p)| n == "Recent decisions" && *p == 5.0));
    // Left unanswered, the last choice is taken after three months.
    c.trigger_event("festival").unwrap();
    for _ in 0..95 {
        c.update(MS_PER_DAY);
    }
    assert!(c.question().is_none());
    assert!(c.news.iter().any(|n| n.text.contains("no festival this year")), "{:?}", c.news);
    assert!(c.affairs.mood < 4.0, "the first choice fades and the second weighs: {}", c.affairs.mood);
    // Money month by month.
    c.trigger_event("strike").unwrap();
    c.decide(0).unwrap();
    assert_eq!(c.affairs.flows.len(), 1);
    let before = c.fund;
    for _ in 0..31 {
        c.update(MS_PER_DAY);
    }
    assert_eq!(c.affairs.flows[0].months, 11);
    assert!(c.fund <= before - 90, "{} {}", c.fund, before);

    // From outside: the government falls. Its offices close at once, and
    // the same tools build what the city runs itself with.
    c.apply_tool(Tool::Road, (2, 10), (40, 10)).unwrap();
    c.apply_tool(Tool::CityHall, (4, 11), (4, 11)).unwrap();
    c.apply_tool(Tool::NeighbourhoodOffice, (12, 11), (12, 11)).unwrap();
    let unit_at = |c: &City, w, l| c.layer.structure_at(w, l).and_then(|s| s.unit).map(|u| r.units[u as usize].id.clone());
    assert_eq!(c.service("city_hall").map(|u| u.id.as_str()), Some("city_hall"));
    c.trigger_event("government_falls").unwrap();
    assert!(c.question().is_none(), "nothing to choose");
    c.simulate_round();
    c.simulate_round();
    assert_eq!(unit_at(&c, 4, 11).as_deref(), Some("former_city_hall"));
    assert_eq!(unit_at(&c, 12, 11).as_deref(), Some("former_neighbourhood_office"));
    assert_eq!(c.service("city_hall").map(|u| u.id.as_str()), Some("provisional_council"));
    assert_eq!(c.tool_at_limit(Tool::CityHall), None);
    c.apply_tool(Tool::CityHall, (20, 11), (20, 11)).unwrap();
    assert_eq!(unit_at(&c, 20, 11).as_deref(), Some("provisional_council"));
    assert_eq!(c.tool_at_limit(Tool::CityHall).as_deref(), Some("Provisional council"));
    assert_eq!(c.tool_obsolete(Tool::CityHall), None);
    // The relic pays when it goes, and all of it survives a save.
    let before = c.fund;
    let cost = c.apply_tool(Tool::Destroy, (4, 11), (4, 11)).unwrap().cost as i64;
    assert_eq!(c.fund, before - cost + 2000);
    let mut buf = Vec::new();
    opencity_core::save::save(&c, &mut buf).unwrap();
    let mut d = opencity_core::save::load(std::io::Cursor::new(buf), Footprints::builtin()).unwrap();
    d.use_rules(r.clone());
    assert_eq!(d.service("city_hall").map(|u| u.id.as_str()), Some("provisional_council"));
    assert_eq!(d.affairs, c.affairs);
}

/// Left to themselves, events come up now and then, the same for the same seed.
#[test]
fn events_come_up_by_themselves() {
    use opencity_core::city::MS_PER_DAY;
    let run = || {
        let mut c = City::new(Terrain::flat(72, 64), None, Footprints::builtin(), 3);
        c.use_rules(rules());
        opencity_core::scenario::demo_town(&mut c);
        c.fund = 500_000;
        c.mayor.elections = false;
        for _ in 0..(3 * 372) {
            c.update(MS_PER_DAY);
        }
        c
    };
    let (a, b) = (run(), run());
    assert!((2..=9).contains(&a.affairs.past.len()), "{:?}", a.affairs.past);
    assert!(!a.affairs.past.contains(&"government_falls".to_string()));
    assert_eq!(a.affairs, b.affairs);
    assert_eq!(a.fund, b.fund);
}

/// A neighbourhood is the land around a neighbourhood office: it has a
/// name, figures of its own and a policy that holds there only.
#[test]
fn neighbourhoods_have_figures_and_policies() {
    use opencity_core::city::MS_PER_DAY;
    let r = rules();
    let town = || {
        let mut c = City::new(Terrain::flat(72, 64), None, Footprints::builtin(), 3);
        c.use_rules(r.clone());
        opencity_core::scenario::demo_town(&mut c);
        c.fund = 200_000;
        c.affairs.on = false;
        c.mayor.elections = false;
        c
    };
    let place = |c: &mut City| -> (u32, u32) {
        for l in 2..60 {
            for w in 2..68 {
                let street = (w..w + 2).all(|x| c.layer.structure_at(x, l + 1).is_some_and(|s| s.code == StructureCode::Road && s.road == RoadKind::Street));
                if street && c.apply_tool(Tool::NeighbourhoodOffice, (w, l), (w, l)).is_ok() {
                    return (w, l);
                }
            }
        }
        panic!("no room");
    };
    let mut c = town();
    assert!(c.districts().is_empty());
    let at = place(&mut c);
    let d = c.districts();
    assert_eq!(d.len(), 1);
    assert!(d[0].tiles > 100 && d[0].buildings >= 1, "{:?}", d[0]);
    assert_eq!(c.district_at(at.0, at.1).map(|x| x.name), Some(d[0].name.clone()));
    assert!(c.district_at(70, 62).is_none(), "far from any office");
    // A name of the mayor's own, and a policy.
    c.rename_district(at, "  Docklands ").unwrap();
    assert!(c.rename_district((0, 0), "Nowhere").is_err());
    assert!(c.set_district_policy(at, Some("no_such_policy")).is_err());
    c.set_district_policy(at, Some("neighbourhood_watch")).unwrap();
    assert_eq!((c.districts()[0].name.as_str(), c.districts()[0].policy.as_deref()), ("Docklands", Some("neighbourhood_watch")));
    // The watch brings crime down there, against the same town without it.
    let mut plain = town();
    place(&mut plain);
    let fund = c.fund;
    for _ in 0..93 {
        c.update(MS_PER_DAY);
        plain.update(MS_PER_DAY);
    }
    let grown = &c.districts()[0];
    assert!(grown.residents > 0.0 && grown.jobs > 0.0 && grown.satisfaction > 0.2, "{grown:?}");
    let crime = |c: &City| c.districts()[0].maps.iter().find(|(n, _)| n == "Crime").map(|(_, v)| *v).unwrap();
    let police = |c: &City| c.districts()[0].maps.iter().find(|(n, _)| n == "Police coverage").map(|(_, v)| *v).unwrap();
    assert!(police(&c) > police(&plain) + 0.2, "{} vs {}", police(&c), police(&plain));
    assert!(crime(&c) <= crime(&plain), "{} vs {}", crime(&c), crime(&plain));
    assert!(c.budget().keys().chain(c.glassbox.as_ref().unwrap().ledger.keys()).any(|k| k == "Neighbourhood policies") || c.fund < fund);
    // What a policy adds to production holds for the buildings of the
    // neighbourhood: one that covers the town doubles its taxes.
    let mut wide = (*r).clone();
    let office = wide.unit("neighbourhood_office").unwrap();
    wide.units[office].district = 100;
    wide.district_policies.push(opencity_core::rules::DistrictPolicyDef {
        id: "double".into(),
        name: "Double".into(),
        description: String::new(),
        cost: 0.0,
        bonus: [("taxes".to_string(), 1.0)].into(),
        satisfaction: 0.0,
        emits: Default::default(),
    });
    let wide = Arc::new(wide);
    let wide_town = || {
        let mut c = City::new(Terrain::flat(72, 64), None, Footprints::builtin(), 3);
        c.use_rules(wide.clone());
        opencity_core::scenario::demo_town(&mut c);
        c.fund = 200_000;
        c.affairs.on = false;
        c.mayor.elections = false;
        c
    };
    let taxes = |c: &City| c.taxes_per_month();
    let (mut levy, mut flat) = (wide_town(), wide_town());
    let at2 = place(&mut levy);
    place(&mut flat);
    levy.set_district_policy(at2, Some("double")).unwrap();
    for _ in 0..62 {
        levy.update(MS_PER_DAY);
        flat.update(MS_PER_DAY);
    }
    assert!(taxes(&flat) > 0.0 && taxes(&levy) > taxes(&flat) * 1.5, "{} vs {}", taxes(&levy), taxes(&flat));
    // Saved with the city; forgotten when the office goes.
    let mut buf = Vec::new();
    opencity_core::save::save(&c, &mut buf).unwrap();
    let mut d = opencity_core::save::load(std::io::Cursor::new(buf), Footprints::builtin()).unwrap();
    d.use_rules(r.clone());
    assert_eq!(d.districts()[0].name, "Docklands");
    d.apply_tool(Tool::Destroy, at, at).unwrap();
    assert!(d.districts().is_empty());
    for _ in 0..32 {
        d.update(MS_PER_DAY);
    }
    assert!(d.districts.is_empty());
}

/// A drawn route takes what its vehicles hold: one metro train between two
/// towns with no road between them fills up, and more trains carry more.
#[test]
fn routes_take_what_their_vehicles_hold() {
    // Small trains, so that this small town fills one: 4 riders each.
    let mut small = (*rules()).clone();
    for v in small.networks.iter_mut().flat_map(|n| &mut n.vehicles).filter(|v| v.line.as_deref() == Some("metro")) {
        v.seats = Some(4.0);
    }
    let r = Arc::new(small);
    assert_eq!((r.line_seats("metro"), rules().line_seats("metro")), (Some(4.0), None));
    let build = |vehicles: u32| {
        let mut c = City::new(Terrain::flat(64, 24), None, Footprints::builtin(), 5);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.research_all();
        for (w1, w2, zone) in [(2, 12, Tool::ZoneResidential), (44, 58, Tool::ZoneIndustrial)] {
            c.apply_tool(Tool::Road, (w1, 8), (w2, 8)).unwrap();
            c.apply_tool(Tool::Road, (w1, 8), (w1, 12)).unwrap();
            c.apply_tool(zone, (w1 + 1, 9), (w2, 11)).unwrap();
            c.apply_tool(Tool::CoalPlant, (w1 + 2, 5), (w1 + 2, 5)).unwrap();
        }
        c.apply_tool(Tool::MetroLine, (13, 8), (43, 8)).unwrap();
        c.apply_tool(Tool::MetroStation, (13, 8), (13, 8)).unwrap();
        c.apply_tool(Tool::MetroStation, (43, 8), (43, 8)).unwrap();
        c.set_manual_routes(true).unwrap();
        let id = c.transit().unwrap().routes[0].id;
        c.set_route_vehicles(id, vehicles).unwrap();
        let (mut riders, mut load) = (0f32, 0f32);
        for _ in 0..600 {
            c.simulate_round();
            let (_, info) = &c.routes()[0];
            riders = riders.max(info.riders);
            load = load.max(info.load);
        }
        let info = c.routes()[0].1.clone();
        (riders, load, info)
    };
    let (riders1, load1, one) = build(1);
    let (riders6, load6, six) = build(6);
    assert_eq!((one.room, six.room), (4.0, 24.0));
    // Riders are counted at both ends of a ride: 4 seats are 8 at most.
    assert!(riders1 > 2.0 && riders1 <= 8.1, "{riders1}");
    assert!(load1 >= 0.95, "one train is full: {load1} {riders1} {one:?}");
    assert!(riders6 > riders1 * 1.5, "more trains carry more: {riders6} vs {riders1}");
    assert!(load6 < load1, "{load6} {six:?}");
}

/// City builder mode: plots start as tents and climb their zone's whole
/// ladder as far as their needs are met, past the density painted. Without
/// it, a low-density plot stays within the low-density units.
#[test]
fn city_builder_plots_grow_from_tents_past_the_painted_density() {
    let r = rules_named("pre-industrial");
    let (res, ind) = (r.zone_for(StructureCode::Residential).unwrap(), r.zone_for(StructureCode::Industrial).unwrap());
    let id = |u: usize| r.units[u].id.as_str();
    // The ladder: tent, then the low units, then the medium and high ones.
    let ladder = r.chain(res, 0, true);
    assert_eq!(&ladder[..5], ["tent", "hut", "cottage", "family_house", "town_house"]);
    assert_eq!(r.chain(res, 0, false), ["hut", "cottage", "family_house"]);
    assert_eq!(r.chain(ind, 1, true), r.chain(ind, 1, false), "fields, mines and workshops are kinds, not a ladder");
    let unit = |name: &str| r.unit(name).unwrap();
    assert_eq!(r.next_unit(unit("tent"), 0, true).map(id), Some("hut"));
    assert_eq!(r.next_unit(unit("family_house"), 0, true).map(id), Some("town_house"));
    assert_eq!(r.next_unit(unit("family_house"), 0, false), None);
    assert_eq!(r.zone_of_unit("tent"), Some(res));
    let low = &r.zones[res].densities[0].units;
    let town = |builder: bool| {
        let mut c = City::new(Terrain::flat(48, 48), None, Footprints::builtin(), 11);
        c.fund = 10_000_000;
        c.use_rules(r.clone());
        c.glassbox.as_mut().unwrap().builder = builder;
        assert_eq!(c.builder(), builder);
        c.research_all();
        c.apply_tool(Tool::CoalPlant, (2, 2), (2, 2)).unwrap(); // the granary
        for l in [8, 16, 24] {
            c.apply_tool(Tool::PavedStreet, (2, l), (44, l)).unwrap();
        }
        for l in [12, 20] {
            c.apply_tool(Tool::DirtRoad, (2, l), (44, l)).unwrap();
        }
        c.apply_tool(Tool::DirtRoad, (7, 2), (7, 8)).unwrap();
        for w in [2, 23, 44] {
            c.apply_tool(Tool::PavedStreet, (w, 8), (w, 24)).unwrap();
        }
        // A midden for the family houses, and wells along the homes.
        c.apply_tool(Tool::Dump, (22, 5), (22, 5)).unwrap();
        for w in [12, 18, 30, 38] {
            c.apply_tool(Tool::Park, (w, 7), (w, 7)).unwrap();
        }
        c.zone_density = 0;
        c.apply_tool(Tool::ZoneResidential, (2, 9), (26, 11)).unwrap();
        c.apply_tool(Tool::ZoneIndustrial, (2, 13), (38, 15)).unwrap(); // fields
        c.apply_tool(Tool::ZoneCommercial, (21, 17), (44, 19)).unwrap();
        // Medium chosen: in city builder mode homes are painted low anyway.
        c.zone_density = 1;
        c.apply_tool(Tool::ZoneIndustrial, (39, 13), (44, 15)).unwrap();
        c.apply_tool(Tool::ZoneResidential, (3, 17), (20, 19)).unwrap();
        assert_eq!(c.layer.structure_at(4, 18).unwrap().density, if builder { 0 } else { 1 });
        assert_eq!(c.layer.structure_at(40, 14).unwrap().density, 1, "industry takes the density chosen");
        c.zone_density = 0;
        for w in [6, 16, 26, 36] {
            c.apply_tool(Tool::Park, (w, 21), (w, 21)).unwrap(); // wells
        }
        c.apply_tool(Tool::FireDept, (10, 22), (10, 22)).unwrap();
        c
    };
    let homes = |c: &City| -> Vec<(String, u8, u8)> {
        c.layer
            .structures()
            .filter(|(_, s)| s.code == StructureCode::Residential)
            .filter_map(|(_, s)| Some((id(s.unit? as usize).to_string(), s.level, s.density)))
            .collect()
    };
    for builder in [true, false] {
        let mut c = town(builder);
        for _ in 0..30 {
            c.simulate_round();
        }
        let first = homes(&c);
        assert!(!first.is_empty(), "plots develop (builder: {builder})");
        // Tents in city builder mode; otherwise the first unit of the density.
        assert!(first.iter().all(|(u, level, d)| *u == r.chain(res, *d, builder)[0] && *level == 1), "{first:?}");
        assert_eq!(first.iter().any(|(u, _, _)| u == "tent"), builder, "{first:?}");
        for _ in 0..770 {
            c.simulate_round();
        }
        let last = homes(&c);
        let grown: Vec<_> = last.iter().filter(|(u, _, _)| !low.contains(u) && u != "tent").collect();
        println!("builder {builder}: {} homes, past the low density: {grown:?}", last.len());
        if builder {
            assert!(!grown.is_empty(), "homes climb past the low density's last unit: {last:?}");
            // The level is the rung of the ladder; the density, what stands there.
            for (u, level, density) in &last {
                let k = ladder.iter().position(|x| x == u).unwrap();
                assert_eq!(*level as usize, k + 1, "{u}");
                assert_eq!(*density, r.density_of(res, u), "{u}");
            }
        } else {
            // Low plots keep to the low units.
            assert!(last.iter().filter(|(_, _, d)| *d == 0).all(|(u, _, _)| low.contains(u)), "{last:?}");
            assert!(last.iter().all(|(u, _, _)| u != "tent"), "no tents outside city builder mode");
        }
    }
    // The mode is saved with the city; older saves (without it) load as before.
    let c = town(true);
    let back: City = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert!(back.builder());
    let mut plain = serde_json::to_value(town(false)).unwrap();
    assert!(plain["glassbox"].get("builder").is_none(), "off is not written");
    plain["glassbox"].as_object_mut().unwrap().remove("builder");
    assert!(!serde_json::from_value::<City>(plain).unwrap().builder());
}
