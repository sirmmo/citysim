# Origins and credits

**citysim** is a Rust rewrite of **OpenCity**, a free 3D city simulation
written in C++/SDL/OpenGL by Duong Khang NGUYEN ("neoneurone"), Frédéric
RODRIGO and contributors between 2003 and 2015.

* Original project: <https://sourceforge.net/projects/opencity/> (former home: http://www.opencity.info)
* Source this port starts from: `svn export https://svn.code.sf.net/p/opencity/code/trunk`,
  revision 480 (last changed 2015-08-02), version 0.0.7dev.

## What comes from OpenCity

* **Game design and rules.** Residential, commercial and industrial growth
  conditions and their ranges, power propagation, traffic load, costs, taxes,
  calendar and the map generator are ported from the C++ sources. See
  [docs/PORTING.md](docs/PORTING.md) for the file-by-file mapping and the few
  deliberate behaviour changes.
* **All artwork and sounds.** Everything under `assets/` (AC3D models,
  textures, GUI images, heightmaps, sound effects) is OpenCity's, unchanged.
  Most models and textures are by Frédéric RODRIGO.
* **Save files.** Legacy OpenCity save files can still be imported.

The original authors and contributors are listed in [AUTHORS](AUTHORS) and
[docs/OPENCITY-COPYRIGHT.txt](docs/OPENCITY-COPYRIGHT.txt).

## What is new

The Rust code base: crate layout, deterministic single-threaded simulation,
the data-driven GlassBox rules engine,
macroquad renderer, TOML settings, headless CLI, GeoJSON import/export
(OpenFantasyMap, OpenHistoryMap / OpenHistoricalMap) and the Docker-based
build.

## Third-party art (optional)

The optional **antiquity** skins use art from [0 A.D.](https://play0ad.com) by
Wildfire Games (CC BY-SA 3.0), converted from the official 0 A.D. repository
by `opencity-cli bake-0ad`. That art is not part of this repository. The bake writes its own `ATTRIBUTION.txt`
next to the converted files, and they keep the CC BY-SA 3.0 licence.

## Kenney kits (CC0)

`assets/models/kenney/` holds models from the Car Kit, Train Kit,
Watercraft Pack, City Kits (Suburban, Commercial, Industrial, Roads),
Factory Kit, Nature Kit, Fantasy Town Kit and Survival Kit by [Kenney](https://www.kenney.nl), released
under CC0 (public domain). Each folder keeps the kit's `License.txt`.

The street furniture (lamps, traffic lights, the trees along tram streets,
lanterns) is from the City Kit Roads, Nature Kit and Fantasy Town Kit. The
street surfaces themselves (asphalt and markings, kerbs and footways, Roman
basalt and *crepidines*, cobbles, setts, earth, ballast) are painted by
citysim's own code (`crates/opencity/src/roadart.rs`) and are part of this
GPL work; no image or model from another game is used for them.

`assets/models/quaternius/town/` holds the town buildings of the Ultimate
Textured Building Pack by [Quaternius](https://quaternius.com), released
under CC0 (public domain), trimmed by `scripts/import-quaternius.py`; the
folder keeps the pack's `License.txt`.

`assets/models/quaternius/medieval/` holds houses, shops, services, halls,
churches and towers put together by `scripts/build-medieval.py` from the
pieces of the Medieval Village MegaKit (Standard) by
[Quaternius](https://quaternius.com), with statues, columns and ruins from
his Ultimate Modular Ruins Pack, both released under CC0 (public domain);
the folder keeps the kit's `License.txt` and the ruins pack's
`License-Ruins.txt`.

Also by Kenney, under CC0: the interface sounds in `assets/sound/ui/`
(Interface Sounds), the sky panorama and smoke puffs in
`assets/graphism/texture/` (`sky_day.png` from Skyboxes, `smoke_*.png`
from Smoke Particles) and the region map symbols in
`assets/graphism/gui/map/` (Cartography Pack).

## Browser build

`web/mq_js_bundle.js` is the JavaScript side of the libraries the game is
built on, copied from their crates: miniquad 0.4.8 (`js/gl.js`),
sapp-jsutils 0.1.7 (`js/sapp_jsutils.js`) and quad-snd 0.2.8 (`js/audio.js`),
all by Fedor Logachev and contributors, MIT OR Apache-2.0.

## License

OpenCity is GPL version 2 or later, and so is this derivative work
([COPYING](COPYING)). The bundled OpenHistoricalMap sample in `data/` is CC0.
