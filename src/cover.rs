//! The colours of an album cover, for presets drawn from it: `fg_cover` and `fg_ink` in a
//! foreground, and `color = "${cover.1}"` in a text.
use image::{imageops, RgbaImage};

/// How many colours are told apart.
pub const INKS: usize = 6;
type Lab = [f32; 3];

/// All colours are linear RGB. The most striking comes first, and none is made up: a grey
/// cover has greys.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// As the cover has them.
    pub own: [[f32; 3]; INKS],
    /// Light enough to be read on black.
    pub ink: [[f32; 3]; INKS],
    /// How much of the cover has the colour; together at most 1.
    pub share: [f32; INKS],
    /// How far down the cover it lies, 0 to 1.
    pub place: [f32; INKS],
    /// Nearly white, with a breath of the first colour.
    pub light: [f32; 3],
}
impl Default for Palette {
    fn default() -> Self {
        Self::of(&RgbaImage::from_fn(6, 6, |_, y| {
            image::Rgba([90 + 30 * y as u8, 90 + 30 * y as u8, 90 + 30 * y as u8, 255])
        }))
    }
}

fn linear(v: u8) -> f32 {
    let v = v as f32 / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
/// Oklab: distances in it are close to those that the eye sees.
fn to_lab([r, g, b]: [f32; 3]) -> Lab {
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}
fn to_rgb([l, a, b]: Lab) -> [f32; 3] {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
        -0.0041960863 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}
/// The colour, as strong as the screen can show it at that lightness.
fn shown([l, a, b]: Lab) -> [f32; 3] {
    let at = |k: f32| to_rgb([l, a * k, b * k]);
    let fits = |c: [f32; 3]| c.iter().all(|v| (-0.0005..=1.0005).contains(v));
    let (mut low, mut high) = (0., 1.);
    if fits(at(1.)) {
        low = 1.;
    } else {
        for _ in 0..12 {
            let k = (low + high) / 2.;
            if fits(at(k)) {
                low = k
            } else {
                high = k
            }
        }
    }
    at(low).map(|v| v.clamp(0., 1.))
}
fn far(a: Lab, b: Lab) -> f32 {
    // Hue and strength matter more than how light it is.
    (0.5 * (a[0] - b[0]).powi(2) + 1.6 * ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))).sqrt()
}
#[derive(Clone, Copy)]
struct Group {
    lab: Lab,
    share: f32,
    place: f32,
}
impl Palette {
    pub fn of(cover: &RgbaImage) -> Self {
        const SIDE: u32 = 48;
        // Single dots of a larger picture: shrinking it further would mix colours that touch.
        let small = imageops::thumbnail(cover, 4 * SIDE, 4 * SIDE);
        let dots: Vec<(Lab, f32)> = (0..SIDE * SIDE)
            .map(|i| {
                let y = i / SIDE;
                let p = small.get_pixel(4 * (i % SIDE) + 2, 4 * y + 2);
                let c = [linear(p[0]), linear(p[1]), linear(p[2])];
                (to_lab(c), (y as f32 + 0.5) / SIDE as f32)
            })
            .collect();
        let groups = Self::groups(&dots);
        // One by one: striking, and unlike those already taken.
        let mut taken: Vec<Group> = vec![];
        while taken.len() < INKS {
            let worth = |g: &Group| {
                let strong = g.lab[1].hypot(g.lab[2]);
                let new = taken.iter().map(|t| far(t.lab, g.lab)).fold(1., f32::min);
                g.share.powf(0.4) * (0.035 + strong) * g.lab[0].clamp(0.15, 0.62) * new.min(0.2)
            };
            let best = groups
                .iter()
                .filter(|g| taken.iter().all(|t| t.lab != g.lab))
                .max_by(|a, b| worth(a).total_cmp(&worth(b)));
            match best {
                Some(g) => taken.push(*g),
                None => break,
            }
        }
        // A plain cover has fewer: the rest are shades of them.
        let found = taken.len();
        for i in found..INKS {
            let mut g = taken[i % found];
            let step = 0.16 * (1 + (i - found) / found) as f32;
            g.lab[0] += if g.lab[0] > 0.6 { -step } else { step };
            g.share = 0.01;
            taken.push(g);
        }
        let main = taken[0].lab;
        let strong = main[1].hypot(main[2]).max(1e-6);
        let breath = (0.35 * strong).min(0.035) / strong;
        Self {
            own: std::array::from_fn(|i| shown(taken[i].lab)),
            ink: std::array::from_fn(|i| {
                // As strong for its lightness as before, or a dark red would turn into pink.
                let [l, a, b] = taken[i].lab;
                let light = l.clamp(0.66, 0.96);
                let k = (light / l.max(0.01)).clamp(1., 2.2);
                shown([light, a * k, b * k])
            }),
            share: std::array::from_fn(|i| taken[i].share),
            place: std::array::from_fn(|i| taken[i].place),
            light: shown([0.955, main[1] * breath, main[2] * breath]),
        }
    }
    /// Dots of like colours.
    fn groups(dots: &[(Lab, f32)]) -> Vec<Group> {
        // Start from places that are both crowded and far from each other.
        let mut bins = std::collections::BTreeMap::<[i32; 3], (Lab, f32)>::new();
        for (lab, _) in dots {
            let key = [lab[0] * 8., lab[1] * 14., lab[2] * 14.].map(|v| v.round() as i32);
            let bin = bins.entry(key).or_insert(([0.; 3], 0.));
            for (sum, v) in bin.0.iter_mut().zip(lab) {
                *sum += v;
            }
            bin.1 += 1.;
        }
        let bins: Vec<(Lab, f32)> = bins.values().map(|(s, n)| (s.map(|v| v / n), *n)).collect();
        let mut middles: Vec<Lab> = vec![];
        for _ in 0..9 {
            let worth = |(lab, n): &(Lab, f32)| {
                let new = middles.iter().map(|m| far(*m, *lab)).fold(0.4, f32::min);
                n.sqrt() * new
            };
            let best = bins
                .iter()
                .max_by(|a, b| worth(a).total_cmp(&worth(b)))
                .unwrap();
            if worth(best) < 0.12 {
                break;
            }
            middles.push(best.0);
        }
        let mut groups = vec![];
        for _ in 0..6 {
            let mut sums = vec![([0f32; 3], 0f32, 0f32); middles.len()];
            for (lab, y) in dots {
                let near = (0..middles.len())
                    .min_by(|a, b| far(middles[*a], *lab).total_cmp(&far(middles[*b], *lab)))
                    .unwrap();
                let sum = &mut sums[near];
                (0..3).for_each(|c| sum.0[c] += lab[c]);
                sum.1 += 1.;
                sum.2 += y;
            }
            groups = sums
                .iter()
                .filter(|s| s.1 > 0.)
                .map(|(lab, n, y)| Group {
                    lab: lab.map(|v| v / n),
                    share: n / dots.len() as f32,
                    place: y / n,
                })
                .collect::<Vec<_>>();
            middles = groups.iter().map(|g| g.lab).collect();
        }
        // Two that look the same are one.
        loop {
            let pair = (0..groups.len())
                .flat_map(|i| (0..i).map(move |j| (j, i)))
                .find(|(j, i)| far(groups[*j].lab, groups[*i].lab) < 0.055);
            let Some((j, i)) = pair else { break };
            let (a, b) = (groups[j], groups.remove(i));
            let share = a.share + b.share;
            let mix = |x: f32, y: f32| (x * a.share + y * b.share) / share;
            groups[j] = Group {
                lab: std::array::from_fn(|c| mix(a.lab[c], b.lab[c])),
                share,
                place: mix(a.place, b.place),
            };
        }
        // A trace is an edge between two others, not a colour of the cover.
        let most = groups.iter().map(|g| g.share).fold(0., f32::max);
        groups.retain(|g| g.share >= 0.012_f32.min(most));
        groups
    }
    pub fn mix(&self, to: &Self, t: f32) -> Self {
        let one = |a: f32, b: f32| a + (b - a) * t;
        let all = |a: &[[f32; 3]; INKS], b: &[[f32; 3]; INKS]| {
            std::array::from_fn(|i| std::array::from_fn(|c| one(a[i][c], b[i][c])))
        };
        Self {
            own: all(&self.own, &to.own),
            ink: all(&self.ink, &to.ink),
            share: std::array::from_fn(|i| one(self.share[i], to.share[i])),
            place: std::array::from_fn(|i| one(self.place[i], to.place[i])),
            light: std::array::from_fn(|c| one(self.light[c], to.light[c])),
        }
    }
}

/// The colour of a text: its own, or one of the cover's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Own([f32; 3]),
    Cover(usize),
    Light,
}
impl Ink {
    /// `#RRGGBB`, `${cover.1}` to `${cover.6}`, or `${cover.light}`.
    pub fn parse(color: &str) -> anyhow::Result<Self> {
        let Some(name) = color
            .strip_prefix("${cover.")
            .and_then(|c| c.strip_suffix('}'))
        else {
            return Ok(Self::Own(crate::parse_rgb(color)?));
        };
        match name.parse::<usize>() {
            _ if name == "light" => Ok(Self::Light),
            Ok(n) if (1..=INKS).contains(&n) => Ok(Self::Cover(n - 1)),
            _ => anyhow::bail!("expected ${{cover.1}} to ${{cover.{INKS}}} or ${{cover.light}}"),
        }
    }
    pub fn of(self, palette: &Palette) -> [f32; 3] {
        match self {
            Self::Own(c) => c,
            Self::Cover(i) => palette.ink[i],
            Self::Light => palette.light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stripes(colors: &[[u8; 3]]) -> RgbaImage {
        RgbaImage::from_fn(96, 96, |_, y| {
            let [r, g, b] = colors[y as usize * colors.len() / 96];
            image::Rgba([r, g, b, 255])
        })
    }
    #[test]
    fn finds_the_colours_where_they_lie() {
        let p = Palette::of(&stripes(&[[220, 20, 30], [220, 20, 30], [20, 40, 220]]));
        assert!(p.own[0][0] > 0.6 && p.own[0][2] < 0.05, "{p:?}");
        assert!(p.own[1][2] > 0.6 && p.own[1][0] < 0.05, "{p:?}");
        assert!((p.share[0] - 0.667).abs() < 0.03 && (p.share[1] - 0.333).abs() < 0.03);
        assert!(p.place[0] < 0.4 && p.place[1] > 0.8);
    }
    #[test]
    fn a_grey_cover_stays_grey_and_a_dark_one_can_be_read() {
        for picture in [stripes(&[[10; 3], [120; 3], [240; 3]]), stripes(&[[0; 3]])] {
            let p = Palette::of(&picture);
            for [r, g, b] in p.ink.into_iter().chain(p.own).chain([p.light]) {
                assert!((r - g).abs() < 0.01 && (g - b).abs() < 0.01, "{p:?}");
            }
            assert!(p.ink.iter().all(|c| c[1] > 0.2), "{p:?}");
        }
        let navy = Palette::of(&stripes(&[[8, 10, 40]]));
        assert!(navy.ink[0][2] > 2. * navy.ink[0][0], "{navy:?}");
    }
    #[test]
    fn names_of_colours() {
        assert_eq!(Ink::parse("${cover.2}").unwrap(), Ink::Cover(1));
        assert_eq!(Ink::parse("${cover.light}").unwrap(), Ink::Light);
        assert_eq!(Ink::parse("#FFFFFF").unwrap(), Ink::Own([1.; 3]));
        assert!(Ink::parse("${cover.7}").is_err() && Ink::parse("${cover.0}").is_err());
    }
}
