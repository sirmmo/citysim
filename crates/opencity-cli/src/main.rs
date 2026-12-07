//! Headless OpenCity.

mod mcp;
mod region_server;

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use opencity_assets::{find_data_dir, Catalog};
use opencity_core::{save, scenario, society::Mechanics, City, Footprints, StructureCode, Terrain};
use opencity_mapgen::{MapParams, Relief, Shape, TreeDensity, Water};

#[derive(Parser)]
#[command(version, about = "Headless OpenCity: create, simulate, inspect and convert cities")]
struct Cli {
    /// Data directory (the one containing graphism.conf).
    #[arg(long, global = true, env = "OPENCITY_DATA")]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Generate a new city and save it.
    New {
        #[command(flatten)]
        map: MapArgs,
        /// Lay out the demo town.
        #[arg(long)]
        demo: bool,
        /// GlassBox game rules (e.g. "glassbox"); default: classic OpenCity rules.
        #[arg(long)]
        game_rules: Option<String>,
        /// Mechanics to play with (GlassBox rules): `default` (a new
        /// city's: all but ageing), `all`, `none`, or a list of classes,
        /// caps, commute, cohorts, branches, deals, rewards, jails, fire,
        /// ageing, preservation (`default,ageing` adds to the default).
        #[arg(long, value_parser = parse_mechanics, default_value = "default")]
        mechanics: Mechanics,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Run the simulation for a number of years and print yearly statistics.
    Simulate {
        /// City to load (a new map is generated otherwise).
        #[arg(long)]
        load: Option<PathBuf>,
        #[command(flatten)]
        map: MapArgs,
        #[arg(long)]
        demo: bool,
        /// GlassBox game rules (e.g. "glassbox"); default: classic OpenCity rules.
        #[arg(long)]
        game_rules: Option<String>,
        #[arg(long, default_value_t = 10)]
        years: u32,
        #[arg(long)]
        save: Option<PathBuf>,
        /// Write the GlassBox metrics (one row per tick) to this CSV file.
        #[arg(long)]
        metrics: Option<PathBuf>,
        /// Leave a sensor at a tile before the run: `W,L` or `NAME@W,L`
        /// (repeatable). On a road it counts the trips driving past, on a
        /// building what arrives and leaves; anywhere, the maps.
        #[arg(long = "sensor", value_name = "[NAME@]W,L")]
        sensors: Vec<String>,
        /// Write each sensor's readings to `<DIR>/<name>.csv` after the run.
        #[arg(long, value_name = "DIR")]
        sensor_csv: Option<PathBuf>,
        /// Keep traffic the same at any hour (no rush hours).
        #[arg(long)]
        no_tides: bool,
        /// Let the city vote its mayor out: the run then ends there.
        #[arg(long)]
        elections: bool,
        /// Let events of the rules come up; nobody answers their
        /// questions, so each takes its last choice after three months.
        #[arg(long)]
        events: bool,
        /// Make an event happen before the run, by its id (repeatable).
        #[arg(long = "event", value_name = "ID")]
        trigger: Vec<String>,
        /// Mechanics to play with (GlassBox rules): `default` (all but
        /// ageing), `all`, `none`, or a list of classes, caps, commute,
        /// cohorts, branches, deals, rewards, jails, fire, ageing,
        /// preservation. Default: `default` for a new city, as saved for a
        /// loaded one.
        #[arg(long, value_parser = parse_mechanics)]
        mechanics: Option<Mechanics>,
        /// Build with a tool before the run: `TOOL@W,L` or `TOOL@W,L,W2,L2`
        /// (repeatable; tool ids as in the game, e.g. school, park, road;
        /// `landmark=ID@W,L` for an earned reward or a signed deal).
        #[arg(long = "place", value_name = "TOOL@W,L")]
        place: Vec<String>,
    },
    /// Print a summary of a saved city.
    Info { file: PathBuf },
    /// Convert a save file from the original C++ OpenCity.
    ImportLegacy { input: PathBuf, output: PathBuf },
    /// Build a city from GeoJSON or Overpass JSON (OpenFantasyMap, OpenHistoryMap, OSM...).
    ImportGeojson {
        input: PathBuf,
        #[command(flatten)]
        geo: GeoArgs,
        /// Simulate this many years after the import.
        #[arg(long, default_value_t = 0)]
        years: u32,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Write a saved city as GeoJSON (OSM-style tags + opencity:* properties).
    ExportGeojson {
        input: PathBuf,
        /// Skip water tiles and elevation points.
        #[arg(long)]
        no_terrain: bool,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Write a saved city as open data, like a real city's: building
    /// footprints, street segments, land use, zones, the trips between them
    /// and a GTFS feed of the transit routes, with a script that loads it
    /// all with city2graph.
    ExportData {
        input: PathBuf,
        /// A folder, or a file ending in `.zip`.
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Download 0 A.D. art from its official repository and convert it into
    /// the ancient culture skins (no Docker needed).
    #[command(name = "bake-0ad")]
    Bake0ad {
        /// Read a local 0 A.D. checkout instead of downloading.
        #[arg(long)]
        from: Option<PathBuf>,
        /// Download cache (default: the user cache directory).
        #[arg(long)]
        cache: Option<PathBuf>,
    },
    /// Run a local MCP server on stdin/stdout, so AI assistants (Claude Code,
    /// Claude Desktop, other MCP clients) can build, run and inspect cities.
    /// Add it with `claude mcp add citysim -- opencity-cli mcp`.
    Mcp {
        /// City to open at start (a new one can be made with the new_city tool).
        #[arg(long)]
        load: Option<PathBuf>,
    },
    /// Host a region for several players: each claims a town and plays it
    /// in their own game (File > Join region server…), which sends its
    /// summary every month; neighbours trade and share culture.
    RegionServer {
        /// Folder holding region.json (created if missing).
        #[arg(long)]
        dir: PathBuf,
        #[arg(long, default_value = "0.0.0.0:8077")]
        listen: String,
        /// For a new region: its name, slots across and down, tiles per map, rules.
        #[arg(long, default_value = "Region")]
        name: String,
        #[arg(long, default_value_t = 3)]
        across: u32,
        #[arg(long, default_value_t = 3)]
        down: u32,
        #[arg(long, default_value_t = 64)]
        map_size: u32,
        #[arg(long, default_value = "glassbox")]
        game_rules: String,
    },
    /// Render a top-down PNG of a city (or of a freshly generated map).
    Render {
        #[arg(long)]
        load: Option<PathBuf>,
        #[command(flatten)]
        map: MapArgs,
        /// Pixels per tile.
        #[arg(long, default_value_t = 8)]
        scale: u32,
        #[arg(short, long)]
        out: PathBuf,
    },
}

#[derive(Args)]
struct MapArgs {
    #[arg(long, default_value_t = 64)]
    width: u32,
    #[arg(long, default_value_t = 64)]
    length: u32,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, value_enum, default_value = "plain")]
    relief: ReliefArg,
    #[arg(long, value_enum, default_value = "lake")]
    water: WaterArg,
    #[arg(long, value_enum, default_value = "none")]
    shape: ShapeArg,
    #[arg(long, value_enum, default_value = "sparse")]
    trees: TreesArg,
    /// Rivers carved from the high ground to the water or the edge.
    #[arg(long, default_value_t = 1)]
    rivers: u8,
    /// Greyscale PNG heightmap instead of the generator.
    #[arg(long)]
    heightmap: Option<PathBuf>,
}

/// Options shared by every GeoJSON import.
#[derive(Args, Clone)]
pub struct GeoArgs {
    /// Tag mapping rules (TOML); defaults to OSM-style tags.
    #[arg(long)]
    rules: Option<PathBuf>,
    /// Import the city as it was on this date (YYYY, YYYY-MM or YYYY-MM-DD).
    #[arg(long)]
    date: Option<String>,
    /// Coordinate system of the input.
    #[arg(long, value_enum, default_value = "auto")]
    crs: CrsArg,
    /// Metres (WGS84) or map units (planar) per tile.
    #[arg(long)]
    units_per_tile: Option<f64>,
    /// Largest city side in tiles.
    #[arg(long, default_value_t = 128)]
    max_size: u32,
    /// Only use features inside min_x,min_y,max_x,max_y (source coordinates).
    #[arg(long, value_delimiter = ',', num_args = 4)]
    bbox: Option<Vec<f64>>,
    /// Metres of elevation per terrain step.
    #[arg(long, default_value_t = 8.0)]
    metres_per_step: f64,
    /// Fantasy world the map belongs to (overrides the file's `world` member; selects world skins).
    #[arg(long)]
    world: Option<String>,
}

fn import_geojson(path: &Path, geo: &GeoArgs, fp: Footprints) -> Result<City> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let rules = match &geo.rules {
        Some(r) => opencity_geo::Rules::parse(&std::fs::read_to_string(r).with_context(|| format!("reading {}", r.display()))?)?,
        None => opencity_geo::Rules::builtin(),
    };
    let date = match &geo.date {
        Some(d) => Some(opencity_geo::HistDate::parse(d).with_context(|| format!("bad date {d:?}"))?),
        None => None,
    };
    let opts = opencity_geo::ImportOptions {
        crs: geo.crs.into(),
        units_per_tile: geo.units_per_tile,
        max_size: geo.max_size,
        date,
        bbox: geo.bbox.as_ref().map(|b| [b[0], b[1], b[2], b[3]]),
        metres_per_step: geo.metres_per_step,
        world: geo.world.clone(),
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let (mut city, report) = opencity_geo::import(&text, &rules, fp, &opts)?;
    city.meta.source = Some(path.display().to_string());
    eprint!("{report}");
    Ok(city)
}

macro_rules! value_enum {
    ($name:ident => $target:ty { $($v:ident),* }) => {
        #[derive(Clone, Copy, clap::ValueEnum)]
        enum $name { $($v),* }
        impl From<$name> for $target {
            fn from(v: $name) -> Self { match v { $($name::$v => <$target>::$v),* } }
        }
    };
}
value_enum!(ReliefArg => Relief { Plain, Hill, Mountain });
value_enum!(WaterArg => Water { Dry, Lake, Coast });
value_enum!(ShapeArg => Shape { None, Island, Volcano, Crater });
value_enum!(TreesArg => TreeDensity { Sparse, Normal, Dense });
value_enum!(CrsArg => opencity_geo::CrsMode { Auto, Wgs84, Planar });

impl MapArgs {
    fn params(&self) -> MapParams {
        MapParams {
            width: self.width,
            length: self.length,
            relief: self.relief.into(),
            water: self.water.into(),
            shape: self.shape.into(),
            trees: self.trees.into(),
            rivers: self.rivers,
            seed: self.seed,
            heightmap: self.heightmap.clone(),
        }
    }
}

fn parse_mechanics(text: &str) -> Result<Mechanics, String> {
    Mechanics::parse(text)
}

/// One line on the society mechanics in play, for the yearly report.
fn society_line(city: &City) -> Option<String> {
    let gb = city.glassbox.as_ref()?;
    let rules = gb.rules()?;
    let on = gb.on(rules);
    if on.is_off() {
        return None;
    }
    let s = &gb.society.stats;
    let mut parts = Vec::new();
    if on.classes {
        let res: Vec<String> = rules.classes.iter().zip(&s.residents).map(|(c, r)| format!("{} {r:.0}", c.id)).collect();
        let jobs: Vec<String> = s.jobs.iter().map(|j| format!("{j:.0}")).collect();
        parts.push(format!("residents {} jobs {}", res.join("/"), jobs.join("/")));
    }
    if on.caps {
        let capped: Vec<String> = rules
            .zones
            .iter()
            .enumerate()
            .filter_map(|(z, zone)| {
                let st = gb.society.caps.get(z)?.iter().filter(|c| c.cap.is_some()).min_by(|a, b| a.factor.total_cmp(&b.factor))?;
                Some(format!("{} {:.0}/{:.0}{}", &zone.id[..1], st.size, st.limit, if st.factor < 1.0 { "*" } else { "" }))
            })
            .collect();
        parts.push(format!("caps {}", capped.join(" ")));
    }
    if on.commute {
        let walk = s.modes[7] * 100.0;
        parts.push(format!("commute {:.1}min walk {walk:.0}%", s.commute));
    }
    if on.cohorts {
        parts.push(format!(
            "ages {:.0}/{:.0}/{:.0} school {:.0}/{:.0} health {:.0} life {:.0}",
            s.cohorts[0], s.cohorts[1], s.cohorts[2], s.schooling[0], s.schooling[1], s.health, s.life
        ));
    }
    if on.branches {
        let kinds: Vec<String> = rules
            .branches
            .iter()
            .enumerate()
            .map(|(b, def)| format!("{} {}({:.0})", def.id, s.branch_buildings.get(b).copied().unwrap_or(0), gb.branch_wants(b)))
            .collect();
        parts.push(format!("kinds {} turned {}", kinds.join(" "), s.turned));
    }
    if on.rewards {
        let deals: Vec<String> = gb.rewards.signed.iter().map(|d| format!("{}{}", d.id, if d.at.is_some() { "" } else { "?" })).collect();
        parts.push(format!("rewards [{}] deals [{}]", gb.rewards.earned.iter().cloned().collect::<Vec<_>>().join(","), deals.join(",")));
    }
    if on.jails {
        parts.push(format!("jails {:.0}/{:.0} police {:.0}%", gb.civic.held, gb.civic.cells, gb.civic.police * 100.0));
    }
    if on.fire {
        parts.push(format!("fire risk {:.2}", gb.civic.fire));
    }
    if on.ageing {
        let worst = gb.units.values().filter_map(|u| u.condition).fold(1.0f32, f32::min);
        parts.push(format!("wear: worst {:.0}% mains {:.0}%", worst * 100.0, gb.civic.mains.unwrap_or(1.0) * 100.0));
    }
    if on.preservation {
        parts.push(format!("historic {}", gb.units.values().filter(|u| u.historic).count()));
    }
    Some(format!("      {}", parts.join(" | ")))
}

fn footprints(data_dir: Option<&Path>) -> Footprints {
    match find_data_dir(data_dir).and_then(|d| Catalog::load(&d)) {
        Ok(c) => c.footprints(),
        Err(e) => {
            log::warn!("{e}; using built-in model sizes");
            Footprints::builtin()
        }
    }
}

fn new_city(map: &MapArgs, demo: bool, fp: Footprints) -> Result<City> {
    new_city_from(&map.params(), demo, fp)
}

fn new_city_from(params: &MapParams, demo: bool, fp: Footprints) -> Result<City> {
    let m = opencity_mapgen::generate(params)?;
    let terrain = Terrain::from_corner_heights(m.width, m.length, &m.corner_heights);
    let mut city = City::new(terrain, Some(&m.tree_density), fp, params.seed);
    if demo {
        scenario::demo_town(&mut city);
    }
    Ok(city)
}

/// GlassBox metric history as CSV: `tick,<metric>,...`.
fn write_metrics(city: &City, path: &Path) -> Result<()> {
    let gb = city.glassbox.as_ref().context("--metrics needs GlassBox rules (--game-rules)")?;
    std::fs::write(path, gb.series.to_csv(&[])).with_context(|| format!("writing {}", path.display()))?;
    println!("wrote {} ({} ticks, {} series)", path.display(), gb.series.len(), gb.series.names.len());
    Ok(())
}

/// Switches a city to (or re-attaches) a GlassBox rules set.
fn attach_rules(city: &mut City, rules: Option<&str>, data_dir: Option<&Path>) -> Result<()> {
    if let Some(id) = rules {
        let dir = find_data_dir(data_dir)?;
        city.use_rules(opencity_assets::rules::load(&dir, id)?);
    }
    Ok(())
}

/// Writes a data export as a zip (a path ending in `.zip`) or a folder.
pub(crate) fn write_dataset(data: &opencity_geo::Dataset, out: &Path) -> Result<()> {
    if out.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        std::fs::write(out, data.zip()).with_context(|| format!("writing {}", out.display()))
    } else {
        data.write_dir(out).with_context(|| format!("writing {}", out.display()))
    }
}

fn load_city(path: &Path, fp: Footprints) -> Result<City> {
    let f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    Ok(save::load(BufReader::new(f), fp)?)
}

fn save_city(city: &City, path: &Path) -> Result<()> {
    let f = File::create(path).with_context(|| format!("creating {}", path.display()))?;
    save::save(city, BufWriter::new(f))?;
    println!("saved {}", path.display());
    Ok(())
}

fn print_summary(city: &City) {
    let v = city.values;
    println!("size      {} x {}", city.width(), city.length());
    println!("date      {}", city.date);
    println!("fund      {}", city.fund);
    println!("population {}", city.population);
    println!("approval  {:.0}%{}", city.mayor.approval * 100.0, if city.ousted() { " (voted out)" } else { "" });
    println!("R/C/I     {}/{}/{}", v.residential, v.commercial, v.industrial);
    println!("power     {} / {}", v.power, v.power_capacity);
    println!("tiles     {} occupied, {} vehicles", city.layer.occupied(), city.vehicles.len());
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    let fp = || footprints(cli.data_dir.as_deref());
    match &cli.command {
        Command::New { map, demo, game_rules, mechanics, out } => {
            // Rules first: the demo town lays out what they allow (waterworks, trams).
            let mut city = new_city(map, false, fp())?;
            attach_rules(&mut city, game_rules.as_deref(), cli.data_dir.as_deref())?;
            if let Some(gb) = city.glassbox.as_mut() {
                gb.set_mechanics(*mechanics);
            }
            if *demo {
                scenario::demo_town(&mut city);
            }
            print_summary(&city);
            save_city(&city, out)?;
        }
        Command::Simulate {
            load,
            map,
            demo,
            game_rules,
            years,
            save,
            metrics,
            sensors,
            sensor_csv,
            no_tides,
            elections,
            events,
            trigger,
            mechanics,
            place,
        } => {
            let mut city = match load {
                Some(p) => load_city(p, fp())?,
                None => new_city(map, false, fp())?,
            };
            let rules = game_rules.clone().or_else(|| city.glassbox.as_ref().map(|g| g.rules_id.clone()));
            attach_rules(&mut city, rules.as_deref(), cli.data_dir.as_deref())?;
            // Rules first: the demo town lays out what they allow (waterworks, trams).
            if *demo && load.is_none() {
                scenario::demo_town(&mut city);
            }
            // A new city plays with the default mechanics (all but ageing);
            // a loaded one as saved.
            if let Some(gb) = city.glassbox.as_mut() {
                match mechanics {
                    Some(m) => gb.set_mechanics(*m),
                    None if load.is_none() => gb.set_mechanics(Mechanics::NEW_CITY),
                    None => {}
                }
            }
            if *no_tides {
                city.tides = false;
            }
            for spec in place {
                let (tool, at) = spec.split_once('@').with_context(|| format!("--place {spec}: expected TOOL@W,L"))?;
                // `landmark=ID`: the building of an earned reward or a signed deal.
                let tool = match tool.split_once('=') {
                    Some(("landmark", id)) => {
                        city.landmark = Some(id.to_string());
                        "landmark"
                    }
                    _ => tool,
                };
                let tool = opencity_core::Tool::ALL.into_iter().find(|t| t.id() == tool).with_context(|| format!("--place {spec}: unknown tool {tool}"))?;
                let n: Vec<u32> = at.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>().with_context(|| format!("--place {spec}: bad tile"))?;
                let (a, b) = match n[..] {
                    [w, l] => ((w, l), (w, l)),
                    [w, l, w2, l2] => ((w, l), (w2, l2)),
                    _ => anyhow::bail!("--place {spec}: expected W,L or W,L,W2,L2"),
                };
                if let Err(e) = city.apply_tool(tool, a, b) {
                    eprintln!("--place {spec}: {e:?}");
                }
            }
            for spec in sensors {
                let (name, at) = match spec.rsplit_once('@') {
                    Some((n, at)) => (Some(n), at),
                    None => (None, spec.as_str()),
                };
                let tile = at.split_once(',').and_then(|(w, l)| Some((w.trim().parse().ok()?, l.trim().parse().ok()?)));
                let (w, l): (u32, u32) = tile.with_context(|| format!("--sensor {spec}: expected W,L or NAME@W,L"))?;
                anyhow::ensure!(w < city.width() && l < city.length(), "--sensor {spec}: outside the map");
                let gb = city.glassbox.as_mut().context("--sensor needs GlassBox rules (--game-rules)")?;
                gb.add_sensor(name, (w, l)).map_err(|e| anyhow::anyhow!(e))?;
            }
            println!("{:>5} {:>9} {:>7} {:>6} {:>6} {:>6} {:>13}", "year", "fund", "people", "R", "C", "I", "power");
            let target = city.date.year + years;
            let votes = city.mayor.elections;
            city.mayor.elections = votes && *elections;
            city.affairs.on = *events;
            for id in trigger {
                city.trigger_event(id).map_err(|e| anyhow::anyhow!(e))?;
            }
            while city.date.year < target {
                if city.ousted() {
                    println!("{}: voted out of office at {:.0}% approval", city.date, city.mayor.approval * 100.0);
                    break;
                }
                let year = city.date.year;
                // One simulated day at a time.
                city.update(opencity_core::city::MS_PER_DAY);
                if city.date.year != year {
                    let v = city.values;
                    println!(
                        "{:>5} {:>9} {:>7} {:>6} {:>6} {:>6} {:>6}/{:<6}",
                        city.date.year, city.fund, city.population, v.residential, v.commercial, v.industrial, v.power, v.power_capacity
                    );
                    if let Some(line) = society_line(&city) {
                        println!("{line}");
                    }
                }
            }
            city.mayor.elections = votes;
            println!("approval {:.0}%", city.mayor.approval * 100.0);
            if opencity_core::society::profile::on() {
                for (part, secs) in opencity_core::society::profile::report() {
                    eprintln!("profile {part:>14} {secs:>8.2}s");
                }
            }
            if let Some(p) = save {
                save_city(&city, p)?;
            }
            if let Some(p) = metrics {
                write_metrics(&city, p)?;
            }
            if let Some(dir) = sensor_csv {
                let gb = city.glassbox.as_ref().context("--sensor-csv needs GlassBox rules (--game-rules)")?;
                std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
                for s in &gb.sensors {
                    let path = dir.join(format!("{}.csv", s.name.replace(' ', "-")));
                    let csv = gb.sensor_csv(&s.name).unwrap_or_default();
                    std::fs::write(&path, &csv).with_context(|| format!("writing {}", path.display()))?;
                    println!("wrote {} (sensor at {},{}: {} rows)", path.display(), s.at.0, s.at.1, csv.lines().count().saturating_sub(1));
                }
            }
        }
        Command::Info { file } => print_summary(&load_city(file, fp())?),
        Command::ImportLegacy { input, output } => {
            let data = std::fs::read(input).with_context(|| format!("reading {}", input.display()))?;
            let city = save::import_legacy(&data, fp())?;
            print_summary(&city);
            save_city(&city, output)?;
        }
        Command::ImportGeojson { input, geo, years, out } => {
            let mut city = import_geojson(input, geo, fp())?;
            let target = city.date.year + years;
            let votes = std::mem::replace(&mut city.mayor.elections, false);
            while city.date.year < target {
                city.update(opencity_core::city::MS_PER_DAY);
            }
            city.mayor.elections = votes;
            print_summary(&city);
            save_city(&city, out)?;
        }
        Command::ExportGeojson { input, no_terrain, out } => {
            let city = load_city(input, fp())?;
            let opts = opencity_geo::ExportOptions { terrain: !no_terrain, ..Default::default() };
            let json = opencity_geo::export(&city, &opts);
            std::fs::write(out, serde_json::to_string(&json)?).with_context(|| format!("writing {}", out.display()))?;
            println!("wrote {} ({} features)", out.display(), json["features"].as_array().map_or(0, Vec::len));
        }
        Command::ExportData { input, out } => {
            let mut city = load_city(input, fp())?;
            let rules = city.glassbox.as_ref().map(|g| g.rules_id.clone());
            attach_rules(&mut city, rules.as_deref(), cli.data_dir.as_deref())?;
            // A save holds no trips: one tick makes them.
            if city.glassbox.is_some() {
                city.simulate_round();
            }
            let data = opencity_geo::dataset(&city);
            write_dataset(&data, out)?;
            println!("wrote {}: {}", out.display(), data.summary());
        }
        Command::Bake0ad { from, cache } => {
            let dir = find_data_dir(cli.data_dir.as_deref())?;
            let opts = opencity_zeroad::Options { cache_dir: cache.clone(), local_repo: from.clone() };
            let report = opencity_zeroad::bake(&dir, &opts, &|m| eprintln!("{m}"))?;
            for (name, models, textures) in &report.cultures {
                println!("{name:<12} {models:>3} models {textures:>3} textures");
            }
            println!("downloaded {} MB; 0 A.D. art installed in {}", report.downloaded_bytes >> 20, dir.join("skins").display());
            println!("Start citysim and pick an ancient culture in File > New city. The art is CC BY-SA 3.0 (0 A.D., Wildfire Games).");
        }
        Command::RegionServer { dir, listen, name, across, down, map_size, game_rules } => {
            let data = find_data_dir(cli.data_dir.as_deref()).ok();
            let state = region_server::open_with(
                dir,
                || {
                    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs());
                    opencity_core::region::Region::new(name, [*across, *down], *map_size, seed, Some(game_rules.clone()))
                },
                // The rules, for the deals between towns.
                |id| data.as_deref().and_then(|d| opencity_assets::rules::load(d, id).ok()),
            )?;
            let listener = std::net::TcpListener::bind(listen).with_context(|| format!("listening on {listen}"))?;
            println!("region server on http://{} (folder {})", listener.local_addr()?, dir.display());
            region_server::serve(listener, state)?;
        }
        Command::Mcp { load } => {
            let city = match load {
                Some(p) => {
                    let mut c = load_city(p, fp())?;
                    let rules = c.glassbox.as_ref().map(|g| g.rules_id.clone());
                    attach_rules(&mut c, rules.as_deref(), cli.data_dir.as_deref())?;
                    Some(c)
                }
                None => None,
            };
            mcp::serve(cli.data_dir.clone(), city)?;
        }
        Command::Render { load, map, scale, out } => {
            let city = match load {
                Some(p) => load_city(p, fp())?,
                None => new_city(map, false, fp())?,
            };
            render(&city, *scale).save(out)?;
            println!("wrote {}", out.display());
        }
    }
    Ok(())
}

/// Top-down map: terrain shaded by height, structures by type.
fn render(city: &City, scale: u32) -> image::RgbImage {
    let mut img = image::RgbImage::new(city.width() * scale, city.length() * scale);
    for l in 0..city.length() {
        for w in 0..city.width() {
            let h = city.terrain.tile_min(w, l) as i32;
            let ground = if h < 0 {
                [30, 60 + (h + 10).max(0) as u8 * 10, 150]
            } else {
                let v = (h * 12).min(120) as u8;
                [70 + v, 110 + v / 2, 50 + v / 3]
            };
            let color = match city.layer.structure_at(w, l).map(|s| (s.code, s.level)) {
                None => ground,
                Some((code, level)) => {
                    let boost = (level as u32 * 2).min(100) as u8;
                    match code {
                        StructureCode::Residential => [40, 160 + boost / 2, 40],
                        StructureCode::Commercial => [40, 80, 160 + boost / 2],
                        StructureCode::Industrial => [180 + boost / 2, 160, 40],
                        StructureCode::Road => [90, 90, 90],
                        StructureCode::PowerLine => [220, 220, 120],
                        StructureCode::Flora => [20, 90, 20],
                        StructureCode::Park => [80, 200, 80],
                        c if c.is_power_plant() => [200, 60, 60],
                        _ => [200, 200, 200],
                    }
                }
            };
            for y in 0..scale {
                for x in 0..scale {
                    img.put_pixel(w * scale + x, l * scale + y, image::Rgb(color));
                }
            }
        }
    }
    img
}
