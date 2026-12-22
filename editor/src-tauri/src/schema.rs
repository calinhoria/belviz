//! What the interface can edit: fields, ranges and help for every block.
//! Effects come from the library registry, so new ones appear by themselves.
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize)]
pub struct Field {
    key: &'static str,
    label: &'static str,
    help: &'static str,
    /// Heading it belongs under.
    group: Option<&'static str>,
    /// Only shown when another field has one of these values.
    when: Option<(&'static str, &'static [&'static str])>,
    #[serde(flatten)]
    kind: Kind,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Kind {
    /// A number or a formula.
    Number {
        default: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    /// A plain number: no formulas. Without a default it can be left out.
    Plain {
        default: Option<f32>,
        min: f32,
        max: f32,
        step: f32,
    },
    /// Two numbers or formulas.
    Point { default: [f32; 2] },
    /// Three numbers or formulas.
    Triple {
        default: [f32; 3],
        min: f32,
        max: f32,
        step: f32,
    },
    /// `#RRGGBB`; `channels` also allows three formulas.
    Color {
        default: &'static str,
        channels: bool,
    },
    /// On or off.
    Switch { default: bool },
    /// Colours from some place on: `[{ at, color }]`.
    Stops,
    Text {
        placeholder: &'static str,
        insert: &'static [&'static str],
    },
    Choice {
        default: &'static str,
        options: &'static [&'static str],
    },
    File {
        accept: &'static str,
        special: &'static [&'static str],
    },
}
const fn field(key: &'static str, label: &'static str, help: &'static str, kind: Kind) -> Field {
    Field {
        key,
        label,
        help,
        group: None,
        when: None,
        kind,
    }
}
const fn group(mut f: Field, name: &'static str) -> Field {
    f.group = Some(name);
    f
}
const fn audio(f: Field) -> Field {
    group(f, "Audio")
}
const fn when(mut f: Field, key: &'static str, values: &'static [&'static str]) -> Field {
    f.when = Some((key, values));
    f
}
const BARS: &[&str] = &["spectrum", "ring"];
const SOLIDS: &[&str] = &["sphere", "cube", "prism", "pyramid"];
const ROUND: &[&str] = &["circular", "ring"];
const CHANNEL: Field = audio(field(
    "audio_channel",
    "Channel",
    "",
    Kind::Choice {
        default: "mix",
        options: &["mix", "left", "right"],
    },
));
const LOW: Field = audio(field(
    "audio_low",
    "From",
    "In Hz",
    Kind::Plain {
        default: Some(20.),
        min: 20.,
        max: 19000.,
        step: 10.,
    },
));
const HIGH: Field = audio(field(
    "audio_high",
    "To",
    "In Hz",
    Kind::Plain {
        default: Some(20000.),
        min: 30.,
        max: 20000.,
        step: 10.,
    },
));
const SMOOTHING: Field = audio(num(
    "smoothing",
    "Smoothing",
    0.,
    0.,
    1.,
    0.01,
    "0 follows every hit, 1 moves slowly",
));
const fn num(
    key: &'static str,
    label: &'static str,
    default: f32,
    min: f32,
    max: f32,
    step: f32,
    help: &'static str,
) -> Field {
    field(
        key,
        label,
        help,
        Kind::Number {
            default,
            min,
            max,
            step,
        },
    )
}
const fn color(
    key: &'static str,
    label: &'static str,
    default: &'static str,
    channels: bool,
) -> Field {
    field(key, label, "", Kind::Color { default, channels })
}
const TAU: f32 = std::f32::consts::TAU;
const PLACE: Field = field(
    "position",
    "Position",
    "0, 0 is the top left and 1, 1 the bottom right",
    Kind::Point { default: [0.5; 2] },
);
const ID: Field = field(
    "id",
    "Name",
    "Effects use it to find this component",
    Kind::Text {
        placeholder: "none",
        insert: &[],
    },
);
const OPACITY: Field = num("opacity", "Opacity", 1., 0., 1., 0.01, "");
const ROTATION: Field = num(
    "rotation",
    "Rotation",
    0.,
    -TAU / 2.,
    TAU / 2.,
    0.01,
    "In radians, clockwise",
);
const SCALE: Field = num(
    "scale",
    "Scale",
    1.,
    0.,
    3.,
    0.01,
    "Multiplies the size; try 1+0.05*bass",
);
const MAX_WIDTH: Field = num(
    "max_width",
    "Max width",
    1.,
    0.05,
    1.,
    0.01,
    "Part of the screen width it may fill",
);
const ALIGN: Field = field(
    "align",
    "Align",
    "The edge that stays in place when the text or size changes",
    Kind::Choice {
        default: "center",
        options: &["left", "center", "right"],
    },
);

const IMAGE: &[Field] = &[
    ID,
    field(
        "source",
        "Image",
        "",
        Kind::File {
            accept: "image",
            special: &["${track.cover}"],
        },
    ),
    field(
        "fallback",
        "Fallback",
        "Shown when the song has no cover",
        Kind::File {
            accept: "image",
            special: &[],
        },
    ),
    PLACE,
    num(
        "size",
        "Size",
        0.25,
        0.01,
        1.5,
        0.005,
        "Height as a part of the screen height",
    ),
    field(
        "aspect",
        "Shape",
        "Width divided by height; crops the image. 1 is a square, empty shows all of it",
        Kind::Plain {
            default: None,
            min: 0.1,
            max: 10.,
            step: 0.05,
        },
    ),
    num(
        "corner_radius",
        "Border radius",
        0.,
        0.,
        1.,
        0.01,
        "0 is square, 1 fully round",
    ),
    SCALE,
    ROTATION,
    OPACITY,
    color("color", "Tint", "#FFFFFF", false),
    ALIGN,
    MAX_WIDTH,
];
const TEXT: &[Field] = &[
    ID,
    field("value", "Text", "", Kind::Text {
        placeholder: "",
        insert: &["${track.title}", "${track.artist}", "${track.album}", "${track.genre}", "${track.year}", "${track.number}", "${track.position}", "${track.duration}"],
    }),
    field("fallback", "Fallback", "Shown when the text is empty", Kind::Text { placeholder: "none", insert: &[] }),
    field("font", "Font", "", Kind::File { accept: "font", special: &["sans", "bold"] }),
    PLACE,
    num("size", "Size", 32., 4., 300., 1., "In pixels. The largest it gets."),
    field("min_size", "Smallest size", "Text that is too long shrinks to this, then scrolls. Empty is half the size.", Kind::Plain { default: None, min: 4., max: 300., step: 1. }),
    field("reference_height", "Made for", "Screen height in pixels at which the size is exact. The text then scales with the screen. Empty keeps it fixed.", Kind::Plain { default: None, min: 120., max: 4320., step: 10. }),
    field("lines", "Lines", "Splits long text between words into at most this many lines of similar length.", Kind::Plain { default: Some(1.), min: 1., max: 6., step: 1. }),
    field("line_height", "Line height", "Distance between the lines, when there are several.", Kind::Plain { default: Some(1.), min: 0.3, max: 3., step: 0.05 }),
    field("scroll", "Scroll long text", "Text that does not fit at its smallest size moves through its place. Off makes it smaller instead.", Kind::Switch { default: true }),
    color("color", "Color", "#FFFFFF", false),
    SCALE, ROTATION, OPACITY, ALIGN, MAX_WIDTH,
];
const SHAPE: &[Field] = &[
    ID,
    field(
        "type",
        "Type",
        "",
        Kind::Choice {
            default: "circle",
            options: &["circle", "polygon", "sphere", "cube", "prism", "pyramid"],
        },
    ),
    when(
        field(
            "sides",
            "Sides",
            "",
            Kind::Plain {
                default: Some(6.),
                min: 3.,
                max: 128.,
                step: 1.,
            },
        ),
        "type",
        &["polygon"],
    ),
    when(
        field(
            "sides",
            "Sides",
            "",
            Kind::Plain {
                default: Some(3.),
                min: 3.,
                max: 12.,
                step: 1.,
            },
        ),
        "type",
        &["prism"],
    ),
    when(
        field(
            "sides",
            "Sides",
            "",
            Kind::Plain {
                default: Some(4.),
                min: 3.,
                max: 12.,
                step: 1.,
            },
        ),
        "type",
        &["pyramid"],
    ),
    PLACE,
    num(
        "radius",
        "Radius",
        0.2,
        0.,
        1.,
        0.005,
        "Part of the screen height",
    ),
    ROTATION,
    when(
        num(
            "tilt",
            "Tilt",
            0.45,
            -TAU / 2.,
            TAU / 2.,
            0.01,
            "Leaning towards you, in radians",
        ),
        "type",
        SOLIDS,
    ),
    when(
        num(
            "spin",
            "Spin",
            0.6,
            -TAU / 2.,
            TAU / 2.,
            0.01,
            "Turning around itself, in radians; try time*0.5",
        ),
        "type",
        SOLIDS,
    ),
    color("color", "Fill", "#FFFFFF", true),
    OPACITY,
    color("outline_color", "Outline", "#FFFFFF", true),
    num(
        "outline_width",
        "Outline width",
        0.,
        0.,
        40.,
        0.5,
        "In pixels",
    ),
    num("outline_opacity", "Outline opacity", 1., 0., 1., 0.01, ""),
];
const WAVEFORM: &[Field] = &[
    ID,
    field(
        "type",
        "Type",
        "",
        Kind::Choice {
            default: "linear",
            options: &["linear", "circular", "spectrum", "ring"],
        },
    ),
    PLACE,
    num(
        "amplitude",
        "Amplitude",
        0.15,
        0.,
        1.,
        0.005,
        "Height of the movement",
    ),
    when(
        num(
            "width",
            "Width",
            0.9,
            0.,
            1.,
            0.01,
            "Part of the screen width",
        ),
        "type",
        &["linear", "spectrum"],
    ),
    when(
        num(
            "radius",
            "Radius",
            0.25,
            0.,
            1.,
            0.005,
            "Part of the screen height",
        ),
        "type",
        ROUND,
    ),
    when(
        num(
            "rotation",
            "Rotation",
            0.,
            -TAU / 2.,
            TAU / 2.,
            0.01,
            "In radians",
        ),
        "type",
        ROUND,
    ),
    when(
        field(
            "bars",
            "Bars",
            "",
            Kind::Plain {
                default: Some(64.),
                min: 2.,
                max: 256.,
                step: 1.,
            },
        ),
        "type",
        BARS,
    ),
    when(
        field(
            "direction",
            "Direction",
            "",
            Kind::Choice {
                default: "up",
                options: &["up", "down", "both"],
            },
        ),
        "type",
        BARS,
    ),
    num("thickness", "Thickness", 2., 0.5, 40., 0.5, "In pixels"),
    color("color", "Color", "#FFFFFF", true),
    color("end_color", "End color", "", false),
    OPACITY,
    when(
        num(
            "corner_radius",
            "Border radius",
            1.,
            0.,
            1.,
            0.01,
            "0 is square, 1 fully round",
        ),
        "type",
        BARS,
    ),
    group(
        when(
            field(
                "segments",
                "Segments",
                "Pieces in a full bar; 0 draws whole bars",
                Kind::Plain {
                    default: Some(0.),
                    min: 0.,
                    max: 128.,
                    step: 1.,
                },
            ),
            "type",
            BARS,
        ),
        "Segments and colors",
    ),
    group(
        when(
            num(
                "segment_gap",
                "Gap",
                0.25,
                0.,
                0.95,
                0.01,
                "Part of a segment left empty",
            ),
            "type",
            BARS,
        ),
        "Segments and colors",
    ),
    group(
        when(
            field(
                "vertical_stops",
                "Vertical",
                "Colors from a height on; they win over the horizontal ones",
                Kind::Stops,
            ),
            "type",
            BARS,
        ),
        "Segments and colors",
    ),
    group(
        when(
            field(
                "horizontal_stops",
                "Horizontal",
                "Colors from a bar on",
                Kind::Stops,
            ),
            "type",
            BARS,
        ),
        "Segments and colors",
    ),
    group(
        when(
            field(
                "blend_stops",
                "Blend colors",
                "Off keeps clear groups",
                Kind::Switch { default: false },
            ),
            "type",
            BARS,
        ),
        "Segments and colors",
    ),
    group(
        when(
            field(
                "peaks",
                "Peaks",
                "Marks that stay at the highest level for a moment",
                Kind::Switch { default: false },
            ),
            "type",
            BARS,
        ),
        "Peaks",
    ),
    group(
        when(
            num("peak_hold", "Hold", 0.4, 0., 3., 0.01, "In seconds"),
            "peaks",
            &["true"],
        ),
        "Peaks",
    ),
    group(
        when(
            num("peak_fall", "Fall speed", 0.6, 0., 4., 0.01, ""),
            "peaks",
            &["true"],
        ),
        "Peaks",
    ),
    group(
        when(
            num(
                "peak_size",
                "Size",
                4.,
                0.5,
                30.,
                0.5,
                "In pixels; with segments it is one segment",
            ),
            "peaks",
            &["true"],
        ),
        "Peaks",
    ),
    group(
        when(
            color("peak_color", "Peak color", "", false),
            "peaks",
            &["true"],
        ),
        "Peaks",
    ),
    CHANNEL,
    field(
        "data",
        "Shows",
        "Trace: a steady line. Envelope: strokes as high as the signal. Analyzer: detailed, in dB",
        Kind::Choice {
            default: "plain",
            options: &["plain", "trace", "envelope", "analyzer"],
        },
    ),
    when(
        field(
            "joined",
            "One shape",
            "Fills the spectrum without gaps and joins the peaks into a line",
            Kind::Switch { default: false },
        ),
        "type",
        &["spectrum"],
    ),
    when(LOW, "type", BARS),
    when(HIGH, "type", BARS),
    when(SMOOTHING, "type", BARS),
];
const PARTICLES: &[Field] = &[
    ID,
    field(
        "count",
        "Maximum",
        "Particles alive at once",
        Kind::Plain {
            default: Some(1024.),
            min: 1.,
            max: 65536.,
            step: 1.,
        },
    ),
    PLACE,
    num(
        "rate",
        "Rate",
        100.,
        0.,
        2000.,
        1.,
        "New particles per second",
    ),
    num(
        "burst",
        "Burst",
        128.,
        0.,
        2000.,
        1.,
        "New particles on each beat",
    ),
    num(
        "speed",
        "Speed",
        0.35,
        0.,
        3.,
        0.01,
        "Screen heights per second",
    ),
    num(
        "direction",
        "Direction",
        0.,
        -TAU / 2.,
        TAU / 2.,
        0.01,
        "In radians",
    ),
    num(
        "spread",
        "Spread",
        TAU,
        0.,
        TAU,
        0.01,
        "Angle they leave in, in radians",
    ),
    num(
        "gravity",
        "Gravity",
        0.2,
        -2.,
        2.,
        0.01,
        "Negative values rise",
    ),
    num("turbulence", "Turbulence", 0.1, 0., 3., 0.01, ""),
    num("lifetime", "Lifetime", 1.5, 0.05, 10., 0.05, "In seconds"),
    num("size", "Size", 2., 0.2, 40., 0.1, "In pixels"),
    num("trail", "Trail", 0.06, 0., 0.5, 0.005, ""),
    num("drag", "Air resistance", 0., 0., 8., 0.1, ""),
    num("ball", "Ball shape", 0., 0., 1., 0.05, ""),
    num("twinkle", "Twinkle", 0., 0., 1., 0.05, ""),
    num("hue", "Colour turn", 0., 0., 1., 0.01, ""),
    num("brightness", "Brightness", 1., 0., 4., 0.01, ""),
    color("color", "Start color", "#FFF7C6", false),
    color("end_color", "End color", "#FF5070", false),
];
const FEEDBACK: &[Field] = &[
    num(
        "decay",
        "Decay",
        0.9,
        0.,
        1.,
        0.005,
        "How much of the last picture stays",
    ),
    num("zoom", "Zoom", 0., -2., 2., 0.01, ""),
    num("rotation", "Rotation", 0., -3., 3., 0.01, ""),
    num("warp", "Warp", 0., -1., 1., 0.005, ""),
    num("bass_response", "Bass response", 0., -3., 3., 0.01, ""),
];
const POST: &[Field] = &[
    num(
        "bloom",
        "Bloom",
        0.,
        0.,
        3.,
        0.01,
        "Glow around bright parts",
    ),
    num(
        "bloom_threshold",
        "Bloom from",
        0.65,
        0.,
        2.,
        0.01,
        "Brightness at which the glow starts",
    ),
    num("bloom_radius", "Bloom radius", 8., 0., 32., 0.5, ""),
    num("blur", "Blur", 0., 0., 20., 0.1, ""),
    num(
        "chromatic_aberration",
        "Color fringes",
        0.,
        0.,
        20.,
        0.1,
        "",
    ),
    num("vignette", "Vignette", 0., 0., 2., 0.01, "Darker corners"),
    num("exposure", "Exposure", 0., -4., 4., 0.05, ""),
    num("contrast", "Contrast", 1., 0., 3., 0.01, ""),
    num("saturation", "Saturation", 1., 0., 3., 0.01, ""),
    num("gamma", "Gamma", 1., 0.2, 3., 0.01, ""),
    field(
        "gain",
        "Gain",
        "Red, green and blue",
        Kind::Triple {
            default: [1.; 3],
            min: 0.,
            max: 3.,
            step: 0.01,
        },
    ),
];

pub fn all() -> Value {
    let effects: Vec<_> = belviz::effects::EFFECTS
        .iter()
        .map(|e| {
            let sound = |name: &str| name == "audio" || name == "smoothing";
            let number = |p: &'static belviz::effects::Param| {
                let step = if p.max - p.min > 20. { 1. } else { 0.01 };
                let label = if p.name == "audio" { "strength" } else { p.name };
                field(p.name, label, p.help, Kind::Number { default: p.default, min: p.min, max: p.max, step })
            };
            let mut params: Vec<_> = e.all_params().filter(|p| !sound(p.name)).map(number).collect();
            params.extend([
                audio(field("audio_source", "Follows", "The part of the sound it reacts to", Kind::Choice { default: "bass", options: &["bass", "mid", "treble", "full", "range"] })),
                when(LOW, "audio_source", &["range"]),
                when(HIGH, "audio_source", &["range"]),
                CHANNEL,
            ]);
            params.extend(e.all_params().filter(|p| sound(p.name)).map(number).map(audio));
            json!({ "name": e.name, "help": e.help, "color": e.color, "atmosphere": e.atmosphere(), "layers": e.scope == belviz::effects::Scope::Layers, "params": params })
        })
        .collect();
    json!({
        "lists": { "image": IMAGE, "text": TEXT, "shape": SHAPE, "waveform": WAVEFORM, "particles": PARTICLES },
        "singles": { "feedback": FEEDBACK, "post": POST },
        "effects": effects,
        "variables": ["time", "dt", "bass", "mid", "treble", "vol", "beat", "pi", "frame"],
    })
}

/// A new block of a list, visible as soon as it is added.
pub fn template(list: &str, kind: Option<&str>) -> Option<Value> {
    Some(match (list, kind) {
        ("image", _) => {
            json!({ "source": "${track.cover}", "position": [0.5, 0.5], "size": 0.4, "aspect": 1 })
        }
        ("text", _) => {
            json!({ "value": "${track.title}", "font": "bold", "position": [0.5, 0.8], "size": 64, "reference_height": 1080 })
        }
        ("shape", Some(kind @ ("cube" | "prism" | "pyramid"))) => {
            json!({ "type": kind, "position": [0.5, 0.5], "radius": 0.2, "spin": "time*0.5", "color": "#4F8CFF" })
        }
        ("shape", kind) => {
            json!({ "type": kind.unwrap_or("circle"), "position": [0.5, 0.5], "radius": 0.15, "color": "#4F8CFF" })
        }
        ("waveform", Some("spectrum")) => {
            json!({ "type": "spectrum", "position": [0.5, 0.9], "amplitude": 0.2, "thickness": 8, "smoothing": 0.3 })
        }
        ("waveform", Some("ring")) => {
            json!({ "type": "ring", "position": [0.5, 0.5], "radius": 0.2, "amplitude": 0.15, "thickness": 5, "smoothing": 0.3 })
        }
        ("waveform", kind) => json!({ "type": kind.unwrap_or("linear"), "position": [0.5, 0.5] }),
        ("particles", _) => json!({ "count": 2048, "position": [0.5, 0.5] }),
        ("feedback", _) => json!({ "decay": 0.9, "zoom": 0.1 }),
        ("post", _) => json!({ "bloom": 0.3 }),
        ("foreground", _) => {
            json!({ "shader": "// Drawn over everything. Returns colour multiplied by alpha, and alpha.\nfn foreground(uv: vec2f) -> vec4f {\n    let line = smoothstep(0.003, 0.0, abs(uv.y - 0.9));\n    return vec4f(1.0, 0.6, 0.2, 1.0) * line * 0.5;\n}\n" })
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use belviz::Document;
    /// The schema must offer exactly the fields the library accepts, with
    /// defaults and limits that it accepts too.
    #[test]
    fn every_field_and_limit_is_valid() {
        let schema = all();
        for group in ["lists", "singles"] {
            for (list, fields) in schema[group].as_object().unwrap() {
                for f in fields.as_array().unwrap() {
                    let key = f["key"].as_str().unwrap();
                    let mut values = vec![];
                    match f["kind"].as_str().unwrap() {
                        "number" | "plain" => {
                            for k in ["default", "min", "max"] {
                                if !f[k].is_null() {
                                    values.push(f[k].clone());
                                }
                            }
                            if f["kind"] == "number" {
                                values.push(json!("0.5+0.2*bass"));
                            }
                        }
                        "color" if f["default"] == "" => values.push(json!("#102030")),
                        "point" | "triple" | "color" => values.push(f["default"].clone()),
                        "choice" => values.extend(f["options"].as_array().unwrap().clone()),
                        "file" => values.extend(f["special"].as_array().unwrap().clone()),
                        "switch" => values.push(json!(true)),
                        "stops" => values.push(json!([{ "at": 0.5, "color": "#102030" }])),
                        _ => values.push(json!("sample")),
                    }
                    for mut value in values {
                        if ["sides", "count", "bars", "segments", "lines"].contains(&key) {
                            value = json!(value.as_f64().unwrap() as u32);
                        }
                        let mut block =
                            template(list, (key == "sides").then_some("polygon")).unwrap();
                        block[key] = value.clone();
                        let mut doc = serde_json::to_value(Document::default()).unwrap();
                        doc[list.as_str()] = if group == "lists" {
                            json!([block])
                        } else {
                            block
                        };
                        let doc: Document = serde_json::from_value(doc)
                            .unwrap_or_else(|e| panic!("{list}.{key} = {value}: {e}"));
                        doc.compile()
                            .unwrap_or_else(|e| panic!("{list}.{key} = {value}: {e:#}"));
                    }
                }
            }
        }
    }
}
