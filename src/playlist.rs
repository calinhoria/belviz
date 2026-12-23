//! Plays a folder of presets: loads the next one in the background, then changes
//! to it. The host gives the sound, the clock and the target texture.
use crate::{sound::Frame, BeatDetector, Preset, Renderer, Track};
use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
};
use wgpu::{Device, TextureFormat};

#[derive(Clone)]
pub struct Options {
    pub filter: crate::PlaylistFilter,
    /// Changes the preset by itself.
    pub auto: bool,
    /// Changes wait for a beat, at most 2 seconds.
    pub sync: bool,
    /// Seconds a preset stays.
    pub interval: f32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            filter: Default::default(),
            auto: false,
            sync: false,
            interval: 30.,
        }
    }
}
struct Scene {
    index: usize,
    name: String,
    renderer: Renderer,
    /// Milliseconds it took to load.
    took: u64,
}
impl Scene {
    fn load(path: &Path, index: usize, d: &Device, format: TextureFormat) -> Result<Self> {
        let began = std::time::Instant::now();
        let preset = Preset::load(path.to_str().context("non UTF-8 path")?)?;
        let renderer = pollster::block_on(Renderer::new(d, format, &preset))?;
        let took = began.elapsed().as_millis() as u64;
        crate::shader_cache::save();
        Ok(Self {
            index,
            renderer,
            name: preset.name,
            took,
        })
    }
}
struct Request {
    index: usize,
    step: isize,
    remaining: usize,
    due: f32,
    reload: bool,
}
struct Load {
    index: usize,
    path: PathBuf,
}
type Loaded = (usize, Result<Scene>);

/// Presets of a folder, or of the folder a file is in, and where to start.
fn discover(initial: &Path, filter: &crate::PlaylistFilter) -> Result<(Vec<PathBuf>, usize)> {
    let path = initial
        .canonicalize()
        .with_context(|| format!("cannot open {}", initial.display()))?;
    let folder = path.is_dir();
    let (mut files, parent) = if folder {
        (vec![], path.as_path())
    } else {
        let parent = path.parent().context("missing parent directory")?;
        (vec![path.clone()], parent)
    };
    match std::fs::read_dir(parent) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let file = entry.path();
                if file.extension().is_some_and(|s| {
                    s.eq_ignore_ascii_case("belviz") || s.eq_ignore_ascii_case("milk")
                }) && filter.passes(&file.to_string_lossy())
                    && file.is_file()
                {
                    files.push(file);
                }
            }
        }
        // A single preset still works when its folder cannot be listed.
        Err(e) if folder => {
            return Err(e).with_context(|| format!("cannot read {}", path.display()))
        }
        Err(_) => (),
    }
    files.sort();
    files.dedup();
    // Prefer a native sibling, except when the user explicitly opened the original.
    let mut selected = std::collections::BTreeMap::new();
    for file in files {
        let stem = file.file_stem().unwrap().to_owned();
        if file == path
            || (!selected.get(&stem).is_some_and(|p| p == &path)
                && file
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("belviz")))
        {
            selected.insert(stem, file);
        } else {
            selected.entry(stem).or_insert(file);
        }
    }
    let mut files: Vec<_> = selected.into_values().collect();
    files.sort();
    anyhow::ensure!(!files.is_empty(), "no presets in {}", path.display());
    // A folder starts with its first preset.
    let index = files.binary_search(&path).unwrap_or(0);
    Ok((files, index))
}
fn ready(time: f32, due: f32, sync: bool, beat: bool) -> bool {
    time >= due && (!sync || beat || time - due >= 2.)
}
pub struct Playlist {
    files: Vec<PathBuf>,
    current: Scene,
    options: Options,
    detector: BeatDetector,
    request: Option<Request>,
    prepared: Option<Scene>,
    tx: mpsc::Sender<Load>,
    rx: mpsc::Receiver<Loaded>,
    loading: bool,
    track: Track,
    position: u64,
    playing: bool,
    overlay: (Option<f32>, f64),
    messages: Vec<String>,
}
impl Playlist {
    /// `path` is a folder with presets, or one preset to start with; then the
    /// others in its folder follow. The first preset is loaded before this returns.
    pub fn open(
        path: impl AsRef<Path>,
        d: Arc<Device>,
        format: TextureFormat,
        options: Options,
    ) -> Result<Self> {
        anyhow::ensure!(
            options.interval.is_finite() && options.interval > 0.,
            "expected interval > 0"
        );
        let path = path.as_ref();
        let (files, first) = discover(path, &options.filter)?;
        let mut messages = vec![];
        // A file that was asked for must work; in a folder bad ones are skipped.
        let tries = if path.is_dir() { files.len() } else { 1 };
        let mut found = None;
        for index in (0..tries).map(|i| (first + i) % files.len()) {
            match Scene::load(&files[index], index, &d, format) {
                Ok(scene) => {
                    found = Some(scene);
                    break;
                }
                Err(e) if tries == 1 => return Err(e),
                Err(e) => messages.push(format!("{}: {e:#}", files[index].display())),
            }
        }
        let mut current = found.with_context(|| {
            format!(
                "no working preset in {}: {}",
                path.display(),
                messages.join("; ")
            )
        })?;
        current.renderer.set_preset_timing(60., options.interval)?;
        let (tx, jobs) = mpsc::channel::<Load>();
        let (results, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for job in jobs {
                let result = Scene::load(&job.path, job.index, &d, format);
                if results.send((job.index, result)).is_err() {
                    break;
                }
            }
        });
        let mut list = Self {
            files,
            current,
            options,
            detector: BeatDetector::default(),
            request: None,
            prepared: None,
            tx,
            rx,
            loading: false,
            track: Track::default(),
            position: 0,
            playing: true,
            overlay: (None, 1.),
            messages,
        };
        list.schedule(0.);
        Ok(list)
    }
    /// The preset on screen.
    pub fn title(&self) -> String {
        self.current.name.clone()
    }
    pub fn is_auto(&self) -> bool {
        self.options.auto
    }
    pub fn is_synced(&self) -> bool {
        self.options.sync
    }
    /// Milliseconds the preset on screen took to load.
    pub fn load_time(&self) -> u64 {
        self.current.took
    }
    /// Every preset file, in playing order.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }
    /// Place in `files` of the preset on screen.
    pub fn index(&self) -> usize {
        self.current.index
    }
    /// Presets that could not be loaded since the last call, for the host's log.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }
    /// Call it when another song starts.
    pub fn set_track(&mut self, track: Track) {
        self.track = track;
        self.position = 0;
        for scene in [Some(&mut self.current), self.prepared.as_mut()]
            .into_iter()
            .flatten()
        {
            scene.renderer.set_track(&self.track);
        }
    }
    /// Seconds played of the song.
    pub fn set_track_position(&mut self, seconds: u64) {
        self.position = seconds;
    }
    /// Whether the song plays (it does by default), for presets that show it.
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
    }
    /// None hides the frame rate (default).
    pub fn set_fps_overlay(&mut self, fps: Option<f32>, scale_factor: f64) {
        self.overlay = (fps, scale_factor);
    }
    fn schedule(&mut self, time: f32) {
        if self.options.auto && self.files.len() > 1 {
            self.select(1, time + self.options.interval);
        }
    }
    fn offset(&self, index: usize, step: isize) -> usize {
        (index as isize + step).rem_euclid(self.files.len() as isize) as usize
    }
    /// Steps through the files: 1 is the next, -1 the previous, 0 loads the same again.
    pub fn select(&mut self, step: isize, due: f32) {
        if step != 0 && self.files.len() < 2 {
            return;
        }
        let index = self.offset(self.current.index, step);
        if step == 0 || self.prepared.as_ref().is_some_and(|s| s.index != index) {
            self.prepared = None;
        }
        self.request = Some(Request {
            index,
            step,
            remaining: self.files.len() - 1,
            due,
            reload: step == 0,
        });
    }
    /// Changes to a preset by its place in `files`. False when it is
    /// already there.
    pub fn go_to(&mut self, index: usize, time: f32) -> bool {
        if index >= self.files.len() {
            return false;
        }
        if index == self.current.index {
            // It stays: whatever was on its way is not wanted any more.
            self.request = None;
            self.prepared = None;
            self.schedule(time);
            return false;
        }
        if self.prepared.as_ref().is_some_and(|s| s.index != index) {
            self.prepared = None;
        }
        self.request = Some(Request {
            index,
            step: 1,
            remaining: self.files.len() - 1,
            due: time,
            reload: false,
        });
        true
    }
    pub fn toggle_auto(&mut self, time: f32) {
        self.options.auto = !self.options.auto;
        self.request = None;
        self.prepared = None;
        self.schedule(time);
    }
    pub fn toggle_sync(&mut self) {
        self.options.sync = !self.options.sync;
    }
    fn load(&mut self, time: f32) {
        if self.loading {
            match self.rx.try_recv() {
                Ok((index, result)) => {
                    self.loading = false;
                    if let Some(mut req) = self.request.take() {
                        if index == req.index {
                            match result {
                                Ok(mut scene) => {
                                    scene.renderer.set_track(&self.track);
                                    self.prepared = Some(scene)
                                }
                                Err(e) => {
                                    self.messages
                                        .push(format!("{}: {e:#}", self.files[index].display()));
                                    if req.reload {
                                        self.schedule(time);
                                        return;
                                    }
                                    if req.remaining <= 1 {
                                        self.options.auto = false;
                                        return;
                                    }
                                    req.remaining -= 1;
                                    req.index = self.offset(index, req.step);
                                }
                            }
                        }
                        self.request = Some(req);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.messages.push("Preset loader stopped".into());
                    self.loading = false;
                    self.request = None;
                    self.options.auto = false;
                    return;
                }
            }
        }
        if self.prepared.is_none() {
            if let Some(req) = &self.request {
                self.loading = self
                    .tx
                    .send(Load {
                        index: req.index,
                        path: self.files[req.index].clone(),
                    })
                    .is_ok();
            }
        }
    }
    /// `time` is the host's clock in seconds, and `view` has the format given to `open`.
    pub fn draw(
        &mut self,
        d: &Device,
        q: &wgpu::Queue,
        view: &wgpu::TextureView,
        size: [u32; 2],
        time: f32,
        sound: &Frame,
    ) {
        let bands = &sound.bands;
        let (position, (fps, scale)) = (self.position, self.overlay);
        self.load(time);
        let before = self.detector.clone();
        let beat = self.detector.update(time, bands);
        if let Some(req) = &self.request {
            if self.prepared.is_some()
                && (req.reload || ready(time, req.due, self.options.sync, beat))
            {
                let mut next = self.prepared.take().unwrap();
                next.renderer.seed_beat_detector(&before);
                next.renderer
                    .set_preset_timing(60., self.options.interval)
                    .expect("validated interval");
                self.request = None;
                self.current = next;
                self.schedule(time);
            }
        }
        let playing = self.playing;
        let current = &mut self.current.renderer;
        current.set_fps_overlay(fps, scale);
        current.set_track_position(position);
        current.set_playing(playing);
        match &sound.stereo {
            Some(st) => current.set_stereo_waveform(&sound.pcm, st),
            None => current.set_waveform(&sound.pcm),
        }
        current.draw(d, q, view, size, time, bands);
    }
}

#[test]
fn sync_deadline() {
    assert!(!ready(1.9, 2., true, true));
    assert!(!ready(2., 2., true, false));
    assert!(ready(2., 2., true, true));
    assert!(ready(4., 2., true, false));
    assert!(ready(2., 2., false, false));
}
#[test]
fn folders_and_files_are_found() {
    let dir = std::env::temp_dir().join(format!("belviz-folder-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    let all = Default::default();
    let empty = discover(&dir, &all).unwrap_err().to_string();
    assert!(empty.contains("no presets in"), "{empty}");
    for name in ["b.belviz", "a.milk", "b.milk", "c.txt", "assets/d.belviz"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    let names = |path: &Path| {
        let (files, index) = discover(path, &all).unwrap();
        let names: Vec<_> = files
            .iter()
            .map(|f| f.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        (names.join(" "), index)
    };
    assert_eq!(names(&dir), ("a.milk b.belviz".into(), 0));
    assert_eq!(names(&dir.join("b.belviz")), ("a.milk b.belviz".into(), 1));
    assert_eq!(names(&dir.join("b.milk")), ("a.milk b.milk".into(), 1));
    assert!(discover(&dir.join("missing"), &all).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
