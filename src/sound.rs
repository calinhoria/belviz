//! Sound as data. The host plays the music and hands over the samples; nothing
//! in this library opens an audio device.
use crate::Stereo;
use rustfft::{num_complex::Complex, FftPlanner};
const N: usize = 2048;
/// Longest delay that can be asked for, with the analysed block on top.
const KEPT_SECONDS: usize = 2;

/// What one picture is drawn from.
#[derive(Clone)]
pub struct Frame {
    pub bands: [f32; 64],
    pub pcm: [f32; N],
    pub stereo: Option<Stereo>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            bands: [0.; 64],
            pcm: [0.; N],
            stereo: None,
        }
    }
}

/// Collects the samples a host is playing and analyses the newest ones.
///
/// `push` only copies, so it is cheap enough for an audio callback. To push on
/// one thread and draw on another, share it in a `Mutex`.
pub struct Sound {
    rate: u32,
    /// Ring of stereo samples.
    ring: Vec<[f32; 2]>,
    written: usize,
    delay: f32,
    analyze: Box<dyn FnMut([f32; N]) -> [f32; 64] + Send>,
    frame: Frame,
    last: Option<f32>,
}
impl Sound {
    /// `rate` is in samples per second, for each channel.
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(1);
        Self {
            rate,
            ring: vec![[0.; 2]; rate as usize * KEPT_SECONDS + N],
            written: 0,
            delay: 0.,
            analyze: Box::new(analyzer(rate)),
            frame: Frame::default(),
            last: None,
        }
    }
    /// Call it when a song with another sample rate starts. Forgets the sound.
    pub fn set_rate(&mut self, rate: u32) {
        if rate.max(1) != self.rate {
            let delay = self.delay;
            *self = Self::new(rate);
            self.delay = delay;
        }
    }
    /// Seconds between `push` and the moment the sound is heard, at most 2.
    /// The picture waits as long.
    pub fn set_delay(&mut self, seconds: f32) {
        self.delay = if seconds.is_finite() {
            seconds.clamp(0., KEPT_SECONDS as f32)
        } else {
            0.
        };
    }
    /// The next samples being played, interleaved (LRLR for stereo), from -1 to 1.
    /// Any amount at a time, but each sample only once. With more than two
    /// channels the first two are used.
    pub fn push(&mut self, pcm: &[f32], channels: usize) {
        self.add(pcm, channels, |v| v);
    }
    /// The same for 16-bit samples.
    pub fn push_i16(&mut self, pcm: &[i16], channels: usize) {
        self.add(pcm, channels, |v| v as f32 / 32768.);
    }
    fn add<T: Copy>(&mut self, pcm: &[T], channels: usize, to: impl Fn(T) -> f32) {
        if channels == 0 {
            return;
        }
        for frame in pcm.chunks_exact(channels) {
            let at = self.written % self.ring.len();
            self.ring[at] = [to(frame[0]), to(frame[channels.min(2) - 1])];
            self.written += 1;
        }
    }
    /// Forgets the sound: call it on pause, stop and seek.
    pub fn clear(&mut self) {
        self.written = 0;
    }
    /// The sound for a picture drawn at `time`, in seconds on the host's clock.
    /// Levels rise at once and fall smoothly.
    pub fn frame(&mut self, time: f32) -> &Frame {
        let dt = self.last.replace(time).map_or(0., |t| time - t);
        let fall = 0.945f32.powf(dt.clamp(0., 1.) * 60.);
        let end = self
            .written
            .saturating_sub((self.delay * self.rate as f32) as usize);
        let levels = if end == 0 {
            self.frame.pcm.fill(0.);
            self.frame.stereo = None;
            [0.; 64]
        } else {
            let mut pcm = [[0.; N]; 2];
            let count = end.min(N);
            for i in 0..count {
                let from = self.ring[(end - count + i) % self.ring.len()];
                for (channel, v) in pcm.iter_mut().zip(from) {
                    channel[N - count + i] = if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
                }
            }
            let mono = std::array::from_fn(|i| (pcm[0][i] + pcm[1][i]) * 0.5);
            let mix = (self.analyze)(mono);
            let bands = if pcm[0] == pcm[1] {
                [mix; 2]
            } else {
                [(self.analyze)(pcm[0]), (self.analyze)(pcm[1])]
            };
            self.frame.pcm = mono;
            self.frame.stereo = Some(Stereo { pcm, bands });
            mix
        };
        for (band, level) in self.frame.bands.iter_mut().zip(levels) {
            *band = level.max(*band * fall);
        }
        &self.frame
    }
}

/// Steady beat and moving tones for when no song is playing.
pub fn synthetic(t: f32, pcm: &mut [f32; N], bands: &mut [f32; 64]) {
    for (i, v) in pcm.iter_mut().enumerate() {
        let x = i as f32 * std::f32::consts::TAU / N as f32;
        *v = 0.52 * (x * 5. + t * 2.).sin()
            + 0.22 * (x * 13. - t * 3.).sin()
            + 0.12 * (x * 37. + t).sin();
    }
    for (i, v) in bands.iter_mut().enumerate() {
        *v = 0.32 + 0.2 * (i as f32 * 0.24 + t * 2.).sin() + 0.11 * (i as f32 * 1.7 - t * 3.).cos();
    }
    bands[3] += 0.5 * (-10. * (t % 0.5)).exp();
}
/// Turns 2048 samples into the 64 bands that presets read, 20 Hz to 20 kHz.
pub fn analyzer(rate: u32) -> impl FnMut([f32; N]) -> [f32; 64] {
    let fft = FftPlanner::new().plan_fft_forward(N);
    let mut buf = vec![Complex::default(); N];
    let window: Vec<_> = (0..N)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())
        .collect();
    move |samples| {
        for i in 0..N {
            buf[i] = Complex::new(samples[i] * window[i], 0.);
        }
        fft.process(&mut buf);
        let amp = |x: Complex<f32>| (x.norm() * 4. / N as f32).sqrt().min(1.);
        let mut bands = [0f32; 64];
        let mut seen = [false; 64];
        for (i, x) in buf[1..N / 2].iter().enumerate() {
            let hz = (i + 1) as f32 * rate as f32 / N as f32;
            let k = ((hz / 20.).log10() * 64. / 3.) as usize;
            if k < 64 {
                seen[k] = true;
                bands[k] = bands[k].max(amp(*x));
            }
        }
        // Below ~150 Hz the bands are narrower than the FFT bin spacing, so
        // most of them receive no bin. Read those from the spectrum linearly
        // interpolated at the band centre instead of leaving them at zero.
        let bin_hz = rate as f32 / N as f32;
        for k in (0..64).filter(|&k| !seen[k]) {
            let hz = 20. * 10f32.powf((k as f32 + 0.5) * 3. / 64.);
            let pos = (hz / bin_hz).clamp(1., (N / 2 - 1) as f32);
            let (lo, t) = (pos.floor() as usize, pos.fract());
            bands[k] = amp(buf[lo]) * (1. - t) + amp(buf[(lo + 1).min(N / 2 - 1)]) * t;
        }
        bands
    }
}
#[test]
fn frequency() {
    let mut analyze = analyzer(48000);
    assert_eq!(analyze([0.; N]), [0.; 64]);
    for (hz, range) in [(94., 0..16), (1000., 32..40), (8000., 54..60)] {
        let b = analyze(std::array::from_fn(|i| {
            (i as f32 * std::f32::consts::TAU * hz / 48000.).sin()
        }));
        assert!(b[range].iter().any(|&v| v > 0.85));
    }
}
#[test]
fn no_holes_in_bass_bands() {
    let mut analyze = analyzer(48000);
    let mut seed = 12345u32;
    let b = analyze(std::array::from_fn(|_| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 23) as f32 - 1.
    }));
    assert!(b.iter().all(|&v| v > 0.0), "empty band in {b:?}");
}
#[cfg(test)]
fn tone(hz: f32, from: usize, count: usize) -> Vec<f32> {
    (from..from + count)
        .flat_map(|i| [(i as f32 * std::f32::consts::TAU * hz / 48000.).sin(); 2])
        .collect()
}
#[test]
fn pushed_sound_is_analysed_whatever_the_pieces() {
    let pcm = tone(1000., 0, 9600);
    let mut whole = Sound::new(48000);
    whole.push(&pcm, 2);
    let mut pieces = Sound::new(48000);
    for part in pcm.chunks(2 * 333) {
        pieces.push(part, 2);
    }
    let (a, b) = (whole.frame(0.).clone(), pieces.frame(0.));
    assert_eq!(a.bands, b.bands);
    assert_eq!(a.pcm, b.pcm);
    assert!(a.bands[32..40].iter().any(|&v| v > 0.85));
    // The ring has wrapped and the newest sample is still the last one.
    let mut long = Sound::new(48000);
    long.push(&vec![0.; 2 * 48000 * 3], 2);
    long.push(&[0.5, -0.25], 2);
    let frame = long.frame(0.);
    assert_eq!(frame.pcm[N - 1], 0.125);
    assert_eq!(frame.stereo.as_ref().unwrap().pcm[1][N - 1], -0.25);
}
#[test]
fn silence_after_clear_falls_smoothly() {
    let mut sound = Sound::new(48000);
    sound.push_i16(&[16384; 4096], 1);
    let loud = sound.frame(0.).bands;
    assert_eq!(sound.frame(0.).pcm[0], 0.5);
    sound.clear();
    let next = sound.frame(1. / 60.);
    assert_eq!(next.pcm, [0.; N]);
    for (after, before) in next.bands.iter().zip(loud) {
        assert!((after - before * 0.945).abs() < 1e-4);
    }
}
#[test]
fn the_picture_waits_for_the_speakers() {
    let mut sound = Sound::new(48000);
    sound.set_delay(0.1);
    sound.push(&tone(1000., 0, 4000), 2);
    assert_eq!(sound.frame(0.).pcm, [0.; N]);
    sound.push(&tone(1000., 4000, 4000), 2);
    let heard = sound.frame(0.).pcm[N - 1];
    assert!((heard - tone(1000., 3199, 1)[0]).abs() < 1e-5);
}
