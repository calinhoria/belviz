//! Two-pass waveform sampling following projectM CustomWaveform::Draw
//! (569b46e, LGPL-2.1). Inputs are aligned PCM in MilkDrop units or FFT bins.

pub(crate) struct Sampling {
    pub spectrum: bool,
    pub separation: usize,
    pub smoothing: f32,
    pub scale: f32,
}

impl Sampling {
    pub fn fill(&self, source: &[f32], output: &mut [f32]) {
        let n = output.len();
        if n == 0 {
            return;
        }
        let stride = if self.spectrum {
            (source.len() - self.separation.min(n - 1).min(source.len() - 1)) as f32 / n as f32
        } else {
            (source.len() as f32 / n as f32).min(1.)
        };
        let keep = (self.smoothing.max(0.) * 0.98).sqrt();
        let add = 1. - keep;
        output[0] = source[0];
        for i in 1..n {
            output[i] = source[(i as f32 * stride) as usize] * add + output[i - 1] * keep;
        }
        for i in (0..n - 1).rev() {
            output[i] = output[i] * add + output[i + 1] * keep;
        }
        let gain = self.scale * if self.spectrum { 0.15 } else { 0.004 };
        for value in output {
            *value *= gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_uses_full_range_and_cuts_high_bins() {
        let src: [f32; 512] = std::array::from_fn(|i| i as f32);
        let mut out = [0.; 4];
        let sampling = Sampling {
            spectrum: true,
            separation: 2,
            smoothing: 0.,
            scale: 2.,
        };
        sampling.fill(&src, &mut out);
        assert_eq!(out, [0., 127., 255., 382.].map(|x| x * 0.3));
    }
    #[test]
    fn pcm_uses_first_samples_then_stretches_at_480() {
        let src: [f32; 480] = std::array::from_fn(|i| i as f32);
        let mut out = [0.; 512];
        let sampling = Sampling {
            spectrum: false,
            separation: 12,
            smoothing: 0.,
            scale: 1.,
        };
        sampling.fill(&src, &mut out[..2]);
        assert_eq!(out[1], 0.004);
        sampling.fill(&src, &mut out);
        assert_eq!(out[1], 0.);
        assert_eq!(out[511], 479. * 0.004);
    }
    #[test]
    fn impulse_is_filtered_in_both_directions() {
        let mut out = [0.; 3];
        Sampling {
            spectrum: false,
            separation: 0,
            smoothing: 0.25 / 0.98,
            scale: 1.,
        }
        .fill(&[0., 1., 0.], &mut out);
        assert_eq!(out, [0.1875, 0.375, 0.25].map(|x| x * 0.004));
    }
}
