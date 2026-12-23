//! Optional foreground shader drawn after media layers.
//! The preset supplies `fn foreground(uv: vec2f) -> vec4f` returning a
//! premultiplied RGBA overlay. Helpers expose the previous overlay and the
//! alpha mask of the media layer.
//! An optional `fn foreground_present(state: vec4f, uv: vec2f) -> vec4f` turns
//! the stored state into the displayed premultiplied colour. Without it the
//! state is displayed as is. With it, the state may hold any data (for example
//! permanent deposits), and `fg_prev` inside present reads the fresh state.
//!
//! To keep it cheap: `areas` are the only parts of the screen it runs on, an optional
//! `fn foreground_soft(uv: vec2f) -> vec4f` is drawn four times smaller and blended on top,
//! and `sprites` small things are placed by `sprite(i)` and coloured by `sprite_light()`.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use crate::cover::{Palette, INKS};
use image::RgbaImage;
use std::{path::Path, sync::Arc};
use wgpu::*;

const HELPER: &str = r#"
@group(0) @binding(1) var fg_prev_tex: texture_2d<f32>;
@group(0) @binding(2) var fg_media_tex: texture_2d<f32>;
@group(0) @binding(3) var fg_sampler: sampler;
@group(0) @binding(4) var fg_user_tex: texture_2d<f32>;
fn fg_prev(p: vec2f) -> vec4f {
    return textureSampleLevel(fg_prev_tex, fg_sampler, clamp(p, vec2f(0.0), vec2f(0.99999)), 0.0);
}
fn fg_media(p: vec2f) -> f32 {
    return textureSampleLevel(fg_media_tex, fg_sampler, clamp(p, vec2f(0.0), vec2f(0.99999)), 0.0).a;
}
fn fg_tex(p: vec2f) -> vec4f {
    return textureSampleLevel(fg_user_tex, fg_sampler, clamp(p, vec2f(0.0), vec2f(1.0)), 0.0);
}
@group(0) @binding(5) var fg_cover_now: texture_2d<f32>;
@group(0) @binding(6) var fg_cover_old: texture_2d<f32>;
@group(0) @binding(7) var fg_ink_tex: texture_2d<f32>;
fn fg_cover_of(t: texture_2d<f32>, p: vec2f, wide: f32) -> vec3f {
    let level = log2(max(wide * f32(textureDimensions(t).x), 1.));
    return textureSampleLevel(t, fg_sampler, clamp(p, vec2f(0.0), vec2f(1.0)), level).rgb;
}
/// The song's cover, a square, in linear colours; `wide` is the part of it that is averaged,
/// 0 for a sharp picture. A new song's cover fades in.
fn fg_cover(p: vec2f, wide: f32) -> vec3f {
    let fade = textureLoad(fg_ink_tex, vec2i(6, 0), 0).a;
    let now = fg_cover_of(fg_cover_now, p, wide);
    if (fade > 0.998) { return now; }
    return mix(fg_cover_of(fg_cover_old, p, wide), now, fade);
}
/// The cover's main colours, 0 to 5, the most striking first: `fg_ink` can be read on black,
/// `fg_own` is as the cover has it. Its w is how much of the cover it takes, and of `fg_own`
/// how far down it lies.
fn fg_ink(i: u32) -> vec4f { return textureLoad(fg_ink_tex, vec2i(i32(min(i, 5u)), 0), 0); }
fn fg_own(i: u32) -> vec4f { return textureLoad(fg_ink_tex, vec2i(i32(min(i, 5u)), 1), 0); }
fn fg_light() -> vec3f { return textureLoad(fg_ink_tex, vec2i(7, 0), 0).rgb; }
"#;
pub(crate) const COMPOSITE: &str = r#"
@group(0) @binding(0) var fg_out_tex: texture_2d<f32>;
@group(0) @binding(1) var fg_sampler: sampler;
struct Vertex { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let pos = q * vec2f(4., -4.) + vec2f(-1., 1.);
    return Vertex(vec4f(pos, 0., 1.), q * 2.0);
}
@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    return textureSampleLevel(fg_out_tex, fg_sampler, v.uv, 0.0);
}
"#;
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub shader: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    /// The picture of a song without a cover, for a shader with `fg_cover` or `fg_ink`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Drawn this many times smaller than the screen and enlarged, 1 to 8: for soft light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coarse: Option<u32>,
    /// The only parts of the screen it runs on: left, top, right and bottom, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub areas: Option<Vec<[f32; 4]>>,
    /// The same for `foreground_soft`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft_areas: Option<Vec<[f32; 4]>>,
    /// How many times `sprite(i)` is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprites: Option<u32>,
    /// Place among the components, as theirs; without it, over everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<i32>,
}
#[derive(Clone)]
pub struct Config {
    shader: String,
    texture: Option<String>,
    cover: Option<String>,
    coarse: u32,
    areas: Vec<[f32; 4]>,
    soft_areas: Vec<[f32; 4]>,
    sprites: u32,
    /// How many components are drawn before it; without it, all.
    place: Option<usize>,
    /// The function that draws it.
    entry: &'static str,
}
type Files<'a> = (Option<&'a str>, Option<&'a str>);
type Parts<'a> = (&'a str, Files<'a>, u32, String);
impl Config {
    /// What a running layer cannot change.
    pub fn parts(&self) -> Parts<'_> {
        let rest = format!(
            "{:?}{:?}{}{:?}",
            self.areas, self.soft_areas, self.sprites, self.place
        );
        (
            &self.shader,
            (self.texture.as_deref(), self.cover.as_deref()),
            self.coarse,
            rest,
        )
    }
    /// The soft part as a layer of its own.
    fn soft(&self) -> Option<Self> {
        let soft = self.entry == "foreground" && self.shader.contains("fn foreground_soft(");
        soft.then(|| Self {
            coarse: SOFT,
            areas: self.soft_areas.clone(),
            soft_areas: vec![],
            sprites: 0,
            entry: "foreground_soft",
            ..self.clone()
        })
    }
}
/// How much smaller `foreground_soft` is drawn.
const SOFT: u32 = 4;
/// The most areas and sprites.
const AREAS: usize = 8;
const SPRITES: u32 = 4096;
impl Source {
    pub fn compile(self, place: Option<usize>) -> Result<Config> {
        ensure!(
            self.shader.len() <= 32768 && !self.shader.contains('\0'),
            "foreground shader too large or binary"
        );
        ensure!(
            self.shader.contains("fn foreground("),
            "foreground shader must define fn foreground(uv: vec2f) -> vec4f"
        );
        for texture in [&self.texture, &self.cover].into_iter().flatten() {
            ensure!(
                !texture.is_empty() && texture.len() <= 1024 && !texture.contains('\0'),
                "invalid foreground texture path"
            );
        }
        let coarse = self.coarse.unwrap_or(1);
        ensure!((1..=8).contains(&coarse), "foreground coarse must be 1..8");
        let areas = self.areas.unwrap_or_default();
        let soft_areas = self.soft_areas.unwrap_or_default();
        ensure!(
            areas.len().max(soft_areas.len()) <= AREAS,
            "maximum {AREAS} foreground areas"
        );
        for [l, t, r, b] in areas.iter().chain(&soft_areas) {
            ensure!(
                0. <= *l && l < r && *r <= 1. && 0. <= *t && t < b && *b <= 1.,
                "a foreground area is [left, top, right, bottom], each from 0 to 1"
            );
        }
        let sprites = self.sprites.unwrap_or(0);
        ensure!(sprites <= SPRITES, "maximum {SPRITES} foreground sprites");
        ensure!(
            sprites == 0
                || ["fn sprite(", "fn sprite_light("]
                    .iter()
                    .all(|f| self.shader.contains(f)),
            "foreground sprites need fn sprite(i: u32) -> Sprite and fn sprite_light(c: vec2f, uv: vec2f, a: vec4f, b: vec4f) -> vec4f"
        );
        Ok(Config {
            shader: self.shader,
            texture: self.texture,
            cover: self.cover,
            coarse,
            areas,
            soft_areas,
            sprites,
            place,
            entry: "foreground",
        })
    }
}

struct History {
    size: [u32; 2],
    views: [TextureView; 2],
    read: usize,
    clear: bool,
}
pub(crate) fn code(config: &Config) -> String {
    let has_present = presents(config);
    let present_fs = if has_present {
        "@fragment fn present_fs(@builtin(position) p: vec4f) -> @location(0) vec4f { let uv=p.xy/frame.size; return foreground_present(fg_prev(uv), uv); }\n"
    } else {
        ""
    };
    let (sprite, sprites) = if config.shader.contains("fn sprite(") {
        (crate::effects::SPRITE, SPRITE_CODE)
    } else {
        ("", "")
    };
    let entry = config.entry;
    let size = if config.coarse > 1 {
        "vec2f(textureDimensions(fg_prev_tex))"
    } else {
        "frame.size"
    };
    format!(
        "{}{HELPER}{sprite}\n{}\n@fragment fn foreground_fs(@builtin(position) p: vec4f) -> @location(0) vec4f {{ let uv=p.xy/{size}; return {entry}(uv); }}\n{present_fs}{sprites}",
        crate::HEADER, config.shader
    )
}
fn presents(config: &Config) -> bool {
    config.entry == "foreground" && config.shader.contains("fn foreground_present(")
}
/// `at` is a place on the screen, 0 to 1 from the top left; `up` and `wide` are in heights
/// of the screen.
const SPRITE_CODE: &str = r#"
struct SpriteOut { @builtin(position) pos: vec4f, @location(0) c: vec2f, @location(1) @interpolate(flat) a: vec4f, @location(2) @interpolate(flat) b: vec4f }
@vertex fn sprite_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> SpriteOut {
    let s = sprite(i);
    let c = vec2f(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
    let right = normalize(vec2f(s.up.y, -s.up.x)) * s.wide;
    let uv = s.at + (c.x * right + c.y * s.up) * vec2f(frame.size.y / frame.size.x, 1.);
    return SpriteOut(vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.), c, s.a, s.b);
}
@fragment fn sprite_fs(in: SpriteOut) -> @location(0) vec4f {
    return sprite_light(in.c, in.pos.xy / frame.size, in.a, in.b);
}
"#;
/// Draw in each area, or everywhere without any.
fn draw_areas(pass: &mut RenderPass, areas: &[[f32; 4]], size: [u32; 2]) {
    if areas.is_empty() {
        pass.draw(0..3, 0..1);
        return;
    }
    let pixel = |v: f32, n: u32| ((v * n as f32).round() as u32).min(n);
    for [l, t, r, b] in areas {
        let (x, y) = (pixel(*l, size[0]), pixel(*t, size[1]));
        let (w, h) = (pixel(*r, size[0]) - x, pixel(*b, size[1]) - y);
        if w > 0 && h > 0 {
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..3, 0..1);
        }
    }
    pass.set_scissor_rect(0, 0, size[0], size[1]);
}
pub struct Layer {
    pub place: Option<usize>,
    soft: Option<Box<Layer>>,
    areas: Vec<[f32; 4]>,
    size: [u32; 2],
    sprites: Option<(RenderPipeline, u32)>,
    /// What the sprites read, when that is not what `group` holds.
    inputs: Option<BindGroup>,
    coarse: u32,
    /// Whether the shader looks at the images and text.
    pub wants_media: bool,
    /// Without a past to keep it is drawn right onto the picture.
    direct: bool,
    compute: RenderPipeline,
    present: Option<RenderPipeline>,
    composite: RenderPipeline,
    compute_layout: BindGroupLayout,
    composite_layout: BindGroupLayout,
    sampler: Sampler,
    zero_mask: TextureView,
    user_texture: Texture,
    user_view: TextureView,
    user_size: [u32; 2],
    pending_texture: Option<Vec<u8>>,
    history: Option<History>,
    /// What `paint` draws with.
    group: Option<BindGroup>,
    cover: Cover,
}
/// The song's cover and its colours, and those of the song before while they fade.
struct Cover {
    wanted: bool,
    fallback: Option<Arc<RgbaImage>>,
    picture: Option<Arc<RgbaImage>>,
    palette: Palette,
    before: Palette,
    /// Waits for `prepare` to go to the graphics chip.
    fresh: bool,
    fade: f32,
    now: TextureView,
    old: TextureView,
    inks: TextureView,
    inks_texture: Texture,
}
/// Frames that a cover takes to fade in.
const FADE: f32 = 40.;
/// The largest side of a cover.
const COVER: u32 = 1024;
impl Cover {
    fn new(d: &Device, config: &Config, root: &Path) -> Result<Self> {
        let wanted = ["fg_cover", "fg_ink", "fg_own", "fg_light"]
            .iter()
            .any(|f| config.shader.contains(f));
        let read = |name: &String| -> Result<_> {
            let path = root.join(name);
            let bytes = crate::platform::files::read(&path);
            let image = bytes.map_err(Into::into).and_then(|b| crate::media::decode(&b));
            Ok(Arc::new(image.with_context(|| path.display().to_string())?))
        };
        let fallback = config.cover.as_ref().filter(|_| wanted).map(read);
        let blank = Self::texture(d, "No cover", [1, 1], 1).create_view(&Default::default());
        let again = Self::texture(d, "No cover", [1, 1], 1).create_view(&Default::default());
        let inks_texture = Self::texture(d, "Cover colours", [8, 2], 1);
        Ok(Self {
            wanted,
            fallback: fallback.transpose()?,
            picture: None,
            palette: Palette::default(),
            before: Palette::default(),
            fresh: true,
            fade: 1.,
            now: blank,
            old: again,
            inks: inks_texture.create_view(&Default::default()),
            inks_texture,
        })
    }
    fn texture(d: &Device, label: &str, [width, height]: [u32; 2], levels: u32) -> Texture {
        d.create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }
    fn write(q: &Queue, texture: &Texture, level: u32, [width, height]: [u32; 2], data: &[u8]) {
        q.write_texture(
            ImageCopyTexture {
                mip_level: level,
                ..texture.as_image_copy()
            },
            data,
            ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: None,
            },
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    fn set(&mut self, picture: Option<Arc<RgbaImage>>, palette: &Palette) {
        if !self.wanted || (self.picture.is_some() && self.picture == picture) {
            return;
        }
        // Nothing to fade from before the first one.
        self.fade = if self.picture.is_some() { 0. } else { 1. };
        self.before = std::mem::replace(&mut self.palette, palette.clone());
        self.picture = picture;
        self.fresh = true;
    }
    fn prepare(&mut self, d: &Device, q: &Queue) {
        if !self.wanted {
            return;
        }
        if std::mem::take(&mut self.fresh) {
            if let Some(picture) = &self.picture {
                let mut image = crate::media::middle(picture);
                if image.width() > COVER {
                    image = Arc::new(image::imageops::thumbnail(&*image, COVER, COVER));
                }
                let mut levels = vec![];
                levels.extend(crate::media::smaller(&image));
                let size = |i: &RgbaImage| [i.width(), i.height()];
                let count = 1 + levels.len() as u32;
                let texture = Self::texture(d, "Cover", size(&image), count);
                Self::write(q, &texture, 0, size(&image), &image);
                for (i, level) in levels.iter().enumerate() {
                    Self::write(q, &texture, i as u32 + 1, size(level), level);
                }
                let view = texture.create_view(&Default::default());
                self.old = std::mem::replace(&mut self.now, view);
            }
        } else if self.fade >= 1. {
            return;
        } else {
            self.fade = (self.fade + 1. / FADE).min(1.);
        }
        let t = self.fade * self.fade * (3. - 2. * self.fade);
        let p = self.before.mix(&self.palette, t);
        let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        // The texture holds sRGB, as pictures do.
        let color = |c: [f32; 3], a: f32| {
            let [r, g, b] = c.map(|v| {
                byte(if v <= 0.0031308 {
                    v * 12.92
                } else {
                    1.055 * v.powf(1. / 2.4) - 0.055
                })
            });
            [r, g, b, byte(a)]
        };
        let mut data = [[0u8; 4]; 16];
        for i in 0..INKS {
            data[i] = color(p.ink[i], p.share[i]);
            data[8 + i] = color(p.own[i], p.place[i]);
        }
        data[6] = [0, 0, 0, byte(t)];
        data[7] = color(p.light, 1.);
        Self::write(q, &self.inks_texture, 0, [8, 2], &data.concat());
    }
}
impl Layer {
    pub fn new(d: &Device, format: TextureFormat, config: &Config, root: &Path) -> Result<Self> {
        let soft = config.soft();
        let soft = soft.map(|soft| Self::new(d, format, &soft, root).map(Box::new));
        let has_present = presents(config);
        let direct = config.coarse == 1 && !has_present && !config.shader.contains("fg_prev");
        let code = code(config);
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Foreground"),
            source: ShaderSource::Wgsl(code.into()),
        });
        let compute_layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Foreground inputs"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 3,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 4,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 5,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 6,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 7,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let compute_pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Foreground compute layout"),
            bind_group_layouts: &[&compute_layout],
            push_constant_ranges: &[],
        });
        let compute = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Foreground compute"),
            layout: Some(&compute_pipeline_layout),
            vertex: VertexState {
                module: &module,
                entry_point: "vs",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: "foreground_fs",
                targets: &[Some(if direct {
                    ColorTargetState {
                        format,
                        blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    }
                } else {
                    FORMAT.into()
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let sprites = (config.sprites > 0).then(|| {
            let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Foreground sprites"),
                layout: Some(&compute_pipeline_layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: "sprite_vs",
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: "sprite_fs",
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState {
                    topology: PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: crate::shader_cache::of(d).as_deref(),
            });
            (pipeline, config.sprites)
        });
        let present = has_present.then(|| {
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Foreground present"),
                layout: Some(&compute_pipeline_layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: "vs",
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: "present_fs",
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: crate::shader_cache::of(d).as_deref(),
            })
        });
        let comp_module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Foreground composite"),
            source: ShaderSource::Wgsl(COMPOSITE.into()),
        });
        let composite_layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Foreground output"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let composite_pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Foreground composite layout"),
            bind_group_layouts: &[&composite_layout],
            push_constant_ranges: &[],
        });
        let composite = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Foreground composite"),
            layout: Some(&composite_pipeline_layout),
            vertex: VertexState {
                module: &comp_module,
                entry_point: "vs",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &comp_module,
                entry_point: "fs",
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            label: Some("Foreground sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            ..Default::default()
        });
        let zero = d.create_texture(&TextureDescriptor {
            label: Some("Empty media mask"),
            size: Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let (texture_pixels, user_size) = if let Some(name) = &config.texture {
            let path = root.join(name);
            let bytes = crate::platform::files::read(&path).with_context(|| path.display().to_string())?;
            let image = crate::media::decode(&bytes).with_context(|| path.display().to_string())?;
            let size = [image.width(), image.height()];
            (Some(image.into_raw()), size)
        } else {
            (None, [1, 1])
        };
        let user_texture = d.create_texture(&TextureDescriptor {
            label: Some("Foreground texture"),
            size: Extent3d {
                width: user_size[0],
                height: user_size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let user_view = user_texture.create_view(&Default::default());
        Ok(Self {
            place: config.place,
            soft: soft.transpose()?,
            areas: config.areas.clone(),
            size: [0; 2],
            sprites,
            inputs: None,
            coarse: config.coarse,
            wants_media: config.shader.contains("fg_media"),
            direct,
            compute,
            present,
            composite,
            compute_layout,
            composite_layout,
            sampler,
            zero_mask: zero.create_view(&Default::default()),
            user_texture,
            user_view,
            user_size,
            pending_texture: texture_pixels,
            history: None,
            group: None,
            cover: Cover::new(d, config, root)?,
        })
    }
    /// Whether the shader draws with the cover or its colours.
    pub fn wants_cover(&self) -> bool {
        self.cover.wanted
    }
    /// The picture for a song without a cover.
    pub fn fallback_cover(&self) -> Option<Arc<RgbaImage>> {
        self.cover.fallback.clone()
    }
    pub fn set_cover(&mut self, picture: Option<Arc<RgbaImage>>, palette: &Palette) {
        if let Some(soft) = &mut self.soft {
            soft.set_cover(picture.clone(), palette);
        }
        self.cover.set(picture, palette);
    }
    /// Drop the stored state, for example deposits made on the previous cover.
    pub fn reset(&mut self) {
        if let Some(history) = &mut self.history {
            history.clear = true;
        }
        if let Some(soft) = &mut self.soft {
            soft.reset();
        }
    }
    fn ensure_history(&mut self, d: &Device, size: [u32; 2]) {
        if self.history.as_ref().map(|h| h.size) == Some(size) {
            return;
        }
        let make = || {
            d.create_texture(&TextureDescriptor {
                label: Some("Foreground overlay"),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        self.history = Some(History {
            size,
            views: [make(), make()],
            read: 0,
            clear: true,
        });
    }
    /// Draw what the latest `prepare` worked out.
    pub fn paint<'a>(&'a self, pass: &mut RenderPass<'a>) {
        let Some(group) = &self.group else {
            return;
        };
        let pipeline = if self.direct {
            &self.compute
        } else {
            self.present.as_ref().unwrap_or(&self.composite)
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        draw_areas(pass, &self.areas, self.size);
        if let (Some((pipeline, count)), Some(inputs)) = (&self.sprites, &self.inputs) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, inputs, &[]);
            pass.draw(0..4, 0..*count);
        }
        if let Some(soft) = &self.soft {
            soft.paint(pass);
        }
    }
    pub fn prepare(
        &mut self,
        d: &Device,
        q: &Queue,
        enc: &mut CommandEncoder,
        size: [u32; 2],
        uniform: &Buffer,
        mask: Option<&TextureView>,
    ) {
        self.size = size;
        self.cover.prepare(d, q);
        if let Some(soft) = &mut self.soft {
            soft.prepare(d, q, enc, size, uniform, mask);
        }
        if let Some(pixels) = self.pending_texture.take() {
            q.write_texture(
                self.user_texture.as_image_copy(),
                &pixels,
                ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * self.user_size[0]),
                    rows_per_image: None,
                },
                Extent3d {
                    width: self.user_size[0],
                    height: self.user_size[1],
                    depth_or_array_layers: 1,
                },
            );
        }
        if !self.direct {
            self.ensure_history(d, size.map(|v| v.div_ceil(self.coarse)));
        }
        let mask = mask.unwrap_or(&self.zero_mask);
        let inputs = |past: &TextureView| {
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("Foreground inputs"),
                layout: &self.compute_layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(past),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::TextureView(mask),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                    BindGroupEntry {
                        binding: 4,
                        resource: BindingResource::TextureView(&self.user_view),
                    },
                    BindGroupEntry {
                        binding: 5,
                        resource: BindingResource::TextureView(&self.cover.now),
                    },
                    BindGroupEntry {
                        binding: 6,
                        resource: BindingResource::TextureView(&self.cover.old),
                    },
                    BindGroupEntry {
                        binding: 7,
                        resource: BindingResource::TextureView(&self.cover.inks),
                    },
                ],
            })
        };
        if self.sprites.is_some() {
            self.inputs = Some(inputs(&self.zero_mask));
        }
        if self.direct {
            let group = inputs(&self.zero_mask);
            self.group = Some(group);
            return;
        }
        let h = self.history.as_mut().unwrap();
        if h.clear {
            for view in &h.views {
                let _ = enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Clear foreground overlay"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color::TRANSPARENT),
                            store: StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            }
            h.clear = false;
        }
        let read = h.read;
        let write = 1 - read;
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Foreground inputs"),
            layout: &self.compute_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&h.views[read]),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(mask),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(&self.user_view),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(&self.cover.now),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(&self.cover.old),
                },
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::TextureView(&self.cover.inks),
                },
            ],
        });
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("Foreground compute"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &h.views[write],
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.compute);
            pass.set_bind_group(0, &group, &[]);
            draw_areas(&mut pass, &self.areas, h.size);
        }
        let group = if self.present.is_some() {
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("Foreground present inputs"),
                layout: &self.compute_layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&h.views[write]),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::TextureView(mask),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                    BindGroupEntry {
                        binding: 4,
                        resource: BindingResource::TextureView(&self.user_view),
                    },
                    BindGroupEntry {
                        binding: 5,
                        resource: BindingResource::TextureView(&self.cover.now),
                    },
                    BindGroupEntry {
                        binding: 6,
                        resource: BindingResource::TextureView(&self.cover.old),
                    },
                    BindGroupEntry {
                        binding: 7,
                        resource: BindingResource::TextureView(&self.cover.inks),
                    },
                ],
            })
        } else {
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("Foreground output"),
                layout: &self.composite_layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(&h.views[write]),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        self.group = Some(group);
        self.history.as_mut().unwrap().read = write;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coarse_is_checked() {
        let source = |coarse| Source {
            shader: "fn foreground(uv: vec2f) -> vec4f { return vec4f(0.); }".into(),
            coarse,
            ..Default::default()
        };
        assert!(code(&source(None).compile(None).unwrap()).contains("p.xy/frame.size"));
        assert!(code(&source(Some(4)).compile(None).unwrap())
            .contains("textureDimensions(fg_prev_tex)"));
        assert!(source(Some(0)).compile(None).is_err());
        assert!(source(Some(9)).compile(None).is_err());
    }
    #[test]
    fn areas_sprites_and_soft_parts_are_checked() {
        let source = |rest: &str| {
            let text = format!(
                "shader = \"fn foreground(uv: vec2f) -> vec4f {{ return vec4f(0.); }}\"\n{rest}"
            );
            toml::from_str::<Source>(&text).unwrap().compile(None)
        };
        assert!(source("areas = [[0.0, 0.0, 0.5, 1.0], [0.5, 0.2, 1.0, 0.4]]").is_ok());
        assert!(source("areas = [[0.5, 0.0, 0.5, 1.0]]").is_err());
        assert!(source("soft_areas = [[0.0, 0.0, 1.5, 1.0]]").is_err());
        // Nothing places them.
        assert!(source("sprites = 4").is_err());
        assert!(source("").unwrap().soft().is_none());
        let soft = Source {
            shader: "fn foreground(uv: vec2f) -> vec4f { return vec4f(0.); }\nfn foreground_soft(uv: vec2f) -> vec4f { return vec4f(0.); }".into(),
            ..Default::default()
        };
        let soft = soft.compile(None).unwrap().soft().unwrap();
        assert_eq!(soft.coarse, SOFT);
        assert!(soft.soft().is_none());
        assert!(code(&soft).contains("return foreground_soft(uv);"));
    }
}
