//! OpenCity: the game.

#[cfg(not(target_os = "android"))]
mod affairsui;
mod audio;
#[cfg(not(target_os = "android"))]
mod bake;
#[cfg(not(target_os = "android"))]
mod budget;
#[cfg(not(target_os = "android"))]
mod businessui;
mod camera;
#[cfg(not(target_os = "android"))]
mod districtsui;
#[cfg(not(target_os = "android"))]
mod election;
mod flows;
mod goalsui;
mod gpu;
#[cfg(not(target_os = "android"))]
mod graphs;
mod holding;
#[cfg(not(target_os = "android"))]
mod holdingui;
mod kitview;
#[cfg(not(target_os = "android"))]
mod network;
mod news;
#[cfg(not(target_os = "android"))]
mod policies;
mod region;
#[cfg(not(target_os = "android"))]
mod regionui;
mod render;
#[cfg(not(target_os = "android"))]
mod research;
#[cfg(not(target_os = "android"))]
mod residentui;
mod roadart;
mod roads;
#[cfg(not(target_os = "android"))]
mod routesui;
#[cfg(not(target_os = "android"))]
mod rulesedit;
#[cfg(not(target_os = "android"))]
mod societyui;
mod ui;
#[cfg(not(target_os = "android"))]
mod ui_egui;
mod vehicles;
#[cfg(target_arch = "wasm32")]
mod web;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use clap::Parser;
use macroquad::prelude::*;
use opencity_assets::settings::RoadDetail;
use opencity_assets::{find_data_dir, Catalog, Settings, Skin};
use opencity_core::{save, scenario, BuildingLayer, City, Speed, Terrain, Tool};

use crate::audio::Audio;
use crate::camera::OrbitCamera;
use crate::render::{pick_tile, Renderer};
use crate::ui::{Action, MenuItem, Ui};

#[derive(Parser, Debug, Clone)]
#[command(version, about = "OpenCity, a 3D city simulation")]
struct Args {
    /// Data directory (the one containing graphism.conf).
    #[arg(long, env = "OPENCITY_DATA")]
    data_dir: Option<PathBuf>,
    /// Settings file (default: ~/.config/opencity/settings.toml).
    #[arg(long)]
    config: Option<PathBuf>,
    /// Open a saved city.
    #[arg(long)]
    load: Option<PathBuf>,
    /// Build the city from GeoJSON / Overpass JSON (OpenFantasyMap, OpenHistoryMap, OSM).
    #[arg(long)]
    geojson: Option<PathBuf>,
    /// Tag mapping rules for --geojson (TOML).
    #[arg(long, requires = "geojson")]
    rules: Option<PathBuf>,
    /// With --geojson: the date to rebuild (YYYY[-MM[-DD]]).
    #[arg(long, requires = "geojson")]
    date: Option<String>,
    /// With --geojson: metres (or map units) per tile.
    #[arg(long, requires = "geojson")]
    units_per_tile: Option<f64>,
    /// Override the map seed for new cities.
    #[arg(long)]
    seed: Option<u64>,
    /// Lay out a demo town on the new city.
    #[arg(long)]
    demo: bool,
    /// Simulate this many years before showing the city.
    #[arg(long, default_value_t = 0)]
    simulate_years: u32,
    /// Disable sound effects.
    #[arg(long)]
    no_audio: bool,
    /// Render a few frames, save a PNG screenshot and exit.
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// GlassBox game rules for a new city (e.g. "glassbox"); default: classic OpenCity rules.
    #[arg(long)]
    game_rules: Option<String>,
    /// With --game-rules: play the new city in city builder mode (plots
    /// start as tents and grow as far as their needs are met).
    #[arg(long, requires = "game_rules")]
    builder: bool,
    /// Draw this GlassBox map layer over the city (screenshots).
    #[arg(long, hide = true)]
    overlay: Option<String>,
    /// Skin to use (default: chosen from the city's era or world).
    #[arg(long)]
    skin: Option<String>,
    /// With --geojson: the fantasy world the map belongs to (selects world skins).
    #[arg(long, requires = "geojson")]
    world: Option<String>,
    /// Render this many frames, print the average frame time and exit.
    #[arg(long)]
    bench_frames: Option<u32>,
    /// Open the new-city dialog with this skin preselected (screenshots, docs).
    #[arg(long, hide = true)]
    show_new_city: Option<String>,
    /// Open the GlassBox graphs on this preset (screenshots, docs).
    #[arg(long, hide = true)]
    show_graphs: Option<String>,
    /// Open the rules editor on the city's rules: a building, resource or
    /// network id shows it in the graph; `text` shows the text (screenshots, docs).
    #[arg(long, hide = true)]
    show_rules: Option<String>,
    /// Open a sidebar submenu, e.g. "water" (screenshots, docs).
    #[arg(long, hide = true)]
    show_tools: Option<String>,
    /// Show the resource network and its panel (screenshots, docs).
    #[arg(long, hide = true)]
    show_network: bool,
    /// Show the pipes underground (screenshots, docs).
    #[arg(long, hide = true)]
    underground: bool,
    /// Open the research window with nothing researched, researching this project (screenshots, docs).
    #[arg(long, hide = true)]
    show_research: Option<String>,
    /// Open the policy window (screenshots, docs).
    #[arg(long, hide = true)]
    show_policies: bool,
    /// Open the news window (screenshots, docs).
    #[arg(long, hide = true)]
    show_news: bool,
    /// Open the mechanics window (screenshots, docs).
    #[arg(long, hide = true)]
    show_mechanics: bool,
    /// Open the Rewards and deals window (screenshots, docs).
    #[arg(long, hide = true)]
    show_rewards: bool,
    /// Open the window of deals with the neighbours (screenshots, docs).
    #[arg(long, hide = true)]
    show_deals: bool,
    /// Follow a resident of the home at this tile, "x,y" (screenshots, docs).
    #[arg(long, hide = true)]
    follow: Option<String>,
    /// Mechanics to play with: default (a new city's: all but ageing), all,
    /// none, or a list of classes, caps, commute, cohorts, branches, deals,
    /// rewards, jails, fire, ageing, preservation. A loaded city keeps its
    /// own unless this is given.
    #[arg(long, value_parser = opencity_core::society::Mechanics::parse)]
    mechanics: Option<opencity_core::society::Mechanics>,
    /// Open the routes window on the first route (screenshots, docs).
    #[arg(long, hide = true)]
    show_routes: bool,
    /// Open the election window (screenshots, docs).
    #[arg(long, hide = true)]
    show_election: bool,
    /// Open the neighbourhoods window (screenshots, docs).
    #[arg(long, hide = true)]
    show_neighbourhoods: bool,
    /// Make an event of the rules happen when the city opens, by its id
    /// (`--event government_falls`): for a game this city is part of.
    #[arg(long, value_name = "ID")]
    event: Option<String>,
    /// Set the hour of day (screenshots, docs).
    #[arg(long, hide = true)]
    at_hour: Option<f32>,
    /// Set the weather: clear, cloudy, rain, storm, snow (screenshots, docs).
    #[arg(long, hide = true)]
    weather: Option<String>,
    /// Set the month, 1-12 (screenshots, docs).
    #[arg(long, hide = true)]
    month: Option<u32>,
    /// Join a region server at this URL (with --player and --slot x,y).
    #[arg(long)]
    join: Option<String>,
    #[arg(long, default_value = "player")]
    player: String,
    #[arg(long, default_value = "0,0")]
    slot: String,
    /// Run a city for OpenTactics: its holding link
    /// (`https://…/citysim/play/#holding=…`), the part from `#holding=`, or
    /// a file holding either (or the link's JSON). The city is kept in its
    /// own save and carries on when a newer link comes.
    #[arg(long, value_name = "LINK")]
    holding: Option<String>,
    /// Start a scenario by id (see assets/scenarios).
    #[arg(long)]
    scenario: Option<String>,
    /// Play a pack (assets/packs/<id>.toml): its scenario with a skin and
    /// rules that cannot be changed. A pack.toml in the data folder does
    /// the same at every launch.
    #[arg(long)]
    pack: Option<String>,
    /// Play a region: open the folder (or its region.json), or create a
    /// 3×3 region of 64-tile maps there with the rules of --game-rules.
    #[arg(long)]
    region: Option<PathBuf>,
    /// Inspect this tile at start, "x,y" (screenshots, docs).
    #[arg(long, hide = true)]
    inspect: Option<String>,
    /// Look at the --inspect tile from this distance in tiles (screenshots, docs).
    #[arg(long, hide = true, requires = "inspect")]
    zoom: Option<f32>,
    /// Run scripts/bake-0ad.sh now, even if it ran before.
    #[arg(long)]
    bake_0ad: bool,
    /// Do not install the 0 A.D. art automatically on first launch.
    #[arg(long, conflicts_with = "bake_0ad")]
    no_auto_bake: bool,
    /// Use the classic interface made of the original OpenCity artwork.
    #[arg(long)]
    classic_ui: bool,
    /// Street detail: full (kerbs, markings, lamps, traffic lights, trees),
    /// simple (no furniture, smaller textures) or classic (OpenCity's road
    /// pieces). Default: the last choice in View > Streets, else
    /// `[graphics] roads` in the settings.
    #[arg(long, value_parser = parse_road_detail)]
    roads: Option<RoadDetail>,
    /// Point the camera at this tile, "x,y[,distance[,turn°[,tilt°]]]" (screenshots, docs).
    #[arg(long, hide = true)]
    look_at: Option<String>,
    /// Draw no interface (screenshots, docs).
    #[arg(long, hide = true)]
    no_ui: bool,
    /// Size of the interface (1 is the usual; phones pick a larger one by themselves).
    #[arg(long)]
    ui_scale: Option<f32>,
    /// Window size override, e.g. 1280x800.
    #[arg(long, value_parser = parse_size)]
    size: Option<(u32, u32)>,
    /// In ancient towns, draw the homes and shops between the streets as
    /// Roman blocks built from the Roman kit pack (docs/ROMAN.md). Without
    /// the pack nothing changes. Default: `[graphics] roman_blocks` in the
    /// settings.
    #[arg(long)]
    roman_blocks: bool,
    /// The Roman kit pack (default: kits/roman.kit in the data folder,
    /// then dist/kits/roman.kit beside it, where tools/roman-pack.py
    /// writes it). In the browser it is an address to download the pack
    /// from instead of packs.fantasymaps.org.
    #[arg(long, value_name = "FILE", env = "CITYSIM_ROMAN_KIT")]
    roman_kit: Option<PathBuf>,
    /// Draw the Roman blocks with a plain box for every module of the
    /// kit: needs no pack.
    #[arg(long, conflicts_with = "roman_kit")]
    roman_boxes: bool,
    /// Lay out a small Roman town to look at the blocks: the ancient
    /// skin, and Roman blocks if the pack is there (or --roman-boxes).
    #[arg(long, conflicts_with_all = ["demo", "load", "geojson", "scenario", "pack", "region"])]
    roman_demo: bool,
}

/// The Roman kit pack, if one is installed: the file named on the command
/// line, or `kits/roman.kit` in the data folder, or `dist/kits/roman.kit`
/// beside it (a source checkout, where `tools/roman-pack.py` writes it).
/// With `boxes`, a stand-in that draws every module as a plain box.
fn load_roman_kit(data_dir: &Path, explicit: Option<&Path>, boxes: bool) -> Option<opencity_kit::pack::Kit> {
    use opencity_kit::pack::Kit;
    if boxes {
        return Some(Kit::placeholder());
    }
    let places = match explicit {
        Some(p) => vec![p.to_owned()],
        None => vec![data_dir.join("kits").join("roman.kit"), data_dir.join("..").join("dist").join("kits").join("roman.kit")],
    };
    for path in &places {
        let Ok(bytes) = opencity_assets::read_bytes(path) else { continue };
        match Kit::from_bytes(&bytes) {
            Ok(kit) => {
                let problems = kit.problems();
                log::info!("Roman kit: {} ({}, {} modules)", path.display(), kit.manifest.kit, kit.manifest.modules.len());
                if !problems.is_empty() {
                    log::warn!("the Roman kit pack differs from what the block generator expects in {} places, such as: {}", problems.len(), problems[0]);
                }
                return Some(kit);
            }
            Err(e) => log::warn!("{}: {e}", path.display()),
        }
    }
    if let Some(p) = explicit {
        log::warn!("no Roman kit pack at {}", p.display());
    }
    None
}

fn parse_road_detail(s: &str) -> Result<RoadDetail, String> {
    RoadDetail::from_id(s).ok_or_else(|| "expected full, simple or classic".to_string())
}

/// Where the street detail chosen in View > Streets is kept: beside the
/// settings file, or in the browser's storage.
fn road_detail_file() -> Option<PathBuf> {
    #[cfg(target_arch = "wasm32")]
    return Some(PathBuf::from("street-detail"));
    #[cfg(not(target_arch = "wasm32"))]
    Settings::default_path().map(|p| p.with_file_name("street-detail"))
}

fn remembered_road_detail() -> Option<RoadDetail> {
    let path = road_detail_file()?;
    #[cfg(target_arch = "wasm32")]
    let text = web::storage_read(&path.to_string_lossy()).ok()?;
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::fs::read_to_string(&path).ok()?;
    RoadDetail::from_id(text.trim())
}

fn remember_road_detail(detail: RoadDetail) {
    let Some(path) = road_detail_file() else { return };
    #[cfg(target_arch = "wasm32")]
    let done = web::storage_write(&path.to_string_lossy(), detail.id());
    #[cfg(not(target_arch = "wasm32"))]
    let done = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, detail.id()));
    if let Err(e) = done {
        log::warn!("could not remember the street detail: {e}");
    }
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
    Ok((w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?))
}

struct Startup {
    args: Args,
    settings: Settings,
    settings_path: Option<PathBuf>,
}

static STARTUP: OnceLock<Startup> = OnceLock::new();
static BENCH_T0: OnceLock<f64> = OnceLock::new();

/// Seconds spent per frame phase (benchmark breakdown).
static PHASES: std::sync::Mutex<[f64; 4]> = std::sync::Mutex::new([0.0; 4]);

fn phase(i: usize, since: f64) -> f64 {
    let now = macroquad::time::get_time();
    if let Ok(mut p) = PHASES.lock() {
        p[i] += now - since;
    }
    now
}

fn startup() -> &'static Startup {
    STARTUP.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        let args = Args::parse();
        // The page's query string stands in for the command line.
        #[cfg(target_arch = "wasm32")]
        let args = Args::try_parse_from(web::args()).unwrap_or_else(|e| {
            log::warn!("ignoring the page's options: {e}");
            Args::parse_from(["opencity"])
        });
        let settings_path = args.config.clone().or_else(Settings::default_path);
        let settings = settings_path
            .as_deref()
            .map(|p| {
                Settings::load(p).unwrap_or_else(|e| {
                    eprintln!("warning: {e}; using defaults");
                    Settings::default()
                })
            })
            .unwrap_or_default();
        Startup { args, settings, settings_path }
    })
}

fn window_conf() -> macroquad::conf::Conf {
    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    #[cfg(target_arch = "wasm32")]
    web::init_log();
    let s = startup();
    let (w, h) = s.args.size.unwrap_or((s.settings.window.width, s.settings.window.height));
    let title = find_data_dir(s.args.data_dir.as_deref()).ok().and_then(|d| find_pack(&d, s.args.pack.as_deref())).map_or("OpenCity".to_owned(), |p| p.name);
    let window = Conf {
        window_title: title,
        window_width: w as i32,
        window_height: h as i32,
        fullscreen: cfg!(target_os = "android") || (s.settings.window.fullscreen && s.args.screenshot.is_none()),
        sample_count: s.settings.window.msaa as i32,
        window_resizable: true,
        high_dpi: true,
        ..Default::default()
    };
    // Terrain chunks are drawn as single meshes of up to 60k vertices.
    macroquad::conf::Conf { miniquad_conf: window, draw_call_vertex_capacity: 65_000, draw_call_index_capacity: 120_000, ..Default::default() }
}

/// Android: reads files packed in the APK (miniquad loads them synchronously there).
#[cfg(target_os = "android")]
fn apk_reader(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::cell::RefCell;
    use std::rc::Rc;
    let out: Rc<RefCell<Option<std::io::Result<Vec<u8>>>>> = Rc::new(RefCell::new(None));
    let slot = out.clone();
    let name = path.to_string_lossy().replace('\\', "/");
    macroquad::miniquad::fs::load_file(name.trim_start_matches("./"), move |r| {
        *slot.borrow_mut() = Some(r.map_err(|e| std::io::Error::new(std::io::ErrorKind::NotFound, e.to_string())));
    });
    let result = out.borrow_mut().take();
    result.unwrap_or_else(|| Err(std::io::Error::other("asset load did not complete")))
}

/// Border gates of the open region city: each crossing, and whether the
/// neighbour across has joined it (None: the edge of the region).
fn region_gates(r: &region::RegionSession, crossings: &[opencity_core::region::Crossing]) -> Vec<(opencity_core::region::Crossing, Option<bool>)> {
    let Some(slot) = r.slot else { return Vec::new() };
    crossings
        .iter()
        .map(|c| {
            let side = c.side as usize;
            let state = r.region.has_slot(slot, side).then(|| {
                let o = c.opposite();
                r.region.neighbour(slot, side).is_some_and(|n| n.crossings.iter().any(|x| x.side == o.side && x.at == o.at))
            });
            (c.clone(), state)
        })
        .collect()
}

/// The pack to play: `--pack <id>`, else the data folder's `pack.toml`.
fn find_pack(data_dir: &Path, id: Option<&str>) -> Option<opencity_assets::pack::Pack> {
    let found = match id {
        Some(id) => Some(opencity_assets::pack::Pack::load(data_dir, id)),
        None => opencity_assets::pack::Pack::launcher(data_dir),
    };
    found?.map_err(|e| log::warn!("pack: {e}")).ok()
}

/// Android apps can only write to their private data directory.
#[cfg(target_os = "android")]
fn save_path() -> PathBuf {
    PathBuf::from("/data/data/io.github.sirmmo.citysim/files/city.ocsave.json")
}

/// In the browser the "path" is the key of the save in local storage.
#[cfg(target_arch = "wasm32")]
fn save_path() -> PathBuf {
    PathBuf::from("city.ocsave.json")
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn save_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("opencity").join("city.ocsave.json")
}

fn new_city(settings: &Settings, seed: u64, catalog: &Catalog, demo: bool) -> Result<City> {
    let mut params = settings.map.clone();
    params.seed = seed;
    if demo {
        // The demo town is laid out for the map as it was before rivers.
        params.rivers = 0;
    }
    new_city_with(params, catalog)
}

fn new_city_with(mut params: opencity_mapgen::MapParams, catalog: &Catalog) -> Result<City> {
    if let Some(h) = &params.heightmap {
        if h.is_relative() && !h.exists() {
            params.heightmap = Some(catalog.data_dir.join("heightmap").join(h));
        }
    }
    let m = opencity_mapgen::generate(&params)?;
    let terrain = Terrain::from_corner_heights(m.width, m.length, &m.corner_heights);
    Ok(City::new(terrain, Some(&m.tree_density), catalog.footprints(), params.seed))
}

fn import_geojson(path: &Path, date: Option<&str>, rules: Option<&Path>, units_per_tile: Option<f64>, world: Option<&str>, catalog: &Catalog) -> Result<City> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let rules = match rules {
        Some(r) => opencity_geo::Rules::parse(&std::fs::read_to_string(r).with_context(|| format!("reading {}", r.display()))?)?,
        None => opencity_geo::Rules::builtin(),
    };
    let opts = opencity_geo::ImportOptions {
        date: date.map(|d| opencity_geo::HistDate::parse(d).with_context(|| format!("bad date {d:?}"))).transpose()?,
        units_per_tile,
        world: world.map(str::to_string),
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let (mut city, report) = opencity_geo::import(&text, &rules, catalog.footprints(), &opts)?;
    city.meta.source = Some(path.display().to_string());
    log::info!("GeoJSON import:\n{report}");
    Ok(city)
}

/// Saves made with GlassBox rules store only the rules id; attach the rules again.
fn attach_saved_rules(city: &mut City, rulesets: &[std::sync::Arc<opencity_core::rules::Ruleset>]) {
    if city.rules().is_none() {
        if let Some(id) = city.glassbox.as_ref().map(|g| g.rules_id.clone()) {
            match rulesets.iter().find(|r| r.id == id) {
                Some(r) => city.use_rules(r.clone()),
                None => log::warn!("rules {id} not found; the city will not simulate"),
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_city(path: &Path, catalog: &Catalog) -> Result<City> {
    let f = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    Ok(save::load(std::io::BufReader::new(f), catalog.footprints())?)
}

#[cfg(not(target_arch = "wasm32"))]
fn save_city(city: &City, path: &Path) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let f = std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;
    save::save(city, std::io::BufWriter::new(f))?;
    Ok(())
}

/// Browser: saves live in local storage, keyed by the "path".
#[cfg(target_arch = "wasm32")]
fn load_city(path: &Path, catalog: &Catalog) -> Result<City> {
    let text = web::storage_read(&path.to_string_lossy())?;
    Ok(save::load(std::io::Cursor::new(text), catalog.footprints())?)
}

#[cfg(target_arch = "wasm32")]
fn save_city(city: &City, path: &Path) -> Result<()> {
    let mut buf = Vec::new();
    save::save(city, &mut buf)?;
    web::storage_write(&path.to_string_lossy(), &String::from_utf8(buf)?)?;
    Ok(())
}

/// Writes an exported text file and says where it went; in the browser the
/// file is offered as a download instead.
#[cfg(not(target_os = "android"))]
fn write_text_file(path: &Path, text: &str) -> std::io::Result<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let name = path.file_name().map_or_else(|| "export.txt".to_string(), |f| f.to_string_lossy().into_owned());
        web::download(&name, text);
        Ok(format!("Downloading {name}"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, text)?;
        Ok(format!("Saved {}", path.display()))
    }
}

/// The same for a file that is not text.
#[cfg(not(target_os = "android"))]
fn write_bytes_file(path: &Path, bytes: &[u8]) -> std::io::Result<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let name = path.file_name().map_or_else(|| "export.zip".to_string(), |f| f.to_string_lossy().into_owned());
        web::download_bytes(&name, bytes);
        Ok(format!("Downloading {name}"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, bytes)?;
        Ok(format!("Saved {}", path.display()))
    }
}

/// Puts text on the clipboard (in the browser through the page, which may
/// ask first).
fn copy_text(text: &str) {
    #[cfg(target_arch = "wasm32")]
    web::copy(text);
    #[cfg(not(target_arch = "wasm32"))]
    macroquad::miniquad::window::clipboard_set(text);
}

/// Opens an address in the browser.
#[cfg(not(target_os = "android"))]
fn open_url(url: &str) {
    #[cfg(target_arch = "wasm32")]
    web::open(url);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let opener = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        if let Err(e) = std::process::Command::new(opener).arg(url).spawn() {
            log::warn!("cannot open {url}: {e}");
        }
    }
}

fn tool_key() -> Option<Action> {
    let keys = [
        (KeyCode::X, Action::Tool(Some(Tool::Destroy))),
        (KeyCode::R, Action::Tool(Some(Tool::ZoneResidential))),
        (KeyCode::C, Action::Tool(Some(Tool::ZoneCommercial))),
        (KeyCode::I, Action::Tool(Some(Tool::ZoneIndustrial))),
        (KeyCode::P, Action::Tool(Some(Tool::Road))),
        (KeyCode::L, Action::Tool(Some(Tool::PowerLine))),
        (KeyCode::T, Action::Tool(Some(Tool::Trees))),
        (KeyCode::U, Action::Tool(Some(Tool::RaiseTerrain))),
        (KeyCode::J, Action::Tool(Some(Tool::LowerTerrain))),
        (KeyCode::Slash, Action::Query),
        (KeyCode::N, Action::Tool(None)),
    ];
    keys.iter().find(|(k, _)| is_key_pressed(*k)).map(|(_, a)| *a)
}

/// The way of a resident followed: from, to, and the streets between.
type FollowPath = ((u32, u32), (u32, u32), Vec<(u32, u32)>);

struct Game {
    city: City,
    /// Catalog with the active skin's models.
    catalog: Catalog,
    base_catalog: Catalog,
    skins: Vec<Skin>,
    skin: Option<Skin>,
    rulesets: Vec<std::sync::Arc<opencity_core::rules::Ruleset>>,
    /// GlassBox map layer drawn over the city.
    overlay: Option<usize>,
    /// `None`: pick automatically; `Some(None)`: no skin; `Some(Some(id))`: forced.
    skin_choice: Option<Option<String>>,
    renderer: Renderer,
    ui: Ui,
    audio: Audio,
    camera: OrbitCamera,
    active: Option<Action>,
    drag_start: Option<(u32, u32)>,
    query: Option<(Vec2, (u32, u32))>,
    message: Option<(String, f64)>,
    last_mouse: Vec2,
    resume_speed: Speed,
    hover: Option<(u32, u32)>,
    /// The drawn routes' ways over the map, and what they were made from
    /// (the routes' edit count and the second).
    #[cfg(not(target_os = "android"))]
    route_ways: ((u32, u64), Vec<render::RouteWay>),
    /// The GlassBox resource network on the map.
    flow_view: flows::FlowView,
    /// The underground view (pipes), switched on by hand (B); water tools
    /// show it too.
    underground: bool,
    flow_arcs: Vec<flows::Arc>,
    flow_key: Option<flows::ArcsKey>,
    flow_hover: Option<usize>,
    /// The region being played, if any.
    region: Option<region::RegionSession>,
    /// A region server being joined.
    joining: Option<region::Joining>,
    /// Day and night, seasons and weather on the map (View menu).
    day_night: bool,
    /// The sealed pack being played: its skin, rules and scenario are fixed.
    pack: Option<opencity_assets::pack::Pack>,
    /// The city's border crossings as last seen, to notice new ones.
    crossings: Vec<opencity_core::region::Crossing>,
    /// The way of the resident followed: (from, to, the streets between).
    follow_path: Option<FollowPath>,
    #[cfg(not(target_os = "android"))]
    egui: Option<ui_egui::EguiUi>,
    /// Background 0 A.D. art installation, if running.
    #[cfg(not(target_os = "android"))]
    bake: Option<std::sync::mpsc::Receiver<bake::Outcome>>,
    /// The OpenTactics holding this city is run for (`--holding`).
    holding: Option<HoldingSession>,
    /// Draw the city only, no interface (`--no-ui`, screenshots).
    no_ui: bool,
    /// Roman blocks are wanted (`--roman-blocks`, View > Roman blocks).
    /// They are drawn when a kit is installed and the town is ancient.
    roman_on: bool,
    /// A Roman kit is installed.
    roman_installed: bool,
    /// The Roman kit, while the renderer is not drawing with it.
    roman_kit: Option<opencity_kit::pack::Kit>,
    /// The browser build downloads the kit the first time Roman blocks
    /// are to be drawn: where from, the download under way, and whether
    /// it was tried (it is tried once).
    #[cfg(target_arch = "wasm32")]
    roman_url: String,
    #[cfg(target_arch = "wasm32")]
    roman_download: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,
    #[cfg(target_arch = "wasm32")]
    roman_tried: bool,
}

/// Where the browser build downloads the Roman kit pack from. The host
/// only answers the pages that may use it (docs/ROMAN.md).
#[cfg(target_arch = "wasm32")]
const ROMAN_KIT_URL: &str = "https://packs.fantasymaps.org/citysim/roman.kit";

/// A city run for OpenTactics: the link it came from, and the last report.
struct HoldingSession {
    link: holding::Holding,
    /// The latest OpenTactics day seen for this holding (this link's, or a
    /// newer one's that came before).
    day: u32,
    report: Option<String>,
    /// Time has run out until the next OpenTactics day (said once).
    waiting: bool,
}

impl Game {
    /// Where File > Save writes: the pack's own file while playing a pack.
    fn save_file(&self) -> PathBuf {
        if let Some(h) = &self.holding {
            return save_path().with_file_name(h.link.save_name());
        }
        match &self.pack {
            Some(p) => p.save_path(&save_path()),
            None => save_path(),
        }
    }

    /// Opens the city of an OpenTactics holding: its save if there is one
    /// (the same game and tile), else a new city named after it, its land
    /// shaped by the tiles around it.
    fn holding_open(&mut self, text: &str) {
        let link = match holding::Holding::from_link(text) {
            Ok(h) => h,
            Err(e) => return self.say(format!("Cannot read the OpenTactics link: {e:#}")),
        };
        let path = save_path().with_file_name(link.save_name());
        let saved = load_city(&path, &self.base_catalog).ok().filter(|c| c.meta.holding.as_ref().is_some_and(|m| m.key == link.key()));
        let welcome = saved.is_some();
        let city = match saved {
            Some(c) => c,
            None => match self.holding_city(&link) {
                Ok(c) => c,
                Err(e) => return self.say(format!("Cannot found the city: {e:#}")),
            },
        };
        self.region = None;
        self.overlay = None;
        self.pack = None;
        self.set_city(city);
        let meta = self.city.meta.holding.get_or_insert_with(Default::default);
        meta.day = meta.day.max(link.day);
        let day = meta.day;
        let name = self.city.meta.name.clone().unwrap_or_else(|| link.name.clone());
        let army = if link.army.is_empty() { String::new() } else { format!(" for {}", link.army) };
        self.holding = Some(HoldingSession { link, day, report: None, waiting: false });
        if let Err(e) = save_city(&self.city, &self.save_file()) {
            log::warn!("holding save: {e:#}");
        }
        let left = self.holding_months().map_or(0, |(run, allowed)| allowed.saturating_sub(run));
        self.message = Some((
            format!(
                "{} {name}{army} (OpenTactics day {day}): {left} months to run. Report to OpenTactics when you like.",
                if welcome { "Welcome back to" } else { "Founded" }
            ),
            get_time() + 10.0,
        ));
    }

    /// A new city for a holding: the map of the holding's seed, shaped by
    /// the land around the tile, under the rules of `--game-rules` (the
    /// modern GlassBox rules by default).
    fn holding_city(&self, link: &holding::Holding) -> Result<City> {
        let mut params = startup().settings.map.clone();
        params.seed = link.seed();
        params.heightmap = None;
        let mut m = opencity_mapgen::generate(&params)?;
        let around: Vec<&str> = link.around.iter().map(String::as_str).collect();
        opencity_mapgen::shape_around(&mut m, &around);
        let terrain = Terrain::from_corner_heights(m.width, m.length, &m.corner_heights);
        let mut city = City::new(terrain, Some(&m.tree_density), self.base_catalog.footprints(), params.seed);
        let rules = startup().args.game_rules.clone().unwrap_or_else(|| "glassbox".into());
        if let Some(r) = self.rulesets.iter().find(|r| r.id == rules) {
            city.use_rules(r.clone());
            if let Some(g) = city.glassbox.as_mut() {
                g.set_mechanics(opencity_core::society::Mechanics::NEW_CITY);
            }
        }
        city.meta.name = Some(link.name.clone());
        city.meta.holding = Some(opencity_core::city::HoldingMeta { key: link.key(), start: city.month_index(), day: link.day });
        Ok(city)
    }

    /// Months the holding's city has run, and the months it may run.
    fn holding_months(&self) -> Option<(u32, u32)> {
        let h = self.holding.as_ref()?;
        let start = self.city.meta.holding.as_ref().map_or(0, |m| m.start);
        Some((self.city.month_index().saturating_sub(start), holding::months_allowed(h.day, h.link.pace)))
    }

    /// Whether the holding's city has used its time until the next day.
    fn holding_waits(&self) -> bool {
        self.holding.as_ref().zip(self.holding_months()).is_some_and(|(h, (run, _))| holding::at_limit(run, h.day, h.link.pace))
    }

    /// Notices when the holding's time runs out: saves, and says so.
    fn holding_check(&mut self) {
        let waits = self.holding_waits();
        let Some(h) = self.holding.as_mut() else { return };
        if waits && !h.waiting {
            let next = h.day + 1;
            h.waiting = true;
            if let Err(e) = save_city(&self.city, &self.save_file()) {
                log::warn!("holding save: {e:#}");
            }
            self.message = Some((format!("Waiting for day {next} in OpenTactics. You can still build, plan and report."), get_time() + 10.0));
        }
    }

    /// Makes the report link, saves the city and copies the link.
    fn holding_report(&mut self) {
        let Some(h) = self.holding.as_ref() else { return };
        let name = self.city.meta.name.clone().unwrap_or_else(|| h.link.name.clone());
        let mut link = h.link.clone();
        link.day = h.day;
        let report = holding::report(&link, &name, self.city.population, self.city.taxes_per_month());
        let url = holding::report_link(&link, &report);
        log::info!("report to OpenTactics: {url}");
        if let Err(e) = save_city(&self.city, &self.save_file()) {
            log::warn!("holding save: {e:#}");
        }
        if let Some(h) = self.holding.as_mut() {
            h.report = Some(url.clone());
        }
        copy_text(&url);
        self.say(format!("Report copied: {} ({}% income)", report["summary"].as_str().unwrap_or_default(), report["income_pct"]));
    }

    /// Commands that would leave the holding's city (its save would be
    /// overwritten by another city).
    #[cfg(not(target_os = "android"))]
    fn holding_forbids(&self, cmd: &ui_egui::Command) -> bool {
        use ui_egui::Command;
        self.holding.is_some()
            && match cmd {
                Command::NewCity(..)
                | Command::ImportGeojson { .. }
                | Command::NewRegion { .. }
                | Command::OpenRegion(_)
                | Command::JoinRegion { .. }
                | Command::RegionCity(_)
                | Command::StartScenario(_) => true,
                Command::Load(path) => *path != self.save_file(),
                _ => false,
            }
    }

    /// Whether a pack forbids this command (other cities, skins, cheats…).
    #[cfg(not(target_os = "android"))]
    fn pack_forbids(&self, cmd: &ui_egui::Command) -> bool {
        use ui_egui::Command;
        let Some(p) = &self.pack else { return false };
        match cmd {
            Command::NewCity(..)
            | Command::ImportGeojson { .. }
            | Command::SetSkin(_)
            | Command::NewRegion { .. }
            | Command::OpenRegion(_)
            | Command::JoinRegion { .. }
            | Command::RegionCity(_) => true,
            Command::StartScenario(id) => *id != p.scenario,
            Command::Load(path) => *path != self.save_file(),
            Command::Cheat(_) => !p.cheats,
            Command::SetDisasters(_) | Command::Strike(_) | Command::Event(_) | Command::SetEvents(_) => !p.disaster_menu,
            // A pack is played as it was made.
            Command::SetMechanics(_) => true,
            _ => false,
        }
    }

    fn say(&mut self, m: impl Into<String>) {
        let m = m.into();
        self.audio.play_ui(audio::Ui::of_message(&m));
        self.message = Some((m, get_time() + 3.0));
    }

    /// Turns a plant or service a quarter clockwise.
    fn turn_building(&mut self, w: u32, l: u32) {
        if let Err(e) = self.city.turn_building(w, l) {
            self.say(format!("Cannot turn it: {e}"));
        }
    }

    /// Starts a scenario: its city, rules, skin and goals (the pack's own
    /// skin and rules for the pack's scenario).
    fn start_scenario(&mut self, id: &str) {
        let dir = self.base_catalog.data_dir.clone();
        let scenario = match self.pack.as_ref().filter(|p| p.scenario == id) {
            Some(p) => p.scenario(&dir),
            None => opencity_assets::scenario::load(&dir, id),
        };
        let built = scenario.and_then(|s| opencity_assets::scenario::build(&dir, &s, self.base_catalog.footprints()).map(|c| (s, c)));
        match built {
            Ok((s, c)) => {
                self.region = None;
                self.overlay = None;
                self.skin_choice = s.start.skin.clone().map(|k| (k != "none").then_some(k));
                self.set_city(c);
                self.message = Some((format!("{}: {}", s.name, s.description), get_time() + 10.0));
            }
            Err(e) => self.say(format!("Cannot start the scenario: {e}")),
        }
    }

    /// Saves the open region city and records its summary; false on error.
    fn region_store(&mut self) -> bool {
        let Some(r) = self.region.as_mut() else { return false };
        let Some(slot) = r.slot else { return true };
        let name = r.name().unwrap_or_else(|| r.town_name(slot));
        let path = r.city_path(slot);
        let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if let Err(e) = save_city(&self.city, &path) {
            self.say(format!("Save failed: {e:#}"));
            return false;
        }
        r.region.summarize(slot, &name, &file, &self.city);
        if let Err(e) = r.write() {
            self.say(format!("Save failed: {e:#}"));
            return false;
        }
        if let Err(e) = r.push(slot) {
            self.say(format!("Region server unreachable: {e}"));
        }
        true
    }

    /// Opens (or founds) the city in a region slot, saving the open one.
    fn region_goto(&mut self, slot: [u32; 2]) {
        if self.region.as_ref().is_some_and(|r| r.slot == Some(slot)) {
            return;
        }
        if !self.region_store() {
            return;
        }
        if let Some(p) = self.region.as_ref().and_then(|r| r.other_player(slot)) {
            self.say(format!("{p} plays that town."));
            return;
        }
        if self.region.as_ref().is_some_and(|r| r.remote.is_some() && r.slot.is_some()) {
            self.say("Online, you play the town you claimed. Join again to claim another.");
            return;
        }
        let Some(r) = self.region.as_ref() else { return };
        let founded = region::exists(&r.city_path(slot));
        let city = if founded {
            load_city(&r.city_path(slot), &self.catalog)
        } else {
            let mut params = startup().settings.map.clone();
            params.width = r.region.map_size;
            params.length = r.region.map_size;
            params.seed = r.region.slot_seed(slot);
            new_city_with(params, &self.base_catalog).map(|mut c| {
                if let Some(rules) = r.region.rules.as_ref().and_then(|id| self.rulesets.iter().find(|x| &x.id == id).cloned()) {
                    c.use_rules(rules);
                    if let Some(g) = c.glassbox.as_mut() {
                        g.set_mechanics(opencity_core::society::Mechanics::NEW_CITY);
                    }
                }
                c.meta.name = Some(r.town_name(slot));
                c
            })
        };
        match city {
            Ok(c) => {
                let name = c.meta.name.clone().unwrap_or_else(|| r.town_name(slot));
                self.set_city(c);
                if let Some(r) = self.region.as_mut() {
                    r.slot = Some(slot);
                    r.deals.clear();
                    r.month = 0;
                }
                if !founded {
                    self.region_store();
                }
                if let Some(r) = self.region.as_ref() {
                    self.city.apply_contracts(&r.region, slot);
                }
                self.say(if founded { format!("Opened {name}") } else { format!("Founded {name}") });
                // After the greeting, so news of a crossing is what shows.
                self.region_link();
            }
            Err(e) => self.say(format!("Cannot open the city: {e:#}")),
        }
    }

    fn region_new(&mut self, name: &str, size: [u32; 2], map_size: u32, rules: Option<String>) {
        let dir = region::regions_dir(&save_path()).join(region::folder_name(name));
        let seed = macroquad::rand::rand() as u64;
        let r = opencity_core::region::Region::new(name, size, map_size, seed, rules);
        match region::RegionSession::create(&dir, r) {
            Ok(s) => {
                self.region = Some(s);
                self.region_goto([0, 0]);
            }
            Err(e) => self.say(format!("Cannot create the region: {e:#}")),
        }
    }

    fn region_open(&mut self, dir: &Path) {
        let dir = if dir.file_name().is_some_and(|f| f == "region.json") { dir.parent().map(Path::to_path_buf).unwrap_or_default() } else { dir.to_path_buf() };
        match region::RegionSession::open(&dir) {
            Ok(s) => {
                let first = s.region.cities.iter().map(|c| c.slot).min_by_key(|s| (s[1], s[0])).unwrap_or([0, 0]);
                self.region = Some(s);
                self.region_goto(first);
            }
            Err(e) => self.say(format!("Cannot open the region: {e:#}")),
        }
    }

    /// Answers from the region server: a join done, or fresh summaries of
    /// the neighbours (the month's trade is agreed again from them).
    fn region_poll(&mut self) {
        if let Some(j) = self.joining.as_mut() {
            if let Some(joined) = j.poll() {
                let slot = j.slot;
                self.joining = None;
                match joined {
                    Ok(s) => {
                        self.region = Some(s);
                        self.region_goto(slot);
                    }
                    Err(e) => self.say(format!("Cannot join: {e:#}")),
                }
            }
        }
        let Some(r) = self.region.as_mut() else { return };
        match r.poll() {
            Ok(false) => {}
            Ok(true) => {
                if let Some(slot) = r.slot {
                    r.deals = r.region.trade(slot, &self.city);
                    self.city.apply_trade(&r.deals);
                    self.city.apply_culture(&r.region.culture_for(slot));
                    self.city.apply_joint(&r.region.joint_for(slot));
                }
                self.region_link();
            }
            Err(e) => {
                log::warn!("region server: {e:#}");
                self.say(format!("Region server: {e:#}"));
            }
        }
    }

    /// Once a month the open city agrees its trade with the neighbours.
    fn region_month(&mut self) {
        let Some(r) = self.region.as_mut() else { return };
        let Some(slot) = r.slot else { return };
        let month = self.city.date.year * 12 + self.city.date.month;
        if month == r.month {
            return;
        }
        r.month = month;
        // Over the network: the neighbours' latest summaries, then ours
        // (the browser gets the summaries later: see `region_poll`).
        if r.remote.is_some() {
            let name = r.name().unwrap_or_else(|| r.town_name(slot));
            let file = region::RegionSession::city_file(slot);
            if let Err(e) = r.pull() {
                log::warn!("region server: {e}");
            }
            r.region.summarize(slot, &name, &file, &self.city);
            if let Err(e) = r.push(slot) {
                log::warn!("region server: {e}");
            }
        }
        r.deals = r.region.trade(slot, &self.city);
        self.city.apply_trade(&r.deals);
        self.city.apply_culture(&r.region.culture_for(slot));
        self.city.apply_joint(&r.region.joint_for(slot));
        // Deals with the neighbours: this town's side of the month, then
        // offers from towns nobody plays.
        if self.city.deals_on() {
            let reports: Vec<(u32, f32)> = self
                .city
                .settle_deals(&mut r.region, slot)
                .iter()
                .filter(|x| r.region.contracts.iter().any(|c| c.id == x.id && c.seller == slot))
                .map(|x| (x.id, x.share))
                .collect();
            if r.remote.is_some() {
                for (id, share) in reports {
                    let _ = r.deal(serde_json::json!({ "action": "report", "id": id, "delivered": share }));
                }
                let _ = r.deal(serde_json::json!({ "action": "collect" }));
            } else if let Some(rules) = self.city.rules().cloned() {
                let ticks = self.city.ticks_a_month();
                let n = r.region.neighbour_offers(&rules, slot, &self.city, ticks).len();
                if n > 0 {
                    self.city.messages.push("A neighbouring town offers a deal: see 🤝 Deals.".into());
                }
                let _ = r.write();
            }
        }
        // Crossings a neighbour built toward us since (over the network).
        self.region_link();
    }

    /// An offer, acceptance, refusal or cancellation of a deal with a
    /// neighbour: in the region file, or on the region server.
    #[cfg(not(target_os = "android"))]
    fn region_deal(&mut self, d: businessui::DealCmd) {
        use businessui::DealCmd;
        let Some(rules) = self.city.rules().cloned() else { return };
        let Some(r) = self.region.as_mut() else { return };
        let Some(slot) = r.slot else { return };
        let ticks = self.city.ticks_a_month();
        let said: Result<String, String> = if r.remote.is_some() {
            let body = match &d {
                DealCmd::Offer { to, resource, amount, fee, months, sells } => serde_json::json!({
                    "action": "offer", "to": to, "resource": resource, "amount": amount, "fee": fee, "months": months, "sells": sells, "ticks_a_month": ticks,
                }),
                DealCmd::Accept(id) => serde_json::json!({ "action": "accept", "id": id }),
                DealCmd::Decline(id) => serde_json::json!({ "action": "decline", "id": id }),
                DealCmd::Cancel(id) => serde_json::json!({ "action": "cancel", "id": id }),
            };
            r.deal(body).map(|_| "Sent to the region server".to_string()).map_err(|e| e.to_string())
        } else {
            match d {
                DealCmd::Offer { to, resource, amount, fee, months, sells } => {
                    r.region.offer(&rules, slot, to, &resource, amount, fee, months, sells).map(|id| match r.region.consider(&rules, id, ticks) {
                        opencity_core::deals::Answer::Accepted => "Accepted: the deal runs from now".to_string(),
                        opencity_core::deals::Answer::Declined(why) => format!("Declined: {why}"),
                        opencity_core::deals::Answer::Waiting => "Offered: waiting for an answer".to_string(),
                    })
                }
                DealCmd::Accept(id) => r.region.accept(id, slot).map(|_| "Deal accepted".to_string()),
                DealCmd::Decline(id) => r.region.decline(id, slot).map(|_| "Deal declined".to_string()),
                DealCmd::Cancel(id) => r.region.cancel(&rules, id, slot).map(|fee| {
                    let partner =
                        r.region.contracts.iter().find(|c| c.id == id).and_then(|c| r.region.city(c.partner(slot))).map(|c| c.name.clone()).unwrap_or_default();
                    self.city.pay_break_fee(fee, &partner);
                    format!("Cancelled: ${fee} paid")
                }),
            }
        };
        if let Some(r) = self.region.as_mut() {
            let _ = r.write();
            self.city.apply_contracts(&r.region, slot);
        }
        match said {
            Ok(m) | Err(m) => self.say(m),
        }
    }

    fn set_city(&mut self, mut city: City) {
        attach_saved_rules(&mut city, &self.rulesets);
        self.camera = OrbitCamera::new(city.width(), city.length());
        self.city = city;
        self.city.tides = self.day_night;
        if let Some(gb) = self.city.glassbox.as_mut() {
            gb.refresh_society(&self.city.layer, &self.city.terrain);
        }
        self.drag_start = None;
        self.query = None;
        self.crossings = self.city.crossings();
        self.apply_skin();
    }

    /// A road, track or power line just built to the edge of the map: in a
    /// region it runs on into the neighbour (recorded at once, and sent to
    /// the region server); on a lone map there is nothing beyond.
    fn watch_borders(&mut self) {
        let now = self.city.crossings();
        if now == self.crossings {
            return;
        }
        let new = now.iter().find(|c| !self.crossings.contains(c)).cloned();
        self.crossings = now;
        let Some(c) = new else { return };
        let (what, side) = (c.what(), c.side_name());
        let Some(r) = self.region.as_ref() else {
            let hint = if self.pack.is_some() { "" } else { " Play a region (File > New region… or Join region server…) to link towns." };
            self.say(format!("The {what} reaches the {side} edge of the map, but there is no region server: no town lies beyond.{hint}"));
            return;
        };
        let Some(slot) = r.slot else { return };
        let msg = if !r.region.has_slot(slot, c.side as usize) {
            format!("The {side} edge is the edge of the region: no town lies beyond.")
        } else if let Some(n) = r.region.neighbour(slot, c.side as usize) {
            let by = r.other_player(n.slot).map(|p| format!(" ({p}'s town; it appears there at their next update)")).unwrap_or_default();
            format!("Border crossing: the {what} runs on into {} at its {} edge{by}.", n.name, c.opposite().side_name())
        } else {
            format!("Border crossing: the {what} will run on into the town founded to the {side}.")
        };
        self.region_store();
        self.say(msg);
    }

    /// Builds the neighbours' crossings toward the open region city.
    fn region_link(&mut self) {
        let Some(r) = self.region.as_ref() else { return };
        let Some(slot) = r.slot else { return };
        let mut built = Vec::new();
        let mut failed = None;
        for (from, c) in r.region.incoming(slot) {
            match self.city.connect_border(&c) {
                Ok(true) => built.push((from, c)),
                Ok(false) => {}
                Err(e) => {
                    // Said once: the neighbour's crossing is not tried again.
                    failed = Some(format!("{from}'s {} cannot cross your {} edge at tile {}: {e}", c.what(), c.side_name(), c.at));
                    self.city.border_links.push(c);
                }
            }
        }
        self.crossings = self.city.crossings();
        if !built.is_empty() {
            // Our summary shows them too, so both sides read as joined.
            self.region_store();
        }
        match (built.as_slice(), failed) {
            ([(from, c)], _) => self.say(format!("Border crossing: {from}'s {} reaches your {} edge.", c.what(), c.side_name())),
            ([_, ..], _) => self.say(format!("Border crossings: {} links from your neighbours reach your edges.", built.len())),
            ([], Some(m)) => self.say(m),
            ([], None) => {}
        }
    }

    /// Chooses the skin for the current city and applies it.
    fn apply_skin(&mut self) {
        let meta = &self.city.meta;
        let skin = match &self.skin_choice {
            Some(None) => None,
            Some(Some(id)) => Skin::select(&self.skins, Some(id), None, None),
            None => Skin::select(&self.skins, None, meta.year, meta.world.as_deref()),
        }
        .cloned();
        self.catalog = match &skin {
            Some(s) => self.base_catalog.with_skin(s),
            None => self.base_catalog.clone(),
        };
        let look = skin.as_ref().map(|s| s.look.clone()).unwrap_or_default();
        self.renderer.set_skin(self.catalog.clone(), look);
        if let Some(s) = &skin {
            log::info!("skin: {}", s.name);
            if self.active.is_some_and(|a| matches!(a, Action::Tool(Some(t)) if !s.allows(t.id()))) {
                self.active = None;
            }
        }
        self.skin = skin;
        self.sync_roman();
    }

    /// Hands the Roman kit to the renderer or takes it back: blocks are
    /// drawn when they are wanted, a kit is installed and the town is
    /// dressed as an ancient one.
    fn sync_roman(&mut self) {
        let ancient = self.skin.as_ref().is_some_and(|s| s.era == "Antiquity");
        let want = self.roman_on && ancient;
        // In the browser the kit is not part of the game's download: it
        // is fetched the first time it is wanted, once.
        #[cfg(target_arch = "wasm32")]
        if want && !self.renderer.has_kit() && self.roman_kit.is_none() && !self.roman_tried {
            self.roman_tried = true;
            self.roman_download = Some(web::fetch_bytes(&self.roman_url));
            self.message = Some(("Downloading the Roman blocks…".to_string(), get_time() + 6.0));
        }
        if want && !self.renderer.has_kit() {
            if let Some(kit) = self.roman_kit.take() {
                self.renderer.set_kit(Some(kit));
            }
        } else if !want && self.renderer.has_kit() {
            self.roman_kit = self.renderer.set_kit(None);
        }
    }

    /// Whether View > Roman blocks is offered: with a kit installed, or
    /// in the browser while the kit can still be had.
    fn roman_offered(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        if !self.roman_tried || self.roman_download.is_some() {
            return true;
        }
        self.roman_installed
    }

    /// Picks up the Roman kit the browser was downloading. Without it
    /// (no network, a page the host does not answer) the town keeps its
    /// usual buildings and the menu entry goes: said once, in the log.
    #[cfg(target_arch = "wasm32")]
    fn poll_roman(&mut self) {
        let Some(rx) = &self.roman_download else { return };
        let got = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("the download was dropped".to_string()),
        };
        self.roman_download = None;
        match got.and_then(|bytes| opencity_kit::pack::Kit::from_bytes(&bytes).map_err(|e| e.to_string())) {
            Ok(kit) => {
                log::info!("Roman kit: {} ({} modules)", kit.manifest.kit, kit.manifest.modules.len());
                self.roman_installed = true;
                self.roman_kit = Some(kit);
                self.sync_roman();
            }
            Err(e) => log::info!("no Roman kit pack ({e}): ancient towns keep their usual buildings"),
        }
    }

    fn handle_action(&mut self, a: Action) -> bool {
        match a {
            Action::Tool(t) => {
                self.audio.play_ui(audio::Ui::Click);
                self.active = t.map(|t| Action::Tool(Some(t)))
            }
            Action::Query => {
                self.audio.play_ui(audio::Ui::Click);
                self.active = Some(Action::Query)
            }
            Action::TogglePause => {
                if self.city.speed == Speed::Paused {
                    self.city.speed = self.resume_speed;
                } else {
                    self.resume_speed = self.city.speed;
                    self.city.speed = Speed::Paused;
                }
            }
            Action::OpenMenu => self.ui.menu_open = true,
            Action::ToggleFast => self.city.speed = if self.city.speed == Speed::Fast { Speed::Normal } else { Speed::Fast },
            Action::Menu(item) => {
                self.ui.menu_open = false;
                let s = startup();
                match item {
                    MenuItem::New if self.holding.is_some() => self.say("Not while running a city for OpenTactics"),
                    MenuItem::New if self.pack.is_some() => {
                        let id = self.pack.as_ref().map(|p| p.scenario.clone()).unwrap_or_default();
                        self.start_scenario(&id);
                    }
                    MenuItem::New => match new_city(&s.settings, macroquad::rand::rand() as u64, &self.catalog, false) {
                        Ok(c) => {
                            self.set_city(c);
                            self.say("New city");
                        }
                        Err(e) => self.say(format!("Cannot create city: {e}")),
                    },
                    MenuItem::Save => match save_city(&self.city, &self.save_file()) {
                        Ok(()) => self.say(format!("Saved to {}", self.save_file().display())),
                        Err(e) => self.say(format!("Save failed: {e:#}")),
                    },
                    MenuItem::Load => match load_city(&self.save_file(), &self.catalog) {
                        Ok(c) => {
                            self.set_city(c);
                            self.say("City loaded");
                        }
                        Err(e) => self.say(format!("Load failed: {e:#}")),
                    },
                    MenuItem::Quit => return false,
                    MenuItem::Close => {}
                }
            }
        }
        true
    }

    #[cfg(not(target_os = "android"))]
    fn run_command(&mut self, cmd: ui_egui::Command) -> bool {
        use ui_egui::Command;
        if self.pack_forbids(&cmd) {
            self.say("Not in this game");
            return true;
        }
        if self.holding_forbids(&cmd) {
            self.say("Not while running a city for OpenTactics: open citysim without the link to play another city.");
            return true;
        }
        match cmd {
            Command::Act(a) => return self.handle_action(a),
            Command::SetSpeed(s) => self.city.speed = s,
            Command::NewCity(params, skin, rules, builder, mechanics) => match new_city_with(params, &self.base_catalog) {
                Ok(mut c) => {
                    if let Some(r) = rules.and_then(|id| self.rulesets.iter().find(|r| r.id == id).cloned()) {
                        c.use_rules(r);
                    }
                    if let Some(g) = c.glassbox.as_mut() {
                        g.builder = builder;
                        g.set_mechanics(mechanics);
                    }
                    self.overlay = None;
                    // The chosen era/culture dresses the new city (None: modern look).
                    self.skin_choice = Some(skin);
                    self.set_city(c);
                    self.say(match &self.skin {
                        Some(s) => format!("New city: {}", s.name),
                        None => "New city".to_string(),
                    });
                }
                Err(e) => self.say(format!("Cannot create city: {e:#}")),
            },
            Command::Save(p) => match save_city(&self.city, &p) {
                Ok(()) => self.say(format!("Saved to {}", p.display())),
                Err(e) => self.say(format!("Save failed: {e:#}")),
            },
            Command::Load(p) => match load_city(&p, &self.catalog) {
                Ok(c) => {
                    self.set_city(c);
                    self.say(format!("Opened {}", p.display()));
                }
                Err(e) => self.say(format!("Open failed: {e:#}")),
            },
            Command::ImportGeojson { path, date, rules } => match import_geojson(&path, date.as_deref(), rules.as_deref(), None, None, &self.base_catalog) {
                Ok(c) => {
                    self.set_city(c);
                    self.say(format!("Imported {}", path.display()));
                }
                Err(e) => self.say(format!("Import failed: {e:#}")),
            },
            Command::ExportGeojson(p) => {
                let json = opencity_geo::export(&self.city, &opencity_geo::ExportOptions::default());
                match write_text_file(&p, &json.to_string()) {
                    Ok(msg) => self.say(msg),
                    Err(e) => self.say(format!("Export failed: {e}")),
                }
            }
            Command::ExportData(p) => {
                let data = opencity_geo::dataset(&self.city);
                let p = if p.extension().is_some() { p } else { p.with_extension("zip") };
                match write_bytes_file(&p, &data.zip()) {
                    Ok(msg) => self.say(format!("{msg}: {}", data.summary())),
                    Err(e) => self.say(format!("Export failed: {e}")),
                }
            }
            Command::SetSkin(choice) => {
                self.skin_choice = choice;
                self.apply_skin();
            }
            Command::SetDensity(d) => self.city.zone_density = d,
            Command::SetOverlay(o) => self.overlay = o,
            Command::ResetCamera => self.camera = OrbitCamera::new(self.city.width(), self.city.length()),
            Command::CloseQuery => self.query = None,
            Command::Turn((w, l)) => self.turn_building(w, l),
            Command::Dismantle(p) => {
                if let Err(e) = self.city.apply_tool(Tool::Destroy, p, p) {
                    self.say(format!("Cannot pull it down: {e}"));
                }
            }
            Command::SetTax(t, rate) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    gb.set_tax_rate(&t, rate);
                }
            }
            Command::SetClassTax(t, class, rate) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    gb.set_class_tax_rate(&t, class, rate);
                }
            }
            Command::SetMechanics(m) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    let before = gb.mechanics;
                    gb.set_mechanics(m);
                    for name in opencity_core::society::Mechanics::NAMES {
                        if before.get(name) != m.get(name) {
                            let state = if m.get(name) { "on" } else { "off" };
                            self.say(format!("{}: {state}", opencity_core::society::Mechanics::label(name)));
                        }
                    }
                }
                // A map of a mechanic now off is no longer drawn.
                let shown = self.city.rules().map_or(0, |r| r.layers.len() + self.city.glassbox.as_ref().map_or(0, |g| g.society_maps(r).len()));
                if self.overlay.is_some_and(|o| o >= shown) {
                    self.overlay = None;
                }
            }
            Command::SetStance(p, st) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    if !gb.set_stance(&p, &st) {
                        self.say("That stance needs research first");
                    }
                }
            }
            Command::SetResearch(t) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    gb.set_research(t.as_deref());
                }
            }
            Command::SetFlows(v) => self.flow_view = v,
            Command::SetUnderground(on) => self.underground = on,
            Command::TryRules(rules) => {
                let name = rules.name.clone();
                self.city.use_rules(rules);
                self.say(format!("Trying the edited rules: {name}. Save them in the rules editor to keep them."));
            }
            Command::SaveRules(src) => {
                let dir = self.base_catalog.data_dir.clone();
                match src.write(&dir) {
                    Ok(()) => {
                        self.rulesets = opencity_assets::rules::load_all(&dir);
                        let id = src.id.clone();
                        if let Some(r) = self.rulesets.iter().find(|r| r.id == id).cloned() {
                            if self.city.rules().is_some_and(|c| c.id == id) {
                                self.city.use_rules(r);
                            }
                        }
                        #[cfg(not(target_os = "android"))]
                        if let Some(ui) = self.egui.as_mut() {
                            ui.rules_editor.saved();
                        }
                        self.say(format!("Saved the rules {id} to {}.", dir.join("rules").display()));
                    }
                    Err(e) => self.say(format!("Cannot save the rules: {e}")),
                }
            }
            Command::Inspect(tile) => {
                self.query = Some((self.last_mouse, tile));
                if let Some(o) = self.city.layer.origin_of(tile.0, tile.1) {
                    self.camera.target = flows::unit_centre(&self.city, o);
                }
            }
            Command::PickLandmark(id) => {
                self.city.landmark = Some(id.clone());
                self.active = Some(Action::Tool(Some(Tool::Landmark)));
                let name = self.city.landmark_for(&id).and_then(|(u, _)| self.city.rules().and_then(|r| r.unit(&u).map(|i| r.units[i].name.clone())));
                self.say(format!("Click where the {} should stand", name.unwrap_or(id).to_lowercase()));
            }
            Command::EndDeal(id) => match self.city.end_deal(&id) {
                Ok(m) => self.say(m),
                Err(e) => self.say(e),
            },
            Command::SetHistoric(at, on) => match self.city.set_historic(at.0, at.1, on) {
                Ok(cost) if on => self.say(format!("Marked historic (${cost})")),
                Ok(_) => self.say("No longer historic"),
                Err(e) => self.say(e),
            },
            Command::Refurbish(at) => match self.city.refurbish(at.0, at.1) {
                Ok(cost) => self.say(format!("Refurbished for ${cost}")),
                Err(e) => self.say(e),
            },
            Command::RenewMains => match self.city.renew_mains() {
                Ok(cost) => self.say(format!("The mains are renewed (${cost})")),
                Err(e) => self.say(e),
            },
            Command::Deal(d) => self.region_deal(d),
            Command::Follow(f) => {
                if let Some(ui) = self.egui.as_mut() {
                    ui.follow = f.map(|(home, n)| residentui::Follow { home, n });
                }
                self.follow_path = None;
            }
            Command::HoldingReport => self.holding_report(),
            Command::HoldingCopy => {
                if let Some(url) = self.holding.as_ref().and_then(|h| h.report.clone()) {
                    copy_text(&url);
                    self.say("Report copied");
                }
            }
            Command::HoldingOpen => {
                if let Some(url) = self.holding.as_ref().and_then(|h| h.report.clone()) {
                    open_url(&url);
                }
            }
            Command::Quit => {
                self.region_store();
                if self.holding.is_some() {
                    if let Err(e) = save_city(&self.city, &self.save_file()) {
                        log::warn!("holding save: {e:#}");
                    }
                }
                // A pack carries on where it was left.
                if self.pack.is_some() {
                    if let Err(e) = save_city(&self.city, &self.save_file()) {
                        log::warn!("pack save: {e:#}");
                    }
                }
                return false;
            }
            Command::NewRegion { name, size, map_size, rules } => self.region_new(&name, size, map_size, rules),
            Command::OpenRegion(dir) => self.region_open(&dir),
            Command::JoinRegion { url, player, slot } => {
                self.joining = Some(region::join(&save_path(), &url, &player, slot));
                self.say(format!("Joining {url}…"));
            }
            Command::RegionCity(slot) => self.region_goto(slot),
            Command::StartScenario(id) => self.start_scenario(&id),
            Command::Cheat(code) => match self.city.cheat(&code) {
                Some(m) => self.message = Some((m, get_time() + 8.0)),
                None => self.say("Nothing happens."),
            },
            Command::SetFunding(unit, f) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    gb.set_funding(&unit, f);
                }
            }
            Command::TakeLoan(amount) => match self.city.take_loan(amount) {
                Ok(l) => self.say(format!("Borrowed ${}: ${} a month for {} months", l.amount, l.payment, l.months_left)),
                Err(e) => self.say(e),
            },
            Command::SetDayNight(on) => {
                self.day_night = on;
                self.city.tides = on;
            }
            Command::SetRoadDetail(detail) => {
                self.renderer.set_road_detail(detail);
                remember_road_detail(detail);
            }
            Command::SetRomanBlocks(on) => {
                self.roman_on = on;
                self.sync_roman();
            }
            Command::AddSensor(tile) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    match gb.add_sensor(None, tile) {
                        Ok(name) => self.say(format!("{name} is recording at tile {}, {}.", tile.0, tile.1)),
                        Err(e) => self.say(e),
                    }
                }
            }
            Command::RemoveSensor(name) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    gb.remove_sensor(&name);
                }
            }
            Command::SaveSensorCsv(name) => {
                let csv = self.city.glassbox.as_ref().and_then(|gb| gb.sensor_csv(&name));
                let file = format!("{}.csv", name.to_lowercase().replace(' ', "-"));
                let path = self.save_file().parent().map(Path::to_path_buf).unwrap_or_default().join(file);
                let said = match csv {
                    Some(csv) => write_text_file(&path, &csv).unwrap_or_else(|e| format!("Could not save {}: {e}", path.display())),
                    None => format!("{name} has recorded nothing yet."),
                };
                self.say(said);
            }
            Command::SetElections(on) => {
                self.city.mayor.elections = on;
                if !on && self.city.ousted() {
                    self.city.stay_in_office(true);
                }
            }
            Command::SetTerms(on) => {
                self.city.set_terms(on);
                if on {
                    self.say(format!("Terms of office: the first election is in {} years.", self.city.vote_rules().term_years));
                }
            }
            Command::Promise(i) => {
                let said = match self.city.promise_offers().into_iter().nth(i) {
                    Some(goal) => {
                        let name = goal.name.clone();
                        self.city.promise(goal).map(|_| format!("Promised: {name}."))
                    }
                    None => Err("No such promise.".to_string()),
                };
                self.say(said.unwrap_or_else(|e| e));
            }
            #[cfg(not(target_os = "android"))]
            Command::District(cmd) => {
                use districtsui::DistrictCmd;
                let done = match cmd {
                    DistrictCmd::Rename(at, name) => self.city.rename_district(at, &name),
                    DistrictCmd::Policy(at, policy) => self.city.set_district_policy(at, policy.as_deref()),
                };
                if let Err(e) = done {
                    self.say(e);
                }
            }
            Command::Route(cmd) => {
                use routesui::RouteCmd;
                let done = match cmd {
                    RouteCmd::Manual(on) => self.city.set_manual_routes(on).map(|_| {
                        Some(if on {
                            format!(
                                "You draw the routes now ({} written down). People ride only where they go.",
                                self.city.transit().map_or(0, |t| t.routes.len())
                            )
                        } else {
                            "The city runs buses, trams and metro by itself again.".to_string()
                        })
                    }),
                    RouteCmd::Add(mode) => self.city.add_route(mode).map(|id| {
                        if let Some(ui) = self.egui.as_mut() {
                            ui.routes.selected = Some(id);
                            ui.routes.adding = true;
                        }
                        Some("New route: click its stops on the map, in order.".to_string())
                    }),
                    RouteCmd::Delete(id) => self.city.delete_route(id).map(|_| None),
                    RouteCmd::AddStop(id, tile) => self.city.route_add_stop(id, tile).map(|_| {
                        let n = self.city.transit().and_then(|t| t.route(id)).map_or(0, |r| r.stops.len());
                        Some(format!("Stop {n} added."))
                    }),
                    RouteCmd::RemoveStop(id, i) => self.city.route_remove_stop(id, i).map(|_| None),
                    RouteCmd::Vehicles(id, n) => self.city.set_route_vehicles(id, n).map(|_| None),
                    RouteCmd::Circular(id, on) => self.city.set_route_circular(id, on).map(|_| None),
                    RouteCmd::Rename(id, name) => self.city.rename_route(id, &name).map(|_| None),
                    RouteCmd::Draw => Ok(Some(match self.city.draw_routes() {
                        0 => "Every network with two stops or more has a route already.".to_string(),
                        n => format!("{n} routes added."),
                    })),
                };
                match done {
                    Ok(Some(said)) => self.say(said),
                    Ok(None) => {}
                    Err(e) => self.say(format!("Routes: {e}.")),
                }
            }
            Command::StayInOffice(for_life) => {
                self.city.stay_in_office(for_life);
                self.say(if for_life { "Mayor for life. Nobody votes here any more." } else { "Back in office, at 50% approval. The council is watching." });
            }
            Command::SetDisasters(on) => {
                if let Some(gb) = self.city.glassbox.as_mut() {
                    gb.disasters_off = !on;
                }
            }
            Command::Strike(id) => {
                if self.city.strike(&id).is_none() {
                    self.say("Nothing for it to strike here");
                }
            }
            Command::SetEvents(on) => self.city.affairs.on = on,
            Command::Event(id) => {
                if let Err(e) = self.city.trigger_event(&id) {
                    self.say(e);
                }
            }
            Command::Decide(i) => {
                if let Err(e) = self.city.decide(i) {
                    self.say(e);
                }
            }
            Command::SaveRegion => {
                if self.region_store() {
                    self.say("Region saved");
                }
            }
        }
        true
    }

    /// Picks up the result of the first-run art installation.
    #[cfg(not(target_os = "android"))]
    fn poll_bake(&mut self) {
        let Some(rx) = &self.bake else { return };
        match rx.try_recv() {
            Ok(outcome) => {
                self.bake = None;
                match outcome {
                    Ok(msg) => {
                        self.skins = Skin::load_all(&self.base_catalog.data_dir);
                        self.apply_skin();
                        let cultures = self.skins.iter().filter(|s| s.era == "Antiquity" && !s.models.is_empty()).count();
                        self.message = Some((format!("{msg}: {cultures} cultures in File > New city"), get_time() + 10.0));
                    }
                    Err(msg) => self.message = Some((msg, get_time() + 10.0)),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                let until = self.message.as_ref().map_or(0.0, |m| m.1);
                if until < get_time() + 1.0 {
                    self.message = Some(("Installing 0 A.D. art in the background (first run)…".into(), get_time() + 2.0));
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.bake = None,
        }
    }

    /// Rebuilds the network arcs when the city or the view changed, and
    /// finds the arc under the mouse.
    fn update_flows(&mut self, cam: &Camera3D, mouse: Vec2, ui_mouse: bool) {
        if !self.flow_view.on || self.city.glassbox.is_none() {
            self.flow_arcs.clear();
            self.flow_key = None;
            self.flow_hover = None;
            return;
        }
        let focus = self.query.map(|(_, t)| t);
        let tick = self.city.glassbox.as_ref().map_or(0, |g| g.tick);
        let key = (tick, self.flow_view.clone(), focus, self.city.layer.revision());
        if self.flow_key.as_ref() != Some(&key) {
            self.flow_arcs = flows::arcs(&self.city, &self.flow_view, focus);
            self.flow_key = Some(key);
        }
        self.flow_hover = if ui_mouse { None } else { flows::pick(&self.flow_arcs, cam, mouse) };
    }

    /// Tints buildings that lack a shown resource, by how much they lack.
    /// Whether the pipes and tunnels underground are shown (and
    /// bulldozed): by hand, or while a water or metro tool is in hand.
    fn underground_view(&self) -> bool {
        self.underground
            || matches!(
                self.active,
                Some(Action::Tool(Some(
                    Tool::WaterPipe
                        | Tool::PumpingStation
                        | Tool::WaterTower
                        | Tool::WaterTreatment
                        | Tool::Waterworks
                        | Tool::SewageOutfall
                        | Tool::MetroLine
                        | Tool::MetroStation
                )))
            )
    }

    fn draw_shortages(&self) {
        let (Some(gb), Some(rules)) = (&self.city.glassbox, self.city.rules()) else { return };
        if !self.flow_view.shortages {
            return;
        }
        let w = self.city.width();
        for ((x, l), s) in self.city.layer.structures() {
            let Some(u) = s.unit.map(|u| u as usize).filter(|&u| u < rules.units.len()) else { continue };
            let def = &rules.units[u];
            let lack: f32 = gb
                .shortfall(rules, u, x, l, w)
                .iter()
                .filter(|(r, _)| self.flow_view.shows(rules, *r))
                .map(|(r, missing)| missing / def.needs.get(&rules.resources[*r].id).copied().unwrap_or(1.0).max(1e-6))
                .fold(0.0, f32::max);
            if lack > 0.0 {
                let (sw, sl) = s.size(self.city.footprints());
                let colour = Color::new(1.0, 0.15, 0.1, 0.25 + 0.45 * lack.min(1.0));
                self.renderer.draw_data_overlay_rect(&self.city.terrain, opencity_core::Rect::sized(x, l, sw, sl), colour);
            }
        }
    }

    fn frame(&mut self) -> bool {
        #[cfg(not(target_os = "android"))]
        self.poll_bake();
        #[cfg(target_arch = "wasm32")]
        self.poll_roman();
        let mouse: Vec2 = mouse_position().into();
        let mouse_delta = mouse - self.last_mouse;
        self.last_mouse = mouse;

        // The egui UI runs first so the map knows whether the pointer/keyboard are taken.
        #[allow(unused_mut)]
        let (mut egui_pointer, mut egui_keyboard, mut egui_on) = (false, false, false);
        #[cfg(not(target_os = "android"))]
        if let Some(mut ui) = self.egui.take() {
            egui_on = true;
            let message = self.message.as_ref().filter(|(_, until)| get_time() < *until).map(|(m, _)| m.clone());
            let holding = self.holding.as_ref().zip(self.holding_months()).map(|(h, (months_run, months_allowed))| holdingui::HoldingView {
                holding: &h.link,
                day: h.day,
                months_run,
                months_allowed,
                population: self.city.population,
                taxes: self.city.taxes_per_month(),
                report: h.report.as_deref(),
            });
            let view = ui_egui::View {
                city: &self.city,
                catalog: &self.catalog,
                active: self.active,
                hover: self.hover,
                query: self.query.map(|(_, t)| t),
                message: message.as_deref(),
                save_path: self.save_file(),
                pack: self.pack.as_ref(),
                skin: self.skin.as_ref(),
                skins: &self.skins,
                skin_choice: &self.skin_choice,
                rulesets: &self.rulesets,
                overlay: self.overlay,
                flows: &self.flow_view,
                flow_hover: self.flow_hover.and_then(|i| self.flow_arcs.get(i)).map(|a| a.stretch),
                underground: self.underground,
                region: self.region.as_ref(),
                holding,
                road_detail: self.renderer.road_detail(),
                roman_blocks: self.roman_offered().then_some(self.roman_on),
            };
            let mut commands = Vec::new();
            egui_macroquad::ui(|ctx| {
                // egui is not told the screen's pixel density (egui-miniquad
                // only passes it on when it changes), so set it here, times
                // the size chosen for the interface.
                let native = ctx.native_pixels_per_point().unwrap_or(1.0);
                ctx.set_zoom_factor(screen_dpi_scale().max(1.0) * ui.zoom_factor() / native);
                commands = ui.show(ctx, &view);
                egui_pointer = ctx.wants_pointer_input() || ctx.is_pointer_over_area();
                egui_keyboard = ctx.wants_keyboard_input();
            });
            self.egui = Some(ui);
            for c in commands {
                if !self.run_command(c) {
                    return false;
                }
            }
        }

        if is_key_pressed(KeyCode::V) && !egui_keyboard && self.city.glassbox.is_some() {
            self.flow_view.on = !self.flow_view.on;
        }
        if is_key_pressed(KeyCode::B) && !egui_keyboard {
            self.underground = !self.underground;
        }
        if is_key_pressed(KeyCode::Escape) && !egui_keyboard {
            if self.active.is_some() || self.query.is_some() {
                self.active = None;
                self.query = None;
                self.drag_start = None;
            } else if !egui_on {
                self.ui.menu_open = !self.ui.menu_open;
            }
        }
        if !self.ui.menu_open && !egui_keyboard {
            if is_key_pressed(KeyCode::Space) {
                self.handle_action(Action::TogglePause);
            }
            if is_key_pressed(KeyCode::F) {
                self.handle_action(Action::ToggleFast);
            }
            // O turns the inspected plant or service.
            if is_key_pressed(KeyCode::O) {
                if let Some((_, (w, l))) = self.query {
                    self.turn_building(w, l);
                }
            }
            if let Some(a) = tool_key() {
                let allowed = |t: Tool| {
                    self.skin.as_ref().is_none_or(|s| s.allows(t.id()))
                        && self.city.rules().is_none_or(|r| r.allows(t.id()))
                        && self.city.tool_locked_by(t).is_none()
                        && self.city.tool_obsolete(t).is_none()
                };
                // P lays the street of the age: asphalt, else paved, else dirt.
                let a = match a {
                    Action::Tool(Some(Tool::Road)) => {
                        [Tool::Road, Tool::PavedStreet, Tool::DirtRoad].into_iter().find(|&t| allowed(t)).map(|t| Action::Tool(Some(t)))
                    }
                    Action::Tool(Some(t)) => allowed(t).then_some(a),
                    _ => Some(a),
                };
                if let Some(a) = a {
                    self.handle_action(a);
                }
            }
        }

        let ui_mouse = if egui_on { egui_pointer } else { self.ui.has_mouse() };
        let bounds = vec2(self.city.width() as f32, self.city.length() as f32);
        let gesture = !self.ui.menu_open && self.camera.handle_touch(bounds);
        if gesture {
            // A second finger cancels any tool drag.
            self.drag_start = None;
        } else if !self.ui.menu_open {
            self.camera.handle_input(bounds, mouse_delta, ui_mouse);
            // Without a tool, dragging with the left button / one finger pans.
            if self.active.is_none() && !ui_mouse && is_mouse_button_down(MouseButton::Left) && !is_mouse_button_pressed(MouseButton::Left) {
                self.camera.pan(-mouse_delta.x * 0.08, mouse_delta.y * 0.08, bounds);
            }
        }
        let speed = self.city.speed;
        // A holding stands still once it has had its months for the day.
        self.holding_check();
        if self.ui.menu_open || self.holding_waits() {
            self.city.speed = Speed::Paused;
        }
        // Without the research window (classic interface, Android) the
        // city researches by itself, in the order the rules list projects.
        #[cfg(not(target_os = "android"))]
        let auto = self.egui.is_none();
        #[cfg(target_os = "android")]
        let auto = true;
        if let Some(gb) = self.city.glassbox.as_mut() {
            gb.auto_research = auto;
        }
        // The classic interface has no way to answer a lost vote, or a question.
        if auto {
            self.city.affairs.on = false;
            self.city.mayor.elections = false;
        }
        let t = get_time();
        self.city.update(get_frame_time().min(0.25) as f64 * 1000.0);
        self.region_month();
        self.region_poll();
        self.watch_borders();
        // News from the city (the family's visits…).
        if let Some(m) = self.city.messages.pop() {
            self.city.messages.clear();
            self.audio.play_ui(audio::Ui::of_message(&m));
            self.message = Some((m, get_time() + 6.0));
        }
        // Disaster notices, with a look at the scene.
        if let Some(e) = self.city.notices.pop() {
            self.city.notices.clear();
            self.audio.play_ui(audio::Ui::Alarm);
            let fallout = self.city.rules().and_then(|r| r.disaster(&e.id)).is_some_and(|d| d.fallout.is_some());
            let what = if e.burning {
                "on fire"
            } else if fallout {
                "evacuated"
            } else {
                "hit"
            };
            let lost = if e.hit == 1 { format!("1 building {what}") } else { format!("{} buildings {what}", e.hit) };
            let after = if fallout { ". The land around stays unfit to live on for years (View > Data layer)." } else { "" };
            self.message = Some((format!("{} at {}, {}: {lost}{after}", e.name, e.at.0, e.at.1), get_time() + if fallout { 12.0 } else { 6.0 }));
        }
        self.city.speed = speed;
        let t = phase(0, t);

        let cam = self.camera.camera();
        let hover = if ui_mouse { None } else { pick_tile(&cam, &self.city.terrain, mouse) };
        self.hover = hover;
        self.update_flows(&cam, mouse, ui_mouse);
        let t = phase(1, t);

        // Map interaction.
        // Adding stops to a route takes the click from the tool in hand.
        #[cfg(not(target_os = "android"))]
        let picking = self.egui.as_ref().and_then(|ui| ui.routes.picking());
        #[cfg(target_os = "android")]
        let picking: Option<u32> = None;
        if let (Some(id), Some(tile), true) = (picking, hover, !ui_mouse && is_mouse_button_pressed(MouseButton::Left)) {
            #[cfg(not(target_os = "android"))]
            self.run_command(ui_egui::Command::Route(routesui::RouteCmd::AddStop(id, tile)));
            #[cfg(target_os = "android")]
            let _ = (id, tile);
        } else if !ui_mouse && is_mouse_button_pressed(MouseButton::Left) {
            match self.active {
                Some(Action::Query) => self.query = hover.map(|h| (mouse, h)),
                Some(Action::Tool(Some(_))) => self.drag_start = hover,
                _ => {}
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            if let (Some(start), Some(Action::Tool(Some(tool)))) = (self.drag_start.take(), self.active) {
                let end = if tool.is_area() { hover.unwrap_or(start) } else { start };
                // Underground, the bulldozer digs up pipes and leaves the surface.
                let done = if tool == Tool::Destroy && self.underground_view() { self.city.dig_up(start, end) } else { self.city.apply_tool(tool, start, end) };
                match done {
                    Ok(o) => {
                        self.audio.play(o.sound);
                        // A landmark is placed once.
                        if tool == Tool::Landmark {
                            self.active = None;
                            self.city.landmark = None;
                        }
                    }
                    Err(e) => self.say(e.to_string()),
                }
            }
        }

        // 3D scene.
        self.renderer.atmosphere = render::Atmosphere::of(self.city.hour(), self.city.season(), self.city.weather, self.day_night);
        let sky = self.renderer.look().sky;
        let sky = [sky[0] * self.renderer.atmosphere.sky.x, sky[1] * self.renderer.atmosphere.sky.y, sky[2] * self.renderer.atmosphere.sky.z];
        clear_background(Color::new(sky[0], sky[1], sky[2], 1.0));
        // The skin's sky panorama, lit like the plain sky.
        if let Some(path) = self.renderer.look().skybox.clone() {
            let tex = self.renderer.ui_texture(&path);
            let a = self.renderer.atmosphere.sky;
            set_default_camera();
            render::draw_sky(&tex, self.camera.yaw, self.camera.pitch, [a.x, a.y, a.z]);
        }
        set_camera(&cam);
        self.renderer.draw_city(&self.city, &cam);
        if self.renderer.look().smoke {
            let (white, black) = (self.renderer.ui_texture("graphism/texture/smoke_white.png"), self.renderer.ui_texture("graphism/texture/smoke_black.png"));
            let a = self.renderer.atmosphere.sky;
            render::draw_smoke(&self.city, &cam, self.camera.target, get_time(), [&white, &black], ((a.x + a.y + a.z) / 3.0).clamp(0.25, 1.0));
        }
        if self.renderer.turbine_blades() {
            let a = self.renderer.atmosphere.sky;
            // Without the weather on the map they turn at an even pace.
            let wind = if self.day_night { self.city.sky()[1] } else { 1.0 };
            render::draw_turbines(&self.city, self.camera.target, get_time(), wind, ((a.x + a.y + a.z) / 3.0).clamp(0.25, 1.0));
        }
        if let Some(r) = self.region.as_ref() {
            render::draw_crossings(&self.city, &region_gates(r, &self.crossings));
        }
        if self.city.glassbox.as_ref().is_some_and(|g| !g.afflictions.is_empty()) {
            let t = ["alert_fire", "alert_flood", "alert_sick"].map(|n| self.renderer.ui_texture(&format!("graphism/texture/{n}.png")));
            let smoke = self.renderer.ui_texture("graphism/texture/smoke_black.png");
            render::draw_afflictions(&self.city, &cam, get_time(), [&t[0], &t[1], &t[2], &smoke]);
        }
        render::draw_sensors(&self.city);
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = self.egui.as_ref().filter(|ui| ui.districts.open) {
            render::draw_districts(&self.city, ui.districts.selected);
        }
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = self.egui.as_ref().filter(|ui| ui.routes.open && self.city.manual_routes()) {
            // The ways are looked up again when the routes change, and
            // every second for streets built or pulled down meanwhile.
            let stamp = (self.city.transit().map_or(0, |t| t.rev), (get_time() as u64));
            if self.route_ways.0 != stamp {
                let ids: Vec<u32> = self.city.transit().map(|t| t.routes.iter().map(|r| r.id).collect()).unwrap_or_default();
                self.route_ways = (stamp, ids.into_iter().map(|id| (id, self.city.route_path(id))).collect());
            }
            render::draw_routes(&self.city, &self.route_ways.1, ui.routes.selected, ui.routes.picking().is_some().then_some(hover).flatten());
        }
        if let (true, Some((rain, amount))) = (self.day_night, self.renderer.atmosphere.precipitation) {
            render::draw_precipitation(self.camera.target, get_time(), rain, amount);
        }
        phase(2, t);
        if let (Some(li), Some(gb), Some(rules)) = (self.overlay, &self.city.glassbox, self.city.rules()) {
            // A map layer of the rules, or one of the society maps after them.
            if let Some(opencity_core::society::Overlay { colour: c, min, max, values, zoned, palette }) = gb.overlay(rules, li) {
                let w = self.city.width();
                for l in 0..self.city.length() {
                    for x in 0..w {
                        if zoned && !self.city.layer.structure_at(x, l).is_some_and(|s| s.code.is_zone()) {
                            continue;
                        }
                        // A map of categories: each in its colour.
                        if !palette.is_empty() {
                            let k = values.get((l * w + x) as usize).copied().unwrap_or(0.0).round() as usize;
                            if let Some(p) = k.checked_sub(1).and_then(|k| palette.get(k)) {
                                self.renderer.draw_data_overlay(&self.city.terrain, x, l, Color::new(p[0], p[1], p[2], 0.7));
                            }
                            continue;
                        }
                        let v = (values.get((l * w + x) as usize).copied().unwrap_or(0.0) - min) / (max - min);
                        if v > 0.03 {
                            self.renderer.draw_data_overlay(&self.city.terrain, x, l, Color::new(c[0], c[1], c[2], (v * 0.75).min(0.75)));
                        }
                    }
                }
            }
        }
        // The way of the resident followed, and where they are now.
        #[cfg(not(target_os = "android"))]
        if let Some(f) = self.egui.as_ref().and_then(|u| u.follow) {
            if let Some(r) = residentui::resident(&self.city, f) {
                let (_, from, to) = residentui::now(&r, self.city.hour());
                if self.follow_path.as_ref().is_none_or(|p| p.0 != from || p.1 != to) {
                    self.follow_path = Some((from, to, residentui::route(&self.city, from, to)));
                }
                if let Some((_, _, path)) = &self.follow_path {
                    for &(x, l) in path {
                        self.renderer.draw_overlay(&self.city.terrain, opencity_core::Rect::tile(x, l), Color::new(0.3, 0.85, 1.0, 0.45));
                    }
                }
                for (p, col) in [(r.home.at, Color::new(0.4, 1.0, 0.5, 0.6)), (to, Color::new(1.0, 0.85, 0.2, 0.7))] {
                    self.renderer.draw_overlay(&self.city.terrain, opencity_core::Rect::tile(p.0, p.1), col);
                }
            }
        }
        if self.underground_view() {
            // The surface fades back; the pipes show through it.
            set_default_camera();
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.03, 0.05, 0.09, 0.55));
            set_camera(&cam);
            let focus = match self.active {
                Some(Action::Tool(Some(Tool::MetroLine | Tool::MetroStation))) => render::Underground::Metro,
                Some(Action::Tool(Some(
                    Tool::WaterPipe | Tool::PumpingStation | Tool::WaterTower | Tool::WaterTreatment | Tool::Waterworks | Tool::SewageOutfall,
                ))) => render::Underground::Water,
                _ => render::Underground::All,
            };
            self.renderer.draw_pipes(&self.city, focus);
        }
        if self.flow_view.on {
            self.draw_shortages();
            self.renderer.draw_flows(&self.flow_arcs, &cam, get_time(), self.flow_hover);
        }
        if let Some(Action::Tool(Some(tool))) = self.active {
            if let (Some(start), Some(cur)) = (self.drag_start, hover) {
                let code = tool.structure();
                if code.is_some_and(|c| c.is_path()) || tool == Tool::MetroLine {
                    for (w, l) in BuildingLayer::path_route(opencity_core::Rect::new(start, cur)) {
                        self.renderer.draw_overlay(&self.city.terrain, opencity_core::Rect::tile(w, l), Color::new(1.0, 1.0, 0.2, 0.45));
                    }
                } else if tool.is_area() {
                    let color = if tool == Tool::Destroy { Color::new(1.0, 0.2, 0.1, 0.4) } else { Color::new(0.2, 0.6, 1.0, 0.4) };
                    self.renderer.draw_overlay(&self.city.terrain, opencity_core::Rect::new(start, cur), color);
                }
            } else if let Some((w, l)) = hover {
                let r = match tool.structure() {
                    Some(c) if c.is_block() => self.city.block_rect(c, w, l),
                    _ => opencity_core::Rect::tile(w, l),
                };
                let ok = self.city.can_place(tool, w, l);
                let color = if ok { Color::new(0.1, 1.0, 0.2, 0.45) } else { Color::new(1.0, 0.1, 0.1, 0.45) };
                self.renderer.draw_overlay(&self.city.terrain, r, color);
            }
        } else if let Some((w, l)) = hover {
            self.renderer.draw_overlay(&self.city.terrain, opencity_core::Rect::tile(w, l), Color::new(1.0, 1.0, 1.0, 0.25));
        }

        // 2D overlay.
        set_default_camera();
        if self.no_ui {
            return true;
        }
        if egui_on {
            #[cfg(not(target_os = "android"))]
            egui_macroquad::draw();
            return true;
        }
        let message = self.message.as_ref().filter(|(_, until)| get_time() < *until).map(|(m, _)| m.clone());
        if let Some((at, (w, l))) = self.query {
            let info = self.city.query(w, l).map(|i| {
                let name = self
                    .city
                    .layer
                    .structure_at(w, l)
                    .and_then(|s| self.catalog.get(s.graphic))
                    .and_then(|e| e.name.clone())
                    .unwrap_or_else(|| format!("{:?}", i.code));
                (name, i)
            });
            self.ui.draw_query(at + vec2(12.0, 12.0), info);
        }
        if let Some(a) = self.ui.draw(&self.city, self.active, message.as_deref()) {
            if !self.handle_action(a) {
                return false;
            }
        }
        if let Some((w, l)) = hover {
            draw_text(&format!("{w},{l}"), 8.0, screen_height() - 10.0, 20.0, WHITE);
        }
        true
    }
}

#[macroquad::main(window_conf)]
async fn main() -> Result<()> {
    #[cfg(target_os = "android")]
    opencity_assets::set_file_reader(apk_reader);
    #[cfg(target_arch = "wasm32")]
    web::preload().await?;
    let s = startup();
    if let Some(z) = s.args.ui_scale.filter(|z| *z > 0.0) {
        let _ = ui::USER_SCALE.set(z);
    }
    let data_dir = find_data_dir(s.args.data_dir.as_deref())?;
    let catalog = Catalog::load(&data_dir)?;
    let mut city = match (&s.args.load, &s.args.geojson) {
        (Some(p), _) => load_city(p, &catalog)?,
        (None, Some(g)) => import_geojson(g, s.args.date.as_deref(), s.args.rules.as_deref(), s.args.units_per_tile, s.args.world.as_deref(), &catalog)?,
        (None, None) => new_city(&s.settings, s.args.seed.unwrap_or(s.settings.map.seed), &catalog, s.args.demo || s.args.roman_demo)?,
    };
    let rulesets = opencity_assets::rules::load_all(&data_dir);
    if let Some(id) = &s.args.game_rules {
        match rulesets.iter().find(|r| &r.id == id) {
            Some(r) => city.use_rules(r.clone()),
            None => log::warn!("unknown rules {id}"),
        }
        if let Some(g) = city.glassbox.as_mut().filter(|_| s.args.builder) {
            g.builder = true;
        }
        // A new city plays with every mechanic the rules describe but
        // ageing utilities (switched on from ⚙ Mechanics).
        if let Some(g) = city.glassbox.as_mut().filter(|_| s.args.load.is_none()) {
            g.set_mechanics(opencity_core::society::Mechanics::NEW_CITY);
        }
    }
    attach_saved_rules(&mut city, &rulesets);
    if s.args.demo {
        scenario::demo_town(&mut city);
    }
    if s.args.roman_demo {
        scenario::roman_demo(&mut city);
    }
    let target = city.date.year + s.args.simulate_years;
    while city.date.year < target {
        city.update(opencity_core::city::MS_PER_DAY);
    }
    if let Some(p) = s.settings_path.as_ref().filter(|p| p.exists()) {
        log::info!("settings: {}", p.display());
    }
    let audio_on = !(s.args.no_audio || !s.settings.audio.enabled || s.args.screenshot.is_some());
    // Browsers allow sound only after the player has clicked or typed, and
    // decoding the clips waits for that: load them after the first input.
    #[cfg(target_arch = "wasm32")]
    let mut audio_later = audio_on;
    // The clips decoding, polled a little each frame so a browser that
    // never finishes (no sound device, autoplay refused) stalls nothing.
    #[cfg(target_arch = "wasm32")]
    let mut audio_loading: Option<std::pin::Pin<Box<dyn std::future::Future<Output = Audio>>>> = None;
    #[cfg(target_arch = "wasm32")]
    let audio = Audio::disabled();
    #[cfg(not(target_arch = "wasm32"))]
    let audio = if audio_on { Audio::load(&catalog, s.settings.audio.volume).await } else { Audio::disabled() };
    let mut renderer = Renderer::new(catalog.clone());
    // Automated runs (screenshots, benchmarks) ignore the remembered choice.
    let automated = s.args.screenshot.is_some() || s.args.bench_frames.is_some();
    // Phones (a small screen) start with simple streets until told otherwise.
    let small = screen_width().min(screen_height()) / screen_dpi_scale().max(1.0) < 600.0 && !automated;
    let default_detail = if small && s.settings.graphics.roads == RoadDetail::Full { RoadDetail::Simple } else { s.settings.graphics.roads };
    renderer.set_road_detail(s.args.roads.or_else(|| (!automated).then(remembered_road_detail).flatten()).unwrap_or(default_detail));
    let ui = Ui::new(&mut renderer);
    log::info!("city {}: {}×{} tiles", city.meta.name.as_deref().unwrap_or("(unnamed)"), city.width(), city.length());
    let skins = Skin::load_all(&data_dir);
    // An address instead of a file is for the browser build, which
    // downloads the kit when it is first wanted.
    let roman_address = s.args.roman_kit.as_ref().map(|p| p.to_string_lossy().into_owned()).filter(|p| p.contains("://"));
    let roman_file = if roman_address.is_some() { None } else { s.args.roman_kit.as_deref() };
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(a) = &roman_address {
        log::warn!("--roman-kit {a}: only the browser build downloads the kit; give a file");
    }
    let roman_kit = load_roman_kit(&data_dir, roman_file, s.args.roman_boxes);
    let mut game = Game {
        camera: OrbitCamera::new(city.width(), city.length()),
        city,
        base_catalog: catalog.clone(),
        catalog,
        skins,
        skin: None,
        rulesets,
        overlay: None,
        // The Roman demo is an ancient town, unless told otherwise.
        skin_choice: s
            .args
            .skin
            .as_ref()
            .map(|id| if id == "none" { None } else { Some(id.clone()) })
            .or_else(|| s.args.roman_demo.then(|| Some("antiquity".to_string()))),
        renderer,
        ui,
        audio,
        active: None,
        drag_start: None,
        query: None,
        message: None,
        last_mouse: mouse_position().into(),
        resume_speed: Speed::Normal,
        hover: None,
        #[cfg(not(target_os = "android"))]
        route_ways: Default::default(),
        flow_view: Default::default(),
        underground: false,
        flow_arcs: Vec::new(),
        flow_key: None,
        flow_hover: None,
        region: None,
        joining: None,
        day_night: true,
        pack: find_pack(&data_dir, s.args.pack.as_deref()),
        crossings: Vec::new(),
        follow_path: None,
        #[cfg(not(target_os = "android"))]
        egui: (!s.args.classic_ui).then(|| ui_egui::EguiUi::new(&s.settings.map)),
        // Never in automated runs (screenshots, benchmarks, CI).
        #[cfg(not(target_os = "android"))]
        bake: if s.args.no_auto_bake || s.args.screenshot.is_some() || s.args.bench_frames.is_some() { None } else { bake::start(&data_dir, s.args.bake_0ad) },
        holding: None,
        no_ui: false,
        roman_on: s.args.roman_blocks || s.args.roman_boxes || s.args.roman_demo || s.settings.graphics.roman_blocks,
        roman_installed: roman_kit.is_some(),
        // With a kit at hand (boxes, or one packed into the page's own
        // data) nothing is downloaded.
        #[cfg(target_arch = "wasm32")]
        roman_tried: roman_kit.is_some(),
        roman_kit,
        #[cfg(target_arch = "wasm32")]
        roman_url: roman_address.unwrap_or_else(|| ROMAN_KIT_URL.to_string()),
        #[cfg(target_arch = "wasm32")]
        roman_download: None,
    };
    game.apply_skin();
    game.crossings = game.city.crossings();
    if let (Some(gb), Some(m)) = (game.city.glassbox.as_mut(), s.args.mechanics) {
        gb.set_mechanics(m);
    }
    // The society maps and figures are worked out every few ticks: have
    // them at once for a city just opened.
    if let Some(gb) = game.city.glassbox.as_mut() {
        gb.refresh_society(&game.city.layer, &game.city.terrain);
    }
    if let (Some(name), Some(rules)) = (&s.args.overlay, game.city.rules().cloned()) {
        // A layer, or a society map (`desire.high`, `people.commute`…).
        game.overlay = rules.layer(name).or_else(|| {
            let gb = game.city.glassbox.as_mut()?;
            gb.society_maps(&rules).iter().position(|m| m.id == *name).map(|k| rules.layers.len() + k)
        });
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_mechanics, game.egui.as_mut()) {
        ui.open_mechanics();
    }
    #[cfg(not(target_os = "android"))]
    if let (Some(id), Some(ui)) = (&s.args.show_new_city, game.egui.as_mut()) {
        ui.open_new_city(&game.skins, id);
    }
    #[cfg(not(target_os = "android"))]
    if let (Some(preset), Some(ui)) = (&s.args.show_graphs, game.egui.as_mut()) {
        ui.open_graphs(preset);
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_policies, game.egui.as_mut()) {
        ui.open_policies();
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_news, game.egui.as_mut()) {
        ui.open_news();
    }
    #[cfg(not(target_os = "android"))]
    if s.args.show_routes {
        let _ = game.city.set_manual_routes(true);
        let first = game.city.transit().and_then(|t| t.routes.first()).map(|r| r.id);
        if let Some(ui) = game.egui.as_mut() {
            ui.open_routes();
            ui.routes.selected = first;
        }
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_election, game.egui.as_mut()) {
        ui.open_election();
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_neighbourhoods, game.egui.as_mut()) {
        ui.districts.open = true;
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_rewards, game.egui.as_mut()) {
        ui.open_rewards();
    }
    #[cfg(not(target_os = "android"))]
    if let (true, Some(ui)) = (s.args.show_deals, game.egui.as_mut()) {
        ui.open_deals();
    }
    #[cfg(not(target_os = "android"))]
    if let (Some(spec), Some(ui)) = (&s.args.follow, game.egui.as_mut()) {
        let p: Vec<u32> = spec.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [x, y] = p[..] {
            let home = game.city.layer.origin_of(x, y).unwrap_or((x, y));
            ui.follow = Some(residentui::Follow { home, n: 0 });
        }
    }
    if let Some(id) = &s.args.event {
        if let Err(e) = game.city.trigger_event(id) {
            log::warn!("--event: {e}");
        }
    }
    if let Some(m) = s.args.month {
        game.city.date.month = m.clamp(1, 12);
    }
    if let Some(h) = s.args.at_hour {
        game.city.date.day = (((h - opencity_core::city::DAWN_HOUR as f32).rem_euclid(24.0) / 24.0 * 30.0) as u32 + 1).min(30);
    }
    if let Some(w) = &s.args.weather {
        use opencity_core::city::Weather;
        game.city.weather = match w.as_str() {
            "cloudy" => Weather::Cloudy,
            "rain" => Weather::Rain,
            "storm" => Weather::Storm,
            "snow" => Weather::Snow,
            _ => Weather::Clear,
        };
    }
    if let Some(url) = &s.args.join {
        let slot: Vec<u32> = s.args.slot.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let slot = [slot.first().copied().unwrap_or(0), slot.get(1).copied().unwrap_or(0)];
        game.joining = Some(region::join(&save_path(), url, &s.args.player, slot));
        game.region_poll();
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = game.egui.as_mut() {
            ui.open_region();
        }
    }
    if let Some(pack) = game.pack.clone() {
        log::info!("pack: {}", pack.name);
        game.start_scenario(&pack.scenario);
        // Carry on from the pack's save, in the pack's skin.
        let saved = game.save_file();
        if saved.is_file() && s.args.load.is_none() {
            match load_city(&saved, &game.catalog) {
                Ok(c) => {
                    game.set_city(c);
                    game.say(format!("Welcome back to {}", pack.name));
                }
                Err(e) => game.say(format!("Cannot open the saved game: {e:#}")),
            }
        }
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = game.egui.as_mut() {
            ui.open_goals();
        }
    } else if let Some(id) = &s.args.scenario {
        game.start_scenario(id);
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = game.egui.as_mut() {
            ui.open_goals();
        }
    }
    if let Some(link) = &s.args.holding {
        // A file with the link (or its JSON), else the link itself.
        let text = std::fs::read_to_string(link).unwrap_or_else(|_| link.clone());
        game.holding_open(&text);
    }
    if let Some(dir) = &s.args.region {
        if dir.join("region.json").is_file() || dir.is_file() {
            game.region_open(dir);
        } else {
            let name = dir.file_name().map_or("Region".to_string(), |n| n.to_string_lossy().into_owned());
            let r = opencity_core::region::Region::new(&name, [3, 3], 64, 7, s.args.game_rules.clone());
            match region::RegionSession::create(dir, r) {
                Ok(session) => {
                    game.region = Some(session);
                    game.region_goto([0, 0]);
                }
                Err(e) => log::warn!("region: {e:#}"),
            }
        }
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = game.egui.as_mut() {
            ui.open_region();
        }
    }
    #[cfg(not(target_os = "android"))]
    if let Some((x, y)) = s.args.inspect.as_deref().and_then(|v| v.split_once(',')) {
        if let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse()) {
            game.run_command(ui_egui::Command::Inspect((x, y)));
            game.flow_view.focus_only = !s.args.show_network;
            if let Some(d) = s.args.zoom {
                game.camera.target = macroquad::prelude::vec3(x as f32 + 0.5, game.camera.target.y, y as f32 + 0.5);
                game.camera.distance = d;
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    if let (Some(tech), Some(ui)) = (&s.args.show_research, game.egui.as_mut()) {
        ui.open_research();
        // The demo town starts with everything researched: start over.
        if let Some(gb) = game.city.glassbox.as_mut() {
            gb.researched.clear();
            gb.set_research(Some(tech));
        }
    }
    #[cfg(not(target_os = "android"))]
    if let (Some(what), Some(id)) = (&s.args.show_rules, game.city.rules().map(|r| r.id.clone())) {
        let dir = game.base_catalog.data_dir.clone();
        if let Some(ui) = game.egui.as_mut() {
            ui.rules_editor.show(&dir, &id, what);
        }
    }
    #[cfg(not(target_os = "android"))]
    if let (Some(g), Some(ui)) = (&s.args.show_tools, game.egui.as_mut()) {
        ui.open_tools(g);
    }
    game.underground = s.args.underground;
    if s.args.show_network {
        game.flow_view.on = true;
        #[cfg(not(target_os = "android"))]
        if let Some(ui) = game.egui.as_mut() {
            ui.open_network();
        }
    }
    if s.args.screenshot.is_some() && s.args.zoom.is_none() {
        game.camera.distance *= 0.75;
        game.camera.pitch = 38f32.to_radians();
    }
    if s.args.roman_demo {
        // Look at the whole town from the south-east.
        if let Some((centre, size)) = kitview::town_bounds(&game.city) {
            // The eye turns about a point on the town's ground, so views
            // from street level (--look-at) stay above it.
            let ground = game.city.terrain.tile_max(centre.x as u32, centre.y as u32) as f32;
            game.camera.target = macroquad::prelude::vec3(centre.x, ground, centre.y);
            game.camera.distance = size.max_element() * 1.25;
            game.camera.yaw = 35f32.to_radians();
            game.camera.pitch = 36f32.to_radians();
        }
    }
    if let Some(spec) = &s.args.look_at {
        let v: Vec<f32> = spec.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [x, y, rest @ ..] = v.as_slice() {
            game.camera.target = macroquad::prelude::vec3(x + 0.5, game.camera.target.y, y + 0.5);
            if let Some(d) = rest.first() {
                game.camera.distance = *d;
            }
            if let Some(turn) = rest.get(1) {
                game.camera.yaw = turn.to_radians();
            }
            if let Some(tilt) = rest.get(2) {
                game.camera.pitch = tilt.to_radians();
            }
        }
    }
    game.no_ui = s.args.no_ui;
    let mut frames = 0;
    let bench_start = get_time();
    loop {
        if !game.frame() {
            break;
        }
        frames += 1;
        if let Some(n) = s.args.bench_frames {
            if frames == 10 {
                BENCH_T0.set(get_time()).ok();
            }
            if frames == n + 10 {
                let t0 = BENCH_T0.get().copied().unwrap_or(bench_start);
                println!("bench: {n} frames, {:.2} ms/frame, {} structures", (get_time() - t0) * 1000.0 / n as f64, game.city.layer.structures().count());
                if let Ok(p) = PHASES.lock() {
                    let total = (n + 10) as f64;
                    println!(
                        "bench phases (ms/frame): simulate {:.2}, pick {:.2}, draw {:.2}",
                        p[0] * 1000.0 / total,
                        p[1] * 1000.0 / total,
                        p[2] * 1000.0 / total
                    );
                }
                let total = (n + 10) as f64;
                if let Some((calls, triangles)) = game.renderer.gpu_drawn() {
                    println!(
                        "bench scene: {:.0} draw calls, {:.0} triangles a frame (terrain, roads and buildings)",
                        calls as f64 / total,
                        triangles as f64 / total
                    );
                }
                if let Some(r) = game.renderer.kit_report() {
                    println!(
                        "bench roman blocks: {} blocks, {} houses ({} shops), {} modules placed; {} drawn in {} draw calls, {} triangles; blocks by level of detail {:?}",
                        r.blocks, r.lots, r.shops, r.pieces, r.drawn, r.draw_calls, r.triangles, r.levels
                    );
                }
                break;
            }
        }
        if let Some(path) = &s.args.screenshot {
            if frames == 5 {
                let img = get_screen_data();
                let (w, h) = (img.width as u32, img.height as u32);
                let mut out = image::RgbaImage::from_raw(w, h, img.bytes).context("screenshot buffer")?;
                image::imageops::flip_vertical_in_place(&mut out);
                out.save(path)?;
                log::info!("screenshot saved to {}", path.display());
                break;
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if audio_later && (is_mouse_button_released(MouseButton::Left) || get_last_key_pressed().is_some()) {
                audio_later = false;
                let (catalog, volume) = (game.base_catalog.clone(), s.settings.audio.volume);
                audio_loading = Some(Box::pin(async move { Audio::load(&catalog, volume).await }));
            }
            if let Some(f) = audio_loading.as_mut() {
                let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
                if let std::task::Poll::Ready(audio) = f.as_mut().poll(&mut cx) {
                    game.audio = audio;
                    audio_loading = None;
                }
            }
        }
        next_frame().await;
    }
    Ok(())
}
