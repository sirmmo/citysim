#!/usr/bin/env python3
"""Builds the Roman kit pack (dist/kits/roman.kit) that citysim draws Roman blocks with.

The kit is "Rome: Fantasy Pack I" by Quantum Theory, from the Unity Asset Store. Its licence lets
its owner ship it inside a game, but not as loose files and not in a public repository, so the
pack is never part of citysim's source: whoever owns the kit builds it with this script, and the
game works without it (see docs/ROMAN.md).

    uv run --with pillow tools/roman-pack.py <folder of GLB files> [more folders ...]
    python3 tools/roman-pack.py --out dist/kits/roman.kit --texture-size 512 <folders>

The folders hold one glTF binary per mesh of the kit, named as in the kit (I_WallA6m.glb,
I_RoofTile6mLOD1.glb ...), in metres or centimetres, Y up, as Blender's glTF exporter writes them
from the kit's FBX files. Only the modules the block generator uses are read; their names and
sizes come from crates/opencity-kit/src/modules.rs, and every mesh is checked against the size
recorded there. Colour textures are shrunk to --texture-size and stored as 256-colour PNG, which
citysim's renderer reads; normal and roughness maps are left out (the renderer has no use for
them). Needs Python 3.8 or newer and Pillow.
"""
import argparse
import io
import json
import os
import re
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
MAGIC = b"CSKIT1\n\0"
TOLERANCE = 0.06  # metres a mesh may differ from the surveyed size


def table():
    """The modules and wall finishes the generator knows, from the Rust sources."""
    with open(os.path.join(ROOT, "crates/opencity-kit/src/modules.rs"), encoding="utf-8") as f:
        text = f.read()
    mods = {}
    pat = r'Module \{ name: "([^"]+)", class: Class::(\w+), lo: \[([^\]]+)\], hi: \[([^\]]+)\], tris: &\[([^\]]+)\] \}'
    for name, cls, lo, hi, tris in re.findall(pat, text):
        mods[name] = {
            "class": cls,
            "lo": [float(x) for x in lo.split(",")],
            "hi": [float(x) for x in hi.split(",")],
            "lods": len(tris.split(",")) - 1,
        }
    with open(os.path.join(ROOT, "crates/opencity-kit/src/roman.rs"), encoding="utf-8") as f:
        m = re.search(r"WALL_FINISHES: \[&str; \d+\] = \[([^\]]+)\]", f.read())
    finishes = re.findall(r'"([^"]+)"', m.group(1))
    if not mods or not finishes:
        sys.exit("cannot read the module table from crates/opencity-kit/src")
    return mods, finishes


# ---- glTF binary ---------------------------------------------------------------------------
class Glb:
    def __init__(self, path):
        with open(path, "rb") as f:
            data = f.read()
        magic, _version, _length = struct.unpack_from("<4sII", data, 0)
        if magic != b"glTF":
            raise ValueError("not a glTF binary")
        at, self.json, self.bin = 12, None, b""
        while at < len(data):
            size, kind = struct.unpack_from("<I4s", data, at)
            chunk = data[at + 8:at + 8 + size]
            if kind == b"JSON":
                self.json = json.loads(chunk)
            elif kind == b"BIN\0":
                self.bin = chunk
            at += 8 + size

    def view(self, index):
        v = self.json["bufferViews"][index]
        start = v.get("byteOffset", 0)
        return self.bin[start:start + v["byteLength"]], v.get("byteStride")

    def accessor(self, index):
        a = self.json["accessors"][index]
        data, stride = self.view(a["bufferView"])
        n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        fmt, size = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}[a["componentType"]]
        stride = stride or n * size
        start = a.get("byteOffset", 0)
        norm = {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}.get(a["componentType"]) if a.get("normalized") else None
        out = []
        for i in range(a["count"]):
            vals = struct.unpack_from("<%d%s" % (n, fmt), data, start + i * stride)
            if norm:
                vals = tuple(max(v / norm, -1.0) for v in vals)
            out.append(vals if n > 1 else vals[0])
        return out

    def image(self, index):
        im = self.json["images"][index]
        data, _ = self.view(im["bufferView"])
        return data


def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def node_matrix(node):
    if "matrix" in node:
        m = node["matrix"]  # column-major
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    t = node.get("translation", [0, 0, 0])
    x, y, z, w = node.get("rotation", [0, 0, 0, 1])
    s = node.get("scale", [1, 1, 1])
    r = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    return [[r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2], t[i]] for i in range(3)] + [[0, 0, 0, 1]]


def material_name(glb, index):
    if index is None:
        return "none"
    name = glb.json["materials"][index].get("name", "material%d" % index)
    # The converter marks where a material came from with a one-letter prefix ("U:Plaster").
    return re.sub(r"^[A-Za-z]:", "", name)


def read_mesh(glb):
    """The parts of a model in world space: [(material index, positions, normals, uvs, indices)]."""
    j = glb.json
    parts = []

    def walk(index, parent):
        node = j["nodes"][index]
        m = mat_mul(parent, node_matrix(node))
        if "mesh" in node:
            for prim in j["meshes"][node["mesh"]]["primitives"]:
                if prim.get("mode", 4) != 4:
                    continue
                att = prim["attributes"]
                pos = glb.accessor(att["POSITION"])
                nor = glb.accessor(att["NORMAL"]) if "NORMAL" in att else [(0.0, 1.0, 0.0)] * len(pos)
                uvs = glb.accessor(att["TEXCOORD_0"]) if "TEXCOORD_0" in att else [(0.0, 0.0)] * len(pos)
                idx = glb.accessor(prim["indices"]) if "indices" in prim else list(range(len(pos)))
                wp = [tuple(m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3] for r in range(3)) for p in pos]
                wn = []
                for n in nor:
                    v = [m[r][0] * n[0] + m[r][1] * n[1] + m[r][2] * n[2] for r in range(3)]
                    length = (v[0] ** 2 + v[1] ** 2 + v[2] ** 2) ** 0.5 or 1.0
                    wn.append((v[0] / length, v[1] / length, v[2] / length))
                parts.append((prim.get("material"), wp, wn, [(u[0], u[1]) for u in uvs], idx))
        for child in node.get("children", []):
            walk(child, m)

    identity = [[1.0 if r == c else 0.0 for c in range(4)] for r in range(4)]
    scene = j["scenes"][j.get("scene", 0)]
    for root in scene["nodes"]:
        walk(root, identity)
    return parts


def bounds(parts):
    lo, hi = [1e30] * 3, [-1e30] * 3
    for _, pos, _, _, _ in parts:
        for p in pos:
            for a in range(3):
                lo[a] = min(lo[a], p[a])
                hi[a] = max(hi[a], p[a])
    return lo, hi


def mesh_bytes(parts):
    out = [b"CSKM", struct.pack("<I", len(parts))]
    for _, pos, nor, uvs, idx in parts:
        out.append(struct.pack("<II", len(pos), len(idx)))
        out.append(b"".join(struct.pack("<8f", *pos[i], *nor[i], *uvs[i]) for i in range(len(pos))))
        out.append(struct.pack("<%dI" % len(idx), *idx))
    return b"".join(out)


# ---- textures ------------------------------------------------------------------------------
def texture(glb, index, size, truecolor):
    """A material's colour texture as PNG bytes, its mean colour and whether it has holes."""
    from PIL import Image

    mat = glb.json["materials"][index]
    pbr = mat.get("pbrMetallicRoughness", {})
    factor = pbr.get("baseColorFactor", [1, 1, 1, 1])
    cutout = mat.get("alphaMode", "OPAQUE") in ("MASK", "BLEND")
    tex = pbr.get("baseColorTexture")
    if tex is None:
        return None, [round(c, 3) for c in factor[:3]], False
    t = glb.json["textures"][tex["index"]]
    source = t.get("source")
    if source is None:
        source = next(iter(t.get("extensions", {}).values()))["source"]
    img = Image.open(io.BytesIO(glb.image(source)))
    img.load()
    img = img.convert("RGBA" if cutout else "RGB")
    w, h = img.size
    scale = max(w, h) / float(size)
    if scale > 1:
        img = img.resize((max(1, round(w / scale)), max(1, round(h / scale))), Image.LANCZOS)
    small = img.convert("RGB").resize((1, 1), Image.BOX).getpixel((0, 0))
    mean = [round(c / 255.0, 3) for c in small]
    if cutout:
        # Holes are cut at half opacity by the renderer: keep the alpha crisp.
        r, g, b, a = img.split()
        img = Image.merge("RGBA", (r, g, b, a.point(lambda v: 255 if v >= 128 else 0)))
        if not truecolor:
            img = img.quantize(255, method=Image.FASTOCTREE)
    elif not truecolor:
        img = img.quantize(256, method=Image.MEDIANCUT)
    out = io.BytesIO()
    img.save(out, "PNG", optimize=True)
    return out.getvalue(), mean, cutout


# ---- the pack ------------------------------------------------------------------------------
def scramble(data, key):
    s = (key | 1) & 0xFFFFFFFF
    out = bytearray(data)
    for i in range(len(out)):
        s ^= (s << 13) & 0xFFFFFFFF
        s ^= s >> 17
        s ^= (s << 5) & 0xFFFFFFFF
        out[i] ^= (s >> 11) & 0xFF
    return bytes(out)


def write_pack(path, files):
    index = "".join("%d %s\n" % (len(data), name) for name, data in files) + "\n"
    raw = index.encode() + b"".join(data for _, data in files)
    comp = zlib.compressobj(9, zlib.DEFLATED, -15)
    packed = comp.compress(raw) + comp.flush()
    key = zlib.crc32(raw) & 0xFFFFFFFF
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "wb") as f:
        f.write(MAGIC + struct.pack("<II", len(raw), key) + scramble(packed, key))
    return len(raw), os.path.getsize(path)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("folders", nargs="+", help="folders of GLB files, one per mesh of the kit")
    ap.add_argument("--out", default=os.path.join(ROOT, "dist", "kits", "roman.kit"))
    ap.add_argument("--texture-size", type=int, default=512, help="longest side of the colour textures (default 512)")
    ap.add_argument("--truecolor", action="store_true", help="keep the textures in full colour (a pack about four times bigger)")
    ap.add_argument("--keep-odd", action="store_true", help="keep meshes whose size is not the surveyed one")
    args = ap.parse_args()
    try:
        import PIL  # noqa: F401
    except ImportError:
        sys.exit("Pillow is needed: uv run --with pillow tools/roman-pack.py ..., or pip install pillow")

    modules, finishes = table()
    found = {}
    for folder in args.folders:
        for d, _, names in os.walk(folder):
            for n in sorted(names):
                if n.lower().endswith(".glb"):
                    found.setdefault(n[:-4], os.path.join(d, n))
    if not found:
        sys.exit("no GLB files in " + ", ".join(args.folders))

    files, materials, entries = [], {}, {}
    missing, odd, lods_missing, triangles = [], [], [], 0

    def take_materials(glb, parts):
        names = []
        for index, *_ in parts:
            name = material_name(glb, index)
            names.append(name)
            if name not in materials:
                if index is None:
                    materials[name] = {"color": [0.7, 0.7, 0.7]}
                    continue
                png, mean, cutout = texture(glb, index, args.texture_size, args.truecolor)
                entry = {"color": mean}
                if png:
                    entry["texture"] = "tex/%s.png" % name
                    files.append((entry["texture"], png))
                if cutout:
                    entry["cutout"] = True
                materials[name] = entry
        return names

    for name, info in sorted(modules.items()):
        lods = []
        for lod in range(info["lods"] + 1):
            mesh_name = name if lod == 0 else "%sLOD%d" % (name, lod)
            path = found.get(mesh_name)
            if path is None:
                if lod == 0:
                    missing.append(name)
                else:
                    lods_missing.append(mesh_name)
                break
            glb = Glb(path)
            parts = read_mesh(glb)
            lo, hi = bounds(parts)
            if lod == 0:
                off = max(max(abs(lo[a] - info["lo"][a]), abs(hi[a] - info["hi"][a])) for a in range(3))
            else:
                # A coarser mesh is simpler, so a little smaller: it must stay inside the module's box.
                off = max(max(info["lo"][a] - lo[a], hi[a] - info["hi"][a]) for a in range(3)) - 0.2 + TOLERANCE
            if off > TOLERANCE:
                odd.append("%s: %s..%s, surveyed %s..%s" % (mesh_name, [round(x, 2) for x in lo], [round(x, 2) for x in hi], info["lo"], info["hi"]))
                if not args.keep_odd:
                    if lod == 0:
                        missing.append(name)
                    break
            tris = sum(len(p[4]) // 3 for p in parts)
            if lod == 0:
                triangles += tris
                entries[name] = {"lo": [round(x, 3) for x in lo], "hi": [round(x, 3) for x in hi], "lods": lods}
            mesh_path = "mesh/%s.bin" % mesh_name
            files.append((mesh_path, mesh_bytes(parts)))
            lods.append({"mesh": mesh_path, "triangles": tris, "materials": take_materials(glb, parts)})

    # Wall finishes are materials of the kit that the generator puts on walls made for another:
    # take each from whichever file of the kit uses it.
    for finish in finishes:
        if finish in materials:
            continue
        for mesh_name, path in sorted(found.items()):
            try:
                glb = Glb(path)
            except (ValueError, OSError):
                continue
            hit = next((i for i in range(len(glb.json.get("materials", []))) if material_name(glb, i) == finish), None)
            if hit is not None:
                png, mean, cutout = texture(glb, hit, args.texture_size, args.truecolor)
                entry = {"color": mean}
                if png:
                    entry["texture"] = "tex/%s.png" % finish
                    files.append((entry["texture"], png))
                materials[finish] = entry
                break
        else:
            print("  (wall finish %s is in none of the files: houses that ask for it keep the kit's brick)" % finish)

    manifest = {
        "kit": "Rome: Fantasy Pack I (Quantum Theory)",
        "notice": "Art from the Unity Asset Store, used under its EULA: part of this game, not to be extracted or redistributed.",
        "materials": materials,
        "modules": entries,
    }
    files.insert(0, ("manifest.json", json.dumps(manifest, indent=1).encode()))
    raw, size = write_pack(args.out, files)

    textures = sum(1 for n, _ in files if n.startswith("tex/"))
    print("%s: %d of %d modules, %d coarser meshes, %d materials (%d textures of at most %d px), %d triangles at full detail"
          % (args.out, len(entries), len(modules), sum(len(e["lods"]) - 1 for e in entries.values()), len(materials), textures, args.texture_size, triangles))
    print("  %.1f MB packed (%.1f MB of meshes, %.1f MB of textures unpacked)"
          % (size / 1e6, sum(len(d) for n, d in files if n.startswith("mesh/")) / 1e6, sum(len(d) for n, d in files if n.startswith("tex/")) / 1e6))
    if missing:
        print("  missing modules (drawn as nothing): " + ", ".join(missing))
    if lods_missing:
        print("  no coarser mesh for %d modules (they keep their finest at every distance): %s" % (len(lods_missing), ", ".join(lods_missing)))
    if odd:
        print("  meshes that are not the surveyed size%s:" % ("" if args.keep_odd else " (left out; --keep-odd keeps them)"))
        for line in odd:
            print("    " + line)
    print("  the pack holds bought art: keep it out of git and out of public downloads (docs/ROMAN.md)")
    return 0 if entries else 1


if __name__ == "__main__":
    sys.exit(main())
