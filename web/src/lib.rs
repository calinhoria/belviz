//! BelViz in a web page, on WebGPU. See README.md here.
#![cfg(target_arch = "wasm32")]
use belviz::{files, sound::Sound, Preset, Renderer, Track};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

fn problem(e: impl std::fmt::Display) -> JsError {
    JsError::new(&format!("{e:#}"))
}

/// The canvas and the graphics card behind it. Presets are loaded with `load`, which takes a while,
/// and shown with `show`, so the one on screen goes on until the next is ready.
#[wasm_bindgen]
pub struct BelViz {
    device: Arc<wgpu::Device>,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    sound: Sound,
    track: Track,
    position: u32,
    playing: bool,
    scene: Option<Scene>,
}
/// A loaded preset.
#[wasm_bindgen]
pub struct Scene {
    name: String,
    renderer: Renderer,
}
#[wasm_bindgen]
impl Scene {
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.name.clone()
    }
}
/// Hands over a file of the preset that is loaded next, by its path beside the preset.
#[wasm_bindgen]
pub fn put(path: &str, bytes: Vec<u8>) {
    files::put(path, bytes);
}

#[wasm_bindgen]
impl BelViz {
    pub async fn create(canvas: web_sys::HtmlCanvasElement) -> Result<BelViz, JsError> {
        console_error_panic_hook::set_once();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..Default::default()
        });
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(problem)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .ok_or_else(|| problem("this browser gives no graphics card to WebGPU"))?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    required_features: belviz::fast_features(&adapter),
                    ..Default::default()
                },
                None,
            )
            .await
            .map_err(problem)?;
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| problem("no format for the canvas"))?;
        // A canvas is never sRGB itself, only looked at as such.
        let view_format = config.format.add_srgb_suffix();
        config.view_formats = vec![view_format];
        surface.configure(&device, &config);
        Ok(Self {
            device: Arc::new(device),
            queue,
            surface,
            config,
            view_format,
            sound: Sound::new(48000),
            track: Track::default(),
            position: 0,
            playing: true,
            scene: None,
        })
    }
    /// The next loader for a preset whose files were handed over with `put`.
    pub fn loader(&self) -> Loader {
        Loader { device: self.device.clone(), format: self.view_format }
    }
    pub fn show(&mut self, mut scene: Scene) {
        scene.renderer.set_track(&self.track);
        scene.renderer.set_track_position(self.position.into());
        scene.renderer.set_playing(self.playing);
        self.scene = Some(scene);
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        if (self.config.width, self.config.height) != (width, height) && width > 0 && height > 0 {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.device, &self.config);
        }
    }
    /// Interleaved stereo, each sample once.
    pub fn push(&mut self, pcm: &[f32], rate: u32) {
        self.sound.set_rate(rate);
        self.sound.push(pcm, 2);
    }
    /// `cover` is a PNG, JPEG or WebP file, or empty.
    pub fn set_track(&mut self, title: String, artist: String, album: String, seconds: u32, cover: &[u8]) {
        let cover = image::load_from_memory(cover).ok().map(|c| Arc::new(c.to_rgba8()));
        self.track = Track { title, artist, album, duration: Some(seconds.into()), cover, ..Default::default() };
        if let Some(scene) = &mut self.scene {
            scene.renderer.set_track(&self.track);
        }
    }
    pub fn set_position(&mut self, seconds: u32) {
        self.position = seconds;
        if let Some(scene) = &mut self.scene {
            scene.renderer.set_track_position(seconds.into());
        }
    }
    /// Whether the song plays or is paused.
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
        if let Some(scene) = &mut self.scene {
            scene.renderer.set_playing(playing);
        }
    }
    /// Draws a picture. `time` is in seconds and only goes up.
    pub fn draw(&mut self, time: f32) -> Result<(), JsError> {
        let Some(scene) = &mut self.scene else { return Ok(()) };
        let target = self.surface.get_current_texture().map_err(problem)?;
        let view = target.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        let frame = self.sound.frame(time);
        match &frame.stereo {
            Some(stereo) => scene.renderer.set_stereo_waveform(&frame.pcm, stereo),
            None => scene.renderer.set_waveform(&frame.pcm),
        }
        let size = [self.config.width, self.config.height];
        scene.renderer.draw(&self.device, &self.queue, &view, size, time, &frame.bands);
        target.present();
        Ok(())
    }
}
/// Apart from `BelViz`, so that drawing goes on while it waits for the graphics card.
#[wasm_bindgen]
pub struct Loader {
    device: Arc<wgpu::Device>,
    format: wgpu::TextureFormat,
}
#[wasm_bindgen]
impl Loader {
    /// `path` is the one given to `put`. Forgets the files that were handed over.
    pub async fn load(self, path: String) -> Result<Scene, JsError> {
        let preset = Preset::load(&path).map_err(problem)?;
        let renderer = Renderer::new(&self.device, self.format, &preset).await;
        files::clear();
        Ok(Scene { name: preset.name, renderer: renderer.map_err(problem)? })
    }
}
