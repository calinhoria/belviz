//! The motion of js.nation (Max Roncace and Nathan Cook, LGPL 2.1,
//! https://github.com/caseif/js.nation), for presets with `nation = true`: a browser
//! analyser of 16384 samples, 40 low notes, eight late copies of them and the shake.
//!
//! What a preset gets, at 1920x1080 in pixels:
//! - `spectrum(0..40)` the 40 notes from 0 to 1, `spectrum(40)` the loudness of
//!   js.nation, `spectrum(41)` and `(42)` the shake in pixels, `spectrum(43)` how far the
//!   dust has flown (one unit per step of the browser), `spectrum(44)` the phase of its
//!   wobble and `spectrum(45)` the size of the emblem (1 at rest). Size and shake were
//!   fitted to a channel video: the size follows the bass of 155 ms ago, rising a third
//!   of the way per 1/30 s and falling at once; the shake is 240 px for each unit the
//!   size is above 1.014, in a new direction every picture.
//! - `wave(k * 40 + i)`, k from 0 to 7: the outline the way After Effects' Audio Spectrum
//!   draws it, as in the channel videos that js.nation copies. The bass from 18 to 137 Hz
//!   in 40 even steps, from a window of 186 ms (its Audio Duration), as a plain amplitude
//!   that sinks back to 0.555 of itself per 1/30 s at most; layer k is the same `k * 10`
//!   ms late (its Audio Offset) and averaged over `round(0.38 * k)` steps on each side,
//!   so the outer colours stay under the white at a peak and show between peaks. The
//!   preset scales it. The numbers were fitted to the
//!   outline of a channel video, frame by frame.
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use std::sync::Arc;

const N: usize = 2048;
/// Samples averaged into one, and how many of those are analysed: like 16384 samples.
const STEP: usize = 16;
const KEPT: usize = 1024;
/// The browser asks for new data every 1024 samples.
const HOP: usize = 1024;
const FIRST: usize = 8;
pub const NOTES: usize = 40;
const QUIET: f32 = -40.;
const LOUD: f32 = -30.;
const KEEP: f32 = 0.1;
#[allow(dead_code)]
const EXPONENTS: [f32; 8] = [1., 1.12, 1.14, 1.30, 1.33, 1.36, 1.50, 1.52];
#[allow(dead_code)]
const MARGINS: [usize; 8] = [0, 2, 2, 3, 3, 3, 5, 5];
const CACHE: usize = 7;
/// The After Effects outline: lowest and highest frequency, window and delay per layer,
/// in samples of the analysis (48 kHz / STEP).
const LOW: f32 = 18.;
const HIGH: f32 = 137.;
const RATE: f32 = 48000. / STEP as f32;
const WINDOW: usize = 558;
/// How far the outline may sink in 1/30 s (1600 samples at 48 kHz).
const FALL: f32 = 0.555;
/// How many steps on each side layer k averages over, per layer.
const WIDEN: f32 = 0.38;
/// The emblem size: the bass this many samples ago, how far it moves towards it per
/// 1/30 s going up and going down, and size = BASE + GROW * level.
const ZOOM_LATE: usize = 465;
const ZOOM_UP: f32 = 0.32;
const ZOOM_DOWN: f32 = 0.995;
const ZOOM_BASE: f32 = 0.9725;
const ZOOM_GROW: f32 = 1.6;
/// Shake in pixels per unit of size above SHAKE_FROM.
const SHAKE: f32 = 240.;
const SHAKE_FROM: f32 = 1.014;
const LATE: usize = 30;

pub struct Nation {
    last: [f32; N],
    kept: Vec<f32>,
    part: (f32, usize),
    /// Samples not yet counted for a step.
    waiting: usize,
    /// Samples since the last picture, and the outline it showed.
    since: usize,
    held: [[f32; NOTES]; 8],
    /// The bass level the emblem size follows.
    zoom: f32,
    /// Hann-weighted cos and sin per note and sample, divided by the window weight.
    table: Vec<[f32; 2]>,
    fft: Arc<dyn Fft<f32>>,
    buf: Vec<Complex<f32>>,
    smooth: Vec<f32>,
    cache: Vec<[f32; NOTES]>,
    loud: f32,
    shake: [Shake; 2],
    seed: u32,
    flown: f32,
    phase: f32,
}
#[derive(Clone, Copy)]
struct Shake {
    frame: f32,
    speed: f32,
    size: f32,
    sine: bool,
}
impl Default for Nation {
    fn default() -> Self {
        let still = Shake {
            frame: 0.,
            speed: 1.,
            size: 1.,
            sine: false,
        };
        Self {
            last: [0.; N],
            kept: vec![0.; KEPT],
            part: (0., 0),
            waiting: 0,
            since: 0,
            held: [[0.; NOTES]; 8],
            zoom: 0.,
            table: table(),
            fft: FftPlanner::new().plan_fft_forward(KEPT),
            buf: vec![Complex::default(); KEPT],
            smooth: vec![0.; FIRST + NOTES],
            cache: vec![],
            loud: 0.,
            shake: [still; 2],
            seed: 7,
            flown: 0.,
            phase: 0.,
        }
    }
}
/// Each step averaged with `r` steps on each side, mirrored at the ends.
fn widen(points: &[f32; NOTES], r: usize) -> [f32; NOTES] {
    if r == 0 {
        return *points;
    }
    std::array::from_fn(|i| {
        let sum: f32 = (-(r as i32)..=r as i32)
            .map(|d| {
                let j = (i as i32 + d).unsigned_abs() as usize;
                points[if j > NOTES - 1 { 2 * (NOTES - 1) - j } else { j }]
            })
            .sum();
        sum / (2 * r + 1) as f32
    })
}
fn table() -> Vec<[f32; 2]> {
    let weight: f32 = (0..WINDOW).map(hann).sum();
    let mut out = Vec::with_capacity(NOTES * WINDOW);
    for i in 0..NOTES {
        let f = LOW + (HIGH - LOW) * i as f32 / (NOTES - 1) as f32;
        let w = std::f32::consts::TAU * f / RATE;
        for n in 0..WINDOW {
            let h = hann(n) / weight;
            out.push([h * (w * n as f32).cos(), h * (w * n as f32).sin()]);
        }
    }
    out
}
fn hann(n: usize) -> f32 {
    0.5 - 0.5 * (std::f32::consts::TAU * (n as f32 + 0.5) / WINDOW as f32).cos()
}
/// Neighbours added up, but divided as if weighted: the ends come out lower.
#[allow(dead_code)]
fn smooth(points: &[f32; NOTES], margin: usize) -> [f32; NOTES] {
    if margin == 0 {
        return *points;
    }
    std::array::from_fn(|i| {
        let (mut sum, mut den) = (0., 0.);
        for j in 0..=margin {
            if j > i || i + j > NOTES - 1 {
                break;
            }
            sum += points[i - j] + points[i + j];
            den += ((margin - j + 1) * 2) as f32;
        }
        sum / den
    })
}
impl Nation {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    /// How many samples at the end of the block were not in the last one.
    fn new_samples(&self, pcm: &[f32; N]) -> usize {
        const SAME: usize = 256;
        if pcm.iter().all(|v| v.abs() < 1e-5) {
            return N / 2;
        }
        (0..=N - SAME)
            .find(|&from| {
                let old = &self.last[from..];
                old[..SAME].iter().zip(pcm).all(|(a, b)| (a - b).abs() < 1e-5)
                    && old.iter().zip(pcm).all(|(a, b)| (a - b).abs() < 1e-4)
            })
            .unwrap_or(N)
    }
    pub fn push(&mut self, pcm: &[f32; N]) {
        let count = self.new_samples(pcm);
        let mut fresh = Vec::with_capacity(count / STEP + 1);
        for v in &pcm[N - count..] {
            self.part.0 += v;
            self.part.1 += 1;
            if self.part.1 == STEP {
                fresh.push(self.part.0 / STEP as f32);
                self.part = (0., 0);
            }
        }
        self.kept.drain(..fresh.len());
        self.kept.extend(fresh);
        self.last = *pcm;
        self.waiting += count;
        self.since += count;
    }
    /// The 40 notes as the browser gives them, from 0 to 255, averaged with their neighbours.
    fn notes(&mut self) -> [f32; NOTES] {
        for (i, (to, v)) in self.buf.iter_mut().zip(&self.kept).enumerate() {
            let x = std::f32::consts::TAU * i as f32 / KEPT as f32;
            *to = Complex::new(v * (0.42 - 0.5 * x.cos() + 0.08 * (2. * x).cos()), 0.);
        }
        self.fft.process(&mut self.buf);
        let bytes: Vec<f32> = (0..FIRST + NOTES)
            .map(|i| {
                let v = &mut self.smooth[i];
                *v = KEEP * *v + (1. - KEEP) * self.buf[i].norm() / KEPT as f32;
                let db = 20. * v.max(1e-12).log10();
                (255. / (LOUD - QUIET) * (db - QUIET)).floor().clamp(0., 255.)
            })
            .collect();
        let raw = &bytes[FIRST..];
        std::array::from_fn(|i| {
            if i == 0 || i == NOTES - 1 {
                raw[i]
            } else {
                (raw[i - 1] + raw[i] + raw[i + 1]) / 3.
            }
        })
    }
    /// The amplitude of each of the 40 frequencies in the window that ends `late` samples
    /// before the newest one (a Hann window; a sine of amplitude 1 gives 0.5).
    fn outline(&self, late: usize) -> [f32; NOTES] {
        let end = KEPT - late;
        let window = &self.kept[end - WINDOW..end];
        std::array::from_fn(|i| {
            let row = &self.table[i * WINDOW..(i + 1) * WINDOW];
            let (mut re, mut im) = (0., 0.);
            for (v, t) in window.iter().zip(row) {
                re += v * t[0];
                im += v * t[1];
            }
            (re * re + im * im).sqrt()
        })
    }
    fn step(&mut self) {
        let notes = self.notes();
        if self.cache.len() >= CACHE {
            self.cache.remove(0);
        }
        self.cache.push(notes);
        let x = notes.iter().sum::<f32>() / NOTES as f32 / 256.;
        self.loud = (5. * (1.2 * x - x.powf(1.2))).max(0.).powf(0.8);
        let loud = self.loud;
        for k in 0..2 {
            let mut s = self.shake[k];
            s.frame += std::f32::consts::FRAC_PI_3 * loud * s.speed;
            if s.frame > std::f32::consts::FRAC_PI_8 {
                s.frame = 0.;
                s.size = 0.9 + 0.7 * self.random();
                let sign = if self.random() < 0.5 { -1. } else { 1. };
                s.speed = (0.9 + 0.7 * self.random()) * sign;
                s.sine = self.random() < 0.5;
            }
            self.shake[k] = s;
        }
        self.flown += (1.275 * loud).max(0.15);
        self.phase += 0.025 + 0.375 * loud;
    }
    /// Runs the steps the browser would have run since the last picture and writes the
    /// values described above.
    pub fn frame(&mut self, bands: &mut [f32; 64], pcm: &mut [f32; N]) {
        while self.waiting >= HOP {
            self.waiting -= HOP;
            self.step();
        }
        let Some(now) = self.cache.last().copied() else {
            bands.fill(0.);
            pcm.fill(0.);
            return;
        };
        for (to, v) in bands.iter_mut().zip(now) {
            *to = v / 255.;
        }
        bands[NOTES] = self.loud;
        let frames = self.since as f32 / 1600.;
        let bass = self.outline(ZOOM_LATE);
        let level = (bass.iter().sum::<f32>() / NOTES as f32).powf(0.95);
        let rate = if level > self.zoom { ZOOM_UP } else { ZOOM_DOWN };
        self.zoom += (1. - (1. - rate).powf(frames)) * (level - self.zoom);
        let size = ZOOM_BASE + ZOOM_GROW * self.zoom;
        let push = SHAKE * (size - SHAKE_FROM).max(0.);
        let turn = std::f32::consts::TAU * self.random();
        bands[NOTES + 1] = push * turn.cos();
        bands[NOTES + 2] = push * turn.sin();
        bands[NOTES + 5] = size;
        bands[NOTES + 3] = self.flown % 4096.;
        bands[NOTES + 4] = self.phase % 4096.;
        pcm.fill(0.);
        for k in 0..8 {
            let layer = widen(&self.outline(k * LATE), (WIDEN * k as f32).round() as usize);
            let fall = FALL.powf(self.since as f32 / 1600.);
            for (i, v) in layer.iter().enumerate() {
                let held = &mut self.held[k][i];
                *held = v.max(*held * fall);
                if *held < 1e-6 {
                    *held = 0.;
                }
                pcm[k * NOTES + i] = *held;
            }
        }
        self.since = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tones(nation: &mut Nation, hop: usize, blocks: usize, loud: f32) {
        for k in 0..blocks {
            let pcm = std::array::from_fn(|i| {
                let t = (k * hop + i) as f32 / 48000. * std::f32::consts::TAU;
                loud * ((t * 41.).sin() + (t * 62.).sin())
            });
            nation.push(&pcm);
        }
    }
    #[test]
    fn near_bass_notes_are_told_apart() {
        for hop in [735, 800, 1600] {
            let mut nation = Nation::default();
            tones(&mut nation, hop, 60, 0.1);
            let (mut bands, mut pcm) = ([0.; 64], [0.; N]);
            nation.frame(&mut bands, &mut pcm);
            // 41 Hz is note 6 (bin 14), 62 Hz note 13 (bin 21). A tone of 0.1 is -33.6 dB
            // through the window, 164 of 255; the bins beside it get -38 dB, 50 of 255, and
            // the note is the mean of the three: 88 of 255.
            for note in [6, 13] {
                assert!((bands[note] - 88. / 255.).abs() < 0.03, "{hop} {bands:?}");
            }
            assert!(bands[9] < 0.1 && bands[10] < 0.1 && bands[25] < 0.1, "{hop} {bands:?}");
            assert!(bands[40] > 0. && bands[40] < 1.);
            // The outline: 18 Hz + 3.05 Hz a step, so 41 Hz lies at step 7.5 and 62 Hz at
            // 14.4. Each tone of 0.1 gives up to 0.05 there; 109 Hz (step 30) hears neither.
            assert!(pcm[7] > 0.03 && pcm[14] > 0.03, "{pcm:?}");
            // Layer 7 averages 7 steps. A Hann peak covers about 2 bins, 3.5 steps of 3.05 Hz
            // at 0.05, so the mean is about 0.05 * 3.5 / 7 = 0.025.
            assert!(pcm[30] < 0.01 && (pcm[7 * NOTES + 7] - 0.025).abs() < 0.004, "{}", pcm[7 * NOTES + 7]);
            for _ in 0..60 {
                nation.push(&[0.; N]);
            }
            nation.frame(&mut bands, &mut pcm);
            assert!(bands[..41].iter().all(|v| *v == 0.), "{bands:?}");
            assert!(pcm.iter().all(|v| *v == 0.));
        }
    }
    #[test]
    fn late_layers_hear_a_new_tone_later() {
        let mut nation = Nation::default();
        for _ in 0..30 {
            nation.push(&[0.; N]);
        }
        // A whole block, 43 ms, of a 100 Hz tone after silence.
        let pcm = std::array::from_fn(|i| 0.4 * (i as f32 / 48000. * std::f32::consts::TAU * 100.).sin());
        nation.push(&pcm);
        let (mut bands, mut pcm) = ([0.; 64], [0.; N]);
        nation.frame(&mut bands, &mut pcm);
        // 100 Hz is step 27 (100.3 Hz). The newest layer hears it, the one 70 ms late does
        // not. The last 43 ms of a 186 ms Hann window hold 7.3% of its weight, so the tone
        // of 0.4 (0.2 for a whole window) gives 0.2 * 0.073 = 0.0146.
        assert!((pcm[27] - 0.0146).abs() < 0.002, "{}", pcm[27]);
        assert!(pcm[7 * NOTES + 27] < 1e-4, "{}", pcm[7 * NOTES + 27]);
    }
    #[test]
    fn the_outline_sinks_back_slowly() {
        let mut nation = Nation::default();
        // 61 Hz, step 14. (Not 60 Hz: its cycle is exactly 800 samples, and a block that
        // repeats a cycle later would look like only 800 new samples.)
        let tone = |k: usize| -> [f32; N] {
            std::array::from_fn(|i| 0.4 * ((k * 1600 + i) as f32 / 48000. * std::f32::consts::TAU * 61.).sin())
        };
        let (mut bands, mut pcm) = ([0.; 64], [0.; N]);
        for k in 0..12 {
            nation.push(&tone(k));
        }
        nation.frame(&mut bands, &mut pcm);
        let loud = pcm[14];
        assert!(loud > 0.1, "{loud}");
        // Silence for 1/30 s: the window still holds most of the tone, and the outline
        // may not sink below 0.555 of what it showed.
        let mut quiet = tone(12);
        quiet.copy_within(1600.., 0);
        quiet[N - 1600..].fill(0.);
        nation.push(&quiet);
        nation.frame(&mut bands, &mut pcm);
        assert!(pcm[14] >= loud * 0.555 - 1e-4, "{} {loud}", pcm[14]);
    }
    #[test]
    fn the_emblem_grows_and_shakes_with_the_bass() {
        let mut nation = Nation::default();
        let (mut bands, mut pcm) = ([0.; 64], [0.; N]);
        for _ in 0..30 {
            nation.push(&[0.; N]);
        }
        nation.frame(&mut bands, &mut pcm);
        // At rest: the base size and no shake.
        assert!((bands[45] - ZOOM_BASE).abs() < 1e-4 && bands[41] == 0. && bands[42] == 0.);
        // Half a second of bass across the range like a drop: tones of 0.3 at 25, 35 ...
        // 125 Hz, a picture every 1/30 s. Each fills about 1.76 steps at 0.15, so the mean
        // of the 40 steps is about 0.07 and the size about 0.97 + 1.6 * 0.08 = 1.1.
        for k in 0..15 {
            let pcm_in = std::array::from_fn(|i| {
                let t = (k * 1600 + i) as f32 / 48000. * std::f32::consts::TAU;
                (0..11).map(|j| 0.3 * (t * (25. + 10. * j as f32)).sin()).sum::<f32>()
            });
            nation.push(&pcm_in);
            nation.frame(&mut bands, &mut pcm);
        }
        assert!(bands[45] > 1.05 && bands[45] < 1.2, "{}", bands[45]);
        assert!(bands[41].hypot(bands[42]) > 1., "{} {}", bands[41], bands[42]);
    }
    #[test]
    fn outer_layers_are_wider() {
        // One step at 7: layer 7 averages over 3 steps on each side, so 1/7 of it.
        let mut one = [0.; NOTES];
        one[20] = 7.;
        let wide = widen(&one, (WIDEN * 7.) as usize + 1);
        assert_eq!(widen(&one, 0), one);
        assert!((wide[20] - 1.).abs() < 1e-6 && (wide[17] - 1.).abs() < 1e-6 && wide[16] == 0.);
        // Mirrored at the end: step 1 seen from step 0 counts twice.
        let mut edge = [0.; NOTES];
        edge[1] = 3.;
        assert!((widen(&edge, 1)[0] - 2.).abs() < 1e-6);
    }
    #[test]
    fn the_smoothing_divides_like_js_nation() {
        let mut flat = [0.; NOTES];
        flat.fill(6.);
        let out = smooth(&flat, 2);
        // In the middle: 6 values of 6 divided by (3 + 2 + 1) * 2.
        assert!((out[20] - 3.).abs() < 1e-6);
        // At the first note only j = 0 counts: 12 / 6.
        assert!((out[0] - 2.).abs() < 1e-6);
        assert!((out[1] - 2.4).abs() < 1e-6);
    }
}
