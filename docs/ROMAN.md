# Roman blocks: a trial

In an ancient town, citysim can draw the homes and shops between the
streets as **Roman blocks** (insulae): a ring of houses and shops round a
courtyard, put together from the modules of a Roman architecture kit. It
is a trial of one idea: buildings that follow the **block**, not the
plot, assembled by rule from a modular kit.

(No pictures here: the kit is bought art, see below.)

It is **off unless three things hold**:

1. the Roman kit pack is installed (below);
2. the option is on: `--roman-blocks`, **View > Roman blocks** (the menu
   entry only exists with the pack), or `roman_blocks = true` under
   `[graphics]` in the settings;
3. the town wears a skin of the **Antiquity** era (any culture).

Otherwise every plot shows its own model, as always. The simulation is
the same either way: plots grow, pay taxes and are inspected tile by
tile; only the drawing changes.

## The kit is not in this repository

The modules are **"Rome: Fantasy Pack I" by Quantum Theory**, bought on
the Unity Asset Store. Its licence (the Asset Store EULA) lets the buyer
ship the art inside a game, but not as loose files, not in a public
repository, and not as input to AI or machine-learning models. So:

* **Nothing of the kit is committed**: no meshes, no textures, no
  pictures of it. What the source holds is what was learned from it: the
  names of its modules, their sizes, and the rules for putting them
  together (`crates/opencity-kit`).
* The game reads the art from a **kit pack**, `roman.kit`: one packed,
  scrambled file that is unpacked in memory. `*.kit` and `assets/kits/`
  are in `.gitignore`.
* The pack is **not distributed with citysim**. Releases, the browser
  build and the Android build do not contain it (`xtask` leaves
  `assets/kits/` out of both), and CI never sees it.
* The **browser build downloads the pack** the first time Roman blocks
  are to be drawn, from a host that only answers the game's own pages
  ([In the browser](#in-the-browser)).
* **Owners of the kit build the pack themselves** with
  `tools/roman-pack.py`.
* Without the pack citysim builds, runs and passes its tests, and
  ancient towns look as they did.

If you publish a build that contains the pack, that is a use of the kit
under your own licence of it: check its terms first.

## Building the pack

You need the kit and its meshes as glTF binaries, one `.glb` per mesh,
named as in the kit (`I_WallA6m.glb`, `I_RoofTile6mLOD1.glb` ...), Y up,
with their colour textures inside. Blender does this: import each FBX,
give it the materials the kit's `.mat` files name, export as GLB. Then:

```sh
uv run --with pillow tools/roman-pack.py <folder of GLBs> [more folders ...]
# -> dist/kits/roman.kit
```

(or `python3 tools/roman-pack.py` with Pillow installed). The tool

* reads only the modules the generator uses, 80 of the kit's 230; their
  names and sizes come from `crates/opencity-kit/src/modules.rs`;
* **checks every mesh against its surveyed size** (6 cm of leeway) and
  leaves out any that differs: another version of the kit, or a
  conversion in other units or axes, is reported instead of being drawn
  wrong;
* takes the kit's own coarser meshes (`...LOD1`, `LOD2`, `LOD3`) where
  it finds them;
* shrinks the colour textures to 512 px (`--texture-size`) and stores
  them as 256-colour PNG (`--truecolor` keeps full colour), which the
  renderer reads without new dependencies; normal and roughness maps are
  left out, because the renderer has no use for them;
* writes a manifest: for each module its box around its pivot and its
  levels of detail with their meshes, triangles and materials; for each
  material its texture, its mean colour and whether it has holes.

The game looks for the pack at `--roman-kit <file>` (or
`$CITYSIM_ROMAN_KIT`), else `kits/roman.kit` in the data folder, else
`dist/kits/roman.kit` beside it, which is where the tool writes it in a
source checkout. To install it in a release, copy it to
`assets/kits/roman.kit`. The format is described in
`crates/opencity-kit/src/pack.rs`.

## In the browser

The browser build's data download has no kit. When Roman blocks are
first wanted (the option on, in an ancient town) the game fetches
`https://packs.fantasymaps.org/citysim/roman.kit`, once, and draws the
usual buildings until it arrives. **View > Roman blocks** is offered
while the pack can still be had, and `?roman-blocks` or `?roman-demo`
after the page's address turn it on from the start. If the pack does not
come (no network, or a page the host does not answer: it lists the
origins that may read it, so copies of the game hosted elsewhere get
none), the town keeps its buildings, the menu entry goes and the log
says so once. `?roman-kit=<address>` names another place to fetch it
from. The Android build has no pack and does not download one.

## Trying it

```sh
# With the pack built:
cargo run --release -p opencity -- --roman-demo
# Without the kit: the same blocks, every module a plain box of its size
cargo run --release -p opencity -- --roman-demo --roman-boxes
```

`--roman-demo` lays out a small ancient town (`scenario::roman_demo`):
paved streets and sixteen blocks from one tile to five by three, shops
along the two middle streets, homes elsewhere. In any other ancient town
(`--skin antiquity`, or File > New city > Antiquity) add
`--roman-blocks`.

In the pinned dev container, headless:

```sh
scripts/dev.sh xvfb-run -a -s "-screen 0 1600x1000x24" /target/release/opencity \
    --roman-demo --no-audio --no-ui --size 1600x1000 --screenshot screenshots/roman.png
scripts/dev.sh xvfb-run -a -s "-screen 0 1280x800x24" /target/release/opencity \
    --roman-demo --no-audio --bench-frames 120
```

The benchmark prints the scene's draw calls and triangles, and for the
blocks: houses, shops, modules placed and drawn, and how many blocks are
at each level of detail.

## How a block is built

A **block** is a rectangle of residential and commercial plots
(`opencity_kit::block`): the plots are cut into rectangles from the
north-west, six tiles a side at most. A side is a street side when at
least half the tiles along it are streets (not highways or railways).
The share of commercial plots makes shops likelier, and the plots'
growth adds storeys.

The generator (`opencity_kit::roman::generate`) takes the block's size,
its street sides and a **seed**, and gives the same plan for the same
input on every machine (it has its own small random generator). A
block's seed comes from the seed the city was made with (kept in the
save, `meta.seed`) and the block's place, so two cities do not share
their blocks. Cities saved before the seed was kept have none: their
blocks come from their place alone, the same at every load.

### Rules learned from the kit

The kit's meshes say how big they are, and its prefabs (the author's own
houses) say how they go together. These are the rules the generator
follows; none of the author's compositions is copied.

* **Grid.** Everything snaps to 2 m. A tile is 10 m: five bays.
* **Frame.** A module's `+x` runs along the facade to the right as seen
  from the street, `+z` points out of the wall. Walls and whole storeys
  start at their pivot and run right; roof tiles end at theirs.
* **Storeys.** A full storey is 4 m: a 3.75 m wall and a 0.25 m moulding
  that hangs 3.75 m above its own pivot. A low storey is 2.5 m. Windows
  are 1 m wide, one to a 2 m bay, 1.5 m above the floor (0.5 m in a low
  storey).
* **Two kinds of house, both 6 m deep**, so they stand in one row:
  * the kit's **8 m house**, one module per storey with the front and
    both side walls: on the ground a shop (open 4.6 m wide), a corner
    shop (open on the front and the left side) or one of three house
    fronts; above it one or two low storeys with two or three windows,
    or none. The storeys have no back: a 6 m wall, a 2 m wall with a door
    and the room behind it close the ground floor, low walls the storeys
    above. Each shop gets the room that the kit makes to be seen through
    its opening;
  * a **house of 6 m bays** from the wall modules: walls with three
    window openings (or plain), a stone door surround on one bay, side
    walls only where it rises above its neighbour.
* **Roofs** rise 1 m in 2 m. A roof piece set `r` metres in from the
  eaves stands `r / 2` metres higher. A 6 m deep house takes an eaves
  course (2 m) on either side and a ridge course (2 m) between; an 8 m
  house turns a gable to the street (eaves, a course of tiles and a ridge
  cap on each side) or has a flat roof. Gable ends close a roof where it
  shows.
* **Under the walls** go the kit's base pieces, 1.75 m to 2 m deep, so
  houses on a slope do not float: a block stands on its highest ground.

### The plan of a block

* The houses stand 1 m inside the block's edge, in **rows 6 m deep**:
  two rows from corner to corner, on the pair of sides with more street
  to face, and two between them; the rest is the **courtyard**. A block
  one tile thick is a single row. Rows are filled exactly with 8 m houses
  and 6 m bays (every block size works out); bays join into houses up to
  18 m wide.
* **Shops face streets**, never a side without one. More commerce means
  more 8 m houses on a street row and more of them shops. A corner on
  two streets gets a shop open on both.
* Heights vary from house to house: an 8 m house is 6.5 or 9 m to the
  eaves, a house of bays 6.5 to 16 m. Each house picks a wall finish for
  the ground floor and one for the storeys above from four of the kit's
  materials (brick, two plasters, plaster over brick).
* **Street furniture** follows the length of street, like citysim's
  street lamps: about one group to every shop front (an awning over the
  opening or a stall beside it, wares by the door posts), a bench or pots
  to every other house bay. It stays on the block's edge and the footway.
* **In the courtyard**: a washing line, a cypress or two, a cart, hay,
  stores along the walls, placed clear of each other.

### What is checked

`cargo test -p opencity-kit` generates 540 blocks (every size from 1 × 1
to 6 × 6 tiles, five street layouts, three seeds) and checks that

* the same seed gives the same plan, whatever was generated before;
* rows are filled from end to end, lots do not overlap, the built ground
  is the ring exactly, and every lot has a ground floor over its whole
  width, every storey it claims and a roof;
* walls, storeys, mouldings and bases are on the 2 m grid, roofs on a
  1 m grid, heights on half metres;
* no two walls or storeys overlap, and no module is placed twice;
* props stand clear of each other and of every house, and only on
  street sides;
* every shop is on a street side, its front module looks out of that
  side and stands on the block's edge.

## Drawing

The pieces of all blocks are drawn with **instancing**
(`crates/opencity/src/kitview.rs`): one draw call for each module, level
of detail, wall finish and material, however many times it stands and
whichever way it is turned. The shading comes from the vertex normals in
the shader, turned with each instance, so one mesh serves all four sides
of a block.

A block's **level of detail** follows its distance from the eye, in six
steps at 1.5, 3, 8, 30 and 70 tiles (with a tenth of leeway, so a block
does not flicker between two). The first three are the kit's own rule:
its roof pieces change mesh when a 6 m piece is 60%, 30% and 10% of the
screen high, which with citysim's camera is 1.2, 2.4 and 7.2 tiles away.
So from 8 tiles a roof is the kit's flat, painted one (4 to 12 triangles
for a piece that has 1,000 to 1,500 close up), as its author meant it to
be seen from afar; windows and pierced walls change the same way, and
the two windows without a coarser mesh borrow their twin's. From 30
tiles there is no street furniture; from 70 tiles no windows, doors,
mouldings, bases or rooms behind the openings either.

### Numbers

The demo town on the default map (seed 0; `--seed` gives other blocks):
16 blocks, 152 houses (53 of them shops), 6,070 modules placed, 80
different modules. `--bench-frames` in the dev container, a
release build at 1280 × 800 on Mesa's software renderer (no GPU, so the
times say little about a real one; the draw calls and triangles are
exact):

| Eye, tiles from the town | Blocks at level | Modules drawn | Draw calls | Triangles | ms a frame |
|---|---|---|---|---|---|
| 5 | 10 at 2, 6 at 3 | 6,070 | 141 | 613,000 | 119 |
| 8 | 7 at 2, 9 at 3 | 6,070 | 141 | 562,000 | 132 |
| 24 (the demo's opening view) | 15 at 3, 1 at 4 | 6,042 | 137 | 473,000 | 152 |
| 45 | 16 at 4 | 5,772 | 112 | 308,000 | 107 |
| 90 | 16 at 5 | 1,993 | 75 | 77,000 | 75 |
| the same town, a model per plot | | 126 plots | 2 | 252 | 21 |
| the same blocks as boxes (`--roman-boxes`), from 24 | 15 at 3, 1 at 4 | 6,042 | 100 | 71,000 | 58 |

The rest of the scene (ground and streets) is 8 draw calls and 17,000
triangles, not counted in the table. Drawn in full, the town would be 1.55 million triangles, half
of them roof tiles: every tile of the kit's roofs is modelled. At the
opening view the roofs are 42,000; what weighs then is street furniture
(170,000: cypresses, pots, stalls), door leaves (63,000), mouldings
(59,000) and windows (58,000).
`cargo test -p opencity-kit -- --ignored --nocapture figures` prints
these by class and module for every level.

## What the kit has, and what it lacks

It has walls, whole storeys, windows, doors, roofs with their corner,
ridge and gable pieces, foundations, stairs, platforms, raised wooden
walkways, a square archway on posts, one heavy column, fences, gates,
market props, food, a cypress and rocks.

It has **no temple, basilica, theatre or bath**, no pediment or
entablature and no colonnade beyond the one column; **no street or
paving** beyond four stone platforms (citysim paints its own Roman
streets); no walls and gates of a town, no aqueduct, no statues or
fountains, no people or animals. The roof's hip and valley pieces exist
but no prefab uses them, so the generator keeps to gables. Of the kit's
63 coarser meshes most belong to the roofs.

## What the trial leaves open

* Blocks are rectangles; an L of plots becomes two blocks, each with its
  own ring.
* A block does not change when a plot grows, apart from the storeys the
  growth adds: a block is rebuilt as a whole, and empty plots are built
  on like the others.
* The corner between two rows is a plain meeting of gables; the kit's
  hip and valley tiles would make a continuous roof.
* The plan is not saved with the city: it is made again from the seed.
