//! Editable preset document shared by the native TOML format and MilkDrop import.
//! Compilation produces the temporary GPU/runtime state held by `Preset`.
use crate::{ensure, milk_blur, milk_fx, milk_grid, script, shape, Feedback, Preset, Value};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub fragment: String,
    /// The background is drawn this many times smaller than the screen and enlarged, 1 to 8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coarse: Option<u32>,
    /// Width divided by height it was made for. On a screen of another shape the scene keeps
    /// this one, in the middle, so that its parts stay in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<f32>,
    /// `spectrum` and `wave` hold the motion of js.nation instead of the sound; see nation.rs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nation: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ordered: Vec<String>,
    /// Editable MilkDrop per_pixel equations, one entry per numbered line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub per_pixel: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_warp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milk_warp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milk_comp: Option<String>,
    /// Original HLSL source for the warp/comp stages when imported from MilkDrop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milk_warp_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milk_comp_source: Option<String>,
    #[serde(default)]
    pub script: script::Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<Feedback<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milk_fx: Option<milk_fx::Source>,
    #[serde(default)]
    pub milk_blur: milk_blur::Settings,
    /// MilkDrop parameter values used by the per_pixel shader and classic stages.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub milk_base: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text: Vec<crate::media::Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image: Vec<crate::media::Source>,
    #[serde(
        default,
        alias = "postprocessing",
        skip_serializing_if = "Option::is_none"
    )]
    pub post: Option<crate::post::Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<crate::foreground::Source>,
    /// Built-in effects, drawn in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effect: Vec<crate::effects::Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waveform: Vec<crate::wave::Source>,
    #[serde(default, alias = "shapes", skip_serializing_if = "Vec::is_empty")]
    pub shape: Vec<shape::Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub particles: Vec<crate::particles::Source>,
    /// The preset's own GPU program, see scene.rs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<crate::scene::Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub milk_object: Vec<crate::custom::Source>,
    /// Directory used to resolve relative resources; never written to disk.
    #[serde(skip)]
    pub(crate) root: PathBuf,
    /// Text it was opened from, so that saving keeps comments and order.
    #[serde(skip)]
    pub(crate) original: Option<std::sync::Arc<str>>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            name: String::new(),
            version: 1,
            coarse: None,
            aspect: None,
            nation: false,
            fragment: "fn visualize(uv:vec2f)->vec3f { return vec3f(0.); }".into(),
            ordered: vec![],
            per_pixel: vec![],
            pixel_warp: None,
            milk_warp: None,
            milk_comp: None,
            milk_warp_source: None,
            milk_comp_source: None,
            script: Default::default(),
            feedback: None,
            milk_fx: None,
            milk_blur: Default::default(),
            milk_base: BTreeMap::new(),
            text: vec![],
            image: vec![],
            post: None,
            foreground: None,
            effect: vec![],
            waveform: vec![],
            shape: vec![],
            particles: vec![],
            scene: None,
            milk_object: vec![],
            root: PathBuf::from("."),
            original: None,
        }
    }
}

impl Document {
    pub fn from_toml(text: &str) -> Result<Self> {
        toml::from_str(text).context("invalid BelViz document")
    }

    pub fn from_milk(name: &str, text: &str) -> Result<Self> {
        Ok(crate::projectm_rs::build_document(name, text)?.0)
    }

    /// Load either a native `.belviz` TOML document or a `.milk` preset.
    pub fn open(path: &str) -> Result<(Self, Vec<String>)> {
        let file = Path::new(path);
        let parent = file.parent().unwrap_or(Path::new(".")).to_owned();
        if file
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("milk"))
        {
            ensure!(
                file.metadata()?.len() <= 4 * 1024 * 1024,
                "preset too large"
            );
            let bytes = crate::platform::files::read(file)?;
            let name = file
                .file_stem()
                .context("missing filename")?
                .to_string_lossy();
            let (mut doc, meta) =
                crate::projectm_rs::build_document(&name, &String::from_utf8_lossy(&bytes))?;
            doc.root = parent;
            Ok((doc, meta.warnings.into_iter().collect()))
        } else {
            let text = crate::platform::files::read_to_string(file)?;
            let mut doc = Self::from_toml(&text)?;
            doc.root = parent;
            doc.original = Some(text.into());
            Ok((doc, vec![]))
        }
    }

    pub fn load(path: &str) -> Result<Self> {
        Ok(Self::open(path)?.0)
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(&crate::document_text::tree(self)?)
            .context("serialize BelViz document")
    }

    /// Contents as plain data with short numbers, for editors.
    pub fn to_table(&self) -> Result<toml::Table> {
        crate::document_text::tree(self)
    }

    /// True for documents driven by MilkDrop equations.
    pub fn is_milkdrop(&self) -> bool {
        self.is_projectm()
    }

    /// The text `save` writes: the text it was opened from with only the edits
    /// applied, or `to_toml` for new and imported documents.
    pub fn to_text(&self) -> Result<String> {
        match &self.original {
            Some(text) => crate::document_text::merge(text, self),
            None => self.to_toml(),
        }
    }

    /// Directory that relative files in the document refer to.
    pub fn directory(&self) -> &Path {
        &self.root
    }

    /// Replace the contents from an edited serialised form, keeping the
    /// directory and the original text.
    pub fn with_contents(&self, mut edited: Self) -> Self {
        edited.root = self.root.clone();
        edited.original = self.original.clone();
        edited
    }

    /// Write the editable document and package texture resources it references
    /// into a sibling `textures` directory. External media paths remain relative
    /// references because moving or embedding those files is not decided yet.
    ///
    /// Fails before writing anything if a texture would replace a different
    /// file, since other presets in that directory may use it.
    pub fn save(&self, path: &str) -> Result<()> {
        let path = Path::new(path);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let text = self.to_text()?;
        let copies = self.texture_copies(parent)?;
        std::fs::create_dir_all(parent)?;
        for (src, dest) in copies {
            copy_new(&src, &dest)
                .with_context(|| format!("copy {} to {}", src.display(), dest.display()))?;
        }
        std::fs::write(path, text)?;
        Ok(())
    }

    /// Texture files missing from `parent`, as (source, destination) pairs.
    fn texture_copies(&self, parent: &Path) -> Result<Vec<(PathBuf, PathBuf)>> {
        let mut files = Vec::new();
        let texture = self.foreground.iter().flat_map(|fg| [&fg.texture, &fg.cover]);
        let texture = texture.flatten().map(String::as_str);
        let shaders = self.effect.iter().filter_map(|fx| fx.shader.as_deref());
        let scene = self.scene.iter().flat_map(|s| s.files());
        for texture in texture.chain(shaders).chain(scene) {
            let text = Path::new(texture);
            if text.is_relative() && !texture.split(['/', '\\']).any(|p| p == "..") {
                let src = self.root.join(text);
                if src.is_file() {
                    files.push((src, parent.join(text)));
                }
            }
        }
        let mut keys = std::collections::BTreeSet::new();
        for object in &self.milk_object {
            if let Some(image) = &object.image {
                keys.insert(image.to_ascii_lowercase());
            }
        }
        for wgsl in [
            self.pixel_warp.as_deref(),
            self.milk_warp.as_deref(),
            self.milk_comp.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            asset_keys(wgsl, &mut keys);
        }
        if let Ok(preset) = self.compile() {
            for object in &preset.objects {
                if let Some(image) = &object.image {
                    keys.insert(image.to_ascii_lowercase());
                }
            }
            for wgsl in [
                preset.pixel_warp.as_deref(),
                preset.milk_warp.as_deref(),
                preset.milk_comp.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                asset_keys(wgsl, &mut keys);
            }
        }
        let dest_dir = parent.join("textures");
        for key in keys {
            let paths = crate::milk_textures::candidates(&self.root, &key);
            let count = if key.starts_with("rand") {
                paths.len()
            } else {
                paths.len().min(1)
            };
            for src in paths.into_iter().take(count) {
                let Some(name) = src.file_name() else {
                    continue;
                };
                let dest = dest_dir.join(name);
                files.push((src, dest));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut copies = Vec::new();
        for (src, dest) in files {
            // Sources are in lookup order, so the first one of a name is in use.
            let dest: PathBuf = dest.components().collect();
            if !seen.insert(dest.to_string_lossy().to_lowercase()) {
                continue;
            }
            if std::fs::symlink_metadata(&dest).is_err() {
                copies.push((src, dest));
                continue;
            }
            ensure!(
                same_content(&src, &dest)
                    .with_context(|| format!("compare {} with {}", src.display(), dest.display()))?,
                "{} already exists and differs from {}; save to another directory or rename the texture",
                dest.display(),
                src.display()
            );
        }
        Ok(copies)
    }

    fn is_projectm(&self) -> bool {
        self.script.projectm
            || !self.per_pixel.is_empty()
            || self.milk_warp_source.is_some()
            || self.milk_comp_source.is_some()
            || !self.milk_base.is_empty()
    }

    pub fn compile(&self) -> Result<Preset> {
        Ok(self.compile_report()?.0)
    }

    pub fn compile_report(&self) -> Result<(Preset, Vec<String>)> {
        if self.is_projectm() {
            let (mut preset, meta) = crate::projectm_rs::compile_document(self)?;
            preset.root = self.root.clone();
            Ok((preset, meta.warnings.into_iter().collect()))
        } else {
            let mut preset: Preset = self.clone().try_into()?;
            preset.root = self.root.clone();
            Ok((preset, vec![]))
        }
    }
}

fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    Ok(a.canonicalize()? == b.canonicalize()?
        || (a.metadata()?.len() == b.metadata()?.len() && std::fs::read(a)? == std::fs::read(b)?))
}

/// Copy without ever replacing a file, and leave no partial copy behind.
fn copy_new(src: &Path, dest: &Path) -> std::io::Result<()> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut input = std::fs::File::open(src)?;
    let mut output = std::fs::File::create_new(dest)?;
    let result = std::io::copy(&mut input, &mut output);
    drop(output);
    if let Err(e) = result {
        let _ = std::fs::remove_file(dest);
        return Err(e);
    }
    Ok(())
}

fn asset_keys(wgsl: &str, keys: &mut std::collections::BTreeSet<String>) {
    let mut rest = wgsl;
    while let Some(index) = rest.find("md_asset_") {
        rest = &rest[index + 9..];
        let len = rest.bytes().take_while(|b| b.is_ascii_hexdigit()).count();
        if len >= 2 && len % 2 == 0 && rest.as_bytes().get(len) == Some(&b'x') {
            let name = (0..len)
                .step_by(2)
                .map(|i| u8::from_str_radix(&rest[i..i + 2], 16))
                .collect::<std::result::Result<Vec<u8>, _>>()
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok());
            if let Some(name) = name {
                keys.insert(name.to_ascii_lowercase());
            }
        }
    }
}

/// Native TOML compilation rules, including the legacy MilkDrop extensions.
/// Documents with editable MilkDrop sources use the MilkDrop compiler instead.
impl TryFrom<Document> for Preset {
    type Error = anyhow::Error;
    fn try_from(raw: Document) -> Result<Self> {
        if raw.is_projectm() {
            return raw.compile();
        }
        ensure!(raw.version == 1, "Unsupported preset version");
        let components = crate::effects::components(&raw)?;
        let order = crate::stack::order(&raw);
        let place = crate::stack::foreground(&raw);
        let script = raw.script.compile()?;
        ensure!(
            (raw.pixel_warp.is_none() && raw.milk_warp.is_none() && raw.milk_comp.is_none())
                || raw.feedback.is_some(),
            "pixel_warp requires [feedback]"
        );
        let feedback = raw.feedback.map(|f| f.compile(&script.names)).transpose()?;
        ensure!(
            raw.milk_fx.is_none() || (feedback.is_some() && raw.pixel_warp.is_some()),
            "milk_fx requires pixel_warp and feedback"
        );
        ensure!(
            raw.text.len() + raw.image.len() <= 32,
            "maximum 32 media layers"
        );
        let media = raw
            .image
            .into_iter()
            .map(|s| s.compile(&script.names, false))
            .chain(raw.text.into_iter().map(|s| s.compile(&script.names, true)))
            .collect::<Result<Vec<_>>>()?;
        let coarse = raw.coarse.unwrap_or(1);
        ensure!((1..=8).contains(&coarse), "coarse must be 1..8");
        ensure!(
            raw.aspect.map_or(true, |a| (0.2..=5.).contains(&a)),
            "aspect must be 0.2..5"
        );
        ensure!(
            coarse == 1 || feedback.is_none(),
            "coarse cannot be used together with feedback"
        );
        ensure!(
            raw.scene.is_none() || (coarse == 1 && feedback.is_none()),
            "scene cannot be used together with coarse or feedback"
        );
        let p = Self {
            scene: raw.scene.map(|s| s.compile()).transpose()?,
            effects: crate::effects::compile(raw.effect, &script.names, &components)?,
            media,
            ordered: milk_grid::compile(&raw.ordered, &script.names, false)?,
            milk_fx: raw
                .milk_fx
                .map(|s| milk_fx::compile(s, &script.names))
                .transpose()?,
            name: raw.name,
            objects: {
                ensure!(
                    raw.milk_object.len() <= 8
                        && (raw.milk_object.is_empty() || feedback.is_some()),
                    "custom objects require feedback and at most eight slots"
                );
                raw.milk_object
                    .into_iter()
                    .map(|o| o.compile(&script.names))
                    .collect::<Result<_>>()?
            },
            milk_blur: raw.milk_blur,
            pixel_warp: raw.pixel_warp,
            milk_warp: raw.milk_warp,
            milk_comp: raw.milk_comp,
            root: raw.root,
            post: raw.post.map(|src| src.compile(&script.names)).transpose()?,
            foreground: raw.foreground.map(|src| src.compile(place)).transpose()?,
            particles: {
                ensure!(raw.particles.len() <= 8, "maximum 8 emitters");
                raw.particles
                    .into_iter()
                    .map(|src| src.compile(&script.names))
                    .collect::<Result<_>>()?
            },
            shapes: {
                ensure!(raw.shape.len() <= 32, "maximum 32 shapes");
                raw.shape
                    .into_iter()
                    .map(|s| s.compile(&script.names))
                    .collect::<Result<_>>()?
            },
            waves: {
                ensure!(raw.waveform.len() <= 8, "maximum 8 waveforms");
                raw.waveform
                    .into_iter()
                    .map(|w| w.compile(&script.names))
                    .collect::<Result<_>>()?
            },
            order,
            fragment: raw.fragment,
            coarse,
            aspect: raw.aspect,
            nation: raw.nation,
            feedback,
            script,
        };
        p.validate_feedback()?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{custom, particles, script, Feedback, Renderer, Value};
    use std::collections::BTreeMap;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("belviz-doc-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn install_texture(root: &Path) {
        let dir = root.join("textures");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy("examples/textures/filament.png", dir.join("filament.png")).unwrap();
    }

    fn textured_shape() -> custom::Source {
        let mut params = BTreeMap::new();
        for (key, value) in [
            ("x", 0.5),
            ("y", 0.5),
            ("rad", 0.12),
            ("ang", 0.0),
            ("sides", 6.0),
            ("thick", 0.0),
            ("additive", 0.0),
            ("textured", 1.0),
            ("tex_ang", 0.0),
            ("tex_zoom", 1.0),
            ("r", 1.0),
            ("g", 0.25),
            ("b", 0.1),
            ("a", 1.0),
            ("r2", 0.0),
            ("g2", 1.0),
            ("b2", 0.0),
            ("a2", 0.0),
            ("border_r", 1.0),
            ("border_g", 1.0),
            ("border_b", 1.0),
            ("border_a", 0.2),
        ] {
            params.insert(key.into(), value);
        }
        custom::Source {
            kind: "shape".into(),
            image: Some("filament".into()),
            params,
            ..Default::default()
        }
    }

    fn emitter() -> particles::Source {
        particles::Source {
            id: None,
            z: None,
            count: 32,
            position: Some([Value::Number(0.5), Value::Number(0.5)]),
            rate: Some(Value::Number(20.)),
            burst: Some(Value::Number(0.)),
            speed: Some(Value::Number(0.2)),
            gravity: Some(Value::Number(0.1)),
            turbulence: Some(Value::Number(0.05)),
            direction: Some(Value::Number(0.)),
            spread: Some(Value::Number(1.)),
            lifetime: Some(Value::Number(1.)),
            size: Some(Value::Number(2.)),
            drag: None,
            hue: None,
            ball: None,
            twinkle: None,
            trail: Some(Value::Number(0.)),
            brightness: Some(Value::Number(1.)),
            color: Some("#FFFFFF".into()),
            end_color: Some("#FF0000".into()),
        }
    }

    fn native_scene() -> Document {
        Document {
            name: "textured scene".into(),
            fragment:
                "fn visualize(uv:vec2f)->vec3f { return vec3f(0.15+0.1*uv.x,0.1,0.2+0.1*uv.y); }"
                    .into(),
            script: script::Source {
                init: "pulse = 0; spin = 0".into(),
                frame: "pulse = pulse + dt; spin = 0.1*sin(pulse)".into(),
                ..Default::default()
            },
            feedback: Some(Feedback {
                decay: Value::Number(0.9),
                zoom: Value::Number(0.),
                rotation: Value::Formula("spin".into()),
                warp: Value::Number(0.),
                bass_response: Value::Number(0.),
            }),
            milk_object: vec![textured_shape()],
            ..Default::default()
        }
    }

    fn milk_scene() -> &'static str {
        r#"MILKDROP_PRESET_VERSION=201
[preset00]
fDecay=0.9
fGammaAdj=1
fWaveAlpha=1
fWaveScale=0.1
nWaveMode=0
wave_r=0.9
wave_g=0.5
wave_b=0.2
shapecode_0_enabled=1
shapecode_0_image=filament
shapecode_0_textured=1
shapecode_0_sides=6
shapecode_0_x=0.5
shapecode_0_y=0.5
shapecode_0_rad=0.12
shapecode_0_ang=0
shapecode_0_tex_ang=0
shapecode_0_tex_zoom=1
shapecode_0_r=1
shapecode_0_g=0.25
shapecode_0_b=0.1
shapecode_0_a=1
shapecode_0_r2=0
shapecode_0_g2=1
shapecode_0_b2=0
shapecode_0_a2=0
shapecode_0_border_r=1
shapecode_0_border_g=1
shapecode_0_border_b=1
shapecode_0_border_a=0.2
per_frame_init_1=q1=0
per_frame_1=q1=q1+0.01;
per_frame_2=rot=0.1*sin(time);
"#
    }

    fn assert_roundtrip(mut doc: Document, label: &str, source_milk: Option<PathBuf>) {
        let before = temp_dir(&format!("{label}-before"));
        let after = temp_dir(&format!("{label}-after"));
        install_texture(&before);
        doc.root = before.clone();
        let original_script = (doc.script.init.clone(), doc.script.frame.clone());
        let texture_key = doc.milk_object[0].image.clone();
        // Edit the common document: radius and a new particle emitter.
        doc.milk_object[0].params.insert("rad".into(), 0.18);
        doc.particles.push(emitter());
        let text = doc.to_toml().unwrap();
        let saved = after.join("scene.belviz");
        doc.save(saved.to_str().unwrap()).unwrap();
        assert!(after.join("textures/filament.png").is_file());
        if let Some(path) = source_milk {
            std::fs::remove_file(path).unwrap();
        }
        let (loaded, _) = Document::open(saved.to_str().unwrap()).unwrap();
        assert_eq!(loaded.name, doc.name);
        assert_eq!(
            (loaded.script.init.clone(), loaded.script.frame.clone()),
            original_script,
            "editable equations survive {label}"
        );
        assert!(
            loaded.script.frame.contains("sin("),
            "equation text preserved for {label}"
        );
        assert_eq!(loaded.milk_object[0].image, texture_key);
        assert_eq!(loaded.milk_object[0].params["rad"], 0.18);
        assert_eq!(loaded.particles.len(), 1);
        assert_eq!(loaded.particles[0].count, 32);
        assert!(loaded.feedback.is_some());
        assert_eq!(loaded.root, after);
        assert_eq!(loaded.to_toml().unwrap(), text);
        let preset = loaded.compile().unwrap();
        assert_eq!(preset.root, after);
        assert!(saved.exists());
    }

    #[test]
    fn acceptance_native_document_roundtrip() {
        let doc = native_scene();
        let text = doc.to_toml().unwrap();
        // The same scene can be opened from the TOML representation.
        let opened = Document::from_toml(&text).unwrap();
        assert_eq!(opened.milk_object[0].image.as_deref(), Some("filament"));
        assert_eq!(opened.script.frame, doc.script.frame);
        assert!(opened.feedback.is_some());
        assert_roundtrip(opened, "native", None);
    }

    #[test]
    fn acceptance_milkdrop_document_roundtrip() {
        let dir = temp_dir("milk-source");
        install_texture(&dir);
        let milk = dir.join("scene.milk");
        std::fs::write(&milk, milk_scene()).unwrap();
        let (doc, warnings) = Document::open(milk.to_str().unwrap()).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(doc.milk_object.len(), 1);
        assert_eq!(doc.milk_object[0].image.as_deref(), Some("filament"));
        assert!(doc.script.projectm);
        assert!(doc.script.frame.contains("m_rot"));
        assert!(doc.feedback.is_some());
        assert_roundtrip(doc, "milk", Some(milk));
    }

    #[test]
    #[ignore = "requires a GPU"]
    fn acceptance_render_matches_after_save() {
        use wgpu::*;
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let size = [64u32, 64u32];
        let extent = Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let read = device.create_buffer(&BufferDescriptor {
            label: None,
            size: (size[0] * size[1] * 4) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let render = |preset: &Preset| -> Vec<u8> {
            let mut renderer = pollster::block_on(Renderer::new(&device, format, preset)).unwrap();
            let mut frames = Vec::new();
            for (index, t) in [0f32, 1. / 60., 2. / 60., 3. / 60.].into_iter().enumerate() {
                let pcm: [f32; 2048] = std::array::from_fn(|i| {
                    (i as f32 * 0.02 + t * 3. + index as f32 * 0.1).sin() * 0.4
                });
                let bands: [f32; 64] =
                    std::array::from_fn(|i| 0.15 + 0.35 * ((i as f32 * 0.19 + t * 2.).sin().abs()));
                let stereo = crate::Stereo {
                    pcm: [pcm, pcm.map(|v| v * 0.8)],
                    bands: [bands, bands.map(|v| v * 0.7)],
                };
                renderer.set_stereo_waveform(&pcm, &stereo);
                renderer.draw(&device, &queue, &view, size, t, &bands);
                let mut enc = device.create_command_encoder(&Default::default());
                enc.copy_texture_to_buffer(
                    tex.as_image_copy(),
                    ImageCopyBuffer {
                        buffer: &read,
                        layout: ImageDataLayout {
                            offset: 0,
                            bytes_per_row: Some(size[0] * 4),
                            rows_per_image: None,
                        },
                    },
                    extent,
                );
                queue.submit([enc.finish()]);
                let slice = read.slice(..);
                slice.map_async(MapMode::Read, |v| v.unwrap());
                device.poll(Maintain::Wait);
                frames.extend_from_slice(&slice.get_mapped_range());
                read.unmap();
            }
            frames
        };
        for (label, mut doc) in [
            ("native", native_scene()),
            (
                "milk",
                Document::open(
                    {
                        let dir = temp_dir("gpu-milk-source");
                        install_texture(&dir);
                        let milk = dir.join("scene.milk");
                        std::fs::write(&milk, milk_scene()).unwrap();
                        milk.to_str().unwrap().to_owned()
                    }
                    .as_str(),
                )
                .unwrap()
                .0,
            ),
        ] {
            let before = temp_dir(&format!("gpu-{label}-before"));
            let after = temp_dir(&format!("gpu-{label}-after"));
            install_texture(&before);
            doc.root = before.clone();
            doc.milk_object[0].params.insert("rad".into(), 0.18);
            doc.particles.push(emitter());
            let first = render(&doc.compile().unwrap());
            let saved = after.join("scene.belviz");
            doc.save(saved.to_str().unwrap()).unwrap();
            std::fs::remove_dir_all(&before).unwrap();
            let loaded = Document::load(saved.to_str().unwrap()).unwrap();
            let second = render(&loaded.compile().unwrap());
            assert_eq!(first, second, "render differs after saving {label}");
            assert!(
                first
                    .chunks_exact(4)
                    .any(|p| p[0] > 0 || p[1] > 0 || p[2] > 0),
                "scene {label} rendered black"
            );
        }
    }

    #[test]
    fn save_packages_shader_texture_assets() {
        let source = temp_dir("shader-tex-source");
        install_texture(&source);
        let milk = source.join("scene.milk");
        std::fs::write(
            &milk,
            "MILKDROP_PRESET_VERSION=201\n[preset00]\nfDecay=0.9\nwarp_1=`sampler sampler_filament;\nwarp_2=`shader_body { ret = tex2D(sampler_filament,uv).rgb; }\n",
        )
        .unwrap();
        let doc = Document::open(milk.to_str().unwrap()).unwrap().0;
        let before = doc.compile().unwrap();
        let dest = temp_dir("shader-tex-dest");
        let saved = dest.join("scene.belviz");
        doc.save(saved.to_str().unwrap()).unwrap();
        assert!(dest.join("textures/filament.png").is_file());
        std::fs::remove_dir_all(&source).unwrap();
        let after = Document::load(saved.to_str().unwrap())
            .unwrap()
            .compile()
            .unwrap();
        assert_eq!(after.milk_warp, before.milk_warp);
    }

    #[test]
    fn save_never_replaces_a_different_texture() {
        let source = temp_dir("conflict-source");
        install_texture(&source);
        let mut doc = native_scene();
        doc.root = source;
        doc.foreground = Some(crate::foreground::Source {
            shader: String::new(),
            texture: Some("./textures/filament.png".into()),
            ..Default::default()
        });
        let dest = temp_dir("conflict-dest");
        let saved = dest.join("scene.belviz");
        let texture = dest.join("textures/filament.png");
        std::fs::create_dir_all(texture.parent().unwrap()).unwrap();
        std::fs::write(&texture, b"other preset's image").unwrap();
        let error = doc.save(saved.to_str().unwrap()).unwrap_err();
        assert!(error.to_string().contains("already exists"), "{error:#}");
        assert_eq!(std::fs::read(&texture).unwrap(), b"other preset's image");
        assert!(!saved.exists());
        // Without the conflict, saving works and can be repeated.
        std::fs::remove_file(&texture).unwrap();
        doc.save(saved.to_str().unwrap()).unwrap();
        doc.save(saved.to_str().unwrap()).unwrap();
        assert!(texture.is_file() && saved.is_file());
    }

    #[test]
    fn save_reports_texture_copy_failures() {
        let source = temp_dir("copy-failure-source");
        install_texture(&source);
        let mut doc = native_scene();
        doc.root = source;
        let dest = temp_dir("copy-failure-dest");
        std::fs::write(dest.join("textures"), b"not a directory").unwrap();
        let saved = dest.join("scene.belviz");
        assert!(doc.save(saved.to_str().unwrap()).is_err());
        assert!(!saved.exists());
    }

    #[test]
    fn save_packages_custom_effect_shaders() {
        let mut doc = native_scene();
        doc.milk_object.clear();
        doc.root = temp_dir("effect-source");
        std::fs::write(doc.root.join("mine.wgsl"), "fn effect() {}").unwrap();
        doc.effect = Document::from_toml(
            "name = \"x\"\n[[effect]]\ntype = \"fire\"\nshader = \"mine.wgsl\"",
        )
        .unwrap()
        .effect;
        let dest = temp_dir("effect-dest");
        doc.save(dest.join("scene.belviz").to_str().unwrap())
            .unwrap();
        assert!(dest.join("mine.wgsl").is_file());
    }

    #[test]
    fn postprocessing_alias_is_kept() {
        let doc = Document::from_toml("name = \"alias\"\n[postprocessing]\nbloom = 0.8").unwrap();
        assert!(doc.post.is_some());
        assert!(doc.to_toml().unwrap().contains("bloom = 0.8"));
    }

    #[test]
    fn exported_milkdrop_text_deserializes_into_a_preset() {
        let mut doc = Document::from_milk("scene", milk_scene()).unwrap();
        doc.per_pixel = vec!["zoom=zoom+0.1*x;".into()];
        let preset: Preset = toml::from_str(&doc.to_toml().unwrap()).unwrap();
        let expected = doc.compile().unwrap();
        assert!(preset.pixel_warp.is_some());
        assert_eq!(preset.pixel_warp, expected.pixel_warp);
        assert_eq!(preset.objects.len(), expected.objects.len());
    }

    #[test]
    fn saved_milkdrop_documents_recompile_identical_programs() {
        for (index, name) in [
            "3dRaGoNs & Unchained - Dragon Science.milk",
            "Aderrasi + Geiss - Airhandler (Kali Mix) - Painterly Kaleidoscope 2.milk",
            "Aderrasi - Hard Drink (Half-Infinitea).milk",
            "Benski - Atom Smasher.milk",
        ]
        .into_iter()
        .enumerate()
        {
            let path = Path::new("examples").join(name);
            if !path.exists() {
                continue;
            }
            let source = Document::open(path.to_str().unwrap()).unwrap().0;
            let before = source.compile().unwrap();
            let dir = temp_dir(&format!("real-{index}"));
            let saved = dir.join("saved.belviz");
            source.save(saved.to_str().unwrap()).unwrap();
            let reloaded = Document::load(saved.to_str().unwrap()).unwrap();
            assert_eq!(reloaded.script.init, source.script.init, "{name}");
            assert_eq!(reloaded.script.frame, source.script.frame, "{name}");
            assert_eq!(reloaded.per_pixel, source.per_pixel, "{name}");
            assert_eq!(reloaded.milk_warp_source, source.milk_warp_source, "{name}");
            assert_eq!(reloaded.milk_comp_source, source.milk_comp_source, "{name}");
            let after = reloaded.compile().unwrap();
            assert_eq!(after.pixel_warp, before.pixel_warp, "{name}");
            assert_eq!(after.milk_warp, before.milk_warp, "{name}");
            assert_eq!(after.milk_comp, before.milk_comp, "{name}");
            assert_eq!(after.ordered.len(), before.ordered.len(), "{name}");
            assert_eq!(after.objects.len(), before.objects.len(), "{name}");
            assert_eq!(after.waves.len(), before.waves.len(), "{name}");
            assert_eq!(
                after.milk_blur.projectm, before.milk_blur.projectm,
                "{name}"
            );
        }
    }

    #[test]
    fn bundled_native_presets_roundtrip() {
        let mut checked = 0;
        for entry in std::fs::read_dir("presets").unwrap() {
            let path = entry.unwrap().path();
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("belviz"))
            {
                continue;
            }
            let doc = Document::open(path.to_str().unwrap()).unwrap().0;
            let text = doc.to_toml().unwrap();
            let back = Document::from_toml(&text).unwrap();
            assert_eq!(back.to_toml().unwrap(), text, "{}", path.display());
            doc.compile().unwrap();
            back.compile().unwrap();
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn legacy_export_with_milk_object_and_fx_roundtrips() {
        let text = r#"name = "old export"
version = 1
fragment = "fn visualize(uv:vec2f)->vec3f { return vec3f(0.); }"
pixel_warp = ""
milk_fx = { gamma = "2" }
[feedback]
decay = 0.95
[[milk_object]]
kind = "wave"
per_point = ["x=sample"]
"#;
        let doc = Document::from_toml(text).unwrap();
        let preset = doc.compile().unwrap();
        assert_eq!(preset.objects.len(), 1);
        assert!(preset.milk_fx.is_some());
        let saved = doc.to_toml().unwrap();
        let back = Document::from_toml(&saved).unwrap();
        assert_eq!(back.milk_object.len(), 1);
        assert_eq!(back.milk_fx, doc.milk_fx);
        back.compile().unwrap();
    }
}
