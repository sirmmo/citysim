//! The society mechanics in the interface: the Mechanics window, demand by
//! class and what caps it, the people (classes, ages, schooling, health,
//! commutes), taxes by class, and what the inspector says of a building.

use egui_macroquad::egui::{self, Color32, RichText};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use opencity_core::glassbox::GlassBox;
use opencity_core::rules::{Ruleset, TaxDef};
use opencity_core::society::{Mechanics, MODES};
use opencity_core::City;

use crate::ui_egui::Command;

const WARN: Color32 = Color32::from_rgb(240, 160, 80);
const BAD: Color32 = Color32::from_rgb(230, 120, 100);

fn colour(c: [f32; 3]) -> Color32 {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgb(b(c[0]), b(c[1]), b(c[2]))
}

/// What each mechanic does, in a line.
pub fn describe(name: &str) -> &'static str {
    match name {
        "classes" => "Homes and jobs come in wealth classes, each with its own demand, taxes and needs. Jobs hire their own class. Each class scores every place (desirability): neighbourhoods go up in the world, or down, and empty when nobody wants them.",
        "caps" => "Each zone's demand stops at a cap until amenities lift it: parks for homes, an airport and landmarks for business, a seaport and freight for industry, roads to the neighbours for all.",
        "commute" => "Every home's commute is timed along its workers' trips, with traffic. Long commutes put people off; they walk when it is quicker than driving.",
        "cohorts" => "The people grow up, grow old, are born and die. Schools teach within their places, hospitals care, dirty air harms. Educated people make the better classes; healthy ones work more.",
        "branches" => "Industry and commerce come in kinds: farms, dirty industry, manufacturing and high-tech; shops and offices. Each has its own demand, land and workers; high-tech takes over from dirty industry as schooling rises and the air clears.",
        "deals" => "In a region, sell power, water and rubbish disposal to a neighbour, or buy them, monthly, through a crossing of the border. Fall short and pay a penalty.",
        "rewards" => "Buildings the city earns by how it does (a statue, a residence, a courthouse, a university), and business deals offered by events: money every month for something nobody wants next door.",
        "jails" => "Police stations hold the criminals they catch; full jails make the police less effective. A courthouse or a prison adds cells.",
        "fire" => "Every building runs its own risk of fire, by its age, its size, its kind and the fire coverage it has: fires start where the risk is.",
        "ageing" => "Power plants, pumps and works wear and make less; refurbish or replace them (the news warns at 75%). The water mains wear too, and leak. Off in a new city: tick it for the upkeep.",
        "preservation" => "Mark a building historic: it is never redeveloped, and the land around it is worth more.",
        _ => "",
    }
}

/// Checkboxes for the mechanics the rules describe. True when one changed.
pub fn checkboxes(ui: &mut egui::Ui, m: &mut Mechanics, supports: Mechanics) -> bool {
    let mut changed = false;
    for name in Mechanics::NAMES {
        let mut on = m.get(name);
        let r = ui.add_enabled(supports.get(name), egui::Checkbox::new(&mut on, Mechanics::label(name)));
        let r = r.on_hover_text(describe(name)).on_disabled_hover_text("These rules do not describe it");
        if r.changed() {
            m.set(name, on);
            changed = true;
        }
    }
    changed
}

/// The Mechanics window: what this city plays with.
pub fn window(ctx: &egui::Context, open: &mut bool, city: &City, out: &mut Vec<Command>) {
    egui::Window::new("Mechanics").open(open).default_width(360.0).default_pos([260.0, 100.0]).resizable(false).show(ctx, |ui| {
        let (Some(gb), Some(rules)) = (&city.glassbox, city.rules()) else {
            ui.label("Only cities on GlassBox rules have these mechanics.");
            return;
        };
        ui.label(RichText::new("What this city plays with. Each can be switched on or off at any time; the save keeps the choice.").small());
        ui.label(RichText::new("Deals with the neighbours need a region (File > Regions).").small().color(Color32::GRAY));
        ui.add_space(4.0);
        let mut m = gb.mechanics;
        if checkboxes(ui, &mut m, rules.supports()) {
            out.push(Command::SetMechanics(m));
        }
        ui.add_space(4.0);
        if rules.supports().is_off() {
            ui.label(RichText::new("These rules describe none of them.").color(Color32::GRAY));
        }
        ui.label(RichText::new("Cities saved before a mechanic existed open with it off, and play as they always did.").small().color(Color32::GRAY));
    });
}

/// Demand by zone, by class when the city has classes, and what caps it.
/// False when there is nothing more to show than the zones' own demand.
pub fn demand(ui: &mut egui::Ui, gb: &GlassBox, rules: &Ruleset) -> bool {
    let on = gb.on(rules);
    if !(on.classes || on.caps) || gb.society.capped.is_empty() {
        return false;
    }
    let max = gb.society.capped.iter().flatten().copied().fold(1.0f32, f32::max);
    for (zi, z) in rules.zones.iter().enumerate() {
        let classed = on.classes && rules.classed_zone(zi);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&z.name).strong());
            if !classed {
                let d = gb.wants(rules, zi, None);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(format!("{d:.0}")).monospace()));
            }
        });
        let row = &gb.society.capped[zi];
        let status = gb.society.caps.get(zi);
        let classes: Vec<usize> = if classed { (0..rules.classes.len()).collect() } else { vec![0] };
        for c in classes {
            let d = row.get(c).copied().unwrap_or(0.0);
            if classed {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("  {}", rules.classes[c].name)).small().color(colour(rules.classes[c].colour)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(format!("{d:.1}")).small().monospace()));
                });
            }
            let fill = if classed { colour(rules.classes[c].colour) } else { Color32::from_rgb(90, 140, 220) };
            let bar = ui.add(egui::ProgressBar::new((d / max).clamp(0.0, 1.0)).fill(fill).desired_height(5.0));
            // The cap that holds it back, if any; the bar's tooltip names
            // the one it would meet next.
            if let Some(st) = status.and_then(|s| s.get(c)).filter(|_| on.caps) {
                if let Some(k) = st.cap {
                    let cap = &rules.caps[k];
                    let raw = gb.society.class_demand.get(zi).and_then(|r| r.get(c)).copied().unwrap_or(0.0);
                    if st.factor < 0.999 && raw > 0.5 {
                        let hover = if cap.advice.is_empty() { cap.name.clone() } else { cap.advice.clone() };
                        ui.label(RichText::new(format!("  capped: {} ({:.0}/{:.0})", cap.name, st.size, st.limit)).small().color(WARN)).on_hover_text(hover);
                    } else {
                        bar.on_hover_text(format!("Next cap: {} ({:.0} of {:.0})", cap.name, st.size, st.limit));
                    }
                }
            }
        }
    }
    true
}

/// Residents and jobs by class.
pub fn classes(ui: &mut egui::Ui, gb: &GlassBox, rules: &Ruleset) {
    let s = &gb.society.stats;
    egui::Grid::new("classes").num_columns(3).show(ui, |ui| {
        ui.label("");
        ui.label(RichText::new("residents").small().color(Color32::GRAY));
        ui.label(RichText::new("jobs").small().color(Color32::GRAY));
        ui.end_row();
        for (c, def) in rules.classes.iter().enumerate() {
            ui.label(RichText::new(&def.name).color(colour(def.colour))).on_hover_text(&def.description);
            ui.label(RichText::new(format!("{:.0}", s.residents.get(c).copied().unwrap_or(0.0))).monospace());
            ui.label(RichText::new(format!("{:.0}", s.jobs.get(c).copied().unwrap_or(0.0))).monospace());
            ui.end_row();
        }
    });
}

/// The people: ages (a pyramid), schooling and health (with their course
/// over time) and how they get to work.
pub fn people(ui: &mut egui::Ui, gb: &GlassBox, rules: &Ruleset) {
    let on = gb.on(rules);
    let s = &gb.society.stats;
    if let (true, Some(c)) = (on.cohorts, rules.cohorts.as_ref()) {
        // The age pyramid: people per year of age in each group, so the
        // bars compare like those of a census.
        let elderly = (c.life[0] + (c.life[1] - c.life[0]) * s.health / 100.0 - c.childhood - c.working).max(1.0);
        let groups = [
            (format!("{:.0}+", c.childhood + c.working), s.cohorts[2], elderly, Color32::from_rgb(180, 160, 220)),
            (format!("{:.0}–{:.0}", c.childhood, c.childhood + c.working), s.cohorts[1], c.working, Color32::from_rgb(110, 170, 230)),
            (format!("0–{:.0}", c.childhood), s.cohorts[0], c.childhood, Color32::from_rgb(130, 210, 140)),
        ];
        let widest = groups.iter().map(|g| g.1 / g.2).fold(1e-3f32, f32::max);
        let full = ui.available_width() - 70.0;
        for (label, n, years, fill) in &groups {
            ui.horizontal(|ui| {
                ui.add_sized([42.0, 14.0], egui::Label::new(RichText::new(label).small().monospace()));
                let w = (n / years / widest * full / 2.0).max(1.0);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(full, 12.0), egui::Sense::hover());
                let mid = rect.center().x;
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(mid - w, rect.top()), egui::pos2(mid + w, rect.bottom())), 2.0, *fill);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, format!("{n:.0}"), egui::FontId::monospace(9.0), Color32::BLACK);
            });
        }
        egui::Grid::new("folk").num_columns(2).show(ui, |ui| {
            let line = |ui: &mut egui::Ui, label: &str, hover: &str, value: String, ok: bool| {
                ui.label(label).on_hover_text(hover);
                ui.label(RichText::new(value).monospace().color(if ok { Color32::LIGHT_GRAY } else { WARN }));
                ui.end_row();
            };
            line(
                ui,
                "Schooling",
                "How far the adults went at school, 0 to 100 (children in brackets). Schools teach within their places, where their coverage reaches.",
                format!("{:.0} ({:.0})", s.schooling[1], s.schooling[0]),
                s.schooling[1] >= 30.0,
            );
            line(ui, "Health", "0 to 100: hospitals care within their places, dirty air harms", format!("{:.0}", s.health), s.health >= 50.0);
            line(ui, "Life expectancy", "Years, at today's health", format!("{:.0}", s.life), true);
            line(
                ui,
                "School places",
                "Places at school for the children, at college for the adults, in hospital for everyone: share of those who need one",
                format!("{:.0}% · {:.0}% · {:.0}%", s.seats[0] * 100.0, s.seats[1] * 100.0, s.seats[2] * 100.0),
                s.seats[0] >= 0.9,
            );
        });
        let series = &gb.series;
        let curves =
            [("People/Schooling of adults", "Schooling", Color32::from_rgb(110, 150, 250)), ("People/Health", "Health", Color32::from_rgb(90, 220, 140))];
        Plot::new("people_plot")
            .height(80.0)
            .legend(Legend::default())
            .show_axes([false, true])
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .include_y(0.0)
            .include_y(100.0)
            .show(ui, |p| {
                for (name, label, c) in curves {
                    let Some(col) = series.column(name) else { continue };
                    let pts: Vec<[f64; 2]> = series.ticks.iter().zip(col).filter(|(_, v)| v.is_finite()).map(|(t, v)| [*t as f64, *v as f64]).collect();
                    p.line(Line::new(PlotPoints::from(pts)).name(label).color(c));
                }
            });
    }
    if on.commute {
        ui.horizontal(|ui| {
            ui.label("Commute");
            ui.label(RichText::new(format!("{:.0} min on average", s.commute)).monospace())
                .on_hover_text("The workers' trips to work, with the traffic (View > Data layer > Commute time)");
        });
        let mut modes: Vec<(&str, f32)> = MODES.iter().copied().zip(s.modes).filter(|(_, v)| *v >= 0.005).collect();
        modes.sort_by(|a, b| b.1.total_cmp(&a.1));
        let text: Vec<String> = modes.iter().map(|(m, v)| format!("{} {:.0}%", m.to_lowercase(), v * 100.0)).collect();
        ui.label(RichText::new(text.join(" · ")).small().color(Color32::GRAY)).on_hover_text("How people get to work: each takes the quickest way");
    }
}

/// Tax rates per class, under a tax of the Policies window.
pub fn class_taxes(ui: &mut egui::Ui, gb: &GlassBox, rules: &Ruleset, t: &TaxDef, out: &mut Vec<Command>) {
    egui::Grid::new(("class_tax", &t.id)).num_columns(3).show(ui, |ui| {
        for (c, def) in rules.classes.iter().enumerate() {
            let mut rate = gb.class_tax_rate(rules, &t.id, c);
            ui.label(RichText::new(&def.name).color(colour(def.colour)))
                .on_hover_text(format!("Taxes bite this class {:.1} times as hard", def.tax_sensitivity));
            if ui.add(egui::Slider::new(&mut rate, t.range[0]..=t.range[1]).step_by(0.5).suffix(" %")).changed() {
                out.push(Command::SetClassTax(t.id.clone(), c, rate));
            }
            let delta = rate - t.rate;
            if delta.abs() < 1e-3 {
                ui.label("");
            } else {
                ui.label(
                    RichText::new(format!("demand {:+.1} · mood {:+.0}", t.demand * def.tax_sensitivity * delta, t.mood(rate) * def.tax_sensitivity * 100.0))
                        .small()
                        .color(Color32::GRAY),
                );
            }
            ui.end_row();
        }
    });
}

/// What the inspector says of a building's class, its people and their
/// commute.
pub fn unit(ui: &mut egui::Ui, city: &City, gb: &GlassBox, rules: &Ruleset, origin: (u32, u32)) {
    let on = gb.on(rules);
    if on.is_off() {
        return;
    }
    let width = city.width();
    let i = (origin.1 * width + origin.0) as usize;
    let Some(st) = gb.unit_state(origin.0, origin.1, width) else { return };
    if let Some(c) = gb.class_at(rules, origin.0, origin.1, width) {
        let def = &rules.classes[c];
        ui.horizontal(|ui| {
            ui.label("Class:");
            ui.label(RichText::new(&def.name).strong().color(colour(def.colour))).on_hover_text(&def.description);
            let moving = match st.drift {
                d if d > 0 && c + 1 < rules.classes.len() => format!("{} moving in", rules.classes[c + 1].name.to_lowercase()),
                d if d < 0 && c > 0 => format!("going down: {} moving in", rules.classes[c - 1].name.to_lowercase()),
                _ => String::new(),
            };
            if !moving.is_empty() {
                ui.label(RichText::new(moving).small().color(WARN));
            }
        });
        // How much each class wants the place.
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Desirability").small());
            for (k, d) in rules.classes.iter().enumerate() {
                let v = gb.desire(rules, k, i);
                let fits = gb.class_fits(rules, k, i);
                let text = RichText::new(format!("{} {:.0}", d.name, v * 100.0)).small().color(if fits { colour(d.colour) } else { Color32::GRAY });
                let r = ui.label(if k == c { text.strong() } else { text });
                if !fits {
                    r.on_hover_text("Its own conditions do not hold here");
                }
            }
        });
        for (m, b) in &def.requires {
            let Some(v) = gb.map_at(rules, m, i) else { continue };
            if b.min.is_some_and(|x| v < x) || b.max.is_some_and(|x| v > x) {
                let bound = b.min.map(|x| format!("at least {x}")).or(b.max.map(|x| format!("at most {x}"))).unwrap_or_default();
                ui.label(RichText::new(format!("{} wants {} {bound} here: it is {v:.0}", def.name, map_name(rules, gb, m))).small().color(BAD));
            }
        }
    }
    if let Some(f) = st.folk.filter(|_| on.cohorts) {
        ui.label(
            RichText::new(format!(
                "People: {:.0}% children, {:.0}% adults, {:.0}% elderly · schooling {:.0} (children {:.0}) · health {:.0}",
                f.ages[0] * 100.0,
                f.ages[1] * 100.0,
                f.ages[2] * 100.0,
                f.schooling[1],
                f.schooling[0],
                f.health
            ))
            .small(),
        )
        .on_hover_text("Schooling and health run from 0 to 100");
    }
    if on.commute && st.commute > 0.0 {
        let max = rules.commute.as_ref().map_or(60.0, |c| c.max);
        ui.label(RichText::new(format!("Commute: {:.0} minutes", st.commute)).small().color(if st.commute > max * 0.6 { WARN } else { Color32::LIGHT_GRAY }))
            .on_hover_text("The average trip of its workers (or, for a workplace, of its staff), with the traffic");
    }
}

/// A map's name: a layer's, or a society map's.
pub fn map_name(rules: &Ruleset, gb: &GlassBox, id: &str) -> String {
    if let Some(l) = rules.layer(id) {
        return rules.layers[l].name.clone();
    }
    gb.society_maps(rules).into_iter().find(|m| m.id == id).map_or_else(
        || match id {
            "people.schooling" => "schooling".into(),
            "people.health" => "health".into(),
            "people.commute" => "commute time".into(),
            _ => id.to_string(),
        },
        |m| m.name.to_lowercase(),
    )
}

/// Whether a requirement on a map holds at a tile, and its value (None: a
/// society map whose mechanic is off).
pub fn requirement(gb: &GlassBox, rules: &Ruleset, id: &str, i: usize, b: &opencity_core::rules::Bound) -> Option<(f32, bool)> {
    let v = gb.map_at(rules, id, i)?;
    Some((v, !(b.min.is_some_and(|m| v < m) || b.max.is_some_and(|m| v > m))))
}
