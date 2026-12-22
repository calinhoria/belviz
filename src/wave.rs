use crate::Stereo;
use crate::{
    expr::{Expr, Inputs},
    listen::Channel,
    scope::{self, Data},
    shape::Color,
    Value,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use wgpu::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Linear,
    Circular,
    Spectrum,
    Milkdrop,
    /// Spectrum bars around a circle.
    Ring,
}
/// Which way spectrum bars grow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Up,
    Down,
    Both,
}
pub const MAX_BARS: usize = 256;

/// A colour from some place on: 0 is the bottom or the left, 1 the other end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub at: f32,
    pub color: String,
}
/// Stops as colour and place, padded with places that are never reached.
fn stops(list: Option<Vec<Stop>>) -> Result<[[f32; 4]; 8]> {
    let mut out = [[0., 0., 0., 2.]; 8];
    let mut list = list.unwrap_or_default();
    anyhow::ensure!(list.len() <= 8, "at most 8 color stops");
    list.sort_by(|a, b| a.at.total_cmp(&b.at));
    for (slot, stop) in out.iter_mut().zip(list) {
        anyhow::ensure!(
            (0. ..=1.).contains(&stop.at),
            "a color stop must be from 0 to 1"
        );
        let [r, g, b] = crate::parse_rgb(&stop.color)?;
        *slot = [r, g, b, stop.at];
    }
    Ok(out)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Name used by `apply_to` in `[[effect]]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Place among components of every kind; higher is drawn later. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<i32>,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub color: Option<Color>,
    pub position: Option<[Value; 2]>,
    pub amplitude: Option<Value>,
    pub radius: Option<Value>,
    pub width: Option<Value>,
    pub thickness: Option<Value>,
    pub rotation: Option<Value>,
    pub opacity: Option<Value>,
    /// Colour at the other end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_channel: Option<Channel>,
    /// What is drawn: `trace` for a line, `envelope` or `analyzer` for a spectrum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Data>,
    /// The bars become one filled shape and their peaks one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<bool>,
    /// In Hz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_low: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_high: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smoothing: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_gap: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_stops: Option<Vec<Stop>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizontal_stops: Option<Vec<Stop>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend_stops: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peaks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_hold: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_fall: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_size: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_color: Option<String>,
    pub milk: Option<crate::milk_wave::Source>,
}

#[derive(Clone)]
pub struct Wave {
    kind: Kind,
    color: [Expr; 3],
    params: [Expr; 8],
    pub milk: Option<crate::milk_wave::Settings>,
    end: Option<[f32; 3]>,
    bars: usize,
    pub direction: Direction,
    channel: Channel,
    data: Data,
    joined: bool,
    range: [f32; 2],
    smoothing: Expr,
    /// Corner, segment gap, peak hold, fall and size.
    form: [Expr; 5],
    segments: u32,
    up: [[f32; 4]; 8],
    across: [[f32; 4]; 8],
    blend: bool,
    peaks: bool,
    peak_color: Option<[f32; 3]>,
}

impl Source {
    pub(crate) fn projectm(
        var: impl Fn(&str) -> String,
        milk: Option<crate::milk_wave::Source>,
        thick: f32,
    ) -> Self {
        let field = |key: &str| Value::Formula(var(key));
        let classic = milk.is_some();
        Self {
            id: None,
            z: None,
            kind: if classic {
                Kind::Milkdrop
            } else {
                Kind::Linear
            },
            color: Some(Color::Channels(["wave_r", "wave_g", "wave_b"].map(field))),
            position: Some([
                field("wave_x"),
                if classic {
                    field("wave_y")
                } else {
                    Value::Formula(format!("1-({})", var("wave_y")))
                },
            ]),
            opacity: Some(if classic {
                field("wave_a")
            } else {
                Value::Formula(format!("clamp({},0,1)", var("wave_a")))
            }),
            amplitude: (!classic).then(|| Value::Formula(format!("0.15*({})", var("wave_scale")))),
            thickness: (!classic).then_some(Value::Number(thick)),
            width: None,
            radius: None,
            rotation: None,
            milk,
            end_color: None,
            bars: None,
            direction: None,
            audio_channel: None,
            data: None,
            joined: None,
            audio_low: None,
            audio_high: None,
            smoothing: None,
            corner_radius: None,
            segments: None,
            segment_gap: None,
            vertical_stops: None,
            horizontal_stops: None,
            blend_stops: None,
            peaks: None,
            peak_hold: None,
            peak_fall: None,
            peak_size: None,
            peak_color: None,
        }
    }

    pub fn compile(self, names: &[String]) -> Result<Wave> {
        let rgb = match self.color {
            None => [1.; 3].map(Expr::number),
            Some(Color::Hex(s)) => crate::parse_rgb(&s)?.map(Expr::number),
            Some(Color::Channels([r, g, b])) => {
                [r.compile(names)?, g.compile(names)?, b.compile(names)?]
            }
        };
        let [x, y] = self.position.unwrap_or([
            Value::Number(0.5),
            Value::Number(if matches!(self.kind, Kind::Spectrum) {
                0.9
            } else {
                0.5
            }),
        ]);
        let param = |v: Option<Value>, default| v.unwrap_or(Value::Number(default)).compile(names);
        anyhow::ensure!(
            matches!(self.kind, Kind::Milkdrop) == self.milk.is_some(),
            "type milkdrop requires milk parameters"
        );
        // A line goes through this many points of the sound, or through all of them.
        let line = matches!(self.kind, Kind::Linear);
        let data = self.data.unwrap_or_default();
        let joined = self.joined.unwrap_or(false);
        let upright = matches!(self.kind, Kind::Spectrum);
        anyhow::ensure!(
            match data {
                Data::Plain => true,
                Data::Trace => line,
                Data::Envelope | Data::Analyzer => upright || matches!(self.kind, Kind::Ring),
            },
            "data = \"trace\" needs type linear, \"envelope\" and \"analyzer\" a spectrum"
        );
        anyhow::ensure!(
            !joined || upright && self.direction.unwrap_or_default() == Direction::Up,
            "joined needs type spectrum that grows up"
        );
        let bars = self.bars.unwrap_or(match data {
            Data::Trace => 256,
            _ if line => 0,
            _ => 64,
        }) as usize;
        anyhow::ensure!(
            (2..=MAX_BARS).contains(&bars) || line && self.bars.is_none(),
            "bars must be 2 to {MAX_BARS}"
        );
        Ok(Wave {
            end: self
                .end_color
                .as_deref()
                .map(crate::parse_rgb)
                .transpose()?,
            bars,
            direction: self.direction.unwrap_or_default(),
            channel: self.audio_channel.unwrap_or_default(),
            data,
            joined,
            range: crate::listen::range(self.audio_low, self.audio_high)?,
            smoothing: param(self.smoothing, 0.)?,
            form: [
                param(self.corner_radius, 1.)?,
                param(self.segment_gap, 0.25)?,
                param(self.peak_hold, 0.4)?,
                param(self.peak_fall, 0.6)?,
                param(self.peak_size, 4.)?,
            ],
            segments: {
                let n = self.segments.unwrap_or(0);
                anyhow::ensure!(n <= 128, "segments must be 0 to 128");
                n
            },
            up: stops(self.vertical_stops)?,
            across: stops(self.horizontal_stops)?,
            blend: self.blend_stops.unwrap_or(false),
            peaks: self.peaks.unwrap_or(false),
            peak_color: self
                .peak_color
                .as_deref()
                .map(crate::parse_rgb)
                .transpose()?,
            milk: self.milk.map(|m| m.compile(names)).transpose()?,
            kind: self.kind,
            color: rgb,
            params: [
                x.compile(names)?,
                y.compile(names)?,
                param(self.amplitude, 0.15)?,
                param(self.radius, 0.25)?,
                param(self.width, 0.9)?,
                param(self.thickness, 2.)?,
                param(self.rotation, 0.)?,
                param(self.opacity, 1.)?,
            ],
        })
    }
}

impl Wave {
    pub fn update(&self, input: &Inputs, slot: &mut [f32]) {
        for (dst, expr) in slot.iter_mut().zip(&self.params) {
            *dst = expr.eval(input).clamp(-10000., 10000.);
        }
        for (v, e) in slot[8..11].iter_mut().zip(&self.color) {
            *v = e.eval(input).clamp(0., 1.);
        }
        slot[11] = self.kind as u8 as f32;
    }
    pub fn draw(&self, i: usize, pass: &mut RenderPass<'_>) {
        let start = i as u32 * 2048;
        let count = match self.kind {
            Kind::Linear if self.bars > 0 => self.bars as u32 - 1,
            Kind::Linear => 2047,
            Kind::Circular => 2048,
            Kind::Spectrum | Kind::Ring => self.bars as u32 * if self.peaks { 3 } else { 1 },
            Kind::Milkdrop => return,
        };
        pass.draw(0..6, start..start + count);
    }
}

/// Bars and channels for the waveform shader, matching `Extra` in wave.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shared {
    bars: [[f32; MAX_BARS]; 8],
    peaks: [[f32; MAX_BARS]; 8],
    stereo: [[f32; 2048]; 2],
    /// `Style` in the shader.
    style: [[[f32; 16]; 5]; 8],
}
pub struct Bars {
    data: Box<Shared>,
    /// Time each peak has been waiting, and how fast it falls.
    waiting: Box<[[[f32; 2]; MAX_BARS]; 8]>,
    scopes: [scope::Scope; 8],
    analyzer: Option<scope::Analyzer>,
    pub buffer: Buffer,
}
impl Bars {
    pub fn new(d: &Device) -> Self {
        Self {
            data: Box::new(bytemuck::Zeroable::zeroed()),
            waiting: Box::new([[[0.; 2]; MAX_BARS]; 8]),
            scopes: Default::default(),
            analyzer: None,
            buffer: d.create_buffer(&BufferDescriptor {
                label: Some("Waveform audio"),
                size: std::mem::size_of::<Shared>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }
    pub fn inherit(&mut self, old: &Self) {
        self.data.bars = old.data.bars;
        self.data.peaks = old.data.peaks;
        self.scopes = old.scopes.clone();
    }
    pub fn update(
        &mut self,
        q: &Queue,
        waves: &[Wave],
        input: &Inputs,
        (mix, pcm): (&[f32; 64], &[f32; 2048]),
        stereo: Option<&Stereo>,
    ) {
        for (i, w) in waves.iter().enumerate().take(8) {
            let bands = w.channel.bands(mix, stereo);
            let smoothing = w.smoothing.eval(input).clamp(0., 1.);
            let step = (w.range[1] - w.range[0]) / w.bars as f32;
            let sound = match (w.channel, stereo) {
                (Channel::Left, Some(s)) => &s.pcm[0],
                (Channel::Right, Some(s)) => &s.pcm[1],
                _ => pcm,
            };
            let mut measured = [0.; MAX_BARS];
            let out = &mut measured[..w.bars];
            match w.data {
                Data::Plain => {}
                Data::Trace => {
                    self.scopes[i].trace(sound, input.dt(), out);
                    self.data.bars[i] = measured;
                }
                Data::Envelope => self.scopes[i].envelope(sound, input.dt(), out),
                Data::Analyzer => self
                    .analyzer
                    .get_or_insert_with(Default::default)
                    .levels(sound, w.range, out),
            }
            let moving = if w.data == Data::Trace { 0 } else { w.bars };
            for (k, bar) in self.data.bars[i][..moving].iter_mut().enumerate() {
                let from = w.range[0] + k as f32 * step;
                let now = if w.data == Data::Plain {
                    crate::listen::level(bands, [from, from + step])
                } else {
                    measured[k]
                };
                let time = smoothing * if now > *bar { 0.08 } else { 0.6 };
                *bar += (now - *bar) * (1. - (-input.dt() / time.max(1e-5)).exp());
                if smoothing == 0. {
                    *bar = now;
                }
            }
            let [corner, gap, hold, fall, size] = w.form.each_ref().map(|e| e.eval(input));
            if w.peaks {
                let dt = input.dt();
                for k in 0..w.bars {
                    let bar = self.data.bars[i][k];
                    let peak = &mut self.data.peaks[i][k];
                    let [waited, speed] = &mut self.waiting[i][k];
                    if bar >= *peak {
                        (*peak, *waited, *speed) = (bar, 0., 0.);
                    } else if *waited < hold {
                        *waited += dt;
                    } else {
                        // Slow at first, like something dropped.
                        *speed += 4. * fall.max(0.) * dt;
                        *peak = (*peak - *speed * dt).max(bar);
                    }
                }
            }
            // Without stereo sound both channels are the mix.
            let channel = if stereo.is_some() { w.channel as u8 } else { 0 };
            let [r, g, b] = w.end.unwrap_or_default();
            let [pr, pg, pb] = w.peak_color.unwrap_or([-1.; 3]);
            let style = self.data.style[i].as_flattened_mut();
            style[..16].copy_from_slice(&[
                w.bars as f32,
                w.direction as u8 as f32,
                channel as f32,
                w.end.is_some() as u8 as f32,
                r,
                g,
                b,
                // 1: a line from measured points, 2: one filled shape.
                if w.data == Data::Trace {
                    1.
                } else {
                    w.joined as u8 as f32 * 2.
                },
                corner,
                w.segments as f32,
                gap.clamp(0., 0.95),
                w.blend as u8 as f32,
                pr,
                pg,
                pb,
                if w.peaks { size.max(0.5) } else { 0. },
            ]);
            style[16..48].copy_from_slice(w.up.as_flattened());
            style[48..80].copy_from_slice(w.across.as_flattened());
        }
        if let Some(s) = stereo {
            self.data.stereo = s.pcm;
        }
        q.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&*self.data));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_can_use_fewer_points() {
        let compile = |text: &str| toml::from_str::<Source>(text).unwrap().compile(&[]);
        assert_eq!(compile("type = \"linear\"").unwrap().bars, 0);
        assert_eq!(compile("type = \"linear\"\nbars = 128").unwrap().bars, 128);
        assert!(compile("type = \"linear\"\nbars = 1").is_err());
        assert_eq!(compile("type = \"spectrum\"").unwrap().bars, 64);
        assert_eq!(
            compile("type = \"linear\"\ndata = \"trace\"").unwrap().bars,
            256
        );
        assert!(compile("type = \"linear\"\ndata = \"analyzer\"").is_err());
        assert!(compile("type = \"spectrum\"\ndata = \"trace\"").is_err());
        assert!(compile("type = \"ring\"\njoined = true").is_err());
    }
}
