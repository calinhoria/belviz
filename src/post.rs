use crate::{
    attachment,
    expr::{Expr, Inputs},
    Value,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use wgpu::*;

pub const HDR: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub bloom: Option<Value>,
    pub bloom_threshold: Option<Value>,
    pub bloom_radius: Option<Value>,
    pub blur: Option<Value>,
    pub chromatic_aberration: Option<Value>,
    pub vignette: Option<Value>,
    pub exposure: Option<Value>,
    pub contrast: Option<Value>,
    pub saturation: Option<Value>,
    pub gamma: Option<Value>,
    pub gain: Option<[Value; 3]>,
}
#[derive(Clone)]
pub struct Config([Expr; 13]);
impl Source {
    pub fn compile(self, names: &[String]) -> Result<Config> {
        let p = |v: Option<Value>, d| v.unwrap_or(Value::Number(d)).compile(names);
        let [r, g, b] = self.gain.unwrap_or_else(|| [1.; 3].map(Value::Number));
        Ok(Config([
            p(self.bloom, 0.)?,
            p(self.bloom_threshold, 0.65)?,
            p(self.bloom_radius, 8.)?,
            p(self.blur, 0.)?,
            p(self.chromatic_aberration, 0.)?,
            p(self.vignette, 0.)?,
            p(self.exposure, 0.)?,
            p(self.contrast, 1.)?,
            p(self.saturation, 1.)?,
            p(self.gamma, 1.)?,
            r.compile(names)?,
            g.compile(names)?,
            b.compile(names)?,
        ]))
    }
}
struct Targets {
    size: [u32; 2],
    scene: TextureView,
    bloom: [TextureView; 2],
    blur: TextureView,
    groups: [BindGroup; 5],
}
pub struct Post {
    config: Config,
    uniform: Buffer,
    sampler: Sampler,
    pipelines: [RenderPipeline; 5],
    targets: Option<Targets>,
    glow: bool,
    soften: bool,
}
impl Post {
    pub fn new(d: &Device, format: TextureFormat, config: &Config) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Post effects"),
            source: ShaderSource::Wgsl(
                format!(
                    "{}\n{}",
                    include_str!("post.wgsl"),
                    include_str!("fps.wgsl")
                )
                .into(),
            ),
        });
        let make = |entry: &'static str| {
            let output = match entry {
                "composite" => format,
                "bloom_x" | "bloom_y" => crate::effects::glow_format(d),
                _ => HDR,
            };
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: "vs",
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: entry,
                    targets: &[Some(output.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: crate::shader_cache::of(d).as_deref(),
            })
        };
        let entries = ["bloom_x", "bloom_y", "blur_x", "blur_y", "composite"];
        let pipelines = crate::platform::scope(|s| {
            entries
                .map(|entry| {
                    let make = &make;
                    s.spawn(move || make(entry))
                })
                .map(|thread| crate::done(Some(thread)).unwrap())
        });
        let uniform = d.create_buffer(&BufferDescriptor {
            label: Some("Post parameters"),
            size: 64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self {
            config: config.clone(),
            uniform,
            sampler,
            pipelines,
            targets: None,
            glow: false,
            soften: false,
        }
    }
    pub fn update(&mut self, config: &Config) {
        self.config = config.clone();
    }
    fn allocate(&self, d: &Device, size: [u32; 2]) -> Targets {
        let texture = |div, format| {
            d.create_texture(&TextureDescriptor {
                label: Some("Post HDR"),
                size: Extent3d {
                    width: size[0].div_ceil(div),
                    height: size[1].div_ceil(div),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let scene = texture(1, HDR);
        let glow = crate::effects::glow_format(d);
        let bloom = [texture(2, glow), texture(2, glow)];
        let blur = texture(1, HDR);
        let groups = std::array::from_fn(|i| {
            let input = [&scene, &bloom[0], &scene, &blur, &scene][i];
            let entries = [
                BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(input),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(&bloom[1]),
                },
            ];
            d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.pipelines[i.min(4)].get_bind_group_layout(0),
                entries: &entries[..if i >= 4 { 4 } else { 3 }],
            })
        });
        Targets {
            size,
            scene,
            bloom,
            blur,
            groups,
        }
    }
    pub fn prepare(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        inputs: &Inputs,
        hud: [f32; 2],
    ) -> &TextureView {
        let mut data = [0f32; 16];
        for (x, e) in data.iter_mut().zip(&self.config.0) {
            *x = e.eval(inputs).clamp(-100., 100.);
        }
        self.glow = data[0] > 0.;
        self.soften = data[3] > 0.;
        data[14..].copy_from_slice(&hud);
        q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        if self.targets.as_ref().map(|t| t.size) != Some(size) {
            self.targets = Some(self.allocate(d, size));
        }
        &self.targets.as_ref().unwrap().scene
    }
    pub fn finish(&self, enc: &mut CommandEncoder, target: &TextureView) {
        let t = self.targets.as_ref().unwrap();
        let mut run = |i: usize, out: &TextureView| {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(attachment(out))],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines[i.min(4)]);
            pass.set_bind_group(0, &t.groups[i], &[]);
            pass.draw(0..3, 0..1);
        };
        if self.glow {
            run(0, &t.bloom[0]);
            run(1, &t.bloom[1]);
        }
        if self.soften {
            run(2, &t.blur);
            run(3, &t.scene);
        }
        run(4, target);
    }
}
