//! Roman blocks on screen: the city's blocks of homes and shops, planned
//! by `opencity_kit::roman` and drawn with the modules of a kit pack.
//!
//! Every module is one mesh however often and whichever way round it
//! stands: the pieces of all blocks are drawn with instancing, one draw
//! call per module, level of detail, wall finish and material. A block's
//! level of detail follows its distance from the eye.

use std::collections::{HashMap, HashSet};

use macroquad::miniquad::BufferId;
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use opencity_assets::Look;
use opencity_core::City;
use opencity_kit::block::find_blocks;
use opencity_kit::modules::{self, ModuleId, MODULES};
use opencity_kit::pack::Kit;
use opencity_kit::roman::{axes, generate, level_at, lod_for, stand_in, LEVELS, TILE, WALL_FINISHES};

use crate::gpu::{Gpu, GpuMesh, Instance};

/// A module, its level of detail and its wall finish.
type ModelKey = (ModuleId, u8, u8);

struct Placed {
    module: ModuleId,
    finish: u8,
    instance: Instance,
}

struct BlockView {
    centre: Vec3,
    pieces: Vec<Placed>,
    level: u8,
}

struct Model {
    parts: Vec<(Mesh, Option<GpuMesh>)>,
    triangles: usize,
}

struct Batch {
    key: ModelKey,
    buffer: Option<BufferId>,
    instances: Vec<Instance>,
}

/// What is on screen, for benchmarks and the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub blocks: usize,
    pub lots: usize,
    pub shops: usize,
    /// Modules placed in all blocks.
    pub pieces: usize,
    /// Modules drawn at the present levels of detail, the draw calls
    /// they take and their triangles.
    pub drawn: usize,
    pub draw_calls: usize,
    pub triangles: usize,
    /// Blocks at each level of detail, nearest first.
    pub levels: [usize; LEVELS],
}

pub struct KitView {
    kit: Kit,
    /// Coarser meshes the pack holds, by module.
    lods: Vec<usize>,
    finishes: Vec<bool>,
    textures: HashMap<String, Option<Texture2D>>,
    models: HashMap<ModelKey, Option<Model>>,
    blocks: Vec<BlockView>,
    covered: HashSet<(u32, u32)>,
    batches: Vec<Batch>,
    /// The batches no longer match the blocks.
    stale: bool,
    report: Report,
}

fn rgba(c: [f32; 4], k: f32) -> [u8; 4] {
    [(c[0] * k * 255.0).min(255.0) as u8, (c[1] * k * 255.0).min(255.0) as u8, (c[2] * k * 255.0).min(255.0) as u8, (c[3] * 255.0) as u8]
}

impl KitView {
    pub fn new(kit: Kit) -> Self {
        let lods = MODULES.iter().map(|m| kit.lods(m.name)).collect();
        let finishes = kit.finishes();
        Self {
            kit,
            lods,
            finishes,
            textures: HashMap::new(),
            models: HashMap::new(),
            blocks: Vec::new(),
            covered: HashSet::new(),
            batches: Vec::new(),
            stale: true,
            report: Report::default(),
        }
    }

    /// The kit, to keep while it is not drawn (call [`KitView::free`] first).
    pub fn into_kit(self) -> Kit {
        self.kit
    }

    pub fn report(&self) -> Report {
        self.report
    }

    /// Whether the tile is part of a block drawn here (its own building
    /// model is then left out).
    pub fn covers(&self, w: u32, l: u32) -> bool {
        self.covered.contains(&(w, l))
    }

    /// Plans the city's blocks anew (the city changed). `lift` raises the
    /// houses a hair off the ground, like every model.
    pub fn rebuild(&mut self, city: &City, lift: f32) {
        self.blocks.clear();
        self.covered.clear();
        self.report = Report::default();
        let k = 1.0 / TILE;
        // Each block's plan comes from the city's seed and the block's
        // place: cities saved before the seed was kept use 0.
        for block in find_blocks(city, city.meta.seed.unwrap_or(0)) {
            let (w0, l0) = block.origin;
            let (bw, bl) = block.spec.tiles;
            // The houses stand on the block's highest ground; what the
            // kit puts under walls covers the rest.
            let mut base = i8::MIN;
            for l in l0..l0 + bl {
                for w in w0..w0 + bw {
                    self.covered.insert((w, l));
                    base = base.max(city.terrain.tile_max(w, l));
                }
            }
            let base = base as f32 + lift;
            let plan = generate(&block.spec);
            let stats = plan.stats();
            self.report.blocks += 1;
            self.report.lots += stats.lots;
            self.report.shops += stats.shops;
            self.report.pieces += stats.pieces;
            let pieces = plan
                .pieces
                .iter()
                .map(|p| {
                    let (r, _) = axes(p.quarter);
                    Placed {
                        module: p.module,
                        finish: p.finish,
                        instance: [w0 as f32 + p.pos[0] * k, base + p.pos[1] * k, l0 as f32 + p.pos[2] * k, 0.0, 0.0, r[0], r[1], 0.0, 0.0],
                    }
                })
                .collect();
            self.blocks.push(BlockView { centre: vec3(w0 as f32 + bw as f32 / 2.0, base, l0 as f32 + bl as f32 / 2.0), pieces, level: u8::MAX });
        }
        self.stale = true;
    }

    /// Before drawing: gives every block the level of detail of its
    /// distance from the eye and, when any changed, sorts the pieces
    /// into batches again.
    pub fn prepare(&mut self, gpu: Option<&Gpu>, look: &Look, camera: &Camera3D) {
        for b in &mut self.blocks {
            let level = level_at(b.centre.distance(camera.position), (b.level != u8::MAX).then_some(b.level));
            if level != b.level {
                b.level = level;
                self.stale = true;
            }
        }
        if !self.stale {
            return;
        }
        self.stale = false;
        let mut groups: HashMap<ModelKey, Vec<Instance>> = HashMap::new();
        let mut levels = [0usize; LEVELS];
        for b in &self.blocks {
            levels[(b.level as usize).min(LEVELS - 1)] += 1;
            for p in &b.pieces {
                let module = stand_in(p.module, b.level);
                if let Some(lod) = lod_for(modules::get(module).class, self.lods[module as usize], b.level) {
                    groups.entry((module, lod as u8, p.finish)).or_default().push(p.instance);
                }
            }
        }
        for batch in self.batches.drain(..) {
            if let (Some(b), Some(g)) = (batch.buffer, gpu) {
                g.delete_buffer(b);
            }
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(key, _)| *key);
        self.report = Report { drawn: 0, draw_calls: 0, triangles: 0, levels, ..self.report };
        for (key, instances) in groups {
            if !self.models.contains_key(&key) {
                let model = self.load(key, gpu, look);
                self.models.insert(key, model);
            }
            let Some(model) = self.models.get(&key).and_then(Option::as_ref) else { continue };
            self.report.drawn += instances.len();
            self.report.draw_calls += model.parts.len();
            self.report.triangles += model.triangles * instances.len();
            let buffer = gpu.map(|g| g.instances(&instances));
            self.batches.push(Batch { key, buffer, instances });
        }
    }

    /// Draws the batches (inside a pass of [`Gpu`], after `Gpu::lit`).
    pub fn draw(&self, gpu: &Gpu) {
        for batch in &self.batches {
            let (Some(Some(model)), Some(buffer)) = (self.models.get(&batch.key), batch.buffer) else { continue };
            for (_, mesh) in &model.parts {
                if let Some(mesh) = mesh {
                    gpu.draw(mesh, Some((buffer, batch.instances.len())));
                }
            }
        }
    }

    /// Draws piece by piece, for GPUs without instancing.
    pub fn draw_cpu(&self) {
        for batch in &self.batches {
            let Some(Some(model)) = self.models.get(&batch.key) else { continue };
            for i in &batch.instances {
                let turn = Mat4::from_cols(vec4(i[5], 0.0, i[6], 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(-i[6], 0.0, i[5], 0.0), vec4(i[0], i[1], i[2], 1.0));
                let gl = unsafe { get_internal_gl() }.quad_gl;
                gl.push_model_matrix(turn);
                for (mesh, _) in &model.parts {
                    draw_mesh(mesh);
                }
                let gl = unsafe { get_internal_gl() }.quad_gl;
                gl.pop_model_matrix();
            }
        }
    }

    /// Drops the meshes (the skin's colours changed); they are built
    /// again when next drawn.
    pub fn forget_models(&mut self, gpu: Option<&Gpu>) {
        for (_, model) in self.models.drain() {
            if let (Some(m), Some(g)) = (model, gpu) {
                m.parts.into_iter().filter_map(|(_, mesh)| mesh).for_each(|mesh| g.delete(mesh));
            }
        }
        self.stale = true;
    }

    /// Frees everything on the GPU (the kit is being put away).
    pub fn free(&mut self, gpu: Option<&Gpu>) {
        self.forget_models(gpu);
        for batch in self.batches.drain(..) {
            if let (Some(b), Some(g)) = (batch.buffer, gpu) {
                g.delete_buffer(b);
            }
        }
        self.textures.clear();
    }

    /// A material's texture, decoded on first use: repeating, with mipmaps.
    fn texture(&mut self, material: &str) -> Option<Texture2D> {
        if !self.textures.contains_key(material) {
            let loaded = self.kit.texture(material).and_then(|png| {
                let img = image::load_from_memory(png).map_err(|e| log::warn!("kit texture {material}: {e}")).ok()?.to_rgba8();
                let tex = Texture2D::from_rgba8(img.width() as u16, img.height() as u16, img.as_raw());
                let ctx = unsafe { get_internal_gl() }.quad_context;
                let id = tex.raw_miniquad_id();
                use macroquad::miniquad::{FilterMode, MipmapFilterMode, TextureWrap};
                ctx.texture_set_wrap(id, TextureWrap::Repeat, TextureWrap::Repeat);
                // Mipmaps need sizes that are powers of two on old GPUs.
                if img.width().is_power_of_two() && img.height().is_power_of_two() {
                    ctx.texture_generate_mipmaps(id);
                    ctx.texture_set_min_filter(id, FilterMode::Linear, MipmapFilterMode::Linear);
                }
                ctx.texture_set_mag_filter(id, FilterMode::Linear);
                Some(tex)
            });
            self.textures.insert(material.to_string(), loaded);
        }
        self.textures.get(material).cloned().flatten()
    }

    /// Builds a module's mesh: metres to tiles, the wall finish put in
    /// place of the kit's brick, the skin's colour treatment. With `gpu`
    /// the shading is left to the shader, which knows how each instance
    /// is turned; without, it is baked in as if every piece faced south.
    fn load(&mut self, (module, lod, finish): ModelKey, gpu: Option<&Gpu>, look: &Look) -> Option<Model> {
        let m = modules::get(module);
        let Some(mesh) = self.kit.mesh(m.name, lod as usize) else {
            log::warn!("the kit pack has no {}", m.name);
            return None;
        };
        let k = 1.0 / TILE;
        let mut parts = Vec::new();
        let triangles = mesh.triangles();
        for part in &mesh.parts {
            let mut name = part.material.as_str();
            if finish > 0 && name == WALL_FINISHES[0] && self.finishes.get(finish as usize) == Some(&true) {
                name = WALL_FINISHES[finish as usize];
            }
            let texture = self.texture(name);
            let flat = self.kit.manifest.materials.get(name).map_or([0.7, 0.7, 0.7], |mat| mat.color);
            let base = if texture.is_some() { [1.0, 1.0, 1.0, 1.0] } else { [flat[0], flat[1], flat[2], 1.0] };
            let base = look.apply(base);
            // u16 indices: split big parts.
            for chunk in part.indices.chunks(3 * 20_000) {
                let mut vertices = Vec::new();
                let mut remap = HashMap::new();
                let mut indices = Vec::with_capacity(chunk.len());
                for &i in chunk {
                    let ni = *remap.entry(i).or_insert_with(|| {
                        let i = i as usize;
                        let n = Vec3::from(part.normals[i]);
                        let shade = if gpu.is_some() { 1.0 } else { crate::render::shade(n) };
                        vertices.push(Vertex {
                            position: Vec3::from(part.positions[i]) * k,
                            uv: Vec2::from(part.uvs[i]),
                            color: rgba(base, shade),
                            normal: n.extend(0.0),
                        });
                        (vertices.len() - 1) as u16
                    });
                    indices.push(ni);
                }
                let cpu = Mesh { vertices, indices, texture: texture.clone() };
                let on_gpu = gpu.map(|g| g.upload(&cpu.vertices, &cpu.indices, cpu.texture.as_ref()));
                parts.push((cpu, on_gpu));
            }
        }
        Some(Model { parts, triangles })
    }
}

/// The ground the city's blocks cover, for looking at them: its centre
/// and size in tiles. `None` when the city has no blocks.
pub fn town_bounds(city: &City) -> Option<(Vec2, Vec2)> {
    let blocks = find_blocks(city, 0);
    let first = blocks.first()?;
    let (mut lo, mut hi) = (vec2(first.origin.0 as f32, first.origin.1 as f32), Vec2::ZERO);
    for b in &blocks {
        let o = vec2(b.origin.0 as f32, b.origin.1 as f32);
        lo = lo.min(o);
        hi = hi.max(o + vec2(b.spec.tiles.0 as f32, b.spec.tiles.1 as f32));
    }
    Some(((lo + hi) / 2.0, hi - lo))
}
