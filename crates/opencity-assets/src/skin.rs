//! Skin packs: re-dress the game for an era (historical maps) or a world
//! (fantasy maps) without touching the simulation.
//!
//! A skin lives in `<data>/skins/<id>/skin.toml` and is listed in
//! `<data>/skins/index.toml`. Any file placed under the skin folder with the
//! same relative path as a base asset (for example
//! `skins/renaissance/graphism/gui/road.png`) replaces it. See docs/SKINS.md.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{read_bytes, read_text, AssetError};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Applies {
    /// Inclusive year range, for cities imported with a date.
    pub years: Option<[i64; 2]>,
    /// World names (case-insensitive; `*` wildcards at either end).
    #[serde(default)]
    pub worlds: Vec<String>,
    /// Used for cities with neither a date nor a world (new modern cities).
    #[serde(default)]
    pub default: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    /// Background colour (RGB, 0..1).
    pub sky: [f32; 3],
    /// Multiplier applied to model and terrain colours.
    pub tint: [f32; 3],
    /// 1 keeps colours, 0 makes them grey.
    pub saturation: f32,
    /// Water plane colour (RGBA, 0..1).
    pub water: [f32; 4],
    /// UI accent and panel colours (RGB, 0..255).
    pub ui_accent: [u8; 3],
    pub ui_panel: [u8; 3],
    /// Show cars and trucks (people on foot and carts are always shown).
    pub vehicles: bool,
    /// An `.obj` model under `models/` (without the extension) drawn as
    /// the piers of bridges, two per tile over water, stretched from the
    /// bed to the deck; none draws plain columns.
    pub bridge_pier: Option<String>,
    /// A sky panorama (equirectangular image, path under the data
    /// directory) drawn behind the scene, lit by the hour and the weather;
    /// none keeps the plain `sky` colour.
    pub skybox: Option<String>,
    /// Smoke rising from power plants, incinerators and industry.
    pub smoke: bool,
    /// How streets are paved and dressed: the skin's `[roads]` table, or
    /// the defaults of its era (see [`RoadLook::for_era`]).
    #[serde(skip)]
    pub roads: RoadLook,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            sky: [0.45, 0.62, 0.85],
            tint: [1.0, 1.0, 1.0],
            saturation: 1.0,
            water: [0.15, 0.35, 0.75, 0.55],
            ui_accent: [52, 120, 200],
            ui_panel: [22, 26, 34],
            vehicles: true,
            bridge_pier: None,
            skybox: None,
            smoke: false,
            roads: RoadLook::default(),
        }
    }
}

/// What the carriageway of a road is paved with.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    /// Modern asphalt, with lane markings where the skin paints them.
    Asphalt,
    /// Roman *basolato*: polygonal slabs of dark basalt.
    Basalt,
    /// Rounded cobbles (river stones) laid in sand.
    Cobbles,
    /// Squared granite setts in rows (early modern and industrial towns).
    Setts,
    /// Packed earth with wheel ruts.
    Earth,
}

/// What lines a street on either side, between the carriageway and the plots.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Sidewalk {
    /// Concrete slabs behind a granite kerb.
    Concrete,
    /// Big stone flags behind a stone kerb.
    Flagstones,
    /// Roman *crepidines*: raised footways of limestone blocks.
    Crepido,
    /// None: the paving runs from house to house.
    None,
}

/// The road style of a skin (`[roads]` in `skin.toml`): surfaces, footways,
/// paint and street furniture. Every field is optional; missing ones take
/// the era's defaults ([`RoadLook::for_era`]).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct RoadLook {
    /// Streets (the `road` tool) and tram streets.
    pub street: Surface,
    /// Paved streets (the `paved_street` tool).
    pub paved_street: Surface,
    /// Dirt roads (the `dirt_road` tool).
    pub dirt_road: Surface,
    /// Footways of streets, tram streets and paved streets.
    pub sidewalk: Sidewalk,
    /// Lane lines, stop lines and zebra crossings on asphalt.
    pub markings: bool,
    /// Stepping stones across the carriageway (Roman streets).
    pub stepping_stones: bool,
    /// A gutter down the middle of the street (medieval *kennel*).
    pub gutter: bool,
    /// Street lamp, an `.obj` under `models/` without the extension
    /// (`kenney/city-roads/light-curved`); none: no lamps.
    pub lamp: Option<String>,
    /// Traffic light at busy junctions, an `.obj` under `models/`.
    pub traffic_light: Option<String>,
    /// Tree planted along tram streets, an `.obj` under `models/`.
    pub street_tree: Option<String>,
}

impl Default for RoadLook {
    fn default() -> Self {
        Self::modern()
    }
}

impl RoadLook {
    /// Asphalt with markings, concrete footways, lamps, traffic lights and trees.
    pub fn modern() -> Self {
        Self {
            street: Surface::Asphalt,
            paved_street: Surface::Setts,
            dirt_road: Surface::Earth,
            sidewalk: Sidewalk::Concrete,
            markings: true,
            stepping_stones: false,
            gutter: false,
            lamp: Some("kenney/city-roads/light-curved".into()),
            traffic_light: Some("kenney/city-roads/traffic-light".into()),
            street_tree: Some("kenney/nature/tree_default".into()),
        }
    }

    /// The road style of an era, by its name in `skin.toml` (`era`):
    /// Roman basalt and raised footways in antiquity, cobbles and a
    /// gutter in the Middle Ages (and fantasy worlds), cobbles and flags
    /// in the Renaissance, granite setts and gas lamps in the industrial
    /// age, asphalt otherwise.
    pub fn for_era(era: &str) -> Self {
        let era = era.to_lowercase();
        let has = |w: &str| era.contains(w);
        let past = |street, paved, sidewalk| Self {
            street,
            paved_street: paved,
            sidewalk,
            markings: false,
            lamp: None,
            traffic_light: None,
            street_tree: None,
            ..Self::modern()
        };
        if has("antiq") || has("roman") || has("classic") {
            Self { stepping_stones: true, ..past(Surface::Basalt, Surface::Basalt, Sidewalk::Crepido) }
        } else if has("fantasy") {
            Self { gutter: true, lamp: Some("kenney/fantasy-town/lantern".into()), ..past(Surface::Cobbles, Surface::Cobbles, Sidewalk::None) }
        } else if has("middle") || has("mediev") {
            Self { gutter: true, ..past(Surface::Cobbles, Surface::Cobbles, Sidewalk::None) }
        } else if has("renaiss") || has("early modern") {
            past(Surface::Setts, Surface::Cobbles, Sidewalk::Flagstones)
        } else if has("industr") {
            Self {
                lamp: Some("kenney/fantasy-town/lantern".into()),
                street_tree: Some("kenney/nature/tree_default".into()),
                ..past(Surface::Setts, Surface::Setts, Sidewalk::Flagstones)
            }
        } else {
            Self::modern()
        }
    }

    /// The surface a kind of road is paved with, by its id
    /// (`street`, `tram`, `paved_street`, `dirt_road`; highways are
    /// always asphalt and railways ballast).
    pub fn surface(&self, road_id: &str) -> Surface {
        match road_id {
            "street" | "tram" => self.street,
            "paved_street" => self.paved_street,
            "dirt_road" => self.dirt_road,
            _ => Surface::Asphalt,
        }
    }
}

/// `[roads]` as written in `skin.toml`: only the keys given, over the era's.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct RawRoads {
    street: Option<Surface>,
    paved_street: Option<Surface>,
    dirt_road: Option<Surface>,
    sidewalk: Option<Sidewalk>,
    markings: Option<bool>,
    stepping_stones: Option<bool>,
    gutter: Option<bool>,
    /// `""` turns the era's lamp off.
    lamp: Option<String>,
    traffic_light: Option<String>,
    street_tree: Option<String>,
}

impl RawRoads {
    fn over(self, mut base: RoadLook) -> RoadLook {
        let model = |v: Option<String>, base: Option<String>| match v {
            Some(s) if s.is_empty() => None,
            Some(s) => Some(s),
            None => base,
        };
        base.street = self.street.unwrap_or(base.street);
        base.paved_street = self.paved_street.unwrap_or(base.paved_street);
        base.dirt_road = self.dirt_road.unwrap_or(base.dirt_road);
        base.sidewalk = self.sidewalk.unwrap_or(base.sidewalk);
        base.markings = self.markings.unwrap_or(base.markings);
        base.stepping_stones = self.stepping_stones.unwrap_or(base.stepping_stones);
        base.gutter = self.gutter.unwrap_or(base.gutter);
        base.lamp = model(self.lamp, base.lamp);
        base.traffic_light = model(self.traffic_light, base.traffic_light);
        base.street_tree = model(self.street_tree, base.street_tree);
        base
    }
}

impl Look {
    /// Applies saturation and tint to a linear RGBA colour.
    pub fn apply(&self, c: [f32; 4]) -> [f32; 4] {
        let grey = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let mix = |v: f32, i: usize| ((grey + (v - grey) * self.saturation) * self.tint[i]).clamp(0.0, 1.0);
        [mix(c[0], 0), mix(c[1], 1), mix(c[2], 2), c[3]]
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct RawSkin {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    era: Option<String>,
    #[serde(default)]
    culture: Option<String>,
    #[serde(default)]
    applies: Applies,
    #[serde(default)]
    look: Look,
    /// Road style over the era's defaults.
    #[serde(default)]
    roads: Option<RawRoads>,
    /// Tool id -> display name.
    #[serde(default)]
    labels: BTreeMap<String, String>,
    /// Tool ids hidden in this skin.
    #[serde(default)]
    disabled_tools: Vec<String>,
    /// Graphic code -> model file (relative to the skin folder).
    #[serde(default)]
    models: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Era shown in the new-city dialog (e.g. "Antiquity"); defaults to the name.
    pub era: String,
    /// Culture within the era (e.g. "Romans"), if any.
    pub culture: Option<String>,
    pub applies: Applies,
    pub look: Look,
    pub labels: BTreeMap<String, String>,
    pub disabled_tools: Vec<String>,
    pub models: BTreeMap<u16, PathBuf>,
    /// Folder holding the skin's override files.
    pub dir: PathBuf,
}

#[derive(Deserialize)]
struct Index {
    skins: Vec<String>,
}

/// A skin model file, relative to the skin folder (the baked 0 A.D.
/// skins keep theirs in `<skin>/models/`). A `models/…` path the skin does
/// not have is shared art under the data directory (the Kenney kits).
fn model_path(data_dir: &Path, dir: &Path, file: &str) -> PathBuf {
    let own = dir.join(file);
    if file.starts_with("models/") && !own.exists() {
        data_dir.join(file)
    } else {
        own
    }
}

fn world_matches(pattern: &str, world: &str) -> bool {
    let (p, w) = (pattern.to_lowercase(), world.to_lowercase());
    match (p.strip_prefix('*'), p.strip_suffix('*')) {
        _ if p == "*" => true,
        (Some(rest), _) if rest.ends_with('*') => w.contains(rest.trim_end_matches('*')),
        (Some(rest), _) => w.ends_with(rest),
        (None, Some(rest)) => w.starts_with(rest),
        (None, None) => p == w,
    }
}

impl Skin {
    pub fn load(data_dir: &Path, id: &str) -> Result<Self, AssetError> {
        let dir = data_dir.join("skins").join(id);
        let path = dir.join("skin.toml");
        let raw: RawSkin = toml::from_str(&read_text(&path)?).map_err(|source| AssetError::Settings { path: path.clone(), source })?;
        let mut raw_models = raw.models;
        // Optional generated list (e.g. by tools/zeroad/bake_0ad.py).
        if let Ok(text) = read_text(&dir.join("models.toml")) {
            let generated: BTreeMap<String, String> = toml::from_str(&text).map_err(|source| AssetError::Settings { path: dir.join("models.toml"), source })?;
            raw_models.extend(generated);
        }
        let mut models = BTreeMap::new();
        for (code, file) in raw_models {
            // Art that is not baked/installed is simply not used.
            if read_bytes(&model_path(data_dir, &dir, &file)).is_err() {
                log::debug!("skin {id}: missing model {file}");
                continue;
            }
            let code = code.parse::<u16>().map_err(|_| AssetError::Parse { path: path.clone(), line: 0, message: format!("bad graphic code {code:?}") })?;
            models.insert(code, model_path(data_dir, &dir, &file));
        }
        let era = raw.era.unwrap_or_else(|| raw.name.clone());
        let mut look = raw.look;
        look.roads = raw.roads.unwrap_or_default().over(RoadLook::for_era(&era));
        Ok(Self {
            id: id.to_string(),
            era,
            culture: raw.culture,
            name: raw.name,
            description: raw.description,
            applies: raw.applies,
            look,
            labels: raw.labels,
            disabled_tools: raw.disabled_tools,
            models,
            dir,
        })
    }

    /// Skins listed in `<data>/skins/generated.toml` (written by art bakes,
    /// matched first) and `<data>/skins/index.toml`.
    pub fn load_all(data_dir: &Path) -> Vec<Self> {
        let mut out: Vec<Skin> = Vec::new();
        let mut generated = 0;
        for file in ["generated.toml", "index.toml"] {
            if file == "index.toml" {
                generated = out.len();
            }
            let Ok(text) = read_text(&data_dir.join("skins").join(file)) else { continue };
            let Ok(index) = toml::from_str::<Index>(&text) else {
                log::warn!("invalid skins/{file}");
                continue;
            };
            for id in index.skins {
                if out.iter().any(|s| s.id == id) {
                    continue;
                }
                match Skin::load(data_dir, &id) {
                    Ok(s) => out.push(s),
                    Err(e) => log::warn!("skin {id}: {e}"),
                }
            }
        }
        // Baked skins keep the tool list of their bake; newer tools (rail,
        // stations) that their era rules out come from its hand-made skin.
        for i in 0..generated {
            let Some(base) = out[generated..].iter().find(|b| !b.era.is_empty() && b.era == out[i].era) else { continue };
            let extra: Vec<String> = base.disabled_tools.iter().filter(|t| !out[i].disabled_tools.contains(t)).cloned().collect();
            out[i].disabled_tools.extend(extra);
        }
        out
    }

    /// Eras offered for new cities, oldest first (skins without dates last).
    pub fn eras(skins: &[Skin]) -> Vec<&str> {
        let mut eras: Vec<(&str, i64)> = Vec::new();
        for s in skins {
            let start = s.applies.years.map_or(i64::MAX, |y| y[0]);
            match eras.iter_mut().find(|(e, _)| *e == s.era) {
                Some(e) => e.1 = e.1.min(start),
                None => eras.push((&s.era, start)),
            }
        }
        eras.sort_by_key(|(_, start)| *start);
        eras.into_iter().map(|(e, _)| e).collect()
    }

    /// Picks the skin for a city: an explicit id, else a world match, else an era match.
    pub fn select<'a>(skins: &'a [Skin], explicit: Option<&str>, year: Option<i64>, world: Option<&str>) -> Option<&'a Skin> {
        if let Some(id) = explicit {
            return skins.iter().find(|s| s.id == id);
        }
        if let Some(w) = world {
            if let Some(s) = skins.iter().find(|s| s.applies.worlds.iter().any(|p| world_matches(p, w))) {
                return Some(s);
            }
        }
        match year {
            Some(y) => skins.iter().find(|s| s.applies.years.is_some_and(|[a, b]| (a..=b).contains(&y))),
            None if world.is_none() => skins.iter().find(|s| s.applies.default),
            None => None,
        }
    }

    /// The skin's version of a data file if it has one, else the base file.
    pub fn resolve(&self, data_dir: &Path, rel: &str) -> PathBuf {
        let own = self.dir.join(rel);
        if read_bytes(&own).is_ok() {
            own
        } else {
            data_dir.join(rel)
        }
    }

    pub fn label<'a>(&'a self, tool_id: &str, default: &'a str) -> &'a str {
        self.labels.get(tool_id).map(String::as_str).unwrap_or(default)
    }

    pub fn allows(&self, tool_id: &str) -> bool {
        !self.disabled_tools.iter().any(|t| t == tool_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    #[test]
    fn shipped_skins_load_and_select() {
        let skins = Skin::load_all(&data_dir());
        assert!(skins.len() >= 3);
        assert_eq!(Skin::select(&skins, None, Some(1600), None).map(|s| s.id.as_str()), Some("renaissance"));
        assert_eq!(Skin::select(&skins, None, Some(1890), None).map(|s| s.id.as_str()), Some("industrial"));
        // Modern dates and undated cities get the Kenney city kits.
        assert_eq!(Skin::select(&skins, None, Some(2020), None).map(|s| s.id.as_str()), Some("modern"));
        assert_eq!(Skin::select(&skins, None, None, None).map(|s| s.id.as_str()), Some("modern"));
        let modern = skins.iter().find(|s| s.id == "modern").unwrap();
        assert!(modern.models.len() >= 28, "missing Kenney models: {}", modern.models.len());
        assert!(modern.models.values().all(|p| p.extension().is_some_and(|e| e == "obj" || e == "compose")));
        assert_eq!(Skin::select(&skins, None, Some(1600), Some("Eldoria")).map(|s| s.id.as_str()), Some("fantasy"));
        assert_eq!(Skin::select(&skins, Some("industrial"), None, None).map(|s| s.id.as_str()), Some("industrial"));
        let r = Skin::select(&skins, None, Some(1600), None).unwrap();
        assert_eq!(r.label("coal_plant", "Coal plant"), "Watermill");
        assert!(!r.allows("nuclear_plant"));
    }

    #[test]
    fn eras_are_ordered_by_date() {
        let skins = Skin::load_all(&data_dir());
        let eras = Skin::eras(&skins);
        let pos = |e: &str| eras.iter().position(|x| *x == e).unwrap();
        assert!(pos("Antiquity") < pos("Renaissance"));
        assert!(pos("Renaissance") < pos("Industrial age"));
        assert_eq!(eras.last(), Some(&"Fantasy"));
    }

    #[test]
    fn baked_skin_models_live_in_the_skin_folder() {
        let data = std::env::temp_dir().join(format!("citysim-skin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let skin = data.join("skins/baked");
        std::fs::create_dir_all(skin.join("models")).unwrap();
        std::fs::write(skin.join("models/10.ac"), "AC3Db").unwrap();
        // The skin's own models/ wins; shared Kenney art is the fallback.
        assert_eq!(model_path(&data, &skin, "models/10.ac"), skin.join("models/10.ac"));
        assert_eq!(model_path(&data, &skin, "models/kenney/a.obj"), data.join("models/kenney/a.obj"));
        assert_eq!(model_path(&data, &skin, "house.ac"), skin.join("house.ac"));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn baked_skins_follow_their_era_tools() {
        let skins = Skin::load_all(&data_dir());
        for s in skins.iter().filter(|s| s.id.starts_with("antiquity-")) {
            assert!(!s.allows("rail") && !s.allows("highway"), "{} offers rail or highways", s.id);
            assert!(s.models.values().all(|p| p.is_file()), "{} has missing models", s.id);
        }
    }

    #[test]
    fn road_styles_follow_the_era() {
        let skins = Skin::load_all(&data_dir());
        let roads = |id: &str| skins.iter().find(|s| s.id == id).map(|s| s.look.roads.clone()).unwrap();
        assert_eq!(roads("modern").street, Surface::Asphalt);
        assert!(roads("modern").markings && roads("modern").lamp.is_some() && roads("modern").traffic_light.is_some());
        let rome = roads("antiquity");
        assert_eq!((rome.street, rome.paved_street, rome.sidewalk), (Surface::Basalt, Surface::Basalt, Sidewalk::Crepido));
        assert!(rome.stepping_stones && !rome.markings && rome.lamp.is_none());
        assert_eq!(roads("medieval").paved_street, Surface::Cobbles);
        assert!(roads("medieval").gutter);
        assert_eq!(roads("renaissance").sidewalk, Sidewalk::Flagstones);
        assert_eq!(roads("industrial").street, Surface::Setts);
        // Every furniture model a shipped skin names is there.
        for s in &skins {
            let r = &s.look.roads;
            for m in [&r.lamp, &r.traffic_light, &r.street_tree].into_iter().flatten() {
                assert!(data_dir().join(format!("models/{m}.obj")).is_file(), "{}: missing {m}", s.id);
            }
        }
    }

    #[test]
    fn road_table_overrides_the_era() {
        let raw: RawSkin =
            toml::from_str("name = \"X\"\nera = \"Antiquity\"\n[roads]\nstreet = \"cobbles\"\nlamp = \"kenney/fantasy-town/lantern\"\n").unwrap();
        let r = raw.roads.unwrap().over(RoadLook::for_era("Antiquity"));
        assert_eq!((r.street, r.sidewalk), (Surface::Cobbles, Sidewalk::Crepido));
        assert_eq!(r.lamp.as_deref(), Some("kenney/fantasy-town/lantern"));
        let off: RawRoads = toml::from_str("lamp = \"\"").unwrap();
        assert!(off.over(RoadLook::modern()).lamp.is_none());
        assert_eq!(RoadLook::modern().surface("dirt_road"), Surface::Earth);
    }

    #[test]
    fn wildcards() {
        assert!(world_matches("*", "anything"));
        assert!(world_matches("eldor*", "Eldoria"));
        assert!(world_matches("*ria", "Eldoria"));
        assert!(world_matches("*dor*", "Eldoria"));
        assert!(!world_matches("mordor", "Eldoria"));
    }

    #[test]
    fn look_desaturates_and_tints() {
        let look = Look { saturation: 0.0, tint: [1.0, 0.5, 1.0], ..Default::default() };
        let c = look.apply([1.0, 0.0, 0.0, 1.0]);
        assert!((c[0] - 0.299).abs() < 1e-4 && (c[1] - 0.1495).abs() < 1e-4);
    }
}
