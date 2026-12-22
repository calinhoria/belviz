//! Which part of the sound a component or effect follows.
use crate::Stereo;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Mix,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    #[default]
    Bass,
    Mid,
    Treble,
    /// Everything.
    Full,
    /// `audio_low` to `audio_high`.
    Range,
}
pub const LOW: f32 = 20.;
pub const HIGH: f32 = 20000.;

/// Position of a frequency in the 64 logarithmic bands.
fn position(hz: f32) -> f32 {
    ((hz / LOW).log10() * 64. / 3.).clamp(0., 64.)
}
pub fn range(low: Option<f32>, high: Option<f32>) -> Result<[f32; 2]> {
    let (low, high) = (low.unwrap_or(LOW), high.unwrap_or(HIGH));
    ensure!(
        (LOW..=HIGH).contains(&low) && (LOW..=HIGH).contains(&high) && low < high,
        "audio_low and audio_high must be 20 to 20000 Hz, the low one first"
    );
    Ok([position(low), position(high)])
}
impl Band {
    pub fn range(self, low: Option<f32>, high: Option<f32>) -> Result<[f32; 2]> {
        Ok(match self {
            Self::Bass => [0., 16.],
            Self::Mid => [16., 40.],
            Self::Treble => [40., 64.],
            Self::Full => [0., 64.],
            Self::Range => range(low, high)?,
        })
    }
}
impl Channel {
    pub fn bands<'a>(self, mix: &'a [f32; 64], stereo: Option<&'a Stereo>) -> &'a [f32; 64] {
        match (self, stereo) {
            (Self::Left, Some(s)) => &s.bands[0],
            (Self::Right, Some(s)) => &s.bands[1],
            _ => mix,
        }
    }
}
fn clean(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0., 1.5)
    } else {
        0.
    }
}
/// Level between two band positions: the loudest band inside, or a blend of
/// the nearest two when the part is narrower than a band.
pub fn level(bands: &[f32; 64], [from, to]: [f32; 2]) -> f32 {
    if to - from < 1.5 {
        let at = ((from + to) * 0.5 - 0.5).clamp(0., 63.);
        let (i, t) = (at as usize, at.fract());
        return clean(bands[i]) * (1. - t) + clean(bands[(i + 1).min(63)]) * t;
    }
    let (a, b) = (
        (from.round() as usize).min(63),
        (to.round() as usize).clamp(1, 64),
    );
    bands[a..b.max(a + 1)]
        .iter()
        .copied()
        .map(clean)
        .fold(0., f32::max)
}
