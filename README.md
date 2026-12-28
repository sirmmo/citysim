# citysim

A 3D city simulation in Rust, **derived from
[OpenCity](https://sourceforge.net/projects/opencity/)**, the GPL city
simulation written in C++/SDL/OpenGL by Duong Khang NGUYEN, Frédéric RODRIGO
and contributors (2003-2015). It started as a port of OpenCity's SVN trunk
(revision 480); see [NOTICE.md](NOTICE.md) for origins and credits.

**Website:** http://ingmmo.com/citysim/ · **Docs:** [docs/README.md](docs/README.md)
(start with the [player guide](docs/PLAYING.md)) · **Changes:** [CHANGELOG.md](CHANGELOG.md)

Build residential, commercial and industrial zones, connect them with roads
and power, and watch them grow. The port keeps the original models, textures,
sounds and gameplay rules, and adds GeoJSON import so cities can be rebuilt
from OpenFantasyMap and OpenHistoryMap / OpenHistoricalMap data.

![Demo town after 15 years](docs/demo-town.png)

## Layout

| Crate | What it does |
|---|---|
| `opencity-core` | The simulation: terrain, buildings, zone growth, power grid, traffic, vehicles, budget, save files. No graphics, deterministic per seed. |
| `opencity-mapgen` | Terrain generator (diamond-square plus filters) and PNG heightmaps. |
| `opencity-assets` | Model catalog, AC3D `.ac` parser, TOML settings. |
| `opencity-geo` | GeoJSON / Overpass JSON import and GeoJSON export, rule-driven. |
| `opencity-kit` | Blocks assembled from a modular kit: the Roman block generator, and the reader of the optional kit pack ([docs/ROMAN.md](docs/ROMAN.md)). |
| `opencity-cli` | Headless tool: create, simulate, render, import, export. |
| `opencity` | The game: macroquad (OpenGL) renderer, original GUI artwork, sound. |

`assets/` holds the original data files, unchanged. See
[docs/PORTING.md](docs/PORTING.md) for how the C++ code maps onto the crates
and which legacy behaviours changed.

## Downloads

**Play in the browser** at <http://ingmmo.com/citysim/play/>: nothing to
install. Saves and regions stay in the browser's storage, exports download
and region servers are joined over HTTP. `?demo&game-rules=glassbox&skin=modern`
after the address stands for the command line (`--demo --game-rules glassbox
--skin modern`; `?join=http://host:8077&player=ada&slot=0,0` joins a region
server straight away). At <https://ingmmo.com/citysim/play/> it installs as an
app and plays offline (see [PLAYING.md](docs/PLAYING.md#installing-it-as-an-app)).
The `citysim-vX.Y.Z-web.zip` release file holds the
same static files, to host yourself; `scripts/web.sh` builds them.

Every push builds Linux (x86_64), macOS (Apple Silicon and Intel),
Windows (x86_64) and browser packages; they appear as artifacts of the **release**
workflow run. Pushing a tag `vX.Y.Z` publishes them as a GitHub release.
Unpack the archive and run `opencity` (`opencity.exe` on Windows) from
inside the folder, next to `assets/`. To add the 0 A.D. buildings for the
ancient cultures, run `download-0ad-art.sh` (Linux), `download-0ad-art.command`
(macOS) or `download-0ad-art.cmd` (Windows) in the same folder. It downloads
about 115 MB from the official 0 A.D. repository and needs no Docker. The game
also does this once on first launch.

## Building

Everything builds and runs in a pinned Docker image (Rust 1.88.0 on Debian 12,
pinned by digest; exact crate versions in `Cargo.lock`):

```sh
scripts/dev.sh cargo test --workspace
scripts/dev.sh cargo build --release
scripts/dev.sh cargo clippy --workspace --all-targets
```

The image tag follows the Dockerfile hash, so editing `docker/Dockerfile`
triggers a rebuild. Build output lives in the `opencity-rs-target` volume
(`/target` inside the container).

To play, build natively (Rust 1.88+ and the X11/GL/ALSA development
packages listed in `docker/Dockerfile`) and run from the repository root:

```sh
cargo run --release -p opencity
cargo run --release -p opencity -- --demo --simulate-years 10
```

A headless screenshot works inside the container:

```sh
scripts/dev.sh xvfb-run -a -s "-screen 0 1280x800x24" \
  /target/debug/opencity --demo --simulate-years 15 --no-audio --screenshot screenshots/game.png
```

### Android

```sh
scripts/android.sh   # -> dist/android/citysim-<version>.apk
```

The APK is not part of the releases (phones play the browser build); this
builds it by hand, signed with a debug key, for sideloading. The packager
(`cargo-quad-apk`) embeds an old Cargo, so the script first writes a
compatible copy of the game crates (`cargo run -p xtask -- android-shim`).
On touch screens, drag with one finger to pan when no tool is selected. Use
two fingers to pan, pinch to zoom and twist to rotate. The menu is the
button under the speed control.

## Performance

Terrain, roads and buildings live in GPU buffers and are rebuilt only when
the city changes. Buildings are drawn with instancing: one draw call per
model, whatever the number of buildings. GPUs without instancing (some
Android devices) fall back to the simpler renderer. Measure with
`--bench-frames 120`, which prints the average frame time and a breakdown.

## Playing

| Input | Action |
|---|---|
| Left drag | Use the selected tool (zones and roads span the dragged area) |
| Right drag / Q, E / PageUp, PageDown | Rotate the view |
| Middle drag / arrows / WASD | Pan (hold Shift or Alt to go faster) |
| Wheel / + - / Insert, Delete | Zoom |
| Home, End | Tilt |
| R C I P L T X U J / | Residential, commercial, industrial, street (or the period's paved street), power line, trees, bulldozer, raise, lower, query |
| O | Turn the inspected plant or service a quarter (also ⟳ Turn in the inspector) |
| Space, F | Pause, fast forward |
| Esc | Drop the tool, or open the menu (new, load, save, quit) |

Roads come in four kinds that connect to each other:

| Road | Cost | Speed | Capacity | Width | Notes |
|---|---|---|---|---|---|
| Street | $5 | 1 | 1 | 1 tile, 2 lanes | Modern asphalt |
| Highway | $25 | 2.5 | 3 | 1.3 tiles, 4 lanes | Buildings cannot open onto it; trips between places near one take it |
| Paved street | $3 | 0.8 | 0.7 | ¾ tile | Cobbles and flagstones of older towns |
| Dirt road | $1 | 0.5 | 0.4 | ½ tile | Cheap, slow, narrow |
| Railway | $20 | 4 | 4 | 0.6 tile | Trains only; stations join it to the streets, roads cross it at level crossings |

Dragging a road over another kind rebuilds it. Each age offers its own:
asphalt streets and highways today, paved streets and dirt roads before
the industrial age.

Water and waste come with the GlassBox rules:
- **Water:** pumping stations, water towers and treatment plants feed the
  water pipes laid underground, under streets, buildings or open land
  (B shows them).
- **Waste:** rubbish trucks from landfills, recycling centres and
  incinerators collect from the buildings around them.
- **Buses, trams and metro:** bus stops on the streets, tram lines laid in
  them and metro tunnels under the city let people travel farther than
  they would drive, and around the traffic.

Bigger buildings need water, sewage treatment and rubbish collection to
grow (see [docs/PLAYING.md](docs/PLAYING.md#building)). Tools are grouped
in the sidebar: each family is one row with a submenu beside it.

Plants and services (school, fire station, police, hospital…) snap to the
street: a new one turns to face the road beside it, and the placement
preview shows the turned footprint. Turn one by hand from the inspector.

Zones grow when they are powered, near a road, and near the two other zone
types. Power flows from plants through any chain of adjacent buildings,
roads and power lines. Taxes are collected monthly and paid each new year.

The desktop build uses an egui interface: menus, a tool palette with costs,
a city panel with history, open/save/import/export dialogs and a tile
inspector. The inspector names the building as the rules do, with its zone,
density and level, its size (tiles and floors), and for roads their speed,
capacity, lanes and cost. `--classic-ui` uses the original OpenCity artwork.

Settings live in `~/.config/opencity/settings.toml`; see
[docs/settings.example.toml](docs/settings.example.toml).

## Game rules (GlassBox)

Besides OpenCity's classic rules, cities can run on a **data-driven rules
set** in the spirit of SimCity's GlassBox engine:

* Zones (with low, medium and high densities) need and produce resources.
* Networks move resources: workers, shoppers and goods by road, power through the grid.
* Services use resources and cover the map with layers.

Two sets ship. [`glassbox.toml`](assets/rules/glassbox.toml) is a modern
city: power, cars, fuel. [`pre-industrial.toml`](assets/rules/pre-industrial.toml)
is a town of the past: people walk, carts carry trade (horse carts eat
fodder), fields and a granary feed the town, wells give water, and the
buildings are huts, cottages, row houses, insulae, market stalls, taverns,
coaching inns, caravanserais, quarries, foundries and craft halls. A new
city in an ancient, medieval or Renaissance age gets it by default.
Each road network lists its vehicles: what each one looks like, which road
kinds it may use, how fast it can go and what it carries. Modern towns get
cars, taxis and delivery trucks, drawn with the CC0 Kenney car kit. Towns of the past get people on foot, handcarts
and horse carts, and none of them may use a highway (see
[docs/RULES.md](docs/RULES.md#vehicles)).
Pooled resources build networks that are not on the map. People meeting
in cafés and taverns have ideas, which schools turn into research points,
and research projects unlock buildings and tools such as highways,
high-rises, nuclear plants, cobbled streets and the insula. Projects live
in tech tree files of their own (`assets/techs/`), with branches, tiers,
production bonuses and rival choices such as a free market or a guild
charter ([docs/RULES.md](docs/RULES.md#tech-trees)). Taxes and policies
live in policy files (`assets/policies/`): the 📜 Policies window sets a
rate per tax (higher rates bring income but cut demand and satisfaction)
and a stance per policy, such as a car city or walkable centres, festivals
or long hours ([docs/RULES.md](docs/RULES.md#taxes-and-policies)).
Behaviour can also be scripted in the **GlassBox rule language**: `unitRule`,
`mapRule`, `zoneRule` and `agentRule`, with the timestamped metrics of the
Extended GlassBox model by Costagliola, Montanari and Bellavista
([paper](https://cris.unibo.it/bitstream/11585/1033948/2/134951.pdf)). See
[`assets/rules/glassbox.gbx`](assets/rules/glassbox.gbx). Choose it under
**File > New city… > Rules**. See [docs/RULES.md](docs/RULES.md) and
[docs/GLASSBOX.md](docs/GLASSBOX.md).

![A GlassBox town with the pollution layer](docs/glassbox.png)

## Skins

New modern cities are built from the CC0 **Kenney city kits**: suburban
houses, shops, office towers, workshops and factories (the **modern**
skin). **View > Skin > None** shows OpenCity's original buildings.

Skins re-dress the game for the **era** of a historical import or the
**world** of a fantasy map. They change colours, names, available tools,
icons and models. They are picked automatically from `--date` / the
GeoJSON `world`, or set with `--skin` and **View > Skin**. See
[docs/SKINS.md](docs/SKINS.md), which also assesses what a complete
per-era or per-world reskin needs.

**File > New city…** lets you pick an era (Antiquity, Middle Ages,
Renaissance, Industrial age, Modern) and a culture. The antiquity
cultures (Romans, Athenians, Gauls, Ptolemies, Han, Mauryas) use
[0 A.D.](https://play0ad.com) art (CC BY-SA 3.0, not committed).
`opencity-cli bake-0ad` converts it straight from the official 0 A.D.
repository at a pinned commit. It downloads only the files it needs, with no
Docker, git or Python. The game runs it in the background on first launch.
Use `--bake-0ad` to run it again, or `--no-auto-bake` to skip it.

![A Roman town with 0 A.D. art](docs/antiquity.png)

## Maps from GeoJSON

```sh
# OpenHistoricalMap via Overpass, rebuilt as it was in 1600
scripts/dev.sh /target/debug/opencity-cli import-geojson data/ohm-bologna-center.json --date 1600 -o bologna.ocsave.json
# A fantasy world in planar map units, with its own tag vocabulary
scripts/dev.sh /target/debug/opencity-cli import-geojson world.geojson --rules my-rules.toml -o world.ocsave.json
# Back to GeoJSON
scripts/dev.sh /target/debug/opencity-cli export-geojson bologna.ocsave.json -o bologna.geojson
# As open data, like a real city's: footprints, streets, zones, trips, GTFS (docs/DATA.md)
scripts/dev.sh /target/debug/opencity-cli export-data bologna.ocsave.json -o bologna-data
```

The game opens the same inputs directly with `--geojson FILE [--date YEAR] [--rules FILE]`.
Roads are drawn as smooth ribbons along their tiles: L-turns become curves
and the zig-zags that diagonal streets rasterise to become flowing diagonals.
Street junctions keep the original crossing models; each kind of road has
its own width and surface.
See [docs/GEOJSON.md](docs/GEOJSON.md).

## Rules editor

**View > Rules editor…** edits the GlassBox rules inside the game: the text,
with colours, hints from what the rules already define and a check after
every change, or a graph of each building, resource and network where a
building's needs and products can be edited directly. Try the edited rules
on the open city before saving them. See
[docs/RULES.md](docs/RULES.md#the-rules-editor).

## Packs

A pack seals a scenario with a skin and rules that cannot be changed, and
makes it a game of its own: `opencity --pack bologna-1600`. Each release
also has every shipped pack (Rail Baron, Bologna 1600) ready to download as a
game of its own, for Linux, Windows and macOS; `scripts/make-pack.sh` does
the same for your own pack. See
[docs/PACKS.md](docs/PACKS.md).

## AI assistants (MCP)

`opencity-cli mcp` is a local [MCP](https://modelcontextprotocol.io) server:
AI assistants can create a city, build with any tool, simulate, read
demand and resources, and set research, taxes and policies. With Claude Code:

```sh
claude mcp add citysim -e OPENCITY_DATA="$PWD/assets" -- "$PWD/opencity-cli" mcp
```

See [docs/MCP.md](docs/MCP.md) for the tools and other clients.

## License

GPL-2.0-or-later, like OpenCity. Artwork and sounds are OpenCity's (see
[NOTICE.md](NOTICE.md) and `AUTHORS`). `data/ohm-bologna-center.json` is OpenHistoricalMap
data (CC0).

## Publishing on Wavedash

citysim is published on [Wavedash](https://wavedash.com) ([docs](https://docs.wavedash.com)) from
`wavedash.toml`, at the root.

1. **Create the game** in the Wavedash Developer Portal, or with the CLI (`curl -fsSL
   https://wavedash.com/cli/install.sh | sh`, `wavedash auth login`, then `wavedash project create
   --title "citysim" --team-id <TEAM_ID>`).
2. **Set its id**: `game_id` in `wavedash.toml`, or, to keep it out of the repository,
   `WAVEDASH_GAME_ID_CITYSIM` (or `WAVEDASH_GAME_ID`) in the environment, and the repository
   variable `WAVEDASH_GAME_ID_CITYSIM` (Settings › Secrets and variables › Actions › Variables).
3. **Upload a build**: `sh tools/wavedash.sh` builds the browser version into `_wavedash/` the way
   the Pages workflow builds `site/play/` (in the dev container, as `scripts/web.sh` does; without
   the offline copy, `sw.js`) and, with the CLI on `PATH` and `WAVEDASH_TOKEN` set, runs `wavedash
   build push`. Without the CLI (or with `WAVEDASH_DRY_RUN=1`) it only says what it would push. On
   GitHub: Actions › Wavedash › Run workflow, with the secret `WAVEDASH_TOKEN`.
4. **Publish it**: `wavedash publish <BUILD_ID>` (the id `build push` printed), or in the Developer
   Portal.

On Wavedash the game stays behind Wavedash's loading screen until it calls `Wavedash.init()`:
`web/citysim.js` does it through `web/wavedash.js` once the game starts and draws its own loading
screen, or when the page reports an error. Elsewhere (GitHub Pages, a local server) there is no
`Wavedash` object and the calls do nothing.

## Publishing on itch.io

The same builds go to [itch.io](https://itch.io) with
[butler](https://itch.io/docs/butler/), each to its own page as an HTML5 build: `citysim` at https://sirmmo.itch.io/citysim.
`sh tools/itch.sh [game]` builds them as for Wavedash and runs `butler push <build>
sirmmo/<page>:html5`; without butler, or with `ITCH_DRY_RUN=1`, it only says what it would push.
In CI, Actions > Itch > Run workflow does the same, with the repository secret `BUTLER_API_KEY`
(an API key from https://itch.io/user/settings/api-keys). Each page must exist on itch.io before
its first push (Dashboard > Create new project, kind HTML); after the first upload, tick "This
file will be played in the browser" on it once.

