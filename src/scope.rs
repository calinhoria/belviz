//! The sound as measuring instruments show it: a trace that stands still, the strokes of
//! an envelope, and a detailed spectrum in decibels. Every value stays inside its scale.
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const N: usize = 2048;
/// Samples of a trace (20 ms at 48 kHz) and of an envelope.
const TRACE: usize = 960;
const ENVELOPE: usize = 1600;
/// Every how many samples two pictures are compared, and over how many points.
const STEP: usize = 8;
const POINTS: usize = TRACE / STEP;
/// The bottom of the decibel scale.
const FLOOR: f32 = -120.;

/// What a `[[waveform]]` draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Data {
    /// The signal of a line, the 64 bands of a spectrum.
    #[default]
    Plain,
    /// A line that starts at the same place of the wave in every picture.
    Trace,
    /// Bars as high as the loudest sample of each slice of the signal.
    Envelope,
    /// Bars from the whole spectrum, from -120 to 0 dB.
    Analyzer,
}

#[derive(Clone)]
pub struct Scope {
    last: [f32; POINTS],
    /// The loudest sample shown a moment ago.
    loud: f32,
}
impl Default for Scope {
    fn default() -> Self {
        Self {
            last: std::array::from_fn(|i| {
                (i as f32 * std::f32::consts::TAU / POINTS as f32 * 2.).sin()
            }),
            loud: 0.,
        }
    }
}
impl Scope {
    /// Where the signal looks most like the last picture, so that it seems to stand still.
    fn start(&mut self, pcm: &[f32; N], len: usize) -> usize {
        let mut best = (f32::MIN, 0);
        for from in (0..=N - len).step_by(STEP) {
            let part = pcm[from..].iter().step_by(STEP);
            let same: f32 = part.zip(&self.last).map(|(a, b)| a * b).sum();
            if same > best.0 {
                best = (same, from);
            }
        }
        let size = |v: &mut dyn Iterator<Item = f32>| v.map(|x| x * x).sum::<f32>().sqrt();
        let part = || pcm[best.1..].iter().step_by(STEP).take(POINTS).copied();
        let new = size(&mut part());
        if new > 1e-4 {
            // Part of the old picture stays, so one odd block does not move it.
            for (old, v) in self.last.iter_mut().zip(part()) {
                *old = *old * 0.6 + v / new * 0.4;
            }
            let all = size(&mut self.last.iter().copied()).max(1e-4);
            self.last.iter_mut().for_each(|v| *v /= all);
        }
        best.1
    }
    /// What to multiply the signal with: quiet songs fill the scale, none leaves it.
    fn gain(&mut self, pcm: &[f32], dt: f32) -> f32 {
        let now = pcm.iter().fold(0f32, |a, v| a.max(v.abs()));
        self.loud = now.max(self.loud * (-dt.max(0.) / 0.6).exp());
        1. / self.loud.max(0.04)
    }
    /// From -1 to 1.
    pub fn trace(&mut self, pcm: &[f32; N], dt: f32, out: &mut [f32]) {
        let from = self.start(pcm, TRACE);
        let gain = self.gain(&pcm[from..from + TRACE], dt);
        let step = (TRACE - 1) as f32 / (out.len() - 1).max(1) as f32;
        for (k, v) in out.iter_mut().enumerate() {
            *v = (pcm[from + (k as f32 * step) as usize] * gain).clamp(-1., 1.);
        }
    }
    /// From 0 to 1; the quiet parts are nearly flat, the loud ones stand out.
    pub fn envelope(&mut self, pcm: &[f32; N], dt: f32, out: &mut [f32]) {
        let from = self.start(pcm, ENVELOPE);
        let gain = self.gain(&pcm[from..from + ENVELOPE], dt);
        let count = out.len();
        for (k, v) in out.iter_mut().enumerate() {
            let slice = &pcm[from + k * ENVELOPE / count..from + (k + 1) * ENVELOPE / count];
            *v = slice.iter().fold(0f32, |a, v| a.max(v.abs()));
        }
        // Neighbours lean on each other, which makes packets out of single strokes.
        let mut before = out.first().copied().unwrap_or(0.);
        for k in 0..count {
            let (here, after) = (out[k], out[(k + 1).min(count - 1)]);
            out[k] = 0.5 * here + 0.25 * (before + after);
            before = here;
        }
        // Between the quietest and the loudest slice, so that dense music has packets too.
        let low = out.iter().copied().fold(f32::MAX, f32::min);
        let high = out.iter().copied().fold(0f32, f32::max);
        for v in out.iter_mut() {
            let level = (*v - low) / (high - low).max(1e-6);
            *v = ((0.06 * *v / high.max(1e-6) + 0.94 * level.powf(2.5)) * (high * gain).min(1.))
                .clamp(0., 1.);
        }
    }
}

pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    buf: Vec<Complex<f32>>,
    /// Moves the noise at the bottom.
    seed: u32,
}
impl Default for Analyzer {
    fn default() -> Self {
        Self {
            fft: FftPlanner::new().plan_fft_forward(N),
            window: (0..N)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())
                .collect(),
            buf: vec![Complex::default(); N],
            seed: 1,
        }
    }
}
impl Analyzer {
    /// Levels from 0 to 1 (0 dB), weighted towards the middle as the ear does, over a little
    /// noise. `range` is in the 64 logarithmic bands from 20 Hz
    /// to 20 kHz. The places of the frequencies are those of 48 kHz sound.
    pub fn levels(&mut self, pcm: &[f32; N], range: [f32; 2], out: &mut [f32]) {
        for ((to, v), w) in self.buf.iter_mut().zip(pcm).zip(&self.window) {
            *to = Complex::new(v * w, 0.);
        }
        self.fft.process(&mut self.buf);
        let level = |i: usize| {
            let i = i.clamp(1, N / 2 - 1);
            let amp = self.buf[i].norm() * 4. / N as f32;
            let octaves = (i as f32 * 48000. / N as f32 / 700.).log2();
            let weight = if octaves < 0. {
                6. * octaves
            } else {
                -3. * octaves
            };
            let db = 20. * amp.max(1e-9).log10() + weight;
            (1. - db / FLOOR).clamp(0., 1.).powf(1.6)
        };
        let count = out.len() as f32;
        let bin = |k: f32| {
            let band = range[0] + (range[1] - range[0]) * k / count;
            20. * 10f32.powf(band * 3. / 64.) * N as f32 / 48000.
        };
        for (k, v) in out.iter_mut().enumerate() {
            let (from, to) = (bin(k as f32), bin(k as f32 + 1.));
            *v = if to - from < 1. {
                // Bars narrower than what the analysis tells apart.
                let at = 0.5 * (from + to);
                let t = at.fract();
                level(at as usize) * (1. - t) + level(at as usize + 1) * t
            } else {
                (from as usize..to.ceil() as usize).fold(0., |a, i| a.max(level(i)))
            };
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (self.seed >> 8) as f32 / (1u32 << 24) as f32;
            *v = (*v - 0.05 * noise * (1. - *v)).max(0.10 + 0.05 * noise);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f32, from: usize, loud: f32) -> [f32; N] {
        std::array::from_fn(|i| {
            ((from + i) as f32 * std::f32::consts::TAU * hz / 48000.).sin() * loud
        })
    }

    #[test]
    fn a_trace_stands_still_and_fills_the_scale() {
        for loud in [0.1, 1.] {
            let mut scope = Scope::default();
            let mut before = [0.; 256];
            scope.trace(&tone(220., 0, loud), 0.016, &mut before);
            for k in 1..40 {
                let mut now = [0.; 256];
                scope.trace(&tone(220., k * 801, loud), 0.016, &mut now);
                let top = now.iter().fold(0f32, |a, v| a.max(v.abs()));
                assert!(top > 0.95 && top <= 1., "{top}");
                if k > 5 {
                    let moved = now.iter().zip(before).map(|(a, b)| (a - b).abs());
                    assert!(moved.fold(0., f32::max) < 0.3);
                }
                before = now;
            }
        }
    }
    #[test]
    fn nothing_leaves_the_scale() {
        let square = std::array::from_fn(|i| if i / 50 % 2 == 0 { 1. } else { -1. });
        let mut scope = Scope::default();
        let mut analyzer = Analyzer::default();
        for pcm in [[0.; N], tone(50., 0, 0.02), square] {
            let mut out = [0.; 256];
            scope.trace(&pcm, 0.016, &mut out);
            assert!(out.iter().all(|v| v.abs() <= 1.));
            scope.envelope(&pcm, 0.016, &mut out[..48]);
            assert!(out[..48].iter().all(|v| (0. ..=1.).contains(v)));
            analyzer.levels(&pcm, [0., 64.], &mut out);
            assert!(out.iter().all(|v| (0. ..=1.).contains(v)));
        }
    }
    #[test]
    fn the_analyzer_finds_a_tone() {
        let mut out = [0.; 256];
        Analyzer::default().levels(&tone(1000., 0, 0.1), [0., 64.], &mut out);
        let top = (0..256).max_by(|&a, &b| out[a].total_cmp(&out[b])).unwrap();
        let place = (1000f32 / 20.).log10() / 3. * 256.;
        assert!((top as f32 - place).abs() < 3., "{top} {place}");
        // -20 dB, and a little less for the weight.
        assert!((0.7..0.76).contains(&out[top]), "{}", out[top]);
        // Away from the tone there is only noise.
        assert!(out[200..].iter().all(|v| (0.1..0.16).contains(v)));
    }
}
