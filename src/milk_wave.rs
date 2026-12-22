//! Built-in MilkDrop modes. Geometry follows projectM 4.2 (569b46e).
use crate::{
    expr::{Expr, Inputs},
    overlay::Overlay,
    wave::Wave,
    Value,
};
use serde::{Deserialize, Serialize};
use std::ops::Range;
use wgpu::*;
const N: usize = 480;

type Point = [f32; 2];
type Vertex = [f32; 6];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub wave_mode: Value,
    pub wave_mystery: Value,
    pub wave_scale: Value,
    pub wave_usedots: Value,
    pub wave_thick: Value,
    pub wave_additive: Value,
    pub wave_brighten: Value,
    pub smoothing: f32,
    pub volume: Option<[f32; 2]>,
}
#[derive(Clone)]
pub struct Settings {
    mode: Expr,
    param: Expr,
    scale: Expr,
    dots: Expr,
    thick: Expr,
    add: Expr,
    bright: Expr,
    smoothing: f32,
    volume: Option<[f32; 2]>,
}
impl Source {
    pub fn compile(self, names: &[String]) -> anyhow::Result<Settings> {
        anyhow::ensure!(self.smoothing.is_finite(), "invalid wave smoothing");
        Ok(Settings {
            mode: self.wave_mode.compile(names)?,
            param: self.wave_mystery.compile(names)?,
            scale: self.wave_scale.compile(names)?,
            dots: self.wave_usedots.compile(names)?,
            thick: self.wave_thick.compile(names)?,
            add: self.wave_additive.compile(names)?,
            bright: self.wave_brighten.compile(names)?,
            smoothing: self.smoothing.clamp(0., 1.),
            volume: self.volume,
        })
    }
}

// Intersect the reference line with an overscanned viewport.
fn line(angle: f32, offset: f32) -> (Point, Point, Point) {
    let (s, c) = angle.sin_cos();
    let (ny, nx) = (angle + 1.57).sin_cos();
    let normal = [nx, ny];
    let origin = [offset * nx, offset * ny];
    let axis = [c, s];
    let (mut lo, mut hi) = (-3f32, 3f32);
    for j in 0..2 {
        if axis[j].abs() > 1e-6 {
            let a = (-1.1 - origin[j]) / axis[j];
            let b = (1.1 - origin[j]) / axis[j];
            lo = lo.max(a.min(b));
            hi = hi.min(a.max(b));
        }
    }
    (
        std::array::from_fn(|j| origin[j] + lo * axis[j]),
        std::array::from_fn(|j| (hi - lo) * axis[j]),
        normal,
    )
}

struct Geometry {
    mode: u8,
    center: Point,
    param: f32,
    time: f32,
    size: [u32; 2],
    wave_alpha: f32,
    volume: f32,
    mod_volume: bool,
}
impl Geometry {
    fn trace(&self, pcm: &[[f32; 512]; 2], second: bool, points: &mut [Point; N]) -> usize {
        let [l, r] = pcm;
        let [x, y] = self.center;
        let [w, h] = self.size;
        let aspect = [(h as f32 / w as f32).min(1.), (w as f32 / h as f32).min(1.)];
        let mode = self.mode;
        let mut m = self.param;
        if matches!(mode, 0 | 1 | 4) && m.abs() > 1. {
            m = (m + 1.).rem_euclid(2.) - 1.;
        }
        let reduce = |mut n: usize| {
            if n > w as usize / 3 {
                n /= 3;
            }
            n
        };
        let n = match mode {
            6 | 7 | 9 | 10 | 11 => reduce(N / 2),
            0 | 1 | 12 | 13 | 14 | 15 => N / 2,
            4 => reduce(N),
            2 | 3 | 5 => N,
            8 => 256,
            _ => N / 2,
        };
        let start = (N - n) / 2;
        let (s, c) = (self.time * 0.3).sin_cos();
        let place = |a: f32, b: f32| [x + a * aspect[0], y + b * aspect[1]];
        let line_point = |angle: f32, t: f32, delta: f32| -> Point {
            let (base, span, normal) = line(angle, x);
            std::array::from_fn(|j| base[j] + span[j] * t + normal[j] * delta)
        };
        for i in 0..n {
            let t = i as f32 / n as f32;
            let k = i + start;
            points[i] = match mode {
                0 | 1 => {
                    let (radius, angle) = if mode == 0 {
                        let mut sample = r[k];
                        if i < n / 10 {
                            let mix = 0.5 + 0.5 * (t * 10. * std::f32::consts::PI).cos();
                            sample += (r[k + n] - sample) * mix;
                        }
                        (0.5 + m + 0.4 * sample, 6.28 * t + self.time * 0.2)
                    } else {
                        (0.53 + m + 0.43 * r[i], 1.57 * l[i + 32] + self.time * 2.3)
                    };
                    place(radius * angle.cos(), radius * angle.sin())
                }
                2 | 3 => place(r[i], l[i + 32]),
                4 => {
                    let p = [x + 2. * t - 1. + 0.44 * r[k + 25], y + 0.47 * l[k]];
                    if i < 2 {
                        p
                    } else {
                        let gain = 0.7 + 0.25 * m;
                        std::array::from_fn(|j| {
                            p[j] * (1. - gain) + gain * (2. * points[i - 1][j] - points[i - 2][j])
                        })
                    }
                }
                5 => {
                    let a = r[i] * l[i + 32] + l[i] * r[i + 32];
                    let b = r[i] * r[i] - l[i + 32] * l[i + 32];
                    place(a * c - b * s, a * s + b * c)
                }
                6 => line_point(1.57 * m, t, l[k] * 0.25),
                7 => {
                    let sep = ((y + 1.) * 0.5).powi(2);
                    let delta = if second {
                        r[k] * 0.25 - sep
                    } else {
                        l[k] * 0.25 + sep
                    };
                    line_point(1.57 * m, t, delta)
                }
                8 => {
                    let f = (l[i * 2] + l[i * 2 + 1]).max(1e-6).ln() * 0.1;
                    line_point(1.57 * m, t, f)
                }
                9 => line_point(1.57 * m, t, l[k] * 0.35),
                10 => {
                    if second {
                        line_point(0.75 + m * 3.15, t, r[k] * 0.35)
                    } else {
                        line_point(-0.75 + m * 3.15, t, l[k] * 0.35)
                    }
                }
                11 => {
                    let mut p = line_point(1.57, t, (if second { r[k] } else { l[k] }) * 0.35);
                    p[0] += if second { 0.45 } else { -0.45 };
                    p
                }
                12 => {
                    let mut alpha = self.wave_alpha * 1.25;
                    if self.mod_volume {
                        alpha *= self.volume;
                    }
                    alpha = alpha.clamp(0., 1.);
                    let rad = 0.63 + 0.23 * r[i] + m;
                    let ang = l[i + 32] * 0.9 + self.time * 3.3;
                    place(rad * (ang + alpha).cos(), rad * ang.sin())
                }
                13 => {
                    let mut radius = 0.7 + 0.4 * r[k] + m;
                    let angle = i as f32 / (n - 1) as f32 * 6.28 + self.time * 0.2;
                    let tenths = n as f32 * 0.1;
                    if (i as f32) < n as f32 / radius {
                        let mut mix = i as f32 / tenths;
                        mix = 0.5 - 0.5 * (mix * 3.1416).cos();
                        let radius2 = 0.5 + 0.4 * r[k] + m;
                        radius = radius2 * (1. - mix) + radius * mix;
                    }
                    place(radius * angle.cos(), radius * angle.sin())
                }
                14 => {
                    let angle = i as f32 / (n - 1) as f32 * 6.28 + self.time * 0.2;
                    let tenths = n as f32 * 0.1;
                    let base = 0.7 + 0.7 * r[k] + m;
                    let mut radius = base;
                    if (i as f32) < n as f32 / base {
                        let mut mix = i as f32 / tenths;
                        mix = 0.7 - 0.7 * (mix * 3.1416).cos();
                        let radius2 = 0.7 + 0.7 * r[k] + m;
                        radius = radius2 * (1. - mix) + base * mix * 0.25;
                    }
                    let cpi = 3.1416f32.cos();
                    [
                        radius * (angle * 3.1416).cos() * aspect[0] / 1.5 + x * cpi,
                        radius * (angle - self.time / 3.).sin() * aspect[1] / 1.5 + y * cpi,
                    ]
                }
                _ => {
                    let angle = l[i + 32] * 1.57 + self.time * 2.;
                    [
                        self.time.cos() / 2.
                            + (angle * 2.
                                + (self.time / if angle.abs() < 1e-6 { 1e-6 } else { angle })
                                    .tan())
                            .cos(),
                        self.time.sin() * 2. * (angle * 3.14).sin() * aspect[1] / 2.8 + y,
                    ]
                }
            };
        }
        n
    }
}
/// Refresh one channel, then apply projectM's scale and IIR smoothing. Waveform
/// input fills only `N` samples. projectM keeps the filtered tail between frames,
/// so it is kept here too, but with a limit because large scales amplify it.
fn filter(buf: &mut [f32; 512], input: &[f32], factor: f32, smoothing: f32) {
    const LIMIT: f32 = 1e9;
    buf[..input.len()].copy_from_slice(input);
    buf[0] *= factor;
    let mix = factor * (1. - smoothing);
    for i in 1..buf.len() {
        buf[i] = (buf[i] * mix + buf[i - 1] * smoothing).clamp(-LIMIT, LIMIT);
    }
}
struct Batch {
    range: Range<u32>,
    dots: bool,
    repeat: u32,
}
pub struct Layer {
    lines: Overlay,
    dots: Overlay,
    buffer: Buffer,

    aligned: [[f32; N]; 2],
    spectrum: [[f32; 512]; 2],
    data: Vec<[[f32; 512]; 2]>,
    /// Whether `data` currently holds spectrum values.
    spectral: Vec<bool>,
    vertices: Vec<Vertex>,
    batches: Vec<Batch>,
}
impl Layer {
    pub fn new(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        count: usize,
    ) -> Self {
        let cap = count * 2 * N;
        Self {
            lines: Overlay::milk(d, uniform, targets, PrimitiveTopology::LineStrip),
            dots: Overlay::milk(d, uniform, targets, PrimitiveTopology::PointList),
            buffer: d.create_buffer(&BufferDescriptor {
                label: Some("MilkDrop wave vertices"),
                size: (cap * std::mem::size_of::<Vertex>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),

            aligned: [[0.; N]; 2],
            spectrum: [[0.; 512]; 2],
            data: vec![[[0.; 512]; 2]; count],
            spectral: vec![false; count],
            vertices: Vec::with_capacity(cap),
            batches: Vec::with_capacity(2 * count),
        }
    }
    pub fn set_aligned(&mut self, pcm: &[[f32; N]; 2]) {
        for (dst, src) in self.aligned.iter_mut().zip(pcm) {
            for (x, y) in dst.iter_mut().zip(src) {
                *x = *y / 128.;
            }
        }
    }
    pub fn set_spectrum(&mut self, pcm: &[[f32; 512]; 2]) {
        self.spectrum = *pcm;
    }
    pub fn update(
        &mut self,
        q: &Queue,
        waves: &[Wave],
        input: &Inputs,
        slots: &[f32],
        size: [u32; 2],
        time: f32,
    ) {
        self.vertices.clear();
        self.batches.clear();

        for (index, (wave, v)) in waves.iter().zip(slots.chunks_exact(12)).enumerate() {
            let Some(cfg) = &wave.milk else { continue };
            let mode = (cfg.mode.eval(input) as i32).rem_euclid(16) as u8;
            let geom = Geometry {
                mode,
                center: [2. * v[0] - 1., 2. * v[1] - 1.],
                param: cfg.param.eval(input),
                time,
                size,
                wave_alpha: v[7],
                volume: input.volume(),
                mod_volume: cfg.volume.is_some(),
            };
            let dots = cfg.dots.eval(input) > 0.;
            let repeat = if dots || cfg.thick.eval(input) > 0. {
                4
            } else {
                1
            };
            let scale = cfg.scale.eval(input).clamp(-10000., 10000.);
            let factor = scale / 128.;
            let spectral = mode == 8;
            if self.spectral[index] && !spectral {
                // Spectrum values must not leak into the waveform tail.
                self.data[index] = [[0.; 512]; 2];
            }
            self.spectral[index] = spectral;
            for (ch, buf) in self.data[index].iter_mut().enumerate() {
                if spectral {
                    filter(buf, &self.spectrum[ch], factor, cfg.smoothing);
                } else {
                    let pcm = self.aligned[ch].map(|v| v * 128.);
                    filter(buf, &pcm, factor, cfg.smoothing);
                }
            }
            let [_, treble, _, _] = input.pixel_inputs();
            let bucket = [256, 512, 1024, 2048].partition_point(|&x| x < size[0].max(size[1]));
            let mut alpha = v[7]
                * match mode {
                    2 | 5 => [0.07, 0.09, 0.11, 0.13, 0.15][bucket],
                    3 => [0.075, 0.15, 0.22, 0.33, 0.44][bucket] * 1.3 * treble * treble,
                    _ => 1.,
                };
            if let Some([low, high]) = cfg.volume {
                let volume = input.volume();
                alpha = v[7] * ((volume - low) / (high - low).max(1e-6)).clamp(0., 1.);
            }
            alpha = alpha.clamp(0., 1.);
            if alpha == 0. {
                continue;
            }
            let peak = if cfg.bright.eval(input) > 0. {
                let peak = v[8..11].iter().copied().fold(0., f32::max);
                if peak > 0.01 {
                    peak
                } else {
                    1.
                }
            } else {
                1.
            };
            let a = if cfg.add.eval(input) > 0. { 0. } else { alpha };
            let vertex = |[x, y]: Point| {
                [
                    x,
                    y,
                    v[8] * alpha / peak,
                    v[9] * alpha / peak,
                    v[10] * alpha / peak,
                    a,
                ]
            };
            let mut points = [[0.; 2]; N];
            let two = matches!(mode, 7 | 10 | 11);
            for second in 0..=usize::from(two) {
                let n = geom.trace(&self.data[index], second != 0, &mut points);
                let start = self.vertices.len() as u32;
                for i in 0..n - 1 {
                    self.vertices.push(vertex(points[i]));
                    // Four-tap interpolation between adjacent PCM positions.
                    self.vertices.push(vertex(std::array::from_fn(|j| {
                        0.575 * (points[i][j] + points[i + 1][j])
                            - 0.075
                                * (points[i.saturating_sub(1)][j] + points[(i + 2).min(n - 1)][j])
                    })));
                }
                self.vertices.push(vertex(points[n - 1]));
                if matches!(mode, 0 | 1 | 13 | 14) && !dots {
                    self.vertices.push(vertex(points[0]));
                }
                self.batches.push(Batch {
                    range: start..self.vertices.len() as u32,
                    dots,
                    repeat,
                });
            }
        }
        if !self.vertices.is_empty() {
            q.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.vertices));
        }
    }
    pub fn draw<'a>(&'a self, pass: &mut RenderPass<'a>) {
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        for batch in &self.batches {
            (if batch.dots { &self.dots } else { &self.lines }).bind(pass);
            pass.draw(batch.range.clone(), 0..batch.repeat);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistent_tail_stays_finite() {
        let mut buf = [0.; 512];
        filter(&mut buf, &[1.; N], 0.5, 0.5);
        let first = buf[N];
        assert!(first > 0.);
        filter(&mut buf, &[1.; N], 0.5, 0.5);
        assert!(buf[N] > first, "projectM carries the tail between frames");
        for _ in 0..2000 {
            filter(&mut buf, &[1.; N], 10000. / 128., 0.1);
        }
        assert!(buf.iter().all(|v| v.abs() <= 1e9));
    }
    #[test]
    fn stereo_paths_and_sizes() {
        let mut pcm = [[0.; N + 32]; 2];
        pcm[0].fill(0.2);
        pcm[1].fill(-0.4);
        let mut out = [[0.; 2]; N];
        for (mode, expected) in [240, 240, 480, 480, 160, 480, 80, 80]
            .into_iter()
            .enumerate()
        {
            let geom = Geometry {
                mode: mode as u8,
                center: [0.; 2],
                param: 0.,
                time: 0.,
                size: [640, 360],
                wave_alpha: 0.8,
                volume: 0.5,
                mod_volume: false,
            };
            assert_eq!(geom.trace(&pcm, false, &mut out), expected);
            assert!(out[..expected].iter().flatten().all(|v| v.is_finite()));
            let near = |a: f32, b: f32| assert!((a - b).abs() < 0.001, "{a} != {b}");
            match mode {
                0 => near(out[0][0], 0.34 * 0.5625),
                1 => near(out[0][1], 0.358 * 0.314f32.sin()),
                2 | 3 => {
                    near(out[0][0], -0.225);
                    near(out[0][1], 0.2);
                }
                4 => near(out[1][1], 0.094),
                5 => {
                    near(out[0][0], -0.09);
                    near(out[0][1], 0.12);
                }
                6 => near(out[0][1], 0.05),
                7 => {
                    near(out[0][1], 0.3);
                    geom.trace(&pcm, true, &mut out);
                    near(out[0][1], -0.35);
                }
                _ => unreachable!(),
            }
            let large = Geometry {
                size: [1920, 1080],
                ..geom
            };
            large.trace(&pcm, false, &mut out);
        }
    }
    #[test]
    fn extended_modes() {
        let mut pcm = [[0.; 512]; 2];
        pcm[0].fill(2.);
        pcm[1].fill(3.);
        let mut out = [[0.; 2]; N];
        for (mode, expected) in [
            (8, 256),
            (9, 80),
            (10, 80),
            (11, 80),
            (12, 240),
            (13, 240),
            (14, 240),
            (15, 240),
        ] {
            let geom = Geometry {
                mode,
                center: [0.; 2],
                param: 0.,
                time: 0.,
                size: [640, 360],
                wave_alpha: 0.8,
                volume: 0.5,
                mod_volume: false,
            };
            assert_eq!(geom.trace(&pcm, false, &mut out), expected, "mode {mode}");
            assert!(
                out[..expected].iter().flatten().all(|v| v.is_finite()),
                "mode {mode}"
            );
            if matches!(mode, 10 | 11) {
                geom.trace(&pcm, true, &mut out);
                assert!(out[..expected].iter().flatten().all(|v| v.is_finite()));
            }
        }
    }
}
