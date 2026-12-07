//! The mechanics of 0.2.91 in the interface: demand by kind of industry
//! and business, the Rewards and deals window, the window of deals with
//! the neighbours, jails, fire and wear in the City panel, and what the
//! inspector says of a building's kind, its fire risk, its condition and
//! whether it is historic.

use egui_macroquad::egui::{self, Color32, RichText};
use opencity_core::deals::Stage;
use opencity_core::glassbox::GlassBox;
use opencity_core::rules::Ruleset;
use opencity_core::City;

use crate::region::RegionSession;
use crate::ui_egui::Command;

const WARN: Color32 = Color32::from_rgb(240, 160, 80);
const GOOD: Color32 = Color32::from_rgb(120, 210, 130);

fn colour(c: [f32; 3]) -> Color32 {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgb(b(c[0]), b(c[1]), b(c[2]))
}

fn money(v: i64) -> String {
    let digits = v.abs().to_string();
    let mut s = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            s.push(',');
        }
        s.push(c);
    }
    format!("{}${s}", if v < 0 { "-" } else { "" })
}

/// Demand by kind of industry and business, with the cap each meets.
pub fn kinds_demand(ui: &mut egui::Ui, gb: &GlassBox, rules: &Ruleset) {
    if !gb.on(rules).branches || rules.branches.is_empty() {
        return;
    }
    let max = (0..rules.branches.len()).map(|b| gb.branch_wants(b)).fold(1.0f32, f32::max);
    let s = &gb.society.stats;
    for (zi, z) in rules.zones.iter().enumerate() {
        let mine = rules.branches_of(zi);
        if mine.is_empty() {
            continue;
        }
        ui.label(RichText::new(format!("{} by kind", z.name)).strong());
        for b in mine {
            let def = &rules.branches[b];
            let d = gb.branch_wants(b);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("  {}", def.name)).small().color(colour(def.colour))).on_hover_text(&def.description);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{d:.1} · {}", s.branch_buildings.get(b).copied().unwrap_or(0))).small().monospace())
                        .on_hover_text("Demand · buildings standing");
                });
            });
            ui.add(egui::ProgressBar::new((d / max).clamp(0.0, 1.0)).fill(colour(def.colour)).desired_height(5.0));
            if let Some(st) = gb.society.branch_caps.get(b).filter(|st| st.factor < 0.999) {
                if let Some(cap) = st.cap.and_then(|k| rules.caps.get(k)) {
                    let hover = if cap.advice.is_empty() { cap.name.clone() } else { cap.advice.clone() };
                    ui.label(RichText::new(format!("  capped: {} ({:.0}/{:.0})", cap.name, st.size, st.limit)).small().color(WARN)).on_hover_text(hover);
                }
            }
        }
    }
    if s.turned > 0 {
        ui.label(RichText::new(format!("{} buildings turned to another kind so far", s.turned)).small().color(Color32::GRAY));
    }
}

/// Jails, fire risk and the wear of utilities, for the City panel.
pub fn upkeep(ui: &mut egui::Ui, city: &City, gb: &GlassBox, rules: &Ruleset, out: &mut Vec<Command>) {
    let on = gb.on(rules);
    egui::Grid::new("upkeep").num_columns(2).show(ui, |ui| {
        if on.jails && rules.jails.is_some() {
            let full = if gb.civic.cells > 0.0 { gb.civic.held / gb.civic.cells } else { 0.0 };
            ui.label("Jails").on_hover_text("Criminals the police hold, against the cells of police stations, courthouses and prisons");
            ui.label(RichText::new(format!("{:.0} / {:.0} cells", gb.civic.held, gb.civic.cells)).monospace().color(if full > 0.8 {
                WARN
            } else {
                Color32::LIGHT_GRAY
            }));
            ui.end_row();
            ui.label("Police strength")
                .on_hover_text("Full jails make the police less effective against crime: build a police station, a courthouse, or sign for a prison");
            ui.label(RichText::new(format!("{:.0}%", gb.civic.police * 100.0)).monospace().color(if gb.civic.police < 0.95 {
                WARN
            } else {
                Color32::LIGHT_GRAY
            }));
            ui.end_row();
        }
        if on.fire && rules.fire_risk.is_some() {
            ui.label("Fire risk").on_hover_text(
                "The mean risk of the buildings (1: a new house); older, bigger and dirtier buildings burn more easily. View > Data layer > Fire risk",
            );
            ui.label(RichText::new(format!("{:.2}", gb.civic.fire)).monospace().color(if gb.civic.fire > 2.0 { WARN } else { Color32::LIGHT_GRAY }));
            ui.end_row();
        }
        if on.ageing && rules.ageing.is_some() {
            let warn = rules.ageing.as_ref().map_or(0.75, |a| a.warn);
            let worn = city.worn_utilities(0.95);
            if worn.is_empty() {
                ui.label("Utilities").on_hover_text("Power plants, pumps and works wear and make less (View > Data layer > Wear of utilities)");
                ui.label(RichText::new("as new").monospace().color(Color32::LIGHT_GRAY));
                ui.end_row();
            }
            // Each worn plant, pump or works, worst first, with its button.
            for u in worn.iter().take(6) {
                ui.label(&u.name).on_hover_text("Worn: it makes less. Refurbish it, or pull it down and build a new one");
                ui.horizontal(|ui| {
                    let text = format!("{:.0}% · makes {:.0}%", u.condition * 100.0, u.output * 100.0);
                    ui.label(RichText::new(text).monospace().color(if u.condition <= warn { WARN } else { Color32::LIGHT_GRAY }));
                    if ui.small_button("Show").clicked() {
                        out.push(Command::Inspect(u.at));
                    }
                    if ui.small_button(format!("Refurbish ({})", money(u.cost as i64))).clicked() {
                        out.push(Command::Refurbish(u.at));
                    }
                });
                ui.end_row();
            }
            if worn.len() > 6 {
                ui.label("");
                ui.label(RichText::new(format!("and {} more", worn.len() - 6)).small().color(Color32::GRAY));
                ui.end_row();
            }
            if let Some((cost, c)) = city.mains_cost() {
                ui.label("Water mains").on_hover_text("Worn mains leak: less water reaches the buildings");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{:.0}%", c * 100.0)).monospace().color(if c <= warn { WARN } else { Color32::LIGHT_GRAY }));
                    if c < 0.9 && ui.small_button(format!("Renew ({})", money(cost as i64))).clicked() {
                        out.push(Command::RenewMains);
                    }
                });
                ui.end_row();
            }
        }
        if on.preservation && rules.preservation.is_some() {
            let n = gb.units.values().filter(|u| u.historic).count();
            ui.label("Historic buildings").on_hover_text("Marked from their inspector: never redeveloped, and the land around is worth more");
            ui.label(RichText::new(n.to_string()).monospace());
            ui.end_row();
        }
    });
}

/// What the inspector says of a building under the mechanics of 0.2.91.
pub fn unit(ui: &mut egui::Ui, city: &City, gb: &GlassBox, rules: &Ruleset, origin: (u32, u32), out: &mut Vec<Command>) {
    let on = gb.on(rules);
    let width = city.width();
    let key = origin.1 * width + origin.0;
    let Some(st) = gb.units.get(&key) else { return };
    let Some(s) = city.layer.structure_at(origin.0, origin.1) else { return };
    if let Some(b) = gb.branch_at(rules, origin.0, origin.1, width) {
        let def = &rules.branches[b];
        ui.horizontal_wrapped(|ui| {
            ui.label("Kind:");
            ui.label(RichText::new(&def.name).strong().color(colour(def.colour))).on_hover_text(&def.description);
            if st.branch_drift > 0 {
                ui.label(RichText::new("another kind wants the place").small().color(WARN))
                    .on_hover_text("A few more checks and it turns over to the kind that wants the place more");
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Desirability").small());
            for k in rules.branches_of(rules.zones.iter().position(|z| z.id == def.zone).unwrap_or(0)) {
                let d = &rules.branches[k];
                let v = gb.branch_desire(k, key as usize);
                let fits = gb.branch_fits(rules, k, key as usize);
                let text = RichText::new(format!("{} {:.0}", d.name, v * 100.0)).small().color(if fits { colour(d.colour) } else { Color32::GRAY });
                let r = ui.label(if k == b { text.strong() } else { text });
                if !fits {
                    r.on_hover_text("Its conditions do not hold here");
                }
            }
        });
    }
    if on.fire && rules.fire_risk.is_some() && s.code.is_zone() {
        let risk = gb.fire_risk(rules, s.unit.unwrap_or(0) as usize, s.level, key);
        ui.label(RichText::new(format!("Fire risk {risk:.2} (1: a new house)")).small().color(if risk > 2.0 { WARN } else { Color32::LIGHT_GRAY }))
            .on_hover_text("Older, bigger and dirtier buildings burn more easily; fire coverage takes some of the risk away");
    }
    if let Some((cost, c)) = city.refurbish_cost(origin.0, origin.1) {
        let loss = rules.ageing.as_ref().map_or(0.5, |a| a.loss);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Condition {:.0}% · works at {:.0}%", c * 100.0, (1.0 - loss * (1.0 - c)) * 100.0)).small().color(if c < 0.6 {
                WARN
            } else {
                Color32::LIGHT_GRAY
            }));
            if c < 0.95
                && ui
                    .small_button(format!("Refurbish ({})", money(cost as i64)))
                    .on_hover_text("As good as new. Or pull it down and build a new one.")
                    .clicked()
            {
                out.push(Command::Refurbish(origin));
            }
        });
    }
    if on.preservation && s.code.is_zone() && s.unit.is_some() {
        if let Some(p) = &rules.preservation {
            ui.horizontal_wrapped(|ui| {
                if st.historic {
                    ui.label(RichText::new("🏛 Historic: never redeveloped").small().color(Color32::from_rgb(220, 190, 120)));
                    if ui.small_button("Lift").on_hover_text("It may be redeveloped again").clicked() {
                        out.push(Command::SetHistoric(origin, false));
                    }
                } else {
                    let (sw, sl) = s.size(city.footprints());
                    let cost = p.cost * sw * sl;
                    if ui
                        .small_button(format!("🏛 Mark historic ({})", money(cost as i64)))
                        .on_hover_text("It keeps its look and its class for good (it no longer grows), and the land around is worth more")
                        .clicked()
                    {
                        out.push(Command::SetHistoric(origin, true));
                    }
                }
            });
        }
    }
    if let Some(d) = rules.business.iter().find(|d| rules.unit(&d.unit) == s.unit.map(|u| u as usize)) {
        if gb.rewards.signed.iter().any(|x| x.id == d.id && x.at == Some(origin)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Business deal: {} a month. {}", money(d.monthly), d.downside)).small());
                let penalty = (d.monthly as f32 * d.penalty).round() as i64;
                if ui.small_button(format!("End it ({})", money(penalty))).clicked() {
                    out.push(Command::EndDeal(d.id.clone()));
                }
            });
        }
    }
    // A home: follow one of its people through the day.
    let home = rules.population.as_deref().is_some_and(|p| rules.units[s.unit.unwrap_or(0) as usize].produce.contains_key(p));
    if home && ui.small_button("👤 Follow a resident").on_hover_text("Pick someone who lives here and follow their day").clicked() {
        out.push(Command::Follow(Some((origin, 0))));
    }
}

/// The Rewards and deals window: rewards earned, close and how to earn
/// them; business deals signed, to place and to end.
pub fn rewards_window(ctx: &egui::Context, open: &mut bool, city: &City, out: &mut Vec<Command>) {
    egui::Window::new("Rewards and deals").open(open).default_width(400.0).default_pos([260.0, 90.0]).resizable(true).show(ctx, |ui| {
        if !city.rewards_on() {
            ui.label("This city plays without rewards and business deals (⚙ Mechanics).");
            return;
        }
        ui.label(RichText::new("Buildings the city earns by how it does. Once earned, build them here; the news says when.").small());
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let mut rewards = city.rewards();
            // Earned first, then the closest.
            rewards.sort_by(|a, b| b.earned.cmp(&a.earned).then(b.share.total_cmp(&a.share)));
            for p in &rewards {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let state = if p.built >= p.limit {
                        RichText::new("✔ built").color(GOOD)
                    } else if p.earned {
                        RichText::new("★ earned").color(Color32::from_rgb(250, 210, 100))
                    } else {
                        RichText::new(format!("{:.0}% of the way", p.share * 100.0)).color(Color32::GRAY)
                    };
                    ui.label(RichText::new(&p.name).strong()).on_hover_text(&p.description);
                    ui.label(state.small());
                    if p.earned && p.built < p.limit {
                        let cost = city.landmark_for(&p.id).map_or(0, |x| x.1);
                        if ui.button(format!("Build ({})", money(cost as i64))).on_hover_text("Pick a spot on the map").clicked() {
                            out.push(Command::PickLandmark(p.id.clone()));
                        }
                    }
                });
                if !p.earned {
                    ui.add(egui::ProgressBar::new(p.share).desired_height(4.0));
                    for (what, have, need, met) in &p.conditions {
                        let text = if what == "Approval %" || what == "Schooling" {
                            format!("{what}: {have:.0} of {need:.0}")
                        } else {
                            format!("{what}: {} of {}", *have as i64, *need as i64)
                        };
                        ui.label(RichText::new(format!("{} {text}", if *met { "✔" } else { "·" })).small().color(if *met { GOOD } else { Color32::LIGHT_GRAY }));
                    }
                } else {
                    ui.label(RichText::new(&p.description).small().italics());
                }
            }
            ui.separator();
            ui.label(RichText::new("Business deals").strong());
            ui.label(RichText::new("Offered by events: money every month for a building nobody wants next door. It pays while it stands; ending it early, or pulling it down, costs a penalty.").small());
            let deals = city.business_deals();
            if deals.is_empty() {
                ui.label(RichText::new("None signed.").small().color(Color32::GRAY));
            }
            for d in deals {
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&d.name).strong()).on_hover_text(&d.description);
                    ui.label(RichText::new(format!("{} a month", money(d.monthly))).small().color(GOOD));
                    match (d.at, d.place_left) {
                        (None, Some(left)) => {
                            if ui.button("Place it").on_hover_text("Pick a spot on the map; the company pays for it").clicked() {
                                out.push(Command::PickLandmark(d.id.clone()));
                            }
                            ui.label(RichText::new(format!("within {left} months, or the offer lapses")).small().color(WARN));
                        }
                        (Some(at), _) => {
                            if ui.small_button("Show").clicked() {
                                out.push(Command::Inspect(at));
                            }
                            ui.label(RichText::new(format!("paid {} in {} months", money(d.paid), d.months)).small());
                            if ui.small_button(format!("End it ({})", money(d.penalty))).clicked() {
                                out.push(Command::EndDeal(d.id.clone()));
                            }
                        }
                        _ => {}
                    }
                });
                ui.label(RichText::new(format!("Downside: {}", d.downside)).small().color(WARN));
            }
            if let Some(gb) = &city.glassbox {
                for (id, how) in gb.rewards.ended.iter().rev().take(5) {
                    let name = city.rules().and_then(|r| r.business_deal(id)).map_or(id.clone(), |d| d.name.clone());
                    ui.label(RichText::new(format!("{name}: {how}")).small().color(Color32::GRAY));
                }
            }
        });
    });
}

/// What the player fills in to offer a deal to a neighbour.
#[derive(Clone, Debug)]
pub struct DealForm {
    pub to: Option<[u32; 2]>,
    pub sells: bool,
    pub resource: String,
    pub amount: f32,
    pub fee: i64,
    pub months: u32,
}

impl Default for DealForm {
    fn default() -> Self {
        Self { to: None, sells: true, resource: String::new(), amount: 20.0, fee: 0, months: 12 }
    }
}

/// An offer, an acceptance, a refusal or a cancellation of a deal.
#[derive(Clone, Debug, PartialEq)]
pub enum DealCmd {
    Offer { to: [u32; 2], resource: String, amount: f32, fee: i64, months: u32, sells: bool },
    Accept(u32),
    Decline(u32),
    Cancel(u32),
}

/// The window of deals with the neighbours (in a region).
pub fn deals_window(ctx: &egui::Context, open: &mut bool, r: &RegionSession, city: &City, form: &mut DealForm, out: &mut Vec<Command>) {
    egui::Window::new("Deals with the neighbours").open(open).default_width(440.0).default_pos([240.0, 100.0]).resizable(true).show(ctx, |ui| {
        let (Some(slot), Some(rules)) = (r.slot, city.rules()) else {
            ui.label("Open a town of the region first.");
            return;
        };
        let Some(d) = rules.neighbour_deals.as_ref() else {
            ui.label("These rules have no deals between towns.");
            return;
        };
        if !city.deals_on() {
            ui.label("This town plays without deals with the neighbours (⚙ Mechanics).");
            return;
        }
        let gb = city.glassbox.as_ref().unwrap();
        let name_of = |s: [u32; 2]| r.region.city(s).map_or_else(|| format!("{},{}", s[0], s[1]), |c| c.name.clone());
        let res_name = |id: &str| rules.resource(id).map_or(id.to_string(), |i| rules.resources[i].name.clone());
        ui.label(RichText::new("Sell power, water or rubbish disposal to a neighbour, or buy them, monthly, through a crossing of the border: a power line, a water main or a road. A seller that falls short pays a penalty, and loses the deal after a few months of it; cancelling costs a fee.").small());
        // What we have and lack, and the neighbours.
        egui::Grid::new("deal_res").num_columns(3).show(ui, |ui| {
            ui.label("");
            ui.label(RichText::new("to spare").small().color(Color32::GRAY));
            ui.label(RichText::new("lacking").small().color(Color32::GRAY));
            ui.end_row();
            for id in &d.resources {
                let Some(i) = rules.resource(id) else { continue };
                ui.label(res_name(id));
                ui.label(RichText::new(format!("{:.0}", gb.surplus.get(i).copied().unwrap_or(0.0))).monospace());
                ui.label(RichText::new(format!("{:.0}", gb.deficit.get(i).copied().unwrap_or(0.0))).monospace());
                ui.end_row();
            }
        });
        let neighbours: Vec<[u32; 2]> = (0..4).filter_map(|side| r.region.neighbour(slot, side).map(|c| c.slot)).collect();
        if neighbours.is_empty() {
            ui.label(RichText::new("No neighbour has been founded yet.").color(Color32::GRAY));
        }
        for n in &neighbours {
            let c = r.region.city(*n).unwrap();
            let side = opencity_core::deals::side_towards(slot, *n).unwrap_or(0);
            let links: Vec<String> = city.crossings().iter().filter(|x| x.side == side && c.crossings.iter().any(|o| x.joins(o))).map(|x| x.what()).collect();
            let goods: Vec<String> = d.resources.iter().map(|id| format!("{} {:.0}/{:.0}", res_name(id), c.surplus.get(id).copied().unwrap_or(0.0), c.deficit.get(id).copied().unwrap_or(0.0))).collect();
            ui.label(RichText::new(format!("{}{}: {}", c.name, c.player.as_ref().map_or(String::new(), |p| format!(" (👤 {p})")), if links.is_empty() { "no crossing joins us".to_string() } else { links.join(", ") })).small())
                .on_hover_text(format!("Spare/lacking: {}", goods.join(" · ")));
        }
        ui.separator();
        // An offer.
        ui.label(RichText::new("Offer a deal").strong());
        if form.to.is_none_or(|t| !neighbours.contains(&t)) {
            form.to = neighbours.first().copied();
        }
        if !d.resources.contains(&form.resource) {
            form.resource = d.resources.first().cloned().unwrap_or_default();
        }
        if let Some(to) = form.to {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("deal_to").selected_text(name_of(to)).show_ui(ui, |ui| {
                    for n in &neighbours {
                        ui.selectable_value(&mut form.to, Some(*n), name_of(*n));
                    }
                });
                ui.selectable_value(&mut form.sells, true, "we sell");
                ui.selectable_value(&mut form.sells, false, "we buy");
                egui::ComboBox::from_id_salt("deal_res").selected_text(res_name(&form.resource)).show_ui(ui, |ui| {
                    for id in &d.resources {
                        ui.selectable_value(&mut form.resource, id.clone(), res_name(id));
                    }
                });
            });
            let fair = (rules.deal_price(&form.resource) * form.amount * city.ticks_a_month()).round() as i64;
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut form.amount).range(1.0..=5000.0).speed(1.0).suffix(" a tick"));
                ui.add(egui::DragValue::new(&mut form.fee).range(0..=1_000_000).speed(5.0).prefix("$").suffix(" a month"));
                if ui.small_button(format!("fair: {}", money(fair))).on_hover_text("What the amount is worth at the usual price").clicked() {
                    form.fee = fair;
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut form.months).range(0..=240).suffix(" months"));
                ui.label(RichText::new(if form.months == 0 { "(until cancelled)" } else { "" }).small());
                if ui.button("Offer").clicked() {
                    out.push(Command::Deal(DealCmd::Offer {
                        to,
                        resource: form.resource.clone(),
                        amount: form.amount,
                        fee: form.fee,
                        months: form.months,
                        sells: form.sells,
                    }));
                }
            });
        }
        ui.separator();
        let mine = r.region.deals_of(slot);
        if mine.is_empty() {
            ui.label(RichText::new("No deals yet.").small().color(Color32::GRAY));
        }
        for c in mine {
            let partner = name_of(c.partner(slot));
            let what = format!(
                "{} {} {:.0} {} a tick for {} a month{}",
                if c.seller == slot { "We sell" } else { "We buy" },
                if c.seller == slot { "to" } else { "from" },
                c.amount,
                res_name(&c.resource).to_lowercase(),
                money(c.fee),
                if c.months > 0 { format!(", {} months", c.months) } else { String::new() }
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{partner}:")).strong());
                ui.label(RichText::new(what).small());
                match &c.stage {
                    Stage::Offered { by } if *by == slot => {
                        ui.label(RichText::new("waiting for an answer").small().color(Color32::GRAY));
                        if ui.small_button("Withdraw").clicked() {
                            out.push(Command::Deal(DealCmd::Decline(c.id)));
                        }
                    }
                    Stage::Offered { .. } => {
                        if ui.small_button("Accept").clicked() {
                            out.push(Command::Deal(DealCmd::Accept(c.id)));
                        }
                        if ui.small_button("Decline").clicked() {
                            out.push(Command::Deal(DealCmd::Decline(c.id)));
                        }
                    }
                    Stage::Active => {
                        let state = format!("{} months · last delivered {:.0}%{}", c.age, c.delivered * 100.0, if c.short > 0 { format!(" · short {} months", c.short) } else { String::new() });
                        ui.label(RichText::new(state).small().color(if c.short > 0 { WARN } else { GOOD }));
                        let fee = (c.fee as f32 * d.break_fee).round() as i64;
                        if ui.small_button(format!("Cancel ({})", money(fee))).clicked() {
                            out.push(Command::Deal(DealCmd::Cancel(c.id)));
                        }
                    }
                    Stage::Ended { .. } => {}
                }
            });
        }
        let ended: Vec<String> = r
            .region
            .contracts
            .iter()
            .filter(|c| c.involves(slot))
            .filter_map(|c| match &c.stage {
                Stage::Ended { why } => Some(format!("{} with {}: {why}", res_name(&c.resource), name_of(c.partner(slot)))),
                _ => None,
            })
            .collect();
        for e in ended.iter().rev().take(4) {
            ui.label(RichText::new(e).small().color(Color32::GRAY));
        }
    });
}
