//! Built-in visual effects: `[[effect]]` blocks with sane defaults, formulas
//! for every parameter and an optional replacement shader.
//!
//! Effects that only add to the picture are drawn straight onto it, in the same pass as the
//! components. Those that bend or replace it (glass, water, metal...) need an HDR canvas,
//! which is then bloomed and mapped to the display.
pub(crate) mod mask;
mod photos;
use crate::{
    attachment,
    expr::{Expr, Inputs},
    listen::{self, Band, Channel},
    live::Component,
    Document, Stereo, Value,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write, path::Path};
use wgpu::*;

pub(crate) const HDR: TextureFormat = TextureFormat::Rgba16Float;
/// Glow has no transparency and is soft, so half the memory will do where the GPU can.
pub(crate) fn glow_format(d: &Device) -> TextureFormat {
    if d.features().contains(Features::RG11B10UFLOAT_RENDERABLE) {
        TextureFormat::Rg11b10Float
    } else {
        HDR
    }
}
pub(crate) const MAX: usize = 16;
const NOISE_SIDE: u32 = 512;

/// An editable number with its valid range.
pub struct Param {
    pub name: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    pub help: &'static str,
}
const fn param(name: &'static str, default: f32, min: f32, max: f32, help: &'static str) -> Param {
    Param {
        name,
        default,
        min,
        max,
        help,
    }
}
/// Where an effect can be used.
#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    /// On the scene or on components.
    Any,
    /// Weather: one per preset, over the scene and every component not in `exclude`.
    Scene,
    /// Only on components.
    Layers,
}
/// A built-in effect. `shader` is the WGSL source a custom version starts from.
pub struct Effect {
    pub name: &'static str,
    pub help: &'static str,
    pub color: &'static str,
    pub shader: &'static str,
    /// Space needed above a component per unit of `height`, in screen heights.
    pub reach: f32,
    /// Space needed below a component, in screen heights.
    pub drop: f32,
    pub scope: Scope,
    /// Its state is this many times smaller than the screen, for soft content.
    pub coarse: u32,
    /// How many sprites it draws, from its parameters and the size of the screen.
    pub sprites: Option<Sprites>,
    pub params: &'static [Param],
}
type Sprites = fn(&dyn Fn(&str) -> f32, [f32; 2]) -> u32;
/// As many as a small television can draw.
const MOST_SPRITES: f32 = 2000.;
/// What looks like real snow or rain from the sofa; the shaders know these numbers too.
const FLAKES: f32 = 600.;
const DROPS: f32 = 500.;
fn flakes(value: &dyn Fn(&str) -> f32, _: [f32; 2]) -> u32 {
    (FLAKES * value("flakes")).min(MOST_SPRITES) as u32
}
fn sparks(value: &dyn Fn(&str) -> f32, _: [f32; 2]) -> u32 {
    (70. * value("sparks")) as u32
}
fn drops(value: &dyn Fn(&str) -> f32, _: [f32; 2]) -> u32 {
    (DROPS * value("drops")).min(MOST_SPRITES) as u32
}
impl Effect {
    pub fn atmosphere(&self) -> bool {
        self.scope == Scope::Scene
    }
    /// Shared parameters followed by the ones specific to this effect.
    pub fn all_params(&self) -> impl Iterator<Item = &'static Param> {
        SHARED.iter().chain(self.params)
    }
}
const SHARED: &[Param] = &[
    param("intensity", 1., 0., 4., "brightness or amount"),
    param("speed", 1., 0., 5., "speed of motion"),
    param("scale", 1., 0.2, 5., "size of details"),
    param("opacity", 1., 0., 1., "blend with what is underneath"),
    param("audio", 1., 0., 3., "strength of the reaction to music"),
    param(
        "smoothing",
        0.5,
        0.,
        1.,
        "0 follows every hit, 1 moves slowly",
    ),
];
/// After all components, see `Config::slot`.
pub(crate) const LAST: usize = usize::MAX;
/// Every built-in effect.
pub const EFFECTS: &[Effect] = &[
    FIRE,
    SMOKE,
    RAIN,
    WINDOW_RAIN,
    SNOW,
    WATER,
    GLASS,
    METAL,
    WOOD,
    CHARCOAL,
];
const MATERIALS: [&str; 5] = ["glass", "metal", "wood", "charcoal", "water"];
const BEVEL: Param = param("bevel", 0.4, 0., 2., "width of the rounded edge");
const DIRECTION: Param = param(
    "direction",
    0.,
    -3.15,
    3.15,
    "turns the grain on flat components, in radians; 1.57 is upright",
);
const SHINE: Param = param("shine", 1., 0., 3., "strength of the highlights");
const OWN: &str = "how much of the component's own color stays";
const GLASS: Effect = Effect {
    name: "glass",
    help: "a material: clear, bending what is behind it, with bright edges",
    color: "#DDF3FF",
    shader: include_str!("glass.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Any,
    coarse: 1,
    sprites: None,
    params: &[
        BEVEL,
        param("refraction", 1., 0., 4., "how much it bends the picture"),
        param("dispersion", 0.5, 0., 3., "rainbow fringes near the edges"),
        param("frost", 0., 0., 2., "blurs what is seen through it"),
        param(
            "fill",
            0.,
            0.,
            1.,
            "how solid the component stays; raise it for readable text and covers",
        ),
        param("ripples", 0.3, 0., 3., "uneven surface"),
        SHINE,
        param(
            "color_amount",
            0.25,
            0.,
            1.,
            "how strongly the color tints it",
        ),
        param("own_color", 0.6, 0., 1., OWN),
    ],
};
const METAL: Effect = Effect {
    name: "metal",
    help: "a material: brushed or polished metal in a photo studio",
    color: "#C9CED6",
    shader: include_str!("metal.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Any,
    coarse: 1,
    sprites: None,
    params: &[
        BEVEL,
        param(
            "brushed",
            1.,
            0.,
            3.,
            "scratches running one way; 0 is polished like a mirror",
        ),
        param("roughness", 0.2, 0., 1., "0 reflects sharply, 1 is matte"),
        SHINE,
        DIRECTION,
        param("own_color", 0.25, 0., 1., OWN),
    ],
};
const WOOD: Effect = Effect {
    name: "wood",
    help: "a material: real timber under a clear varnish",
    color: "#FFFFFF",
    shader: include_str!("wood.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Any,
    coarse: 1,
    sprites: None,
    params: &[
        BEVEL,
        param("timber", 0., 0., 2., "0 walnut, 1 mahogany, 2 light oak"),
        param("grain", 1., 0., 2., "contrast of the grain"),
        param("varnish", 0.7, 0., 1., "0 is matte, 1 is polished"),
        SHINE,
        DIRECTION,
        param("own_color", 0., 0., 1., OWN),
    ],
};
const CHARCOAL: Effect = Effect {
    name: "charcoal",
    help: "a material: burning charcoal with glowing cracks; add fire for flames",
    color: "#FF5A14",
    shader: include_str!("charcoal.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Any,
    coarse: 1,
    sprites: None,
    params: &[
        BEVEL,
        param("heat", 1., 0., 2., "how hot the embers are"),
        param("cracks", 1., 0., 3., "width of the glowing cracks"),
        param("ash", 0.5, 0., 1.5, "white ash on top"),
        DIRECTION,
        param("own_color", 0., 0., 1., OWN),
    ],
};
const WIND: Param = param("wind", 0., -2., 2., "sideways drift");
const SMOKE: Effect = Effect {
    name: "smoke",
    help: "billowing smoke around the layers",
    color: "#C3D0DE",
    shader: include_str!("smoke.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Scene,
    coarse: 3,
    sprites: None,
    params: &[
        param("height", 1., 0., 2., "how high it reaches"),
        param("sides", 1., 0., 2., "extra height at the left and right"),
        param("turbulence", 1., 0., 3., "how much it curls"),
        WIND,
        param("warmth", 0.8, 0., 1., "orange light from the right"),
        param(
            "veil",
            0.4,
            0.,
            1.,
            "how much passes in front of the layers",
        ),
    ],
};
const RAIN: Effect = Effect {
    name: "rain",
    help: "falling rain that splashes on the layers",
    color: "#A9C4E0",
    shader: include_str!("rain.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Scene,
    coarse: 2,
    sprites: Some(drops),
    params: &[
        param("drops", 1., 0., 2., "how much it rains"),
        WIND,
        param("splash", 1., 0., 2., "how many drops splash on the layers"),
        param("splash_size", 1., 0.3, 5., "size of the splashed droplets"),
        param("splash_height", 1., 0., 4., "how high they jump"),
        param("splash_spread", 1., 0., 4., "how far they fly sideways"),
        param("splash_drops", 4., 1., 10., "droplets in one splash"),
        param("splash_light", 1., 0., 4., "brightness of the splashes"),
        param("fog", 0.6, 0., 3., "fine spray in the air"),
        param("lights", 1., 0., 2., "city lights far behind"),
    ],
};
const WINDOW_RAIN: Effect = Effect {
    name: "window_rain",
    help: "a wet window in front of a layer, with drops running down",
    color: "#A9C4E0",
    shader: include_str!("window_rain.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Layers,
    coarse: 2,
    sprites: None,
    params: &[
        param("drops", 1., 0., 2., "drops on the glass"),
        param(
            "fog",
            0.4,
            0.,
            2.,
            "mist on the glass, wiped off by running drops",
        ),
        SHINE,
    ],
};
const SNOW: Effect = Effect {
    name: "snow",
    help: "falling snow that settles on the layers",
    color: "#EAF3FF",
    shader: include_str!("snow.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Scene,
    coarse: 1,
    sprites: Some(flakes),
    params: &[
        param("flakes", 1., 0., 2., "how many are falling"),
        param(
            "crystals",
            0.,
            0.,
            2.,
            "flakes sharp enough to show their pattern",
        ),
        WIND,
        param("depth", 1., 0., 3., "snow lying on the layers"),
        param("ground", 1., 0., 3., "drifts along the bottom"),
        param("frost", 0.3, 0., 1., "ice on the edges of the layers"),
        param("sparkle", 1., 0., 3., "glittering crystals in the snow"),
    ],
};
const WATER: Effect = Effect {
    name: "water",
    help: "under the sea with sun rays; components are filled with water",
    color: "#159FC4",
    shader: include_str!("water.wgsl"),
    reach: 0.,
    drop: 0.,
    scope: Scope::Any,
    coarse: 1,
    sprites: None,
    params: &[
        BEVEL,
        param(
            "fill",
            0.75,
            0.,
            1.,
            "how full the component is; try 0.4+0.5*bass",
        ),
        param("waves", 1., 0., 3., "strength of the waves"),
        param("caustics", 1., 0., 3., "bright lines of gathered light"),
        param("rays", 1., 0., 3., "sun rays (scene only)"),
        param(
            "depth",
            0.9,
            0.,
            1.,
            "how much water lies in front of the background (scene only)",
        ),
        param("bubbles", 1., 0., 2., "rising bubbles"),
        SHINE,
        param(
            "own_color",
            0.6,
            0.,
            1.,
            "how much of the component shows in the water",
        ),
    ],
};
const FIRE: Effect = Effect {
    name: "fire",
    help: "tall curling flames with sparks and thin smoke",
    color: "#FF7A16",
    shader: include_str!("fire.wgsl"),
    reach: 0.40,
    drop: 0.,
    scope: Scope::Any,
    coarse: 2,
    sprites: Some(sparks),
    params: &[
        param(
            "height",
            0.85,
            0.,
            2.,
            "flame height, 1 = screen height; on components 1 is about a fifth of it",
        ),
        param(
            "sides",
            1.,
            0.,
            2.,
            "extra height at the left and right (scene only)",
        ),
        param("turbulence", 1., 0., 3., "how much flames curl"),
        param("wind", 0., -2., 2., "sideways lean"),
        param("sparks", 1., 0., 3., "number of sparks"),
        param("smoke", 1., 0., 4., "smoke above the flames (scene only)"),
    ],
};
pub fn find(name: &str) -> Result<&'static Effect> {
    EFFECTS.iter().find(|e| e.name == name).with_context(|| {
        let names: Vec<_> = EFFECTS.iter().map(|e| e.name).collect();
        format!("unknown effect {name:?}; available: {}", names.join(", "))
    })
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Behind every component, or right behind the ones it is applied to.
    #[default]
    Back,
    /// Over every component, or right over the ones it is applied to.
    Front,
}
/// One component id or a list of them.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Targets {
    One(String),
    Many(Vec<String>),
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    #[serde(rename = "type")]
    pub kind: String,
    /// Components the effect is attached to, by `id`, or "all". Without it
    /// the effect fills the scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apply_to: Option<Targets>,
    /// Layers that rain, snow and smoke leave alone, by `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Targets>,
    /// Defaults to right above the components: the front for images and text,
    /// the back for everything else and for the whole scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<Place>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// WGSL file replacing the built-in shader, relative to the preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    /// Part of the sound it follows: bass, mid, treble, full or range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_source: Option<Band>,
    /// State of `shader` this many times smaller than the screen, 1 to 8: cheaper, for soft content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coarse: Option<u32>,
    /// The only part of the screen an effect on the scene works on: left, top, right and
    /// bottom, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<[f32; 4]>,
    /// Limits of `range`, in Hz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_low: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_high: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_channel: Option<Channel>,
    #[serde(flatten)]
    pub params: BTreeMap<String, Value>,
}
#[derive(Clone)]
pub struct Config {
    effect: &'static Effect,
    place: Place,
    /// The components it is attached to; empty for the whole scene.
    targets: Vec<Component>,
    /// For weather: the components it leaves alone. `targets` are the others.
    excluded: Vec<Component>,
    color: [f32; 3],
    shader: Option<String>,
    coarse: Option<u32>,
    area: Option<[f32; 4]>,
    /// The bands it follows; None is the bass with the preset's own beat.
    range: Option<[f32; 2]>,
    channel: Channel,
    params: Vec<(&'static Param, Expr)>,
}
impl Source {
    pub fn compile(mut self, names: &[String], components: &[Named]) -> Result<Config> {
        let effect = find(&self.kind)?;
        let mut targets = std::collections::BTreeSet::new();
        ensure!(
            !effect.atmosphere() || self.apply_to.is_none(),
            "effect {} covers the whole scene: use exclude to leave components out, not apply_to",
            effect.name
        );
        ensure!(
            effect.atmosphere() || self.exclude.is_none(),
            "effect {}: exclude is only for rain, snow and smoke",
            effect.name
        );
        ensure!(
            effect.scope != Scope::Layers || self.apply_to.is_some(),
            "effect {} needs a component: name it in apply_to",
            effect.name
        );
        let wanted = match self.apply_to.or(self.exclude) {
            None => vec![],
            Some(Targets::One(id)) => vec![id],
            Some(Targets::Many(ids)) => {
                ensure!(
                    !ids.is_empty() || effect.atmosphere(),
                    "effect {}: empty apply_to",
                    effect.name
                );
                ids
            }
        };
        for id in &wanted {
            if id == "all" && !components.is_empty() {
                targets.extend(components.iter().map(|(c, _)| *c));
                continue;
            }
            let found = components.iter().find(|(_, v)| v.as_ref() == Some(id));
            let (component, _) = found.with_context(|| {
                let known: Vec<_> = components
                    .iter()
                    .filter_map(|(_, v)| v.as_deref())
                    .collect();
                format!(
                    "effect {}: no component has id {id:?}; available: {}",
                    effect.name,
                    if known.is_empty() {
                        "none".into()
                    } else {
                        known.join(", ")
                    }
                )
            })?;
            targets.insert(*component);
        }
        let mut excluded = std::collections::BTreeSet::new();
        if effect.atmosphere() {
            excluded = targets;
            let all = components.iter().map(|(c, _)| *c);
            targets = all.filter(|c| !excluded.contains(c)).collect();
        }
        let mut params = Vec::new();
        for p in effect.all_params() {
            let value = self
                .params
                .remove(p.name)
                .unwrap_or(Value::Number(p.default));
            if let Value::Number(v) = value {
                ensure!(
                    (p.min..=p.max).contains(&v),
                    "effect {}: {} must be {}..{}",
                    effect.name,
                    p.name,
                    p.min,
                    p.max
                );
            }
            let expr = value
                .compile(names)
                .with_context(|| format!("effect {}: {}", effect.name, p.name))?;
            params.push((p, expr));
        }
        if let Some(name) = self.params.keys().next() {
            let names: Vec<_> = effect.all_params().map(|p| p.name).collect();
            anyhow::bail!(
                "effect {}: unknown parameter {name:?}; available: type, apply_to, exclude, layer, color, shader, coarse, area, audio_source, audio_low, audio_high, audio_channel, {}",
                effect.name,
                names.join(", ")
            );
        }
        if let Some(shader) = &self.shader {
            ensure!(
                !shader.is_empty() && shader.len() <= 1024 && !shader.contains('\0'),
                "effect {}: invalid shader path",
                effect.name
            );
        }
        if let Some(coarse) = self.coarse {
            ensure!(
                self.shader.is_some() && (1..=8).contains(&coarse),
                "effect {}: coarse must be 1..8 and needs a shader of its own",
                effect.name
            );
        }
        if let Some([l, t, r, b]) = self.area {
            ensure!(
                0. <= l && l < r && r <= 1. && 0. <= t && t < b && b <= 1.,
                "effect {}: area must be [left, top, right, bottom], each from 0 to 1",
                effect.name
            );
            ensure!(
                targets.is_empty() && !effect.atmosphere(),
                "effect {}: area is only for effects on the scene",
                effect.name
            );
        }
        Ok(Config {
            effect,
            area: self.area,
            coarse: self.coarse,
            place: self.layer.unwrap_or_else(|| {
                if targets.is_empty() && !effect.atmosphere() {
                    Place::Back
                } else {
                    Place::Front
                }
            }),
            targets: targets.into_iter().collect(),
            excluded: excluded.into_iter().collect(),
            color: crate::parse_rgb(self.color.as_deref().unwrap_or(effect.color))?,
            shader: self.shader,
            range: self
                .audio_source
                .map(|b| b.range(self.audio_low, self.audio_high))
                .transpose()?,
            channel: self.audio_channel.unwrap_or_default(),
            params,
        })
    }
}
impl Config {
    /// When to draw it: 0 before everything, 2i+1 right before component i of
    /// the order, 2i+2 right after it and LAST at the end.
    /// A replacement shader gets a full-size state, unless it asks for a smaller one.
    fn coarse(&self) -> u32 {
        match (&self.shader, self.effect.name) {
            (Some(_), _) => self.coarse.unwrap_or(1),
            // The light under water is soft; attached, the state is the edge.
            (None, "water") if self.on_scene() => 2,
            _ => self.effect.coarse,
        }
    }
    fn on_scene(&self) -> bool {
        self.effect.atmosphere() || self.targets.is_empty()
    }
    fn slot(&self, order: &[Component]) -> usize {
        let mut on = (0..order.len()).filter(|&i| self.targets.contains(&order[i]));
        match (self.place, self.on_scene()) {
            (Place::Back, true) => 0,
            (Place::Front, true) => LAST,
            (Place::Back, false) => on.next().map_or(0, |i| 2 * i + 1),
            (Place::Front, false) => on.next_back().map_or(0, |i| 2 * i + 2),
        }
    }
    /// What a running effect cannot change.
    pub(crate) fn program(&self) -> (&str, Option<&str>, u32) {
        (self.effect.name, self.shader.as_deref(), self.coarse())
    }
    /// Text of the replacement shader, when there is one.
    pub(crate) fn custom_source(&self, root: &Path) -> Result<Option<String>> {
        let Some(file) = &self.shader else {
            return Ok(None);
        };
        let path = root.join(file);
        let text = std::fs::read_to_string(&path).with_context(|| path.display().to_string())?;
        ensure!(
            text.len() <= 65536 && text.contains("fn effect("),
            "{} must define fn effect(uv: vec2f) -> vec4f",
            path.display()
        );
        Ok(Some(text))
    }
    pub(crate) fn code(&self, source: &str) -> String {
        code(self.effect, source, false)
    }
}
pub(crate) fn compile(
    sources: Vec<Source>,
    names: &[String],
    components: &[Named],
) -> Result<Vec<Config>> {
    ensure!(sources.len() <= MAX, "maximum {MAX} effects");
    let all = sources
        .into_iter()
        .map(|s| s.compile(names, components))
        .collect::<Result<Vec<_>>>()?;
    for (i, c) in all.iter().enumerate() {
        ensure!(
            !c.effect.atmosphere() || all[..i].iter().all(|o| o.effect.name != c.effect.name),
            "only one {} effect is possible: it covers the whole scene",
            c.effect.name
        );
    }
    Ok(all)
}
/// A component and the `id` it was given.
pub(crate) type Named = (Component, Option<String>);
/// Everything an effect can be applied to, in drawing order. Waveforms from
/// MilkDrop are drawn by their own script and have no shape to follow.
pub(crate) fn components(doc: &Document) -> Result<Vec<Named>> {
    let mut all: Vec<Named> = Vec::new();
    all.extend(
        doc.shape
            .iter()
            .enumerate()
            .map(|(i, s)| (Component::Shape(i), s.id.clone())),
    );
    all.extend(
        doc.particles
            .iter()
            .enumerate()
            .map(|(i, s)| (Component::Particles(i), s.id.clone())),
    );
    let waves = doc
        .waveform
        .iter()
        .enumerate()
        .filter(|(_, w)| w.milk.is_none());
    all.extend(waves.map(|(i, s)| (Component::Waveform(i), s.id.clone())));
    all.extend(
        doc.image
            .iter()
            .enumerate()
            .map(|(i, s)| (Component::Image(i), s.id.clone())),
    );
    all.extend(
        doc.text
            .iter()
            .enumerate()
            .map(|(i, s)| (Component::Text(i), s.id.clone())),
    );
    let mut seen = std::collections::BTreeSet::new();
    for id in all.iter().filter_map(|(_, id)| id.as_ref()) {
        ensure!(
            !id.is_empty() && id.len() <= 64 && id != "all",
            "invalid component id {id:?}"
        );
        ensure!(seen.insert(id), "duplicate component id {id:?}");
    }
    Ok(all)
}
/// Distinct groups of components used by attached effects.
pub(crate) fn groups(configs: &[Config]) -> Vec<Vec<Component>> {
    let mut groups: Vec<Vec<Component>> = Vec::new();
    for config in configs {
        for group in [&config.targets, &config.excluded] {
            if !group.is_empty() && !groups.contains(group) {
                groups.push(group.clone());
            }
        }
    }
    groups
}

/// Values every effect receives before its own parameters.
const BUILTINS: [&str; 9] = [
    "time", "dt", "bass", "mid", "treble", "beat", "level", "attached", "index",
];
fn code(effect: &Effect, source: &str, direct: bool) -> String {
    let mut fields = String::from("struct Fx { bounds: vec4f, tint: vec4f");
    for name in BUILTINS
        .into_iter()
        .chain(effect.all_params().map(|p| p.name))
    {
        write!(fields, ", {name}: f32").unwrap();
    }
    let state = if has_state(source) {
        "@fragment fn state_fs(@builtin(position) p: vec4f) -> @location(0) vec4f { return effect_state(p.xy / vec2f(textureDimensions(fx_prev))); }"
    } else {
        ""
    };
    let still = if has_still(effect, source) {
        format!("@fragment fn still_fs(@builtin(position) p: vec4f) -> @location(0) vec4f {{ return effect_still(p.xy * {}. / frame.size); }}", still_coarse(effect))
    } else {
        String::new()
    };
    // Layers that weather leaves alone stay as they are.
    let keep = if effect.atmosphere() {
        "fn keep(uv: vec2f) -> f32 { return 1. - clamp(textureSampleLevel(fx_form, fx_clamp, uv, 0.).a, 0., 1.); }"
    } else {
        "fn keep(uv: vec2f) -> f32 { return 1.; }"
    };
    // Without a look at the picture below it can be blended onto it.
    let (none, all) = if blends(source) {
        (
            "vec4f(0.)",
            // Straight onto the screen, bright light has to fit it here.
            if direct {
                "vec4f(fx_display(max(e.rgb, vec3f(0.))) * part, clamp(e.a, 0., 1.) * part)"
            } else {
                "vec4f(max(e.rgb, vec3f(0.)) * part, clamp(e.a, 0., 1.) * part)"
            },
        )
    } else {
        ("vec4f(below(uv), 1.)", "vec4f(below(uv) * (1. - clamp(e.a, 0., 1.) * part) + max(e.rgb, vec3f(0.)) * part, 1.)")
    };
    let sprites = if has_sprites(effect, source) {
        SPRITES
    } else {
        ""
    };
    format!(
        "{}\n{fields} }}\n{}\n{}\n{SPRITE}\n{source}\n{state}\n{still}\n{keep}\n{sprites}\n{}",
        crate::HEADER,
        include_str!("common.wgsl"),
        include_str!("surface.wgsl"),
        format_args!(
            r#"
@fragment fn effect_fs(@builtin(position) p: vec4f) -> @location(0) vec4f {{
    let uv = p.xy / frame.size;
    // Attached effects only work near their components.
    if any(uv < fx.bounds.xy) || any(uv > fx.bounds.zw) {{ return {none}; }}
    let part = keep(uv) * fx.opacity;
    if part <= 0. {{ return {none}; }}
    let e = effect(uv);
    return {all};
}}"#
        )
    )
}
/// A small picture: its middle, half its height as a direction, half its width, and
/// whatever sprite_light() needs to draw it.
pub(crate) const SPRITE: &str =
    "struct Sprite { at: vec2f, up: vec2f, wide: f32, a: vec4f, b: vec4f }";
const SPRITES: &str = r#"
struct SpriteOut { @builtin(position) pos: vec4f, @location(0) c: vec2f, @location(1) @interpolate(flat) a: vec4f, @location(2) @interpolate(flat) b: vec4f }
@vertex fn sprite_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> SpriteOut {
    let s = sprite(i);
    let c = vec2f(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
    let right = normalize(vec2f(s.up.y, -s.up.x)) * s.wide;
    let uv = unplace(s.at + c.x * right + c.y * s.up);
    return SpriteOut(vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.), c, s.a, s.b);
}
@fragment fn sprite_fs(in: SpriteOut) -> @location(0) vec4f {
    let uv = in.pos.xy / frame.size;
    return sprite_light(in.c, uv, in.a, in.b) * keep(uv) * fx.opacity;
}"#;
fn has_sprites(effect: &Effect, source: &str) -> bool {
    effect.sprites.is_some() && source.contains("fn sprite(")
}
fn blends(source: &str) -> bool {
    !["below(", "fx_below", "nearby("]
        .iter()
        .any(|f| source.contains(f))
}
fn has_state(source: &str) -> bool {
    source.contains("fn effect_state(")
}
/// Weather and fire can draw what lies still once and keep it. For the others that
/// texture is the grain of the solids.
fn has_still(effect: &Effect, source: &str) -> bool {
    (effect.atmosphere() || ["fire", "metal"].contains(&effect.name))
        && source.contains("fn effect_still(")
}
/// How much smaller than the screen that is.
fn still_coarse(effect: &Effect) -> u32 {
    match effect.name {
        "fire" => 8,
        "rain" => 2,
        _ => 1,
    }
}
/// Parameters that only change what moves, so what lies still can stay.
const MOVING: [&str; 15] = [
    "intensity",
    "opacity",
    "speed",
    "audio",
    "smoothing",
    "flakes",
    "crystals",
    "wind",
    "sparkle",
    "drops",
    "fog",
    "lights",
    "splash_size",
    "splash_drops",
    "splash_light",
];
/// Frames between two drawings of what lies still, while the layers keep moving.
const STILL_PAUSE: u32 = 4;

/// How often each level of the glow is halved, and how many there would be on a larger
/// screen. Every level takes two passes, too much for the small chips behind small screens,
/// so there they are further apart.
fn glow_levels(size: [u32; 2]) -> (Vec<usize>, usize) {
    let levels = (size[1] as f32 / 16.).log2().round().clamp(1., 8.) as usize;
    if size[1] > 800 || levels < 4 {
        return ((1..=levels).collect(), levels);
    }
    let few = [2, 4, 5].into_iter().filter(|l| *l <= levels);
    (few.collect(), levels)
}
fn texture(d: &Device, label: &str, size: [u32; 2]) -> TextureView {
    target(d, label, size).create_view(&Default::default())
}
fn target(d: &Device, label: &str, size: [u32; 2]) -> Texture {
    target_in(d, label, size, HDR)
}
fn target_in(d: &Device, label: &str, size: [u32; 2], format: TextureFormat) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC
            | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
fn pipeline(
    d: &Device,
    module: &ShaderModule,
    layout: Option<&PipelineLayout>,
    entry: &str,
    format: TextureFormat,
    blend: Option<BlendState>,
) -> RenderPipeline {
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(entry),
        layout,
        vertex: VertexState {
            module,
            entry_point: "vs",
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module,
            entry_point: entry,
            targets: &[Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: crate::shader_cache::of(d).as_deref(),
    })
}
/// Colours are already multiplied; the canvas stays opaque.
const OVER: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
};
fn sprite_pipeline(
    d: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    format: TextureFormat,
) -> RenderPipeline {
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Effect sprites"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: "sprite_vs",
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module,
            entry_point: "sprite_fs",
            targets: &[Some(ColorTargetState {
                format,
                blend: Some(OVER),
                write_mask: ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: crate::shader_cache::of(d).as_deref(),
    })
}
fn uniform(d: &Device, floats: usize) -> Buffer {
    d.create_buffer(&BufferDescriptor {
        label: Some("Effect parameters"),
        size: (floats * 4) as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
fn full_screen(
    enc: &mut CommandEncoder,
    target: &TextureView,
    load: LoadOp<Color>,
    pipeline: &RenderPipeline,
    group: &BindGroup,
) {
    draw_area(enc, target, load, pipeline, group, None);
}
/// Left, top, width and height in pixels.
type Area = [u32; 4];
/// The pixels of a UV rectangle; None when it is most of the screen.
fn area([l, t, r, b]: [f32; 4], size: [u32; 2]) -> Option<Area> {
    let [w, h] = size;
    let low = |v: f32, n: u32| ((v * n as f32).floor().max(0.) as u32).min(n);
    let high = |v: f32, n: u32| ((v * n as f32).ceil().max(0.) as u32).min(n);
    let (x, y) = (low(l, w), low(t, h));
    let (width, height) = (high(r, w).saturating_sub(x), high(b, h).saturating_sub(y));
    let part = (width as u64 * height as u64) as f32 / (w as u64 * h as u64).max(1) as f32;
    (part < 0.8).then_some([x, y, width, height])
}
fn draw_area(
    enc: &mut CommandEncoder,
    target: &TextureView,
    load: LoadOp<Color>,
    pipeline: &RenderPipeline,
    group: &BindGroup,
    area: Option<Area>,
) {
    let mut color = attachment(target);
    color.ops.load = load;
    let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(color)],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    if let Some([x, y, w, h]) = area {
        if w == 0 || h == 0 {
            return;
        }
        pass.set_scissor_rect(x, y, w, h);
    }
    pass.draw(0..3, 0..1);
}

struct Instance {
    config: Config,
    /// Mask group, for attached effects.
    group: Option<usize>,
    /// What it needs of that mask: 0 nothing, 1 full size, 2 half.
    need: u32,
    /// Its state is only the edge of the components, at this bevel.
    edge: bool,
    bevel: f32,
    drawn_bevel: f32,
    /// Mask group of the layers weather leaves alone.
    hole: Option<usize>,
    uniform: Buffer,
    floats: usize,
    clock: f32,
    /// Bass, mid, treble, beat, then the part it follows.
    levels: [f32; 5],
    average: f32,
    above: f32,
    draw: RenderPipeline,
    /// It is drawn onto the picture below instead of from it.
    blends: bool,
    /// Small pictures drawn after that, and how many.
    sprites: Option<RenderPipeline>,
    count: u32,
    state: Option<RenderPipeline>,
    history: Option<[TextureView; 2]>,
    read: usize,
    clear: bool,
    /// What `paint` needs: its inputs and the part of the screen.
    ready: Option<(BindGroup, Option<Area>)>,
    /// Its state stays empty.
    quiet: bool,
    /// Nothing in it looks at the layers now.
    loose: bool,
    /// Only its sprites can be seen now.
    bare: bool,
    /// What lies still, what it was drawn from, and frames until it may be drawn again.
    still: Option<RenderPipeline>,
    lying: Option<TextureView>,
    look: Vec<f32>,
    stale: bool,
    pause: u32,
}
impl Instance {
    fn paint<'a>(&'a self, pass: &mut RenderPass<'a>, size: [u32; 2]) {
        let Some((inputs, part)) = &self.ready else {
            return;
        };
        let [x, y, w, h] = part.unwrap_or([0, 0, size[0], size[1]]);
        pass.set_bind_group(0, inputs, &[]);
        pass.set_scissor_rect(x, y, w, h);
        if !self.bare {
            pass.set_pipeline(&self.draw);
            pass.draw(0..3, 0..1);
        }
        if let Some(sprites) = self.sprites.as_ref().filter(|_| self.count > 0) {
            pass.set_pipeline(sprites);
            pass.draw(0..4, 0..self.count);
        }
        pass.set_scissor_rect(0, 0, size[0], size[1]);
    }
}
struct Frames {
    size: [u32; 2],
    canvas: [TextureView; 2],
    textures: [Texture; 2],
    current: usize,
    bloom: Vec<TextureView>,
    down: Vec<BindGroup>,
    up: Vec<BindGroup>,
    /// The first bloom pass and the final pass, for either canvas.
    ends: [[BindGroup; 2]; 2],
}
pub struct Layer {
    items: Vec<Instance>,
    layout: BindGroupLayout,
    clamp: Sampler,
    repeat: Sampler,
    empty: TextureView,
    noise: TextureView,
    noise_pipeline: RenderPipeline,
    /// Whether the studio and the wood are used.
    photos: [bool; 2],
    studio: TextureView,
    wood: TextureView,
    ready: bool,
    // first, down, up, finish
    passes: [RenderPipeline; 4],
    uniform: Buffer,
    encode: bool,
    /// Drawn straight onto the target, without a canvas and glow.
    pub(crate) direct: bool,
    /// How many groups of components there are.
    groups: usize,
    targets: Option<Frames>,
    last: Option<f32>,
}
/// Effects that only add to the picture need no canvas of their own: every pass and every
/// wide pixel costs a small chip a lot.
pub(crate) fn direct(format: TextureFormat, configs: &[Config], root: &Path) -> Result<bool> {
    let mut direct = format.is_srgb();
    for config in configs {
        let custom = config.custom_source(root)?;
        direct &= blends(custom.as_deref().unwrap_or(config.effect.shader));
    }
    Ok(direct)
}
impl Layer {
    pub fn new(d: &Device, format: TextureFormat, configs: &[Config], root: &Path) -> Result<Self> {
        let texture_entry = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let buffer_entry = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let sampler_entry = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        };
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Effect inputs"),
            entries: &[
                buffer_entry(0),
                buffer_entry(1),
                sampler_entry(2),
                sampler_entry(3),
                texture_entry(4),
                texture_entry(5),
                texture_entry(6),
                texture_entry(7),
                texture_entry(8),
                texture_entry(9),
                texture_entry(10),
                BindGroupLayoutEntry {
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    ..texture_entry(11)
                },
            ],
        });
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Effects"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let module = |label: &str, source: String| {
            d.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(source.into()),
            })
        };
        let groups = groups(configs);
        let direct = direct(format, configs, root)?;
        let canvas = if direct { format } else { HDR };
        let mut items = Vec::new();
        let mut photos = [false; 2];
        for config in configs {
            let custom = config.custom_source(root)?;
            let source = custom.as_deref().unwrap_or(config.effect.shader);
            photos[0] |= source.contains("studio(");
            photos[1] |= source.contains("fx_wood");
            let shader = module(config.effect.name, code(config.effect, source, direct));
            let make = |entry| pipeline(d, &shader, Some(&pipeline_layout), entry, HDR, None);
            let blends = blends(source);
            let blend = blends.then_some(OVER);
            // bounds, tint, then scalars, padded to whole vectors.
            let floats = (8 + BUILTINS.len() + config.params.len()).next_multiple_of(4);
            items.push(Instance {
                config: config.clone(),
                group: groups.iter().position(|g| *g == config.targets),
                need: match custom.as_deref() {
                    Some(s)
                        if !["media(", "fx_mask", "surface(", "edge_state(", "solid("]
                            .iter()
                            .any(|f| s.contains(f)) =>
                    {
                        0
                    }
                    Some(_) => 1,
                    // It shows the layer through the drops.
                    None if config.effect.name == "window_rain" => 1,
                    None if MATERIALS.contains(&config.effect.name) => 1,
                    None => 2,
                },
                edge: custom.is_none() && MATERIALS.contains(&config.effect.name),
                bevel: 0.,
                drawn_bevel: f32::NAN,
                hole: groups.iter().position(|g| *g == config.excluded),
                uniform: uniform(d, floats),
                floats,
                // Start with the motion already developed.
                clock: 40.,
                levels: [0.; 5],
                average: 0.,
                above: 0.,
                draw: pipeline(
                    d,
                    &shader,
                    Some(&pipeline_layout),
                    "effect_fs",
                    canvas,
                    blend,
                ),
                blends,
                sprites: has_sprites(config.effect, source)
                    .then(|| sprite_pipeline(d, &shader, &pipeline_layout, canvas)),
                count: 0,
                state: has_state(source).then(|| make("state_fs")),
                history: None,
                read: 0,
                clear: true,
                ready: None,
                quiet: false,
                loose: false,
                bare: false,
                still: has_still(config.effect, source).then(|| make("still_fs")),
                lying: None,
                look: vec![],
                stale: true,
                pause: 0,
            });
        }
        let sampler = |mode| {
            d.create_sampler(&SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: FilterMode::Linear,
                ..Default::default()
            })
        };
        let noise = module(
            "Effect noise",
            format!(
                "const SIDE: f32 = {NOISE_SIDE}.;\n{}",
                include_str!("noise.wgsl")
            ),
        );
        let finish = module(
            "Effect finish",
            format!(
                "{}\n{}",
                include_str!("finish.wgsl"),
                include_str!("../fps.wgsl")
            ),
        );
        let add = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        Ok(Self {
            items,
            clamp: sampler(AddressMode::ClampToEdge),
            repeat: sampler(AddressMode::Repeat),
            empty: texture(d, "Empty effect input", [1, 1]),
            noise: texture(d, "Effect noise", [NOISE_SIDE; 2]),
            photos,
            studio: photos::none(d, 1),
            wood: photos::none(d, 3),
            noise_pipeline: pipeline(d, &noise, None, "fs", HDR, None),
            ready: false,
            passes: [
                pipeline(d, &finish, None, "first", glow_format(d), None),
                pipeline(d, &finish, None, "down", glow_format(d), None),
                pipeline(
                    d,
                    &finish,
                    None,
                    "up",
                    glow_format(d),
                    Some(BlendState {
                        color: add,
                        alpha: add,
                    }),
                ),
                pipeline(d, &finish, None, "finish", format, None),
            ],
            uniform: uniform(d, 4),
            encode: !format.is_srgb(),
            direct,
            groups: groups.len(),
            layout,
            targets: None,
            last: None,
        })
    }
    /// Forget everything that built up, for example when the track changes.
    pub fn reset(&mut self) {
        for item in &mut self.items {
            item.clear = true;
            item.stale = true;
            item.pause = 0;
        }
    }
    /// Whether something fills the scene behind the components.
    pub(crate) fn backdrop(&self) -> bool {
        let mut items = self.items.iter();
        items.any(|i| i.config.place == Place::Back && i.config.on_scene())
    }
    /// Whether an effect is drawn at this point.
    pub(crate) fn draws_at(&self, slot: usize, order: &[Component]) -> bool {
        self.items.iter().any(|i| i.config.slot(order) == slot)
    }
    /// Components made of a material: the effect shows them, so they are not drawn.
    pub(crate) fn clear(&self) -> Vec<Component> {
        let glass = self
            .items
            .iter()
            .filter(|i| MATERIALS.contains(&i.config.effect.name));
        glass.flat_map(|i| i.config.targets.clone()).collect()
    }
    pub(crate) fn groups(&self) -> Vec<Vec<Component>> {
        let configs: Vec<_> = self.items.iter().map(|i| i.config.clone()).collect();
        groups(&configs)
    }
    /// What the effects need of the mask of each group, see `Masks::draw`.
    pub(crate) fn uses(&self) -> Vec<u32> {
        let mut uses = vec![0; self.groups];
        for item in &self.items {
            let need = if item.loose { 0 } else { item.need };
            for (group, need) in [(item.group, need), (item.hole, 2)] {
                if let Some(old) = group.map(|g| &mut uses[g]) {
                    *old = if *old == 0 {
                        need
                    } else {
                        need.min(*old).max((need == 0) as u32 * *old)
                    };
                }
            }
        }
        uses
    }
    /// New values for effects running the same shaders.
    pub(crate) fn update(&mut self, configs: &[Config]) {
        let groups = groups(configs);
        self.groups = groups.len();
        for (item, config) in self.items.iter_mut().zip(configs) {
            item.group = groups.iter().position(|g| *g == config.targets);
            item.hole = groups.iter().position(|g| *g == config.excluded);
            item.config = config.clone();
        }
    }
    /// Continue the motion of the layer this one replaces.
    pub(crate) fn inherit(&mut self, old: &Self) {
        self.last = old.last;
        for (new, old) in self.items.iter_mut().zip(&old.items) {
            if new.config.effect.name == old.config.effect.name {
                new.clock = old.clock;
                new.levels = old.levels;
                new.average = old.average;
            }
        }
    }
    fn allocate(&self, d: &Device, size: [u32; 2]) -> Frames {
        let screen = size;
        let size = if self.direct { [16; 2] } else { size };
        let textures = [0, 1].map(|_| target(d, "Effect canvas", size));
        let canvas = [0, 1].map(|i: usize| textures[i].create_view(&Default::default()));
        // More levels on larger screens keep the glow equally wide: 6 at 1080p.
        let bloom: Vec<_> = glow_levels(size)
            .0
            .into_iter()
            .map(|i| {
                target_in(d, "Effect bloom", size.map(|v| v >> i), glow_format(d))
                    .create_view(&Default::default())
            })
            .collect();
        let group = |pass: usize, source: &TextureView| {
            let mut entries = vec![
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&self.clamp),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(source),
                },
            ];
            if pass == 3 {
                entries.push(BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                });
                entries.push(BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(&bloom[0]),
                });
            }
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("Effect finish"),
                layout: &self.passes[pass].get_bind_group_layout(0),
                entries: &entries,
            })
        };
        Frames {
            down: bloom[..bloom.len() - 1]
                .iter()
                .map(|v| group(1, v))
                .collect(),
            up: bloom[1..].iter().map(|v| group(2, v)).collect(),
            ends: [0, 1].map(|i| [group(0, &canvas[i]), group(3, &canvas[i])]),
            size: screen,
            canvas,
            textures,
            current: 0,
            bloom,
        }
    }
    /// Update parameters and allocate the canvas. Call before drawing the scene.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        inputs: &Inputs,
        bands: &[f32; 64],
        stereo: Option<&Stereo>,
        time: f32,
        hud: [f32; 2],
    ) {
        if self.targets.as_ref().map(|t| t.size) != Some(size) {
            self.targets = Some(self.allocate(d, size));
            for item in &mut self.items {
                let small = size.map(|v| v.div_ceil(item.config.coarse()));
                item.history = item
                    .state
                    .is_some()
                    .then(|| [0, 1].map(|_| texture(d, "Effect state", small)));
                item.clear = true;
                item.lying = item.still.is_some().then(|| {
                    texture(
                        d,
                        "Effect at rest",
                        size.map(|v| v.div_ceil(still_coarse(item.config.effect))),
                    )
                });
                item.stale = true;
                item.pause = 0;
            }
        }
        self.targets.as_mut().unwrap().current = 0;
        let dt = self
            .last
            .replace(time)
            .map_or(0., |last| time - last)
            .clamp(0., 0.1);
        for (index, item) in self.items.iter_mut().enumerate() {
            let values: Vec<f32> = item
                .config
                .params
                .iter()
                .map(|(p, e)| {
                    let v = e.eval(inputs);
                    if v.is_finite() { v } else { p.default }.clamp(p.min, p.max)
                })
                .collect();
            let value = |name: &str| {
                item.config
                    .params
                    .iter()
                    .position(|(p, _)| p.name == name)
                    .map_or(1., |i| values[i])
            };
            item.clock += dt * value("speed");
            item.bevel = value("bevel");
            // Rain without lamps has nothing to keep.
            let quiet = item.config.effect.name == "rain"
                && item.config.shader.is_none()
                && value("lights") <= 0.;
            item.clear |= quiet != item.quiet;
            item.quiet = quiet;
            let built_in = item.config.shader.is_none();
            item.loose = built_in
                && match item.config.effect.name {
                    "rain" => value("splash") <= 0.,
                    "snow" => value("depth") <= 0. && value("frost") <= 0.,
                    _ => false,
                };
            item.bare = item.loose
                && match item.config.effect.name {
                    "rain" => value("fog") <= 0. && value("lights") <= 0.,
                    _ => value("ground") <= 0.,
                };
            if let (Some(count), Some(_)) = (item.config.effect.sprites, &item.sprites) {
                let shown = value("opacity") > 0. && value("intensity") > 0.;
                let screen = size.map(|v| v.max(1) as f32);
                item.count = if shown { count(&value, screen) } else { 0 };
            }
            let audio = value("audio");
            // Quick attack and slow release keep motion fluid instead of jittery.
            let pace = 8f32.powf(1. - 2. * value("smoothing"));
            let own = item.config.channel.bands(bands, stereo);
            let followed = item.config.range.unwrap_or([0., 16.]);
            let now = [[0., 16.], [16., 40.], [40., 64.], followed].map(|r| listen::level(own, r));
            // A hit in the part it follows, when that is not the usual bass.
            let hit = match item.config.range {
                None => inputs.beat(),
                Some(_) => now[3] > item.average * 1.25 + 0.06 && item.levels[3] < 0.5,
            };
            item.average += (now[3] - item.average) * (1. - (-4. * dt).exp());
            for (k, now) in [0, 1, 2, 4].into_iter().zip(now) {
                let level = &mut item.levels[k];
                let rate = pace * if now > *level { 18. } else { 3.5 };
                *level += (now - *level) * (1. - (-rate * dt).exp());
            }
            item.levels[3] = if hit {
                1.
            } else {
                item.levels[3] * (-5. * dt).exp()
            };
            item.above = 0.03 + item.config.effect.reach * value("height");
            let [r, g, b] = item.config.color;
            if item.still.is_some() {
                let names = item.config.params.iter().map(|(p, _)| p.name);
                let mut look: Vec<f32> = names
                    .zip(&values)
                    .filter(|(name, _)| !MOVING.contains(name))
                    .map(|(_, v)| *v)
                    .collect();
                look.extend([r, g, b, f32::from(item.config.on_scene())]);
                item.stale |= look != item.look;
                item.look = look;
            }
            let mut data = vec![0., 0., 1., 1., r, g, b, 1., item.clock, dt];
            data.extend(item.levels.map(|v| v * audio));
            data.push(f32::from(!item.config.on_scene()));
            data.push(index as f32);
            data.extend(values);
            data.resize(item.floats, 0.);
            q.write_buffer(&item.uniform, 0, bytemuck::cast_slice(&data));
        }
        let (kept, levels) = glow_levels(size);
        let glow = 0.16 * levels as f32 / kept.len() as f32;
        let data = [glow, f32::from(self.encode), hud[0], hud[1]];
        q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
    }
    /// Where the scene and the components are drawn, unless that is the target itself.
    pub fn canvas(&self) -> Option<&TextureView> {
        let t = self.targets.as_ref().unwrap();
        (!self.direct).then(|| &t.canvas[t.current])
    }
    /// Whether the effects of a slot only blend onto the picture, so that `draw` can leave
    /// them to `paint`.
    pub(crate) fn blends_at(&self, slot: usize, order: &[Component]) -> bool {
        let mut on = self.items.iter().filter(|i| i.config.slot(order) == slot);
        on.all(|i| i.blends)
    }
    pub(crate) fn paint<'a>(&'a self, slot: usize, order: &[Component], pass: &mut RenderPass<'a>) {
        let on = self.items.iter().filter(|i| i.config.slot(order) == slot);
        for item in on {
            item.paint(pass, self.targets.as_ref().map_or([1; 2], |t| t.size));
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        enc: &mut CommandEncoder,
        slot: usize,
        // Blend later, with `paint`.
        later: bool,
        order: &[Component],
        frame: &Buffer,
        masks: Option<&mask::Masks>,
    ) {
        if !self.ready {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(attachment(&self.noise))],
                ..Default::default()
            });
            pass.set_pipeline(&self.noise_pipeline);
            pass.draw(0..3, 0..1);
            if self.photos[0] {
                self.studio = photos::studio(d, q);
            }
            if self.photos[1] {
                self.wood = photos::wood(d, q);
            }
            self.ready = true;
        }
        let targets = self.targets.as_mut().unwrap();
        for item in self
            .items
            .iter_mut()
            .filter(|i| i.config.slot(order) == slot)
        {
            let mut part = None;
            item.ready = None;
            let view = |group: Option<usize>| {
                let mask = masks.and_then(|m| m.get(group?));
                mask.map_or(&self.empty, |(view, ..)| view)
            };
            let (mask, form, skin) = match item.group {
                _ if item.config.effect.atmosphere() => {
                    (view(item.group), view(item.hole), &self.empty)
                }
                None => {
                    part = item.config.area;
                    (&self.empty, &self.empty, &self.empty)
                }
                Some(group) => {
                    let Some((mask, form, [l, t, r, b])) = masks.and_then(|m| m.get(group)) else {
                        continue;
                    };
                    // Wide above, where things rise.
                    let [w, h] = targets.size.map(|v| v as f32);
                    let (mx, my) = (0.12 * h / w, item.above);
                    let bounds = [l - mx, t - my, r + mx, b + 0.05 + item.config.effect.drop];
                    q.write_buffer(&item.uniform, 0, bytemuck::cast_slice(&bounds));
                    part = Some(bounds);
                    match form {
                        Some([form, skin]) => (mask, form, skin),
                        None => (mask, &self.empty, &self.empty),
                    }
                }
            };
            let group = |previous: &TextureView, below: &TextureView, skin: &TextureView| {
                let entries = [
                    frame.as_entire_binding(),
                    item.uniform.as_entire_binding(),
                    BindingResource::Sampler(&self.clamp),
                    BindingResource::Sampler(&self.repeat),
                    BindingResource::TextureView(below),
                    BindingResource::TextureView(mask),
                    BindingResource::TextureView(previous),
                    BindingResource::TextureView(&self.noise),
                    BindingResource::TextureView(form),
                    BindingResource::TextureView(skin),
                    BindingResource::TextureView(&self.studio),
                    BindingResource::TextureView(&self.wood),
                ];
                let entries: Vec<_> = entries
                    .into_iter()
                    .enumerate()
                    .map(|(i, resource)| BindGroupEntry {
                        binding: i as u32,
                        resource,
                    })
                    .collect();
                d.create_bind_group(&BindGroupDescriptor {
                    label: Some(item.config.effect.name),
                    layout: &self.layout,
                    entries: &entries,
                })
            };
            let below = &targets.canvas[targets.current];
            let black = LoadOp::Clear(Color::BLACK);
            // Solids bring their own grain in its place.
            let material = MATERIALS.contains(&item.config.effect.name);
            let solids = item
                .group
                .is_some_and(|g| masks.is_some_and(|m| m.get(g).is_some_and(|m| m.1.is_some())));
            let lying = item.lying.as_ref().filter(|_| !(material && solids));
            let skin = lying.unwrap_or(skin);
            // What lies still on a material follows from its edges; for the others it is
            // where their state starts.
            for resting in [!material, material] {
                if !resting {
                    if let (Some(state), Some(history)) = (&item.state, &item.history) {
                        if item.clear {
                            let mut color = attachment(&history[item.read]);
                            color.ops.load = LoadOp::Clear(Color::TRANSPARENT);
                            enc.begin_render_pass(&RenderPassDescriptor {
                                color_attachments: &[Some(color)],
                                ..Default::default()
                            });
                            item.clear = false;
                            item.drawn_bevel = f32::NAN;
                        }
                        // An edge that did not move needs no softening again.
                        let same = item.edge
                            && item.drawn_bevel == item.bevel
                            && item
                                .group
                                .is_some_and(|g| masks.is_some_and(|m| m.still(g)));
                        if !same && !item.quiet {
                            item.drawn_bevel = item.bevel;
                            let inputs = group(&history[item.read], below, skin);
                            item.read = 1 - item.read;
                            let small = targets.size.map(|v| v.div_ceil(item.config.coarse()));
                            let part = part.and_then(|p| area(p, small));
                            draw_area(enc, &history[item.read], black, state, &inputs, part);
                        }
                    }
                    continue;
                }
                if let (Some(still), Some(lying)) = (&item.still, lying) {
                    let moved = |g| masks.is_some_and(|m| !m.still(g));
                    item.stale |= item.group.is_some_and(moved);
                    item.pause = item.pause.saturating_sub(1);
                    if item.stale && item.pause == 0 {
                        let edges = item.history.as_ref().filter(|_| material);
                        let edges = edges.map_or(&self.empty, |h| &h[item.read]);
                        let inputs = group(edges, below, &self.empty);
                        let coarse = still_coarse(item.config.effect);
                        let small = targets.size.map(|v| v.div_ceil(coarse));
                        let part = part.and_then(|p| area(p, small));
                        draw_area(enc, lying, black, still, &inputs, part);
                        item.stale = false;
                        item.pause = if material { 1 } else { STILL_PAUSE };
                    }
                }
            }
            let previous = item.history.as_ref().map_or(&self.empty, |h| &h[item.read]);
            if item.blends {
                // The picture is being drawn on, so nothing can read it.
                let inputs = group(previous, &self.empty, skin);
                let part = part.and_then(|p| area(p, targets.size));
                if matches!(part, Some([_, _, 0, _] | [_, _, _, 0])) {
                    continue;
                }
                item.ready = Some((inputs, part));
                if !later {
                    let mut color = attachment(below);
                    color.ops.load = LoadOp::Load;
                    let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                        color_attachments: &[Some(color)],
                        ..Default::default()
                    });
                    item.paint(&mut pass, targets.size);
                }
                continue;
            }
            let inputs = group(previous, below, skin);
            let (from, to) = (targets.current, 1 - targets.current);
            let part = part.and_then(|p| area(p, targets.size));
            draw_area(enc, &targets.canvas[to], black, &item.draw, &inputs, part);
            match part {
                None => targets.current = to,
                Some([_, _, 0, _] | [_, _, _, 0]) => {}
                // Only this part changed: put it back instead of redrawing the rest.
                Some([x, y, width, height]) => {
                    let place = |i: usize| ImageCopyTexture {
                        origin: Origin3d { x, y, z: 0 },
                        ..targets.textures[i].as_image_copy()
                    };
                    let size = Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    };
                    enc.copy_texture_to_texture(place(to), place(from), size);
                }
            }
        }
    }
    /// Bloom and map the canvas to the display.
    pub fn finish(&self, enc: &mut CommandEncoder, target: &TextureView) {
        if self.direct {
            return;
        }
        let t = self.targets.as_ref().unwrap();
        let black = LoadOp::Clear(Color::BLACK);
        let [first, finish] = &t.ends[t.current];
        full_screen(enc, &t.bloom[0], black, &self.passes[0], first);
        for (i, group) in t.down.iter().enumerate() {
            full_screen(enc, &t.bloom[i + 1], black, &self.passes[1], group);
        }
        for (i, group) in t.up.iter().enumerate().rev() {
            full_screen(enc, &t.bloom[i], LoadOp::Load, &self.passes[2], group);
        }
        full_screen(enc, target, black, &self.passes[3], finish);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Preset, Renderer, Track};

    const BASE: &str =
        "name = \"t\"\nversion = 1\nfragment = \"fn visualize(uv: vec2f) -> vec3f { return vec3f(0.); }\"\n";
    fn preset(text: &str) -> Result<Preset> {
        Document::from_toml(&format!("{BASE}{text}"))?.compile()
    }
    fn error(text: &str) -> String {
        format!("{:#}", preset(text).err().expect("should fail"))
    }

    #[test]
    fn parameters_are_checked() {
        for effect in EFFECTS {
            let on = match effect.scope {
                Scope::Layers => "apply_to = \"x\"\n[[text]]\nid = \"x\"\nvalue = \"x\"",
                _ => "",
            };
            preset(&format!("[[effect]]\ntype = \"{}\"\n{on}", effect.name)).unwrap();
            let mut seen = std::collections::BTreeSet::new();
            for p in effect.all_params() {
                assert!(
                    (p.min..=p.max).contains(&p.default),
                    "{} {}",
                    effect.name,
                    p.name
                );
                assert!(seen.insert(p.name) && !BUILTINS.contains(&p.name));
            }
        }
        assert!(error("[[effect]]\ntype = \"lava\"").contains("available: fire"));
        assert!(error("[[effect]]\ntype = \"fire\"\nheigth = 1").contains("height"));
        assert!(error("[[effect]]\ntype = \"fire\"\nheight = 50").contains("0..2"));
        assert!(error("[[effect]]\ntype = \"fire\"\ncolor = \"red\"").contains("#RRGGBB"));
        assert!(error(&"[[effect]]\ntype = \"fire\"\n".repeat(MAX + 1)).contains("maximum"));
    }
    #[test]
    fn effects_attach_to_components() {
        use Component::{Image, Text};
        const MEDIA: &str = "[[image]]\nid = \"cover\"\nsource = \"a.png\"\n[[text]]\nid = \"title\"\nvalue = \"x\"\n[[text]]\nvalue = \"y\"\n";
        let fx = |apply: &str| format!("{MEDIA}[[effect]]\ntype = \"fire\"\n{apply}");
        let targets = |apply: &str| preset(&fx(apply)).unwrap().effects[0].targets.clone();
        assert_eq!(targets(""), []);
        assert_eq!(targets("apply_to = \"title\""), [Text(0)]);
        assert_eq!(
            targets("apply_to = [\"title\", \"cover\"]"),
            [Image(0), Text(0)]
        );
        assert_eq!(targets("apply_to = \"all\""), [Image(0), Text(0), Text(1)]);
        let p = preset(&fx("apply_to = \"title\"\n[[effect]]\ntype = \"fire\"\n[[effect]]\ntype = \"fire\"\napply_to = [\"title\"]\nlayer = \"back\"\n")).unwrap();
        assert_eq!(groups(&p.effects), [vec![Text(0)]]);
        assert!(p.effects[0].place == Place::Front && p.effects[1].place == Place::Back);
        assert!(p.effects[2].place == Place::Back);
        let missing = error(&fx("apply_to = \"logo\""));
        assert!(missing.contains("logo") && missing.contains("cover, title"));
        assert!(error(&fx("apply_to = []")).contains("empty"));
        assert!(error(&format!("{MEDIA}{MEDIA}")).contains("duplicate"));
    }
    #[test]
    fn weather_covers_everything_but_the_excluded() {
        use Component::{Image, Text};
        const MEDIA: &str =
            "[[image]]\nid = \"cover\"\nsource = \"a.png\"\n[[text]]\nid = \"title\"\nvalue = \"x\"\n";
        let rain = |more: &str| format!("{MEDIA}[[effect]]\ntype = \"rain\"\n{more}");
        let all = &preset(&rain("")).unwrap().effects[0];
        assert_eq!(
            (&all.targets[..], &all.excluded[..]),
            (&[Image(0), Text(0)][..], &[][..])
        );
        assert!(all.slot(&[Image(0), Text(0)]) == LAST);
        let some = &preset(&rain("exclude = \"title\"")).unwrap().effects[0];
        assert_eq!(
            (&some.targets[..], &some.excluded[..]),
            (&[Image(0)][..], &[Text(0)][..])
        );
        assert!(error(&rain("apply_to = \"title\"")).contains("use exclude"));
        assert!(error(&rain("exclude = \"logo\"")).contains("logo"));
        assert!(error(&rain("[[effect]]\ntype = \"rain\"")).contains("only one rain"));
        assert!(error("[[effect]]\ntype = \"window_rain\"").contains("needs a component"));
        let fire = format!("{MEDIA}[[effect]]\ntype = \"fire\"\nexclude = \"title\"");
        assert!(error(&fire).contains("only for rain"));
    }
    #[test]
    fn every_component_can_have_effects() {
        for (block, component) in [
            ("[[shape]]\ntype = \"circle\"", Component::Shape(0)),
            ("[[waveform]]\ntype = \"spectrum\"", Component::Waveform(0)),
            ("[[particles]]\ncount = 9", Component::Particles(0)),
            ("[[image]]\nsource = \"a.png\"", Component::Image(0)),
            ("[[text]]\nvalue = \"x\"", Component::Text(0)),
        ] {
            let p = preset(&format!(
                "{block}\nid = \"it\"\n[[effect]]\ntype = \"fire\"\napply_to = \"it\""
            ))
            .unwrap();
            assert_eq!(p.effects[0].targets, [component]);
            assert!(p.effects[0].place == Place::Front);
        }
        // Ids are unique across all kinds.
        let twice =
            "[[shape]]\ntype = \"circle\"\nid = \"a\"\n[[particles]]\ncount = 1\nid = \"a\"";
        assert!(error(twice).contains("duplicate"));
    }
    #[test]
    fn documents_round_trip() {
        let doc = Document::from_toml(&format!(
            "{BASE}[[image]]\nid = \"art\"\nsource = \"a.png\"\n[[effect]]\ntype = \"fire\"\nlayer = \"front\"\napply_to = \"art\"\ncolor = \"#2A7BFF\"\nheight = \"0.4+0.2*bass\"\nwind = 0.5\n"
        ))
        .unwrap();
        let text = doc.to_toml().unwrap();
        let back = Document::from_toml(&text).unwrap();
        assert_eq!(back.to_toml().unwrap(), text);
        assert_eq!(back.effect[0].params.len(), 2);
        back.compile().unwrap();
    }

    struct Gpu(Device, Queue);
    impl Gpu {
        fn new() -> Self {
            let adapter =
                pollster::block_on(wgpu::Instance::default().request_adapter(&Default::default()))
                    .unwrap();
            let (d, q) =
                pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
            Self(d, q)
        }
        /// Draw `frames` frames and return the last one as RGBA bytes.
        fn render(
            &self,
            r: &mut Renderer,
            size: [u32; 2],
            frames: std::ops::Range<u32>,
            level: f32,
        ) -> Vec<u8> {
            let extent = Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            };
            let tex = self.0.create_texture(&TextureDescriptor {
                label: None,
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8UnormSrgb,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = tex.create_view(&Default::default());
            for i in frames {
                r.draw(&self.0, &self.1, &view, size, i as f32 / 60., &[level; 64]);
            }
            let stride = (size[0] * 4).next_multiple_of(256);
            let buf = self.0.create_buffer(&BufferDescriptor {
                label: None,
                size: (stride * size[1]) as u64,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut enc = self.0.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                ImageCopyBuffer {
                    buffer: &buf,
                    layout: ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: None,
                    },
                },
                extent,
            );
            self.1.submit([enc.finish()]);
            buf.slice(..).map_async(MapMode::Read, |v| v.unwrap());
            self.0.poll(Maintain::Wait);
            let data = buf.slice(..).get_mapped_range();
            data.chunks(stride as usize)
                .flat_map(|row| &row[..size[0] as usize * 4])
                .copied()
                .collect()
        }
        fn renderer(&self, preset: &Preset) -> Renderer {
            pollster::block_on(Renderer::new(
                &self.0,
                TextureFormat::Rgba8UnormSrgb,
                preset,
            ))
            .unwrap()
        }
    }
    fn mean(pixels: &[u8]) -> f32 {
        let sum: u64 = pixels
            .chunks_exact(4)
            .flat_map(|p| &p[..3])
            .map(|&v| v as u64)
            .sum();
        sum as f32 / (pixels.len() / 4 * 3) as f32
    }

    #[test]
    #[ignore = "requires a GPU"]
    fn every_effect_renders() {
        let gpu = Gpu::new();
        for effect in EFFECTS {
            for layer in ["back", "front"] {
                let on = match effect.scope {
                    Scope::Layers => {
                        "apply_to = \"x\"\n[[shape]]\nid = \"x\"\ntype = \"circle\"\nradius = 0.4"
                    }
                    _ => "",
                };
                let p = preset(&format!(
                    "[[effect]]\ntype = \"{}\"\nlayer = \"{layer}\"\n{on}",
                    effect.name
                ))
                .unwrap();
                let mut r = gpu.renderer(&p);
                for (i, (size, level)) in [([320, 180], 0.), ([180, 320], 0.8), ([7, 5], f32::NAN)]
                    .into_iter()
                    .enumerate()
                {
                    let start = i as u32 * 10;
                    let level = mean(&gpu.render(&mut r, size, start..start + 10, level));
                    // Neither black nor saturated by a NaN or infinity.
                    assert!(
                        (1.0..200.).contains(&level),
                        "{} {layer} {size:?}: {level}",
                        effect.name
                    );
                }
            }
        }
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn front_fire_burns_on_media() {
        let gpu = Gpu::new();
        let dir = std::env::temp_dir().join(format!("belviz-fx-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 40, 40, 255]))
            .save(dir.join("cover.png"))
            .unwrap();
        let shot = |burn: u32| {
            let mut p = preset(&format!(
                "[[image]]\nid = \"art\"\nsource = \"cover.png\"\nposition = [0.5, 0.5]\nsize = 0.3\n[[effect]]\ntype = \"fire\"\napply_to = \"art\"\nsparks = 0\nintensity = {burn}"
            ))
            .unwrap();
            p.root = dir.clone();
            gpu.render(&mut gpu.renderer(&p), [320, 180], 0..5, 0.5)
        };
        let (cold, burning) = (shot(0), shot(1));
        // Columns inside the cover, which spans x 133..187 and y 63..117.
        let at = |px: &[u8], y: usize| px[(y * 320 + 140) * 4..(y * 320 + 180) * 4].to_vec();
        // Flames appear above the cover, and the cover itself stays visible.
        assert!(mean(&at(&burning, 55)) > mean(&at(&cold, 55)) + 5.);
        assert!((mean(&at(&burning, 90)) - mean(&at(&cold, 90))).abs() < 25.);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// The mask seen by an effect must be the component itself.
    #[test]
    #[ignore = "requires a GPU"]
    fn masks_match_what_is_drawn() {
        let gpu = Gpu::new();
        let dir = std::env::temp_dir().join(format!("belviz-fx-mask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("mask.wgsl"),
            "fn effect(uv: vec2f) -> vec4f { return vec4f(vec3f(media(uv)), 1.); }",
        )
        .unwrap();
        for block in [
            "[[shape]]\ntype = \"polygon\"\nsides = 3\nradius = 0.3\nrotation = 0.4",
            "[[waveform]]\ntype = \"spectrum\"\namplitude = 0.5\nthickness = 6",
            "[[waveform]]\ntype = \"circular\"\nthickness = 8",
            "[[waveform]]\ntype = \"linear\"\nthickness = 8",
            // Dim and spread out: light adds up where they overlap, a shape does not.
            "[[particles]]\ncount = 64\nrate = 90\nburst = 0\nspeed = 0.9\nsize = 5\nbrightness = 0.3\ncolor = \"#FFFFFF\"\nend_color = \"#FFFFFF\"",
        ] {
            let shot = |effect: &str| {
                let mut p = preset(&format!("{block}\nid = \"it\"\n{effect}")).unwrap();
                p.root = dir.clone();
                gpu.render(&mut gpu.renderer(&p), [320, 180], 0..20, 0.8)
            };
            let drawn = shot("[[effect]]\ntype = \"fire\"\nintensity = 0\nopacity = 0");
            let mask = shot(
                "[[effect]]\ntype = \"fire\"\nshader = \"mask.wgsl\"\napply_to = \"it\"",
            );
            assert!(mean(&drawn) > 1., "{block}");
            let difference: f32 = drawn
                .iter()
                .zip(&mask)
                .map(|(a, b)| a.abs_diff(*b) as f32)
                .sum::<f32>()
                / drawn.len() as f32;
            assert!(difference < 0.15 * mean(&drawn), "{block}: {difference} of {}", mean(&drawn));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn custom_shader_keeps_state_until_the_track_changes() {
        let gpu = Gpu::new();
        let dir = std::env::temp_dir().join(format!("belviz-fx-state-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("grow.wgsl"),
            "fn effect_state(uv: vec2f) -> vec4f { return prev(uv) + vec4f(.1 * fx.height); }\nfn effect(uv: vec2f) -> vec4f { return vec4f(prev(uv).rgb, 1.); }",
        )
        .unwrap();
        let mut p =
            preset("[[effect]]\ntype = \"fire\"\nheight = 1\nshader = \"grow.wgsl\"").unwrap();
        p.root = dir.clone();
        let mut r = gpu.renderer(&p);
        let first = mean(&gpu.render(&mut r, [16, 16], 0..1, 0.));
        let grown = mean(&gpu.render(&mut r, [16, 16], 1..4, 0.));
        assert!(first > 0. && grown > first * 1.5, "{first} {grown}");
        r.set_track(&Track::default());
        let reset = mean(&gpu.render(&mut r, [16, 16], 4..5, 0.));
        assert!((reset - first).abs() < 1., "{reset} {first}");
        // A shader without the entry point is rejected with its path.
        std::fs::write(dir.join("grow.wgsl"), "fn nothing() {}").unwrap();
        let error = pollster::block_on(Renderer::new(&gpu.0, TextureFormat::Rgba8UnormSrgb, &p))
            .err()
            .unwrap();
        assert!(error.to_string().contains("grow.wgsl"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
