//! Live editing support: change values in a running renderer, carry the
//! animation over to a rebuilt one, and report where components are drawn.
use crate::{effects, Preset, Renderer, PCM_START, SHAPE_START, VARS_END};
use serde::Serialize;
use std::fmt::Write;

/// A component and its index in the matching list of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "list", content = "index", rename_all = "lowercase")]
pub enum Component {
    Image(usize),
    Text(usize),
    Shape(usize),
    Waveform(usize),
    Particles(usize),
}
/// Where a component was drawn in the latest frame.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Outline {
    #[serde(flatten)]
    pub component: Component,
    /// Centre in 0..1 of the picture, from the top left.
    pub center: [f32; 2],
    /// Size in pixels before rotation. Zero for emitters, which are points.
    pub size: [f32; 2],
    /// Clockwise, in radians.
    pub rotation: f32,
}

/// Everything that needs new shaders, textures or buffers when it changes.
/// None for MilkDrop presets, which are always rebuilt.
pub(crate) fn structure(p: &Preset) -> Option<String> {
    let milk = p.milk_fx.is_some()
        || p.milk_warp.is_some()
        || p.milk_comp.is_some()
        || !p.objects.is_empty()
        || !p.ordered.is_empty()
        || p.waves.iter().any(|w| w.milk.is_some());
    if milk {
        return None;
    }
    let mut key = format!(
        "{:?}",
        (
            &p.root,
            (&p.fragment, p.coarse, p.aspect, p.nation),
            &p.pixel_warp,
            &p.script.source,
            p.feedback.is_some(),
            p.post.is_some(),
            p.foreground.as_ref().map(|f| f.parts()),
            &p.scene,
        )
    );
    for item in &p.media {
        write!(key, "{:?}", item.resource()).unwrap();
    }
    for fx in &p.effects {
        write!(key, "{:?}", fx.program()).unwrap();
    }
    for emitter in &p.particles {
        write!(key, "|{}", emitter.count()).unwrap();
    }
    Some(key)
}

impl Renderer {
    /// Take over the values of an edited preset without restarting anything.
    /// Returns false, changing nothing, when the edit needs a new renderer.
    pub fn update(&mut self, p: &Preset) -> bool {
        if self.structure.is_none()
            || self.structure != structure(p)
            || (self.geometry.is_none() && !p.shapes.is_empty())
            || (self.layer.is_none() && !p.waves.is_empty())
            || (self.painter.is_none() && crate::stack::custom(&p.order))
        {
            return false;
        }
        if let Some(media) = &mut self.media {
            media.update(&p.media);
        }
        if let Some(fx) = &mut self.effects {
            let before = fx.groups();
            fx.update(&p.effects);
            let after = effects::groups(&p.effects);
            if let Some(masks) = self.masks.as_mut().filter(|_| before != after) {
                masks.set_groups(after);
            }
        }
        if let (Some(post), Some(config)) = (&mut self.post, &p.post) {
            post.update(config);
        }
        if let Some(system) = &mut self.particles {
            system.update(&p.particles);
        }
        self.waves.clone_from(&p.waves);
        self.shapes.clone_from(&p.shapes);
        self.order.clone_from(&p.order);
        self.feedback.clone_from(&p.feedback);
        true
    }

    /// Continue the script and effect motion of a renderer this one replaces.
    pub fn inherit(&mut self, old: &mut Renderer) {
        if self.script.source == old.script.source {
            std::mem::swap(&mut self.runtime, &mut old.runtime);
        } else {
            self.runtime.detector = old.runtime.detector.clone();
        }
        self.audio_time = old.audio_time;
        std::mem::swap(&mut self.audio_analyzer, &mut old.audio_analyzer);
        if let (Some(new), Some(old)) = (&mut self.bars, &old.bars) {
            new.inherit(old);
        }
        if let (Some(new), Some(old)) = (&mut self.effects, &old.effects) {
            new.inherit(old);
        }
    }

    /// Where every visible component was drawn in the latest frame, in
    /// drawing order.
    pub fn outlines(&self) -> Vec<Outline> {
        let mut all = outlines(
            self.drawn,
            &self.geometry_data,
            self.shapes.len(),
            &self.waves,
            self.particles.as_ref(),
            self.media.as_ref(),
        );
        // The scene may be in the middle of a screen of another shape.
        for o in &mut all {
            for i in 0..2 {
                if self.window[i] > 0. {
                    o.center[i] = (o.center[i] - 0.5) * self.drawn[i] / self.window[i] + 0.5;
                }
            }
        }
        all.sort_by_key(|o| self.order.iter().position(|c| *c == o.component));
        all
    }
}
pub(crate) fn outlines(
    [w, h]: [f32; 2],
    geometry: &[f32; GEOMETRY],
    shapes: usize,
    waves: &[crate::wave::Wave],
    particles: Option<&crate::particles::System>,
    media: Option<&crate::media::Layer>,
) -> Vec<Outline> {
    let mut out = Vec::new();
    for (i, s) in geometry[PCM_START - VARS_END..]
        .chunks_exact(16)
        .take(shapes)
        .enumerate()
    {
        out.push(Outline {
            component: Component::Shape(i),
            center: [s[0], s[1]],
            size: [2. * s[2].max(0.) * h; 2],
            rotation: s[3],
        });
    }
    if let Some(system) = particles {
        out.extend(system.positions().enumerate().map(|(i, center)| Outline {
            component: Component::Particles(i),
            center,
            size: [0.; 2],
            rotation: 0.,
        }));
    }
    for (i, s) in geometry.chunks_exact(12).take(waves.len()).enumerate() {
        let (amplitude, line) = (s[2].abs() * h, s[5].max(0.));
        let (center, size) = match s[11] as u32 {
            1 | 4 => (
                [s[0], s[1]],
                [2. * (s[3].max(0.) * h + amplitude) + line; 2],
            ),
            2 => {
                let (up, tall) = match waves[i].direction {
                    crate::wave::Direction::Up => (0.5, 1.),
                    crate::wave::Direction::Down => (-0.5, 1.),
                    crate::wave::Direction::Both => (0., 2.),
                };
                (
                    [s[0], s[1] - up * s[2]],
                    [s[4].abs() * w, tall * amplitude + line],
                )
            }
            0 => ([s[0], s[1]], [s[4].abs() * w, 2. * amplitude + line]),
            // MilkDrop waves are placed by their own script.
            _ => continue,
        };
        out.push(Outline {
            component: Component::Waveform(i),
            center,
            size,
            rotation: 0.,
        });
    }
    if let Some(media) = media {
        media.outlines(&mut out);
    }
    out
}
pub(crate) const GEOMETRY: usize = PCM_START - VARS_END + 32 * 16;
/// Keep the evaluated geometry of a frame for `outlines`.
pub(crate) fn remember(out: &mut [f32; GEOMETRY], data: &[f32]) {
    let (waves, shapes) = out.split_at_mut(PCM_START - VARS_END);
    waves.copy_from_slice(&data[VARS_END..PCM_START]);
    let n = shapes.len();
    shapes.copy_from_slice(&data[SHAPE_START..SHAPE_START + n]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use wgpu::*;

    const SCENE: &str = r##"
name = "live"
version = 1
fragment = "fn visualize(uv: vec2f) -> vec3f { return vec3f(.02); }"
[script]
init = "n = 0"
frame = "n = n + 1"
[post]
bloom = 0.2
[[image]]
id = "cover"
source = "fire-cover.png"
position = [0.5, 0.4]
size = 0.4
[[text]]
id = "title"
value = "Title"
position = [0.5, 0.8]
size = 24
[[shape]]
type = "circle"
position = [0.2, 0.2]
radius = 0.1
[[waveform]]
type = "spectrum"
position = [0.5, 0.95]
[[particles]]
count = 64
position = [0.8, 0.2]
[[effect]]
type = "fire"
apply_to = "cover"
"##;
    struct Gpu {
        d: Device,
        q: Queue,
        target: Texture,
    }
    const W: u32 = 320;
    const H: u32 = 192;
    impl Gpu {
        fn new() -> Self {
            let adapter =
                pollster::block_on(Instance::default().request_adapter(&Default::default()))
                    .unwrap();
            let (d, q) =
                pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
            let target = d.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: W,
                    height: H,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            Self { d, q, target }
        }
        fn renderer(&self, p: &Preset) -> Renderer {
            pollster::block_on(Renderer::new(&self.d, TextureFormat::Rgba8Unorm, p)).unwrap()
        }
        fn frame(&self, r: &mut Renderer, time: f32) -> Vec<u8> {
            let view = self.target.create_view(&Default::default());
            let bands = std::array::from_fn(|i| 0.3 + 0.2 * (time + i as f32).sin());
            r.draw(&self.d, &self.q, &view, [W, H], time, &bands);
            let buffer = self.d.create_buffer(&BufferDescriptor {
                label: None,
                size: (W * H * 4) as u64,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut enc = self.d.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                self.target.as_image_copy(),
                ImageCopyBuffer {
                    buffer: &buffer,
                    layout: ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(W * 4),
                        rows_per_image: None,
                    },
                },
                self.target.size(),
            );
            self.q.submit([enc.finish()]);
            buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
            self.d.poll(Maintain::Wait);
            let data = buffer.slice(..).get_mapped_range().to_vec();
            data
        }
    }
    fn scene(edit: impl Fn(&str) -> String) -> Preset {
        let mut doc = Document::from_toml(&edit(SCENE)).unwrap();
        doc.root = "presets".into();
        doc.compile().unwrap()
    }

    #[test]
    #[ignore = "requires a GPU"]
    fn updated_values_match_a_fresh_renderer() {
        let gpu = Gpu::new();
        let start = scene(str::to_owned);
        let edits: [(&str, &str); 8] = [
            ("position = [0.5, 0.4]", "position = [0.4, 0.45]"),
            ("size = 24", "size = \"20 + n\""),
            ("value = \"Title\"", "value = \"Other\""),
            ("radius = 0.1", "radius = 0.2\ncolor = \"#FF0000\""),
            ("[0.5, 0.95]", "[0.5, 0.7]"),
            ("[0.8, 0.2]", "[0.7, 0.4]\nsize = 5"),
            ("bloom = 0.2", "bloom = 0.9\nvignette = 0.5"),
            (
                "apply_to = \"cover\"",
                "apply_to = [\"title\"]\nheight = 1.5\nlayer = \"back\"\ncolor = \"#2040FF\"",
            ),
        ];
        for (from, to) in edits {
            let edited = scene(|s| s.replace(from, to));
            let mut live = gpu.renderer(&start);
            let mut fresh = gpu.renderer(&edited);
            let before = gpu.frame(&mut live, 0.);
            assert!(live.update(&edited), "{from}");
            // Compare from a cold start: drop what the first frame built up.
            live.inherit(&mut gpu.renderer(&edited));
            if let Some(system) = &mut live.particles {
                system.restart();
            }
            // Fire feeds on its last picture.
            live.effects.as_mut().unwrap().reset();
            gpu.frame(&mut fresh, 0.);
            gpu.frame(&mut live, 0.);
            let (a, b) = (gpu.frame(&mut live, 0.05), gpu.frame(&mut fresh, 0.05));
            assert!(a == b, "{from}: live update differs from a fresh start");
            assert!(a != before, "{from}: nothing changed");
        }
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn structural_changes_are_refused() {
        let gpu = Gpu::new();
        let mut live = gpu.renderer(&scene(str::to_owned));
        let before = gpu.frame(&mut live, 0.);
        for (from, to) in [
            ("vec3f(.02)", "vec3f(.5)"),
            ("n = n + 1", "n = n + 2"),
            ("count = 64", "count = 65"),
            ("source = \"fire-cover.png\"", "source = \"snow-cover.png\""),
            ("[post]\nbloom = 0.2", ""),
            (
                "type = \"fire\"",
                "type = \"fire\"\nshader = \"effects/x.wgsl\"",
            ),
            (
                "[[effect]]",
                "[[text]]\nvalue = \"new\"\n[[effect]]\ntype = \"fire\"\n[[effect]]",
            ),
        ] {
            let edited = scene(|s| s.replace(from, to));
            assert!(!live.update(&edited), "{from}");
        }
        let mut fresh = gpu.renderer(&scene(str::to_owned));
        assert!(gpu.frame(&mut fresh, 0.) == before);
        // A renderer without shapes cannot start drawing them.
        let none = scene(|s| {
            s.replace(
                "[[shape]]\ntype = \"circle\"\nposition = [0.2, 0.2]\nradius = 0.1",
                "",
            )
        });
        assert!(!gpu.renderer(&none).update(&scene(str::to_owned)));
        assert!(live.update(&none));
        let milk = crate::projectm_rs::parse("m", "[preset00]\nzoom=1")
            .unwrap()
            .preset;
        assert!(!gpu.renderer(&milk).update(&milk));
    }
    #[test]
    #[ignore = "requires a GPU"]
    fn outlines_match_the_drawn_pixels() {
        let gpu = Gpu::new();
        // Solid, so that every edge is visible.
        let dir = std::env::temp_dir().join(format!("belviz-outline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_pixel(60, 40, image::Rgba([255; 4]))
            .save(dir.join("white.png"))
            .unwrap();
        let text = r##"
name = "o"
version = 1
fragment = "fn visualize(uv: vec2f) -> vec3f { return vec3f(0.); }"
BLOCK"##;
        let cases = [
            (
                "[[image]]\nsource='white.png'\nposition=[0.4,0.5]\nsize=0.5",
                2.,
            ),
            (
                "[[image]]\nsource='white.png'\nposition=[0.5,0.5]\nsize=0.4\nrotation=0.5",
                2.,
            ),
            // The box is the whole line of the font, so use letters that fill it.
            (
                "[[text]]\nvalue='ÅHxg'\nposition=[0.3,0.4]\nsize=40\nalign='left'",
                2.,
            ),
            (
                "[[shape]]\ntype='circle'\nposition=[0.6,0.4]\nradius=0.2",
                2.,
            ),
            (
                "[[waveform]]\ntype='spectrum'\nposition=[0.5,0.9]\nwidth=0.6\namplitude=0.4",
                90.,
            ),
        ];
        for (block, tolerance) in cases {
            let mut doc = Document::from_toml(&text.replace("BLOCK", block)).unwrap();
            doc.root = dir.clone();
            let mut r = gpu.renderer(&doc.compile().unwrap());
            let pixels = gpu.frame(&mut r, 0.);
            let (mut lo, mut hi) = ([W as f32, H as f32], [0f32; 2]);
            for (i, p) in pixels.chunks_exact(4).enumerate() {
                if p[0].max(p[1]).max(p[2]) > 8 {
                    let at = [(i as u32 % W) as f32, (i as u32 / W) as f32];
                    for k in 0..2 {
                        lo[k] = lo[k].min(at[k]);
                        hi[k] = hi[k].max(at[k] + 1.);
                    }
                }
            }
            let outlines = r.outlines();
            assert_eq!(outlines.len(), 1, "{block}");
            let o = outlines[0];
            let (s, c) = o.rotation.sin_cos();
            let half = [
                0.5 * ((o.size[0] * c).abs() + (o.size[1] * s).abs()),
                0.5 * ((o.size[0] * s).abs() + (o.size[1] * c).abs()),
            ];
            let center = [o.center[0] * W as f32, o.center[1] * H as f32];
            for k in 0..2 {
                // Bars only reach the full height at full volume.
                assert!(
                    (center[k] - half[k] - lo[k]).abs() <= tolerance
                        && (center[k] + half[k] - hi[k]).abs() <= tolerance.min(6.),
                    "{block}: axis {k} outline {}..{} drawn {}..{}",
                    center[k] - half[k],
                    center[k] + half[k],
                    lo[k],
                    hi[k]
                );
            }
        }
    }
}
