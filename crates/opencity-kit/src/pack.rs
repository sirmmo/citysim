//! The kit pack: the meshes and textures of the modules, in one file.
//!
//! The Roman kit is bought art whose licence lets it ship inside a game
//! but not as loose files, and not in a public repository. So citysim
//! never holds it: `tools/roman-pack.py` builds `roman.kit` on the
//! machine of somebody who owns the kit, and the game draws Roman blocks
//! only when it finds that file (docs/ROMAN.md).
//!
//! The file is `CSKIT1\n\0`, the unpacked length and a key (two `u32`,
//! little endian), then a deflate stream scrambled with the key. Unpacked,
//! it is laid out like the browser's data pack: an index of `<size>
//! <path>` lines, a blank line, the files. They are `manifest.json`
//! ([`Manifest`]), `mesh/<name>.bin` and `tex/<material>.png`.
//!
//! A mesh file is `CSKM`, the number of parts, then for each part its
//! vertex and index counts and the vertices (position, normal, texture
//! coordinates: eight `f32`) and indices (`u32`). Positions are metres in
//! the module frame (see [`crate::modules`]).
//!
//! Without a pack, [`Kit::placeholder`] stands in with plain boxes the
//! size of each module, so the generator can be looked at with no art.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;

use serde::Deserialize;

use crate::modules::{Class, MODULES};
use crate::roman::WALL_FINISHES;

pub const MAGIC: &[u8; 8] = b"CSKIT1\n\0";

#[derive(Debug, thiserror::Error)]
pub enum KitError {
    #[error("not a citysim kit pack")]
    NotAKit,
    #[error("the kit pack is damaged: {0}")]
    Damaged(String),
    #[error("the kit pack's manifest: {0}")]
    Manifest(#[from] serde_json::Error),
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Name of the kit, for the log.
    pub kit: String,
    /// Where it comes from and under what terms.
    #[serde(default)]
    pub notice: String,
    pub materials: BTreeMap<String, Material>,
    pub modules: BTreeMap<String, ModuleEntry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// Path of its colour texture in the pack; none: a flat colour.
    #[serde(default)]
    pub texture: Option<String>,
    /// Its colour without a texture (also the average of the texture).
    pub color: [f32; 3],
    /// Texels under half opacity are holes (awnings, foliage).
    #[serde(default)]
    pub cutout: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModuleEntry {
    /// The box the mesh fills around its pivot, in metres.
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// Levels of detail, the full one first.
    pub lods: Vec<Lod>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lod {
    /// Path of the mesh file in the pack.
    pub mesh: String,
    pub triangles: u32,
    /// The material of each part of the mesh, in order.
    pub materials: Vec<String>,
}

/// One part of a mesh: the triangles that share a material.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub material: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub parts: Vec<Part>,
}

impl Mesh {
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.indices.len() / 3).sum()
    }
}

pub struct Kit {
    pub manifest: Manifest,
    files: HashMap<String, Vec<u8>>,
    placeholder: bool,
}

/// The scrambling stream (xorshift32): the same in `tools/roman-pack.py`.
fn scramble(data: &mut [u8], key: u32) {
    let mut s = key | 1;
    for b in data {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        *b ^= (s >> 11) as u8;
    }
}

impl Kit {
    /// Reads a pack file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, KitError> {
        if bytes.len() < 16 || &bytes[..8] != MAGIC {
            return Err(KitError::NotAKit);
        }
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let (raw_len, key) = (word(8) as usize, word(12));
        let mut packed = bytes[16..].to_vec();
        scramble(&mut packed, key);
        let mut raw = Vec::with_capacity(raw_len);
        flate2::read::DeflateDecoder::new(&packed[..]).read_to_end(&mut raw).map_err(|e| KitError::Damaged(e.to_string()))?;
        if raw.len() != raw_len {
            return Err(KitError::Damaged(format!("{} bytes unpacked, {raw_len} expected", raw.len())));
        }
        let head_end = raw.windows(2).position(|w| w == b"\n\n").ok_or_else(|| KitError::Damaged("no index".into()))?;
        let index = std::str::from_utf8(&raw[..head_end]).map_err(|_| KitError::Damaged("index is not text".into()))?;
        let mut at = head_end + 2;
        let mut files = HashMap::new();
        for line in index.lines() {
            let (len, path) = line.split_once(' ').ok_or_else(|| KitError::Damaged("bad index line".into()))?;
            let len: usize = len.parse().map_err(|_| KitError::Damaged("bad size".into()))?;
            let data = raw.get(at..at + len).ok_or_else(|| KitError::Damaged(format!("{path} is cut short")))?;
            files.insert(path.to_string(), data.to_vec());
            at += len;
        }
        let manifest = serde_json::from_slice(files.get("manifest.json").ok_or_else(|| KitError::Damaged("no manifest".into()))?)?;
        Ok(Self { manifest, files, placeholder: false })
    }

    /// A stand-in kit: every module a plain box of its own size, coloured
    /// by what it is. It holds no art.
    pub fn placeholder() -> Self {
        let colour = |class: Class| match class {
            Class::Wall | Class::Floor => [0.80, 0.62, 0.48],
            Class::Trim => [0.90, 0.88, 0.80],
            Class::Base => [0.55, 0.52, 0.48],
            Class::Interior => [0.25, 0.22, 0.20],
            Class::Opening => [0.36, 0.26, 0.18],
            Class::Roof => [0.72, 0.36, 0.24],
            Class::Prop => [0.55, 0.60, 0.35],
        };
        let mut materials = BTreeMap::new();
        for class in [Class::Wall, Class::Trim, Class::Base, Class::Interior, Class::Opening, Class::Roof, Class::Prop] {
            materials.insert(format!("box:{class:?}"), Material { texture: None, color: colour(class), cutout: false });
        }
        for (name, color) in WALL_FINISHES.iter().zip([[0.78, 0.52, 0.40], [0.90, 0.84, 0.72], [0.86, 0.74, 0.56], [0.80, 0.66, 0.58]]) {
            materials.insert(name.to_string(), Material { texture: None, color, cutout: false });
        }
        let mut entries = BTreeMap::new();
        for m in MODULES {
            let material = if matches!(m.class, Class::Wall | Class::Floor) { WALL_FINISHES[0].to_string() } else { format!("box:{:?}", m.class) };
            // A storey's box stops short of the flat roof laid on it, which
            // is raised as much, so the two do not flicker.
            let (mut lo, mut hi) = (m.lo, m.hi);
            if m.class == Class::Floor {
                hi[1] -= 0.05;
            } else if m.name == "I_FacadeRoof" {
                lo[1] += 0.05;
                hi[1] += 0.05;
            }
            entries.insert(m.name.to_string(), ModuleEntry { lo, hi, lods: vec![Lod { mesh: String::new(), triangles: 12, materials: vec![material] }] });
        }
        let manifest = Manifest { kit: "placeholder boxes".into(), notice: String::new(), materials, modules: entries };
        Self { manifest, files: HashMap::new(), placeholder: true }
    }

    pub fn is_placeholder(&self) -> bool {
        self.placeholder
    }

    /// Coarser levels of detail the pack holds for a module.
    pub fn lods(&self, module: &str) -> usize {
        self.manifest.modules.get(module).map_or(0, |m| m.lods.len().saturating_sub(1))
    }

    /// The mesh of a module at a level of detail, or at the coarsest the
    /// pack holds when it has fewer. `None`: the pack lacks the module.
    pub fn mesh(&self, module: &str, lod: usize) -> Option<Mesh> {
        let entry = self.manifest.modules.get(module)?;
        let lod = entry.lods.get(lod.min(entry.lods.len().checked_sub(1)?))?;
        if self.placeholder {
            return Some(box_mesh(entry.lo, entry.hi, &lod.materials[0]));
        }
        parse_mesh(self.files.get(&lod.mesh)?, &lod.materials)
    }

    /// The PNG of a material's texture, if it has one.
    pub fn texture(&self, material: &str) -> Option<&[u8]> {
        let path = self.manifest.materials.get(material)?.texture.as_ref()?;
        self.files.get(path).map(Vec::as_slice)
    }

    /// What the pack lacks or holds differently from what the generator
    /// expects: modules missing, or whose size is not the surveyed one
    /// (another version of the kit, or a conversion in other units or axes).
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for m in MODULES {
            match self.manifest.modules.get(m.name) {
                None => out.push(format!("{} is missing", m.name)),
                Some(e) => {
                    let off = (0..3).map(|a| (e.lo[a] - m.lo[a]).abs().max((e.hi[a] - m.hi[a]).abs())).fold(0.0f32, f32::max);
                    if off > 0.06 {
                        out.push(format!("{} is {:?}..{:?}, expected {:?}..{:?}", m.name, e.lo, e.hi, m.lo, m.hi));
                    }
                    for lod in &e.lods {
                        if let Some(missing) = lod.materials.iter().find(|n| !self.manifest.materials.contains_key(*n)) {
                            out.push(format!("{}: no material {missing}", m.name));
                        }
                    }
                }
            }
        }
        out
    }

    /// Which wall finishes the pack can draw.
    pub fn finishes(&self) -> Vec<bool> {
        WALL_FINISHES.iter().map(|n| self.manifest.materials.contains_key(*n)).collect()
    }
}

fn parse_mesh(data: &[u8], materials: &[String]) -> Option<Mesh> {
    let mut at = 0usize;
    let mut take = |n: usize| {
        let s = data.get(at..at + n)?;
        at += n;
        Some(s)
    };
    if take(4)? != b"CSKM" {
        return None;
    }
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let float = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let parts = word(take(4)?) as usize;
    let mut mesh = Mesh::default();
    for i in 0..parts {
        let (vertices, indices) = (word(take(4)?) as usize, word(take(4)?) as usize);
        let mut part = Part { material: materials.get(i).cloned().unwrap_or_default(), ..Part::default() };
        for v in take(vertices.checked_mul(32)?)?.chunks_exact(32) {
            let f: Vec<f32> = v.chunks_exact(4).map(float).collect();
            part.positions.push([f[0], f[1], f[2]]);
            part.normals.push([f[3], f[4], f[5]]);
            part.uvs.push([f[6], f[7]]);
        }
        part.indices = take(indices.checked_mul(4)?)?.chunks_exact(4).map(word).collect();
        if part.indices.iter().any(|i| *i as usize >= vertices) {
            return None;
        }
        mesh.parts.push(part);
    }
    Some(mesh)
}

/// A box with outward faces. Modules without thickness (plain walls)
/// become a single sheet.
fn box_mesh(lo: [f32; 3], hi: [f32; 3], material: &str) -> Mesh {
    let mut part = Part { material: material.to_string(), ..Part::default() };
    // Each face: the axis it looks along, its sign, and its two in-plane axes.
    for (axis, sign, u, v) in [(0, 1.0, 2, 1), (0, -1.0, 1, 2), (1, 1.0, 0, 2), (1, -1.0, 2, 0), (2, 1.0, 1, 0), (2, -1.0, 0, 1)] {
        if hi[axis] - lo[axis] < 1e-4 && sign < 0.0f32 {
            continue;
        }
        let base = part.positions.len() as u32;
        for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let mut p = [0.0; 3];
            p[axis] = if sign > 0.0 { hi[axis] } else { lo[axis] };
            p[u] = if du == 1 { hi[u] } else { lo[u] };
            p[v] = if dv == 1 { hi[v] } else { lo[v] };
            let mut n = [0.0; 3];
            n[axis] = sign;
            part.positions.push(p);
            part.normals.push(n);
            part.uvs.push([du as f32, dv as f32]);
        }
        part.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh { parts: vec![part] }
}

/// Builds a pack file from named files (tests, and a reference for the
/// pack tool).
pub fn write_pack(files: &[(&str, &[u8])], key: u32) -> Vec<u8> {
    use std::io::Write;
    let mut raw = Vec::new();
    for (path, data) in files {
        raw.extend_from_slice(format!("{} {path}\n", data.len()).as_bytes());
    }
    raw.push(b'\n');
    for (_, data) in files {
        raw.extend_from_slice(data);
    }
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&raw).expect("writing to memory");
    let mut packed = enc.finish().expect("writing to memory");
    scramble(&mut packed, key);
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    out.extend_from_slice(&key.to_le_bytes());
    out.extend_from_slice(&packed);
    out
}

/// A mesh as the bytes of a mesh file.
pub fn write_mesh(mesh: &Mesh) -> Vec<u8> {
    let mut out = b"CSKM".to_vec();
    out.extend_from_slice(&(mesh.parts.len() as u32).to_le_bytes());
    for p in &mesh.parts {
        out.extend_from_slice(&(p.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(p.indices.len() as u32).to_le_bytes());
        for i in 0..p.positions.len() {
            for f in p.positions[i].iter().chain(&p.normals[i]).chain(&p.uvs[i]) {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        for i in &p.indices {
            out.extend_from_slice(&i.to_le_bytes());
        }
    }
    out
}

/// The module a mesh name belongs to and its level of detail
/// (`I_WindowBLOD2` is level 2 of `I_WindowB`).
pub fn split_lod(mesh: &str) -> (&str, usize) {
    for lod in 1..=3 {
        if let Some(base) = mesh.strip_suffix(&format!("LOD{lod}")) {
            if MODULES.iter().any(|m| m.name == base) {
                return (base, lod);
            }
        }
    }
    (mesh, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_has_a_box_for_every_module() {
        let kit = Kit::placeholder();
        assert!(kit.is_placeholder() && kit.problems().is_empty(), "{:?}", kit.problems());
        for m in MODULES {
            let mesh = kit.mesh(m.name, 2).unwrap();
            let part = &mesh.parts[0];
            assert!(kit.manifest.materials.contains_key(&part.material), "{}", m.name);
            for p in &part.positions {
                assert!((0..3).all(|a| p[a] >= m.lo[a] - 0.06 && p[a] <= m.hi[a] + 0.06));
            }
            assert!(mesh.triangles() >= 2 && mesh.triangles() <= 12);
        }
        assert_eq!(kit.finishes(), vec![true; WALL_FINISHES.len()]);
        assert!(kit.texture(WALL_FINISHES[0]).is_none());
    }

    #[test]
    fn a_pack_is_read_back() {
        let wall = crate::modules::get(crate::modules::id("I_WallA6m"));
        let mesh = box_mesh(wall.lo, wall.hi, "BrickHorizontal");
        let manifest = format!(
            r#"{{"kit": "test", "materials": {{"BrickHorizontal": {{"texture": "tex/BrickHorizontal.png", "color": [0.7, 0.5, 0.4]}}}},
                "modules": {{"I_WallA6m": {{"lo": {:?}, "hi": {:?}, "lods": [{{"mesh": "mesh/I_WallA6m.bin", "triangles": 2, "materials": ["BrickHorizontal"]}}]}}}}}}"#,
            wall.lo, wall.hi
        );
        let bin = write_mesh(&mesh);
        let pack = write_pack(&[("manifest.json", manifest.as_bytes()), ("mesh/I_WallA6m.bin", &bin), ("tex/BrickHorizontal.png", b"png")], 0xC0FFEE);
        // Scrambled: the manifest is not readable in the file.
        assert!(!pack.windows(8).any(|w| w == b"manifest"));
        let kit = Kit::from_bytes(&pack).unwrap();
        assert_eq!(kit.manifest.kit, "test");
        assert_eq!(kit.mesh("I_WallA6m", 0).unwrap(), mesh);
        // A module with one level of detail gives it for every level.
        assert_eq!(kit.mesh("I_WallA6m", 3).unwrap(), mesh);
        assert_eq!(kit.texture("BrickHorizontal"), Some(&b"png"[..]));
        assert!(kit.mesh("I_WallB6m", 0).is_none());
        // Everything else is reported missing; the wall itself is fine.
        let problems = kit.problems();
        assert_eq!(problems.len(), MODULES.len() - 1, "{problems:?}");
        assert_eq!(kit.finishes(), vec![true, false, false, false]);
        assert!(matches!(Kit::from_bytes(b"not a kit at all"), Err(KitError::NotAKit)));
        let mut cut = pack.clone();
        cut.truncate(pack.len() - 9);
        assert!(Kit::from_bytes(&cut).is_err());
    }

    #[test]
    fn mesh_names_tell_their_level_of_detail() {
        assert_eq!(split_lod("I_WindowBLOD2"), ("I_WindowB", 2));
        assert_eq!(split_lod("I_RoofTileEdge6m"), ("I_RoofTileEdge6m", 0));
        assert_eq!(split_lod("SomethingLOD1"), ("SomethingLOD1", 0));
    }
}
