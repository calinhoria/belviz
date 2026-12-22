//! A preset's own GPU program: `[scene]` names a WGSL file with buffers, textures and passes that run in order
//! before the background is drawn. The background (`fragment`) reads what they made.
//!
//! WGSL variables in `@group(1)` are matched to the preset's buffers and textures by name, whatever their binding
//! numbers, so a pass only gets what it uses. A texture `x` with `keep = true` holds its last picture while the next
//! one is made: `x` reads the last one, and `x_next` is what a compute pass writes. A buffer `b` is `b_read` where a
//! vertex shader reads it, because WGSL wants another variable for that. `linear` and `tiled` are
//! samplers.
use crate::ensure;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};
use wgpu::*;

fn one() -> u32 {
    1
}
fn hdr() -> String {
    "rgba16float".into()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// WGSL file, relative to the preset.
    pub shader: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buffer: Vec<BufferSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texture: Vec<TextureSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pass: Vec<PassSource>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BufferSource {
    pub name: String,
    /// In bytes. It starts filled with zeros.
    pub size: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureSource {
    pub name: String,
    /// Picture to load, relative to the preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Fixed size in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[u32; 2]>,
    /// Layers of a 3D texture; with a fixed size, and written by compute passes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    /// Size as a fraction of the screen, when there is no fixed one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(default = "hdr")]
    pub format: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compute: Option<String>,
    /// Workgroups to run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<[u32; 3]>,
    /// Without a vertex shader the pass covers its target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fragment: Option<String>,
    /// Texture to draw on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertices: Option<u32>,
    #[serde(default = "one")]
    pub instances: u32,
    #[serde(default)]
    pub blend: Blend,
    /// Draw on what the target already holds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub load: bool,
    #[serde(default = "one")]
    pub repeat: u32,
    /// Only with the first picture, for what never changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    #[default]
    None,
    Add,
    /// The colour is already multiplied by its opacity.
    Over,
}
/// Formats that every WebGPU device can draw on.
fn format(name: &str) -> Result<TextureFormat> {
    Ok(match name {
        "rgba16float" => TextureFormat::Rgba16Float,
        "rgba32float" => TextureFormat::Rgba32Float,
        "rg16float" => TextureFormat::Rg16Float,
        "r16float" => TextureFormat::R16Float,
        "rgba8unorm" => TextureFormat::Rgba8Unorm,
        _ => anyhow::bail!("scene: unknown texture format {name:?}"),
    })
}
const MAX_BYTES: u64 = 128 << 20;

impl Source {
    pub fn compile(self) -> Result<Self> {
        ensure!(!self.shader.is_empty(), "scene: missing shader");
        ensure!(
            self.pass.len() <= 64 && self.buffer.len() <= 16 && self.texture.len() <= 32,
            "scene: at most 64 passes, 16 buffers and 32 textures"
        );
        let mut names: Vec<&str> = vec!["linear", "tiled"];
        for name in self.buffer.iter().map(|b| &b.name).chain(self.texture.iter().map(|t| &t.name)) {
            ensure!(!name.is_empty() && !names.contains(&name.as_str()), "scene: {name:?} is there twice or reserved");
            names.push(name);
        }
        for b in &self.buffer {
            ensure!(b.size >= 4 && b.size % 4 == 0 && b.size <= MAX_BYTES, "scene: buffer {} needs a size of 4 bytes to 128 MB", b.name);
        }
        for t in &self.texture {
            format(&t.format)?;
            let sized = [t.source.is_some(), t.size.is_some(), t.scale.is_some()];
            ensure!(sized.iter().filter(|s| **s).count() == 1, "scene: texture {} needs one of source, size and scale", t.name);
            ensure!(t.size.map_or(true, |s| s.iter().all(|v| (1..=8192).contains(v))), "scene: texture {}: size must be 1..8192", t.name);
            ensure!(t.scale.map_or(true, |s| s > 0. && s <= 2.), "scene: texture {}: scale must be above 0 and at most 2", t.name);
            ensure!(
                t.depth.map_or(true, |d| (2..=256).contains(&d) && t.size.is_some_and(|s| s[0] <= 256 && s[1] <= 256)),
                "scene: texture {}: a 3D texture has a size and depth of at most 256",
                t.name
            );
            ensure!(!t.keep || t.source.is_none(), "scene: texture {}: a picture cannot be kept", t.name);
        }
        for (i, p) in self.pass.iter().enumerate() {
            ensure!((1..=64).contains(&p.repeat), "scene pass {i}: repeat must be 1..64");
            if p.compute.is_some() {
                ensure!(
                    p.fragment.is_none() && p.vertex.is_none() && p.target.is_none(),
                    "scene pass {i}: a compute pass does not draw"
                );
                ensure!(p.groups.unwrap_or([1; 3]).iter().all(|g| (1..=65535).contains(g)), "scene pass {i}: groups must be 1..65535");
            } else {
                ensure!(p.fragment.is_some(), "scene pass {i}: needs compute or fragment");
                let target = p.target.as_deref().with_context(|| format!("scene pass {i}: missing target"))?;
                let texture = self.texture.iter().find(|t| t.name == target);
                let texture = texture.with_context(|| format!("scene pass {i}: no texture {target:?}"))?;
                ensure!(texture.depth.is_none(), "scene pass {i}: {target} is a 3D texture");
                ensure!(texture.source.is_none(), "scene pass {i}: {target} is a picture");
                ensure!(!(p.load && texture.keep), "scene pass {i}: load cannot be used with a kept texture");
            }
        }
        Ok(self)
    }
    pub fn text(&self, root: &Path) -> Result<String> {
        let path = root.join(&self.shader);
        crate::platform::files::read_to_string(&path).with_context(|| format!("scene: read {}", path.display()))
    }
    /// Files that go with the preset.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.shader.as_str()).chain(self.texture.iter().filter_map(|t| t.source.as_deref()))
    }
}
/// The module of the passes, as it is compiled.
pub(crate) fn code(text: &str) -> String {
    format!("{}\n{text}", crate::HEADER)
}

/// A variable in group 1.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Use {
    binding: u32,
    name: String,
    ty: BindingType,
}
/// What an entry point reads and writes: whether that is group 0, and what in group 1.
type Uses = (bool, Vec<Use>);
/// Layouts are made here and not by wgpu, which panics about a pipeline with a mistake before it can be reported.
fn binding_type(module: &naga::Module, var: &naga::GlobalVariable) -> Result<BindingType> {
    let buffer = |ty| BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let view = |dim: &naga::ImageDimension| match dim {
        naga::ImageDimension::D3 => TextureViewDimension::D3,
        _ => TextureViewDimension::D2,
    };
    Ok(match (&var.space, &module.types[var.ty].inner) {
        (naga::AddressSpace::Storage { access }, _) => {
            buffer(BufferBindingType::Storage { read_only: !access.contains(naga::StorageAccess::STORE) })
        }
        (_, naga::TypeInner::Sampler { comparison: false }) => BindingType::Sampler(SamplerBindingType::Filtering),
        (_, naga::TypeInner::Image { dim: dim @ (naga::ImageDimension::D2 | naga::ImageDimension::D3), arrayed: false, class }) => match class {
            naga::ImageClass::Sampled { kind: naga::ScalarKind::Float, multi: false } => BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: view(dim),
                multisampled: false,
            },
            naga::ImageClass::Storage { format, access } if *access == naga::StorageAccess::STORE => BindingType::StorageTexture {
                access: StorageTextureAccess::WriteOnly,
                format: match format {
                    naga::StorageFormat::Rgba16Float => TextureFormat::Rgba16Float,
                    naga::StorageFormat::Rgba8Unorm => TextureFormat::Rgba8Unorm,
                    naga::StorageFormat::Rgba32Float => TextureFormat::Rgba32Float,
                    _ => anyhow::bail!("scene: a compute pass writes rgba16float, rgba32float or rgba8unorm"),
                },
                view_dimension: view(dim),
            },
            _ => anyhow::bail!("scene: {:?} is a kind of texture that is not there", var.name),
        },
        _ => anyhow::bail!("scene: {:?} must be a storage buffer, a texture or a sampler", var.name),
    })
}
/// What the background reads; it is checked before its pipeline is made.
pub(crate) fn background(code: &str) -> Result<Vec<Use>> {
    Ok(uses(code)?.remove("fs").unwrap_or_default().1)
}
fn uses(code: &str) -> Result<HashMap<String, Uses>> {
    let module = naga::front::wgsl::parse_str(code).map_err(|e| anyhow::anyhow!("scene: {}", e.emit_to_string(code)))?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .map_err(|e| anyhow::anyhow!("scene: {}", e.emit_to_string(code)))?;
    let mut out = HashMap::new();
    for (i, entry) in module.entry_points.iter().enumerate() {
        let used = info.get_entry_point(i);
        let mut frame = false;
        let mut list = vec![];
        for (handle, var) in module.global_variables.iter() {
            let Some(at) = var.binding.as_ref().filter(|_| !used[handle].is_empty()) else {
                continue;
            };
            match at.group {
                0 => frame = true,
                1 => list.push(Use {
                    binding: at.binding,
                    name: var.name.clone().unwrap_or_default(),
                    ty: binding_type(&module, var)?,
                }),
                n => anyhow::bail!("scene: group {n} is not there"),
            }
        }
        out.insert(entry.name.clone(), (frame, list));
    }
    Ok(out)
}

enum Pipeline {
    Compute(ComputePipeline),
    Render(RenderPipeline),
}
struct Pass {
    pipeline: Pipeline,
    frame: BindGroup,
    uses: Vec<Use>,
    layout: BindGroupLayout,
    /// By which half of the kept textures is the last picture.
    groups: HashMap<u32, BindGroup>,
    /// Kept textures that turn over afterwards.
    turns: Vec<usize>,
}
struct Texture {
    source: TextureSource,
    picture: Option<image::RgbaImage>,
    views: Vec<TextureView>,
    front: usize,
    size: [u32; 2],
}
pub struct Scene {
    source: Source,
    buffers: Vec<Buffer>,
    textures: Vec<Texture>,
    passes: Vec<Pass>,
    smooth: Sampler,
    repeating: Sampler,
    background: Vec<Use>,
    background_groups: HashMap<u32, BindGroup>,
    last: Option<f32>,
    started: bool,
}
impl Scene {
    pub fn new(d: &Device, uniform: &Buffer, source: &Source, root: &Path, background: Vec<Use>) -> Result<Self> {
        let code = code(&source.text(root)?);
        let entries = uses(&code)?;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Scene"),
            source: ShaderSource::Wgsl(code.into()),
        });
        let textures: Vec<Texture> = source
            .texture
            .iter()
            .map(|t| {
                let picture = t.source.as_ref().map(|file| {
                    let path = root.join(file);
                    let bytes = crate::platform::files::read(&path).with_context(|| format!("scene: read {}", path.display()))?;
                    crate::media::decode(&bytes).with_context(|| format!("scene: {}", path.display()))
                });
                Ok(Texture { source: t.clone(), picture: picture.transpose()?, views: vec![], front: 0, size: [0; 2] })
            })
            .collect::<Result<_>>()?;
        let known = |name: &str| {
            matches!(name, "linear" | "tiled")
                || source.buffer.iter().any(|b| b.name == name.strip_suffix("_read").unwrap_or(name))
                || source.texture.iter().any(|t| t.name == name || (t.source.is_none() && name.strip_suffix("_next") == Some(&t.name)))
        };
        let cache = crate::shader_cache::of(d);
        let mut passes = vec![];
        for p in &source.pass {
            let names: Vec<&str> = match &p.compute {
                Some(c) => vec![c],
                None => vec![p.vertex.as_deref().unwrap_or("vs"), p.fragment.as_deref().unwrap()],
            };
            let (mut frame, mut list) = (false, vec![]);
            for name in &names {
                let (f, l) = entries.get(*name).with_context(|| format!("scene: no entry point {name:?}"))?;
                frame |= f;
                for item in l {
                    ensure!(known(&item.name), "scene: {name} uses {:?}, which the preset does not have", item.name);
                    if !list.contains(item) {
                        list.push(item.clone());
                    }
                }
            }
            let stages = if p.compute.is_some() { ShaderStages::COMPUTE } else { ShaderStages::VERTEX_FRAGMENT };
            let make = |entries: &[BindGroupLayoutEntry]| d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("Scene"), entries });
            let entry = |visibility, binding, ty| BindGroupLayoutEntry { binding, visibility, ty, count: None };
            let uniforms = BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
            let frame_layout = make(&if frame { vec![entry(stages, 0, uniforms)] } else { vec![] });
            // A vertex shader may only see buffers that are read.
            let seen = |ty: &BindingType| match ty {
                BindingType::Buffer { ty: BufferBindingType::Storage { read_only: false }, .. } | BindingType::StorageTexture { .. }
                    if p.compute.is_none() => ShaderStages::FRAGMENT,
                _ => stages,
            };
            let layout = make(&list.iter().map(|u| entry(seen(&u.ty), u.binding, u.ty)).collect::<Vec<_>>());
            let whole = d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("Scene"),
                bind_group_layouts: &[&frame_layout, &layout],
                push_constant_ranges: &[],
            });
            let pipeline = if let Some(entry) = &p.compute {
                Pipeline::Compute(d.create_compute_pipeline(&ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&whole),
                    module: &module,
                    entry_point: entry,
                    compilation_options: Default::default(),
                    cache: cache.as_deref(),
                }))
            } else {
                let target = source.texture.iter().find(|t| Some(&t.name) == p.target.as_ref()).unwrap();
                let blend = match p.blend {
                    Blend::None => None,
                    Blend::Add => Some(BlendState {
                        color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                        alpha: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                    }),
                    Blend::Over => Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                };
                Pipeline::Render(d.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some(names[1]),
                    layout: Some(&whole),
                    vertex: VertexState { module: &module, entry_point: names[0], buffers: &[], compilation_options: Default::default() },
                    fragment: Some(FragmentState {
                        module: &module,
                        entry_point: names[1],
                        targets: &[Some(ColorTargetState { format: format(&target.format)?, blend, write_mask: ColorWrites::ALL })],
                        compilation_options: Default::default(),
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview: None,
                    cache: cache.as_deref(),
                }))
            };
            let numbers = [BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }];
            let frame = d.create_bind_group(&BindGroupDescriptor {
                label: Some("Scene frame"),
                layout: &frame_layout,
                entries: if frame { &numbers } else { &[] },
            });
            let turns = source
                .texture
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    t.keep && (p.target.as_ref() == Some(&t.name) || list.iter().any(|u| u.name.strip_suffix("_next") == Some(&t.name)))
                })
                .map(|(i, _)| i)
                .collect();
            passes.push(Pass { pipeline, frame, uses: list, layout, groups: HashMap::new(), turns });
        }
        for Use { name, .. } in &background {
            ensure!(known(name) && !name.ends_with("_next"), "the background uses {name:?}, which the scene does not have");
        }
        let sampler = |mode| {
            d.create_sampler(&SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        };
        Ok(Self {
            buffers: source
                .buffer
                .iter()
                .map(|b| {
                    d.create_buffer(&BufferDescriptor {
                        label: Some(&b.name),
                        size: b.size,
                        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                })
                .collect(),
            source: source.clone(),
            textures,
            passes,
            smooth: sampler(AddressMode::ClampToEdge),
            repeating: sampler(AddressMode::Repeat),
            background,
            background_groups: HashMap::new(),
            last: None,
            started: false,
        })
    }
    /// Seconds since the last frame, 0 for the first and after a jump.
    pub fn elapsed(&mut self, time: f32) -> f32 {
        let dt = self.last.replace(time).map_or(0., |last| time - last);
        if (0.0..=0.5).contains(&dt) {
            dt.min(0.1)
        } else {
            0.
        }
    }
    /// Makes the textures, and again those that follow the screen when its size changed.
    fn resize(&mut self, d: &Device, q: &Queue, screen: [u32; 2]) {
        let mut changed = false;
        for t in &mut self.textures {
            let picture = t.picture.take();
            let size = match (&picture, t.source.size, t.source.scale) {
                (Some(p), ..) => [p.width(), p.height()],
                (None, Some(size), _) => size,
                (None, None, Some(scale)) => screen.map(|v| ((v as f32 * scale).ceil() as u32).clamp(1, 8192)),
                _ => t.size,
            };
            if t.size == size {
                continue;
            }
            changed = true;
            t.size = size;
            t.front = 0;
            let extent = Extent3d { width: size[0], height: size[1], depth_or_array_layers: t.source.depth.unwrap_or(1) };
            let dimension = if t.source.depth.is_some() { TextureDimension::D3 } else { TextureDimension::D2 };
            let make = |format, usage| {
                d.create_texture(&TextureDescriptor {
                    label: Some(&t.source.name),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension,
                    format,
                    usage,
                    view_formats: &[],
                })
            };
            if let Some(picture) = picture {
                let texture = make(TextureFormat::Rgba8Unorm, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
                q.write_texture(
                    texture.as_image_copy(),
                    picture.as_raw(),
                    ImageDataLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: None },
                    extent,
                );
                t.views = vec![texture.create_view(&Default::default())];
                continue;
            }
            let written = format!("{}_next", t.source.name);
            let stored = self.passes.iter().any(|p| p.uses.iter().any(|u| u.name == written));
            let mut usage = TextureUsages::TEXTURE_BINDING;
            if t.source.depth.is_none() {
                usage |= TextureUsages::RENDER_ATTACHMENT;
            }
            if stored {
                usage |= TextureUsages::STORAGE_BINDING;
            }
            let format = format(&t.source.format).unwrap();
            t.views = (0..1 + t.source.keep as usize).map(|_| make(format, usage).create_view(&Default::default())).collect();
        }
        if changed {
            self.passes.iter_mut().for_each(|p| p.groups.clear());
            self.background_groups.clear();
        }
    }
    fn halves(&self) -> u32 {
        self.textures.iter().enumerate().map(|(i, t)| (t.front as u32) << i).sum()
    }
    fn group(&self, d: &Device, layout: &BindGroupLayout, uses: &[Use]) -> BindGroup {
        let entries: Vec<_> = uses
            .iter()
            .map(|Use { binding, name, .. }| {
                let resource = match name.as_str() {
                    "linear" => BindingResource::Sampler(&self.smooth),
                    "tiled" => BindingResource::Sampler(&self.repeating),
                    _ => {
                        if let Some(i) = self.source.buffer.iter().position(|b| b.name == name.strip_suffix("_read").unwrap_or(name)) {
                            self.buffers[i].as_entire_binding()
                        } else if let Some(t) = self.textures.iter().find(|t| t.source.name == *name) {
                            BindingResource::TextureView(&t.views[t.front])
                        } else {
                            let base = name.strip_suffix("_next");
                            let t = self.textures.iter().find(|t| Some(t.source.name.as_str()) == base).unwrap();
                            BindingResource::TextureView(&t.views[(t.front + 1) % t.views.len()])
                        }
                    }
                };
                BindGroupEntry { binding: *binding, resource }
            })
            .collect();
        d.create_bind_group(&BindGroupDescriptor { label: Some("Scene"), layout, entries: &entries })
    }
    pub fn run(&mut self, d: &Device, q: &Queue, enc: &mut CommandEncoder, size: [u32; 2]) {
        self.resize(d, q, size);
        for i in 0..self.passes.len() {
            let p = self.source.pass[i].clone();
            if p.once && self.started {
                continue;
            }
            for _ in 0..p.repeat {
                let key = self.halves();
                if !self.passes[i].groups.contains_key(&key) {
                    let group = self.group(d, &self.passes[i].layout, &self.passes[i].uses);
                    self.passes[i].groups.insert(key, group);
                }
                let pass = &self.passes[i];
                match &pass.pipeline {
                    Pipeline::Compute(pipeline) => {
                        let mut c = enc.begin_compute_pass(&ComputePassDescriptor { label: p.compute.as_deref(), timestamp_writes: None });
                        c.set_pipeline(pipeline);
                        c.set_bind_group(0, &pass.frame, &[]);
                        c.set_bind_group(1, &pass.groups[&key], &[]);
                        let [x, y, z] = p.groups.unwrap_or([1; 3]);
                        c.dispatch_workgroups(x, y, z);
                    }
                    Pipeline::Render(pipeline) => {
                        let t = self.textures.iter().find(|t| Some(&t.source.name) == p.target.as_ref()).unwrap();
                        let load = if p.load { LoadOp::Load } else { LoadOp::Clear(Color::TRANSPARENT) };
                        let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                            label: p.fragment.as_deref(),
                            color_attachments: &[Some(RenderPassColorAttachment {
                                view: &t.views[(t.front + 1) % t.views.len()],
                                resolve_target: None,
                                ops: Operations { load, store: StoreOp::Store },
                            })],
                            ..Default::default()
                        });
                        r.set_pipeline(pipeline);
                        r.set_bind_group(0, &pass.frame, &[]);
                        r.set_bind_group(1, &pass.groups[&key], &[]);
                        r.draw(0..p.vertices.unwrap_or(3), 0..p.instances);
                    }
                }
                for t in self.passes[i].turns.clone() {
                    self.textures[t].front = 1 - self.textures[t].front;
                }
            }
        }
        self.started = true;
    }
    /// What the background's pipeline reads of this scene; call after `run`.
    pub fn prepare_background(&mut self, d: &Device, pipeline: &RenderPipeline) {
        let key = self.halves();
        if !self.background.is_empty() && !self.background_groups.contains_key(&key) {
            let group = self.group(d, &pipeline.get_bind_group_layout(1), &self.background);
            self.background_groups.insert(key, group);
        }
    }
    pub fn background(&self) -> Option<&BindGroup> {
        self.background_groups.get(&self.halves())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(text: &str) -> Result<Source> {
        toml::from_str::<Source>(text)?.compile()
    }
    #[test]
    fn mistakes_are_named() {
        let bad = |text: &str| format!("{:#}", source(text).err().unwrap());
        assert!(bad("shader='a'\n[[pass]]\nfragment='f'").contains("missing target"));
        assert!(bad("shader='a'\n[[pass]]\nfragment='f'\ntarget='x'").contains("no texture"));
        assert!(bad("shader='a'\n[[texture]]\nname='x'").contains("one of source, size and scale"));
        assert!(bad("shader='a'\n[[texture]]\nname='x'\nscale=1\nformat='png'").contains("format"));
        assert!(bad("shader='a'\n[[buffer]]\nname='x'\nsize=5").contains("size"));
        assert!(bad("shader='a'\n[[buffer]]\nname='x'\nsize=4\n[[texture]]\nname='x'\nscale=1").contains("twice"));
        assert!(source("shader='a'\n[[texture]]\nname='x'\nscale=1\n[[pass]]\nfragment='f'\ntarget='x'").is_ok());
    }
    #[test]
    fn a_pass_gets_only_what_it_uses() {
        let code = code(
            "@group(1) @binding(0) var<storage,read_write> drops:array<f32>;
            @group(1) @binding(1) var pool:texture_2d<f32>;
            fn deep() { drops[0]=frame.time; }
            @compute @workgroup_size(1) fn a() { deep(); }
            @compute @workgroup_size(1) fn b() { drops[1]=textureLoad(pool,vec2i(0),0).x; }",
        );
        let found = uses(&code).unwrap();
        let names = |entry: &str| found[entry].1.iter().map(|u| u.name.as_str()).collect::<Vec<_>>();
        assert_eq!((found["a"].0, names("a")), (true, vec!["drops"]));
        assert_eq!((found["b"].0, names("b")), (false, vec!["drops", "pool"]));
    }
}
