#!/usr/bin/env python3
"""Writes the composed models of 0.2.91 (assets/models/composed/biz_*.compose
and their .conf footprints): the farms, high-tech works, offices and the
assembly plant of the kinds of industry and business (graphics 41-50), and
the landmarks of the rewards and business deals (354-375). Run from the
repository root:

    python3 scripts/gen-business.py

graphism.conf points those graphics at these files. Parts are CC0: Kenney
City Kits (Commercial, Industrial, Suburban, Roads), Factory, Nature,
Fantasy Town and Survival kits, Quaternius Medieval Village MegaKit,
Ultimate Modular Ruins and Ultimate Textured Building Pack.
"""
import importlib.util
import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "assets", "models", "composed")


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


MED = load("genmed", "gen-medieval.py")
GQ = load("genq", "gen-quaternius.py")
MED_PAINTS = MED.service_paints(MED.MEDIEVAL, MED.MEDIEVAL_EXTRA)

COM, IND, SUB = "../kenney/city-commercial/", "../kenney/city-industrial/", "../kenney/city-suburban/"
FAC, NAT, FT = "../kenney/factory/", "../kenney/nature/", "../kenney/fantasy-town/"
ROADS, SURV, M, Q = "../kenney/city-roads/", "../kenney/survival/", "../quaternius/medieval/", "../quaternius/town/"

CLEAN = [[1, 1, 1], [0.9, 0.95, 1.0], [0.95, 1.0, 0.97]]
WARM = [[1, 1, 1], [1.0, 0.9, 0.8], [0.96, 0.92, 0.86]]
DARK = [[0.75, 0.75, 0.72], [0.7, 0.68, 0.62]]
OLIVE = [[0.7, 0.75, 0.55], [0.65, 0.7, 0.5]]
GOLD = [[1.0, 0.85, 0.55], [1.0, 0.75, 0.6]]
TREES = [NAT + "tree_oak.obj", NAT + "tree_default.obj", NAT + "tree_fat.obj", NAT + "tree_detailed.obj"]


def p(*names, kit=""):
    return [kit + n + ".obj" if n else "" for n in names]


def slot(parts, size, at, *, y=0.0, height=None, tints=None, rotations=None):
    lines = ["[[slot]]", "parts = [" + ", ".join('"%s"' % x for x in parts) + "]", "size = [%s, %s]" % tuple(size)]
    if height:
        lines.append("height = %s" % height)
    lines.append("at = [%s, %s, %s]" % (at[0], y, at[1]))
    if rotations:
        lines.append("rotations = [" + ", ".join(str(r) for r in rotations) + "]")
    if tints:
        lines.append("tints = [" + ", ".join("[%s, %s, %s]" % tuple(t) for t in tints) + "]")
    if any(x.startswith(M) for x in parts):
        lines.append("paints = " + MED_PAINTS)
    elif any(x.startswith(Q) for x in parts):
        lines.append("paints = " + GQ.PAINTS)
    return "\n".join(lines)


def trees(spots, size=0.4):
    return [slot(TREES + [""], (size, size), s, rotations=[0, 90, 180, 270]) for s in spots]


def fields(spots, size, long=False):
    return [slot(p("field_long" if long else "field", kit=M), size, s) for s in spots]


# (code, file, name, width, length, height, what it is, slots)
MODELS = [
    (41, "biz_41", "Market garden", 1, 1, 0.4, "rows of greens, a shed and a fence", [
        *fields([(0.05, 0.05)], (0.9, 0.55)),
        slot(p("building-type-k", "building-type-h", kit=SUB), (0.4, 0.35), (0.55, 0.6), tints=WARM),
        slot(p("fence-1x3", kit=SUB), (0.5, 0.08), (0.03, 0.88)),
        *trees([(0.1, 0.62)], 0.3),
    ]),
    (42, "biz_42", "Dairy farm", 2, 2, 0.9, "a farmhouse, a cow shed, a silo and fields", [
        *fields([(0.05, 0.05), (1.0, 0.05)], (0.9, 0.85)),
        slot(p("building-h", "building-k", kit=IND), (0.9, 0.7), (0.1, 1.05), tints=[[0.85, 0.35, 0.3], [0.8, 0.8, 0.78]]),
        slot(p("hopper-high-round", kit=FAC), (0.3, 0.3), (1.05, 1.1), height=0.9),
        slot(p("building-type-b", "building-type-e", kit=SUB), (0.6, 0.55), (1.35, 1.35), tints=WARM),
        *trees([(1.0, 1.6), (0.05, 1.75)], 0.35),
    ]),
    (43, "biz_43", "Arable farm", 3, 3, 1.0, "fields to the edge, a barn, silos and a farmhouse", [
        *fields([(0.05, 0.05), (1.55, 0.05), (0.05, 1.05)], (1.4, 0.9), long=True),
        slot(p("haystacks", kit=M), (0.5, 0.4), (1.7, 1.1)),
        slot(p("building-l", "building-h", kit=IND), (1.1, 0.8), (0.1, 2.05), tints=[[0.85, 0.35, 0.3], [0.75, 0.7, 0.6]]),
        slot(p("hopper-high-round", kit=FAC), (0.3, 0.3), (1.3, 2.1), height=1.0),
        slot(p("hopper-high-round", "", kit=FAC), (0.3, 0.3), (1.3, 2.5), height=0.9),
        slot(p("building-type-n", "building-type-b", kit=SUB), (0.8, 0.7), (2.05, 2.15), tints=WARM),
        *trees([(2.4, 1.3), (1.7, 2.6)], 0.4),
    ]),
    (44, "biz_44", "Software studio", 1, 1, 1.1, "a glassy studio with a terrace", [
        slot(p("building-a", "building-c", "building-d", kit=COM), (0.8, 0.7), (0.1, 0.08), tints=CLEAN),
        slot(p("planter", kit=SUB), (0.3, 0.15), (0.1, 0.82)),
        slot(p("detail-parasol-a", "", kit=COM), (0.18, 0.18), (0.65, 0.8)),
    ]),
    (45, "biz_45", "Electronics plant", 2, 2, 1.2, "white clean-room halls and a lawn", [
        slot(p("building-q", "building-r", kit=IND), (1.8, 1.1), (0.1, 0.1), tints=[[0.95, 0.97, 1.0], [0.9, 0.95, 1.0]]),
        slot(p("building-b", "building-e", kit=COM), (0.8, 0.6), (0.1, 1.3), tints=CLEAN),
        slot(p("screen-panel-wide", "scanner-high", kit=FAC), (0.3, 0.2), (1.1, 1.35)),
        *trees([(1.5, 1.5), (1.05, 1.65)], 0.35),
    ]),
    (46, "biz_46", "Research park", 3, 3, 1.6, "laboratories round a pond, among trees", [
        slot(p("building-n", "building-l", kit=COM), (1.3, 1.0), (0.15, 0.1), tints=CLEAN),
        slot(p("building-e", "building-k", kit=COM), (0.9, 0.8), (1.9, 0.15), tints=CLEAN),
        slot(p("building-skyscraper-d", "building-g", kit=COM), (0.7, 0.7), (2.1, 1.3), height=1.6, tints=CLEAN),
        slot(p("pond", kit=M), (1.0, 0.8), (0.6, 1.35)),
        slot(p("path-long", kit=SUB), (0.35, 0.9), (1.5, 2.05)),
        *trees([(0.15, 1.3), (0.2, 2.3), (1.0, 2.35), (2.1, 2.3), (2.5, 2.45)], 0.45),
    ]),
    (47, "biz_47", "Insurance office", 1, 1, 1.2, "a small office building", [
        slot(p("building-b", "building-f", "building-d", kit=COM), (0.85, 0.8), (0.07, 0.07), tints=[[0.9, 0.92, 0.95], [1, 1, 1], [0.95, 0.9, 0.85]]),
    ]),
    (48, "biz_48", "Bank", 1, 1, 1.0, "a bank behind columns", [
        slot(p("2Story_Columns", "2Story_Center", kit=Q), (0.9, 0.85), (0.05, 0.05)),
    ]),
    (49, "biz_49", "Office block", 2, 2, 2.4, "an office block over a lobby, planters before it", [
        slot(p("building-l", "building-m", "building-i", kit=COM), (1.8, 1.6), (0.1, 0.1), tints=[[0.9, 0.95, 1.0], [1, 1, 1], [0.92, 0.92, 0.9]]),
        slot(p("planter", kit=SUB), (0.4, 0.15), (0.3, 1.8)),
        slot(p("planter", kit=SUB), (0.4, 0.15), (1.3, 1.8)),
    ]),
    (50, "biz_50", "Assembly plant", 2, 2, 1.1, "an assembly hall with its conveyors and a chimney", [
        slot(p("building-l", "building-q", kit=IND), (1.8, 1.2), (0.1, 0.1), tints=WARM),
        slot(p("conveyor-long", "conveyor", kit=FAC), (0.9, 0.3), (0.2, 1.45)),
        slot(p("machine", "machine-window", kit=FAC), (0.4, 0.4), (1.3, 1.45)),
        slot(p("chimney-medium", "chimney-large", kit=IND), (0.2, 0.2), (1.65, 0.2), height=1.4),
    ]),
    (354, "biz_354", "Founder's statue", 1, 1, 1.0, "a statue on a plinth, planters round it", [
        slot(p("path_stoneCircle", kit=NAT), (0.9, 0.9), (0.05, 0.05)),
        slot(p("pillar-stone", kit=FT), (0.3, 0.3), (0.35, 0.35), height=0.35),
        slot(p("statue_stag", "statue_fox", kit=M), (0.3, 0.3), (0.35, 0.35), y=0.35),
        slot(p("planter", kit=SUB), (0.3, 0.12), (0.05, 0.82)),
        slot(p("planter", kit=SUB), (0.3, 0.12), (0.65, 0.82)),
    ]),
    (355, "biz_355", "Mayor's residence", 2, 2, 1.0, "a fine house in a garden behind a fence", [
        slot(p("building-type-n", "building-type-p", "building-type-c", kit=SUB), (1.2, 1.0), (0.4, 0.2), tints=WARM),
        slot(p("fence-1x3", kit=SUB), (0.8, 0.08), (0.05, 1.9)),
        slot(p("fence-1x3", kit=SUB), (0.8, 0.08), (1.15, 1.9)),
        slot(p("path-long", kit=SUB), (0.3, 0.6), (0.85, 1.25)),
        slot(p("fountain", kit=M), (0.35, 0.35), (0.2, 1.35)),
        *trees([(0.05, 0.1), (1.6, 0.1), (1.5, 1.3)], 0.4),
    ]),
    (356, "biz_356", "Courthouse", 2, 2, 1.4, "a courthouse behind columns, with flags", [
        slot(p("2Story_Columns", "4Story_Center", kit=Q), (1.8, 1.4), (0.1, 0.1)),
        slot(p("banner-red", kit=FT), (0.15, 0.15), (0.35, 1.65), height=0.6),
        slot(p("banner-green", kit=FT), (0.15, 0.15), (1.5, 1.65), height=0.6),
    ]),
    (357, "biz_357", "Botanical garden", 3, 3, 1.0, "glasshouses, lawns, hedges and a lake", [
        slot(p("building-a", "building-c", kit=COM), (1.0, 0.7), (0.15, 0.15), tints=[[0.75, 0.95, 1.0]]),
        slot(p("pond", kit=M), (1.2, 1.0), (1.5, 0.3)),
        slot(p("hedge-large", kit=FT), (1.0, 0.2), (0.15, 1.1)),
        slot(p("path-long", kit=SUB), (0.35, 1.2), (1.3, 1.7)),
        *[slot(p("flower_redA", "flower_yellowA", "flower_purpleA", kit=NAT), (0.25, 0.25), s) for s in [(0.3, 1.5), (0.7, 1.6), (2.0, 1.7), (2.4, 1.5)]],
        *trees([(0.1, 2.3), (0.7, 2.4), (2.0, 2.3), (2.5, 2.4), (2.6, 1.4)], 0.5),
    ]),
    (358, "biz_358", "Convention centre", 3, 3, 1.4, "wide halls round a forecourt with lamps", [
        slot(p("building-n", "building-j", kit=COM), (2.8, 1.6), (0.1, 0.1), tints=[[0.92, 0.95, 1.0], [1, 1, 1]]),
        slot(p("building-e", "building-k", kit=COM), (1.0, 0.7), (0.15, 1.85), tints=CLEAN),
        slot(p("light-square", kit=ROADS), (0.1, 0.24), (1.6, 2.6), height=0.6),
        slot(p("light-square", kit=ROADS), (0.1, 0.24), (2.4, 2.6), height=0.6),
        slot(p("planter", kit=SUB), (0.5, 0.15), (1.8, 2.0)),
    ]),
    (363, "biz_363", "Casino", 2, 2, 1.6, "a gaudy casino with its awnings and lamps", [
        slot(p("building-k", "building-m", kit=COM), (1.8, 1.4), (0.1, 0.1), tints=GOLD),
        slot(p("detail-awning-wide", kit=COM), (1.2, 0.25), (0.4, 1.5)),
        slot(p("light-square", kit=ROADS), (0.1, 0.24), (0.15, 1.7), height=0.6),
        slot(p("light-square", kit=ROADS), (0.1, 0.24), (1.75, 1.7), height=0.6),
    ]),
    (364, "biz_364", "Military base", 3, 3, 0.8, "barracks, tents and a fence round a parade ground", [
        slot(p("building-e", "building-g", kit=IND), (1.2, 0.8), (0.15, 0.15), tints=OLIVE),
        slot(p("building-e", "building-g", kit=IND), (1.2, 0.8), (1.65, 0.15), tints=OLIVE),
        *[slot(p("tent-canvas", kit=SURV), (0.4, 0.4), s) for s in [(0.3, 1.5), (0.9, 1.5), (1.5, 1.5)]],
        slot(p("structure-tall", kit=FAC), (0.3, 0.3), (2.5, 2.4), height=1.0),
        *[slot(p("fence-1x3", kit=SUB), (0.95, 0.08), (x, 2.9)) for x in (0.05, 1.0, 1.95)],
    ]),
    (365, "biz_365", "Waste depot", 3, 3, 0.8, "piles of crates and barrels behind a fence, a tank and a crane", [
        *[slot(p("box-large", "box-wide", "box-long", kit=FAC), (0.6, 0.6), s, tints=DARK) for s in [(0.2, 0.2), (0.9, 0.3), (0.3, 1.0), (1.2, 1.1)]],
        slot(p("detail-tank-large", "detail-tank", kit=IND), (0.7, 0.7), (2.0, 0.3), tints=DARK),
        slot(p("crane", "crane-magnet", kit=FAC), (0.6, 0.6), (2.0, 1.4)),
        *[slot(p("barrel", kit=SURV), (0.2, 0.2), s) for s in [(0.4, 2.0), (0.7, 2.1), (1.0, 1.95)]],
        *[slot(p("fence-1x3", kit=SUB), (0.95, 0.08), (x, 2.9)) for x in (0.05, 1.0, 1.95)],
    ]),
    (366, "biz_366", "Prison", 3, 3, 1.2, "a cell block inside a wall with watch towers", [
        slot(p("building-a", "building-d", kit=IND), (1.8, 1.3), (0.6, 0.6), tints=[[0.7, 0.7, 0.7]]),
        *[slot(p("structure-tall", kit=FAC), (0.25, 0.25), s, height=1.2) for s in [(0.05, 0.05), (2.7, 0.05), (0.05, 2.7), (2.7, 2.7)]],
        *[slot(p("fence-1x3", kit=SUB), (0.95, 0.08), (x, 2.85)) for x in (0.3, 1.05, 1.8)],
        *[slot(p("fence-1x3", kit=SUB), (0.95, 0.08), (x, 0.1)) for x in (0.3, 1.05, 1.8)],
    ]),
    (367, "biz_367", "Data centre", 2, 2, 1.0, "windowless server halls and cooling tanks", [
        slot(p("building-n", "building-o", kit=IND), (1.8, 1.1), (0.1, 0.1), tints=[[0.95, 0.95, 0.97]]),
        slot(p("detail-tank", kit=IND), (0.4, 0.4), (0.2, 1.35)),
        slot(p("detail-tank", kit=IND), (0.4, 0.4), (0.7, 1.35)),
        slot(p("pipe-large-long", "pipe-large", kit=FAC), (0.6, 0.25), (1.2, 1.45)),
    ]),
    # Before 1800: the Quaternius medieval village, its ruins and Kenney props.
    (359, "biz_359", "Triumphal arch", 1, 1, 1.2, "an arch over the road", [
        slot(p("gatehouse", kit=M), (0.95, 0.6), (0.025, 0.2)),
    ]),
    (361, "biz_361", "Cathedral", 3, 3, 2.0, "a church with its chapel and a walled close", [
        slot(p("church", kit=M), (2.4, 1.7), (0.3, 0.1)),
        slot(p("chapel", kit=M), (0.6, 1.0), (0.1, 1.9)),
        slot(p("well", kit=M), (0.3, 0.3), (1.4, 2.3)),
        *trees([(2.2, 2.2), (2.6, 2.5)], 0.4),
        slot(p("wall", kit=M), (1.0, 0.06), (1.9, 2.9)),
    ]),
    (362, "biz_362", "Guild hall", 2, 2, 1.4, "the great hall of the guilds", [
        slot(p("guildhall", kit=M), (1.9, 1.6), (0.05, 0.1)),
        slot(p("banner-red", "banner-green", kit=FT), (0.15, 0.15), (0.2, 1.75), height=0.5),
    ]),
    (368, "biz_368", "Founder's column", 1, 1, 1.2, "a column with a statue on top", [
        slot(p("path_stoneCircle", kit=NAT), (0.9, 0.9), (0.05, 0.05)),
        slot(p("pillar-stone", kit=FT), (0.25, 0.25), (0.375, 0.375), height=0.8),
        slot(p("statue_stag", "statue_fox", kit=M), (0.25, 0.25), (0.375, 0.375), y=0.8),
    ]),
    (369, "biz_369", "Governor's villa", 2, 2, 1.0, "a stone house round a garden with a fountain", [
        slot(p("house_stone", "house_wide", kit=M), (1.3, 0.9), (0.35, 0.15)),
        slot(p("fountain", kit=M), (0.4, 0.4), (0.8, 1.2)),
        slot(p("wall", kit=M), (0.9, 0.06), (0.05, 1.9)),
        slot(p("wall", kit=M), (0.9, 0.06), (1.05, 1.9)),
        *trees([(0.1, 1.2), (1.5, 1.2)], 0.4),
    ]),
    (371, "biz_371", "Forum", 3, 3, 1.0, "a square ringed with columns, a fountain and stalls", [
        *[slot(p("columns", "ruins", kit=M), (0.9, 0.5), s) for s in [(0.1, 0.1), (1.05, 0.1), (2.0, 0.1)]],
        slot(p("fountain", kit=M), (0.6, 0.6), (1.2, 1.2)),
        slot(p("statue_stag", kit=M), (0.3, 0.3), (0.3, 1.3)),
        slot(p("stall-red", "stall-green", kit=FT), (0.45, 0.45), (2.2, 1.2)),
        slot(p("stall-green", "stall-red", kit=FT), (0.45, 0.45), (2.2, 2.0)),
        *[slot(p("columns", kit=M), (0.9, 0.5), s) for s in [(0.1, 2.4), (1.05, 2.4)]],
    ]),
    (372, "biz_372", "Gaming house", 1, 1, 1.0, "a tavern with lanterns", [
        slot(p("tavern", "inn", kit=M), (0.9, 0.8), (0.05, 0.05)),
        slot(p("lantern", kit=FT), (0.12, 0.12), (0.8, 0.85), height=0.4),
    ]),
    (373, "biz_373", "Garrison", 3, 3, 1.2, "a tower, barracks and tents in a walled yard", [
        slot(p("tower", "turret", kit=M), (0.8, 0.8), (0.1, 0.1)),
        slot(p("longhouse", "cottage_long", kit=M), (1.6, 0.8), (1.2, 0.15)),
        *[slot(p("tent", kit=M), (0.45, 0.45), s) for s in [(0.4, 1.5), (1.1, 1.5), (1.8, 1.5)]],
        *[slot(p("wall", kit=M), (0.95, 0.06), (x, 2.9)) for x in (0.05, 1.0, 1.95)],
    ]),
    (374, "biz_374", "Tannery", 2, 2, 0.8, "drying racks, pits and a shed", [
        slot(p("dyeworks", kit=M), (1.2, 0.9), (0.1, 0.1)),
        slot(p("rag_shed", kit=M), (0.7, 0.6), (1.2, 0.2)),
        slot(p("trough", kit=M), (0.4, 0.2), (0.3, 1.4)),
        slot(p("prop_crates", "prop_wagon", kit=M), (0.5, 0.4), (1.2, 1.3)),
    ]),
    (375, "biz_375", "Gaol", 2, 2, 1.2, "a turret and a stone house behind thick walls", [
        slot(p("turret", "tower", kit=M), (0.7, 0.7), (0.15, 0.15)),
        slot(p("house_stone", kit=M), (1.0, 0.8), (0.9, 0.2)),
        slot(p("wall", kit=M), (0.95, 0.06), (0.05, 1.9)),
        slot(p("wall", kit=M), (0.95, 0.06), (1.0, 1.9)),
    ]),
]


def main():
    for code, name, title, w, l, h, what, slots in MODELS:
        head = "# %s (%d): %s. Written by scripts/gen-business.py; CC0 parts.\nvariants = 8\n" % (title, code, what)
        with open(os.path.join(OUT, name + ".compose"), "w") as f:
            f.write(head + "\n" + "\n\n".join(slots) + "\n")
        with open(os.path.join(OUT, name + ".conf"), "w") as f:
            f.write("# Composed model (see %s.compose).\nname=%s\nwidth=%d\nlength=%d\nheight=%s\n" % (name, title, w, l, h))
    print("\n".join("%d=models/composed/%s.compose" % (m[0], m[1]) for m in MODELS))


if __name__ == "__main__":
    main()
