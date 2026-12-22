//! Rust port of projectM 569b46e, src/libprojectM/Audio (LGPL 2.1).
//! MilkdropFFT copyright 2005–2013 Nullsoft, Inc. See tools/compare/*LICENSE*
//! and tools/compare/projectM-LGPL-2.1.txt. No projectM runtime dependency.
use std::f32::consts::PI;
const WINDOW: usize = 576;
const N: usize = 480;
const SIZE: usize = 1024;
type Complex = [f32; 2];

struct Transform {
    window: [f32; N],
    eq: [f32; 512],
    roots: [Complex; 10],
    scratch: Box<[Complex; SIZE]>,
}
impl Default for Transform {
    fn default() -> Self {
        let step = 1. / N as f32 * 2. * PI;
        Self {
            window: std::array::from_fn(|i| 0.5 + 0.5 * (i as f32 * step - PI * 0.5).sin()),
            eq: std::array::from_fn(|i| -0.02 * ((512 - i) as f32 / 512.).ln()),
            roots: std::array::from_fn(|i| {
                let a = -2. * PI / (2 << i) as f32;
                [a.cos(), a.sin()]
            }),
            scratch: Box::new([[0.; 2]; SIZE]),
        }
    }
}
fn mul([a, b]: Complex, [c, d]: Complex) -> Complex {
    [a * c - b * d, a * d + b * c]
}
impl Transform {
    fn spectrum(&mut self, src: &[f32; WINDOW], out: &mut [f32; 512]) {
        // Pairwise low-pass, periodic envelope and zero padding, in bit-reversed order.
        let buf = &mut self.scratch;
        buf.fill([0.; 2]);
        for i in 0..N {
            let j = i.reverse_bits() >> (usize::BITS - 10);
            buf[j][0] = (src[i] + src[i.saturating_sub(1)]) * 0.5 * self.window[i];
        }
        for (stage, &root) in self.roots.iter().enumerate() {
            let half = 1 << stage;
            let mut phase = [1., 0.];
            for k in 0..half {
                for i in (k..SIZE).step_by(2 * half) {
                    let a = buf[i];
                    let b = mul(buf[i + half], phase);
                    buf[i] = [a[0] + b[0], a[1] + b[1]];
                    buf[i + half] = [a[0] - b[0], a[1] - b[1]];
                }
                phase = mul(phase, root);
            }
        }
        for (i, v) in out.iter_mut().enumerate() {
            *v = self.eq[i] * buf[i][0].hypot(buf[i][1]);
        }
    }
}
#[derive(Default)]
struct Loudness {
    short: f32,
    long: f32,
}
impl Loudness {
    fn update(&mut self, sum: f32, dt: f32, frame: u64) -> [f32; 2] {
        let rate = |r: f32| r.powf(30.).powf(dt);
        let a = rate(if sum > self.short { 0.2 } else { 0.5 });
        let b = rate(if frame < 50 { 0.9 } else { 0.992 });
        self.short = self.short * a + sum * (1. - a);
        self.long = self.long * b + sum * (1. - b);
        if self.long.abs() < 0.001 {
            [1., 1.]
        } else {
            [sum / self.long, self.short / self.long]
        }
    }
}

/// Relative levels, in order bass, mid, treb, bass_att, mid_att, treb_att, vol, vol_att.
pub type Levels = [f32; 8];
/// Stateful CPU analysis. Use one instance per independent stream.
pub struct Analyzer {
    pcm: [[f32; WINDOW]; 2],
    cursor: usize,
    fft: Transform,
    bands: [Loudness; 3],
    frame: u64,
    pub spectrum: [[f32; 512]; 2],
    /// Aligned stereo samples, in MilkDrop units (PCM times 128).
    pub waveform: [[f32; N]; 2],
    pub levels: Levels,
}
impl Default for Analyzer {
    fn default() -> Self {
        Self {
            pcm: [[0.; WINDOW]; 2],
            cursor: 0,
            fft: Transform::default(),
            bands: Default::default(),
            frame: 0,
            spectrum: [[0.; 512]; 2],
            waveform: [[0.; N]; 2],
            levels: [1.; 8],
        }
    }
}
impl Analyzer {
    /// Append chronological stereo frames. Mono sources can duplicate each sample.
    pub fn push(&mut self, frames: impl IntoIterator<Item = [f32; 2]>) {
        for frame in frames {
            for (ch, v) in frame.into_iter().enumerate() {
                self.pcm[ch][self.cursor] = if v.is_finite() {
                    v.clamp(-1., 1.) * 128.
                } else {
                    0.
                };
            }
            self.cursor = (self.cursor + 1) % WINDOW;
        }
    }
    pub(crate) fn snapshot(&mut self, channels: [&[f32; 2048]; 2]) {
        self.cursor = 0;
        self.push((2048 - WINDOW..2048).map(|i| [channels[0][i], channels[1][i]]));
    }
    pub fn reset_history(&mut self) {
        self.frame = 0;
        self.bands = Default::default();
        self.waveform = [[0.; N]; 2];
        self.levels = [1.; 8];
    }
    /// Call once per rendered frame, with elapsed seconds since the last frame.
    pub fn analyze(&mut self, dt: f32) -> Levels {
        for ch in 0..2 {
            let mut src = self.pcm[ch];
            src.rotate_left(self.cursor);
            self.fft.spectrum(&src, &mut self.spectrum[ch]);
            align(&src, &mut self.waveform[ch]);
        }
        let dt = if dt.is_finite() { dt.max(0.) } else { 0. };
        for i in 0..3 {
            let sum = (512 * i / 6..512 * (i + 1) / 6)
                .map(|k| 0.5 * (self.spectrum[0][k] + self.spectrum[1][k]))
                .sum();
            let [fast, slow] = self.bands[i].update(sum, dt, self.frame);
            self.levels[i] = fast;
            self.levels[i + 3] = slow;
        }
        for i in 0..2 {
            self.levels[6 + i] = self.levels[i * 3..i * 3 + 3].iter().sum::<f32>() * 0.333;
        }
        self.frame += 1;
        self.levels
    }
}
// Compare increasingly fine averages around the waveform center. Alignment
// is independent for each channel and uses only already received samples.
fn align(src: &[f32; WINDOW], old: &mut [f32; N]) {
    let mut offset = 0usize;
    for step in [32, 16, 8, 4, 2, 1] {
        let len = N / step;
        let mut best = f32::INFINITY;
        let center = offset * 2;
        for shift in center.saturating_sub(1)..(center + 3).min((WINDOW - N) / step) {
            let mut error = 0.;
            for i in len * 32 / 100..len - len * 32 / 100 {
                let weight = (10. * i.min(len - 1 - i) as f32 / len as f32 - 3.2).clamp(0., 1.);
                let mut diff = 0.;
                for j in i * step..(i + 1) * step {
                    diff += src[shift * step + j] - old[j];
                }
                error += weight * diff.abs();
            }
            if error < best {
                best = error;
                offset = shift;
            }
        }
    }
    old.copy_from_slice(&src[offset..offset + N]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_history_and_silence() {
        let mut a = Analyzer::default();
        assert_eq!(a.analyze(0.)[..6], [1.; 6]);
        assert_eq!(a.spectrum, [[0.; 512]; 2]);
        let mut data = [[0.; WINDOW]; 2];
        data[0][120] = 1.;
        data[1][120] = -1.;
        a.push((0..WINDOW).map(|i| [data[0][i], data[1][i]]));
        let v = a.analyze(1. / 60.);
        assert_eq!(a.spectrum[0], a.spectrum[1]);
        assert!(v[0] > v[3] && v[3] > 1.);
        for _ in 0..60 {
            a.analyze(1. / 60.);
        }
        assert!(a.levels[0] < v[0]);
        a.reset_history();
        assert_eq!(a.analyze(0.)[..6], [1.; 6]);
    }
    #[test]
    fn aligned_window_follows_a_shift() {
        let mut old = std::array::from_fn(|i| (i as f32 * 0.023).sin());
        let mut samples = [0.; WINDOW];
        samples[32..32 + N].copy_from_slice(&old);
        let original = old;
        align(&samples, &mut old);
        assert_eq!(old, original);
    }
}
