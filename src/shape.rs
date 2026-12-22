use crate::{
    expr::{Expr, Inputs},
    Value,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Circle,
    Polygon,
    Sphere,
    Cube,
    Prism,
    Pyramid,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Color {
    Hex(String),
    Channels([Value; 3]),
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
    pub sides: Option<u32>,
    pub position: Option<[Value; 2]>,
    pub radius: Option<Value>,
    pub rotation: Option<Value>,
    /// Solids only: leaning towards the viewer, in radians.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<Value>,
    /// Solids only: turning around their vertical axis, in radians.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spin: Option<Value>,
    pub color: Option<Color>,
    pub opacity: Option<Value>,
    pub outline_color: Option<Color>,
    pub outline_width: Option<Value>,
    pub outline_opacity: Option<Value>,
}

#[derive(Clone)]
pub struct Shape {
    /// Sides of a polygon, 0 for a circle; -1 sphere, -2 cube, -n prism, -100-n pyramid.
    sides: i32,
    geometry: [Expr; 5],
    angles: [Expr; 2],
    fill: [Expr; 4],
    outline: [Expr; 4],
}

impl Source {
    pub fn compile(self, names: &[String]) -> Result<Shape> {
        let sides = match self.kind {
            Kind::Circle => {
                ensure!(
                    self.sides.is_none(),
                    "sides only applies to polygons, prisms and pyramids"
                );
                0
            }
            Kind::Polygon => {
                let n = self.sides.unwrap_or(6);
                ensure!((3..=128).contains(&n), "expected 3 to 128 polygon sides");
                n as i32
            }
            Kind::Sphere | Kind::Cube => {
                ensure!(
                    self.sides.is_none(),
                    "sides only applies to polygons, prisms and pyramids"
                );
                if matches!(self.kind, Kind::Sphere) {
                    -1
                } else {
                    -2
                }
            }
            Kind::Prism => {
                let n = self.sides.unwrap_or(3);
                ensure!((3..=12).contains(&n), "expected 3 to 12 prism sides");
                -(n as i32)
            }
            Kind::Pyramid => {
                let n = self.sides.unwrap_or(4);
                ensure!((3..=12).contains(&n), "expected 3 to 12 pyramid sides");
                -100 - n as i32
            }
        };
        let param = |v: Option<Value>, default| v.unwrap_or(Value::Number(default)).compile(names);
        let rgba = |color: Option<Color>, opacity: Option<Value>| -> Result<[Expr; 4]> {
            let [r, g, b] = match color {
                Some(Color::Hex(s)) => crate::parse_rgb(&s)?.map(Expr::number),
                Some(Color::Channels([r, g, b])) => {
                    [r.compile(names)?, g.compile(names)?, b.compile(names)?]
                }
                None => [1.; 3].map(Expr::number),
            };
            Ok([r, g, b, param(opacity, 1.)?])
        };
        let [x, y] = self
            .position
            .unwrap_or([Value::Number(0.5), Value::Number(0.5)]);
        Ok(Shape {
            sides,
            geometry: [
                x.compile(names)?,
                y.compile(names)?,
                param(self.radius, 0.2)?,
                param(self.rotation, 0.)?,
                param(self.outline_width, 0.)?,
            ],
            angles: [param(self.tilt, 0.45)?, param(self.spin, 0.6)?],
            fill: rgba(self.color, self.opacity)?,
            outline: rgba(self.outline_color, self.outline_opacity)?,
        })
    }
}
impl Shape {
    /// Drawn in three dimensions.
    pub fn solid(&self) -> bool {
        self.sides < 0
    }
    pub fn update(&self, input: &Inputs, slot: &mut [f32]) {
        for (v, e) in slot.iter_mut().zip(&self.geometry) {
            *v = e.eval(input).clamp(-10000., 10000.);
        }
        slot[5] = self.sides as f32;
        for (v, e) in slot[6..8].iter_mut().zip(&self.angles) {
            // Whole turns removed: shaders lose precision on large angles.
            *v = e.eval(input) % std::f32::consts::TAU;
        }
        for (v, e) in slot[8..]
            .iter_mut()
            .zip(self.fill.iter().chain(&self.outline))
        {
            *v = e.eval(input).clamp(0., 1.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_shapes() {
        for fields in [
            "type='polygon'\nsides=2",
            "type='circle'\nsides=4",
            "type='cube'\nsides=4",
            "type='prism'\nsides=20",
            "type='pyramid'\nsides=2",
            "type='circle'\ncolor='#123'",
            "type='polygon'\nrotation='unknown'",
        ] {
            let source: Source = toml::from_str(fields).unwrap();
            assert!(source.compile(&[]).is_err());
        }
    }
}
