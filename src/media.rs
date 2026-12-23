use crate::{
    expr::{Expr, Inputs},
    cover::{Ink, Palette},
    Value,
};
use crate::platform::files as disk;
use anyhow::{anyhow, ensure, Context, Result};
use fontdue::{
    layout::{CoordinateSystem, Layout, TextStyle},
    Font,
};
use image::{ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};
use wgpu::{util::DeviceExt, *};

#[derive(Clone, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: Option<u32>,
    pub number: Option<u32>,
    pub duration: Option<u64>,
    pub cover: Option<Arc<RgbaImage>>,
}
impl Track {
    pub fn from_file(path: &str) -> Self {
        use lofty::{picture::PictureType, prelude::*};
        let mut track = Self {
            title: Path::new(path)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            ..Default::default()
        };
        let Ok(file) = lofty::read_from_path(path) else {
            return track;
        };
        track.duration = Some(file.properties().duration().as_secs());
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            if let Some(s) = tag.title().filter(|s| !s.trim().is_empty()) {
                track.title = s.into_owned();
            }
            track.artist = tag.artist().unwrap_or_default().into_owned();
            track.album = tag.album().unwrap_or_default().into_owned();
            track.genre = tag.genre().unwrap_or_default().into_owned();
            track.year = tag.year();
            track.number = tag.track();
        }
        let pictures = || file.tags().iter().flat_map(|t| t.pictures());
        if let Some(pic) = pictures()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| pictures().next())
        {
            match decode(pic.data()) {
                Ok(img) => track.cover = Some(Arc::new(img)),
                Err(e) => eprintln!("Cover: {e:#}"),
            }
        }
        track
    }
    pub fn set_cover(&mut self, bytes: &[u8]) -> Result<()> {
        self.cover = Some(Arc::new(decode(bytes)?));
        Ok(())
    }
}
pub(crate) fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    decode_reader(ImageReader::new(Cursor::new(bytes)).with_guessed_format()?)
}
pub(crate) fn decode_reader<R: std::io::BufRead + std::io::Seek>(
    mut reader: ImageReader<R>,
) -> Result<RgbaImage> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let img = reader.decode()?;
    Ok(if img.width().max(img.height()) > 2048 {
        img.thumbnail(2048, 2048)
    } else {
        img
    }
    .into_rgba8())
}
fn clock(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}
fn expand(template: &str, t: &Track, pos: u64) -> Result<String> {
    let mut rest = template;
    let mut out = String::new();
    while let Some((head, tail)) = rest.split_once("${") {
        out.push_str(head);
        let (key, next) = tail.split_once('}').context("unclosed text placeholder")?;
        match key {
            "track.title" => out.push_str(&t.title),
            "track.artist" => out.push_str(&t.artist),
            "track.album" => out.push_str(&t.album),
            "track.genre" => out.push_str(&t.genre),
            "track.year" => {
                if let Some(n) = t.year {
                    out.push_str(&n.to_string())
                }
            }
            "track.number" => {
                if let Some(n) = t.number {
                    out.push_str(&n.to_string())
                }
            }
            "track.duration" => {
                if let Some(n) = t.duration {
                    out.push_str(&clock(n))
                }
            }
            "track.position" => out.push_str(&clock(pos)),
            _ => anyhow::bail!("unknown placeholder {key}"),
        }
        rest = next;
    }
    out.push_str(rest);
    Ok(out)
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}
impl Align {
    fn is_center(&self) -> bool {
        matches!(self, Self::Center)
    }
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
    #[serde(default, skip_serializing_if = "Align::is_center")]
    pub align: Align,
    pub value: Option<String>,
    pub source: Option<String>,
    pub font: Option<String>,
    pub fallback: Option<String>,
    pub position: Option<[Value; 2]>,
    pub size: Option<Value>,
    /// Text that is too long shrinks from `size` to this, then scrolls. Same unit as `size`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_size: Option<f32>,
    pub scale: Option<Value>,
    pub rotation: Option<Value>,
    pub opacity: Option<Value>,
    pub color: Option<String>,
    pub max_width: Option<Value>,
    /// Width divided by height of an image, cropped around its centre to fit:
    /// 1 is a square. Without it the whole image is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<f32>,
    /// Rounded corners of an image: 0 is square, 1 fully round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<Value>,
    /// Window height at which `size` (pixels) is exact. Text then scales with
    /// the window height. Only valid for text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_height: Option<f32>,
    /// Long text is split between words into this many lines of similar length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u32>,
    /// Distance between those lines; 1 is what the font asks for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f32>,
    /// Text much longer than its place moves through it; true unless turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll: Option<bool>,
    /// Scroll increment in em units, usually the advance of one monospaced character.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_step: Option<f32>,
    /// Written between the end of a text that scrolls and its start. It then goes round without a
    /// rest, letter by letter, and does not fade at the edges. Needs `scroll_step`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_loop: Option<String>,
}
#[derive(Clone)]
pub struct Item {
    lines: usize,
    line_height: f32,
    scroll: bool,
    scroll_step: Option<f32>,
    scroll_loop: Option<String>,
    min_size: Option<f32>,
    aspect: Option<f32>,
    reference_height: Option<f32>,
    content: Content,
    params: [Expr; 8],
    color: Ink,
    align: Align,
}
#[derive(Clone)]
enum Content {
    Text(String, String, String),
    Image(String, Option<String>),
}
impl Source {
    pub fn compile(self, names: &[String], text: bool) -> Result<Item> {
        if let Some(r) = self.reference_height {
            ensure!(
                text && r.is_finite() && r > 0.,
                "reference_height must be positive and is only valid for text"
            );
        }
        ensure!(
            !text || self.corner_radius.is_none(),
            "corner_radius is only valid for images"
        );
        if let Some(a) = self.aspect {
            ensure!(
                !text && (0.1..=10.).contains(&a),
                "aspect must be 0.1..10 and is only valid for images"
            );
        }
        if let Some(n) = self.line_height {
            ensure!(
                text && (0.3..=3.).contains(&n),
                "line_height must be 0.3..3 and is only valid for text"
            );
        }
        ensure!(
            text || self.scroll.is_none(),
            "scroll is only valid for text"
        );
        if let Some(n) = self.scroll_step {
            ensure!(
                text && n.is_finite() && (0.05..=4.).contains(&n),
                "scroll_step must be 0.05..4 and is only valid for text"
            );
        }
        if let Some(s) = &self.scroll_loop {
            ensure!(
                self.scroll_step.is_some() && s.len() <= 64 && !s.trim().is_empty(),
                "scroll_loop needs scroll_step, and something to write"
            );
        }
        if let Some(n) = self.min_size {
            ensure!(
                text && n.is_finite() && n > 0.,
                "min_size must be positive and is only valid for text"
            );
        }
        if let Some(n) = self.lines {
            ensure!(
                text && (1..=6).contains(&n),
                "lines must be 1..6 and is only valid for text"
            );
        }
        let content = if text {
            ensure!(self.source.is_none(), "text uses value");
            let value = self.value.context("missing text.value")?;
            expand(&value, &Track::default(), 0)?;
            Content::Text(
                value,
                self.font.unwrap_or_else(|| "sans".into()),
                self.fallback.unwrap_or_default(),
            )
        } else {
            ensure!(
                self.font.is_none() && self.value.is_none(),
                "image uses source"
            );
            Content::Image(self.source.context("missing image.source")?, self.fallback)
        };
        let [x, y] = self.position.unwrap_or_else(|| [0.5; 2].map(Value::Number));
        let p = |v: Option<Value>, default| v.unwrap_or(Value::Number(default)).compile(names);
        Ok(Item {
            lines: self.lines.unwrap_or(1) as usize,
            line_height: self.line_height.unwrap_or(1.),
            scroll: text && self.scroll.unwrap_or(true),
            scroll_step: self.scroll_step,
            scroll_loop: self.scroll_loop,
            min_size: self.min_size,
            aspect: self.aspect,
            reference_height: self.reference_height,
            content,
            color: Ink::parse(self.color.as_deref().unwrap_or("#FFFFFF"))?,
            align: self.align,
            params: [
                x.compile(names)?,
                y.compile(names)?,
                p(self.size, if text { 32. } else { 0.25 })?,
                p(self.scale, 1.)?,
                p(self.rotation, 0.)?,
                p(self.opacity, 1.)?,
                p(self.max_width, 1.)?,
                p(self.corner_radius, 0.)?,
            ],
        })
    }
}
impl Item {
    /// The file a running layer would have to load again if it changed.
    pub fn resource(&self) -> (bool, &str, &str) {
        match &self.content {
            Content::Text(_, font, _) => (true, font, ""),
            Content::Image(source, fallback) => {
                (false, source, fallback.as_deref().unwrap_or_default())
            }
        }
    }
}
fn font_path(root: &Path, font: &str) -> Result<PathBuf> {
    let paths: &[&str] = match font {
        "sans" => &[
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "C:/Windows/Fonts/arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/system/fonts/Roboto-Regular.ttf",
        ],
        "bold" => &[
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "C:/Windows/Fonts/arialbd.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/system/fonts/Roboto-Bold.ttf",
        ],
        _ => return Ok(root.join(font)),
    };
    paths
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .context("no default font found, specify a TTF file")
}
/// Split between words so that the longest line is as short as possible.
fn balance(text: &str, lines: usize) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    if lines < 2 || words.len() < 2 {
        return text.into();
    }
    let fill = |limit: usize| {
        let mut out: Vec<String> = vec![];
        for word in &words {
            match out.last_mut() {
                Some(line) if line.chars().count() + 1 + word.chars().count() <= limit => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => out.push((*word).into()),
            }
        }
        out
    };
    let longest = words.iter().map(|w| w.chars().count()).max().unwrap_or(1);
    (longest..=text.chars().count())
        .map(fill)
        .find(|out| out.len() <= lines)
        .map_or_else(|| text.into(), |out| out.join("\n"))
}

/// Text longer than its place gets this much smaller at most, unless it has a `min_size`.
/// If that is still too long it moves through its place at that size.
const SMALLEST: f32 = 0.5;
/// Several lines may get smaller than that, as they look wrong cut off. After it they
/// become one line that scrolls.
const SMALLEST_LINES: f32 = 0.45;
/// Seconds a text stands still each time its start is back in place.
const REST: f32 = 5.;
/// Heights of the text it moves in a second, and the space before it starts again.
const SPEED: f32 = 0.9;
const SPACE: f32 = 1.6;
/// How far a text that scrolls has moved after `t` seconds: 0 to 1, where it is back at its
/// start. `length` is the whole way in heights of the text.
fn scrolled(t: f32, length: f32) -> f32 {
    let way = (length / SPEED).max(0.5);
    let x = ((t.max(0.) % (REST + way) - REST) / way).clamp(0., 1.);
    // It starts and stops softly.
    let soft = (0.4 / way).min(0.5);
    let ease = |x: f32| x * x / (2. * soft);
    let whole = 1. - soft;
    (if x < soft {
        ease(x)
    } else if x > 1. - soft {
        whole - ease(1. - x)
    } else {
        x - soft / 2.
    }) / whole
}

/// Seconds each jump of a character display stays.
const STEP_TIME: f32 = 0.28;
/// The same for a text with a `scroll_loop`, which never rests.
const LOOP_TIME: f32 = 0.22;
/// As `stepped`. The spaces at the end of the text are not in its `width`.
fn looped(t: f32, width: f32, raster: f32, step: f32, text: &str) -> (f32, f32) {
    let pitch = (step * raster).ceil() * (64. / raster);
    let spaces = text.len() - text.trim_end_matches(' ').len();
    let steps = (width / pitch - 0.01).ceil() + spaces as f32;
    let index = (t.max(0.) / LOOP_TIME).floor() % steps;
    (steps * pitch / width, index * pitch / width)
}
/// Return the repeat distance and offset in texture widths. Fontdue rounds each
/// glyph advance up in raster pixels. Snap the gap too, so the next copy of
/// the title stays on the same grid when it enters from the right.
fn stepped(t: f32, width: f32, raster: f32, step: f32) -> (f32, f32) {
    let pitch = (step * raster).ceil() * (64. / raster);
    let steps = ((width + SPACE * 64.) / pitch).ceil();
    let elapsed = (t.max(0.) % (REST + steps * STEP_TIME) - REST).max(0.);
    let index = (elapsed / STEP_TIME).floor();
    (steps * pitch / width, index * pitch / width)
}

/// Letters that the font does not have are written without their accent: Ț as T, ă as a.
fn letters(font: &Font, text: &str) -> String {
    const PLAIN: &[(&str, char)] = &[
        ("ĂÂÁÀÄÃÅĄĀ", 'A'),
        ("ăâáàäãåąā", 'a'),
        ("ÎÍÌÏİĪ", 'I'),
        ("îíìïıī", 'i'),
        ("ȘŞŠŚ", 'S'),
        ("șşšś", 's'),
        ("ȚŢŤ", 'T'),
        ("țţť", 't'),
        ("ÉÈÊËĚĘĖĒ", 'E'),
        ("éèêëěęėē", 'e'),
        ("ÓÒÔÖÕŐØŌ", 'O'),
        ("óòôöõőøō", 'o'),
        ("ÚÙÛÜŮŰŪ", 'U'),
        ("úùûüůűū", 'u'),
        ("ÇČĆ", 'C'),
        ("çčć", 'c'),
        ("ÑŃŇ", 'N'),
        ("ñńň", 'n'),
        ("ŽŹŻ", 'Z'),
        ("žźż", 'z'),
        ("ŁĽ", 'L'),
        ("łľ", 'l'),
    ];
    text.chars()
        .filter_map(|c| {
            if c.is_ascii() || font.lookup_glyph_index(c) != 0 {
                return Some(c);
            }
            match c {
                // An accent written as a character of its own.
                '\u{300}'..='\u{36f}' => None,
                'Ř' => Some('R'),
                'ř' => Some('r'),
                'Ď' => Some('D'),
                'ď' => Some('d'),
                'Ğ' => Some('G'),
                'ğ' => Some('g'),
                'Ý' => Some('Y'),
                'ý' => Some('y'),
                _ => Some(PLAIN.iter().find(|p| p.0.contains(c)).map_or(c, |p| p.1)),
            }
        })
        .collect()
}

fn rasterize(
    font: &Font,
    value: &str,
    pixels: f32,
    lines: usize,
    line_height: f32,
    align: Align,
) -> Option<RgbaImage> {
    let mut layout = Layout::new(CoordinateSystem::PositiveYDown);
    let value: String = value.chars().take(512).collect();
    let text = balance(&letters(font, &value), lines);
    layout.append(&[font], &TextStyle::new(&text, pixels, 0));
    let mut glyphs = layout.glyphs().clone();
    let mut height = layout.height();
    if lines > 1 {
        let rows: Vec<_> = layout.lines().into_iter().flatten().collect();
        let ends = |row: &&fontdue::layout::LinePosition| {
            let row = &layout.glyphs()[row.glyph_start..=row.glyph_end];
            let seen = || row.iter().filter(|g| g.width > 0);
            let left = seen().map(|g| g.x).fold(f32::MAX, f32::min);
            (
                left,
                seen().map(|g| g.x + g.width as f32).fold(left, f32::max),
            )
        };
        let wide = rows
            .iter()
            .map(|r| ends(r).1 - ends(r).0)
            .fold(0., f32::max);
        let closer = height / rows.len().max(1) as f32 * (1. - line_height);
        height -= closer * (rows.len().max(1) - 1) as f32;
        for (i, row) in rows.iter().enumerate() {
            let (left, right) = ends(row);
            let free = wide - (right - left);
            let shift = match align {
                Align::Left => 0.,
                Align::Center => free * 0.5,
                Align::Right => free,
            } - left;
            for g in &mut glyphs[row.glyph_start..=row.glyph_end] {
                g.x += shift;
                g.y -= closer * i as f32;
            }
        }
    }
    let x = glyphs
        .iter()
        .filter(|g| g.width > 0)
        .map(|g| g.x as i32)
        .min()?;
    let w = glyphs.iter().map(|g| g.x as i32 + g.width as i32).max()? - x;
    // The height comes from the font, not from the letters, so the baseline
    // stays in place whatever the text says.
    let h = height.ceil() as i32;
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut img = RgbaImage::new(w.min(16384) as u32, h.min(4096) as u32);
    // Line breaks have no width, yet some fonts draw a box for them.
    for g in glyphs.into_iter().filter(|g| g.width > 0) {
        let (_, alpha) = font.rasterize_config(g.key);
        for (i, a) in alpha.into_iter().enumerate() {
            let px = g.x as i32 - x + (i % g.width) as i32;
            let py = g.y as i32 + (i / g.width) as i32;
            if px < 0 || py < 0 {
                continue;
            }
            if let Some(v) = img.get_pixel_mut_checked(px as u32, py as u32) {
                *v = image::Rgba([255, 255, 255, a.max(v[3])]);
            }
        }
    }
    Some(img)
}

/// The picture at half its size, again and again down to a few pixels.
pub(crate) fn smaller(image: &RgbaImage) -> Vec<RgbaImage> {
    let mut levels: Vec<RgbaImage> = vec![];
    loop {
        let from = levels.last().unwrap_or(image);
        let (w, h) = from.dimensions();
        if w.min(h) < 8 {
            return levels;
        }
        let raw = from.as_raw();
        let mut out = Vec::with_capacity((w / 2 * (h / 2) * 4) as usize);
        for y in 0..h / 2 {
            let row = |dy: u32| &raw[((2 * y + dy) * w * 4) as usize..][..(w * 4) as usize];
            let (top, bottom) = (row(0), row(1));
            for x in 0..(w / 2) as usize {
                let four = [
                    &top[8 * x..],
                    &top[8 * x + 4..],
                    &bottom[8 * x..],
                    &bottom[8 * x + 4..],
                ];
                // Transparent pixels have no say in the colour.
                let alpha: u32 = four.iter().map(|p| p[3] as u32).sum();
                for c in 0..3 {
                    out.push(if alpha == 0 || alpha == 1020 {
                        (four.iter().map(|p| p[c] as u32).sum::<u32>() + 2) / 4
                    } else {
                        (four.iter().map(|p| p[c] as u32 * p[3] as u32).sum::<u32>() + alpha / 2)
                            / alpha
                    } as u8);
                }
                out.push(((alpha + 2) / 4) as u8);
            }
        }
        levels.push(RgbaImage::from_raw(w / 2, h / 2, out).unwrap());
    }
}

/// All of a picture.
const WHOLE: [f32; 4] = [0., 0., 1., 1.];
/// The parts of a picture that are not empty: left, top, right, bottom, 0 to 1. A see-through
/// pixel costs a small chip as much as any other, so a large picture with little in it is
/// drawn in pieces.
fn pieces(image: &RgbaImage) -> Vec<[f32; 4]> {
    const W: usize = 32;
    const H: usize = 18;
    let (w, h) = (image.width() as usize, image.height() as usize);
    if w < 8 * W || h < 8 * H {
        return vec![WHOLE];
    }
    let mut full = [[false; W]; H];
    for (y, row) in image.as_raw().chunks_exact(w * 4).enumerate() {
        let cells = &mut full[y * H / h];
        for (x, pixel) in row.chunks_exact(4).enumerate() {
            if pixel[3] > 1 {
                cells[x * W / w] = true;
            }
        }
    }
    // Smaller versions of the picture spread a little over the edge.
    let near = |x: usize, y: usize| {
        (y.saturating_sub(1)..=(y + 1).min(H - 1))
            .any(|y| (x.saturating_sub(1)..=(x + 1).min(W - 1)).any(|x| full[y][x]))
    };
    // Cells next to each other in a row, then equal rows below each other.
    let mut done: Vec<[usize; 4]> = vec![];
    for y in 0..H {
        let mut x = 0;
        while x < W {
            let from = x;
            while x < W && near(x, y) {
                x += 1;
            }
            if x == from {
                x += 1;
                continue;
            }
            match done
                .iter_mut()
                .find(|p| p[0] == from && p[2] == x && p[3] == y)
            {
                Some(above) => above[3] = y + 1,
                None => done.push([from, y, x, y + 1]),
            }
        }
    }
    let covered: usize = done.iter().map(|[l, t, r, b]| (r - l) * (b - t)).sum();
    if covered * 10 > W * H * 9 {
        return vec![WHOLE];
    }
    let part = |[l, t, r, b]: [usize; 4]| {
        [
            l as f32 / W as f32,
            t as f32 / H as f32,
            r as f32 / W as f32,
            b as f32 / H as f32,
        ]
    };
    done.into_iter().map(part).collect()
}

/// A picture ready to use. Unpacking them is most of the work of loading a preset.
#[derive(Clone)]
struct Picture {
    image: Arc<RgbaImage>,
    smaller: Arc<Vec<RgbaImage>>,
    solid: bool,
    parts: Vec<[f32; 4]>,
}
impl Picture {
    fn load(path: &Path) -> Result<Self> {
        let file = || path.display().to_string();
        let image = decode(&disk::read(path).with_context(file)?).with_context(file)?;
        let solid = image.as_raw().chunks_exact(4).all(|p| p[3] == 255);
        Ok(Self {
            smaller: Arc::new(smaller(&image)),
            parts: if solid { vec![WHOLE] } else { pieces(&image) },
            solid,
            image: Arc::new(image),
        })
    }
}
/// Every file once, several at the same time. One core is left for the picture on screen.
fn load_all<T: Send>(
    files: Vec<PathBuf>,
    load: impl Fn(&Path) -> Result<T> + Sync,
) -> Result<std::collections::HashMap<PathBuf, T>> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![]);
    crate::platform::scope(|s| {
        for _ in 0..cores.saturating_sub(1).clamp(1, 4).min(files.len()) {
            s.spawn(|| {
                while let Some(file) =
                    files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let result = load(file);
                    done.lock().unwrap().push((file.clone(), result));
                }
            });
        }
    });
    let done = done.into_inner().unwrap();
    done.into_iter().map(|(f, r)| Ok((f, r?))).collect()
}
enum Asset {
    Font(Arc<Font>),
    Picture(Picture),
}
/// What a text looks like, kept while its copies (shadow, outline, glow) are made.
type Written = (String, Arc<RgbaImage>, Arc<Vec<RgbaImage>>);

struct Sprite {
    item: Item,
    /// The whole picture, then its `pieces`, and how many there are.
    parts: Buffer,
    count: u32,
    font: Option<Arc<Font>>,
    image: Option<Arc<RgbaImage>>,
    /// `image` at half, quarter... of its size, made while loading.
    smaller: Arc<Vec<RgbaImage>>,
    /// Whether `image` has no transparent pixel.
    solid: bool,
    /// Nothing under it can be seen in the latest frame.
    covers: bool,
    /// Nothing of it can be seen in the latest frame.
    clear: bool,
    /// Counts what was uploaded, and tells frames apart that look different.
    uploads: u64,
    stamp: u64,
    uniform: Buffer,
    group: Option<BindGroup>,
    /// Size of an image in pixels, or of a text written at 64 pixels.
    dimensions: [f32; 2],
    /// Size the letters are drawn at, following the size on screen.
    raster: f32,
    /// When the text was written, as it starts to scroll from there.
    since: Option<f32>,
    /// Its lines were too long, so it is one line now.
    single: bool,
    /// It scrolls, and its `scroll_loop` is written after it.
    looped: bool,
    dirty: bool,
    /// Centre in UV, size in pixels and angle of the latest frame.
    rect: [f32; 5],
}
impl Sprite {
    fn lines(&self) -> usize {
        if self.single {
            1
        } else {
            self.item.lines
        }
    }
    /// The picture, and its smaller versions.
    fn pixels(
        &self,
        t: &Track,
        pos: u64,
        written: &mut Vec<Written>,
    ) -> Option<(Arc<RgbaImage>, Arc<Vec<RgbaImage>>)> {
        let own = || Some((self.image.clone()?, self.smaller.clone()));
        match &self.item.content {
            Content::Image(src, _) if src == "${track.cover}" => {
                let Some(cover) = &t.cover else { return own() };
                // Wide covers carry bars at the sides; with an `aspect` the middle fills it.
                let cover = match self.item.aspect {
                    Some(_) => middle(cover),
                    None => cover.clone(),
                };
                let small = Arc::new(smaller(&cover));
                Some((cover, small))
            }
            Content::Image(..) => own(),
            Content::Text(value, _, fallback) => {
                let mut text = expand(value, t, pos).ok()?;
                if let Some(more) = self.item.scroll_loop.as_ref().filter(|_| self.looped) {
                    text.push_str(more);
                }
                let font = self.font.as_ref()?;
                let key = format!(
                    "{:p} {} {} {} {:?} {text}\n{fallback}",
                    Arc::as_ptr(font),
                    self.raster,
                    self.lines(),
                    self.item.line_height,
                    self.item.align as u8,
                );
                if let Some((_, image, smaller)) = written.iter().find(|w| w.0 == key) {
                    return Some((image.clone(), smaller.clone()));
                }
                let image = rasterize(
                    font,
                    if text.trim().is_empty() {
                        fallback
                    } else {
                        &text
                    },
                    self.raster,
                    self.lines(),
                    self.item.line_height,
                    self.item.align,
                )?;
                let made = (Arc::new(smaller(&image)), Arc::new(image));
                if written.len() >= 8 {
                    written.remove(0);
                }
                written.push((key, made.1.clone(), made.0.clone()));
                Some((made.1, made.0))
            }
        }
    }
    fn upload(
        &mut self,
        d: &Device,
        q: &Queue,
        pipeline: &RenderPipeline,
        sampler: &Sampler,
        t: &Track,
        pos: u64,
        written: &mut Vec<Written>,
    ) {
        self.dirty = false;
        self.group = None;
        self.uploads += 1;
        let Some((pixels, levels)) = self.pixels(t, pos, written) else {
            return;
        };
        let max = d.limits().max_texture_dimension_2d;
        let (w, h) = pixels.dimensions();
        if w == 0 || h == 0 {
            return;
        }
        let unit = if self.font.is_some() {
            64. / self.raster
        } else {
            1.
        };
        self.dimensions = [w as f32 * unit, h as f32 * unit];
        let resized;
        let pixels = if w.max(h) > max {
            let scale = max as f32 / w.max(h) as f32;
            resized = image::imageops::resize(
                &*pixels,
                ((w as f32 * scale) as u32).max(1),
                ((h as f32 * scale) as u32).max(1),
                image::imageops::FilterType::Triangle,
            );
            &resized
        } else {
            &*pixels
        };
        // Read at about the size it is drawn: faster, and it does not shimmer.
        let made;
        let levels = if w.max(h) > max {
            made = smaller(pixels);
            &made
        } else {
            &*levels
        };
        let size = Extent3d {
            width: pixels.width(),
            height: pixels.height(),
            depth_or_array_layers: 1,
        };
        let texture = d.create_texture(&TextureDescriptor {
            label: Some("Media"),
            size,
            mip_level_count: 1 + levels.len() as u32,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        q.write_texture(
            texture.as_image_copy(),
            pixels.as_raw(),
            ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * size.width),
                rows_per_image: None,
            },
            size,
        );
        for (i, level) in levels.iter().enumerate() {
            q.write_texture(
                ImageCopyTexture {
                    mip_level: i as u32 + 1,
                    ..texture.as_image_copy()
                },
                level.as_raw(),
                ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * level.width()),
                    rows_per_image: None,
                },
                Extent3d {
                    width: level.width(),
                    height: level.height(),
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&Default::default());
        self.group = Some(d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&view),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(sampler),
                },
            ],
        }));
    }
}
pub struct Layer {
    pipeline: RenderPipeline,
    sampler: Sampler,
    sprites: Vec<Sprite>,
    track: Track,
    palette: Palette,
    pos: u64,
    format: TextureFormat,
    mask: Option<(Texture, TextureView)>,
    mask_size: [u32; 2],
}
impl Layer {
    pub fn new(d: &Device, format: TextureFormat, root: &Path, items: &[Item]) -> Result<Self> {
        let mut sprites = Vec::new();
        // The file of every item, if it has one.
        let file = |item: &Item| -> Result<Option<PathBuf>> {
            Ok(match &item.content {
                Content::Text(_, name, _) => Some(font_path(root, name)?),
                Content::Image(src, fallback) if src == "${track.cover}" => {
                    fallback.as_ref().map(|f| root.join(f))
                }
                Content::Image(src, _) => Some(root.join(src)),
            })
        };
        let mut files = vec![];
        let mut fonts = std::collections::HashSet::new();
        for item in items {
            if let Some(path) = file(item)? {
                if matches!(item.content, Content::Text(..)) {
                    fonts.insert(path.clone());
                }
                if !files.contains(&path) {
                    files.push(path);
                }
            }
        }
        // The largest first, so that none is left for the end.
        files.sort_by_key(|f| std::cmp::Reverse(disk::size(f)));
        let assets = load_all(files, |path| {
            if !fonts.contains(path) {
                return Picture::load(path).map(Asset::Picture);
            }
            let bytes = disk::read(path).with_context(|| path.display().to_string())?;
            let font = Font::from_bytes(bytes, Default::default()).map_err(|s| anyhow!("{s}"))?;
            Ok(Asset::Font(Arc::new(font)))
        })?;
        for item in items {
            let (font, picture) = match file(item)?.and_then(|f| assets.get(&f)) {
                Some(Asset::Font(font)) => (Some(font.clone()), None),
                Some(Asset::Picture(picture)) => (None, Some(picture.clone())),
                None => (None, None),
            };
            let cover = matches!(&item.content, Content::Image(src, _) if src == "${track.cover}");
            let own = picture.as_ref().filter(|_| !cover);
            let solid = own.is_some_and(|p| p.solid);
            let parts = own.map_or(vec![WHOLE], |p| p.parts.clone());
            let count = parts.len() as u32;
            let parts = [vec![WHOLE], parts].concat();
            let (image, smaller) = picture.map(|p| (p.image, p.smaller)).unzip();
            sprites.push(Sprite {
                item: item.clone(),
                parts: d.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Media pieces"),
                    contents: bytemuck::cast_slice(&parts),
                    usage: BufferUsages::VERTEX,
                }),
                count,
                font,
                smaller: smaller.unwrap_or_default(),
                solid,
                covers: false,
                clear: false,
                uploads: 0,
                stamp: 0,
                image,
                uniform: d.create_buffer(&BufferDescriptor {
                    label: None,
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                group: None,
                dimensions: [0.; 2],
                raster: 64.,
                since: None,
                single: false,
                looped: false,
                dirty: true,
                rect: [0.; 5],
            });
        }
        let shader = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Media"),
            source: ShaderSource::Wgsl(include_str!("media.wgsl").into()),
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Media"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: "vs",
                buffers: &[VertexBufferLayout {
                    array_stride: 16,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0 => Float32x4],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: "fs",
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: None,
            multiview: None,
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self {
            pipeline,
            sampler,
            sprites,
            track: Track::default(),
            palette: Palette::default(),
            pos: 0,
            format,
            mask: None,
            mask_size: [0; 2],
        })
    }
    /// New values for the same files.
    pub fn update(&mut self, items: &[Item]) {
        for (sprite, item) in self.sprites.iter_mut().zip(items) {
            if let (Content::Text(a, _, b), Content::Text(c, _, d)) =
                (&sprite.item.content, &item.content)
            {
                sprite.dirty |= (a, b) != (c, d);
            }
            // The letters are placed again when their lines change.
            sprite.dirty |= sprite.font.is_some()
                && (sprite.item.lines != item.lines
                    || sprite.item.line_height != item.line_height
                    || (item.lines > 1 && sprite.item.align as u8 != item.align as u8));
            if sprite.dirty {
                sprite.single = false;
                sprite.looped = false;
            }
            sprite.item = item.clone();
        }
    }
    pub fn outlines(&self, out: &mut Vec<crate::live::Outline>) {
        use crate::live::{Component, Outline};
        let images = self.sprites.iter().filter(|s| s.font.is_none()).count();
        for (i, s) in self.sprites.iter().enumerate() {
            if s.group.is_none() {
                continue;
            }
            let [x, y, w, h, rotation] = s.rect;
            out.push(Outline {
                component: if i < images {
                    Component::Image(i)
                } else {
                    Component::Text(i - images)
                },
                center: [x, y],
                size: [w, h],
                rotation,
            });
        }
    }
    /// Changes whenever this image or text looks different from the frame before.
    pub fn stamp(&self, text: bool, index: usize) -> u64 {
        let images = self.sprites.iter().filter(|s| s.font.is_none()).count();
        self.sprites[if text { images + index } else { index }].stamp
    }
    /// Whether nothing can be seen under this image.
    pub fn covers(&self, index: usize) -> bool {
        self.sprites[index].covers
    }
    pub fn mask_view(&self) -> Option<&TextureView> {
        self.mask.as_ref().map(|(_, view)| view)
    }
    pub fn set_track(&mut self, track: &Track) {
        self.track = track.clone();
        self.pos = 0;
        for s in &mut self.sprites {
            s.dirty = true;
            s.since = None;
            s.single = false;
            s.looped = false;
        }
    }
    /// Whether a text takes its colour from the cover.
    pub fn wants_cover(&self) -> bool {
        self.sprites.iter().any(|s| !matches!(s.item.color, Ink::Own(_)))
    }
    pub fn set_palette(&mut self, palette: &Palette) {
        self.palette = palette.clone();
    }
    pub fn position(&mut self, seconds: u64) {
        if seconds == self.pos {
            return;
        }
        self.pos = seconds;
        for s in &mut self.sprites {
            if let Content::Text(value, ..) = &s.item.content {
                s.dirty |= value.contains("${track.position}");
            }
        }
    }
    /// Place every component for the next frame.
    pub fn prepare(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        input: &Inputs,
        time: f32,
        hud: f32,
    ) {
        let [w, h] = size.map(|x| x as f32);
        let mut written = vec![];
        for s in &mut self.sprites {
            let [x, y, sz, scale, angle, opacity, max_width, corner] = s
                .item
                .params
                .each_ref()
                .map(|e| e.eval(input).clamp(-10000., 10000.));
            if s.dirty {
                s.upload(
                    d,
                    q,
                    &self.pipeline,
                    &self.sampler,
                    &self.track,
                    self.pos,
                    &mut written,
                );
            }
            if s.group.is_none() {
                continue;
            }
            // The smallest it gets, as a part of its size.
            let least = s.item.min_size.map(|m| (m / sz.max(1e-3)).min(1.));
            if s.item.scroll && s.lines() > 1 {
                let wanted = sz / 64. * s.item.reference_height.map_or(1., |r| h / r) * scale;
                if max_width * w / s.dimensions[0] < wanted * least.unwrap_or(SMALLEST_LINES) {
                    s.single = true;
                    s.upload(
                        d,
                        q,
                        &self.pipeline,
                        &self.sampler,
                        &self.track,
                        self.pos,
                        &mut written,
                    );
                }
            }
            if s.item.scroll_loop.is_some() && s.item.scroll && !s.looped && s.lines() == 1 {
                let wanted = sz / 64. * s.item.reference_height.map_or(1., |r| h / r) * scale;
                if max_width * w / s.dimensions[0] < wanted * least.unwrap_or(SMALLEST) {
                    s.looped = true;
                    s.upload(
                        d,
                        q,
                        &self.pipeline,
                        &self.sampler,
                        &self.track,
                        self.pos,
                        &mut written,
                    );
                }
            }
            let [mut iw, ih] = s.dimensions;
            // The part of the image that is shown.
            let mut crop = [1.; 2];
            if let Some(aspect) = s.item.aspect {
                let ratio = aspect * ih / iw;
                crop = [ratio.min(1.), (1. / ratio).min(1.)];
                iw = ih * aspect;
            }
            let factor = if s.font.is_some() {
                sz / 64. * s.item.reference_height.map_or(1., |r| h / r)
            } else {
                sz * h / ih
            };
            let room = max_width * w;
            let mut k = (factor * scale).min(room / iw).max(0.);
            let scrolls =
                s.item.scroll && s.lines() == 1 && k < factor * scale * least.unwrap_or(SMALLEST);
            let mut shift_uv = 0.;
            let mut corner = corner.clamp(0., 1.);
            let whole_width = iw;
            if scrolls {
                k = factor * scale * least.unwrap_or(SMALLEST);
                crop[0] = (room / (iw * k)).min(1.);
                let began = *s.since.get_or_insert(time);
                // From its start to where it starts again, in widths of the text.
                let elapsed = time - began;
                let (way, offset) = match s.item.scroll_step {
                    Some(step) if s.looped => {
                        // Tells the shader not to fade it.
                        crop[1] = -1.;
                        let more = s.item.scroll_loop.as_deref().unwrap_or_default();
                        looped(elapsed, iw, s.raster, step, more)
                    }
                    Some(step) => stepped(elapsed, iw, s.raster, step),
                    None => {
                        let way = 1. + SPACE * ih / iw;
                        (way, way * scrolled(elapsed, way * iw / ih))
                    }
                };
                shift_uv = offset;
                // Below 0 tells the shader that it scrolls.
                corner = -way;
                iw *= crop[0];
            }
            // Large letters are written large, so their edges stay sharp.
            let room = (8192. / whole_width).min(4096. / ih);
            let mut wanted = 64.;
            while s.font.is_some() && wanted < 512. && wanted < 64. * k && wanted * 2. <= 64. * room
            {
                wanted *= 2.;
            }
            if wanted > s.raster {
                s.raster = wanted;
                s.upload(
                    d,
                    q,
                    &self.pipeline,
                    &self.sampler,
                    &self.track,
                    self.pos,
                    &mut written,
                );
            }
            let shift = match s.item.align {
                Align::Left => 0.5 * iw * k,
                Align::Center => 0.,
                Align::Right => -0.5 * iw * k,
            };
            let (sa, ca) = angle.sin_cos();
            let [r, g, b] = s.item.color.of(&self.palette);
            let data = [
                x + ca * shift / w,
                y + sa * shift / h,
                iw * k,
                ih * k,
                w,
                h,
                angle,
                hud,
                r,
                g,
                b,
                opacity.clamp(0., 1.),
                corner,
                crop[0],
                crop[1],
                shift_uv,
            ];
            s.rect = [data[0], data[1], data[2], data[3], angle];
            let whole =
                |middle: f32, length: f32| middle - length / 2. <= 0. && middle + length / 2. >= 1.;
            s.clear = opacity < 0.002;
            s.covers = s.solid
                && opacity >= 1.
                && corner <= 0.
                && angle == 0.
                && whole(data[0], data[2] / w)
                && whole(data[1], data[3] / h);
            let mut hash = std::hash::DefaultHasher::new();
            (s.uploads, data.map(f32::to_bits)).hash(&mut hash);
            s.stamp = hash.finish();
            q.write_buffer(&s.uniform, 0, bytemuck::cast_slice(&data));
        }
    }
    /// Draw one component, counted in drawing order, with the pipeline bound.
    fn draw_sprite<'a>(&'a self, index: usize, pass: &mut RenderPass<'a>) {
        let sprite = &self.sprites[index];
        if sprite.clear {
            return;
        }
        if let Some(group) = &sprite.group {
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, sprite.parts.slice(..));
            // Turned pieces could show seams between them.
            let turned = sprite.rect[4] != 0.;
            pass.draw(0..6, if turned { 0..1 } else { 1..1 + sprite.count });
        }
    }
    /// Draw one image or text.
    pub fn draw_one<'a>(&'a self, text: bool, index: usize, pass: &mut RenderPass<'a>) {
        let images = self.sprites.iter().filter(|s| s.font.is_none()).count();
        pass.set_pipeline(&self.pipeline);
        self.draw_sprite(if text { images + index } else { index }, pass);
    }
    /// Draw all images and text into the mask for foreground shaders.
    pub fn prepare_mask(&mut self, d: &Device, enc: &mut CommandEncoder, size: [u32; 2]) {
        if self.mask_size != size || self.mask.is_none() {
            let texture = d.create_texture(&TextureDescriptor {
                label: Some("Media mask"),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: self.format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            self.mask = Some((texture, view));
            self.mask_size = size;
        }
        if let Some((_, mask_view)) = &self.mask {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: mask_view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            for index in 0..self.sprites.len() {
                self.draw_sprite(index, &mut pass);
            }
        }
    }
}

/// The square in the middle of a picture.
pub(crate) fn middle(picture: &Arc<RgbaImage>) -> Arc<RgbaImage> {
    let (w, h) = picture.dimensions();
    if w == h {
        return picture.clone();
    }
    let side = w.min(h);
    let part = image::imageops::crop_imm(&**picture, (w - side) / 2, (h - side) / 2, side, side);
    Arc::new(part.to_image())
}

#[test]
fn a_wide_cover_loses_its_sides() {
    let wide = RgbaImage::from_fn(16, 8, |x, _| {
        image::Rgba([if (4..12).contains(&x) { 255 } else { 0 }; 4])
    });
    let square = middle(&Arc::new(wide));
    assert_eq!(square.dimensions(), (8, 8));
    assert!(square.pixels().all(|p| p[0] == 255));
}
#[test]
fn track_templates() {
    let t = Track {
        title: "Șoapte ${track.year}".into(),
        artist: "Ana".into(),
        duration: Some(185),
        ..Track::default()
    };
    assert_eq!(
        expand(
            "${track.artist} • ${track.title} ${track.position}/${track.duration}",
            &t,
            65
        )
        .unwrap(),
        "Ana • Șoapte ${track.year} 1:05/3:05"
    );
    assert_eq!(expand("${track.album}", &t, 0).unwrap(), "");
    assert!(expand("${track.invalid}", &t, 0).is_err());
    assert!(expand("${track.title", &t, 0).is_err());
}
#[test]
fn letters_missing_from_a_font_lose_their_accent() {
    // This font has î but not ă, ș or ț.
    let bytes = include_bytes!("../presets/themes/clock-shelves/Caprasimo-Regular.ttf");
    let font = Font::from_bytes(&bytes[..], Default::default()).unwrap();
    assert_eq!(letters(&font, "Țară și Înălțimi"), "Tara si Înaltimi");
    assert_eq!(letters(&font, "ţi s\u{326}i řeka"), "ti si reka");
}
#[test]
fn line_breaks_draw_nothing() {
    let bytes = include_bytes!("../presets/themes/graffiti-monster/Modak-Regular.ttf");
    let font = Font::from_bytes(&bytes[..], Default::default()).unwrap();
    let one = rasterize(&font, "Ana", 40., 1, 1., Align::Center).unwrap();
    let two = rasterize(&font, "Ana Ana", 40., 2, 1., Align::Center).unwrap();
    assert!(two.width().abs_diff(one.width()) <= 1);
    assert!(two.height() > one.height());
    let tight = rasterize(&font, "Ana Ana", 40., 2, 0.6, Align::Center).unwrap();
    assert!(tight.height() < two.height() && tight.height() > one.height());
}
#[test]
fn empty_parts_of_a_picture_are_left_out() {
    let mut image = RgbaImage::new(640, 360);
    assert!(pieces(&image).is_empty());
    // One cell, and what is next to it.
    image.put_pixel(330, 190, image::Rgba([255; 4]));
    assert_eq!(
        pieces(&image),
        [[15. / 32., 8. / 18., 18. / 32., 11. / 18.]]
    );
    // A band below it is a piece of its own.
    for x in 0..640 {
        image.put_pixel(x, 350, image::Rgba([255; 4]));
    }
    assert_eq!(pieces(&image)[1], [0., 16. / 18., 1., 1.]);
    for pixel in image.pixels_mut() {
        pixel.0[3] = 9;
    }
    assert_eq!(pieces(&image), [WHOLE]);
}
#[test]
fn long_text_goes_round_and_rests() {
    let way = 9. / SPEED;
    for (t, at) in [
        (0., 0.),
        (REST, 0.),
        (REST + way / 2., 0.5),
        (REST + way * 0.9999, 1.),
        (REST + way + 0.1, 0.),
        (2. * REST + way, 0.),
        (2. * REST + way * 1.5, 0.5),
    ] {
        let is = scrolled(t, 9.);
        assert!((is - at).abs() < 1e-3, "{t}: {is}");
    }
}
#[test]
fn stepped_scroll_jumps_whole_cells() {
    let bytes = include_bytes!("../presets/themes/hifi-1980s/BelVizLCD.ttf");
    let font = Font::from_bytes(&bytes[..], Default::default()).unwrap();
    for raster in [64., 128., 256.] {
        let width = |text| {
            let img = rasterize(&font, text, raster, 1, 1., Align::Left).unwrap();
            img.width() as f32 * 64. / raster
        };
        let pitch = width("MM") - width("M");
        let w = width("Midnight Drive on a Long and Winding Road");
        let at = |n| stepped(REST + n * STEP_TIME, w, raster, 0.6);
        assert_eq!(at(-0.1).1, 0.);
        assert_eq!(at(0.9).1, 0.);
        assert_eq!(at(3.1), at(3.9));
        let steps = (at(0.).0 * w / pitch).round();
        for n in 1..steps as usize {
            let (way, offset) = at(n as f32 + 0.5);
            assert!((offset * w / pitch - n as f32).abs() < 1e-4);
            assert!(((way - offset) * w / pitch - (steps - n as f32)).abs() < 1e-4);
        }
        assert_eq!(at(steps + 0.1).1, 0.);
    }
}
#[test]
fn looped_text_goes_round_without_a_rest() {
    // Ten letters and "  ***  ": the last two spaces have no width.
    let at = |n: f32| looped(n * LOOP_TIME, 15. * 35., 64., 35. / 64., "  ***  ");
    for n in 0..40 {
        let (way, offset) = at(n as f32 + 0.5);
        assert!((way * 15. - 17.).abs() < 1e-4);
        assert!((offset * 15. - (n % 17) as f32).abs() < 1e-4);
    }
}
#[test]
fn long_text_splits_into_balanced_lines() {
    assert_eq!(balance("Midnight Drive", 1), "Midnight Drive");
    assert_eq!(balance("Midnight Drive", 2), "Midnight\nDrive");
    assert_eq!(balance("Solo", 2), "Solo");
    assert_eq!(
        balance("Marele Premiu al României", 2),
        "Marele Premiu\nal României"
    );
}
#[test]
fn smaller_pictures_keep_the_colour_at_transparent_edges() {
    let mut image = RgbaImage::from_pixel(16, 16, image::Rgba([0, 0, 0, 0]));
    for y in 0..16 {
        image.put_pixel(5, y, image::Rgba([200, 100, 50, 255]));
    }
    let levels = smaller(&image);
    assert_eq!(levels.iter().map(|l| l.width()).collect::<Vec<_>>(), [8, 4]);
    assert_eq!(levels[0].get_pixel(2, 3).0, [200, 100, 50, 128]);
    assert_eq!(levels[0].get_pixel(0, 0).0[3], 0);
}
