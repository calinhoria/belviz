mod check;
mod cover;
pub use check::ShaderProblem;
mod custom;
mod nation;
pub use custom::Stereo;
mod document;
pub use document::Document;
mod hlsl;
pub mod listen;
pub mod live;
mod media;
pub mod milk_audio;
mod milk_blur;
mod milk_fx;
mod milk_grid;
mod milk_noise;
mod milk_samplers;
mod milk_seed;
mod milk_textures;
mod milk_wave;
#[path = "projectm-rs/mod.rs"]
pub mod projectm_rs;
pub use media::Track;
pub mod playlist;
mod playlist_filter;
pub mod shader_cache;
pub mod sound;
pub use playlist_filter::PlaylistFilter;
pub use script::BeatDetector;
mod document_text;
mod eel;
pub mod effects;
mod expr;
mod foreground;
mod overlay;
mod particles;
mod platform;
mod scene;
#[cfg(target_arch = "wasm32")]
pub use platform::files;
mod post;
mod shape;
mod stack;
mod wave;
mod wave_samples;
/// Editable blocks of a [`Document`].
pub mod source {
    pub use crate::{
        foreground::Source as Foreground,
        media::{Align, Source as Media},
        particles::Source as Particles,
        post::Source as Post,
        scene::Source as Scene,
        script::Source as Script,
        shape::{Color, Kind as ShapeKind, Source as Shape},
        wave::{Direction, Kind as WaveKind, Source as Waveform},
    };
}
use anyhow::{ensure, Result};
mod now;
mod scope;
mod script;
use expr::Expr;
use script::{Runtime, Script};
use serde::{Deserialize, Serialize};
use wgpu::*;

#[derive(Deserialize)]
#[serde(try_from = "Document")]
pub struct Preset {
    pub name: String,
    objects: Vec<custom::Object>,
    ordered: Vec<Expr>,
    milk_fx: Option<Vec<Expr>>,
    milk_blur: milk_blur::Settings,
    pixel_warp: Option<String>,
    milk_warp: Option<String>,
    milk_comp: Option<String>,
    root: std::path::PathBuf,
    media: Vec<media::Item>,
    post: Option<post::Config>,
    foreground: Option<foreground::Config>,
    effects: Vec<effects::Config>,
    particles: Vec<particles::Config>,
    waves: Vec<wave::Wave>,
    shapes: Vec<shape::Shape>,
    /// All components from the lowest to the highest.
    order: Vec<live::Component>,
    fragment: String,
    coarse: u32,
    aspect: Option<f32>,
    nation: bool,
    feedback: Option<Feedback<Expr>>,
    script: Script,
    scene: Option<scene::Source>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(f32),
    Formula(String),
}
impl Value {
    fn compile(self, names: &[String]) -> Result<Expr> {
        match self {
            Self::Number(x) => {
                ensure!(x.is_finite(), "non-finite parameter");
                Ok(Expr::number(x))
            }
            Self::Formula(s) => Expr::compile(&s, names),
        }
    }
}
/// Optional GPU features that make drawing faster. Ask for them when creating the device:
/// everything works without them.
pub fn fast_features(adapter: &Adapter) -> Features {
    adapter.features() & (Features::RG11B10UFLOAT_RENDERABLE | Features::PIPELINE_CACHE)
}
fn parse_rgb(color: &str) -> Result<[f32; 3]> {
    ensure!(
        color.len() == 7
            && color.starts_with('#')
            && color[1..].bytes().all(|c| c.is_ascii_hexdigit()),
        "expected color #RRGGBB"
    );
    let mut rgb = [0.; 3];
    for (i, c) in rgb.iter_mut().enumerate() {
        let v = u8::from_str_radix(&color[1 + 2 * i..3 + 2 * i], 16)? as f32 / 255.;
        *c = if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
    }
    Ok(rgb)
}
impl Default for Value {
    fn default() -> Self {
        Self::Number(0.)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feedback<T> {
    pub decay: T,
    #[serde(default)]
    pub zoom: T,
    #[serde(default)]
    pub rotation: T,
    #[serde(default)]
    pub warp: T,
    #[serde(default)]
    pub bass_response: T,
}
impl Feedback<Value> {
    fn compile(self, names: &[String]) -> Result<Feedback<Expr>> {
        let parse = |v: Value| v.compile(names);
        Ok(Feedback {
            decay: parse(self.decay)?,
            zoom: parse(self.zoom)?,
            rotation: parse(self.rotation)?,
            warp: parse(self.warp)?,
            bass_response: parse(self.bass_response)?,
        })
    }
}
impl Preset {
    pub fn load(path: &str) -> Result<Self> {
        let file = std::path::Path::new(path);
        let mut p: Self = if file
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("milk"))
        {
            let loaded = projectm_rs::load(file)?;
            eprintln!("{path}: {}", loaded.report());
            loaded.preset
        } else {
            let (preset, warnings) = Document::load(path)?.compile_report()?;
            for warning in warnings {
                eprintln!("{path}: {warning}");
            }
            preset
        };
        p.root = std::path::Path::new(path)
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_owned();
        Ok(p)
    }
}
impl Preset {
    fn validate_feedback(&self) -> Result<()> {
        if let Some(f) = &self.feedback {
            f.decay.validate("decay", 0., 1.)?;
            for (name, e) in [
                ("zoom", &f.zoom),
                ("rotation", &f.rotation),
                ("warp", &f.warp),
                ("bass_response", &f.bass_response),
            ] {
                e.validate(name, -100., 100.)?;
            }
        }
        Ok(())
    }
}
const HEADER: &str = r#"
struct Wave {shape:vec4f,style:vec4f,tint:vec4f}
struct BelShape {geometry:vec4f,style:vec4f,fill:vec4f,outline:vec4f}
struct Frame { size: vec2f, time:f32, bass:f32, bands:array<vec4f,16>, motion:vec4f, retention:f32, response:f32, fps:f32, hud_scale:f32, vars:array<vec4f,64>, waves:array<Wave,8>, pcm:array<vec4f,512>, shapes:array<BelShape,32>, audio:vec4f, attenuated:vec4f, fx:array<vec4f,8>, blur:array<vec4f,2>, clock:vec4f, comparison:array<vec4f,3> }
@group(0) @binding(0) var<uniform> frame: Frame;
fn wave(i:u32)->f32 {let n=min(i,2047u);return frame.pcm[n/4u][n%4u];}
fn state(i:u32)->f32 { let n=min(i,255u); return frame.vars[n/4u][n%4u]; }
fn spectrum(i:u32)->f32 { let n=min(i,63u); return frame.bands[n/4u][n%4u]; }
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
 return vec4f(f32(i&1u)*4.-1., f32(i>>1u)*4.-1.,0.,1.);
}
"#;
const DIRECT: &str = r#"
@fragment fn fs(@builtin(position) p:vec4f)->@location(0) vec4f {
 return belviz_hud(p.xy,vec4f(visualize(p.xy/frame.size),1.));
}
"#;

/// A background drawn smaller than the screen, for soft content, and enlarged.
struct Small {
    coarse: u32,
    enlarge: RenderPipeline,
    sampler: Sampler,
    target: Option<([u32; 2], TextureView, BindGroup)>,
}
impl Small {
    fn new(d: &Device, format: TextureFormat, coarse: u32) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Enlarged background"),
            source: ShaderSource::Wgsl(foreground::COMPOSITE.into()),
        });
        Self {
            coarse,
            enlarge: d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Enlarged background"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: "vs",
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: "fs",
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: crate::shader_cache::of(d).as_deref(),
            }),
            sampler: d.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            target: None,
        }
    }
    /// Make the picture that is enlarged, if its size changed.
    fn resize(&mut self, d: &Device, size: [u32; 2], format: TextureFormat) {
        if self.target.as_ref().map(|t| t.0) != Some(size) {
            let [width, height] = size.map(|v| v.div_ceil(self.coarse));
            let texture = d.create_texture(&TextureDescriptor {
                label: Some("Small background"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let inputs = d.create_bind_group(&BindGroupDescriptor {
                label: Some("Small background"),
                layout: &self.enlarge.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(&view),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.target = Some((size, view, inputs));
        }
    }
    fn draw(
        &mut self,
        d: &Device,
        enc: &mut CommandEncoder,
        size: [u32; 2],
        pipeline: &RenderPipeline,
        group: &BindGroup,
    ) {
        self.resize(d, size, effects::HDR);
        let (_, view, _) = self.target.as_ref().unwrap();
        let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
            label: Some("Small background"),
            color_attachments: &[Some(attachment(view))],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// What a thread made, if there was one.
fn done<T>(thread: Option<platform::ScopedJoinHandle<T>>) -> Option<T> {
    Some(match thread?.join() {
        Ok(made) => made,
        Err(panic) => std::panic::resume_unwind(panic),
    })
}
/// The largest size of this shape that fits. Nearly the same shape counts as the same.
fn fitted([w, h]: [u32; 2], aspect: f32) -> [u32; 2] {
    let wide = (h as f32 * aspect).round() as u32;
    let tall = (w as f32 / aspect).round() as u32;
    if wide + 2 < w {
        [wide.max(1), h]
    } else if tall + 2 < h {
        [w, tall.max(1)]
    } else {
        [w, h]
    }
}

struct History {
    custom_groups: Option<[BindGroup; 2]>,
    shape_groups: Vec<Option<BindGroup>>,
    blur: Option<milk_blur::Chain>,
    size: [u32; 2],
    views: [TextureView; 2],
    groups: [BindGroup; 2],
    comp_groups: Option<[BindGroup; 2]>,
    read: usize,
    last: Option<f32>,
}
impl History {
    fn new(
        d: &Device,
        pipeline: &RenderPipeline,
        repeat: bool,
        history_format: TextureFormat,
        comp: Option<&RenderPipeline>,
        custom: Option<&custom::Layer>,
        resources: &milk_textures::Resources,
        settings: milk_blur::Settings,
        uniform: &Buffer,
        size: [u32; 2],
    ) -> Self {
        let views = std::array::from_fn(|_| {
            d.create_texture(&TextureDescriptor {
                label: Some("BelViz history"),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: history_format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let repeat_sampler = repeat.then(|| {
            d.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        });
        let shape_sampler = d.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let blur = (resources.depth > 0)
            .then(|| milk_blur::Chain::new(d, &views, size, resources.depth, settings, uniform));
        let make_groups = |pipeline: &RenderPipeline, stage| {
            std::array::from_fn(|i| {
                let mut entries = vec![
                    BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&views[i]),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(if stage == 0 {
                            repeat_sampler.as_ref().unwrap_or(&sampler)
                        } else if stage == 2 {
                            // projectM draws textured shapes with GL_REPEAT.
                            &shape_sampler
                        } else {
                            &sampler
                        }),
                    },
                ];
                if stage < 2 {
                    resources.append(stage, blur.as_ref(), &mut entries);
                }
                entries.sort_by_key(|e| e.binding);
                d.create_bind_group(&BindGroupDescriptor {
                    label: None,
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &entries,
                })
            })
        };
        let groups = make_groups(pipeline, 0);
        let custom_groups = custom.map(|o| make_groups(o.layout_pipeline(), 2));
        let shape_groups = custom
            .map(|layer| {
                layer
                    .objects()
                    .map(|o| {
                        let view = resources.shape_view(o.image.as_deref()?)?;
                        Some(d.create_bind_group(&BindGroupDescriptor {
                            label: Some("Shape image"),
                            layout: &layer.layout_pipeline().get_bind_group_layout(0),
                            entries: &[
                                BindGroupEntry {
                                    binding: 0,
                                    resource: uniform.as_entire_binding(),
                                },
                                BindGroupEntry {
                                    binding: 1,
                                    resource: BindingResource::TextureView(view),
                                },
                                BindGroupEntry {
                                    binding: 2,
                                    resource: BindingResource::Sampler(&shape_sampler),
                                },
                            ],
                        }))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let comp_groups = comp.map(|p| make_groups(p, 1));
        Self {
            size,
            views,
            groups,
            comp_groups,
            custom_groups,
            shape_groups,
            blur,
            read: 0,
            last: None,
        }
    }
}
const VARS_END: usize = 76 + eel::VARS;
const PCM_START: usize = VARS_END + 8 * 12;
const SHAPE_START: usize = PCM_START + 2048;
const AUDIO_START: usize = SHAPE_START + 32 * 16;
const FX_START: usize = AUDIO_START + 8;
const FLOATS: usize = FX_START + 32 + 8 + 4 + 12;
fn warp_code(p: &Preset) -> &str {
    if p.feedback.is_none() {
        return "";
    }
    p.pixel_warp
        .as_deref()
        .unwrap_or(include_str!("default_warp.wgsl"))
}
/// The complete module that draws the background of a preset.
pub(crate) fn scene_code(p: &Preset) -> String {
    let small = DIRECT.replace("p.xy/frame.size", &format!("p.xy*{}./frame.size", p.coarse));
    let shader = if p.feedback.is_none() {
        if p.coarse > 1 {
            &small
        } else {
            DIRECT
        }
    } else if p.milk_warp.is_some() {
        include_str!("milk_warp.wgsl")
    } else if p.milk_fx.is_some() {
        include_str!("milk_feedback.wgsl")
    } else {
        include_str!("feedback.wgsl")
    };
    let warp = warp_code(p);
    let mesh = if p.milk_fx.is_none() && p.milk_warp.is_none() {
        String::new()
    } else if warp.contains("fn belviz_vertex(") {
        include_str!("milk_mesh.wgsl").to_owned()
    } else {
        include_str!("milk_mesh.wgsl").replace("belviz_vertex(point,initial)", "belviz_coord(p)")
    };
    let hud = include_str!("fps.wgsl");
    format!(
        "{HEADER}{hud}{warp}{mesh}{}\n{shader}\n{}",
        p.milk_warp.as_deref().unwrap_or(""),
        p.fragment
    )
}
pub struct Renderer {
    milk_fx: Option<milk_fx::Effects>,
    grid: Option<milk_grid::Grid>,
    comparison: Option<(u32, milk_seed::Stream)>,
    repeat_history: bool,
    history_format: TextureFormat,
    audio_analyzer: Option<Box<milk_audio::Analyzer>>,
    audio_time: Option<f32>,
    milk_wave: Option<milk_wave::Layer>,
    custom: Option<custom::Layer>,
    resources: milk_textures::Resources,
    blur_settings: milk_blur::Settings,
    blur_controls: milk_blur::Controls,
    composite: Option<RenderPipeline>,
    media: Option<media::Layer>,
    post: Option<post::Post>,
    foreground: Option<foreground::Layer>,
    effects: Option<effects::Layer>,
    masks: Option<effects::mask::Masks>,
    particles: Option<particles::System>,
    layer: Option<overlay::Overlay>,
    bars: Option<wave::Bars>,
    stereo: Option<Box<Stereo>>,
    geometry: Option<overlay::Overlay>,
    waves: Vec<wave::Wave>,
    shapes: Vec<shape::Shape>,
    order: Vec<live::Component>,
    painter: Option<stack::Painter>,
    pcm: [f32; 2048],
    nation: Option<Box<nation::Nation>>,
    pipeline: RenderPipeline,
    small: Option<Small>,
    scene: Option<scene::Scene>,
    /// The shape it was made for, and the picture of it for a screen of another shape.
    framed: Option<(f32, Small)>,
    group: Option<BindGroup>,
    feedback: Option<Feedback<Expr>>,
    script: Script,
    runtime: Runtime,
    history: Option<History>,
    hud: [f32; 2],
    uniform: Buffer,
    /// See `live::structure`.
    structure: Option<String>,
    drawn: [f32; 2],
    window: [f32; 2],
    output_format: TextureFormat,
    geometry_data: Box<[f32; live::GEOMETRY]>,
}
/// The root of the mean square.
fn loudness(pcm: &[f32; 2048]) -> f32 {
    (pcm.iter().map(|v| v * v).sum::<f32>() / 2048.).sqrt()
}
/// The sample from which a picture of the wave stands still: where its bass rises through zero the
/// steepest, in the first 560, which leaves 1488 to draw.
fn wave_start(pcm: &[f32; 2048]) -> f32 {
    const BASS: usize = 64;
    let mut sum: f32 = pcm[..BASS].iter().sum();
    let (mut start, mut steepest) = (0, 0.);
    for i in 0..560 {
        let next = sum + pcm[i + BASS] - pcm[i];
        if sum <= 0. && next > 0. {
            let rise: f32 = pcm[i + BASS..i + 2 * BASS].iter().sum();
            if rise > steepest {
                (start, steepest) = (i + BASS / 2, rise);
            }
        }
        sum = next;
    }
    start.min(559) as f32
}
impl Renderer {
    /// True if the most recent frame hit an EEL loop or instruction limit.
    pub fn eel_limit_reached(&self) -> bool {
        self.runtime.global.limited
    }

    pub fn set_track(&mut self, track: &Track) {
        self.runtime.song = [0., track.duration.unwrap_or(0) as f32];
        if let Some(layer) = &mut self.media {
            layer.set_track(track);
        }
        self.set_cover(track.cover.clone());
        if let Some(layer) = &mut self.foreground {
            layer.reset();
        }
        if let Some(layer) = &mut self.effects {
            layer.reset();
        }
    }
    /// Give the cover, or the preset's own picture without one, to what is drawn from it.
    fn set_cover(&mut self, cover: Option<std::sync::Arc<image::RgbaImage>>) {
        let foreground = self.foreground.as_mut().filter(|f| f.wants_cover());
        let media = self.media.as_mut().filter(|m| m.wants_cover());
        if foreground.is_none() && media.is_none() {
            return;
        }
        let picture = cover.or_else(|| foreground.as_ref().and_then(|f| f.fallback_cover()));
        let picture = picture.filter(|p| p.width().min(p.height()) > 0);
        let palette = picture.as_deref().map(cover::Palette::of).unwrap_or_default();
        if let Some(layer) = media {
            layer.set_palette(&palette);
        }
        if let Some(layer) = foreground {
            layer.set_cover(picture, &palette);
        }
    }
    pub fn set_track_position(&mut self, seconds: u64) {
        self.runtime.song[0] = seconds as f32;
        if let Some(layer) = &mut self.media {
            layer.position(seconds);
        }
    }

    /// Whether the song plays (it does by default), for presets that show it.
    pub fn set_playing(&mut self, playing: bool) {
        self.runtime.paused = !playing;
    }

    /// Target cadence and duration in seconds for preset expressions.
    /// The comparison player runs at 60 fps with a 30 second preset interval.
    pub fn set_preset_timing(&mut self, fps: f32, duration: f32) -> Result<()> {
        ensure!(
            fps.is_finite() && fps > 0. && duration.is_finite() && duration > 0.,
            "invalid preset timing"
        );
        self.runtime.timing = Some((fps, duration));
        Ok(())
    }

    /// Seed a fresh renderer with the audio history from before its first frame.
    pub fn seed_beat_detector(&mut self, detector: &BeatDetector) {
        self.runtime.detector = detector.clone();
    }

    /// Latest mono PCM block, in chronological order.
    pub fn set_waveform(&mut self, pcm: &[f32; 2048]) {
        if let Some(layer) = &mut self.custom {
            layer.stereo = None;
        }
        self.stereo = None;
        self.copy_pcm(pcm);
        self.runtime.loud = [loudness(&self.pcm); 2];
        self.runtime.wave_start = wave_start(&self.pcm);
        self.snapshot_audio([pcm, pcm]);
    }
    fn snapshot_audio(&mut self, channels: [&[f32; 2048]; 2]) {
        if self.milk_fx.is_some() || self.milk_wave.is_some() {
            self.audio_analyzer
                .get_or_insert_with(Default::default)
                .snapshot(channels);
        }
    }
    pub fn set_stereo_waveform(&mut self, pcm: &[f32; 2048], stereo: &Stereo) {
        self.copy_pcm(pcm);
        self.snapshot_audio([&stereo.pcm[0], &stereo.pcm[1]]);
        let kept = self.stereo.get_or_insert_with(|| {
            Box::new(Stereo {
                pcm: [[0.; 2048]; 2],
                bands: [[0.; 64]; 2],
            })
        });
        for (to, from) in kept
            .pcm
            .iter_mut()
            .flatten()
            .zip(stereo.pcm.iter().flatten())
        {
            *to = if from.is_finite() {
                from.clamp(-1., 1.)
            } else {
                0.
            };
        }
        kept.bands = stereo.bands;
        self.runtime.loud = [0, 1].map(|c| loudness(&kept.pcm[c]));
        self.runtime.wave_start = wave_start(&self.pcm);
        if let Some(layer) = &mut self.custom {
            let dst = layer.stereo.get_or_insert_with(|| {
                Box::new(Stereo {
                    pcm: [[0.; 2048]; 2],
                    bands: [[0.; 64]; 2],
                })
            });
            dst.pcm = stereo.pcm;
            dst.bands = stereo.bands;
        }
    }
    fn copy_pcm(&mut self, pcm: &[f32; 2048]) {
        for (dst, &v) in self.pcm.iter_mut().zip(pcm) {
            *dst = if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
        }
        if let Some(nation) = &mut self.nation {
            nation.push(&self.pcm);
        }
    }

    /// Pass None to hide the display-only FPS counter (default).
    pub fn set_fps_overlay(&mut self, fps: Option<f32>, scale_factor: f64) {
        self.hud = fps.map_or([0.; 2], |v| {
            [v, (scale_factor as f32 * 2.5).round().max(1.)]
        });
    }

    pub async fn new(d: &Device, format: TextureFormat, p: &Preset) -> Result<Self> {
        // Presets with effects draw everything into an HDR canvas first, unless those only
        // add to the picture.
        let host_format = format;
        let format = if !p.effects.is_empty() && !effects::direct(format, &p.effects, &p.root)? {
            effects::HDR
        } else {
            format
        };
        let scene_format = if p.post.is_some() { post::HDR } else { format };
        let mut targets = vec![Some(scene_format.into())];
        let classic = p.milk_fx.is_some() && p.milk_warp.is_none();
        // Match the normalized framebuffer of the legacy OpenGL path. In
        // particular additive strokes saturate before the next feedback step.
        let history_format = if p.milk_fx.is_some()
            && matches!(
                if p.post.is_some() {
                    post::HDR
                } else {
                    host_format
                },
                TextureFormat::Rgba8Unorm
                    | TextureFormat::Bgra8Unorm
                    | TextureFormat::Rgba8UnormSrgb
                    | TextureFormat::Bgra8UnormSrgb
            ) {
            TextureFormat::Rgba8Unorm
        } else {
            TextureFormat::Rgba16Float
        };
        if p.feedback.is_some() {
            targets.push(Some(history_format.into()));
        }
        let uniform = d.create_buffer(&BufferDescriptor {
            label: None,
            size: (FLOATS * 4) as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let milk_count = p.waves.iter().filter(|w| w.milk.is_some()).count();
        let bars = (p.waves.len() > milk_count).then(|| wave::Bars::new(d));
        let bars_buffer = bars.as_ref().map(|b| &b.buffer);
        let has_effects = !p.effects.is_empty();
        let has_particles = !p.particles.is_empty();
        let has_shapes = !p.shapes.is_empty();
        // Compiling shaders and unpacking pictures takes a small box seconds, so everything is
        // made side by side.
        let background = p.scene.as_ref().map(|_| scene::background(&scene_code(p))).transpose()?;
        d.push_error_scope(ErrorFilter::Validation);
        let made = platform::scope(|s| -> Result<_> {
            let effects = has_effects
                .then(|| s.spawn(|| effects::Layer::new(d, host_format, &p.effects, &p.root)));
            let layer = bars_buffer.map(|buffer| {
                let (uniform, targets) = (&uniform, &targets);
                let code = include_str!("wave.wgsl");
                s.spawn(move || {
                    overlay::Overlay::new(d, uniform, targets, "Waveforms", code, Some(buffer))
                })
            });
            let geometry = has_shapes.then(|| {
                let code = include_str!("shape.wgsl");
                s.spawn(|| overlay::Overlay::new(d, &uniform, &targets, "Shapes", code, None))
            });
            let particles = has_particles
                .then(|| s.spawn(|| particles::System::new(d, &uniform, &targets, &p.particles)));
            let post = p
                .post
                .as_ref()
                .map(|config| s.spawn(move || post::Post::new(d, format, config)));
            let media = (!p.media.is_empty())
                .then(|| s.spawn(|| media::Layer::new(d, format, &p.root, &p.media)));
            let foreground = p
                .foreground
                .as_ref()
                .map(|config| s.spawn(move || foreground::Layer::new(d, format, config, &p.root)));
            let masks = has_effects.then(|| {
                s.spawn(|| {
                    let groups = effects::groups(&p.effects);
                    effects::mask::Masks::new(
                        d,
                        &uniform,
                        has_shapes,
                        bars_buffer,
                        has_particles,
                        groups,
                        format,
                    )
                })
            });
            let painter = (has_effects || stack::custom(&p.order)).then(|| {
                s.spawn(|| {
                    stack::Painter::new(d, &uniform, format, has_shapes, bars_buffer, has_particles)
                })
            });
            let scene = p.scene.as_ref().zip(background).map(|(source, background)| {
                let uniform = &uniform;
                s.spawn(move || scene::Scene::new(d, uniform, source, &p.root, background))
            });
            let warp = warp_code(p);
            let indexed = p.milk_fx.is_some() || p.milk_warp.is_some();
            let hud = include_str!("fps.wgsl");
            let module = d.create_shader_module(ShaderModuleDescriptor {
                label: Some(&p.name),
                source: ShaderSource::Wgsl(scene_code(p).into()),
            });
            let make_pipeline =
                |module: &ShaderModule, targets: &[Option<ColorTargetState>], vertex: &str| {
                    d.create_render_pipeline(&RenderPipelineDescriptor {
                        label: None,
                        layout: None,
                        vertex: VertexState {
                            module,
                            entry_point: vertex,
                            buffers: if vertex == "mesh" {
                                &[milk_grid::Grid::LAYOUT]
                            } else {
                                &[]
                            },
                            compilation_options: Default::default(),
                        },
                        fragment: Some(FragmentState {
                            module,
                            entry_point: "fs",
                            targets,
                            compilation_options: Default::default(),
                        }),
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        multiview: None,
                        cache: crate::shader_cache::of(d).as_deref(),
                    })
                };
            let framed = p.aspect.map(|a| (a, Small::new(d, format, 1)));
            let small = (p.coarse > 1).then(|| Small::new(d, scene_format, p.coarse));
            let drawn_in = if small.is_some() {
                vec![Some(effects::HDR.into())]
            } else {
                targets.clone()
            };
            let pipeline = make_pipeline(&module, &drawn_in, if indexed { "mesh" } else { "vs" });
            let composite = p
                .milk_comp
                .as_deref()
                .or_else(|| p.milk_fx.as_ref().map(|_| include_str!("milk_echo.wgsl")))
                .map(|code| {
                    // FinalComposite offsets shader UVs by half a texel. Legacy echo
                    // instead expands its quad in milk_echo.wgsl.
                    let offset = if p.milk_comp.is_some() { 0.5 } else { 0.0 };
                    let fs =
                        include_str!("milk_comp.wgsl").replace("UV_OFFSET", &format!("{offset:?}"));
                    let module = d.create_shader_module(ShaderModuleDescriptor {
                        label: Some("MilkDrop composition"),
                        source: ShaderSource::Wgsl(format!("{HEADER}{hud}{code}\n{fs}").into()),
                    });
                    make_pipeline(&module, &targets[..1], "vs")
                });
            let group = p.feedback.is_none().then(|| {
                d.create_bind_group(&BindGroupDescriptor {
                    label: None,
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    }],
                })
            });
            let resources = milk_textures::Resources::new(d, p)?;
            let custom = (!p.objects.is_empty())
                .then(|| custom::Layer::new(d, &targets, &p.objects, &resources));
            let milk_fx = p.milk_fx.as_ref().map(|controls| {
                milk_fx::Effects::new(d, &uniform, &targets, controls, warp, !p.ordered.is_empty())
            });
            let milk_wave =
                (milk_count > 0).then(|| milk_wave::Layer::new(d, &uniform, &targets, milk_count));
            Ok((
                (pipeline, framed, small, composite, group),
                (resources, custom, milk_fx, milk_wave, indexed),
                (done(layer), done(geometry), done(particles), done(post)),
                (done(masks), done(painter)),
                done(effects).transpose()?,
                done(media).transpose()?,
                done(foreground).transpose()?,
                done(scene).transpose()?,
            ))
        });
        // Always closed, also after an error: it is the host's device.
        if let Some(e) = d.pop_error_scope().await {
            anyhow::bail!("{e}");
        }
        let (
            (pipeline, framed, small, composite, group),
            (resources, custom, milk_fx, milk_wave, indexed),
            (layer, geometry, particles, post),
            (masks, painter),
            effects,
            media,
            foreground,
            scene,
        ) = made?;
        let mut made = Self {
            masks,
            bars,
            stereo: None,
            resources,
            blur_settings: p.milk_blur,
            blur_controls: milk_blur::Controls::new(&p.script.names),
            composite,
            media,
            post,
            foreground,
            effects,
            particles,
            layer,
            geometry,
            custom,
            milk_fx,
            grid: indexed.then(|| milk_grid::Grid::new(d, &p.ordered)),
            comparison: p
                .milk_fx
                .as_ref()
                .and_then(|_| milk_seed::seed())
                .map(|seed| (seed, milk_seed::Stream::new(seed, "eel"))),
            repeat_history: classic,
            history_format,
            milk_wave,
            audio_time: None,
            audio_analyzer: None,
            waves: p.waves.clone(),
            shapes: p.shapes.clone(),
            order: p.order.clone(),
            painter,
            pcm: [0.; 2048],
            nation: p.nation.then(Default::default),
            history: None,
            hud: [0.; 2],
            feedback: p.feedback.clone(),
            script: p.script.clone(),
            runtime: Runtime::default(),
            pipeline,
            small,
            scene,
            framed,
            uniform,
            group,
            structure: live::structure(p),
            drawn: [0.; 2],
            window: [0.; 2],
            output_format: format,
            geometry_data: Box::new([0.; live::GEOMETRY]),
        };
        made.set_cover(None);
        Ok(made)
    }
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        target: &TextureView,
        size: [u32; 2],
        time: f32,
        bands: &[f32; 64],
    ) {
        let mut own = *bands;
        if let Some(nation) = &mut self.nation {
            nation.frame(&mut own, &mut self.pcm);
        }
        let bands = &own;
        self.window = size.map(|v| v as f32);
        let inner = self.framed.as_ref().map_or(size, |f| fitted(size, f.0));
        if inner == size || size.contains(&0) {
            return self.draw_scene(d, q, target, size, time, bands);
        }
        let mut framed = self.framed.take().unwrap();
        framed.1.resize(d, inner, self.output_format);
        let (_, view, inputs) = framed.1.target.as_ref().unwrap();
        self.draw_scene(d, q, view, inner, time, bands);
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("Scene in the middle"),
                color_attachments: &[Some(attachment(target))],
                ..Default::default()
            });
            let [x, y] = [0, 1].map(|i| ((size[i] - inner[i]) / 2) as f32);
            pass.set_viewport(x, y, inner[0] as f32, inner[1] as f32, 0., 1.);
            pass.set_pipeline(&framed.1.enlarge);
            pass.set_bind_group(0, inputs, &[]);
            pass.draw(0..3, 0..1);
        }
        q.submit([enc.finish()]);
        self.framed = Some(framed);
    }
    fn draw_scene(
        &mut self,
        d: &Device,
        q: &Queue,
        target: &TextureView,
        size: [u32; 2],
        time: f32,
        bands: &[f32; 64],
    ) {
        if size.contains(&0) {
            return;
        }
        let mut data = [0f32; FLOATS];
        let _random_scope = self.comparison.as_mut().map(|(seed, stream)| {
            data[FLOATS - 12..]
                .copy_from_slice(&milk_seed::uniforms(*seed, self.runtime.frame_number()));
            milk_seed::Scope::enter(stream)
        });
        data[..4].copy_from_slice(&[
            size[0] as f32,
            size[1] as f32,
            time,
            bands[..16].iter().copied().fold(0., f32::max),
        ]);
        // Effects cover the scene, so they draw the FPS counter themselves.
        let scene_hud = if self.effects.as_ref().is_some_and(|fx| !fx.direct) {
            [0.; 2]
        } else {
            self.hud
        };
        if self.post.is_none() {
            data[74..76].copy_from_slice(&scene_hud);
        }
        data[4..68].copy_from_slice(bands);
        let levels = self.audio_analyzer.as_mut().map(|a| {
            let dt = self.audio_time.replace(time).map_or(0., |prev| time - prev);
            if dt < 0. {
                a.reset_history();
            }
            let values = a.analyze(dt);
            if let Some(w) = &mut self.milk_wave {
                w.set_aligned(&a.waveform);
                w.set_spectrum(&a.spectrum);
            }
            values
        });
        let inputs = self
            .runtime
            .step_with_audio(&self.script, time, data[3], bands, levels, size);
        data[3] = inputs.bass();
        data[FX_START + 40..FX_START + 44].copy_from_slice(&inputs.clock());
        data[FX_START + 32..FX_START + 40]
            .copy_from_slice(&self.blur_controls.values(self.blur_settings, &inputs.vars));
        data[AUDIO_START + 4..FX_START].copy_from_slice(&inputs.attenuation());
        data[76..VARS_END].copy_from_slice(&inputs.vars);
        data[AUDIO_START..AUDIO_START + 4].copy_from_slice(&inputs.pixel_inputs());
        data[PCM_START..SHAPE_START].copy_from_slice(&self.pcm);
        for (w, slot) in self
            .waves
            .iter()
            .zip(data[VARS_END..PCM_START].chunks_exact_mut(12))
        {
            w.update(&inputs, slot);
        }
        if let Some(b) = &mut self.bars {
            b.update(
                q,
                &self.waves,
                &inputs,
                (bands, &self.pcm),
                self.stereo.as_deref(),
            );
        }
        for (shape, slot) in self
            .shapes
            .iter()
            .zip(data[SHAPE_START..].chunks_exact_mut(16))
        {
            shape.update(&inputs, slot);
        }
        self.drawn = size.map(|v| v as f32);
        live::remember(&mut self.geometry_data, &data);
        if let Some(f) = &self.feedback {
            if self.history.as_ref().map(|h| h.size) != Some(size) {
                self.history = Some(History::new(
                    d,
                    &self.pipeline,
                    self.repeat_history,
                    self.history_format,
                    self.composite.as_ref(),
                    self.custom.as_ref(),
                    &self.resources,
                    self.blur_settings,
                    &self.uniform,
                    size,
                ));
            }
            let h = self.history.as_mut().unwrap();
            let elapsed = h.last.replace(time).map(|t| time - t);
            let dt = elapsed.unwrap_or(0.).clamp(0., 0.1);

            let motion = |e: &Expr| e.eval(&inputs).clamp(-100., 100.);
            let decay = f.decay.eval(&inputs).clamp(0., 1.);
            let retention = match elapsed {
                Some(t) if self.milk_fx.is_some() && t >= 0. => decay,
                Some(t) if (0.0..=0.5).contains(&t) && decay > 0. => decay.powf(60. * t),
                _ => 0.,
            };
            data[68..74].copy_from_slice(&[
                dt,
                motion(&f.zoom),
                motion(&f.rotation),
                motion(&f.warp),
                retention,
                motion(&f.bass_response),
            ]);
        }
        if let Some(scene) = &mut self.scene {
            data[68] = scene.elapsed(time);
        }
        if let Some(layer) = &mut self.custom {
            layer.update(
                q,
                &inputs,
                &self.pcm,
                bands,
                self.audio_analyzer.as_deref(),
                &mut self.runtime.global,
            );
        }
        if let Some(w) = &mut self.milk_wave {
            w.update(
                q,
                &self.waves,
                &inputs,
                &data[VARS_END..PCM_START],
                size,
                time,
            );
        }
        self.resources.upload(q);
        if let Some(fx) = &mut self.effects {
            fx.prepare(
                d,
                q,
                size,
                &inputs,
                bands,
                self.stereo.as_deref(),
                time,
                self.hud,
            );
        }
        let hidden = self.effects.as_ref().map_or(vec![], |fx| fx.clear());
        // The scene pass has a fixed order, so components that need another one, or
        // an effect behind them, are drawn after it. Trails and post-processing
        // still need them in the scene.
        let backdrop = self.effects.as_ref().is_some_and(|fx| fx.backdrop());
        let stacked = backdrop || stack::custom(&self.order);
        let later = stacked && self.history.is_none() && self.post.is_none();
        let output = target;
        let target = self
            .effects
            .as_ref()
            .and_then(|fx| fx.canvas())
            .unwrap_or(output);
        let mut enc = d.create_command_encoder(&Default::default());
        if let (Some(fx), Some(h)) = (&mut self.milk_fx, &self.history) {
            fx.prepare(
                &mut enc,
                q,
                &inputs,
                &mut data,
                &h.views[h.read],
                self.grid.as_ref().unwrap(),
            );
        }
        if let Some(grid) = &mut self.grid {
            grid.update(q, size, &inputs);
        }
        q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        if let Some(sys) = &mut self.particles {
            sys.step(&mut enc, q, &inputs, time, size);
        }
        if let Some(media) = &mut self.media {
            media.prepare(d, q, size, &inputs, time, scene_hud[1]);
        }
        if self.masks.is_some() {
            let outlines = live::outlines(
                self.drawn,
                &self.geometry_data,
                self.shapes.len(),
                &self.waves,
                self.particles.as_ref(),
                self.media.as_ref(),
            );
            let parts = stack::Parts {
                media: self.media.as_ref(),
                shapes: &self.shapes,
                waves: &self.waves,
                particles: self.particles.as_ref(),
            };
            let masks = self.masks.as_mut().unwrap();
            let uses = self.effects.as_ref().map_or(vec![], |fx| fx.uses());
            masks.draw(d, &mut enc, size, &outlines, &parts, &uses);
        }
        // A picture over the whole scene hides everything drawn before it.
        let covered = match (self.order.first(), &self.media) {
            (Some(live::Component::Image(i)), Some(media)) => {
                media.covers(*i)
                    && self.history.is_none()
                    && self.milk_fx.is_none()
                    && self.milk_wave.is_none()
                    && self.custom.is_none()
                    && (self.effects.is_some() || self.hud[1] <= 0.)
                    && !hidden.contains(&self.order[0])
                    && !self.effects.as_ref().is_some_and(|fx| {
                        fx.draws_at(0, &self.order) || fx.draws_at(1, &self.order)
                    })
            }
            _ => false,
        };
        if !covered {
            let scene = match &mut self.post {
                Some(post) => post.prepare(d, q, size, &inputs, scene_hud),
                None => target,
            };
            let mut attachments = [Some(attachment(scene)), None];
            if let Some(h) = &mut self.history {
                h.read = 1 - h.read;
            }
            let (group, count) = if let Some(h) = &self.history {
                let read = 1 - h.read;
                attachments[1] = Some(attachment(&h.views[h.read]));
                (&h.groups[read], 2)
            } else {
                (self.group.as_ref().unwrap(), 1)
            };
            if let Some(scene) = &mut self.scene {
                scene.run(d, q, &mut enc, size);
                scene.prepare_background(d, &self.pipeline);
            }
            if let Some(small) = &mut self.small {
                small.draw(d, &mut enc, size, &self.pipeline, group);
            }
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &attachments[..count],
                ..Default::default()
            });
            let small = self.small.as_ref();
            if let Some((small, (.., inputs))) = small.and_then(|s| Some((s, s.target.as_ref()?))) {
                pass.set_pipeline(&small.enlarge);
                pass.set_bind_group(0, inputs, &[]);
            } else {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, group, &[]);
                if let Some(made) = self.scene.as_ref().and_then(|s| s.background()) {
                    pass.set_bind_group(1, made, &[]);
                }
            }
            if let Some(grid) = &self.grid {
                grid.draw(&mut pass);
            } else {
                pass.draw(0..3, 0..1);
            }
            if let Some(geometry) = self.geometry.as_ref().filter(|_| !later) {
                geometry.bind(&mut pass);
                for i in 0..self.shapes.len() {
                    if !hidden.contains(&live::Component::Shape(i)) {
                        pass.draw(0..6, i as u32..i as u32 + 1);
                    }
                }
            }
            if let (Some(layer), Some(h)) = (&self.custom, &self.history) {
                layer.draw(
                    &mut pass,
                    &h.custom_groups.as_ref().unwrap()[1 - h.read],
                    &h.shape_groups,
                );
            }
            if let Some(sys) = self.particles.as_ref().filter(|_| !later) {
                sys.draw(&mut pass, &hidden);
            }
            if let Some(w) = &self.milk_wave {
                w.draw(&mut pass);
            }
            if let Some(layer) = self.layer.as_ref().filter(|_| !later) {
                layer.bind(&mut pass);
                for (i, w) in self.waves.iter().enumerate() {
                    if !hidden.contains(&live::Component::Waveform(i)) {
                        w.draw(i, &mut pass);
                    }
                }
            }
            if let Some(fx) = &self.milk_fx {
                fx.draw(&mut pass);
            }
            drop(pass);
            if let Some(history) = &self.history {
                if let Some(chain) = &history.blur {
                    // RenderFrame updates blur after warp from the previous framebuffer.
                    let source = if self.blur_settings.projectm {
                        1 - history.read
                    } else {
                        history.read
                    };
                    chain.render(&mut enc, source);
                }
            }
            if let (Some(comp), Some(history)) = (&self.composite, &self.history) {
                let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("MilkDrop comp"),
                    color_attachments: &[Some(attachment(scene))],
                    ..Default::default()
                });
                pass.set_pipeline(comp);
                pass.set_bind_group(0, &history.comp_groups.as_ref().unwrap()[history.read], &[]);
                pass.draw(0..3, 0..1);
            }
        }
        if let Some(post) = self.post.as_ref().filter(|_| !covered) {
            post.finish(&mut enc, target);
        }
        let wanted = self.foreground.as_ref().is_some_and(|fg| fg.wants_media);
        if let Some(media) = self.media.as_mut().filter(|_| wanted) {
            media.prepare_mask(d, &mut enc, size);
        }
        let parts = stack::Parts {
            media: self.media.as_ref(),
            shapes: &self.shapes,
            waves: &self.waves,
            particles: self.particles.as_ref(),
        };
        let painter = self.painter.as_ref().filter(|_| stacked);
        // Components and the effects between them, from the lowest to the highest.
        let mut steps: Vec<stack::Step> = vec![];
        let mut fresh = covered;
        // Draws the steps so far onto the picture.
        macro_rules! flush {
            () => {
                let over = stack::Over {
                    effects: self.effects.as_ref(),
                    foreground: self.foreground.as_ref(),
                    order: &self.order,
                };
                let target = over.effects.and_then(|fx| fx.canvas()).unwrap_or(output);
                stack::draw(&mut enc, target, &steps, over, painter, &parts, fresh);
                steps.clear();
            };
        }
        // The foreground comes before the effects of its slot.
        let place = self.foreground.as_ref().and_then(|fg| fg.place);
        let place = place.map_or(effects::LAST, |n| 2 * n);
        for slot in (0..=2 * self.order.len()).chain([effects::LAST]) {
            if slot == place {
                if let Some(fg) = &mut self.foreground {
                    let mask = self.media.as_ref().and_then(|m| m.mask_view());
                    fg.prepare(d, q, &mut enc, size, &self.uniform, mask);
                    steps.push(stack::Step::Foreground);
                }
            }
            // Component i comes after the effects of slot 2i+1.
            let on = self.effects.as_ref();
            if let Some(fx) = on.filter(|fx| fx.draws_at(slot, &self.order)) {
                let later = fx.blends_at(slot, &self.order);
                if !later {
                    flush!();
                    fresh = false;
                }
                let (fx, masks) = (self.effects.as_mut().unwrap(), self.masks.as_ref());
                let (order, frame) = (&self.order, &self.uniform);
                fx.draw(d, q, &mut enc, slot, later, order, frame, masks);
                if later {
                    steps.push(stack::Step::Effects(slot));
                }
            }
            if slot != effects::LAST && slot % 2 == 1 && !hidden.contains(&self.order[slot / 2]) {
                steps.push(stack::Step::Component(self.order[slot / 2]));
            }
        }
        flush!();
        if let Some(fx) = &mut self.effects {
            fx.finish(&mut enc, output);
        }
        q.submit([enc.finish()]);
    }
}

fn attachment(view: &TextureView) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::BLACK),
            store: StoreOp::Store,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_scene_keeps_its_shape() {
        assert_eq!(fitted([1920, 1080], 1.7778), [1920, 1080]);
        assert_eq!(fitted([960, 540], 1.7778), [960, 540]);
        assert_eq!(fitted([1920, 924], 1.7778), [1643, 924]);
        assert_eq!(fitted([1080, 1920], 1.7778), [1080, 607]);
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn failed_load_leaves_no_error_scope() {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let mut preset = projectm_rs::parse("broken", "[preset00]\nzoom=1")
            .unwrap()
            .preset;
        let comp = hlsl::translate("shader_body { ret=1; }", &[]).unwrap();
        preset.milk_comp = Some(format!(
            "{comp}\n@group(0) @binding(6) var unexpected:texture_2d<f32>;"
        ));
        let error = pollster::block_on(Renderer::new(&device, TextureFormat::Rgba8Unorm, &preset))
            .err()
            .unwrap();
        assert!(
            error.to_string().contains("invalid MilkDrop texture name"),
            "{error:#}"
        );
        let reported = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = reported.clone();
        device.on_uncaptured_error(Box::new(move |_| {
            flag.store(true, std::sync::atomic::Ordering::SeqCst)
        }));
        device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl("fn bad() -> f32 { return 1u; }".into()),
        });
        assert!(reported.load(std::sync::atomic::Ordering::SeqCst));
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn track_change_clears_foreground_state() {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let size = Extent3d {
            width: 64,
            height: 1,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let read = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 256,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let preset: Preset = toml::from_str(
            r#"
name = "deposits"
version = 1
fragment = "fn visualize(uv:vec2f)->vec3f { return vec3f(0.); }"
[foreground]
shader = "fn foreground(uv:vec2f)->vec4f { return vec4f(fg_prev(uv).r+0.2,0.,0.,1.); }"
"#,
        )
        .unwrap();
        let mut renderer = pollster::block_on(Renderer::new(&device, format, &preset)).unwrap();
        let red = |renderer: &mut Renderer| {
            renderer.draw(&device, &queue, &view, [64, 1], 0., &[0.; 64]);
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                ImageCopyBuffer {
                    buffer: &read,
                    layout: ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: None,
                    },
                },
                size,
            );
            queue.submit([enc.finish()]);
            read.slice(..).map_async(MapMode::Read, |v| v.unwrap());
            device.poll(Maintain::Wait);
            let value = read.slice(..).get_mapped_range()[0];
            read.unmap();
            value
        };
        let first = red(&mut renderer);
        assert!(red(&mut renderer) > first);
        renderer.set_track(&Track::default());
        assert_eq!(red(&mut renderer), first);
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn feedback_pixels() {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let size = Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let read = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 16384,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let read_pixels = || {
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                ImageCopyBuffer {
                    buffer: &read,
                    layout: ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: None,
                    },
                },
                size,
            );
            queue.submit([enc.finish()]);
            let slice = read.slice(..);
            slice.map_async(MapMode::Read, |v| v.unwrap());
            device.poll(Maintain::Wait);
            let pixels = slice.get_mapped_range().to_vec();
            read.unmap();
            pixels
        };
        let shade = |time: f32, x: usize, y: usize| -> [f32; 3] {
            let corner = |i: f32| -> [f32; 3] {
                let rgb = std::array::from_fn(|c| {
                    let rate = [0.429f32, 0.321, 0.387][c];
                    let base = [3f32, 1., 6.][c];
                    let step = [21f32, 13., 9.][c];
                    let offset = milk_seed::seed()
                        .map_or(0., |seed| milk_seed::uniforms(seed, 0)[[11, 9, 10][c]]);
                    (0.6 + 0.3 * (time * rate + base + i * step + offset).sin()).max(0.)
                });
                let max = rgb[0].max(rgb[1]).max(rgb[2]).max(1e-6);
                rgb.map(|v| 0.5 + 0.5 * v / max)
            };
            let u = (x as f32 + 1.) / 65.;
            let v = (y as f32 + 1.) / 65.;
            let a = corner(0.);
            let b = corner(1.);
            let c = corner(2.);
            let d = corner(3.);
            std::array::from_fn(|k| {
                (a[k] + (b[k] - a[k]) * u) * (1. - v) + (c[k] + (d[k] - c[k]) * u) * v
            })
        };
        let media: Preset = toml::from_str(
            r#"
name="art"
version=1
fragment="fn visualize(uv:vec2f)->vec3f {return vec3f(0.);}"
[[image]]
source="${track.cover}"
size="bass"
[[text]]
value="${track.title}"
size=14
position=[0.5,0.18]
"#,
        )
        .unwrap();
        let mut art = pollster::block_on(Renderer::new(&device, format, &media)).unwrap();
        art.draw(&device, &queue, &view, [64, 64], 0., &[0.5; 64]);
        assert!(read_pixels().chunks_exact(4).all(|p| p[0] == 0));
        art.set_track(&Track {
            title: "Și".into(),
            cover: Some(std::sync::Arc::new(image::RgbaImage::from_pixel(
                2,
                2,
                image::Rgba([255, 0, 0, 255]),
            ))),
            ..Track::default()
        });
        art.draw(&device, &queue, &view, [64, 64], 0.1, &[0.5; 64]);
        let px = read_pixels();
        assert_eq!(&px[32 * 65 * 4..32 * 65 * 4 + 3], &[255, 0, 0]);
        assert!(px[..64 * 16 * 4].chunks_exact(4).any(|p| p[1] > 100));
        let vars = (0..256)
            .map(|i| format!("v{i}=0"))
            .collect::<Vec<_>>()
            .join(";");
        let src = format!(
            r#"name="memory"
version=1
fragment="fn visualize(uv:vec2f)->vec3f {{return vec3f(state(255u),0.,0.);}}"
[script]
init="{vars};reg00=0.25;loop(3,v255+=reg00)"
"#
        );
        let preset: Preset = toml::from_str(&src).unwrap();
        let mut wide = pollster::block_on(Renderer::new(&device, format, &preset)).unwrap();
        wide.draw(&device, &queue, &view, [64, 64], 0., &[0.; 64]);
        assert!(read_pixels()[0].abs_diff(191) <= 1);
        assert!(!wide.eel_limit_reached());
        // One channel per layer makes it possible to check all three in one capture.
        let layers = r##"
name="layers"
version=1
fragment="fn visualize(uv:vec2f)->vec3f {return vec3f(0.);}"
[script]
init="gain=0.25"
[[waveform]]
type="linear"
amplitude="gain"
color="#FF0000"
[[waveform]]
type="circular"
radius=0.25
amplitude=0
color="#00FF00"
[[waveform]]
type="spectrum"
width=1
position=[0.5,0.875]
amplitude=0.25
color="#0000FF"
"##;
        for extra in ["", "[feedback]\ndecay=0.9"] {
            let preset: Preset = toml::from_str(&format!("{layers}{extra}")).unwrap();
            let mut renderer = pollster::block_on(Renderer::new(&device, format, &preset)).unwrap();
            renderer.set_waveform(&[0.5; 2048]);
            let mut bands = [0.; 64];
            bands[10] = 1.;
            renderer.draw(&device, &queue, &view, [64, 64], 0., &bands);
            let pixels = read_pixels();
            let at = |x: usize, y: usize, c: usize| pixels[(64 * y + x) * 4 + c];
            assert!(at(32, 24, 0) > 200 && at(32, 32, 0) == 0);
            assert!(at(48, 32, 1) > 200 && at(32, 16, 1) > 200 && at(32, 32, 1) == 0);
            assert!(at(10, 48, 2) > 150 && at(12, 48, 2) == 0);
        }
        let shapes = r##"
name="geometry"
version=1
fragment="fn visualize(uv:vec2f)->vec3f {return vec3f(0.);}"
[[shape]]
type="circle"
position=[0.25,0.5]
radius=0.1875
color=["bass",0,0]
opacity=0.5
outline_color="#00FF00"
outline_width=4
[[shape]]
type="polygon"
sides=4
position=[0.75,0.5]
radius=0.1875
rotation="time*pi/4"
color="#0000FF"
"##;
        for extra in ["", "[feedback]\ndecay=0.0"] {
            let preset: Preset = toml::from_str(&format!("{shapes}{extra}")).unwrap();
            let mut r = pollster::block_on(Renderer::new(&device, format, &preset)).unwrap();
            for t in [0., 1.] {
                r.draw(&device, &queue, &view, [64, 64], t, &[t; 64]);
                let pixels = read_pixels();
                let at = |x: usize, y: usize, c: usize| pixels[(64 * y + x) * 4 + c];
                assert!((at(16, 32, 0) as f32 - t * 127.5).abs() < 2.);
                assert_eq!(at(28, 32, 1), 255);
                assert_eq!(at(31, 32, 1), 0);
                assert_eq!(at(48, 32, 2), 255);
                assert_eq!(at(58, 32, 2), if t == 0. { 255 } else { 0 });
            }
        }
        let sparks = r#"
name="burst"
version=1
fragment="fn visualize(uv:vec2f)->vec3f {return vec3f(0.);}"
[[particles]]
count=65
rate=0
burst=1
speed=0
gravity=25
turbulence=0
size=2
lifetime=0.25
"#;
        for extra in ["trail=0", "trail=0.05", "trail=0.05\n[feedback]\ndecay=0.0"] {
            let preset: Preset = toml::from_str(&format!("{sparks}{extra}")).unwrap();
            let mut r = pollster::block_on(Renderer::new(&device, format, &preset)).unwrap();
            let mut sample = |t, b| {
                r.draw(&device, &queue, &view, [64, 64], t, &[b; 64]);
                let pixels = read_pixels();
                let red = |y: usize| pixels[(y * 64 + 32) * 4];
                (red(32), red(36), red(40))
            };
            assert_eq!(sample(0., 0.), (0, 0, 0));
            assert!(sample(0.05, 1.).0 > 100);
            let (origin, tail, head) = sample(0.15, 1.);
            assert!(origin < 15, "expected only the faint end of the trail");
            assert!(head > 50);
            assert_eq!(tail > 10, extra != "trail=0");
            sample(0.25, 1.);
            assert_eq!(sample(0.35, 1.), (0, 0, 0));
        }
        // The bright stripe begins at x=48. Read linear channels on either side.
        let post_pixels = |settings: &str| {
            let src = format!(
                r#"name="post"
version=1
fragment="fn visualize(uv:vec2f)->vec3f {{return select(vec3f(.2,.1,.05),vec3f(.9),uv.x>=.75);}}"
[post]
{settings}"#
            );
            let p: Preset = toml::from_str(&src).unwrap();
            let mut r = pollster::block_on(Renderer::new(&device, format, &p)).unwrap();
            r.draw(&device, &queue, &view, [64, 64], 0., &[0.5; 64]);
            let pixels = read_pixels();
            move |x: usize, y: usize, k: usize| pixels[(64 * y + x) * 4 + k]
        };
        let base = post_pixels("");
        assert_eq!(base(32, 32, 0), 51);
        // Full-screen triangles must also cover the far top-right corner.
        for y in 0..64 {
            for x in 0..64 {
                assert!(
                    base(x, y, 0).abs_diff(if x >= 48 { 230 } else { 51 }) <= 1,
                    "post ({x},{y})"
                );
            }
        }
        let blur = post_pixels("blur=4");
        assert!(blur(47, 32, 0) > 70 && blur(48, 32, 0) < 220);
        let glow = post_pixels("bloom=1\nbloom_threshold=0.3");
        assert!(glow(46, 32, 0) > 60 && glow(32, 32, 0) == 51);
        let split = post_pixels("chromatic_aberration=6");
        assert!(split(47, 32, 0) > 200 && split(47, 32, 1) < 30 && split(48, 32, 2) < 20);
        let vignette = post_pixels("vignette=1");
        assert!(vignette(0, 0, 0) < 3 && vignette(32, 32, 0) == 51);
        let exposure = post_pixels("exposure='2*bass'");
        assert_eq!(exposure(32, 32, 0), 102);
        let mono = post_pixels("saturation=0");
        assert_eq!(mono(32, 32, 0), mono(32, 32, 2));
        let grade = post_pixels("gain=[2,1,1]\ncontrast=1.5\ngamma=2");
        assert!((180..=184).contains(&grade(32, 32, 0)));
        // A single pulse, two markers. Only the right one should move four pixels.
        let imported = projectm_rs::parse(
            "local",
            r#"[preset00]
fDecay=1
per_frame_1=q1=0.0625;
per_pixel_1=shift=q1*mid;
per_pixel_2=dx=if(band(above(x,0.5),bor(bnot(1),sigmoid(y,2))),shift,0);
per_pixel_3=rot=sin(ang)*rad*0;
"#,
        )
        .unwrap();
        assert_eq!(imported.pixel_equations, 3);
        let mut local: Preset = imported.preset;
        local.waves.clear();
        local.fragment="fn visualize(uv:vec2f)->vec3f {let hit=abs(abs(uv.x*64.-32.)-16.)<1.;return vec3f(select(0.,1.,frame.time==0. && hit));}".into();
        let mut renderer = pollster::block_on(Renderer::new(&device, format, &local)).unwrap();
        let mut levels = [0.; 64];
        levels[21] = 1.;
        for t in [0., 1. / 60.] {
            renderer.draw(&device, &queue, &view, [64, 64], t, &levels);
        }
        let pixels = read_pixels();
        let marker = |x: usize| pixels[(32 * 64 + x) * 4];
        assert!(marker(16) > 100);
        assert_eq!(marker(20), 0);
        assert_eq!(marker(48), 0);
        assert!(marker(52) > 100);
        // The echo should never be written back to history.
        let classic = |settings: &str, fragment: &str| {
            let text = format!("[preset00]\nfWaveAlpha=0\nfDecay=1\nfGammaAdj=1\n{settings}");
            let imported = projectm_rs::parse("classic", &text).unwrap();
            let mut preset: Preset = imported.preset;
            preset.fragment = format!("fn visualize(uv:vec2f)->vec3f {{ {fragment} }}");
            pollster::block_on(Renderer::new(&device, format, &preset)).unwrap()
        };
        let flash = "return vec3f(select(0.,1.,frame.time==0. && uv.x<0.25 && uv.y<0.25));";
        let mut echo = classic(
            "fVideoEchoZoom=1\nfVideoEchoAlpha=0.25\nnVideoEchoOrientation=3",
            flash,
        );
        for n in 0..3 {
            let time = n as f32 / 60.;
            echo.draw(&device, &queue, &view, [64, 64], time, &[0.; 64]);
            let p = read_pixels();
            let first = (255. * 0.75 * shade(time, 8, 8)[0]).round() as u8;
            let second = (255. * 0.25 * shade(time, 56, 56)[0]).round() as u8;
            assert!(p[4 * 65 * 8].abs_diff(first) <= 1);
            assert!(p[4 * 65 * 56].abs_diff(second) <= 1);
            assert_eq!(p[4 * (64 * 8 + 56)], 0);
        }
        let black = "return vec3f(0.);";
        let mut borders=classic("ob_size=0.125\nob_a=1\nib_size=0.125\nib_a=0.5\nib_r=0\nib_g=1\nib_b=0\nper_frame_1=ob_r=1;",black);
        borders.draw(&device, &queue, &view, [64, 64], 0., &[0.; 64]);
        let px = read_pixels();
        assert!(px[0].abs_diff((255. * shade(0., 0, 0)[0]).round() as u8) <= 1);
        assert_eq!(&px[1..3], &[0, 0]);
        assert!(px[65 * 4 * 6 + 1].abs_diff((128. * shade(0., 6, 6)[1]).round() as u8) <= 2);
        assert_eq!(px[65 * 4 * 12], 0);
        for wrap in [0, 1] {
            let mut edge = classic(&format!("bTexWrap={wrap}\ndx=-0.25"), flash);
            for n in 0..2 {
                edge.draw(&device, &queue, &view, [64, 64], n as f32 / 60., &[0.; 64]);
            }
            let expected = if wrap == 1 {
                (255. * shade(1. / 60., 56, 8)[0]).round() as u8
            } else {
                0
            };
            assert!(read_pixels()[4 * (64 * 8 + 56)].abs_diff(expected) <= 1);
        }
        // A persistent counter should cross 825 exactly after the first mesh.
        // On frame two the entire image moves right by a quarter of its width.
        let mut serial = classic("per_pixel_1=count=count+1;dx=0.25*above(count,825);", flash);
        for t in [0., 1.] {
            serial.draw(&device, &queue, &view, [64, 64], t, &[0.; 64]);
        }
        let shifted = read_pixels();
        assert_eq!(shifted[4 * (64 * 8 + 8)], 0);
        assert!(
            shifted[4 * (64 * 8 + 24)].abs_diff((255. * shade(1., 24, 8)[0]).round() as u8) <= 1
        );
        let mut vectors = classic(
            "nMotionVectorsX=5\nnMotionVectorsY=4\nmv_a=1\nmv_l=2\nper_pixel_1=shift=0.0625;dx=shift;",
            black,
        );
        vectors.draw(&device, &queue, &view, [64, 64], 0., &[0.; 64]);
        assert!(read_pixels().chunks_exact(4).all(|p| p[0] == 0));
        vectors.draw(&device, &queue, &view, [64, 64], 1. / 60., &[0.; 64]);
        let lit = read_pixels().chunks_exact(4).filter(|p| p[0] > 80).count();
        assert!((60..140).contains(&lit), "vector pixels {lit}");
        let load_fx = |body: &str| {
            let src = format!("[preset00]\nMILKDROP_PRESET_VERSION=201\nfWaveAlpha=0\n{body}");
            let imported = projectm_rs::parse("texture test", &src).unwrap();
            assert!(
                imported.shaders.iter().any(|s| s == "comp"),
                "{}",
                imported.report()
            );
            let mut p: Preset = imported.preset;
            p.root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
            p.waves.clear();
            pollster::block_on(Renderer::new(&device, format, &p)).unwrap()
        };
        let mut edge = load_fx(
            "ob_size=0.03125\nob_a=1\nob_r=1\ncomp_1=`shader_body {ret=tex2D(sampler_main,uv).rgb;}",
        );
        edge.draw(&device, &queue, &view, [64, 64], 0., &[0.; 64]);
        let px = read_pixels();
        assert!(px[32 * 64 * 4].abs_diff(128) <= 1);
        assert_eq!(px[(32 * 64 + 63) * 4], 255);
        // One channel per blur level. The broadest halo reaches farthest.
        let mut blurred = load_fx(
            r#"warp_1=`shader_body {ret=step(0.5,uv_orig.x);}
comp_1=`shader_body {ret=float3(GetBlur1(uv).r,GetBlur2(uv).r,GetBlur3(uv).r);}"#,
        );
        blurred.draw(&device, &queue, &view, [64, 64], 0., &[0.; 64]);
        assert!(read_pixels().chunks_exact(4).all(|p| p[..3] == [0, 0, 0]));
        blurred.draw(&device, &queue, &view, [64, 64], 1. / 60., &[0.; 64]);
        let px = read_pixels();
        assert!(
            px[63 * 4..63 * 4 + 3].iter().all(|v| *v > 100),
            "blur corner {:?}",
            &px[63 * 4..63 * 4 + 3]
        );
        let k = (32 * 64 + 27) * 4;
        assert!(
            px[k] < px[k + 1] && px[k + 1] < px[k + 2],
            "{:?}",
            &px[k..k + 3]
        );
        // Per-frame bounds override the preset before the first composite.
        let mut ranges = load_fx(
            r#"b1n=0.1
b1x=0.9
b2n=0.25
b2x=0.75
b3n=0.3
b3x=0.6
b1ed=0
per_frame_1=blur1_min=0.15;
warp_1=`shader_body {ret=float3(0.4,0.1,0.8);}
comp_1=`shader_body {ret=float3(GetBlur1(uv).r,GetBlur2(uv).g,GetBlur3(uv).b);}"#,
        );
        for (t, expected) in [(0., [38, 64, 77]), (1. / 60., [102, 64, 153])] {
            ranges.draw(&device, &queue, &view, [64, 64], t, &[0.; 64]);
            let px = read_pixels();
            for (actual, want) in px[k..k + 3].iter().zip(expected) {
                assert!(
                    actual.abs_diff(want) <= 1,
                    "blur frame {t}: {actual} != {want}"
                );
            }
        }
        // The warp stage sees the preceding blur, not the current render target.
        let mut prior = load_fx(
            r#"warp_1=`shader_body {ret=float3(0.4,GetBlur1(uv).r,0.);}
comp_1=`shader_body {ret=tex2D(sampler_main,uv).rgb;}"#,
        );
        for (t, want) in [(0., 0u8), (0.1, 0), (0.2, 102)] {
            prior.draw(&device, &queue, &view, [64, 64], t, &[0.; 64]);
            let actual = read_pixels()[k + 1];
            assert!(actual.abs_diff(want) <= 1, "prior blur: {actual} != {want}");
        }
        let mut sampled = load_fx(
            r#"comp_1=`sampler sampler_pw_filament;
comp_2=`float4 texsize_filament;
comp_3=`shader_body {
comp_4=`ret.b=tex3D(sampler_noisevol_hq,float3(uv,time)).b;
comp_5=`ret.r=tex2D(sampler_pw_filament,float2(1.0,0.)+0.5*texsize_filament.zw).r;
comp_6=`ret.g=tex2D(sampler_noise_mq,uv).g;
comp_7=`}"#,
        );
        let mut capture = |t| {
            sampled.draw(&device, &queue, &view, [64, 64], t, &[0.; 64]);
            read_pixels()
        };
        let a = capture(0.125);
        let b = capture(0.625);
        let reference =
            image::load_from_memory(include_bytes!("../examples/textures/filament.png"))
                .unwrap()
                .to_rgba8();
        assert_eq!(a[0], reference.get_pixel(0, 0)[0]);
        assert!(a.chunks_exact(4).any(|p| p[1] != a[1]));
        assert!(a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .all(|(p, q)| p[1] == q[1]));
        assert!(a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .any(|(p, q)| p[2] != q[2]));
        // Accumulate red in the history. Only the displayed image swaps red and blue.
        let md2 = projectm_rs::parse(
            "stages",
            r#"[preset00]
MILKDROP_PRESET_VERSION=201
fWaveAlpha=0
per_frame_1=q32=0.25;
warp_1=`shader_body {
warp_3=`ret.r += q32;
warp_2=`ret = tex2D(sampler_main,uv).rgb;
warp_4=`}
comp_1=`shader_body { ret=tex2D(sampler_main,uv).bgr; ret.g=mid; }
"#,
        )
        .unwrap();
        assert_eq!(md2.shaders, ["warp", "comp"]);
        let shader_preset: Preset = md2.preset;
        let mut r = pollster::block_on(Renderer::new(&device, format, &shader_preset)).unwrap();
        for n in 1..=3 {
            r.draw(&device, &queue, &view, [64, 64], n as f32 / 60., &[0.5; 64]);
            let px = read_pixels();
            assert_eq!(px[0], 0);
            assert!(px[1].abs_diff(128) <= 1);
            assert!(px[2].abs_diff(64 * n) <= 1);
        }
        let imported = projectm_rs::parse(
            "objects",
            r#"[preset00]
fWaveAlpha=0
shapecode_0_enabled=1
shapecode_0_num_inst=2
shapecode_0_rad=0.2
shape_0_per_frame1=x=0.25+instance*0.5;y=0.75;r=1;g=0;b=0;r2=1;g2=0;b2=0;
wavecode_0_enabled=1
wavecode_0_samples=8
wavecode_0_bDrawThick=1
wave_0_init1=t1=0.25;
wave_0_per_point1=x=sample;y=t1;r=0;g=1;b=0;
"#,
        )
        .unwrap();
        let objects: Preset = imported.preset;
        let mut r = pollster::block_on(Renderer::new(&device, format, &objects)).unwrap();
        r.draw(&device, &queue, &view, [64, 64], 0., &[0.; 64]);
        let px = read_pixels();
        for x in [16, 48] {
            assert!(px[4 * (64 * 16 + x)] > 150);
        }
        assert!(px[4 * (64 * 48 + 32) + 1] > 150);
        for mode in 0..8 {
            let src=format!("[preset00]\nnWaveMode={mode}\nfWaveAlpha=100\nfWaveScale=0.4\nbWaveDots={}\nbWaveThick=1\nbAdditiveWaves=1",mode%2);
            let imported = projectm_rs::parse("wave", &src).unwrap();
            let preset: Preset = imported.preset;
            let mut r = pollster::block_on(Renderer::new(&device, format, &preset)).unwrap();
            let pcm = std::array::from_fn(|i| (i as f32 * 0.14).sin());
            r.set_waveform(&pcm);
            r.draw(&device, &queue, &view, [64, 64], 0., &[1.; 64]);
            assert!(
                read_pixels().chunks_exact(4).any(|p| p[0] > 100),
                "mode {mode}"
            );
        }
        let render = |feedback| {
            let p=Preset{scene:None,coarse:1,aspect:None,nation:false,effects:vec![],ordered:vec![],milk_fx:None,objects:vec![],milk_blur:Default::default(),milk_warp:None,milk_comp:None,pixel_warp:None,root:Default::default(),media:vec![],post:None,foreground:None,particles:vec![],shapes:vec![],order:vec![],waves:vec![],name:"flash".into(),script:toml::from_str::<script::Source>("init = 'counter = 0'\nframe = 'counter = counter + 1'").unwrap().compile().unwrap(),feedback,fragment:"fn visualize(uv:vec2f)->vec3f {return vec3f(select(0.,1.,state(0u)==1. && distance(uv*64.,vec2f(48.,32.))<2.));}".into()};
            let mut r = pollster::block_on(Renderer::new(&device, format, &p)).unwrap();
            for t in [0., 1. / 60., 2. / 60.] {
                r.draw(&device, &queue, &view, [64, 64], t, &[0.; 64]);
            }
            let pixels = read_pixels();
            let mut sums = [0f32; 3];
            for (i, p) in pixels.chunks_exact(4).enumerate() {
                let v = p[0] as f32;
                sums[0] += v;
                sums[1] += v * ((i % 64) as f32 + 0.5);
                sums[2] += v * ((i / 64) as f32 + 0.5);
            }
            (sums[0], sums[1] / sums[0], sums[2] / sums[0])
        };
        let f = toml::from_str::<Feedback<Value>>("decay = 0.5")
            .unwrap()
            .compile(&[])
            .unwrap();
        assert_eq!(render(None).0, 0.);
        let (energy, x, y) = render(Some(f));
        assert!((energy - 12. * 64.).abs() < 13. && x == 48. && y == 32.);
        let effect = |line: &str| {
            render(Some(
                toml::from_str::<Feedback<Value>>(&format!("decay = 0.5\n{line}"))
                    .unwrap()
                    .compile(&[])
                    .unwrap(),
            ))
        };
        assert!(effect("zoom = '3 + 3'").1 > 50.);
        assert!(effect("rotation = 6.0").2 > 34.);
        assert!(effect("warp = '180 * dt'").2 < 31.8);
    }
}
#[cfg(test)]
#[test]
fn the_wave_starts_where_its_bass_rises() {
    let from = |shift: usize| {
        let mut pcm = [0.; 2048];
        for (i, v) in pcm.iter_mut().enumerate() {
            let t = (i + shift) as f32 * std::f32::consts::TAU / 500.;
            *v = t.sin() + 0.2 * (t * 25.).sin();
        }
        wave_start(&pcm)
    };
    for shift in [10, 130, 400] {
        let at = (from(shift) as usize + shift) % 500;
        assert!(at.min(500 - at) < 12, "{shift}: {at}");
    }
    assert_eq!(wave_start(&[0.; 2048]), 0.);
}
