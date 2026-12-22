use serde::{Deserialize, Serialize};
use wgpu::{util::DeviceExt, *};

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Settings {
    pub ranges: [[f32; 2]; 3],
    pub edge: f32,
    #[serde(default)]
    pub projectm: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            ranges: [[0., 1.]; 3],
            edge: 0.,
            projectm: false,
        }
    }
}
pub const FIELDS: [(&str, &str, f32); 7] = [
    ("b1n", "blur1_min", 0.),
    ("b1x", "blur1_max", 1.),
    ("b2n", "blur2_min", 0.),
    ("b2x", "blur2_max", 1.),
    ("b3n", "blur3_min", 0.),
    ("b3x", "blur3_max", 1.),
    ("b1ed", "blur1_edge_darken", 0.25),
];
pub struct Controls([Option<usize>; 7]);
impl Controls {
    pub fn new(names: &[String]) -> Self {
        Self(FIELDS.map(|(_, key, _)| names.iter().position(|v| v.strip_prefix("m_") == Some(key))))
    }
    pub fn values(&self, settings: Settings, vars: &[f32]) -> [f32; 8] {
        let mut v = [0.; 8];
        v[..6].copy_from_slice(settings.ranges.as_flattened());
        v[6] = settings.edge;
        if settings.projectm {
            for (dst, slot) in v.iter_mut().zip(self.0) {
                if let Some(i) = slot {
                    *dst = vars[i];
                }
            }
            // BlurTexture::GetSafeBlurMinMaxValues nests successive intervals.
            // Both bounds collapse to the same endpoint for very small ranges
            // in 569b46e. The shader handles zero width without dividing by zero.
            for i in [0, 2, 4] {
                if i > 0 {
                    v[i] = v[i].max(v[i - 2]);
                    v[i + 1] = v[i + 1].min(v[i - 1]);
                }
                if v[i + 1] - v[i] < 0.1 {
                    v[i] = (v[i] + v[i + 1]) * 0.5 - 0.05;
                    v[i + 1] = v[i];
                }
            }
        }
        v
    }
}
struct Level {
    temp: TextureView,
    output: TextureView,
    horizontal: Vec<BindGroup>,
    vertical: BindGroup,
}
pub struct Chain {
    pipeline: RenderPipeline,
    levels: Vec<Level>,
}
impl Chain {
    pub fn new(
        d: &Device,
        views: &[TextureView; 2],
        size: [u32; 2],
        depth: usize,
        settings: Settings,
        frame: &Buffer,
    ) -> Self {
        let format = if settings.projectm {
            TextureFormat::Rgba8Unorm
        } else {
            crate::post::HDR
        };
        let shader = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("MilkDrop blur"),
            source: ShaderSource::Wgsl(
                format!("{}{}", crate::HEADER, include_str!("milk_blur.wgsl")).into(),
            ),
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("MilkDrop blur"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: "blur_vs",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: "fs",
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let bind = |view: &TextureView, params: [f32; 4]| {
            let uniform = d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&params),
                usage: BufferUsages::UNIFORM,
            });
            d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: frame.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::TextureView(view),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&sampler),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            })
        };
        let texture = |width, height| {
            d.create_texture(&TextureDescriptor {
                label: Some("MilkDrop blur level"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let mut levels: Vec<Level> = Vec::new();
        let [mut w, mut h] = size;
        for i in 0..depth {
            let (temp, output) = if settings.projectm {
                let [tw, th] = next_size(&mut w, &mut h, true);
                let [ow, oh] = next_size(&mut w, &mut h, i == 0);
                (texture(tw, th), texture(ow, oh))
            } else {
                w = w.div_ceil(2);
                let temp = texture(w, h);
                h = h.div_ceil(2);
                (temp, texture(w, h))
            };
            let params = [if settings.projectm { -1. } else { 0. }, i as f32, 0., 0.];
            let horizontal = match levels.last() {
                None => views.iter().map(|view| bind(view, params)).collect(),
                Some(prev) => vec![bind(&prev.output, params)],
            };
            let [lo, hi] = settings.ranges[i];
            let edge = if i == 0 {
                settings.edge.clamp(0., 1.)
            } else {
                0.
            };
            let vertical = bind(
                &temp,
                [
                    if settings.projectm { 2. } else { 1. },
                    if settings.projectm {
                        i as f32
                    } else {
                        lo.min(hi)
                    },
                    lo.max(hi),
                    edge,
                ],
            );
            levels.push(Level {
                temp,
                output,
                horizontal,
                vertical,
            });
        }
        Self { pipeline, levels }
    }
    pub fn view(&self, i: usize) -> &TextureView {
        &self.levels[i].output
    }
    pub fn render(&self, enc: &mut CommandEncoder, index: usize) {
        for (i, level) in self.levels.iter().enumerate() {
            let horizontal = &level.horizontal[if i == 0 { index } else { 0 }];
            for (output, group) in [(&level.temp, horizontal), (&level.output, &level.vertical)] {
                let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("MilkDrop blur"),
                    color_attachments: &[Some(crate::attachment(output))],
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

// BlurTexture::AllocateTextures halves both axes for passes 0, 1, 2 and 4.
// The next pass uses the unaligned dimensions.
fn next_size(w: &mut u32, h: &mut u32, halve: bool) -> [u32; 2] {
    if halve {
        *w = (*w / 2).max(16);
        *h = (*h / 2).max(16);
    }
    [((*w + 3) / 16) * 16, ((*h + 3) / 4) * 4]
}
#[test]
fn projectm_blur_chain_dimensions() {
    let (mut w, mut h) = (640, 360);
    let sizes =
        [true, true, true, false, true, false].map(|halve| next_size(&mut w, &mut h, halve));
    assert_eq!(
        sizes,
        [
            [320, 180],
            [160, 92],
            [80, 48],
            [80, 48],
            [32, 24],
            [32, 24]
        ]
    );
}

#[test]
fn nested_ranges_follow_frame_overrides() {
    let c = Controls::new(&["m_blur1_min".into(), "m_blur1_edge_darken".into()]);
    let s = Settings {
        ranges: [[0., 0.9], [0., 0.8], [0.2, 1.]],
        projectm: true,
        edge: 0.25,
    };
    assert_eq!(
        c.values(s, &[0.15, 0.5]),
        [0.15, 0.9, 0.15, 0.8, 0.2, 0.8, 0.5, 0.]
    );
    let v = c.values(s, &[0.9, 0.5]);
    assert!(v.iter().all(|v| v.is_finite()));
    assert_eq!(v[0], v[1]);
}
