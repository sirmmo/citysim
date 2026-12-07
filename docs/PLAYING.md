# Playing citysim

A guide to building and running a city. For the file formats behind the
game see [RULES.md](RULES.md); for the documentation index see
[README.md](README.md).

## Starting a city

- **File > New city…** opens the new city dialog:
  - **Map:** width, length, relief, water, shape, rivers, trees and seed (🎲 picks a random one). Rivers run from the high ground down to the sea, a lake or the edge of the map; roads, tracks and power lines cross them, and a road or track over water is a **bridge**, at three times the price of the tile. Boats pass under bridges.
  - **Era:** Antiquity, Middle Ages, Renaissance, Industrial age or Modern, plus a culture for antiquity.
  - **Rules:** **Classic** is OpenCity's original growth rules. **GlassBox** is the data-driven engine. Cities before 1800 default to the pre-industrial GlassBox rules.
  - **Mechanics** (GlassBox rules): wealth classes, demand caps, commute times, and education, health and age, all on unless you untick them (see [Classes, caps, commutes and the people](#classes-caps-commutes-and-the-people)).
  - **City builder** (GlassBox rules): plots start as tents and grow as far as their needs are met, as in the Anno and Pharaoh games. The density you paint no longer matters for homes and shops: a tent becomes a hut (or a little house) once there is food (or power) to spare for one, then a cottage, a family house, a town house and up, and falls back down when what it needs stops coming. Fields, mines and workshops (and modern industry) still grow as painted. The choice is saved with the city.

![A road bridge over a river, with the banks sloping down to the water](rivers.png)

- **File > Import GeoJSON…** builds a city from OpenHistoryMap, OpenHistoricalMap or OpenFantasyMap data (see [GEOJSON.md](GEOJSON.md)).
- **From the command line:** `--demo` starts a demo town and `--load FILE` opens a saved one.

## In the browser

The same game runs at <http://ingmmo.com/citysim/play/>, with these
differences:

- **Saves** live in the browser's local storage, not in files. File > Save
  keeps one city under the name shown; *Save as…* with another name keeps
  several. Clearing the site's data loses them, and a private window forgets
  them when closed. Very large cities may not fit (browsers allow about 5 MB).
- **Exports** (GeoJSON, CSV) are downloaded instead of written to a folder.
- **Regions** work: File > New region… keeps the region and its towns in the
  browser's storage, Open region… lists them, and Join region server… reaches
  a server over HTTP (the page is served over plain HTTP, so an `http://`
  server address works; the server answers browsers from any origin). Add
  `?join=http://host:8077&player=ada&slot=0,0` to the address to join at once.
- **Options** go in the address: `play/?demo&game-rules=glassbox&skin=modern`
  is `--demo --game-rules glassbox --skin modern`; `?seed=7&size=80x80` works
  the same way.
- The ancient cultures have no buildings (their art is installed by the
  desktop game); the other skins are all there.
- **OpenTactics links** (`play/#holding=…`) open a city run for an
  OpenTactics game (see [A city for OpenTactics](#a-city-for-opentactics)).

### Installing it as an app

Opened at <https://ingmmo.com/citysim/play/> (with the **s**), the game
installs like an app: it gets its own icon and window, and it starts with or
without a network.

- **Chrome and Edge**, on a computer or on Android: File > Install as an
  app…, or the install button in the address bar. The menu item is there only
  while the browser offers it (a secure page, not installed yet).
- **Safari on an iPhone or iPad:** Share > Add to Home Screen. **On a Mac:**
  File > Add to Dock.
- **Firefox** on Android: menu > Install. Firefox on a computer does not
  install sites, but still keeps the game for playing offline.

Things to know:

- The first visit keeps the whole game (about 21 MB) in the browser. After
  that it starts from there, also in an ordinary tab.
- When a new version is out, the game downloads it while you play the old
  one and then shows *A new version of citysim is ready* in the corner. Save,
  then click it; or just close the game, and the next start uses the new one.
- **Saves belong to the address.** The `http://` and the `https://` address
  are two places to the browser, each with its own saves. Cities saved at one
  do not show at the other.
- **Region servers:** a page served over https may only reach `https://`
  servers (and `http://localhost`). To join a plain `http://` server on
  another machine, play at the `http://` address, which cannot be installed.

## Controls

The interface is drawn at the screen's pixel density, so it keeps its
size on phones and high-resolution screens (on narrow screens the City
panel starts hidden, to leave room for the map). **View > Size of the
interface** makes it Large or Huge on top of that, and `--ui-scale 1.5`
(in the browser, `?ui-scale=1.5`) sets it from the start.

| Input | Action |
|---|---|
| Left drag | Use the selected tool. Zones and roads cover the dragged area. |
| Right drag, Q / E, PageUp / PageDown | Rotate the view |
| Middle drag, arrows, WASD | Pan (hold Shift or Alt to go faster) |
| Wheel, + / −, Insert / Delete | Zoom |
| Home / End | Tilt |
| R, C, I | Residential, commercial, industrial zone |
| P | The street of the age: asphalt, else paved, else dirt |
| L, T | Power line, trees |
| X | Bulldozer |
| U, J | Raise, lower terrain |
| / | Inspect a tile |
| N | Drop the tool |
| O | Turn the inspected plant or service a quarter |
| G | GlassBox graphs |
| V | Resource network on the map |
| B | Underground view: water pipes and metro tunnels |
| Space, F | Pause, fast forward |
| Esc | Drop the tool, or open the menu (new, load, save, quit) |

**On phones and other touch screens:**
- With no tool selected, drag with one finger to pan.
- Two fingers pan, pinch zooms and twist rotates.
- The menu is the button under the speed control.

## Building

- **The sidebar:** zones and their density at the top. Below them, each
  family of tools is one row: **Roads, Rail, Waterways, Power, Water,
  Waste, Services, Amenities, Land**. The icon on the left picks the last tool you used
  from that family; the name opens a submenu beside the sidebar with all of
  them, with their prices. A row shows the tool in use. Bulldozer and
  Inspect stay at the bottom.
- **Zones** grow when they have a road nearby and power (in the modern rules), and are close to the other two zone types.
  - Under GlassBox rules, pick a **density** (low, medium, high) before zoning. Denser zones cost more and grow bigger buildings. In a **City builder** city the choice is only for industry: homes and shops are zoned at the lowest price and grow from there.
- **Roads** come in four kinds that connect to each other. Each era offers its own.

  | Road | Cost | Speed | Capacity | Notes |
  |---|---|---|---|---|
  | Street | $5 | 1 | 1 | Modern asphalt |
  | Highway | $25 | 2.5 | 3 | Buildings cannot open onto it |
  | Paved street | $3 | 0.8 | 0.7 | Cobbles of older towns |
  | Dirt road | $1 | 0.5 | 0.4 | Cheap, slow, narrow |

  | Railway | $20 | 4 | 4 | Trains only; roads cross it at level crossings |
  | Tram line | $15 | 1 | 1 | A street with tram tracks: cars use it too |

  Dragging a road over another kind rebuilds it, but roads leave track alone.
- **Railways:** lay track with the Railway tool, then put a **Railway
  station** next to it, near a street. Places within 8 tiles of a station
  reach places near every other station on the same line, even in another
  town no road joins. Trains run between the stations. In the modern rules
  rail waits for the **Railways** research project; there is none before 1800.
- **Buses and trams** (modern GlassBox rules, after the **Public
  transport** research project):
  - **Trams:** drag the **Tram line** tool (Rail) along streets to lay
    tracks in them. Cars still drive there. Put **Tram stops** beside the
    tram street. Places within 8 tiles of a stop reach places near every
    other stop on the same line, at twice street speed.
  - **Buses:** put **Bus stops** (Roads) beside any streets. Places near
    two bus stops on one street network reach each other at 1.5 times
    street speed.
  - **Metro** (after the **Metro** research project): drag the **Metro
    line** tool (Rail) to bore tunnels under anything: streets, buildings,
    open land. Put a **Metro station** over the tunnel or right beside it.
    Stations on one run of tunnels link the places around them at three
    times street speed, and traffic never slows them. The underground view
    (**B**) shows the tunnels in orange beside the blue water pipes; there
    the bulldozer digs up both.

    ![The underground view: a metro tunnel (orange) and the water mains](metro.png)
  - Busy streets slow trips by car (inspect a road to see how full it
    is). Trams and trains run on their own tracks, buses feel half the
    traffic, and highways bypass it.
  - A ride costs the walk to and from the stops and 3 tiles' worth of
    boarding, so it pays for longer trips: people reach work and shops
    farther away than they could drive to. Trams and buses run between
    the stops on the map.

  ![A tram stop beside a tram street](transit.png)
  - To decide where they go yourself, see
    [Drawing the routes yourself](#drawing-the-routes-yourself).
- **Plants and services** (power plants, fire stations, police, hospitals, schools, wells…):
  - **Placing:** a new one turns to face the street beside it, and the preview shows the footprint it will take.
  - **Turning:** inspect it and press **⟳ Turn**, or **O**. Long buildings swap their footprint when turned.
- **Ports:** a **Seaport** (on the shore, like a harbour) and an **Airport** trade with the rest of the world under GlassBox rules: the seaport brings in the goods and fuel the city lacks and ships out what it cannot sell; the airport flies in customers for the shops, some freight, and tourists (see Tourism below). Both need research (*Ports*, *Aviation*), workers and power, and pay for what they import at the resource's price. Inspect one to see what went through. Under classic rules they are landmarks.

  ![An airport with its runway and terminal, and a seaport with cranes over containers](ports.png)
- **Harbours and canals:** a **Harbour** goes on dry land with water within
  2 tiles, past the sloping shore. Places near harbours on the same lake,
  river, coast or canal trade with each other, carried by ships (rowing and
  sailing boats before 1800, at a **Quay**). The **Canal** tool digs empty
  land below the water line to join waters or bring them to a town.
- **Water** (GlassBox rules): bigger buildings want water, and dense
  ones want their sewage treated. Water reaches them through pipes laid
  underground.
  - **Pumping station:** pumps ground water into the mains as it finds
    it. It needs power, clean air and clean ground water around it.
  - **Water tower:** a small store of water that needs no power.
  - **Waterworks** (3 × 3, $2,600, after *Water purification*): filters
    what it draws. Twice a pumping station's water, clean whatever the
    ground it stands on.
  - **Sewage treatment plant:** treats the sewage of the buildings on its
    mains; nobody wants to live next to one.
  - **Sewage outfall** (1 × 1, $300): lets the sewage of its mains out as
    it comes. No staff, no power, next to no upkeep, and dirty ground
    water for some ten tiles around. A cheap start for a small town, well
    away from its pumps and homes.
  - **Reed bed** (2 × 2, $400): a planted pond that cleans the ground
    water around it and raises land value a little.

  **Water pollution.** Dirty water in the ground has its own map (**View >
  Data layer > Water pollution**). It comes from sewage nobody treats (it
  runs into the ground under the building that made it), from sewage
  outfalls, from landfills, and from the slaughterhouse, the tank farm,
  the refinery and the steelworks. It seeps to the tiles around and clears
  within a few months once its source is gone. Where it is high:
  - a pumping station above 8 gives half its water;
  - land above 5 loses value;
  - family houses, apartment blocks, high-rises and slab towers above 10
    are half as content.

  So: treat the sewage, keep landfills, outfalls and heavy industry away
  from the pumps, plant reed beds where the ground is dirty, or draw the
  town's water through a waterworks. In a city saved before 0.2.63 a
  landfill next to a pumping station now costs water: move one of them.
  - **Water pipe:** drag it like a road. Pipes go underground, under
    streets, buildings or open land, and cost the same everywhere. A
    building gets water from a pipe under it, or under the street beside
    it, and passes it on to the buildings it touches.

  **Underground view:** press **B** (or View > Underground), or pick
  any Water tool, to fade the city and see the pipes. In this view the
  bulldozer digs up pipes and leaves everything above them; outside it,
  the bulldozer never touches pipes. The inspector says when a water
  main runs under a tile. What belongs to the mains stands out of the
  faded city under a beacon: pumping stations in blue, water towers in
  cyan, sewage treatment plants in green, outfalls in brown. Metro stations glow orange (bus and
  tram stops stay dim). With a water tool in hand the metro tunnels
  fade, and with a metro tool the mains do.

  ![The underground view: water mains under the streets](underground.png)

  Level-2 buildings need water. Medium and high density buildings from
  level 2 also need sewage treatment.
- **Waste** (GlassBox rules): rubbish trucks go out from these buildings
  to collect from the buildings around them. Level-3 buildings need
  collection.
  - **Landfill:** cheap, but it smells and lowers land value nearby.
  - **Recycling centre:** collects less, but sends materials back to the
    shops as goods.
  - **Incinerator:** burns rubbish and makes some power, with smoke.

  Before 1800 the dump is a **Midden**, and handcarts take the refuse of
  the biggest houses there; wells still give the water.
- **Disasters:** fires, floods and epidemics (great fires and plague
  before 1800) strike now and then. Fire coverage protects against fire and
  health coverage against sickness; floods hit low ground by the water. A
  notice says where it struck and how many buildings it hit, and fire trucks
  head there. The **Disasters** menu switches them off or sets one off by hand.
  - **A nuclear accident** can only happen at a nuclear plant, and how you
    run the plant decides how likely it is. With its staff, its upkeep and
    its full budget a plant is safe for about a hundred years. Cut its
    funding in the Budget window to half, or leave it short of workers,
    and it is one accident in ten years; the *Atomic age* energy policy
    doubles the risk. The plant is lost, most homes, shops and factories
    within seven tiles are evacuated at once, and radiation stays on the
    land (**View > Data layer > Radiation**): nothing is built and nobody
    stays where it is above 4. It fades by half every seven months, so the
    edge of the zone is back within months and the middle after more than
    two years. Fusion plants, coal plants and the others have no such risk.
  - **A fire burns for a while.** Buildings on fire show flames, smoke and a
    flame mark over the roof. Each stands for some twenty ticks; until then
    fire coverage may put it out and save it, and the fire may pass to the
    buildings next door, less easily where coverage is good. With no fire
    station in reach, what burns is lost, and a whole block can go.
    Bulldozing the neighbours makes a firebreak. When the last fire is out
    a message counts the buildings lost and saved.
  - Flooded buildings carry a wave mark and the ill a red cross, for as
    long as it lasts. The inspector says what a building suffers from.
- **Amenities** (their own row in the sidebar): places people go to. They
  take visitors, who are the shoppers looking for somewhere to go, raise
  the land value around them, and need staff, power and upkeep.

  | Amenity | Size | Gives | Needs research |
  |---|---|---|---|
  | Museum | 3 × 3 | 1.5 ideas a tick, land value | no |
  | Archaeology museum | 3 × 3 | 2 ideas, land value, some education around it | Cultural institutions |
  | Modern art museum | 3 × 3 | 3 ideas, more land value | Cultural institutions |
  | Opera house | 4 × 3 | 2 ideas, the most land value, over the widest area | Cultural institutions |
  | Stadium | 6 × 5 | takings (taxes), land value far around; noise next door, 120 visitors and 40 cars a tick | Mass entertainment |
  | Shopping mall | 5 × 4 | the taxes of a skyscraper, no upkeep; wants 110 shoppers, goods, and parking | Mass entertainment |

  Ideas feed the schools (see Research). Before 1800 there are an **Arena**
  and a **Theatre** (after *Spectacles*) and no museums or mall.
- **Government** (GlassBox rules, in the Services row): the city's own offices. They need a street, staff and power.

  | Office | Size | Cost | How many | Gives |
  |---|---|---|---|---|
  | Mayor's office | 2 × 2 | $2,500 | one | 3 points of approval |
  | City hall | 4 × 3 | $6,000 | one | running the city costs a quarter less |
  | Neighbourhood office | 2 × 1 | $800 | any number | half a point of approval and 2% off the cost of running the city, each |

  All three raise the value of the land around. What they give goes by how well they are staffed and supplied. Together the offices give at most 8 points of approval, and the cost of running the city never falls under half. A city hall pays for itself from about 500 residents on. Before 1800 they are the **Magistrate's house**, the **Town hall** and the **Ward house**.
- **Tourism** (GlassBox rules, after the research project *Tourism*).
  Tourists are a resource of their own, apart from the town's shoppers.
  They arrive at the **airport** (80 a tick), the **railway station** (20)
  and the **harbour** (12), and go by coach and taxi, 40 tiles of road at
  most, to the places that want them:

  | Place | Size | Cost | Wants | Gives |
  |---|---|---|---|---|
  | Resort hotel | 4 × 3 | $6,000 | 40 tourists, 18 staff, goods, power, water, sewage, rubbish collection | 2.0 taxes a tick, no upkeep; some land value |
  | Observation tower | 2 × 2 | $3,500 | 15 tourists, 3 staff, power, upkeep 0.3 | 0.5 taxes, and land value over a wide area |
  | Amusement park | 6 × 5 | $12,000 | 80 tourists, 40 shoppers, 35 staff, power, water, parking | 3.2 taxes, no upkeep; noise next door |

  These places live on visitors: with fewer than half of the tourists it
  wants, one all but closes and pays little. So count the arrivals before
  building: a station fills a tower, an airport a hotel and half a park.
  The *Tourism* policy brings more through each gateway: an **advertising
  campaign** a third more for $0.6 a tick, a **festival season** half as
  many again (and busier shops, and residents a point less happy) for
  $1.4. In a region, tourists nobody takes in one town go on by road to
  the neighbours that have something to show, so a town without an
  airport can live on its neighbour's.
- **Services cover what they can reach by road.** Fire, police and health
  coverage spreads along the streets from the building, so a station on a
  street cut off from a neighbourhood does not protect it. Fire trucks,
  police cars and ambulances (the watch and guards on foot before 1800) go
  out to the buildings they cover.
- **Locked tools** are greyed out until research unlocks them; their tooltip names the project.

## The city panel

Each part of the panel on the right (zones and power, demand, people,
resources, metrics, the chart, about the city) folds away with a click on
its title, and the panel scrolls. On a screen under 760 pixels tall the
parts from the resources down start folded. The parts you fold or open
yourself stay that way the next time you play (kept in `ui-folds.json`
beside the settings file, or in the browser).

The right-hand panel shows:
- zone sizes and power;
- demand for each zone (GlassBox), which comes from what the city lacks: jobs left open, shoppers and goods with nowhere to go; with wealth classes, a bar per class, and with demand caps the cap each meets;
- with the society mechanics, the classes (residents and jobs) and the people's ages, schooling, health and commutes;
- people out of work and people without a home (see Jobs, homes and crime below);
- what each resource delivered against what was wanted (orange when short), with taxes, upkeep and pools such as ideas;
- metrics from the rule scripts and the last 20 years of population and funds.

Click any building with the inspect tool (/) to see:
- its zone, density and level, size and floors;
- its satisfaction;
- what it needs and makes, where its supplies come from and what it lacks;
- the map layers on its tile.

## Classes, caps, commutes and the people

Four mechanics make a GlassBox city richer to play. A new city has them
all; **⚙ Mechanics** in the City panel (or **File > Mechanics…**) switches
each on or off at any time, and the save keeps the choice. Cities saved
before version 0.2.90 open with them off and play as they always did.

![Desirability of the well-off: high by the lake and the parks, low by the works](society-desire.png)

- **Wealth classes.** Every home, shop and works is working class, middle
  class or well-off (before 1800: labourers, artisans, merchants and
  gentry).
  - Each class has its own **demand** (the *Demand* part of the City panel
    shows a bar per class), its own **tax rates** (the 📜 Policies window has
    a slider per class under each tax; the well-off mind taxes most) and its
    own needs: the well-off pay more taxes, need more power and water, and
    want little crime and educated neighbours.
  - **Jobs hire their own class**, then richer people, and poorer ones for
    half their places at most. Homes of a class with no jobs for it empty;
    works of a class nobody of it lives near stay short of staff.
  - **Desirability:** each class scores every place, from land value,
    pollution, noise, crime, the water's edge, the commute, the schools and
    health around, and (for shops and works) customers and workers within
    reach. **View > Data layer > Desirability** shows it per class. The
    well-off want the parks and the water, far from the works; the working
    class takes what is left.
  - **Neighbourhoods change:** where a richer class wants a place and wants
    to come, it moves in, a building at a time; where the class living
    there no longer wants it, a poorer one takes over. A place nobody wants
    empties. The inspector shows a building's class, who is moving in, and
    how much each class wants the place.
- **Demand caps.** A zone stops growing at a cap until amenities lift it:
  parks, a stadium or an amusement park for homes; museums, an opera house
  or a university for the well-off; an airport, a railway station and
  landmarks for shops and offices; a seaport, a station or a harbour for
  industry; and roads or railways off the edge of the map for all. Under
  each demand bar the panel names the cap it meets (orange when it holds
  demand back), and the 📰 News window says what would lift it.
- **Commute times.** Every home's commute is timed along its workers'
  trips, by the quickest way (car, highway, bus, tram, metro, train, boat
  or on foot), slowed by traffic. People walk when it is quicker than
  getting the car out. Long commutes put people off a place. See it in the
  inspector, in **View > Data layer > Commute time**, and in the panel
  (average, and how people go).
- **Education, health and age.** The people of each home are children,
  adults and elderly: they grow up, grow old, are born and die.
  - Schools teach the children within their places and their reach, high
    schools and universities the adults, museums anyone; people moving in
    bring some schooling of their own. Educated neighbourhoods draw the
    middle class and the well-off, and the well-off draw the best jobs.
  - Hospitals care for people within their places; dirty air harms them.
    Health lengthens lives and puts more people to work.
  - The panel's *Ages, schooling, health* part shows an age pyramid,
    schooling and health over time, and whether there are places enough at
    school and in hospital. **View > Data layer** has *Schooling* and
    *Health of the people*; the 📈 Graphs have *Classes*, *Caps*,
    *Commute* and *People* presets.

- **From the command line:** `--mechanics all|none|classes,caps,commute,cohorts`
  chooses them for the game, `opencity-cli new` and `opencity-cli simulate`
  (which then prints a line a year on classes, caps, commutes and the
  people). `simulate --place school@30,20` builds with a tool before the
  run, to try a town with and without.

![The City panel with demand by class, the classes and the people](society-panel.png)

## Kinds of business, deals, rewards and upkeep

Seven more mechanics (0.2.91), switched in **⚙ Mechanics** like the
others. A new city plays with all of them but **ageing utilities**, which
is off until you tick it (it asks for upkeep that a new player may not
want). Cities saved before 0.2.91 open with them all off.
See [RULES.md](RULES.md#business-deals-rewards-and-upkeep).

![Kinds of industry and business: farms, dirty industry, manufacturing and high-tech; shops and offices](business-kinds.png)

- **Kinds of industry and business.** Industrial land grows farms (big,
  cheap land, little smoke), dirty industry (working-class jobs and
  smoke), manufacturing and high-tech (clean, and only where people are
  schooled and the air is clear); commercial land grows shops and
  services, and offices for the middle classes and the well-off. Each kind
  has its own demand bar in the City panel, its own taste in places (View
  > Data layer > *Desirability: <kind>*) and its own workers. Build
  schools and keep the air clean, and dirty works turn into manufacturing
  and then into high-tech, a building at a time; the news tells you.
  *Kinds of industry and business* in View > Data layer colours every
  building by its kind. Freight holds back farms, dirty industry and
  manufacturing; business links hold back offices.
- **Deals with the neighbours** (in a region, 🤝 Deals in the City panel):
  sell your spare power, water or rubbish collection to a neighbour, or buy
  theirs, for a fee every month. The window shows what each side has to
  spare and lacks, the crossings that join you (a power line, a **water
  main** run to the edge, a road), and suggests a fair fee. A town nobody
  plays answers at once and now and then offers you what it has to spare.
  A seller that falls short pays a penalty and, after three months short,
  loses the deal; cancelling costs two months of fees. Playing a region
  with others, deals go through the region server.

![Deals with the neighbours](business-deals.png)

- **Rewards and business deals** (🏆 Rewards). The city earns buildings by
  how it does: a founder's statue, a mayor's residence, a courthouse, a
  botanical garden, a university charter, a convention centre (before
  1800: a column, a villa, a triumphal arch, a forum, a cathedral, a guild
  hall). The window shows how far you are and what is missing; the news
  says when one is earned; **Build** places it. Events offer business
  deals: a casino, a military base, a waste importer, a prison, a data
  centre. Sign, place the building, and it pays every month while it
  stands, with its downside next door. Ending it costs a penalty.

![Rewards and deals](business-rewards.png)

- **Jails.** Police stations hold the criminals they catch. When the cells
  fill, the police lose their grip and crime rises: build another
  station, earn the courthouse, or sign for a prison. City panel: *Jails,
  fire and wear*.
- **Fire risk.** Old, big and dirty buildings burn more easily, and fires
  break out where the risk is. View > Data layer > *Fire risk*; fire
  stations cut it.
- **Ageing utilities** (off in a new city: tick it in ⚙ Mechanics).
  Power plants, pumps and works wear and make less. The news warns when one
  is worn to 75% (and again at 50% and 25%), the **News and advice** window
  lists the worn ones with a **Refurbish** button each, and the City panel
  (*Jails, fire and wear*) lists every worn utility with its condition,
  what it still makes, **Show** and **Refurbish**. Their inspector does the
  same; worn water mains leak, and the advice and the City panel renew
  them. View > Data layer > *Wear of utilities* shows them on the map.
- **Historic preservation.** **Mark historic** in a home's, shop's or
  works' inspector: it keeps its look and its class for good (it no longer
  grows) and the land around it is worth more.
- **Follow a resident.** **👤 Follow a resident** in a home's inspector:
  someone who lives there, their class, age, schooling, health and
  commute, where they work, shop or go to school, and their day by the
  clock. Their way is drawn on the map. *Someone else here* picks another.

![Following a resident](business-resident.png)

## Fields and mines (before 1800)

Under the pre-industrial rules the land decides what fields and mines give.

- **Fertile ground** and **Stone and ore** are data layers (View > Data
  layer). Fertile ground is flat land, best along rivers, lakes and the
  sea. Stone and ore lie in high and steep ground.
- **Grain fields, farms and farmsteads** make half as much again on the
  best ground by the water, what the rules write on ordinary plain land,
  and three quarters of it on slopes.
- **Quarries, mines and stone works** make half as much again in the
  hills and three quarters in the plain.
- Zone Fields (low density) by the water and Quarries & mines (medium
  density) on the high ground. Inspect one to see what its land gives it:
  "makes Food 5.2 of 4.0".
- Raising or lowering land changes both layers within a few days.

## Jobs, homes and crime

- **Out of work:** the share of workers with no job to go to, in the City
  panel. Homes whose people find no work empty in time, as before.
- **Crime** (modern rules), a data layer: it rises where the jobless live,
  the more the more of them there are, and everywhere while the family is
  in town.
  - Shops and the better homes do badly where it is above 6: they lose half
    their satisfaction.
  - Land loses value where it is above 4.
  - A police station brings it down along the streets its cars can reach,
    most of all close by. Jobs bring it down for good.
- **Without a home:** people whose home is gone, because it was abandoned,
  burnt, evacuated or pulled down, or shrank to a smaller one.
  - They move into new homes as room appears.
  - About half of those still waiting leave town within three months.
  - They cost approval: up to 20 points.

## Scenarios

**File > New scenario…** starts a game with a map, rules, money and goals.
The 🎯 **Goals** window (in the City panel) shows how each goal is going.
`--scenario ID` starts one from the command line. A **pack** goes further:
it seals a scenario with its skin and rules, as a game of its own
(`--pack ID`; see [PACKS.md](PACKS.md)).

| Scenario | Start | Goals |
|---|---|---|
| Tutorial: your first streets | A lakeside valley, modern rules, $60,000 | Eleven steps in order, each with a hint: a power plant, a street, the three zones, 120 people, water, a fire station, 65% approval, 800 people. No deadlines |
| First town | A lakeside valley, modern rules, $30,000 | 2,000 people within 6 years, research motorways within 8, never in debt |
| Rail baron | A long hilly map, $60,000 | Research railways within 4 years, 3 stations within 8, 4,000 people within 12, never in debt |
| Bologna, 1600 | The centre of Bologna from OpenHistoricalMap in 1600, pre-industrial rules, Renaissance dress | Printing within 15 years, 200 food a day within 5, never in debt |

**How goals work:**
- A goal with a deadline must be reached within its years. Once reached, it
  stays reached.
- An "all game long" goal must hold every month.
- A scenario with `ordered = true` is a list of steps (the tutorial): only
  the next step is measured, every day, and the Goals window spells it out
  with its `hint`.
- You win when every goal is reached and every all-game goal holds. You lose
  when a deadline passes or an all-game goal breaks.

**Writing your own:** a scenario is a TOML file in `assets/scenarios/`,
listed in `index.toml`.

```toml
id = "my-town"
name = "My town"
description = "What the player is asked to do."

[start]                      # a generated map, or geojson = "…" with date = "…"
width = 64
length = 64
seed = 7
relief = "hill"              # plain, hill, mountain
water = "coast"              # dry, lake, coast
rules = "glassbox"           # or pre-industrial; none for classic
skin = "industrial"          # optional
fund = 20000
research_all = false         # demo = true lays out the demo town

[[goal]]
name = "5,000 people"
metric = "population"        # population, fund, debt, approval, jobless (percent), homeless,
                             # complaint:<name> (percent of residents), buildings, research:<id>,
at_least = 5000              # unit:<id>, structure:<kind>, produced:<res>, unmet:<res>
within_years = 10            # or always = true; at_most for upper bounds
```

## Regions

A region is a grid of neighbouring cities, played one at a time, that trade
across their borders.

- **File > New region…** picks a name, the number of cities across and down,
  the map size and the rules, then founds the first town. **File > Open
  region…** opens one; regions live next to your saves in `regions/`.
  `--region FOLDER` opens or creates one from the command line.
- **The 🗺 Region window** shows the grid. Click a town to play it, which
  saves the open one, or found a new one in an empty slot.
- **Border crossings:** neighbours trade through a road, track, metro tunnel or power line
  that reaches their shared edge, on both sides. The window shows each edge:
  ✔ trading, ✖ a crossing is missing, · no neighbour.
- **Building one:** take a road, track or power line to the edge of the map
  and it runs on into the neighbour. The same street, railway or line
  appears on the neighbour's map at the matching place on the shared edge,
  free of charge, and a message says where it leads. In a region you play
  alone it appears when you next open that town (or found it). Online it
  appears in the other player's game at their next monthly update.
- **Border gates** stand where each crossing leaves the map: green when the
  neighbour has the crossing too, amber while it waits for one, grey at
  the edge of the region.
- **Their crossing, your map:** a crossing that arrives from a neighbour never
  replaces what you built on that edge tile; a message says it could not
  cross. Bulldoze one you don't want and it stays gone.
- **On a lone map** (no region), a road built to the edge leads nowhere, and
  a message says so: there is no region server, so no town lies beyond.
- **Monthly trade:** each month the open town buys what it lacks from
  neighbours with a surplus and sells what it has left over: workers
  commuting, shoppers, goods, fuel and power (food before 1800). Imports fill
  unmet needs and cost money; exports earn it. The window lists the deals.
- **Crossings carry the trade:** each crossing joined on both sides is a
  gate, a node of your town's network. Commuters, shoppers and lorries drive
  in from the edge to the nearest places that need them, and out from the
  places with something left over. Power runs in and out along lines and
  streets. Trains bring what they carry to the stations on the crossing's
  line. A crossing your streets, lines or stations don't reach carries
  nothing, and you only pay for what actually came in.
- **Commuting has a limit:** people and lorries go no further from the
  border than they would inside the town (traffic counts too). Transit
  that crosses the border carries them further: a **tram street**, a street
  with **bus stops**, or a **metro tunnel** taken to the edge links the
  places near its stops to the crossing. A metro tunnel at the edge is a
  crossing of its own; the neighbour's end is bored for free. The window shows
  what went through each crossing last tick, against what was agreed.
- **Waiting towns:** neighbours keep the summary they had when you last left
  them, until you play them again.

### Playing a region with others

One player hosts a region server; each player plays one town of it in their
own game.

```sh
# the host (any machine the players can reach)
opencity-cli region-server --dir my-region --listen 0.0.0.0:8077 --name Emilia --across 3 --down 3
```

- **Joining:** each player picks **File > Join region server…** and enters
  the server's address, a name and a free slot. You can also start the game
  with `--join http://host:8077 --player ada --slot 1,0`, or in the browser
  open `play/?join=http://host:8077&player=ada&slot=1,0`. Players on the
  desktop and in the browser share one region.
- **Your town** saves on your own machine. Each month your game fetches the
  other towns' summaries, agrees trade with the neighbours, takes in their
  ideas, and sends your town's summary back.
- **The Region window** shows who plays which town. Online you play only
  the town you claimed.
- **Mechanics:** each town plays with its own (classes, caps, commutes, the
  people). Commuters and shoppers cross borders without a class; their
  trade is shared among a town's classes in proportion. Connections to a
  neighbour lift the neighbour-connection cap.
- **No security:** the server keeps `region.json` and the players' tokens in
  its folder. It has no passwords or encryption, so play with people you trust,
  on a network you trust.

### Shared culture

Pooled resources marked `shared` spread across the region. **Ideas** do in
both rule sets: every month each town takes in a tenth of the ideas the other
towns of the region make, so a town of thinkers helps its neighbours'
research. This happens in regions played alone and online.

### Region-wide research

Some projects are too big for one town and are marked **region-wide** in the
Research window. **Nuclear fusion** is the one in the modern tree.

- Every town of the region can pay into the project. What the other towns
  have paid counts, and the window shows their share.
- Once one town finishes it, every town of the region has it: the others
  get the news the next time they are played, or within a month online.
- Towns learn of each other's payments when a town is saved (a region
  played alone) or once a month (online).
- A town on its own pays the lot.

## A city for OpenTactics

In [OpenTactics](https://ingmmo.com/opentactics/), with the *Linked
holdings* option, a commander can hand a city they own to a friend to run
here. How well the friend does sets what the city pays in the war.

- **The link** (`https://ingmmo.com/citysim/play/#holding=…`) founds a new
  city named after the OpenTactics one, on land shaped by the tiles around
  it: sea next to it floods that edge of the map, mountains raise it,
  forest plants trees there. The middle of the map is as generated. The
  city runs on the modern GlassBox rules (`?game-rules=…` before the `#`
  picks others).
- **Its own save:** the city is kept under the game and the tile
  (`holding-<game>-<x>-<y>.ocsave.json`, next to the usual save or in the
  browser's storage) and saved when time runs out, at each report and on
  quitting. Opening a newer link for the same tile carries on from it.
  Other cities, regions and scenarios are not open meanwhile: open citysim
  without the link for those.
- **The pace:** each OpenTactics day allows 3 months of city time (the link
  can say otherwise), counted from the founding. Day 7 allows 21 months. Then
  time stands still and the game says *Waiting for day 8 in OpenTactics*;
  you can still build, plan and report, and the next day's link lets time
  run again.
- **The OpenTactics window** (the *OpenTactics* button in the menu bar)
  shows the months left, the population, the taxes and what the city would
  pay. **Report to OpenTactics** makes a link back to OpenTactics
  (`…/opentactics/#report=…`), copies it and shows it with a button that
  opens it. Open it where the OpenTactics game is loaded, or send it to the
  commander.
- **What it pays:** 50% of the city's usual income, plus 100% for every $400
  of taxes a month (last month's tax lines; under the classic rules, the
  month's share of the yearly taxes), rounded down: an empty town reports
  50%, one making $400 a month 150%. OpenTactics keeps it within its own
  limits. The report also carries the name, the population and the taxes.
- **From the command line:** `--holding LINK` takes the whole link, the part
  from `#holding=`, or a file holding either (or the link's JSON).
- It is an honour system, like fog of war online: nothing checks the links.

## Power plants

Under GlassBox rules a plant's power goes to whatever its network reaches.

| Plant | Size | Cost | Power | Staff | Upkeep per tick | Notes | Research needed |
|---|---|---|---|---|---|---|---|
| Coal plant | 5 × 3 | $2,000 | 400 | 10 | 0.4 | pollutes around it | none |
| Solar farm | 4 × 4 | $1,800 | 120 on average | 1 | 0.1 | clean; by day only; little power for the land it takes | Photovoltaics |
| Wind turbine | 1 × 1 | $600 | 25 on average | none | 0.04 | clean; comes and goes with the weather; a hum for the neighbours | Wind power |
| Nuclear plant | 6 × 6 | $5,000 | 1,200 | 25 | 1.6 | clean | Nuclear fission |
| Fusion plant | 7 × 6 | $40,000 | 6,000 | 40 | 5 | clean; enough to sell to the neighbours | Nuclear fusion (region-wide) |

Nuclear fusion costs 120,000 research points, fifteen times nuclear fission:
about four years of one university's work. It needs Nuclear fission and
Computing first. The solar farm, the wind turbine and the fusion plant need
GlassBox rules and are not built before 1800.

### Sun and wind

Solar farms and wind turbines make what the sky gives. The clock in the top
bar shows the hour, the season and the weather; hover it for the sun and the
wind right now, as a share of an average day. A plant's inspector shows what
it makes at the moment next to its rated power.

- **Sun.** Nothing at night, the rated power on average over a spring day
  of ordinary weather, and three to four times that at noon. Summer days
  are longer (a quarter more over the day), winter days shorter (a quarter
  less). A clear sky gives 130%, clouds 80%, rain and snow 50%, a storm
  30%. With *Day and night*
  switched off in the View menu there is no hour: the farms then make the
  day's average at all times.
- **Wind.** Half as much again in rain, nearly twice in a storm, less in
  fine weather; more in winter and autumn than in summer. It also comes in
  gusts, a quarter up and down, over some hundred ticks.

The clock turns once a month, so a night lasts about ten days of the
calendar. A town on sun alone goes dark for that long: keep a plant that
runs at any hour on the same grid, or enough turbines for the night. What a
farm makes at noon beyond what the town uses is lost, or sold to the
neighbours through a power line across the border.

## Research

Under GlassBox rules, ideas and research unlock buildings and tools:

1. People meeting in cafés, shops and malls (taverns, inns and market squares before 1800) have **ideas**, which go into a city-wide pool.
2. Schools (academies) turn ideas into **research points**. Higher schools do it faster and get more out of each idea:

   | Building | Research per tick | Ideas used | Staff | Unlocked by |
   |---|---|---|---|---|
   | School | 2 | 1 | 6 | from the start |
   | High school | 7 | 3 | 14 | Secondary education |
   | University | 24 | 8 | 40 | Higher education (after Secondary education) |

   The university is a campus of 7 × 5 tiles (5 × 4 before 0.2.58: those already built keep their size and work the same). Museums, the opera house and the mall add ideas for the schools to work on.

   A university needs a town with cafés and restaurants enough to feed it ideas; short of them it works at part speed. Before 1800 the **Studium** (after *Studium generale*) makes 6 points to the academy's 1.5.
3. In the **🔬 Research** window, pick a project. It draws on the pools each tick until it is paid for.

The window groups projects by branch and sorts them by tier, and shows for each one:
- ✔ done, ▶ in progress, ○ available, 🔒 waiting for another project, ✖ ruled out;
- its cost, what it unlocks and its production bonuses.

Some projects are **rivals**: finishing one rules out the others for good.
- Modern: a **service economy** or **industrial policy**.
- Before 1800: a **free market** (market squares) or a **guild charter** (craft halls).

Without the window (classic interface, Android), the city researches projects in order by itself. Demo towns start with everything researched.

### Obsolete buildings

Some projects retire a kind of building; the Research window says *makes obsolete* on them.

| Project | Makes obsolete | What is left |
|---|---|---|
| Nuclear fusion | Coal power plant | Old power station: a landmark that raises land value, gives ideas and takes visitors. $1,500 of scrap when pulled down. |
| Circular economy (after Computing) | Landfill | Capped landfill: a grassed hill that no longer smells. Nothing when pulled down, but the land is free again. |

- **From the day the project is done** no more of that building can be built: its tool is greyed out, *Obsolete since …*.
- **For a year** the ones standing keep working. Inspecting one shows the months left. Build what replaces it in that time: other power plants, or recycling centres and incinerators.
- **Then they close** and stand as **relics**. A relic needs no staff and makes no power or smoke. Inspect it to pull it down, or keep it for what it gives.
- A city that researches by itself (classic interface, Android), a demo town, and the other towns of a region that got fusion from a neighbour keep their buildings running.

## Taxes and policies

The **📜 Policies** window sets:
- **Tax rates.** Each tax has a default rate and a range.
  - Above the default, the zones paying it bring in more, but they want to grow less and their buildings are less satisfied.
  - Below the default, they grow faster for less income.
  - The window shows the effect on income, demand and satisfaction.
- **A stance for each policy.** Every policy has a default stance and alternatives with trade-offs: production bonuses, more or less demand, happier or unhappier people, and a running cost or income.
  - Some stances wait for research. Atomic age needs fission, Festivals the free market, Long hours the guild charter.
  - **Vehicles** (after the research project *Electric vehicles*) sets what the town's cars run on. One car in four is electric to begin with. *Electric car grants* makes it six in ten, with 30% less fine dust and 15% less noise from all traffic, for $0.8 a tick. *Combustion ban* makes every car electric: 80% less dust and 40% less noise from traffic, no fuel burnt, more power drawn at home (0.3 per car trip), and people two points less happy. Watch the *Air quality* and *Noise* data layers, and the grid: a town that bans engines needs the power plants for it.
  - **Policing:** *Community policing* makes each police station bring crime down 40% more ($0.6 a tick). *Night curfew* doubles it for $0.3, with 10% fewer shoppers and people three points less happy.
  - **Industry and air:** the *Clean air act* cuts smoke from works and plants by 35% and their dirty water by 20%, for 5% fewer goods and $0.7 a tick. A *Free enterprise zone* does the opposite: more industry wanted, 10% more goods, 35% more smoke.
  - **Road pricing** (*Congestion charge* after *Public transport*): the charge earns $0.8 a tick and cuts fumes and noise from traffic by a fifth, with 5% fewer shoppers and people two points less happy. *Free parking* costs $0.5, brings 8% more shoppers and 15% more fumes and noise.
  - **Rubbish:** *Recycling* leaves 30% less to collect for $0.5 a tick. *Pay per bag* halves it and earns $0.3, and people are two points less happy.
  - **Public health:** *Vaccination campaigns* halve the odds of an epidemic for $0.6 a tick. A *Smoking ban* makes fires a fifth less likely and epidemics a little, with 3% fewer shoppers and people one point less happy.

| Rules | Taxes | Policies |
|---|---|---|
| Modern | Property, sales, business (9 %) | Transport, Energy, Education, Growth, Vehicles, Tourism, Policing, Industry and air, Road pricing, Rubbish, Public health |
| Pre-industrial | Hearth tax, market tolls, guild dues | Labour, Provision, Gates |

## Seeing the city

- **View > Data layer:** pollution, land value, air quality, noise, water, crime, and fire, police, health and education coverage, drawn over the map; with the society mechanics, desirability per class, commute time, schooling and health too.
- **🔀 Network (V):** arcs from each sender to each receiver, coloured by resource. You can:
  - filter by resource and hide small flows;
  - list the busiest links and the biggest shortages;
  - click a building to see only its flows.
- **📡 Sensors:** inspect any tile (`/`) and leave a sensor there. At a crossing it counts the traffic driving past, by what it carries; on a building, what arrives and leaves; anywhere, pollution, noise and the other maps. Read it in the inspector, plot it in the graphs, or save it as a CSV file. **View > Sensors** lists them.
- **Rush hours:** with **View > Day and night** on, traffic follows the clock. People leave home around 8 and come back around 18, shoppers go out late in the morning and after work, deliveries run by day, and the streets are empty at night. Hospitals, police and fire stations, and one shop or factory in twenty, work round the clock in three shifts.
- **📈 Graphs (G):** every series the engine samples (demand, flows, satisfaction, layers, metrics, funds, growth). Zoom, smooth, normalise, compare and export CSV.
- **Vehicles:** cars, taxis and trucks in modern towns (Kenney car kit); people, handcarts and horse carts before 1800. What travels where follows the rules: no cars in the Middle Ages, no carts on the highway.
- **View > Skin:** re-dresses the city for an era or a world (see [SKINS.md](SKINS.md)).
- **View > Streets:** how much detail the streets are drawn with. *Detailed* has kerbs, footways, road markings, zebra crossings, traffic lights at busy junctions, street lamps (lit at night) and trees along tram streets; *Simple* leaves out the lamps, lights and trees and uses smaller textures, for slow computers and phones; *Classic* brings back OpenCity's own road pieces. The choice is remembered. Streets follow the skin's era: Roman basalt, medieval cobbles, Renaissance and industrial setts, modern asphalt (see [SKINS.md](SKINS.md#streets)).

## Day and night, seasons and weather

- **Day and night:** the light turns once a game month, through dawn, noon,
  a warm dusk and a blue night. (A game day passes in under two seconds, so a
  daily cycle would only flicker.) The top bar shows the hour, the season and
  the weather.
- **Seasons:** the ground greens in spring, turns gold in autumn and goes
  white in winter.
- **Weather:** it changes weekly with the season's odds: clear, cloudy, rain
  and storms, and snow in winter. Rain and snow fall around you.
- **Effects on disasters:** storms make fires likelier, as does dry summer.
  Rain and snow damp them down. Rain and storms swell floods, and so does
  spring. Sickness spreads more in winter.
- **Switching it off:** **View > Day and night, weather** turns the light,
  ground colours and falling rain and snow off. The weather's effect on
  disasters stays.

## Budget

The **💰 Budget** window, in the City panel, shows where the money goes.

- **Last month and this month so far, by line:**
  - taxes, per tax;
  - upkeep, per kind of service;
  - policies, trade sales and purchases;
  - loans, and the family (if called);
  - under classic rules, maintenance and the yearly taxes.
- **Service funding:** a slider per kind of service from 0 to 150%. It
  scales both what the service costs and how strongly it covers the city,
  so half-funded fire stations cost half and protect less.
- **Loans:** borrow $10,000, $50,000 or $200,000 at 6% a year, repaid monthly
  over five years, with three loans at most.

The MCP server has a `budget` tool with the same lines, funding and loans.

## Approval and elections

The menu bar shows your **approval**: the share of the city behind its
mayor. Hover it to see what makes it up, in points out of 100.

- **Needs met:** how well homes, shops and works get what they need (power,
  water, jobs, customers, services…). Homes count double, bigger buildings
  more. High taxes, unpopular policies and unpaid clerks lower it, as does
  land unfit to live on. Under classic rules it is the share of zones with
  power instead.
- **Complaints:** what residents live with at home. Each costs its points
  times the share of residents living with it:
  - crime (20), radiation (20);
  - smoke from works and plants (12), dirty air from traffic (10), dirty
    ground water (10), noise (8);
  - no fire station, police or hospital within reach (6 each), no school (5).
- **Debt:** 10 points off while the city's money is below zero.
- **Offices:** a working mayor's office and neighbourhood offices add points (see Government under Building).
- **People leaving:** up to 40 points off when the city has lost more than
  one in twenty of the people it had at its best in the last three years.
- **Disasters:** up to 8 points off per disaster, by what it hit, and 25 for
  a nuclear accident. It fades over about a year.
- **The family:** up to 30 points off while Cousin Vinnie's family is in
  town.
- **People without a home:** up to 20 points off.

Each month the rating moves a fifth of the way to that sum, so trouble takes
a few months to show and a few months to be forgiven.

- **The vote:** in a city that has had 500 people or more, approval under
  **30%** counts against you. The council warns you the first month, and
  again as the vote comes near. After **12 months in a row** it holds a vote
  of no confidence and you are out. A month back above 30% takes two months
  off the count.
- **Voted out:** the city stands still and nothing can be built. You choose:
  - **Run for office again:** a new term from 50% approval, with the same
    problems still to fix;
  - **Stay on as mayor for life:** no more votes in this city;
  - **Start a new city.**
- **Before 1800** a town is slower to turn on whoever runs it: two years
  under 25%, in a town of 200 people or more.
- **Without elections:** untick **View > Elections** to play with no votes
  at all. The rating is still shown.
- **Scenarios** can set goals on it with the `approval` metric (in percent).
- **Graphs:** `City/Approval %` under GlassBox rules.

The MCP server has a `mayor` tool with the rating, its parts and the vote.
The command line's `simulate` runs without votes unless given `--elections`.

## Terms of office and promises

An opt-in mode: tick **View > Terms of office and promises**. Without it
nothing here applies.

- **An election every four years**, on the first day of the year. The first
  is four years after you switch the mode on.
- **Your share of the vote** is your approval in percent,
  - plus 6 for each campaign promise kept on election day,
  - less 10 for each promise broken,
  - less 3 for each term already served, up to three.
- **Half the vote wins** four more years. With less you are out, with the
  same choices as after a vote of no confidence; running again starts a new
  term.
- **Promises:** in the first year of a term you can make up to two, picked
  from what the city offers: more people, a complaint halved, fewer than 5%
  out of work, money in the treasury, or getting out of debt. A promise
  cannot be taken back, and it is judged as the city stands on election day.
- **The Election button** in the City panel shows the date, how the vote
  would go today and how each promise stands.
- The vote of no confidence still applies between elections.

The MCP server's `mayor` tool takes `terms` and `promise`.

## Drawing the routes yourself

Left alone, the city runs buses, trams and metro trains between all the
stops by itself, for free. **View > Draw bus, tram and metro routes
yourself** hands them to you (GlassBox rules; off unless you tick it). From
then on:

- **People ride only where a route goes.** Two stops with no route between
  them are not linked, however near. A stop can be on several routes of its
  kind; people change there and wait a second time.
- **Each route has its vehicles**, 0 to 20. More vehicles are a shorter
  wait; a long route needs more of them for the same wait. Each costs money
  every month ($15 a bus, $25 a tram, $50 a metro train; the *Transit
  vehicles* line of the budget).
- **Vehicles hold so many riders.** At each stop a bus takes 6 riders a
  tick, a tram 15, a metro train 40; a route's room at a stop is that times
  its vehicles, and a stop on several routes has the room of them all. When
  a stop is **full**, the people left over go by road if a road takes them
  there, or do not go: jobs stay empty and shops lose customers.
- **Nothing stops on the day you tick the box:** the city's own routes are
  written down first, one for each street network, tram line and tunnel with
  two stops or more, with about the wait they had. Change them from there.

The **Routes** window (the Routes button on the right) lists them:

![The Routes window](routes.png)

- **+ Bus route**, **+ Tram route**, **+ Metro route** start a route. Then
  click its stops on the map in the order they are served; the stop under
  the mouse lights up white. Click *Adding stops* again when done. A stop
  must be joined to the one before it by a street (buses), a tram street or
  a tunnel.
- Pick a route in the list to change it: its name, its vehicles (− and +),
  **Circular** (round and round instead of there and back, with three stops
  or more), and its stops (**x** takes one off, **Show** goes there).
- The list shows each route's **wait** (the time to board, in street tiles:
  routes that run themselves take 3) and its **riders** (people getting on
  or off at its stops each tick), and how **full** its busiest stop is, in
  orange when a stop is full. A route with few riders and many vehicles is
  money to save; a full one, or a busy one with a long wait, wants more.
- **Graphs > Transit riders** draws each route's riders over time (all
  lines together while the city runs them).
- **Fill the gaps** adds a route wherever stops have none.
- While the window is open the routes are drawn on the map in their
  colours, along the streets they take, with a post on each stop of the
  picked route.
- A stop that is pulled down leaves its routes at the end of the month.
  Stops in orange in the list are gone or not joined to the next one.

Unticking the box gives the routes back to the city; yours are kept for
later. Region borders are not part of this: lines that cross a border carry
commuters as before.

## Neighbourhoods

![The Neighbourhoods window, with three neighbourhoods shown on the map](neighbourhoods.png)

Under GlassBox rules, the land around each **neighbourhood office** is a
neighbourhood: every tile within 8 tiles of it, counted along the grid. A
tile between two offices belongs to the nearer one. **Neighbourhoods** in
the city panel opens the window, and while it is open the map shows them,
each in its colour.

- **Figures:** residents, jobs, how content its homes, shops and works are, and the averages over its tiles of land value and of everything residents can complain of (crime, smoke, noise, cover by fire, police, health and schools).
- **Name:** each gets one by itself (Old Town, Riverside…). Type another in the window.
- **Policy:** one for each neighbourhood, or none. It holds there only.

  | Policy | A month | What it does |
  |---|---|---|
  | Business improvement district | free | 15% more taxes from the neighbourhood; people a little less content |
  | Low local rates | free | a fifth off its taxes; people more content |
  | Neighbourhood watch | $80 | less crime around the office, and some police cover |
  | Clean and green streets | $120 | land worth more, air a little better |
  | Low-traffic neighbourhood | $60 | less noise and cleaner air; 5% less taxes |

  What a policy leaves on the map comes from the office, so it is strongest next to it and goes by how well the office is staffed.
- Inspecting a building names its neighbourhood. When an office is pulled down, its neighbourhood, name and policy go with it.
- Before 1800 the wards around **ward houses** work the same way, with market dues, remitted dues, a night watch and street sweepers.
- After *The government has fallen*, citizens' committees make the neighbourhoods.

## Events and decisions

Under GlassBox rules, now and then something happens that asks for a
decision: the city's staff want a raise, residents want a festival, a
developer makes an offer for a park, the paper has a story.

- **The question** opens in a window by itself. Each choice says what it does: money at once, money month by month, points of approval. Some are gambles and say their odds.
- **No answer:** the window can be closed; **Decide** in the city panel opens it again. After three months the last choice is taken.
- **Sums follow the size of the city.** They are set for a thousand residents; a town under 500 counts as 500.
- **Approval** from a decision shows under *Recent decisions* and fades by a tenth a month. It never weighs more than 20 points either way.
- **How often:** after four quiet months, one month in four. Some events need something standing: a factory, a park, a stadium, an old power station.
- **Disasters > Events come up by themselves** turns them off. **Disasters > Make happen** sets one off now.
- Under the classic interface and on Android, where there is no window to answer in, events do not come up.

### Events from outside

Some events never come up by themselves: something outside the city sets
them off. A game that this city is one part of can start it with
`--event ID`, and so can the MCP server and `opencity-cli simulate --event ID`.

The one that ships: **The government has fallen** (`government_falls`;
before 1800 **The crown has fallen**, `realm_falls`). The country's
government is gone, the city is not.

- The mayor's office, the city hall and the neighbourhood offices close at once and stand as relics (to keep, or to pull down for their salvage).
- The same three tools now build what a city on its own runs itself with: a **Council chair's office**, a **Provisional council** and **Citizens' committees** (before 1800: Consul's house, Commune hall, Parish councils).
- Approval drops 6 points, and running the city costs more until the new council stands.

## News and advice

The **📰 News** button in the City panel opens the news window; the number on
it is how many things need you.

- **What needs you now**, most pressing first:
  - a coming vote, debt, the family;
  - resources running short (power, water, goods…);
  - people out of work or without a home;
  - complaints shared by more than one resident in seven, each with a
    **Show** button that takes you to the home that has it worst, and a
    line on what helps;
  - a plant that can fail running on a cut budget;
  - a zone in high demand.
- **News:** the last 80 things the game told you, with their dates, newest
  first: disasters, discoveries, the council's warnings, the family's
  visits. It is saved with the city.

The MCP server has a `news` tool with the same lists.

## Cheats

**Ctrl+Shift+C** opens the cheat box, as in SimCity 3000.

- **`CallCousinVinnie`** wires **$1,000,000** to the city. But Cousin Vinnie
  has family, and they move in:
  - **Protection money:** every month they collect up to $20,000, scaled by
    their hold on the city.
  - **Crime:** crime rises and police coverage falls everywhere while they
    are in town.
  - **Arson:** now and then a block burns ("Somebody didn't pay").
  - **Driving them out:** each police station loosens their hold month by
    month, and with enough stations the family packs up and leaves. Calling
    Vinnie again tightens their grip.

- **`Landslide`** puts approval at 100% and, if you were voted out, puts
  you back in office. Nobody remembers voting.

The MCP server has a `cheat` tool too.

## Saving and sharing

- **Saving:** **File > Save** writes a `.ocsave.json`. Saves keep the rules, research, tax rates, stances, building facings and vehicles.
- **Exporting:** **File > Export GeoJSON…** writes the city back in the coordinates it was imported from.
- **Open data:** **File > Export open data…** writes the city as a real one publishes itself: buildings, streets, zones, trips and transit timetables (GeoJSON, CSV, GTFS) in one zip, ready for [city2graph](https://city2graph.net). See [DATA.md](DATA.md).
- **Headless:** `opencity-cli` creates, simulates, renders, imports and exports cities without a window. `opencity-cli simulate --metrics out.csv` exports every series.
