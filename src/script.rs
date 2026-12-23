use crate::{
    eel::{self, Block, Buffer, Global, VARS},
    expr::{Inputs, BUILTINS},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Source {
    pub init: String,
    pub frame: String,
    pub beat: String,
    /// MilkDrop equations use the projectM EEL grammar and builtins.
    pub projectm: bool,
}

#[derive(Clone, Default)]
pub struct Script {
    pub names: Vec<String>,
    /// Text it was compiled from, to notice edits.
    pub source: String,
    init: Block,
    frame: Block,
    beat: Block,
}
pub fn existing(name: &str, names: &mut Vec<String>) -> Result<(usize, usize)> {
    Ok((
        names
            .iter()
            .position(|v| v == name)
            .with_context(|| format!("declare {name} in script.init first"))?,
        names.len(),
    ))
}
fn declare(name: &str, names: &mut Vec<String>) -> Result<(usize, usize)> {
    ensure!(
        !name.is_empty()
            && name.len() <= 64
            && !name.as_bytes()[0].is_ascii_digit()
            && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && !BUILTINS[..8].contains(&name)
            && ![
                "sin", "cos", "sqrt", "abs", "min", "max", "pow", "spectrum", "lerp", "clamp",
                "megabuf", "gmegabuf", "loop", "while"
            ]
            .contains(&name),
        "invalid or reserved variable: {name}"
    );
    let visible = names.len();
    if let Some(i) = names.iter().position(|n| n == name) {
        return Ok((i, visible));
    }
    ensure!(visible < VARS, "maximum {VARS} variables");
    names.push(name.into());
    Ok((visible, visible))
}
impl Source {
    pub fn compile(self) -> Result<Script> {
        let projectm = self.projectm;
        self.compile_with_dialect(projectm)
    }
    pub fn compile_with_dialect(self, projectm: bool) -> Result<Script> {
        let mut s = Script {
            source: format!("{:?}", (&self.init, &self.frame, &self.beat, projectm)),
            ..Default::default()
        };
        for (section, src, out) in [
            ("init", self.init, &mut s.init),
            ("beat", self.beat, &mut s.beat),
            ("frame", self.frame, &mut s.frame),
        ] {
            for line in eel::statements(&src) {
                ensure!(
                    out.len() < eel::STATEMENTS,
                    "too many statements in {section}"
                );
                out.push(
                    eel::compile(
                        line,
                        &mut s.names,
                        if section == "init" { declare } else { existing },
                        projectm,
                    )
                    .with_context(|| format!("script.{section}: {line}"))?,
                );
            }
        }
        Ok(s)
    }
}
#[derive(Default)]
pub struct Runtime {
    vars: Option<[f32; VARS]>,
    local: Buffer,
    pub global: Global,
    frame: u64,
    start: Option<f32>,
    pub timing: Option<(f32, f32)>,
    pub detector: BeatDetector,
    /// Seconds into the song playing and its length, as `song_position` and `song_duration`.
    pub song: [f32; 2],
    /// Seen as `song_playing`, 0 or 1.
    pub paused: bool,
    /// How loud the left and right channels are, as `level_left` and `level_right`.
    pub loud: [f32; 2],
    /// Seen as `wave_start`.
    pub wave_start: f32,
}
#[derive(Clone)]
pub struct BeatDetector {
    last: Option<f32>,
    previous: [f32; 64],
    last_hit: Option<f32>,
    threshold: f32,
}
impl Default for BeatDetector {
    fn default() -> Self {
        Self {
            last: None,
            previous: [0.; 64],
            last_hit: None,
            threshold: 0.,
        }
    }
}
impl BeatDetector {
    pub fn update(&mut self, time: f32, bands: &[f32; 64]) -> bool {
        let elapsed = self.last.replace(time).map(|t| time - t);
        let dt = elapsed.unwrap_or(0.).clamp(0., 0.1);
        // Positive spectral flux with a decaying threshold and a refractory period.
        let flux = bands
            .iter()
            .zip(self.previous)
            .map(|(x, y)| (x - y).max(0.).powi(2))
            .sum::<f32>()
            .sqrt();
        self.previous = *bands;
        let continuous = elapsed.is_some_and(|t| (0.0..=0.5).contains(&t));
        if !continuous {
            self.threshold = 0.;
            self.last_hit = None;
        }
        let hit = continuous
            && flux > self.threshold.max(0.16)
            && self.last_hit.is_none_or(|t| time - t >= 0.18);
        if hit {
            self.last_hit = Some(time);
        }
        if continuous {
            self.threshold = (self.threshold * (-4. * dt).exp()).max(1.35 * flux);
        }
        hit
    }
}
impl Runtime {
    #[cfg(test)]
    pub fn step<'a>(
        &mut self,
        s: &Script,
        time: f32,
        bass: f32,
        bands: &'a [f32; 64],
    ) -> Inputs<'a> {
        self.step_with_audio(s, time, bass, bands, None, [1, 1])
    }
    pub(crate) fn frame_number(&self) -> u32 {
        self.frame as u32
    }
    pub fn step_with_audio<'a>(
        &mut self,
        s: &Script,
        time: f32,
        bass: f32,
        bands: &'a [f32; 64],
        levels: Option<crate::milk_audio::Levels>,
        size: [u32; 2],
    ) -> Inputs<'a> {
        let dt = self
            .detector
            .last
            .map_or(0., |last| (time - last).clamp(0., 0.1));
        let hit = self.detector.update(time, bands);
        let mut input = Inputs::new(time, dt, bass, bands);
        input.set_size(size);
        let (fps, duration) = self.timing.unwrap_or((60., 30.));
        let start = self.start.get_or_insert(time);
        let progress = ((time - *start) / duration).clamp(0., 1.);
        input.set_clock(fps, progress);
        input.set_now(crate::now::local());
        input.set_song(self.song);
        input.set_playing(!self.paused, self.loud);
        input.set_wave_start(self.wave_start);
        if let Some(levels) = levels {
            input.set_levels(levels);
        }
        input.tick(hit, self.frame);
        let mut vars = self.vars.take().unwrap_or([0.; VARS]);
        self.global.reset_budget();
        for (enabled, block) in [(self.frame == 0, &s.init), (hit, &s.beat), (true, &s.frame)] {
            if enabled {
                eel::run(block, &input, &mut vars, &mut self.local, &mut self.global);
            }
        }
        input.vars = vars;
        self.vars = Some(vars);
        self.frame += 1;
        input
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle() {
        let s = Source {
            init: "hits=0; total=1; observed=0".into(),
            beat: "hits=hits+1".into(),
            frame: "total=total+hits; observed=frame+beat".into(),
            ..Default::default()
        }
        .compile()
        .unwrap();
        let mut r = Runtime::default();
        let mut step = |t, x| r.step(&s, t, x, &[x; 64]).vars;
        assert_eq!(step(0., 0.)[..3], [0., 1., 0.]);
        assert_eq!(step(0.05, 1.)[..3], [1., 2., 2.]);
        assert_eq!(step(0.10, 1.)[..3], [1., 3., 2.]);
        step(0.12, 0.);
        assert_eq!(step(0.15, 1.)[0], 1.);
        step(0.24, 0.);
        assert_eq!(step(0.4, 1.)[0], 2.);
        assert_eq!(Runtime::default().step(&s, 0., 1., &[1.; 64]).vars[0], 0.);
    }
    #[test]
    fn song_clock() {
        let s = Source {
            init: "done=0; left=0".into(),
            frame: "done=song_position/max(1,song_duration); left=song_duration-song_position".into(),
            ..Default::default()
        }
        .compile()
        .unwrap();
        let mut r = Runtime::default();
        assert_eq!(r.step(&s, 0., 0., &[0.; 64]).vars[..2], [0., 0.]);
        r.song = [60., 240.];
        assert_eq!(r.step(&s, 0.05, 0., &[0.; 64]).vars[..2], [0.25, 180.]);
    }
    #[test]
    fn invalid_assignments() {
        for init in ["bass=2", "x=y", "1x=1", "x=x+1", "sin=0", "x=1+"] {
            assert!(Source {
                init: init.into(),
                ..Default::default()
            }
            .compile()
            .is_err());
        }
        assert!(Source {
            frame: "missing=1".into(),
            ..Default::default()
        }
        .compile()
        .is_err());
    }
}

#[cfg(test)]
mod eel_tests {
    use super::*;
    fn script(init: &str, frame: &str) -> Script {
        Source {
            init: init.into(),
            frame: frame.into(),
            ..Default::default()
        }
        .compile()
        .unwrap()
    }
    #[test]
    fn audio_inputs_and_native_shadowing() {
        let s = script("x=0;y=0", "x=bass_att+mid_att+treb_att;y=vol+vol_att");
        let a = Runtime::default().step_with_audio(
            &s,
            0.,
            0.,
            &[0.; 64],
            Some([1., 2., 3., 4., 5., 6., 7., 8.]),
            [1, 1],
        );
        assert_eq!(a.vars[..2], [15., 15.]);
        assert_eq!(a.attenuation(), [4., 5., 6., 8.]);
        let s = script("vol=5;x=0", "x=vol");
        assert_eq!(Runtime::default().step(&s, 0., 0., &[0.; 64]).vars[1], 5.);
    }
    #[test]
    fn memory_scope_and_bounds() {
        let s = script(
            "x=0;reg99+=1;megabuf(0)=4;megabuf(-1)=9;megabuf(1048576)=12;gmegabuf(1048575)=5",
            "reg99+=1;x=reg99+megabuf(0)+gmegabuf(1048575)+megabuf(-1)+megabuf(1048576)",
        );
        let mut r = Runtime::default();
        assert_eq!(r.step(&s, 0., 0., &[0.; 64]).vars[0], 11.);
        assert_eq!(r.step(&s, 1., 0., &[0.; 64]).vars[0], 12.);
        assert_eq!(Runtime::default().step(&s, 0., 0., &[0.; 64]).vars[0], 11.);
        let local = Buffer::default();
        assert_eq!(r.global.read(&local, false, 0.), 0.);
        assert_eq!(r.global.read(&local, true, 1048575.), 5.);
    }
    #[test]
    fn budgets() {
        let mut r = Runtime::default();
        let s = script(
            "i=0;loop(-1,i=99);while(i+=1;1);j=i;loop(4096,loop(4096,i+=1))",
            "j+=1",
        );
        let a = r.step(&s, 0., 0., &[0.; 64]);
        assert_eq!(a.vars[1], 4096.);
        assert!(a.vars[0] < 4096. * 4096. && r.global.limited);
        assert_eq!(r.step(&s, 1., 0., &[0.; 64]).vars[1], 4097.);
        assert!(!r.global.limited);
        for bad in [
            "loop(3,)",
            "while()",
            "loop(2,reg00=1",
            "megabuf()=1",
            &format!("{}x=1{}", "loop(1,".repeat(15), ")".repeat(15)),
        ] {
            assert!(Source {
                init: bad.into(),
                ..Default::default()
            }
            .compile()
            .is_err());
        }
    }
}
