//! Following a resident: someone who lives in a home picked in the
//! inspector, with their class, age, schooling and health, where they work,
//! shop or go to school, and their day on the map. Nothing of it is
//! simulated person by person: the resident is drawn from what the home's
//! people are like (`[cohorts]`, classes, commutes) and from the trips the
//! home's people make (the network of the last ticks).

use egui_macroquad::egui::{self, Color32, RichText};
use opencity_core::glassbox::Link;
use opencity_core::traffic::{find_route, PathCost, Ways};
use opencity_core::{City, StructureCode};

use crate::ui_egui::Command;

/// Who is followed: the home (its origin tile) and which of its people.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub home: (u32, u32),
    pub n: u32,
}

/// Somewhere a resident goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub at: (u32, u32),
    pub name: String,
}

/// A resident, as far as the city knows them.
#[derive(Clone, Debug, PartialEq)]
pub struct Resident {
    pub name: String,
    pub age: u32,
    /// 0 a child, 1 working age, 2 elderly.
    pub stage: usize,
    pub class: Option<(String, [f32; 3])>,
    pub schooling: Option<f32>,
    pub health: Option<f32>,
    /// Minutes, each way.
    pub commute: Option<f32>,
    pub home: Place,
    /// Work (adults) or school (children).
    pub day: Option<Place>,
    pub shop: Option<Place>,
}

const FIRST: [&str; 24] = [
    "Ada", "Bruno", "Clara", "Dario", "Elena", "Fabio", "Greta", "Hugo", "Ines", "Jonas", "Kira", "Luca", "Marta", "Nico", "Olga", "Paolo", "Rosa", "Sami",
    "Tilde", "Ugo", "Vera", "Walter", "Yara", "Zeno",
];
const LAST: [&str; 16] =
    ["Rossi", "Bianchi", "Moreau", "Novak", "Silva", "Berg", "Kovacs", "Lund", "Ferri", "Costa", "Weber", "Marin", "Vidal", "Horvat", "Sala", "Brun"];

/// A number in 0..1 from a home and a person (the same every time).
fn hash(f: Follow, salt: u32) -> f32 {
    let mut x = (f.home.0 as u64) << 40 ^ (f.home.1 as u64) << 20 ^ (f.n as u64) << 4 ^ salt as u64;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

fn name_at(city: &City, at: (u32, u32)) -> String {
    let rules = city.rules();
    city.layer
        .structure_at(at.0, at.1)
        .and_then(|s| Some(rules?.units.get(s.unit? as usize)?.name.clone()))
        .unwrap_or_else(|| format!("the building at {}, {}", at.0, at.1))
}

/// Where a resource goes from a home: one of its links, picked by `x`.
fn destination(city: &City, home: (u32, u32), resource: &str, x: f32) -> Option<(u32, u32)> {
    let gb = city.glassbox.as_ref()?;
    let rules = gb.rules()?;
    let r = rules.resource(resource)?;
    let mut links: Vec<(&Link, f32)> = gb.flows.iter().filter(|(l, _)| l.from == home && rules.root(l.resource) == r).map(|(l, v)| (l, *v)).collect();
    links.sort_by(|a, b| a.0.cmp(b.0));
    let total: f32 = links.iter().map(|l| l.1).sum();
    let mut pick = x * total;
    links
        .iter()
        .find(|l| {
            pick -= l.1;
            pick < 0.0
        })
        .or(links.last())
        .map(|l| l.0.to)
}

/// The nearest school for a child (a unit that teaches children).
fn school(city: &City, home: (u32, u32)) -> Option<(u32, u32)> {
    let rules = city.rules()?;
    city.layer
        .structures()
        .filter(|(_, s)| s.unit.and_then(|u| rules.units.get(u as usize)).is_some_and(|u| u.teaches.contains_key("children") || u.teaches.contains_key("all")))
        .map(|(p, _)| p)
        .min_by_key(|p| p.0.abs_diff(home.0) + p.1.abs_diff(home.1))
}

/// The resident followed, or `None` when the home is gone.
pub fn resident(city: &City, f: Follow) -> Option<Resident> {
    let gb = city.glassbox.as_ref()?;
    let rules = gb.rules()?;
    city.layer.structure_at(f.home.0, f.home.1).filter(|s| s.code == StructureCode::Residential && s.unit.is_some())?;
    let st = gb.unit_state(f.home.0, f.home.1, city.width())?;
    let on = gb.on(rules);
    let ages = st.folk.map(|x| x.ages).or_else(|| rules.cohorts.as_ref().map(|c| c.start)).unwrap_or([0.22, 0.62, 0.16]);
    let x = hash(f, 1);
    let stage = if x < ages[0] {
        0
    } else if x < ages[0] + ages[1] {
        1
    } else {
        2
    };
    let (childhood, working) = rules.cohorts.as_ref().map_or((18.0, 45.0), |c| (c.childhood, c.working));
    let y = hash(f, 2);
    let age = match stage {
        0 => 3.0 + y * (childhood - 3.0),
        1 => childhood + y * working,
        _ => childhood + working + y * 22.0,
    } as u32;
    let class = gb.class_at(rules, f.home.0, f.home.1, city.width()).map(|c| (rules.classes[c].name.clone(), rules.classes[c].colour));
    let folk = st.folk.filter(|_| on.cohorts);
    let jitter = (hash(f, 3) - 0.5) * 20.0;
    let schooling = folk.map(|x| (if stage == 0 { x.schooling[0] } else { x.schooling[1] } + jitter).clamp(0.0, 100.0));
    let health = folk.map(|x| (x.health + (hash(f, 4) - 0.5) * 16.0).clamp(0.0, 100.0));
    let place = |at: (u32, u32)| Place { at, name: name_at(city, at) };
    let workers = rules.people.as_ref().and_then(|p| p.workers.clone()).unwrap_or_else(|| "workers".into());
    let day = match stage {
        0 => school(city, f.home).map(place),
        1 => destination(city, f.home, &workers, hash(f, 5)).map(place),
        _ => None,
    };
    let shop = destination(city, f.home, "shoppers", hash(f, 6)).map(place);
    Some(Resident {
        name: format!("{} {}", FIRST[(hash(f, 7) * FIRST.len() as f32) as usize % FIRST.len()], LAST[(hash(f, 8) * LAST.len() as f32) as usize % LAST.len()]),
        age,
        stage,
        class,
        schooling,
        health,
        commute: (on.commute && st.commute > 0.0).then_some(st.commute),
        home: place(f.home),
        day,
        shop,
    })
}

/// A resident's day: (hour, what they do, where they are or go).
pub fn schedule(r: &Resident) -> Vec<(f32, String, (u32, u32))> {
    let trip = r.commute.unwrap_or(20.0) / 60.0;
    let home = r.home.at;
    let mut v = vec![(6.5, "At home: breakfast".to_string(), home)];
    match (&r.day, r.stage) {
        (Some(d), 0) => {
            v.push((8.0 - trip, format!("Off to school: {}", d.name), d.at));
            v.push((8.0, format!("At school: {}", d.name), d.at));
            v.push((14.5, "Back home".to_string(), home));
        }
        (Some(d), _) => {
            v.push((8.0 - trip, format!("Off to work at the {}", d.name.to_lowercase()), d.at));
            v.push((8.0, format!("At work: {}", d.name), d.at));
            if let Some(s) = &r.shop {
                v.push((12.5, format!("Lunch at the {}", s.name.to_lowercase()), s.at));
                v.push((13.5, format!("Back at work: {}", d.name), d.at));
            }
            v.push((17.5, "Home from work".to_string(), home));
        }
        _ => {}
    }
    if let Some(s) = &r.shop {
        let at = if r.stage == 1 { 18.5 + trip } else { 10.5 };
        v.push((at, format!("Shopping at the {}", s.name.to_lowercase()), s.at));
        v.push((at + 1.0, "Back home".to_string(), home));
    }
    v.push((21.0, "At home for the evening".to_string(), home));
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// What the resident does at an hour: the step of the day, and where
/// they are coming from and going to.
pub fn now(r: &Resident, hour: f32) -> (String, (u32, u32), (u32, u32)) {
    let s = schedule(r);
    let i = s.iter().rposition(|x| x.0 <= hour).unwrap_or(s.len() - 1);
    let from = if i == 0 { s[s.len() - 1].2 } else { s[i - 1].2 };
    (s[i].1.clone(), from, s[i].2)
}

/// The road tile nearest a building.
fn road_near(city: &City, p: (u32, u32)) -> Option<(u32, u32)> {
    let road = |w: u32, l: u32| city.layer.structure_at(w, l).is_some_and(|s| s.code == StructureCode::Road && !s.road.is_rail());
    (1..=4u32).find_map(|r| {
        let (w1, l1, w2, l2) = city.terrain.around(p.0, p.1, r);
        (l1..=l2).flat_map(|l| (w1..=w2).map(move |w| (w, l))).filter(|&(w, l)| road(w, l)).min_by_key(|t| t.0.abs_diff(p.0) + t.1.abs_diff(p.1))
    })
}

/// The streets between two buildings.
pub fn route(city: &City, from: (u32, u32), to: (u32, u32)) -> Vec<(u32, u32)> {
    let (Some(a), Some(b)) = (road_near(city, from), road_near(city, to)) else { return Vec::new() };
    find_route(&city.layer, &city.terrain, a, b, PathCost::Traffic, &Ways::ALL, f32::INFINITY).unwrap_or_default()
}

/// The life story panel.
pub fn window(ctx: &egui::Context, follow: &mut Option<Follow>, city: &City, out: &mut Vec<Command>) {
    let Some(f) = *follow else { return };
    let Some(r) = resident(city, f) else {
        *follow = None;
        return;
    };
    let mut open = true;
    egui::Window::new(RichText::new(format!("👤 {}", r.name)).strong())
        .id(egui::Id::new("resident_window"))
        .open(&mut open)
        .default_width(320.0)
        .default_pos([300.0, 120.0])
        .resizable(false)
        .show(ctx, |ui| {
            let stage = ["a child", "of working age", "retired"][r.stage];
            ui.label(format!("{}, {} years old, {stage}.", r.name, r.age));
            egui::Grid::new("resident").num_columns(2).show(ui, |ui| {
                if let Some((c, col)) = &r.class {
                    ui.label("Class");
                    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
                    ui.label(RichText::new(c).color(Color32::from_rgb(b(col[0]), b(col[1]), b(col[2]))));
                    ui.end_row();
                }
                if let Some(s) = r.schooling {
                    ui.label("Schooling");
                    ui.label(format!("{s:.0} of 100"));
                    ui.end_row();
                }
                if let Some(h) = r.health {
                    ui.label("Health");
                    ui.label(format!("{h:.0} of 100"));
                    ui.end_row();
                }
                ui.label("Lives in");
                ui.label(format!("the {}", r.home.name.to_lowercase()));
                ui.end_row();
                if let Some(d) = &r.day {
                    ui.label(if r.stage == 0 { "School" } else { "Works at" });
                    ui.label(format!("the {}", d.name.to_lowercase()));
                    ui.end_row();
                }
                if let Some(m) = r.commute {
                    ui.label("Commute");
                    ui.label(format!("{m:.0} minutes each way"));
                    ui.end_row();
                }
            });
            if r.day.is_none() && r.stage == 1 {
                ui.label(RichText::new("Looking for work: no job within reach takes them.").small().color(Color32::from_rgb(240, 160, 80)));
            }
            ui.separator();
            let hour = city.hour();
            let (doing, _, _) = now(&r, hour);
            ui.label(RichText::new(format!("{:02}:{:02} · {doing}", hour as u32, ((hour.fract()) * 60.0) as u32)).strong());
            for (h, what, _) in schedule(&r) {
                let text = RichText::new(format!("{:02}:{:02}  {what}", h as u32, (h.fract() * 60.0) as u32)).small();
                ui.label(if what == doing { text.color(Color32::from_rgb(120, 200, 255)) } else { text.color(Color32::GRAY) });
            }
            ui.horizontal(|ui| {
                if ui.small_button("Home").clicked() {
                    out.push(Command::Inspect(r.home.at));
                }
                if let Some(d) = &r.day {
                    if ui.small_button(if r.stage == 0 { "School" } else { "Work" }).clicked() {
                        out.push(Command::Inspect(d.at));
                    }
                }
                if ui.small_button("Someone else here").clicked() {
                    out.push(Command::Follow(Some((f.home, f.n + 1))));
                }
            });
            ui.label(RichText::new("Their way is drawn on the map; the day follows the clock (View > Day and night).").small().color(Color32::GRAY));
        });
    if !open {
        out.push(Command::Follow(None));
    }
}
