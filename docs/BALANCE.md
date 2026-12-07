# Balance of the 0.2.91 mechanics

The numbers behind the [tuning](RULES.md#tuning-0291) of the shipped modern
rules: what the balance runs gave before the pass (0.2.91 as first
written, where a new city played with every mechanic, ageing included) and
after it (a new city plays with all but ageing).

## How the runs are made

`balance_report_0291` in `crates/opencity-core/tests/mechanics.rs` (ignored:
`BALANCE_YEARS=12 cargo test --release -p opencity-core --test mechanics
balance_report_0291 -- --ignored --nocapture`; `BALANCE_RUNS=city-all,…`
picks runs, `BALANCE_SAVE=dir` keeps the cities). Each run plays a town day
by day: earned rewards are built, a casino is signed in the third year,
worn utilities are refurbished when the advice says so, one home in twenty
is marked historic, elections are off (the report follows approval).

| Town | What it is |
|---|---|
| small | the planned town of the first report: works, shops, homes down to a lake, one coal plant (about 800 people) |
| strip | the same town four times as long on its one strip of works and its one coal plant: the "big town" of the first report |
| city | a city laid out for its size (72 × 103 tiles): plants and utilities in the north, two districts each with two bands of works, a nuclear plant and a band of shops and offices, then homes with shops every third band; avenues every 11 tiles, a police station, a fire station or a park at the end of every block, schools, hospitals, two high schools, a city hall, a museum, bus stops, two stations, roads off the map both ways; in the fourth year the player zones a tech park among the homes |
| short | the city with one band of works where it needs four (the land for the rest empty); *short-fixed* zones it in the fourth year |
| bare | the city without its parks, museums and stations, built in the fourth year |
| big-fixed | the strip town given two more power plants in the fourth year |

Mechanics: *off* none, *society* the four of 0.2.90, *all* a new city's
(before the pass: every mechanic; after: all but ageing), *ageing* every
mechanic.

## 1. Big cities

The first report's "big town" (*strip*) is four times the homes of the
small town on its one strip of works, with its one coal plant: it has
less than half the power it needs (400 made, 470-530 more wanted), and
police, fire and hospitals for its first rows only. It collapses
with or without the mechanics; the mechanics make it worse. A city laid
out for its size (*city*) does not collapse.

| Run | Mechanics | Year | People | Approval | Residents by class (low/middle/well-off) | Notes |
|---|---|---|---|---|---|---|
| strip, before | society | 8 | 990 | 26% | 1283/176/96 | power short by half |
| strip, before | all | 8 | 1,031 | 20% | 1265/636/115 | |
| strip, after | society | 8 | 995 | 30% | 1256/196/157 | |
| strip, after | all | 8 / 12 | 1,025 / 1,013 | 2% / 9% | 1132/1124/80 | the layout's fault: see *big-fixed* |
| strip + 2 plants in year 4, after | all | 4 / 8 / 12 | 1,245 / 1,432 / 1,424 | 33% / 28% / 25% | 1822/588/307 | recovers from 18% (years 1-3); jobs and coverage still short |
| city, before | off | 8 | 6,538 | 83% | - | |
| city, before | society | 8 | 5,759 | 90% | 4671/1266/0 | |
| city, before | all (with ageing) | 4 / 8 | 6,290 / 5,736 | 78% / 56% | 6323/752/1070 | a nuclear meltdown in year 7 |
| city, after | off | 8 / 12 | 6,538 / 6,606 | 83% / 83% | - | |
| city, after | society | 8 / 12 | 5,233 / 5,911 | 89% / 86% | 4460/1704/315 | |
| city, after | all (no ageing) | 4 / 8 / 12 | 5,501 / 6,048 / 5,369 | 78% / 83% / 60% | 4591/1958/658 | a nuclear meltdown in year 11 (not rebuilt) |
| city, after | all + ageing | 4 / 8 / 12 | 5,663 / 5,700 / 5,816 | 84% / 87% / 87% | 4515/1878/403 | |
| short (1 band of works of 4), before | all | 8 | 4,297 | 77% | 2666/2556/942 | |
| short, after | all | 4 / 8 / 12 | 4,051 / 3,917 / 3,932 | 84% / 78% / 86% | 2525/1272/1397 | held at 4,000: 36-41% out of work in the first years, goods short until the works fill |
| short, works zoned in year 4, after | all | 4 / 8 / 12 | 5,105 / 5,928 / 5,777 | 78% / 77% / 74% | 4128/2592/800 | recovers to the full city's size |

Kinds of works in the city after 8 years (all, after): farms 9, dirty
industry 42, manufacturing 240, high-tech 34; shops 449, offices 56. Goods
are never short in the city (unmet 0-8 a tick against 600-700 delivered).
With wealth classes the city has more people out of work (20-30% against
13% with the mechanics off): the working class finds fewer jobs of its own
when works move up to the middle class (see *Still uncertain*).

The small planned town, for comparison (8 years):

| Run | Before | After |
|---|---|---|
| off | 756 people, 44% | 756, 44% |
| society | 820, 54% | 816, 57% |
| all | 871, 37% (with ageing) | 823, 44% (no ageing) |
| all + ageing | (as *all*) | 798, 39% |

## 2. High-tech

| Run | Year | Adults' schooling | High-tech buildings | Share of industrial jobs |
|---|---|---|---|---|
| city, before (all) | 4 / 8 | 51 / 58 | 26 / 10 | 5% / 2% |
| short-fixed, before | 8 | 58 | 13 | 4% |
| city, after (all) | 1 / 2 / 3 | 44 / 55 / 62 | 0 / 1 / 1 | 0% |
| city, after: the tech park is zoned | 4 / 8 / 12 | 67 / 73 / 75 | 51 / 34 / 19 | 11% / 8% / 5% |
| city + ageing, after | 4 / 8 / 12 | 68 / 75 / 77 | 56 / 22 / 24 | 12% / 5% / 6% |
| short-fixed, after | 4 / 8 / 12 | 54 / 72 / 75 | 49 / 50 / 49 | 16% / 15% / 15% |
| bare-lifted, after | 4 / 8 / 12 | 57 / 72 / 75 | 43 / 42 / 39 | 18% / 12% / 11% |

The university (earned at 4,000 people) by the lake takes the grown-ups'
schooling from 44 to 55 in a year and past 70 in five. High-tech settles
on clean industrial land among the homes (the tech park); in the dirty
districts the smoke (pollution 80-250 against its 18) keeps it out, and
manufacturing stays: a share, not a takeover. Where the city's works
crowd its staff out of their commute, high-tech gives some ground back to
manufacturing in later years (city-all 51 → 19).

## 3. Ageing utilities

Off in a new city. On, a utility wears 2.5-4% a year: a coal plant is at
75% after six years and makes 10% less. The news says so at 75% (then 50%
and 25%), and the advice offers **Refurbish** (a coal plant: $200 at 75%).
In the runs the player follows the advice: the worst utility stays between
75% and 80%, the mains are renewed at 75%.

| Town, 8 years | Without ageing | With ageing |
|---|---|---|
| small (already short of power) | 823 people, 44% | 798, 39% |
| city | 6,048, 83% | 5,700, 87% |
| demo saves (no refurbishing) | 903, 67% | 846, 59% |

## 4. Demand caps

Where each cap binds in the runs (after), in what it counts:

| Cap | Holds | Binds at | Lifted by | Seen |
|---|---|---|---|---|
| Parks and recreation | homes | 2,000 residents (≈ 2,100 people) | +300 a park, stadium 3,000 … | *bare*: held at 2,100-2,700 people for three years, 5,500 two years after its parks were built |
| Neighbour connections | all zones | 2,000 + 1,500 a road or railway off the map | connections | *city* (3 connections, 6,500): binds at 5,900-6,000 people |
| Freight | farms, dirty and manufacturing jobs | 1,000 jobs | +600 a station, +3,000 a seaport, +800 an airport, +400 a harbour (times their satisfaction) | *city* with two stations: 1,250-1,750 jobs |
| Business links | office jobs (all commerce without kinds) | 300 office jobs (1,000 commercial jobs) | +400 a station, +150 a museum, +2,500 an airport … | *strip*: 280-300; *short*: 1,000-1,200 |
| Culture | the well-off | 400 well-off residents | +300 a museum, +400 the university … | *short*, *bare*: 800-1,400 |

Without the buildings that lift them they hold a zone at those sizes; the
news names the cap and what lifts it, and the *bare* run shows them lift.

## 5. The demo saves

demo65-68 (one town in four saves), 8 years with events, the CLI's
`simulate` (no refurbishing, elections on):

| | People | Approval | Power (balance / made) | Voted out |
|---|---|---|---|---|
| mechanics off | 827 | 68% | -13 / 399 | no |
| before: all (ageing on) | 793 | 50% | -56 / 348 | no |
| after: default (all but ageing) | 903 | 67% | -18 / 399 | no |
| after: all (ageing on) | 846 | 59% | -77 / 348 | no |

## Old saves stay as they were

With the mechanics off, the HEAD binary before the pass and the binary
after it write byte-identical saves (md5) for every demo:

| Save | 2 years as saved | 8 years, `--mechanics none --events` |
|---|---|---|
| demo65 | 80ea3eb2f17e | 9f3145b6b112 |
| demo66 | 9fe228f36a52 | 35816e9f66fa |
| demo67 | 569fadeab727 | 362055b9b58b |
| demo68 | 6c2ebee9d776 | c1d4fa27190e |

The tests `new_mechanics_off_run_exactly_as_before` and
`old_saves_load_with_the_new_mechanics_off` check the same.

## Still uncertain

- **Jobs by class.** With wealth classes the working class finds fewer
  jobs than people (20-30% out of work in the city, against 13% with the
  mechanics off), as works move up to the middle class. Moving jobs
  down to the class out of work (tried) emptied the middle class; it is
  left as it is.
- **Disasters.** A nuclear meltdown (a disaster, not a mechanic) cut the
  city's power by a third in year 11 of one run and in year 7 of another;
  the runs do not rebuild it.
- **The long strip town** stays poor (25-33% with two more plants): it
  also lacks jobs and coverage. It is a layout to fix, not a balance.
