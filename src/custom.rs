//! MilkDrop object-local register banks and ordered point evaluation.
use crate::{
    eel::{self, Block, Buffer, Global},
    expr::{Inputs, BUILTINS},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wgpu::*;

pub const FIELDS: &[&str] = &[
    "x",
    "y",
    "r",
    "g",
    "b",
    "a",
    "rad",
    "ang",
    "sides",
    "thick",
    "additive",
    "textured",
    "tex_ang",
    "tex_zoom",
    "r2",
    "g2",
    "b2",
    "a2",
    "border_r",
    "border_g",
    "border_b",
    "border_a",
    "instance",
    "num_inst",
    "samples",
    "sample",
    "value1",
    "value2",
    "dots",
    "spectrum_mode",
    "scaling",
    "smoothing",
    "sep",
];
const N: usize = eel::VARS + FIELDS.len() + 40;
type Bank = [f32; N];

type Instance = [f32; 24];
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Source {
    pub kind: String,
    pub init: Vec<String>,
    pub per_frame: Vec<String>,
    pub per_point: Vec<String>,
    pub persistent_points: bool,
    pub wave_scale: Option<f32>,
    pub image: Option<String>,
    // Older exports enabled projectM colors and interpolation only.
    pub projectm: bool,
    pub projectm_runtime: bool,
    pub params: BTreeMap<String, f32>,
    #[serde(skip)]
    pub(crate) symbols: Vec<String>,
}
fn names() -> Vec<String> {
    FIELDS
        .iter()
        .map(|k| k.to_string())
        .chain((1..=32).map(|i| format!("q{i}")))
        .chain((1..=8).map(|i| format!("t{i}")))
        .collect()
}
fn declare(key: &str, symbols: &mut Vec<String>) -> Result<(usize, usize)> {
    ensure!(
        !key.is_empty()
            && key.len() <= 60
            && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && !key.as_bytes()[0].is_ascii_digit()
            && (!BUILTINS[..17].contains(&key) || matches!(key, "beat" | "vol" | "pi"))
            && !matches!(key, "instance" | "num_inst"),
        "invalid local variable {key}"
    );
    let slot = if let Some(i) = symbols.iter().position(|v| v == key) {
        i
    } else {
        ensure!(symbols.len() < N, "too many local variables");
        symbols.push(key.to_owned());
        symbols.len() - 1
    };
    Ok((slot, symbols.len()))
}
/// MilkDrop reads of a name that is assigned later (or on the previous point or
/// frame) see zero, so declare every plain identifier before compiling.
fn predeclare(stmt: &str, symbols: &mut Vec<String>) {
    let bytes = stmt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let name = &stmt[start..i];
            let tail = stmt[i..].trim_start();
            // Keep the built-in value until a local shadows it.
            if !tail.starts_with('(')
                && eel::register(name).is_none()
                && (!BUILTINS[..17].contains(&name)
                    || (tail.starts_with('=') && !tail.starts_with("==")))
            {
                let _ = declare(name, symbols);
            }
        } else if bytes[i].is_ascii_digit() {
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
}
impl Source {
    pub fn accept(&mut self, phase: usize, stmt: &str) -> bool {
        if self.symbols.is_empty() {
            self.symbols = names();
        }
        let block = match phase {
            0 => &mut self.init,
            1 => &mut self.per_frame,
            2 if self.kind == "wave" => &mut self.per_point,
            _ => return false,
        };
        if block.len() >= 128 {
            return false;
        }
        let len = self.symbols.len();
        predeclare(stmt, &mut self.symbols);
        if eel::compile(stmt, &mut self.symbols, declare, self.projectm_runtime).is_err() {
            self.symbols.truncate(len);
            return false;
        }
        block.push(stmt.to_owned());
        true
    }
    pub fn compile(self, globals: &[String]) -> Result<Object> {
        ensure!(
            matches!(self.kind.as_str(), "wave" | "shape"),
            "unknown object type"
        );
        let shape = self.kind == "shape";
        ensure!(
            !shape || self.per_point.is_empty(),
            "per_point requires wave"
        );
        let mut symbols = names();
        let mut base = [0.; N];
        // x,y,rgba, radius, angle, sides
        base[..9].copy_from_slice(&[0.5, 0.5, 1., 1., 1., 1., 0.2, 0., 4.]);
        base[13] = 1.;
        base[23] = 1.;
        base[24] = 512.;
        base[30] = 1.;
        if self.projectm_runtime {
            if shape {
                base[2..7].copy_from_slice(&[1., 0., 0., 1., 0.1]);
                base[14..22].copy_from_slice(&[0., 1., 0., 0., 1., 1., 1., 0.]);
            } else {
                base[31] = 0.5;
            }
        }
        for (k, &v) in &self.params {
            let i = FIELDS
                .iter()
                .position(|s| *s == k)
                .context("unsupported object field")?;
            ensure!(v.is_finite(), "non-finite object value");
            base[i] = v;
        }
        let edge = base[2..6].to_owned();
        for (i, key) in ["r2", "g2", "b2", "a2"].iter().enumerate() {
            if !self.projectm_runtime && !self.params.contains_key(*key) {
                base[14 + i] = edge[i];
            }
        }
        let mut compile = |src: Vec<String>| -> Result<Block> {
            ensure!(src.len() <= 128, "object block too long");
            src.iter()
                .map(|stmt| {
                    predeclare(stmt, &mut symbols);
                    eel::compile(stmt, &mut symbols, declare, self.projectm_runtime)
                })
                .collect()
        };
        let init = compile(self.init)?;
        let frame = compile(self.per_frame)?;
        let mut point = compile(self.per_point)?;
        for statement in &mut point {
            statement.compact_point();
        }
        let q = (1..=32)
            .filter_map(|i| {
                globals
                    .iter()
                    .position(|k| k == &format!("m_q{i}"))
                    .map(|g| (FIELDS.len() + i - 1, g))
            })
            .collect();
        let instances = if shape {
            (base[23] as usize).clamp(1, 1024)
        } else {
            1
        };
        base[23] = instances as f32;
        Ok(Object {
            shape,
            base,
            init,
            frame,
            point,
            persistent_points: self.persistent_points,
            wave_scale: self.wave_scale.unwrap_or(1.),
            image: self.image,
            projectm: self.projectm,
            projectm_runtime: self.projectm_runtime,
            q,
            instances,
        })
    }
}
#[derive(Clone)]
pub struct Object {
    shape: bool,
    base: Bank,
    init: Block,
    frame: Block,
    point: Block,
    persistent_points: bool,
    wave_scale: f32,
    pub(crate) image: Option<String>,
    projectm: bool,
    projectm_runtime: bool,
    q: Vec<(usize, usize)>,
    instances: usize,
}
struct State {
    object: Object,
    locals: Vec<Bank>,
    point_vars: Bank,
    initialized: usize,
    local: Buffer,
}
impl State {
    fn new(object: &Object) -> Self {
        Self {
            object: object.clone(),
            point_vars: [0.; N],
            locals: vec![object.base; object.instances],
            initialized: 0,
            local: Buffer::default(),
        }
    }
    fn update(
        &mut self,
        input: &Inputs,
        pcm: &[f32; 2048],
        bands: &[f32; 64],
        stereo: Option<&Stereo>,
        analyzer: Option<&crate::milk_audio::Analyzer>,
        out: &mut Vec<Instance>,
        g: &mut Global,
    ) {
        let o = &self.object;
        for (index, local) in self.locals.iter_mut().enumerate() {
            let mut v = *local;
            for &(dst, src) in &o.q {
                v[dst] = input.vars[src];
            }
            v[22] = index as f32;
            if index >= self.initialized {
                if eel::run(&o.init, input, &mut v, &mut self.local, g).is_none() {
                    return;
                }
                *local = v;
                self.initialized = index + 1;
            }
            if eel::run(&o.frame, input, &mut v, &mut self.local, g).is_none() {
                return;
            }
            // Ordinary frame locals persist. Properties and t registers restart
            // from init values; q registers read a fresh copy of the preset scope.
            let user = FIELDS.len() + 40;
            local[user..].copy_from_slice(&v[user..]);
            if o.shape {
                let mut row = [0.; 24];
                row[..4].copy_from_slice(&[
                    v[0],
                    1. - v[1],
                    v[6] * 0.5,
                    // projectM puts the first polygon vertex at ang + 45 degrees.
                    std::f32::consts::FRAC_PI_4 - v[7],
                ]);
                row[4..8].copy_from_slice(&[
                    if o.projectm_runtime {
                        v[8].trunc().clamp(3., 100.)
                    } else {
                        v[8].round().clamp(3., 128.)
                    },
                    if v[9] != 0. { 3. } else { 1. },
                    v[10],
                    v[11],
                ]);
                row[8..12].copy_from_slice(&v[2..6]);
                row[12..20].copy_from_slice(&v[14..22]);
                if o.projectm {
                    wrap_color(&mut row[8..16]);
                }
                row[20] = v[12];
                row[21] = v[13];
                row[22] = if o.image.is_some() { 1. } else { 0. };
                out.push(row);
            } else {
                // projectM keeps a separate waveform point context across frames.
                // Only builtins and q/t registers are refreshed from frame state.
                if o.persistent_points {
                    v[user..].copy_from_slice(&self.point_vars[user..]);
                }
                let count = (v[24] as usize).min(512);
                let dots = v[28] != 0.;
                let spectrum = v[29] != 0.;
                if o.projectm_runtime && count < 2 {
                    continue;
                }
                let mut samples = [[0.; 512]; 2];
                if let Some(audio) = analyzer.filter(|_| o.projectm_runtime) {
                    let sampling = crate::wave_samples::Sampling {
                        spectrum,
                        separation: o.base[32] as usize,
                        smoothing: o.base[31],
                        scale: o.base[30] * o.wave_scale,
                    };
                    for (ch, out) in samples.iter_mut().enumerate() {
                        let source: &[f32] = if spectrum {
                            &audio.spectrum[ch]
                        } else {
                            &audio.waveform[ch]
                        };
                        sampling.fill(source, &mut out[..count]);
                    }
                }
                let mut points = [[0.; 6]; 512];
                let base = v;
                let mut smooth = [0.; 2];
                for i in 0..count {
                    let u = if o.projectm_runtime {
                        i as f32 * (1. / (count - 1) as f32)
                    } else {
                        i as f32 / (count - 1).max(1) as f32
                    };
                    v[..6].copy_from_slice(&base[..6]);
                    v[25] = u;
                    if o.projectm_runtime {
                        v[26] = samples[0][i];
                        v[27] = samples[1][i];
                        v[0] = 0.5 + v[26];
                        v[1] = 0.5 + v[27];
                    } else {
                        for ch in 0..2 {
                            let sep = base[32] * if ch == 0 { -0.5 } else { 0.5 };
                            let val = if spectrum {
                                let b = stereo.map_or(bands, |s| &s.bands[ch]);
                                let f = (u * 63. + sep).clamp(0., 63.);
                                let k = f as usize;
                                b[k] + (b[(k + 1).min(63)] - b[k]) * f.fract()
                            } else {
                                let samples = stereo.map_or(pcm, |s| &s.pcm[ch]);
                                samples[(2048. - count as f32 + i as f32 + sep).clamp(0., 2047.)
                                    as usize]
                            };
                            let mix = if i == 0 { 0. } else { base[31].clamp(0., 0.99) };
                            smooth[ch] = smooth[ch] * mix + val * (1. - mix);
                            v[26 + ch] = smooth[ch] * base[30];
                        }
                        v[0] = u;
                        v[1] = 0.5 + 0.25 * (v[26] + v[27]);
                    }
                    if eel::run(&o.point, input, &mut v, &mut self.local, g).is_none() {
                        return;
                    }
                    points[i] = [v[0], 1. - v[1], v[2], v[3], v[4], v[5]];
                    if o.projectm {
                        wrap_color(&mut points[i][2..]);
                    }
                }
                let mut prev = [0.; 6];
                for (i, pt) in wave_points(&points[..count], o.projectm).enumerate() {
                    if dots {
                        prev = pt;
                    }
                    if i > 0 || dots {
                        let mut row = [0.; 24];
                        row[..4].copy_from_slice(&[prev[0], prev[1], pt[0], pt[1]]);
                        row[5] = if dots && base[9] != 0. { 2. } else { 1. };
                        row[7] = if dots {
                            -1.
                        } else if base[9] != 0. {
                            1.
                        } else {
                            0.
                        };
                        row[6] = base[10];
                        row[8..12].copy_from_slice(&prev[2..]);
                        row[12..16].copy_from_slice(&pt[2..]);
                        out.push(row);
                    }
                    prev = pt;
                }
                if o.persistent_points {
                    self.point_vars[user..].copy_from_slice(&v[user..]);
                }
            }
        }
    }
}

// Renderer::Color::Modulo wraps vertex colors before interpolation.
fn wrap_color(channels: &mut [f32]) {
    const PERIOD: f32 = 256. / 255.;
    for c in channels {
        *c = (*c % PERIOD + PERIOD) % PERIOD;
    }
}

// CustomWaveform::SmoothWave inserts one midpoint per pair, even for dots.
// Clamp the outer samples at both ends and keep the left sample's color.
fn wave_points(points: &[[f32; 6]], smooth: bool) -> impl Iterator<Item = [f32; 6]> + '_ {
    points.iter().enumerate().flat_map(move |(i, &point)| {
        let middle = (smooth && i + 1 < points.len()).then(|| {
            let mut mid = point;
            for k in 0..2 {
                mid[k] = (-0.15 * points[i.saturating_sub(1)][k]
                    + 1.15 * point[k]
                    + 1.15 * points[i + 1][k]
                    - 0.15 * points[(i + 2).min(points.len() - 1)][k])
                    * 0.5;
            }
            mid
        });
        std::iter::once(point).chain(middle)
    })
}

#[derive(Clone)]
pub struct Stereo {
    pub pcm: [[f32; 2048]; 2],
    pub bands: [[f32; 64]; 2],
}
fn thick(row: &Instance) -> bool {
    row[4] == 0. && row[7] > 0.
}
pub struct Layer {
    pipeline: RenderPipeline,
    states: Vec<State>,
    buffer: wgpu::Buffer,
    rows: Vec<Instance>,
    batches: Vec<(std::ops::Range<u32>, usize, bool)>,
    pub stereo: Option<Box<Stereo>>,
}
impl Layer {
    pub fn new(
        d: &Device,
        targets: &[Option<ColorTargetState>],
        objects: &[Object],
        resources: &crate::milk_textures::Resources,
    ) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Custom objects"),
            source: ShaderSource::Wgsl(
                format!(
                    "{}{}{}",
                    crate::HEADER,
                    crate::overlay::MASK,
                    include_str!("custom.wgsl")
                )
                .into(),
            ),
        });
        let mut outputs = targets.to_vec();
        for o in outputs.iter_mut().flatten() {
            // Colour is premultiplied. Alpha follows projectM's GL_SRC_ALPHA blend,
            // so the stored frame's alpha drops under translucent shapes and
            // textured shapes later scale by it.
            o.blend = Some(BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::One,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent {
                    src_factor: BlendFactor::SrcAlpha,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                },
            });
        }
        let attrs = vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4];
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Custom objects"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: "vertex",
                buffers: &[VertexBufferLayout {
                    array_stride: 96,
                    step_mode: VertexStepMode::Instance,
                    attributes: &attrs,
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: "feedback",
                targets: &outputs,
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let capacity = objects
            .iter()
            .map(|o| {
                if o.shape {
                    o.instances
                } else if o.projectm {
                    1023
                } else {
                    512
                }
            })
            .sum::<usize>();
        let buffer = d.create_buffer(&BufferDescriptor {
            label: Some("MilkDrop instances"),
            size: (96 * capacity) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            states: objects
                .iter()
                .map(|o| {
                    let mut state = State::new(o);
                    // History UVs use the viewport aspect when the image is unavailable.
                    if o.image
                        .as_deref()
                        .is_some_and(|key| resources.shape_view(key).is_none())
                    {
                        state.object.image = None;
                    }
                    state
                })
                .collect(),
            rows: Vec::with_capacity(capacity),
            batches: Vec::with_capacity(objects.len()),
            buffer,
            stereo: None,
        }
    }
    pub fn layout_pipeline(&self) -> &RenderPipeline {
        &self.pipeline
    }
    pub fn update(
        &mut self,
        q: &Queue,
        input: &Inputs,
        pcm: &[f32; 2048],
        bands: &[f32; 64],
        analyzer: Option<&crate::milk_audio::Analyzer>,
        g: &mut Global,
    ) {
        self.rows.clear();
        self.batches.clear();
        for (index, state) in self.states.iter_mut().enumerate() {
            let start = self.rows.len();
            state.update(
                input,
                pcm,
                bands,
                self.stereo.as_deref(),
                analyzer,
                &mut self.rows,
                g,
            );
            let end = self.rows.len();
            if end > start {
                self.batches
                    .push((start as u32..end as u32, index, thick(&self.rows[start])));
            }
        }
        if !self.rows.is_empty() {
            q.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.rows));
        }
    }
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.states.iter().map(|state| &state.object)
    }
    pub fn draw<'a>(
        &'a self,
        pass: &mut RenderPass<'a>,
        group: &'a BindGroup,
        images: &'a [Option<BindGroup>],
    ) {
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        for (range, index, thick) in &self.batches {
            pass.set_bind_group(0, images[*index].as_ref().unwrap_or(group), &[]);
            pass.draw(0..if *thick { 24 } else { 6 }, range.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_object_exports_keep_original_defaults() {
        let src: Source = toml::from_str("kind='shape'\nprojectm=true").unwrap();
        let obj = src.compile(&[]).unwrap();
        assert!(obj.projectm && !obj.projectm_runtime);
        assert_eq!(obj.base[6], 0.2);
        assert_eq!(obj.base[14..18], obj.base[2..6]);
    }
    #[test]
    fn projectm_shape_defaults_and_sides() {
        let mut src = Source {
            kind: "shape".into(),
            projectm: true,
            projectm_runtime: true,
            ..Default::default()
        };
        src.params.insert("sides".into(), 128.);
        let mut state = State::new(&src.compile(&[]).unwrap());
        let mut rows = vec![];
        state.update(
            &Inputs::new(0., 0., 0., &[0.; 64]),
            &[0.; 2048],
            &[0.; 64],
            None,
            None,
            &mut rows,
            &mut Global::default(),
        );
        assert_eq!(rows[0][2], 0.05);
        assert_eq!(rows[0][4], 100.);
        assert_eq!(
            rows[0][8..20],
            [0.9999999, 0., 0., 0.9999999, 0., 0.9999999, 0., 0., 1., 1., 1., 0.]
        );
    }
    #[test]
    fn projectm_stereo_points_use_aligned_signal() {
        let mut src = Source {
            kind: "wave".into(),
            projectm: true,
            projectm_runtime: true,
            wave_scale: Some(2.),
            ..Default::default()
        };
        src.params.insert("samples".into(), 2.);
        let mut audio = crate::milk_audio::Analyzer::default();
        audio.waveform[0].fill(10.);
        audio.waveform[1].fill(-20.);
        let mut state = State::new(&src.compile(&[]).unwrap());
        let mut rows = vec![];
        state.update(
            &Inputs::new(0., 0., 0., &[0.; 64]),
            &[0.; 2048],
            &[0.; 64],
            None,
            Some(&audio),
            &mut rows,
            &mut Global::default(),
        );
        assert!((rows[0][0] - 0.58).abs() < 1e-6);
        assert!((rows[0][1] - 0.66).abs() < 1e-6);
    }
    #[test]
    fn projectm_vertex_colors_wrap_at_256_steps() {
        let mut c = [-1. / 255., 1., 256. / 255., 257. / 255.];
        wrap_color(&mut c);
        for (actual, expected) in c.into_iter().zip([1., 1., 0., 1. / 255.]) {
            assert!((actual - expected).abs() < 1e-6);
        }
    }
    #[test]
    fn smooth_wave_clamps_edges_and_copies_left_color() {
        let points = [[0.; 6], [1.; 6], [1.; 6]];
        let result: Vec<_> = wave_points(&points, true).collect();
        assert_eq!(result.len(), 5);
        assert_eq!(result[1], [0.5, 0.5, 0., 0., 0., 0.]);
        assert!((result[3][0] - 1.075).abs() < 1e-6);
        assert_eq!(result[4], points[2]);
        assert_eq!(wave_points(&points, false).collect::<Vec<_>>(), points);
    }
    #[test]
    fn long_point_accumulator_survives_frames_independently() {
        let mut src = Source {
            persistent_points: true,
            kind: "wave".into(),
            ..Default::default()
        };
        src.params.insert("samples".into(), 2.);
        assert!(src.accept(1, "drift=100"));
        let sum = "drift=drift".to_owned() + &"+equal(sample,0)*equal(sample,0)*1".repeat(19);
        assert!(src.accept(2, &sum));
        assert!(src.accept(2, "x=drift"));
        let mut state = State::new(&src.compile(&[]).unwrap());
        for expected in [19., 38.] {
            let mut rows = vec![];
            state.update(
                &Inputs::new(0., 0., 0., &[0.; 64]),
                &[0.; 2048],
                &[0.; 64],
                None,
                None,
                &mut rows,
                &mut Global::default(),
            );
            assert_eq!(rows[0][0], expected);
        }
    }
    #[test]
    fn writable_point_inputs_and_object_locals() {
        let mut src = Source {
            kind: "wave".into(),
            ..Default::default()
        };
        for stmt in [
            "sample=1-sample",
            "value1=sample",
            "pi=0.25",
            "beat=pi",
            "vol=beat+value1",
            "x=vol",
        ] {
            assert!(src.accept(2, stmt));
        }
        let mut state = State::new(&src.compile(&[]).unwrap());
        let mut rows = vec![];
        state.update(
            &Inputs::new(0., 0., 0., &[0.; 64]),
            &[0.; 2048],
            &[0.; 64],
            None,
            None,
            &mut rows,
            &mut Global::default(),
        );
        assert_eq!(rows[0][0], 1.25);
        assert_eq!(rows.last().unwrap()[2], 0.25);
    }
    #[test]
    fn only_thick_lines_repeat() {
        let mut row = [0.; 24];
        for (sides, flag, expected) in [(0., -1., false), (0., 1., true), (4., 1., false)] {
            row[4] = sides;
            row[7] = flag;
            assert_eq!(thick(&row), expected);
        }
    }
    #[test]
    fn shared_registers_and_object_memory() {
        let mut g = Global::default();
        let input = Inputs::new(0., 0., 0., &[0.; 64]);
        let mut rows = vec![];
        for (frame, x, y) in [
            (
                "i=0;while(i<3)(i+=1);reg99=i/4;gmegabuf(0)=0.25;megabuf(0)=0.5",
                0.75,
                0.25,
            ),
            ("while(0)(reg99=0)", 0.75, 0.75),
        ] {
            let mut src = Source {
                kind: "shape".into(),
                ..Default::default()
            };
            for stmt in eel::statements(frame) {
                assert!(src.accept(1, stmt));
            }
            assert!(src.accept(1, "x=reg99"));
            assert!(src.accept(1, "y=gmegabuf(0)+megabuf(0)"));
            let mut state = State::new(&src.compile(&[]).unwrap());
            state.update(
                &input,
                &[0.; 2048],
                &[0.; 64],
                None,
                None,
                &mut rows,
                &mut g,
            );
            assert_eq!(rows.last().unwrap()[..2], [x, y]);
        }
    }
    #[test]
    fn local_registers_and_stereo() {
        let mut src = Source {
            kind: "wave".into(),
            ..Default::default()
        };
        src.params.insert("samples".into(), 3.);
        src.params.insert("dots".into(), 1.);
        assert!(src.accept(0, "t1=0.125"));
        for stmt in ["phase=phase+0.125", "t1=t1+phase"] {
            assert!(src.accept(1, stmt));
        }
        for stmt in [
            "q1=q1+0.125",
            "x=q1",
            "y=t1",
            "r=value1",
            "g=value2",
            "b=sample",
            "flip=(flip+1)%2",
            "a=flip",
        ] {
            assert!(src.accept(2, stmt));
        }
        let obj = src.compile(&["m_q1".into()]).unwrap();
        let mut state = State::new(&obj);
        let stereo = Stereo {
            pcm: [[0.25; 2048], [0.75; 2048]],
            bands: [[0.; 64]; 2],
        };
        let mut input = Inputs::new(0., 0., 0., &[0.; 64]);
        input.vars[0] = 0.25;
        let mut rows = vec![];
        for (s, y) in [(&mut state, 0.75), (&mut State::new(&obj), 0.75)] {
            rows.clear();
            s.update(
                &input,
                &[0.; 2048],
                &[0.; 64],
                Some(&stereo),
                None,
                &mut rows,
                &mut Global::default(),
            );
            assert_eq!(rows[0][1], y);
            assert_eq!(&rows[1][8..12], &[0.25, 0.75, 0.5, 0.]);
            assert_eq!(rows[2][0], 0.625);
        }
        rows.clear();
        state.update(
            &input,
            &[0.; 2048],
            &[0.; 64],
            None,
            None,
            &mut rows,
            &mut Global::default(),
        );
        assert_eq!(&rows[0][..2], &[0.375, 0.625]);
        assert_eq!(rows[0][11], 1.);
    }
}
