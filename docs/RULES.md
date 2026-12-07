# Game rules: the GlassBox engine

New cities can run on the **classic OpenCity rules** or on a **rules set**:
a data file describing everything the city simulates, in the spirit of the
GlassBox engine of SimCity (2013). Pick it in **File > New city… > Rules**,
or with `--game-rules glassbox` (game and CLI). The shipped set is
[`assets/rules/glassbox.toml`](../assets/rules/glassbox.toml); copy it, edit it, and list
your file in `assets/rules/index.toml`.

## The model

Buildings are **units**. Each one:

* **produces** resources every tick, scaled by its **satisfaction**;
* **needs** resources every tick; what arrives decides its satisfaction;
* **sends** its stock of some resources to units that need them;
* has **outlets**: sent resources that must find takers (homes want jobs for
  their workers and shops for their shoppers);
* **emits** into map layers (pollution, land value, service coverage);
* **requires** layer values at its tile (each unmet condition halves its satisfaction).

**Satisfaction** is the share of a unit's needs that was met, each need
counted by its amount times the resource's `weight` (1 unless set: in the
modern rules power weighs 4, water 2, parking 0.5, upkeep 25). An outlet
counts like a need for takers of what was made, times how much it matters:

```toml
[[unit]]
id = "house_1"
produce = { residents = 4, workers = 2, shoppers = 2, taxes = 0.04, car = 1 }
needs = { power = 1 }
sends = ["workers", "shoppers", "car"]
outlets = { workers = 1, shoppers = 0.5 }   # jobs matter, shops half as much
```

A need or an outlet met by less than half **starves** the unit: its
satisfaction is cut further, down to a quarter when nothing comes at all (an
outlet weighing 0.5 cuts half as deep). So a home without power, a shop
without customers, a workshop without workers or a home whose people find
no work all fall below `level_down` and empty; a home with work but no shop
within reach gets by, and never grows.

**Resources** say how they travel:

| `transport` | Moves | Examples |
|---|---|---|
| `agents` | Along a network, from the nearest senders to receivers, within `max_trip` tiles. A sample of trips is shown as vehicles. | workers, shoppers, goods |
| `grid` | Instantly within each connected part of a network; shared proportionally when short. | power |
| `city` | Into or out of the treasury. | taxes, upkeep |
| `local` | Stays in the unit, used for statistics. | residents |
| `pool` | Into one city-wide stock that keeps from tick to tick. Needs draw on it and research spends it. | ideas, research points |

**Kinds** (subtypes) split an `agents` or `grid` resource into variants that
fill the same slots but weigh on different networks. `car` with kinds
`gasoline` and `electric` becomes three resources: `car`, `car.gasoline` and
`car.electric`.

* **Slots.** A need for `car` is a slot that either kind fills, from the
  nearest sender with any kind in stock. A need for `car.electric` takes only
  electric cars, and is served before slots.
* **Production.** A unit that produces `car` makes its kinds by their
  `share`. A unit can also produce a kind directly.
* **Secondary impacts.** `uses` lists resources a kind needs per unit moved.
  The sender asks for them the next tick through their own networks, and they
  count towards its satisfaction like its other needs. `trail` adds to map
  layers per unit moved and per tile travelled.
* **Balances.** The parent's balances (produced, delivered, unmet,
  undelivered) are totals over its kinds. Zone demand terms on `car` see the
  whole family.
* **Kinds move like their parent:** same transport and network; `max_trip`
  can differ.

```toml
[[resource]]
id = "car"
name = "Cars"
transport = "agents"
network = "road"

  [[resource.subtype]]
  id = "gasoline"
  name = "Petrol cars"
  share = 0.75
  uses = { fuel = 0.25 }                # fuel delivered by road
  trail = { "AirQuality.pm10" = 0.1 }   # air pollution along the route

  [[resource.subtype]]
  id = "electric"
  name = "Electric cars"
  share = 0.25
  uses = { power = 0.3 }                # charging, from the power grid
```

In `.gbx` scripts, `car.{type}` repeats the line once per kind (the Extended
GlassBox `{type}` placeholder). A rule's `condition resource=car` follows every
kind of car.

**Networks** are made of structures (`road`, `power_line`). With
`through_buildings`, adjacent buildings conduct too, as with OpenCity's power,
and so does zoned land that is still empty: a strip of zone carries power
and water to the houses behind it before anything is built on it.

**Zones** (residential, commercial, industrial) have up to three
**densities**. Each density lists the units that grow on it, level by level.
Zoning cost is set per density. A zone type's **demand** is computed from the
last tick's balances:

* `unmet`: needed but not delivered, e.g. open jobs pull residents in;
* `undelivered`: produced but with nowhere to go, e.g. unemployed workers pull industry in.

A demand term's weight can be negative: the modern rules take a quarter
point off residential demand for every worker left without a job, so people
stop moving in while those already there look for work.

When demand is positive, empty plots near roads develop into the density's
first unit. Units with high satisfaction grow to the next unit; unhappy ones
shrink, and empty their plot at the first level (`[growth]` sets the thresholds).
A zone with no `base_demand` (shops, which live off shoppers and goods with
nowhere to go) develops a plot only where some of that is left on the plot's
own street network.

A building grows to the next unit only when all of this holds:

* its satisfaction stayed above `level_up` for `patience` ticks and nothing
  starves it;
* its zone is in demand (as for new buildings);
* the next unit's layer `requires` hold on its tile;
* what the next unit needs more of is to spare: last tick left that much
  unused on its grid, or with senders within a trip of it (a tick's
  production, not what piled up unsent), or the city's gates could still
  bring it in. A town without waterworks stays at the levels that need no
  water; the inspector says what a building is waiting for.

Growth is damped so that buildings do not flicker between states:

| `[growth]` key | Default | Effect |
|---|---|---|
| `grace` | 40 | ticks a building stays as built (or as levelled) before it may change again |
| `patience` | 15 | ticks in a row satisfaction must stay past `level_up`/`level_down` before acting |
| `saturation` | 0.1 | a zone stops developing new plots while this share of its settled buildings fail |
| `neglect` | 120 | ticks a building may stay starved before it shrinks a level, whatever its satisfaction (0: never) |

**City builder mode** is chosen with a new city (**City builder** in the New
City dialog, or `--builder` with `--game-rules`) and saved with it. Plots
start as tents and grow as far as their needs are met, as in the Anno and
Pharaoh games: the density you paint no longer matters for the zones whose
densities are levels. Two zone keys say how:

| `[[zone]]` key | Effect in city builder mode |
|---|---|
| `ladder = true` | the zone's densities are one ladder (the low units, then the medium ones, then the high ones) that every plot climbs, with all the checks above, and falls back down; the zone tools paint its lowest (cheapest) density |
| `builder_start = "tent"` | the unit a new plot starts as, below the first unit of the ladder (it needs `ladder`, and no density may list it) |

Zones without `ladder` (densities that are kinds, such as fields, mines and
workshops) grow as painted, and the density choice of the zone tools is
left to them. Both shipped rules set `ladder` on homes and shops, and start
homes as a `tent` (graphic 40: a Kenney Survival Kit camp) that needs
nothing and makes a couple of residents and workers. Outside city builder
mode both keys are ignored.

**Administration** is what running the city costs, apart from its services:
so much per inhabitant and tick, more per head as the city grows. Unpaid
(the treasury is empty), every zone building loses `unpaid` satisfaction.

```toml
[administration]
name = "Administration"   # the budget line
cost = 0.008              # per inhabitant and tick
doubles_at = 20000        # population at which the cost per head has doubled
unpaid = 0.15
```

An abandoned plot rests for `grace` ticks before it develops again, twice as
long after each further failure there, until a building on it settles.
Agents (workers, shoppers, goods) reach a building from roads up to
`road_access` tiles away, the same distance that lets a plot develop, and
established buildings are served first, so scarce resources do not hop
between buildings at random every tick.

**Services** map a tool to a unit: power plants produce `grid` power, and
fire, police, hospital and school use workers, power and upkeep to emit
coverage layers that bigger buildings require.

## The shipped rules

Two sets ship: **GlassBox** (`glassbox.toml`, modern) and **Pre-industrial
GlassBox** (`pre-industrial.toml`). A rules file can say which years it
suits (`years = [-9999, 1799]`): a new city in an age outside them gets the
first set that fits. It can also hide tools (`disabled_tools`).

### GlassBox (modern)

```
houses ──workers──▶ industry, shops, services        (by road)
houses ──shoppers─▶ shops                            (by road)
houses ──cars─────▶ parking at shops and industry    (by road; petrol or electric)
industry ──fuel───▶ homes of petrol cars             (by road)
industry ──goods──▶ shops                            (by road)
power plants ──power──▶ everything connected         (grid: power lines, roads, buildings)
zones ──taxes──▶ treasury ──upkeep──▶ services and plants
industry, plants ──▶ pollution ──✕ houses
parks, shops ──▶ land value ──▶ bigger homes
fire, police, hospital, school ──▶ coverage ──▶ medium and high density levels
pumping stations, water towers ──water──▶ level 2+ buildings   (grid: underground pipes, buildings)
treatment plants ──sewage treatment──▶ medium and high density, level 2+ (same mains)
landfill, recycling, incinerator ──rubbish collection──▶ level 3 buildings (by road: rubbish trucks)
```

**Water and waste.**
- The `water` network is made of `water_pipe`, and runs through
  connected buildings, like power. Pipes lie underground, so a tile can
  have a street (or a building) and a pipe at once; any network listing
  `water_pipe` runs along them.
- `sewage` (sewage treatment) shares the water mains. It has a `spill`:
  what a need for a resource leaves on map layers at the building when it
  is not met, per unit missing and tick (`spill = { water_pollution =
  0.06 }`). Any resource can have one.
- `workers` has an `idle`: what a unit made of a resource and found no
  taker for leaves on map layers at the building, per unit left over and
  tick (`idle = { crime = 0.4 }`: people with no job to go to). Any
  resource a unit lists in its `outlets` can have one.
- `crime` is an ordinary map layer too. The police station emits a negative
  amount of it along the streets it can drive (`by_road`), shops and the
  better homes `require` it under 6, and the script takes land value away
  above 4. The family adds to it everywhere while it is in town.
- `[people]` counts those without a job or a home. `workers` names the
  resource whose leftover share is the jobless rate. The homeless are the
  people of homes that are gone, counted from the room in the city's homes
  from one tick to the next: `homeless_leave` is the share that leaves town
  each tick. Both
  rule sets have it.
- `[[complaint]]` lists what residents hold against the mayor: a `layer`
  `above` or `below` a value where they live, a `name` as they would put
  it, the `points` of approval it costs when every resident lives with it,
  and optionally `advice` for the news window. The share is counted over
  homes by the people each houses.
- `[mayor]` sets when a town turns on its mayor: `oust_below` (approval as
  a share, 0.30), `oust_months` (12), `voters` (the smallest town that
  votes, 500) and `term_years` (4, with terms of office). The modern rules
  leave them as they are; the pre-industrial rules use 0.25, 24 months, 200
  people and terms of 5 years.
- `water_pollution` is an ordinary map layer: units emit into it (a
  negative amount cleans, as the reed bed does), pumping stations
  `require` it under 8, and the script (`glassbox.gbx`) takes land value
  where it is above 5 and asks the better homes for less than 10.
- `waste` (rubbish collection) travels by road, at most 40 tiles, on
  rubbish trucks (`garbage_truck`, which carries only `waste`).
- A building's need is its power need. Sewage and rubbish need half of it.
- The landfill lowers land value around it, and the treatment plant does too.
- Recycling makes a little `goods`; the incinerator makes `power`.

Residential demand comes from open jobs and falls with unemployment,
commercial demand from shoppers and goods with nowhere to go, industrial
demand from unemployed workers and shops short of goods.

### Pre-industrial

```
houses ──workers──▶ fields, crafts, shops, services  (on foot)
houses ──customers─▶ stalls, shops, taverns, markets  (on foot)
fields, farms, granary ──food──▶ houses, taverns, markets
farms ──fodder──▶ horse carts, inns, stables
crafts ──goods──▶ shops, markets
farms, crafts, stables ──carts──▶ markets and workshops (handcarts or horse carts)
wells ──▶ water ──▶ family houses and up
watch, guard, bathhouse, academy ──▶ coverage ──▶ bigger houses and halls
```

No power and no cars. The zones' densities are the town's grades:

| Zone | Low | Medium | High |
|---|---|---|---|
| Residential | Hut, Cottage, Family house | Town house, Merchant's house, Row houses | Tenement, Courtyard house, Insula block |
| Commercial | Market stall, Bakery, Shop & store | Covered market, Tavern, Coaching inn | Caravanserai, Market square, Merchants' exchange |
| Fields & crafts | Grain field, Farm, Farmstead | Quarry, Mine, Stone works | Foundry, Stables, Craft hall |

**The land matters.** Two layers are read off the terrain (`ground =
"fertile"` and `ground = "ore"`), each 0 to 10:
- *Fertile ground*: flat dry land is 3, rising to 10 on the shore of water
  and back to 3 seven tiles from it; slopes are 1.
- *Stone and ore*: 2.5 for each level above the first over the lowest dry
  land, and 2 more on slopes; none in the plain.

A unit with `yields = { layer = "fertility", full = 9 }` makes by the layer
where it stands: three quarters of what the rules write on empty ground,
rising in a straight line to one and a half times at `full`. Grain fields,
farms and farmsteads read fertility (as written on plain land, half as much
again by the water); quarries, mines and stone works read ore (three
quarters in the plain, as written a third of the way up, half as much again
in the hills). Any rule set can use both.

Services: Fortified granary (the coal-plant tool), Watchtower, Guard house,
Bathhouse, Academy, and the Public well (the park tool); later the Studium
(the university tool), the Arena (the stadium tool) and the Theatre (the
opera-house tool).

### Roads

The road network has five kinds of road (`road`, `highway`, `paved_street`,
`dirt_road` and `tram`, a street with tram tracks). They connect to each other. Agent trips are measured in street
tiles, so slower roads shorten their reach: a dirt road (speed 0.5) halves
it. Units connect through the nearest road they can open onto, which is
never a highway. Between two units within 4 tiles of a highway, a trip costs
4 tiles to get on and off, then a 2.5th of its length.

### Traffic

Trips by road load the roads they cross. The map is cut into cells of 8×8
tiles; each tick, every road trip adds its amount to the cells on the
straight line between its ends (bus passengers add a tenth as much). A
cell's **congestion** is that load over its road capacity: 20 trips per tick
for each street tile, more on highways (capacity 3) and less on lanes. It is
a running average, so it rises and falls over a few ticks.

- **Slower trips:** a trip by road takes × (1 + congestion) along its way,
  up to × 3 in gridlock. A town whose streets are full reaches fewer jobs
  and shops within `max_trip`.
- **Not affected:** highway shortcuts, trains, boats and trams. Buses feel
  half of the congestion (bus lanes).
- **On the map:** inspecting a road shows its congestion and how much
  slower trips are there, and cars route around busy roads.
- **By the hour:** with a clock, roads show the traffic of the hour (see
  below): the same street is busy at eight and empty at three in the
  morning. Trip times go by the day's average.

### The day: tides and shifts

The game's clock turns once a month (the light you see with **View > Day and
night**). Resources carried by agents can follow it with a `tide`:

```toml
[[resource]]
id = "workers"
tide = { out = [8], back = [18], spread = 1.5, shifts = true }

[[resource]]
id = "goods"
tide = { out = [10, 15], spread = 3 }      # one way: no `back`
```

| Key | Meaning |
|---|---|
| `out` | Hours (0 to 24) around which the trips set out, from sender to taker |
| `back` | Hours around which they come back the same way. Leave it out for one-way trips (deliveries). |
| `spread` | How far around each hour the trips spread, in hours (1.5 by default) |
| `shifts` | These are staff: at takers that work round the clock they follow `[shifts]` instead |

- **The economy does not stop at night.** Every tick still delivers the same
  workers, shoppers and goods: a tick's exchange stands for the day's. The
  tide decides how much of it is **on the road at this hour**. Over a day it
  adds up to what it would be without a tide.
- **What follows the hour:** the traffic roads show (the inspector, and the
  routes vehicles pick around busy roads), the pollution and noise that
  agent rules and `trail` leave along the routes, the vehicles drawn on the
  map and what sensors count.
- **What does not:** how far people get. Trips are slowed by the day's
  average congestion, as before: someone caught in the rush still arrives.
- **Sun and wind:** a unit with `follows = "sun"` or `follows = "wind"`
  makes its `produce` times what the sky gives. The sun is 0 at night and
  about 3 at noon (1 on average over a spring day; without a clock,
  the day's average at all times), times the clouds (1.3 clear, 0.8
  cloudy, 0.5 rain or snow, 0.3 storm). The wind is 0.7 in clear weather,
  1.1 under clouds or snow, 1.4 in rain and 1.9 in a storm, times the
  season (0.8 in summer to 1.2 in winter) and a gust of a quarter up and
  down. Anything a unit makes can follow the sky, not only power.
- **Round the clock:** a unit with `round_the_clock = true` (hospitals,
  police and fire stations in the shipped rules) and a share of a zone's
  buildings (`round_the_clock = 0.05` on the commercial and industrial
  zones: one in twenty, picked by where it stands) work in shifts. Their
  staff travel at the shift changes, a shift arriving as another leaves:

  ```toml
  [shifts]
  hours = [6, 14, 22]
  spread = 1.0
  ```

  The inspector marks these buildings.
- **Off:** with **View > Day and night** unticked (or `simulate --no-tides`)
  traffic is the same at any hour, as in rules without tides.

### Sensors

A sensor is a probe left at a tile of the city (it is saved with it, 32 at
most). Every tick it records, as series named `Sensor/<name>/…`:

| Where | What it records |
|---|---|
| A road tile | `Trips`: what drives past, in units carried (a commuter, a load), both ways; then the same by resource (`Workers`, `Shoppers`, `Goods`…) |
| A building | `Arriving` and `Leaving` (trips that end and start there, by the direction they go now) and its `Satisfaction` |
| Any tile | The value of every map there (pollution, noise, land value…) |

Trips are counted along the quickest road route between the road tiles their
two ends open onto, so a sensor at a crossing sees the traffic that goes
through it. Trips by rail, tram, metro and boat are not road traffic; bus
passengers count for a tenth.

- **Game:** inspect a tile (`/`) and press **Leave a sensor here**. The
  inspector then shows its readings, **Save CSV** writes them next to the
  saved city (a download in the browser), and **View > Sensors** lists them.
  The series are in the GlassBox graphs (`G`) with all the others.
- **CLI:**

  ```sh
  opencity-cli simulate --demo --game-rules glassbox --years 2 \
      --sensor Centre@33,30 --sensor 18,22 --sensor-csv sensors/
  ```

  writes `sensors/Centre.csv` and `sensors/Sensor-1.csv`: `tick`, `hour`,
  then the readings, one row per tick for the last 2000 ticks.
- **MCP:** the `sensors` tool lists, adds, removes and returns the CSV.

### Vehicles

A network that lists `[[network.vehicle]]` entries is a vehicle network. The
rules then decide what moves along it and where:

```toml
[[network.vehicle]]
id = "horse_cart"
name = "Horse cart"
model = "horse_cart"     # car, pickup, sports_car, walker, handcart, horse_cart, bus
ways = ["street", "paved_street", "dirt_road"]   # road kinds it may use; none = all
speed = 1.0              # top speed, in street speeds; none = no limit
carries = ["cart.horse", "food", "goods", "fodder"]   # none = any resource on the network
share = 1                # how often it is picked among those fit for a trip
direct = true            # quickest route rather than avoiding traffic
meshes = ["kenney/car-kit/delivery", "kenney/car-kit/truck"]   # .obj models, one per trip (optional)
```

`meshes` draws the vehicle with `.obj` models from `<data>/models/` instead
of `model`'s look; `model` still decides how it moves and which skins hide
it. The game ships the CC0 Kenney kits under `models/kenney/`: `car-kit`
(sedan, suv, van, taxi, police, ambulance, firetruck, delivery, truck,
garbage-truck, tractor…), `train-kit` (locomotives, diesel and electric
trains, trams, carriages) and `watercraft` (boats and ships). The modern
rules use the car kit for cars, taxis, sports cars and delivery trucks.

- **What you see:** each trip shown on the map becomes one of the vehicles
  that carry its resource, picked by `share`. A vehicle that carries a
  resource also carries that resource's kinds.
- **Ways:** the vehicle routes only over the road kinds in `ways`.
- **Top speed:** a vehicle is never faster than its `speed`. Trips of the
  resources it carries are measured at that speed too, using the fastest of
  their vehicles.
- **Highways:** the highway shortcut applies only if one of a resource's
  vehicles may use highways.
- **Unlisted resources:** a resource that no vehicle carries is still
  delivered, but it is not drawn.
- **Defaults:** a road network without vehicles carries cars, pickups and
  sports cars on every road, as before.

The modern rules run cars (workers, shoppers, car trips), sports cars
(shoppers) and delivery trucks (goods and fuel). The pre-industrial rules
have no cars:

| Vehicle | Carries | Ways | Speed |
|---|---|---|---|
| People on foot | workers, customers | lanes, cobbles, streets | 0.8 |
| Handcart | handcarts, food, goods | lanes, cobbles, streets | 0.6 |
| Horse cart | horse carts, food, goods, fodder | lanes, cobbles, streets | 1.0 |

None of them may use a highway, even on a map imported with motorways.

Inspecting a road lists the vehicles allowed on it. Skins that set
`vehicles = false` hide cars and trucks only. People on foot and carts are
always drawn.

### Disasters

```toml
[[disaster]]
id = "fire"
name = "Fire"
every = 6000                         # mean ticks between strikes (0: by hand only)
radius = 2                           # tiles around the spot
effect = "destroy"                   # destroy | damage | sicken
protection = "fire_safety"           # layer that protects (optional)
full = 10.0                          # protection value that protects fully
near_water = false                   # only on low ground near water (floods)
lasts = 20                           # ticks a struck building stays in trouble (0: over at once)
spread = 0.015                       # while it lasts: chance a tick of passing to each building next door
relief = 0.25                        # while it lasts: chance a tick, at full protection, that it is dealt with
source = "nuclear_plant"             # it starts at a unit of this kind, which is lost (optional)
fallout = { layer = "radiation", amount = 60, radius = 9 }   # left on a map layer around the spot (optional)
```

- **Where it strikes:** a developed zone building, picked at random (low and
  near water for `near_water`). Every building within `radius` is hit with a
  risk of `1 − protection / full`, never under 5%; neighbours of the spot take
  70% of it.
- **`destroy`** empties the plot, which rests longer than after an abandonment.
- **A disaster that `lasts`** leaves the buildings it hit in trouble for that
  many ticks, marked on the map (a flame, a wave, a cross) and in the
  inspector. With `destroy` the building burns first and is lost only when
  the time runs out:
  - each tick it is put out, and saved, with a chance of `relief` ×
    protection / `full` at its tile;
  - each tick it passes to each developed zone building touching it with a
    chance of `spread` × (1 − protection / `full`) there, never under 5% of
    `spread`;
  - a burning building that is abandoned or pulled down counts as lost.

  With `damage` and `sicken` the harm is done at once, as before, and the
  mark only shows where; `spread` passes the mark and the harm next door.
  When the last fire is out a message says how many buildings were lost and
  saved. The shipped fire burns 20 ticks (24 before 1800, where it spreads
  faster and is put out less often).
- **A disaster with a `source`** (the shipped nuclear accident) starts at a
  unit of that kind and nowhere else, and that unit is lost. `every` counts
  for each such unit older than `grace` ticks, and scales with how it is
  run: the chance each tick is `(0.1 + 3.9 × (1 − run)²) / every`, where
  `run` is the unit's satisfaction times its funding. A well-run unit has a
  tenth of the risk `every` says; one with neither staff nor budget four
  times. A policy stance can scale the odds of any disaster
  (`disasters = { meltdown = 1.0 }`: twice as likely).
- **`fallout`** adds `amount` to a map layer at the spot, fading to nothing
  past `radius`. With `uninhabitable = 4.0` on that `[[layer]]`, zone
  buildings on tiles above 4 lose all satisfaction and empty, and nothing
  develops there until the layer has decayed below it.
- **`damage`** drops the building a level, or empties a first-level plot.
- **`sicken`** drops its satisfaction to 0.1, so it may decline.
- **Responders:** the nearest service whose emissions include the protection
  layer sends its `dispatch` vehicle to the scene. Fire trucks go to fires.
- **Player controls:** the **Disasters** menu switches chance disasters off
  and sets any of them off by hand. The MCP server has a `disaster` tool.
- **Shipped:** the modern rules have fire, flood, epidemic and the nuclear accident. Before 1800
  there are great fires (wider and more frequent), floods and plague.

### Neighbourhoods

A unit with `district = 8` makes a neighbourhood of the tiles within 8 of
its middle (counted along the grid); a tile within reach of two belongs to
the nearer. The mayor can give each neighbourhood one of these:

```toml
[[neighbourhood_policy]]
id = "neighbourhood_watch"
name = "Neighbourhood watch"
description = "The office keeps a rota and a telephone."
cost = 80                            # a month, for each neighbourhood that has it (optional)
bonus = { taxes = 0.15 }             # more (or less) of what the buildings there make, by resource (optional)
satisfaction = -0.04                 # added to the satisfaction of its homes, shops and works (optional)
emits = { crime = { amount = -1.5, radius = 8 } }   # what its office leaves on the map, as a unit's emits (optional)
```

`bonus` and `satisfaction` hold for buildings whose origin tile lies in
the neighbourhood. `emits` is added to what the office itself emits, scaled
like the rest by how well the office works. A rules file can hold 250 of them.

### Events

```toml
[[event]]
id = "festival"
name = "A summer festival"
text = "A committee of residents wants a festival, and asks what the city will give."
min_population = 300                 # optional
requires = ["park", "stadium"]       # the city has at least one of these standing (optional)
weight = 1                           # how often it is the one, against the others (optional)
once = false                         # comes up by itself no more than once (optional)
external = false                     # true: never by itself, only set off from outside
effect = { approval = -1 }           # what happens at once, before any choice (optional)

[[event.choice]]
label = "A festival to remember"
text = "three days of music, and fireworks on the last."     # said once it is taken
effect = { money = -1800, approval = 5 }

[[event.choice]]
label = "Back the club"
chance = 0.4                         # a gamble: 40% `effect`, otherwise `else_effect`
effect = { money = -1500, approval = 7 }
else_text = "they go out in the semi-final."
else_effect = { money = -1500, approval = 1 }
```

- **When:** each month, after four quiet months, there is one chance in
  four that an event comes up, picked by `weight` among those whose
  conditions hold. The same event does not come twice in a row. The draw
  follows the city's month, people and money, not the simulation's dice,
  so events never change how a seed plays out.
- **Choices:** an event with choices waits for an answer for three months;
  then its **last choice** is taken, so put what happens when nobody
  decides last. An event without choices just happens.
- **An effect** (`effect`, `else_effect`) can hold:
  - `money`: paid (negative) or received at once, for each thousand residents (a city under 500 counts as 500);
  - `monthly` and `months`: the same each month, for so many months;
  - `approval`: points, which fade by a tenth a month (20 at most either way);
  - `obsoletes = { unit = "relic" }` and `grace` (months, 0 by default): the unit is built no more, and after the grace its buildings become the unit named, as for a tech;
  - `services = { tool = "unit" }`: from now on the service tool builds this unit instead of what `[services]` says.
- **From outside:** `external = true` keeps an event from coming up by
  itself. It happens when something sets it off: the game with
  `--event ID`, `opencity-cli simulate --event ID`, the MCP tool `events`
  (`trigger`), or the Disasters menu. This is how a larger game tells a
  city that the world changed: `government_falls` closes the city's
  offices (`obsoletes`) and makes their tools build others (`services`).

### Shared pools (culture)

```toml
[[resource]]
id = "ideas"
transport = "pool"
shared = true                        # spreads across a region
```

A shared pool's production is part of each town's region summary. Each month a
town takes in, per tick, a tenth of what the other towns of its region make of
it. This applies in regions played alone and on a region server
([PLAYING.md](PLAYING.md#playing-a-region-with-others)).

### Waterways and harbours

Water works like rail: a **line** is one connected body of water (a lake, a
river, the sea, a canal), and a **harbour** on its shore is the stop. Its
quay is a water tile at most 2 tiles out, past the sloping shore.

- **Linked places:** places within 8 tiles of harbours on the same water
  trade with each other at speed 2. Boats are slower than trains, but they
  need no track.
- **Which resources sail:** the road network lists a water vehicle for them
  (`ways = ["water"]`). If the network lists no vehicles at all, every resource sails.
- **Boats** sail between harbours over water tiles, drawn with the water
  vehicle's `meshes`: Kenney cargo ships and tugs today, rowing and sailing
  boats before 1800, where the harbour is a `quay`.
- **Canals:** the **Canal** tool digs empty land, with nothing built around
  it, below the water line, at $30 a tile.
- **GeoJSON import:** `landuse=port` and `harbour=yes` become harbours.

```toml
[[network.vehicle]]
id = "ship"
name = "Ship"
model = "car"
ways = ["water"]
carries = ["workers", "shoppers", "goods", "fuel"]
share = 0
meshes = ["kenney/watercraft/ship-cargo-a", "kenney/watercraft/boat-tug-a"]
```

### Regions and trade

A resource with a `price` is traded with the neighbouring cities of a
region (see [PLAYING.md](PLAYING.md#regions)):

```toml
[[resource]]
id = "workers"
transport = "agents"
network = "road"
price = 0.02                         # per unit bought or sold
```

- **Averages:** each city keeps running averages of what it has left over
  (undelivered) and what it lacks (unmet) per tick, measured before any trade.
- **Monthly deals:** each month the open city buys what it lacks from
  neighbours with a surplus, and sells its surplus to neighbours that lack it.
  It trades only through crossings joined on both sides of the shared edge
  (the same tile along it) that carry the resource: its network is made of
  what crosses there. Power (`power_grid`: lines and roads) crosses on lines
  and streets, road agents on streets (tram streets too), agents that trains
  carry on track, and agents that metro trains carry (`line = "metro"`)
  through metro tunnels (crossing `metro`, joining only a tunnel).
- **Gates:** each crossing of a deal becomes a node of the city's network,
  with an even share of the deal. Every tick it sends what was bought to the
  nearest units it reaches that still need it (by agents from the edge tile,
  or into its grid component), and takes what was sold from the nearest
  senders' leftovers. A street gate reaches units on its road component, a
  track gate the units within 8 tiles of a station on its line.
- **How far:** agents go no further than their `max_trip` to or from a
  gate, measured like any trip: by road (slowed by traffic), or by a line
  through the gate tile. That is the railway, a tram street, a street
  network with bus stops, or a metro tunnel, ridden from the stop nearest the
  unit. Grid resources (power) have no limit.
- **Imports** fill unmet needs and are paid at the price, only for what gets through.
- **Exports** take what had nowhere to go, and earn the price.

The shipped rules price workers (commuters), shoppers, goods, fuel and
power; before 1800, workers, shoppers, food and goods.

### Ports: trade with the rest of the world

A unit with `trade` is a gate to the outside world (the shipped rules have
a **seaport**, which stands on the shore like a harbour, and an
**airport**):

```toml
[[unit]]
id = "seaport"
graphic = 398
needs = { workers = 12, power = 3, upkeep = 1.5 }
trade = { goods = 30, fuel = 20 }     # per tick, each way
```

Every tick the port brings in up to that much of each resource the city
lacks, delivered to the buildings its door reaches along the resource's
network (as far as `max_trip`, like a border crossing), and takes out up
to that much of what had nowhere to go. Both are paid at the resource's
`price` and booked as trade purchases and sales. The seaport trades goods
and fuel; the airport brings tourists (`shoppers`) for the shops and a
little air freight. Inspecting a port shows what went through last tick.

### Service vehicles and coverage by road

An emission can travel along the streets instead of as the crow flies:

```toml
emits = { fire_safety = { amount = 10.0, radius = 12, by_road = true } }
dispatch = { meshes = ["kenney/car-kit/firetruck"], every = 15 }
```

- **`by_road`:** `radius` is a travel time in street tiles: a highway tile
  counts 0.4, a dirt road 2. Places take the value of the best road tile
  within 2 tiles of them, falling off with travel time plus the last steps
  on foot, and from there it carries on across zoned land a tile at a time,
  built on or still empty, so the back row of a deep block is covered too. A fire station covers what its trucks can drive to; a house just
  as near but on a street the station cannot reach stays uncovered. Level
  crossings count as road, other track does not.
- **`dispatch`:** sends a vehicle now and then (about once every `every`
  ticks) along the streets to a building within its reach. `model` says how
  it moves (`car`, `walker`…), and `meshes` what it looks like.
- **Shipped rules:** fire stations send fire trucks, police stations patrol
  cars and hospitals ambulances. Before 1800 the watch, the guards and the
  bathhouse staff walk.

### Railways

Track is a kind of road (`rail`) that only trains use. A **station** is a
block building; a track tile beside it is its platform.

- **Linked places:** places within 8 tiles of a station on a line can trade
  with places near any other station on that line. That holds even when no
  street joins them. The trip costs the walk to and from the stations, 3
  tiles' worth of boarding, and the ride at speed 4.
- **Which resources ride:** those the road network lists a rail vehicle for
  (`ways = ["rail"]`). If the network lists no vehicles at all, every resource rides.
- **Cars never drive on track.** Road vehicles cross it at **level
  crossings**: a track tile with road on two opposite sides. Road tools leave
  track alone; laying track over a street makes a crossing.
- **Trains** run between stations on the same line, drawn with the rail
  vehicle's `meshes`.
- **Rules:** the modern rules have a `station` unit (workers, power, upkeep)
  and a **Railways** research project that unlocks the `rail` and `station`
  tools. The pre-industrial rules and the older skins disable both.
- **GeoJSON import:** `railway=rail` becomes track and `railway=station`
  becomes a station.

```toml
[[network.vehicle]]
id = "train"
name = "Train"
model = "car"
ways = ["rail"]
carries = ["workers", "shoppers", "goods"]
share = 0                          # trains do not take road trips
meshes = ["kenney/train-kit/train-diesel-a", "kenney/train-kit/train-electric-city-a"]
```

### Buses and trams

Buses and trams work like trains, on lines of their own. A vehicle with a
`line` runs between stops instead of going door to door:

- **Tram lines:** a tram street (`tram`, a road kind) is a street with
  tracks. Cars and every other road vehicle use it like a street. A
  **line** is one connected run of tram streets, and a **tram stop** beside
  it is a stop on that line. Trams ride at speed 2.
- **Bus lines:** a **bus stop** beside a street is a stop on that street
  network (the streets buildings open onto, joined). Buses ride at speed 1.5.
- **Linked places:** places within 8 tiles of a stop reach places near any
  other stop on the same line. The trip costs the walk to and from the
  stops, 3 tiles' worth of boarding, and the ride. A ride is worth it for
  longer trips, so it extends how far people go (`max_trip`).
- **Which resources ride:** those a vehicle with that `line` carries. If
  the network lists no vehicles at all, every resource rides.
- **Rules:** the modern rules have `bus_stop` and `tram_stop` units (the
  tram stop needs power) and a **Public transport** research project that
  unlocks the `bus_stop`, `tram` and `tram_stop` tools. The pre-industrial
  rules disable all three.
- **Metro:** tunnels lie underground, like water pipes, so anything can
  stand over them. A **line** is one connected run of tunnels, and a
  **metro station** over a tunnel tile or beside one is a stop on it.
  Metro trains ride at speed 3 and are never slowed by traffic. They run
  out of sight (`line = "metro"`, no meshes needed). The modern rules have a
  `metro_station` unit (workers, power, upkeep) and a **Metro** research
  project (after Public transport) unlocking the `metro` and
  `metro_station` tools. A tunnel tile costs $40.
- **GeoJSON:** `highway=bus_stop`, `railway=tram_stop`, `railway=tram`,
  `railway=subway` (tunnels) and `railway=subway_entrance` are imported
  and exported.

```toml
[[network.vehicle]]
id = "bus"
name = "Bus"
model = "bus"                       # drawn as a bus
line = "bus"                        # runs between bus stops
ways = ["street", "tram", "paved_street", "highway"]
carries = ["workers", "shoppers"]
share = 0

[[network.vehicle]]
id = "tram"
name = "Tram"
model = "car"
line = "tram"                       # runs between tram stops
ways = ["tram"]
carries = ["workers", "shoppers"]
share = 0
meshes = ["kenney/train-kit/train-tram-modern"]
```

Vehicles of a line can say how many riders one takes at a stop in a tick,
for routes the player draws (`seats = 6` on the `[[network.vehicle]]` with
`line = "bus"`). Left out: bus 6, tram 15, metro 40.

### Ideas and research

Pooled resources build networks that are not on the map. The shipped
rules chain them:

```
cafés, restaurants, business centres ──ideas──▶ pool ──▶ schools, high schools, universities ──research points──▶ pool ──▶ projects
(taverns, coaching inns, market squares and shops before 1800; academies)
```

### Tech trees

Research projects live in a **tech tree file**, apart from the rules, so
rule sets can share a tree, swap it, or go without one (then nothing is
locked). A rules file names its tree, which is read from
`<data>/techs/<id>.toml`:

```toml
tech_tree = "modern"                 # rules/glassbox.toml -> techs/modern.toml
```

Inline `[[tech]]` entries in a rules file still work and are merged with
the tree. The layout follows the tech tree of the Stronghold experiment:
branches, tiers, a prerequisite graph, rival "doctrine" choices and bonuses.

```toml
name = "Modern"
description = "Roads, towers, industry and power for a modern city."

[[tech]]
id = "steel_frame"
name = "Steel-frame towers"
description = "Lifts and steel skeletons let buildings rise past ten floors."
category = "Housing"                 # branch, groups the research window
tier = 2                             # depth, for display and order only
cost = { research = 4000 }           # pooled resources only
requires = ["motorways"]             # projects to finish first (optional)
unlocks = ["tower_2", "tower_3", "mall_3", "highway"]   # unit ids and tool ids
bonus = { goods = 0.2 }              # 20% more goods once done (optional)
excludes = ["service_economy"]       # rivals ruled out for good (optional)
regional = true                      # paid for by the whole region (optional)
obsoletes = { coal_plant = "old_power_station" }   # units it retires, and what each becomes (optional)
```

- **Gates:** `requires` and the cost decide when a project opens. `tier` and
  `category` only arrange the window, so a deep project opens as soon as
  its requirements are done.
- **What is locked:** a unit or tool that any project names stays locked
  until one of the projects naming it is done.
- **Locked units:** a plot never develops into a locked unit, and buildings
  never level up into one.
- **Locked tools:** they are greyed out in the tool bar, and their tooltip
  names the project they wait for.
- **Services:** a service tool is locked when the unit it builds is.
- **Rival projects:** finishing a project rules out every project it
  `excludes`, and every project that excludes it, for good. This makes a
  city choose a doctrine: a service economy or industrial policy, a free
  market or a guild charter.
- **Obsolete units:** once a project is done (in play, not by a city that
  picks its own projects), nothing builds the units it `obsoletes`. 1,200
  ticks later, about a year, every building of such a unit becomes the unit
  named for it, with nothing in stock. Give that unit `relic = true` (the
  inspector then offers to pull it down) and, if it is worth something,
  `salvage = 1500` (paid when it is pulled down; any unit can have one).
  Put relic units at the end of the rules file, like every new unit.
- **Government units:** three more keys on a unit, for the city's offices.
  `limit = 1` is the most a city can have of it (its tool is greyed out
  after that). `approval = 3` gives the mayor that many points for each one
  that works, times its satisfaction; all units together give 8 at most.
  `administration = -0.25` changes the `[administration]` bill by that
  share for each one that works; the bill stays between half and double.
  The tools `mayors_office`, `city_hall` and `neighbourhood_office` build
  the units `[services]` names for them.
- **Bonuses:** a finished project's `bonus` adds that share to the
  production of the resource (and of its kinds) in every building.
- **Region-wide projects:** with `regional = true` every town of a region
  pays into the project: what the other towns have paid is taken off the
  cost, and once one town finishes it they all have it. Towns learn of each
  other's payments from the region's summaries (written when a town is
  saved, or monthly on a region server). A town outside a region pays it all.
- **Choosing a project:** pick one in the 🔬 Research window, which groups
  projects by branch and tier and shows what each one rules out. A project
  draws on the pools each tick until it is paid for, and a progress bar
  shows how far along it is.
- **Without a research window** (the classic interface, Android), the city
  works through the projects in the order the tree lists them.
- **Demo towns** start with everything researched; of rival projects they
  take the first one listed.

| Tree | Branches and projects |
|---|---|
| `modern` (GlassBox) | Transport: Motorways (highway), Electric vehicles (the Vehicles policies). Economy: Service economy (+10% taxes, +30% ideas) or Industrial policy (+20% goods, +10% fuel); Computing (+25% research). Education: Secondary education (high school), Higher education (university). Housing: Steel-frame towers (High-rise, Slab tower, Skyscraper). Industry: Aeronautics (Aeronautics works), Water purification (waterworks). Power: Photovoltaics (solar farm), Wind power (wind turbine), Nuclear fission (nuclear plant), Nuclear fusion (fusion plant; region-wide, 120,000 points). Culture: Cultural institutions (archaeology museum, modern art museum, opera house), Tourism (resort hotel, observation tower, amusement park), Mass entertainment (stadium, shopping mall) |
| `pre-industrial` | Streets: Paving (cobbled streets). Farming: Crop rotation (+20% food and fodder), Horse breeding (Stables). Charter: Free market (Market square, +15% taxes) or Guild charter (Craft hall, +20% goods). Housing: Masonry (Courtyard house, Insula block). Civic: Bathing & medicine (Bathhouse), Studium generale (Studium), Spectacles (Arena, Theatre), Printing (+30% ideas, +15% research). Trade: Banking (Merchants' exchange) |

A school makes about 2 research points a tick, some 2,400 a year, so a
project takes from a few months to a few years. A high school makes 7 a
tick from 3 ideas and a university 24 from 8 (a school: 2 from 1); each
waits for its own project and teaches a wider area.

### Taxes and policies

Taxes and policies live in a **policy file**, apart from the rules like
tech trees. A rules file names it, and it is read from
`<data>/policies/<id>.toml` (inline `[[tax]]` and `[[policy]]` merge with it):

```toml
policy_set = "modern"                # rules/glassbox.toml -> policies/modern.toml
```

A **tax** scales a city resource (taxes) made by the units of some zones.
Units make what the rules write at the default rate, and in proportion at
other rates. Each point above the default adds `demand` to those zones and
`satisfaction` to the units paying; below the default, the opposite. Above
the default, `steep` takes that much more satisfaction per squared point: at
the modern rules' values one point costs 2 points of satisfaction, five
cost 18, and the top rate (20 %) 65, which empties the town.

```toml
[[tax]]
id = "property"
name = "Property tax"
resource = "taxes"                   # a city resource
zones = ["residential"]              # empty: every unit making it
rate = 9                             # default, percent
range = [0, 20]                      # what the city may set
demand = -0.4                        # zone demand per point above the default
satisfaction = -0.015                # per point above the default
steep = 0.004                        # more, per squared point above it
```

A **policy** is an axis of stances; the first is the default. A stance can
wait for a research project, the way the Stronghold experiment's stances
wait for a doctrine (the free market opens Festivals, the guild charter
Long hours):

```toml
[[policy]]
id = "energy"
name = "Energy"

[[policy.stance]]
id = "balanced"
name = "Balanced"

[[policy.stance]]
id = "atomic_age"
name = "Atomic age"
requires = "fission"                 # research project (optional)
bonus = { power = 0.3 }              # production share, as for research
needs = { car = -0.5 }               # what every unit needs, as a share (half the parking)
demand = { residential = -1.0 }      # per zone id
kinds = { "car.electric" = 0.6, "car.gasoline" = 0.4 }   # shares of a resource's kinds, in place of the rules'
traffic = { "Noise.level" = -0.3 }   # what every trip leaves on a map layer (agent rules), as a share
emits = { pollution = -0.35 }        # what buildings leave on a map layer (their `emits`), as a share
disasters = { epidemic = -0.5 }      # odds of a disaster, as a share
satisfaction = -0.02                 # for every unit
cost = 0.5                           # treasury per tick; negative earns
```

Set rates and stances in the 📜 **Policies** window. Without it (classic
interface, Android) every tax stays at its default and every policy at its
first stance. Saves keep both.

| File | Taxes | Policies |
|---|---|---|
| `modern` | Property, sales, business (9 %, 0-20 %) | Transport (car city, walkable centres), Energy (efficiency drive, atomic age), Education (free schooling, night classes), Growth (open city, strict zoning) |
| `pre-industrial` | Hearth tax (5 %), market tolls (8 %), guild dues (6 %) | Labour (festivals, long hours), Provision (feasts, thrift), Gates (open gates, town watch) |

## Society

Four **mechanics** in the spirit of the classic city builders, each one a
section of the rules and each one switched on or off per city:

| Mechanic | Rules | What it does |
|---|---|---|
| Wealth classes | `[[class]]`, `[classes]` | homes and jobs have a class, with its own demand, taxes, needs and desirability |
| Demand caps | `[[cap]]` | a zone's demand stops at a cap until amenities lift it |
| Commute times | `[commute]` | each home's average trip to work, with traffic; people walk when it is quicker |
| Education, health and age | `[cohorts]`, `teaches`, `heals` | children, adults and elderly; schooling, health, births and deaths |

- **On or off:** a new city plays with every mechanic its rules describe
  (the **Mechanics** list of the New City dialog unticks them). **City >
  Mechanics…** (the ⚙ button in the City panel, or File > Mechanics…)
  switches them later; `--mechanics all|none|classes,caps,commute,cohorts`
  does the same for the game and for `opencity-cli new` and `simulate`.
- **Old saves:** cities saved before 0.2.90 load with all four off and play
  exactly as they did: with the mechanics off the engine does not look at
  these sections. The choice is saved with the city (`mechanics`); a save
  with them all off is written as before.
- **Rules without them:** a rules file without a section has no such
  mechanic, whatever the switches say.

Both shipped rule sets describe all four.

### Wealth classes and desirability

```toml
[classes]
matched = ["workers"]      # jobs hire people of their own class (agent resources)
overqualified = true       # then richer people, when their own are short
underqualified = 0.5       # then poorer ones, for at most this share of the places
settle = 0.35              # desirability (0..1) a class needs to settle on a plot
margin = 0.1               # how much more a richer class must want it to move in
patience = 6               # checks in a row before a building changes class
every = 25                 # ticks between checks
zones = []                 # zones whose buildings have a class (empty: all)
scale = { land_value = 12, pollution = 30, crime = 10 }   # the value of a term counted as full

[[class]]
id = "high"
name = "Well-off"
colour = [0.45, 0.55, 1.0]
share = 0.2                # its part of the demand that is not told apart by class
tax_sensitivity = 1.4      # a factor on each tax's demand and satisfaction per point
produce = { residents = 0.8, workers = 0.85, shoppers = 1.3, taxes = 1.9 }   # factors on what its buildings make
needs = { power = 1.2, water = 1.2 }                                       # and on what they need
requires = { crime = { max = 4 }, "people.schooling" = { min = 40 } }      # where it can live and work
desirability.residential = { base = 0.3, land_value = 0.6, waterside = 0.25, pollution = -0.8, "people.commute" = -0.3, "people.schooling" = 0.2 }
desirability.industrial = { base = 0.1, workforce = 0.45, pollution = -0.5, "people.schooling" = 0.35 }
```

- **Every zone building has a class.** A plot that develops takes one of
  the classes that want to come (their demand) and score the place at least
  `settle`, more likely the more they want it. A building standing when
  classes are switched on gets the class that wants its place most.
- **Desirability** is a score from 0 to 1 per class and per place, from the
  class's weights for the zone there (residential for empty land). Each term
  is a value divided by its `scale` (a layer's `max` if not given), kept
  between 0 and 1, times its weight:
  - `base`: always 1;
  - any map layer: land value, pollution, crime, noise, coverage…;
  - `waterside`: 1 on the shore, down to 0 seven tiles inland;
  - `workforce` and `customers` (for jobs): workers of the class and
    shoppers living within a short trip, against the most anywhere;
  - `people.commute`, `people.schooling`, `people.health`: what the people
    living around are like (see below). A term whose mechanic is off counts
    as middling (0.5).
- **Classes by class:** their `produce` and `needs` factors scale what their
  buildings make and need; `requires` adds map conditions (society maps
  included).
- **Jobs and workers:** a job takes workers of its own class first, then of
  richer classes (`overqualified`), then poorer ones for at most
  `underqualified` of its places. Services, which have no class, take
  anyone.
- **Demand by class:** each zone's demand terms, with each class's own
  balances of the resources sent by agents (open jobs of its class, its
  jobless, its shoppers with nowhere to go…), and `share` of the rest (the
  base demand, policies). Tax rates are set per class (the Policies window
  shows a slider per class under each tax); a point above the default
  changes the class's demand and its buildings' satisfaction by the tax's
  `demand` and `satisfaction` times `tax_sensitivity`. A zone grows while
  any class wants to come, and a building grows a level while its class
  does.
- **Gentrification and decline:** every `every` ticks a building whose
  next richer class finds the place at least `settle + margin` desirable,
  can live there and wants to come, counts a step up; one whose class no
  longer finds it `settle` (or whose conditions fail) counts a step down,
  if the next poorer class wants it. After `patience` steps in a row the
  building changes class (twice as fast when its class cannot live there).
- **Nobody wants it:** a building whose place no class that can live there
  finds `settle` desirable loses satisfaction, down to half, and empties
  in time.
- **Regions:** commuters and shoppers trade with the neighbours as before,
  without a class: what the gates bring in or take out is shared among the
  classes in proportion to their own balances. Classes do not cross
  borders (yet).

### Demand caps

```toml
[[cap]]
id = "recreation"
name = "Parks and recreation"
zones = ["residential"]
classes = []                  # the classes it caps (empty: the whole zone)
counts = "residents"          # what it measures (default: residents for homes, jobs for the rest)
base = 2000                   # what the zone may hold with nothing that lifts it
lifts = { park = 300, stadium = 3000 }   # per working building, times its satisfaction
connections = 0               # per road or railway leaving the map
advice = "Residents want somewhere to go: build parks, a stadium or an amusement park."
```

- A zone (or the classes a cap names) **holds** what its buildings make of
  `counts` (or need of it: jobs are the workers a works needs), as the
  rules write it with the class factors.
- Within 15% of the cap, the zone's positive demand falls in a straight
  line, to nothing at the cap. The tightest cap binds.
- The City panel shows each zone's (and class's) cap under its demand bar,
  orange when it holds demand back; the news window says which and what
  lifts it. Caps naming classes are left out when the city has no classes.
- **Shipped:** parks and recreation for homes; culture for the well-off
  (museums, the opera, the university); business links for shops and
  offices (airport, station, landmarks); freight for industry (seaport,
  station, harbour); and connections to the neighbours for all. Before
  1800: wells and greens, fairs and travellers (the quay, the town hall),
  the carriage of goods (the quay, the granary), and roads to the
  neighbours.

### Commute times

```toml
[commute]
resource = "workers"   # the agent resource whose trips are commutes
minutes = 1.5          # minutes per street tile of trip
max = 60               # minutes at full colour, and the worst for desirability
walk = 0.4             # speed on foot, in street speeds (0: nobody chooses to walk)
park = 3               # street tiles of time lost getting the car out and parking it
```

- **Time:** a commute takes what the trip takes in the agent step (by road
  slowed by traffic, by highway, train, boat, tram, bus or metro, whichever
  is quickest), plus `park` by car. With `walk`, people go on foot when
  that is quicker: no car, no traffic. Each home (and each workplace)
  keeps its people's average, smoothed over the days.
- **Costs nothing extra:** it is read off the trips the engine routes
  anyway (no second routing), so a large city runs at the same speed.
- **Desirability:** `people.commute` is the homes' commute on their own
  tiles and the average of the homes around elsewhere: a long commute puts
  a class off.
- **Shown:** the inspector (minutes), View > Data layer > *Commute time*,
  the City panel (average and how people go), and the graphs (*Commute*).

### Education, health and age

```toml
[cohorts]
every = 20                 # ticks between steps (a year is the city's year)
start = [0.22, 0.62, 0.16] # newcomers: children, adults, elderly
childhood = 18             # years
working = 45               # years
life = [62, 86]            # life expectancy at health 0 and 100
births = 0.025             # children a year per adult
turnover = 0.06            # share of the people moving house a year
newcomers = 30             # their schooling (0..100)
follow = 0.6               # how far they bring the city's own schooling, when higher
study = 0.4                # share of the gap to what colleges teach that adults close a year
schooling = "education"    # the coverage layer of schools
care = "health"            # the coverage layer of care
air = { pollution = 20, "AirQuality.pm10" = 15 }   # health lost where a layer is at its max
base_health = 40           # health with no care at all
workers = "workers"        # what homes make that is their workforce
elderly_work = 0.2         # share of the elderly still at work

[[unit]]
id = "school"
teaches = { children = 400 }   # places by age group: children, adults, all
[[unit]]
id = "hospital"
heals = 1500                   # people it can care for
```

- **The people of each home** are shares of children, adults and elderly.
  Children grow up after `childhood` years, adults grow old after
  `working`, the elderly die by their life expectancy (`life`, by health);
  adults have children. A home keeps its size: births and deaths shift its
  shares.
- **Schooling** (0 to 100): children learn up to the school coverage where
  they live times the share of places (`teaches` of the working schools,
  half of the `all` places of museums) to go round; grown-up children bring
  it into the adults; adults learn at colleges (`adults` places: high
  schools and the university), closing `study` of the gap a year; people
  moving in and out bring `newcomers`' schooling, or more in a schooled
  city: `newcomers` plus `follow` of the way up to the city's own.
- **Health** (0 to 100): `base_health`, up to 100 with care coverage times
  the share of hospital places, less `air` where the air is dirty. It sets
  life expectancy.
- **Workforce:** a home makes workers by its share of adults (and
  `elderly_work` of the elderly) against newcomers', times 0.8 to 1.2 by
  health.
- **The hook for rules:** `people.schooling` and `people.health` are
  society maps that any unit (or class) can `require`, like a layer:
  `requires = { "people.schooling" = { min = 50 } }` needs educated people
  around. On a home they are its own adults; elsewhere the average of the
  homes around (a short commute). Zone rules can test the city-wide
  values (`test global people.schooling greater 40`). With the mechanic off
  such requirements hold.
- **Shown:** the City panel (*Ages, schooling, health*: an age pyramid,
  schooling and health with their course, places at school and in
  hospital), View > Data layer > *Schooling* and *Health of the people*,
  the inspector, and the graphs (*People*).

### Society maps

`desire.<class>`, `people.commute`, `people.schooling` and `people.health`
are worked out every 10 ticks from the city (they are not saved). View >
Data layer lists them after the rules' layers, and `requires` can name
them. With their mechanic off they do not exist and conditions on them
hold.

## Business, deals, rewards and upkeep

Seven more **mechanics** (0.2.91), each a section of the rules and each
switched on or off per city, like those of [Society](#society):

| Mechanic | Id | Rules | What it does |
|---|---|---|---|
| Kinds of industry and business | `branches` | `[[branch]]`, `[branches]` | farms, dirty industry, manufacturing, high-tech; shops and offices: each grows its own buildings by its own demand and desirability |
| Deals with the neighbours | `deals` | `[neighbour_deals]` | towns of a region sell one another power, water and rubbish disposal |
| Rewards and business deals | `rewards` | `[[reward]]`, `[[deal]]` | buildings earned by how the city does; money a month for a building nobody wants |
| Jails | `jails` | `[jails]`, `jail` on units | police hold the criminals they catch; full jails weaken them |
| Fire risk | `fire` | `[fire_risk]`, `fire_risk` on units and kinds | each building's own risk, by age, size, kind and coverage |
| Ageing utilities | `ageing` | `[ageing]` | plants, pumps and the mains wear; refurbish or replace |
| Historic preservation | `preservation` | `[preservation]` | a building marked historic is never redeveloped |

- **On or off:** a new city plays with every mechanic its rules describe
  but **ageing utilities**, which is off until switched on (`default`);
  ⚙ Mechanics, the New City dialog, `--mechanics` (ids above, `default`,
  `all`, `none`) and MCP `mechanics` switch them. Scenarios and packs play
  with them off.
- **Old saves:** cities saved before 0.2.91 load with these seven off and
  play exactly as they did (a 0.2.90 save keeps its four society
  mechanics). The switches are written to a save only when on, and the
  engine looks at none of these sections while they are off. The units the
  sections add stand at the end of the rules' list, so older saves keep
  their numbering; nothing builds them while the mechanics are off.
- **Before 1800** there is no crime map, so the pre-industrial rules have
  no jails; everything else has a period version (below).

### Kinds of industry and business

```toml
[branches]
settle = 0.3       # desirability a kind needs to settle on a plot
margin = 0.1       # how much more a kind must want a place to take it over
patience = 6       # checks in a row before a building turns over
every = 25         # ticks between checks

[[branch]]
id = "hightech"
name = "High-tech"
zone = "industrial"
share = 0.2                                   # its part of the zone's demand
units = [["software_studio"], ["software_studio", "electronics_plant"], ["electronics_plant", "research_park"]]
demand = [{ resource = "workers", from = "undelivered", class = "high", weight = 0.4 }]
desirability = { base = 0.3, "people.schooling" = 0.8, pollution = -0.6, land_value = 0.2, workforce = 0.25 }
requires = { "people.schooling" = { min = 35 }, pollution = { max = 18 } }
classes = ["middle", "high"]                  # who works there (with wealth classes)
replaces = ["heavy", "manufacturing"]         # kinds it takes over from
fire_risk = 0.8
```

- **Units:** one list per density of the zone, low to high: the buildings
  a plot of that density grows through, level by level (in city builder
  mode on a ladder zone, all of them in turn). Every unit belongs to one
  kind at most. Without the mechanic, zones grow their own `densities`.
- **Demand:** the zone's demand (after its caps, the most any class has)
  times `share` over the zone's kinds' shares, plus its own `demand` terms
  (a term with a `class` reads that class's balance; without wealth
  classes, the city's times the class's share), smoothed.
- **Settling:** an empty plot of a zone in demand goes to a kind whose
  demand is positive, that wants the place at least `settle` and whose
  `requires` hold there, picked by demand times desirability squared;
  then, with wealth classes, to one of the kind's `classes`. Buildings
  level up while their kind is in demand.
- **Taking over:** every `every` ticks a building whose place another kind
  wants more (one that `replaces` its kind, fits there, is in demand, and
  scores at least `settle + margin` and `margin` above the kind standing
  there) counts a check; after `patience` checks in a row it is rebuilt
  as that kind, at the same rung of its ladder (or the first). Dirty
  industry gives way to manufacturing, then to high-tech, as schooling
  rises and the air clears. A historic building never turns over.
- **Caps:** a `[[cap]]` with `branches = [...]` holds those kinds alone,
  all of them together (freight holds farms, dirty industry and
  manufacturing; business links the offices), from `branches_base` when
  it gives one (business links: 300 jobs of offices, against 1000 of all
  commerce). Without the mechanic it holds its zones as a whole, from
  `base`, as before.
- **Shown:** demand bars per kind in the City panel, View > Data layer >
  *Kinds of industry and business* (each building in its kind's colour)
  and *Desirability: <kind>*, the inspector, the graphs (*Demand by kind*,
  *Kinds*). `desire.<kind>` is a society map that rules can `require`.

The shipped kinds:

| Rules | Zone | Kinds |
|---|---|---|
| Modern | industrial | Farms (market garden, dairy, arable farm: big cheap land, little smoke, low-skill), Dirty industry (scrapyard to steelworks: working class, smoke), Manufacturing (food works, hangar, container yard, assembly plant, aircraft works), High-tech (software studio, electronics plant, research park: schooled people and clean air) |
| Modern | commercial | Shops and services (snack bar to grand hotel), Offices (insurance office, bank, office block, business centre, skyscraper: middle classes and the well-off) |
| Before 1800 | fields and crafts | Farms, Quarries and mines, Mills (windmill, watermill), Smithies and workshops, Guild crafts (weavers, craft hall, printing house: for those who learnt their letters) |
| Before 1800 | commercial | Market trade, Counting houses (scriveners, counting house, bank house, exchange) |

### Deals with the neighbours

```toml
[neighbour_deals]
resources = ["power", "water", "waste"]   # what towns may deal in
prices = { waste = 0.04 }                 # per unit, for a fair fee (else the resource's `price`)
penalty = 0.5                             # share of a month's fee per share not delivered
strikes = 3                               # months short in a row before the deal ends
break_fee = 2                             # months of fees the side that cancels pays
```

- **A deal** is so much per tick of a resource, from a seller to a
  neighbour, for a fee a month, for some months or until cancelled. It
  goes through crossings joined on both sides of the shared edge that
  carry it: a power line (or a street) for power, a **water main** (pipes
  on an edge tile are now border crossings, mirrored on the neighbour's
  map) for water, a road for the rubbish trucks. Automatic trade between
  towns is unchanged: water moves only under a deal.
- **Offers:** a town offers to sell or to buy; the other accepts or
  declines. A town nobody plays answers at once, from its summary: it
  sells if it has 80% of the amount to spare at no less than 80% of a fair
  fee, and buys if it lacks 30% of it at no more than 130%. Towns nobody
  plays also offer to sell what they have to spare and the open town
  lacks, now and then.
- **Each month** each town settles its own side. The seller sends the
  amount through its gates (as far as it has it to spare), is paid the fee
  for the share it delivered and pays `penalty` × fee × the share it
  missed when under 90%. The buyer takes in what is sent (as far as its
  buildings need it), pays the fee for the share delivered and receives
  the penalty. A seller short `strikes` months in a row loses the deal.
  A town nobody plays cannot run its side: its summary (what it had to
  spare when last played, against all it sells) stands in.
- **Cancelling** costs the side that cancels `break_fee` months of fees,
  which the other side collects at its next month's end.
- **Where:** in the region file (`contracts`), so both towns see the same
  deals; on a region server, through `POST /deal` (offer, accept, decline,
  cancel, the seller's monthly report, and collecting what is owed).
- Before 1800: grain and the carting away of refuse, by road.

### Rewards and business deals

```toml
[[reward]]
id = "courthouse"
name = "Courthouse"
unit = "courthouse"                       # the building it lets the city build
population = 3000                         # what it takes: people, approval (0-1),
buildings = { police_station = 2 }        # years, funds, schooling, buildings standing
cost = 6000
news = "The city is big enough for a court of its own."

[[deal]]
id = "casino"
name = "Casino"
unit = "casino"                           # its building, placed by the mayor
monthly = 900                             # paid while it stands
penalty = 6                               # months of it to end the deal early
downside = "Crime around it, and noise at night."

[[event]]
id = "casino_offer"
name = "A casino wants to open"
text = "…"
[[event.choice]]
label = "Sign the deal"
effect = { deal = "casino", approval = -1 }
[[event.choice]]
label = "Refuse"
```

- **Rewards** are checked at each month's end; once all conditions hold the
  reward is earned for good and the news says so. The Rewards and deals
  window shows each reward, how far the city is and what it still needs.
  An earned reward is placed with the **Landmark** tool (its Build
  button), at most `limit` of them. A unit named by a reward (the
  university) cannot be built with its own tool until the reward is
  earned. Its effects are its unit's: approval, land value, school
  places, cells, a lift to a cap (the botanical garden lifts recreation,
  the convention centre business links).
- **Business deals** are offered by events whose choice has `deal = …`
  (such events never come up for a city without the mechanic). Signed, the
  deal's building is placed from the window within `place_within` months
  (six), free; it pays `monthly` at each month's end while it stands, for
  `months` (0: for good). Ending it, or pulling its building down, costs
  `penalty` months of its money. The downside is the building's: crime,
  smoke, noise, land value, approval, or a great appetite for power.
- Modern rewards: founder's statue, mayor's residence, courthouse,
  botanical garden, university charter, convention centre. Deals: casino,
  military base, waste importer, private prison, data centre. Before 1800:
  founder's column, governor's villa, triumphal arch, forum, cathedral,
  guild hall; a gaming house, a garrison, a tannery, a county gaol.

### Jails, fire risk, ageing and preservation

```toml
[jails]
layer = "crime"            # what police catch criminals from
coverage = "police_safety"
arrests = 0.002            # caught a tick per point of crime in the town, times the share covered
release = 0.004            # share of those held who go free each tick
crowding = 0.6             # effect the police lose when the jails are full
crowded = 0.8              # share of the cells taken where they start to lose it

[fire_risk]
disaster = "fire"
age = 0.15                 # added per year a building has stood as it is
level = 0.25               # added per level above the first
coverage = 0.6             # taken away under full fire coverage
max = 5

[ageing]
wear = { coal_plant = 0.04, pumping_station = 0.04 }   # condition lost a year
loss = 0.4                 # a unit worn out makes 60%
refurbish = 0.4            # share of building it new, times the wear
mains = 0.04               # the water mains' wear a year
mains_resource = "water"
leaks = 0.4                # what worn-out mains lose
renew = 3                  # per tile of pipe
warn = 0.75                # the news and the advice warn here (and at 2/3 and 1/3 of it)

[preservation]
cost = 40                  # per tile
emits = { land_value = { amount = 1.5, radius = 4 } }
```

- **Jails:** units with `jail` (police stations 40 cells, the courthouse
  150, the prison 800) hold the criminals caught; cells count by how well
  the building works. Past `crowded`, the police lose up to `crowding` of
  their effect on crime (their negative crime emissions), and crime
  rises. City panel: *Jails, fire and wear*; graphs: *Jails*.
- **Fire risk:** 1 for a new house, times the unit's and its kind's
  `fire_risk` (a tank farm 2.5, a refinery 3, dirty industry 1.8, a
  bakery 1.5 before 1800). It decides where a fire breaks out (by risk),
  how readily it passes next door, and, as the city's mean, how often
  fires come. View > Data layer > *Fire risk*.
- **Off in a new city:** ageing is the one mechanic a new city starts
  without (it asks for upkeep); ⚙ Mechanics, `--mechanics default,ageing`
  or `all` switch it on. `default` is what a new city plays with.
- **Ageing:** a unit's `condition` (1 new) falls by its `wear` a year; it
  makes `1 - loss × (1 - condition)` of what it would (a well or a tower,
  which makes nothing, covers that much less). The inspector shows the
  condition and refurbishes it (`refurbish` × what building it costs ×
  the wear); pulling it down and building anew does the same. The mains
  leak `leaks × (1 - condition)` of the water made; the City panel renews
  them. View > Data layer > *Wear of utilities*. Roads do not wear yet.
- **Warnings:** when a utility (or the mains) wears past `warn` (75%),
  then two thirds and one third of it, the news says so with what it
  makes and what refurbishing costs. From `warn` down, the News and advice
  window lists the worn ones (worst first) with a **Refurbish** or
  **Renew** button, and the City panel lists every utility under 95% with
  **Show** and **Refurbish**. MCP's `city` advice carries the same action.
- **Preservation:** the inspector marks a home, shop or works historic
  (`cost` a tile): it never levels up or down, changes class or kind, or
  turns over, and emits `emits` around it as a landmark. View > Data
  layer > *Historic buildings*.

### Tuning (0.2.91)

The numbers of the shipped modern rules were set by the balance runs of
`crates/opencity-core/tests/mechanics.rs` (`balance_report_0291`, ignored:
`BALANCE_YEARS=12 cargo test --release -p opencity-core --test mechanics
balance_report_0291 -- --ignored --nocapture`); the tables are in
[BALANCE.md](BALANCE.md).

- **A big city is a layout question first.** The earlier report's big
  town (four times the homes on the small town's one strip of works and
  one coal plant) collapsed because it had a quarter of the power, the
  jobs and the services it needed. A city laid out for its size (power
  for all, works within a commute of the homes, a police and a fire
  station within a truck's drive of every street) keeps 78-89% approval
  at 5,500-6,000 people with the mechanics on, through twelve years.
- **Schooling:** adults close `study` (0.4, was a fixed 0.25) of the gap
  to what the colleges teach each year, and newcomers bring `follow` (0.6)
  of the city's schooling when it is higher than `newcomers`. With a
  university, grown-ups reach 50-60 within a few years; without one they
  stay in the 30s.
- **High-tech** needs schooling 35 (the units 35, 40 and 45) and clean air,
  and scores schooling more (`base` 0.3, `people.schooling` 0.8). Dirty
  industry no longer settles where schooling is over 50 (labourers are
  short) and likes schooled places less (-0.4); manufacturing too
  (-0.2). High-tech takes a fifth of the industrial demand. On clean land
  (a tech park among the homes) it takes a share of the works long before
  it could take over the dirty districts, where the smoke keeps it out.
- **Caps** bite at sizes a player meets: parks and recreation at 2,000
  residents (+300 a park), the neighbours at 2,000 + 1,500 a road off the
  map, freight at 1,000 jobs of farms and dirty and manufacturing works
  (+600 a station), business links at 300 office jobs with kinds of
  business (`branches_base`; 1,000 jobs of all commerce without them).
- **Middle-class works** score a place a little higher (`base` 0.35, and
  schooling), so that high-tech, which hires the middle class and the
  well-off, finds staff.
- **Ageing utilities** are off in a new city; on, the news warns at 75%.
- **The university charter** comes at 4,000 people (was 5,000).
- **Before 1800** the cohorts follow the same pattern (`follow` 0.5,
  `study` 0.35); the other numbers are as they were.

## Playing

* The zone tools show a **Low / Medium / High** density switch.
* The **City** panel shows zone demand and, per resource, what was delivered
  against what was wanted. Shortages are orange.
* **Inspect** (`/`) a building to see its name and description, its zone,
  density and level ("level 2 of 3"), its size in tiles and floors, its
  satisfaction, needs, production and layer requirements. Inspect a road for
  its kind, speed, capacity, lanes, cost and traffic.
* **View > Data layer** draws pollution, land value or a service's coverage over the map.
* **Resource network** (`V`, **View > Resource network**, or **Network** in the
  City panel) lays the GlassBox network over the map, on the networks
  that carry it. Each link (a sender to a receiver) is followed along its
  own network and summed per stretch:
  * people, cars, lorries and buses along the streets (every kind of road),
    joining each building at its nearest street tile;
  * trains along the track between stations, and boats over the water
    between harbours (the walk to the stop is drawn straight);
  * power along power lines, streets and the buildings it runs through
    (whatever the grid network lists, `through_buildings` included), drawn
    higher, without travelling dots;
  * a border gate is one more node: its trips start or end on its edge tile.

  Each resource has its own lane in its colour (`colour` in `[[resource]]`),
  on the right of the way it travels. Lanes are as thick as the flow,
  smoothed over recent ticks, with dots streaming along them. Buildings that
  lack a shown resource are tinted red by how much they lack. Hover a
  stretch to read the resource, the way and the amount per tick.
  * The panel toggles each resource. Workers, shoppers and goods are on by
    default; power is off. It hides stretches under an amount and switches the
    shortage tint. **Only the inspected building's links** isolates one
    building.
  * Per resource, it lists links, amount per tick, mean trip length, the share
    served and the unmet amount. Two lists, **Busiest links** and **Biggest
    shortages**, jump to a building when clicked.
  * **Inspect** (`/`) a building to list its incoming and outgoing links,
    with links to the buildings at the other end.
* **GlassBox graphs** (`G`, **View > GlassBox graphs** or the button in the City panel)
  plot every series the engine samples each tick, for the last 2000 ticks:
  demand; produced, delivered, unmet and undelivered resources; buildings and
  average satisfaction per zone; layer mean and maximum; logged metrics; funds;
  and growth churn (buildings built, abandoned, levelled up or down).
  * Tick series on and off in the list (with a filter), or pick a preset.
  * Zoom with the wheel, pan by dragging, double-click to reset. Hover to read
    values, and click legend entries to hide lines.
  * Choose the time range, **Normalise** each series to its maximum to compare
    shapes, and smooth with a moving average.
  * The table gives last, min, max, mean, standard deviation and trend per 100
    ticks for each shown series. **Reversals** counts how often a series changed
    direction, and is orange when it oscillates.
  * **Export CSV** writes the shown series (all of them when none is shown)
    next to the save file.

## The rules editor

**View > Rules editor…** edits a rules set inside the game: its rules
file, its GlassBox scripts, its tech tree and its policies. It opens on the
city's rules; the menu at the top switches to another set.

![The rules editor's graph](rules-editor.png)

* **Text** shows each file in a tab, in colour. Comments, sections, keys,
  numbers and strings each have their own colour, and every id the rules
  define is coloured by its kind: resources, buildings, networks, map
  layers, zones and projects.
  * **Hints** appear under the cursor as you type, drawn from what the rules
    already define and fitted to where you are. `needs`, `produce` and
    `sends` offer resources; `network` offers networks; `structures` offers
    structure names; `requires` and `emits` offer map layers (projects in a
    `[[tech]]`); `units` offers buildings. Writing a key offers the fields of
    the section you are in. In scripts, `appliesTo` offers buildings, `map`
    offers layers, and keywords complete everywhere. **Tab** takes the
    highlighted hint, **↑↓** move through them, **Esc** hides them.
  * **Checking** runs after every change. The bar says *Valid* and counts
    what the rules define, or names the first problem with its file and
    line: TOML mistakes, script errors, and ids that point at nothing.
    Click it to jump there.
* **Graph** shows one thing at a time with what goes in and out of it.
  Start from the overview, or type in **Find**:
  * a **building** shows what it needs on the left and what it makes on the
    right. The amounts can be changed by dragging, × removes one, and
    **+ needs** / **+ makes** add a resource. The rules file is rewritten
    in place, its comments and layout kept. Below, the **map layers** it
    raises (amount, radius) and those it needs (at least, at most) are
    edited the same way, with **+ raises** / **+ needs at least** / **+
    needs at most**. **Duplicate…** starts a new building as a copy of it.
    A building defined by a script is shown but edited in the text;
  * a **resource** shows the buildings that make it and the ones that need
    it, how it travels and its trade price;
  * a **network** shows what it is made of, its vehicles and the resources
    it carries;
  * a **map layer** shows the buildings that raise it and those that need
    it within bounds, and edits how it spreads, how fast it fades and the
    value shown at full colour.

  ![A map layer in the graph](rules-layer.png)

  **+ Building**, **+ Resource** and **+ Map layer** in the overview add a
  new one to the rules file: an id, a name, and a model for a building or
  how a resource travels (and on which network). A copied building goes
  right after the one it copies, the rest at the end of the file. A new
  building is built once a zone density lists it or a tool maps to it under
  `[services]` (in the text).

  Click any node to move to it. **Show in text** jumps to its definition.
* **Try on this city** runs the open city on the edited rules at once,
  without saving them, when they are valid. **Save** writes the files to
  the data folder (`rules/`, `techs/`, `policies/`) and reloads them;
  **Revert** goes back to the saved files. Packs hide the editor.

## GlassBox rule scripts

Behaviour can also be written in the GlassBox rule language (`unitRule`,
`mapRule`, `zoneRule`, `agentRule`), including the Extended GlassBox metrics,
in `.gbx` scripts listed under `scripts`. See [GLASSBOX.md](GLASSBOX.md).

## File format

```toml
id = "my_rules"
name = "My rules"
population = "residents"           # resource counted as population
scripts = ["my_rules.gbx"]         # GlassBox rule scripts (optional)
tech_tree = "my_tree"              # techs/my_tree.toml (optional)
policy_set = "my_policies"         # policies/my_policies.toml (optional)

[growth]                           # level_up, level_down, chance, max_new, road_access

[[resource]]                       # id, name, transport, network, max_trip, colour, uses, trail
  [[resource.subtype]]             # id, name, share, max_trip, colour, uses, trail
[[network]]                        # id, name, structures, through_buildings
[[network.vehicle]]                # id, name, model, ways, speed, carries, share, direct, meshes
[[layer]]                          # id, name, diffusion, decay, colour, max
[[zone]]                           # id, name, structure, densities, demand, base_demand, round_the_clock, ladder, builder_start
[services]                         # tool id = unit id
[[unit]]                           # id, name, description, graphic, produce, needs, sends, emits, requires, build_cost
[[tech]]                           # id, name, description, category, tier, cost, requires, unlocks, bonus, excludes, obsoletes
[[tax]]                            # id, name, description, resource, zones, rate, range, demand, satisfaction
[[policy]]                         # id, name, description
  [[policy.stance]]                # id, name, description, requires, bonus, needs, demand, kinds, traffic, satisfaction, cost
[classes]                          # matched, overqualified, underqualified, zones, scale, settle, margin, patience, every
[[class]]                          # id, name, description, colour, share, produce, needs, requires, desirability, tax_sensitivity
[[cap]]                            # id, name, zones, classes, counts, base, lifts, connections, advice, branches, branches_base
[commute]                          # resource, minutes, max, walk, park
[cohorts]                          # year, every, start, childhood, working, life, births, turnover, newcomers, follow, study, schooling, care, air, base_health, workers, elderly_work
```

Units can also have `teaches` (school places by age group) and `heals`
(people cared for), read by `[cohorts]` (see [Society](#society)).

A tech tree file holds `name`, `description` and `[[tech]]` entries; a
policy file holds `name`, `description`, `[[tax]]` and `[[policy]]`. Both
merge with any inline entries of the rules file before it is validated.

Top-level keys also include `description`, `years` (the ages the rules
suit) and `disabled_tools` (tool ids hidden with these rules).

`graphic` is an OpenCity model code (see `assets/graphism.conf`). The model's
footprint is the unit's size, and skins restyle it like any other building.
Rules files are validated on load, and errors name the faulty reference.
