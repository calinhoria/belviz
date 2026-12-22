//! The render thread: draws the preset, plays the song and reports back.
use crate::{audio, canvas};
use anyhow::{Context, Result};
use belviz::{live::Outline, Preset, Renderer, Track};
use serde::Serialize;
use std::{
    sync::{
        mpsc::{Receiver, Sender, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

pub enum Message {
    /// Draw this preset. `rebuild` when a file it uses changed.
    Preset {
        preset: Box<Preset>,
        rebuild: bool,
        cover: bool,
    },
    Song(Option<Box<(String, Track)>>),
    Play(bool),
    Seek(f32),
    Volume(f32),
    /// Height in pixels the preset is drawn at; None for the size on screen.
    Height(Option<u32>),
}
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    /// Where components are, in pixels of a picture of this size.
    Outlines {
        size: [u32; 2],
        outlines: Vec<Outline>,
    },
    Stats {
        fps: f32,
        ms: f32,
        size: [u32; 2],
    },
    /// The preset that could not be drawn, or None once it works again.
    Problem {
        message: Option<String>,
    },
    Song {
        title: String,
        artist: String,
        duration: Option<u64>,
        position: f32,
        playing: bool,
        open: bool,
    },
}
type Built = Result<Box<Renderer>, String>;

fn demo_track(cover: bool) -> Track {
    let mut track = Track {
        title: "Song title".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        genre: "Genre".into(),
        year: Some(2026),
        number: Some(1),
        duration: Some(185),
        cover: None,
    };
    if cover {
        // A quiet gradient that is clearly a stand-in.
        let side = 512;
        let picture = image::RgbaImage::from_fn(side, side, |x, y| {
            let (u, v) = (x as f32 / side as f32, y as f32 / side as f32);
            let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
            let ring = (1. - ((d - 0.25).abs() * 60.).min(1.)) * 60.;
            let c = |a: f32, b: f32| (a + b * (u + v) * 0.5 + ring).min(255.) as u8;
            image::Rgba([c(62., 60.), c(66., 50.), c(82., 70.), 255])
        });
        track.cover = Some(Arc::new(picture));
    }
    track
}

struct Song {
    path: String,
    track: Track,
    player: audio::Player,
}
pub struct Engine {
    pub device: Arc<wgpu::Device>,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub size: canvas::Size,
}
impl Engine {
    pub fn new(
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        size: canvas::Size,
    ) -> Result<Self> {
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                required_features: belviz::fast_features(adapter),
                ..Default::default()
            },
            None,
        ))?;
        let config = surface
            .get_default_config(adapter, 16, 16)
            .context("No surface format")?;
        Ok(Self {
            device: Arc::new(device),
            queue,
            surface,
            config,
            size,
        })
    }
    fn build(&self, preset: Box<Preset>, done: Sender<Built>) {
        let (device, format) = (self.device.clone(), self.config.format);
        std::thread::spawn(move || {
            let made = pollster::block_on(Renderer::new(&device, format, &preset));
            let _ = done.send(made.map(Box::new).map_err(|e| format!("{e:#}")));
        });
    }

    pub fn run(mut self, rx: Receiver<Message>, emit: impl Fn(Event)) {
        let (built_tx, built_rx) = std::sync::mpsc::channel::<Built>();
        let mut renderer: Option<Box<Renderer>> = None;
        // At most one build runs; while it does, only the newest edit waits.
        let mut building = false;
        let mut waiting: Option<Box<Preset>> = None;
        let mut latest_is_drawn = true;
        let mut problem: Option<String> = None;
        let mut song: Option<Song> = None;
        let (mut volume, mut cover, mut height) = (1f32, false, Some(1080u32));
        let mut track = demo_track(false);
        let mut configured = [0u32; 2];
        let start = Instant::now();
        let (mut pcm, mut stereo, mut bands) = ([0.; 2048], None, [0f32; 64]);
        let (mut frames, mut since, mut ms) = (0u32, Instant::now(), 0f32);
        let mut reported: Vec<Outline> = vec![];
        let mut last_outlines = Instant::now();
        loop {
            loop {
                let message = match rx.try_recv() {
                    Ok(m) => m,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                };
                match message {
                    Message::Preset {
                        preset,
                        rebuild,
                        cover: needs,
                    } => {
                        if needs != cover {
                            cover = needs;
                            if song.is_none() {
                                track = demo_track(cover);
                                if let Some(r) = &mut renderer {
                                    r.set_track(&track);
                                }
                            }
                        }
                        let updated = !rebuild
                            && !building
                            && latest_is_drawn
                            && renderer.as_mut().is_some_and(|r| r.update(&preset));
                        if updated {
                            continue;
                        }
                        latest_is_drawn = false;
                        if building {
                            waiting = Some(preset);
                        } else {
                            building = true;
                            self.build(preset, built_tx.clone());
                        }
                    }
                    Message::Song(next) => {
                        song = None;
                        stereo = None;
                        if let Some(next) = next {
                            let (path, t) = *next;
                            match audio::Player::open(&path) {
                                Ok(player) => {
                                    player.sink.set_volume(volume);
                                    song = Some(Song {
                                        path,
                                        track: t,
                                        player,
                                    });
                                }
                                Err(e) => emit(Event::Problem {
                                    message: Some(format!("Cannot play this song: {e:#}")),
                                }),
                            }
                        }
                        track = song
                            .as_ref()
                            .map_or_else(|| demo_track(cover), |s| s.track.clone());
                        if let Some(r) = &mut renderer {
                            r.set_track(&track);
                        }
                        emit(song_event(song.as_ref()));
                    }
                    Message::Play(on) => {
                        if let Some(s) = &song {
                            if on {
                                s.player.sink.play()
                            } else {
                                s.player.sink.pause()
                            }
                            emit(song_event(Some(s)));
                        }
                    }
                    Message::Seek(to) => {
                        if let Some(s) = &mut song {
                            if let Err(e) = s.seek(to, volume) {
                                eprintln!("seek: {e:#}");
                            }
                            emit(song_event(Some(s)));
                        }
                    }
                    Message::Volume(v) => {
                        volume = v.clamp(0., 1.);
                        if let Some(s) = &song {
                            s.player.sink.set_volume(volume);
                        }
                    }
                    Message::Height(h) => height = h,
                }
            }
            if let Ok(result) = built_rx.try_recv() {
                building = false;
                if let Some(next) = waiting.take() {
                    // Already out of date; draw it only if it is all there is.
                    building = true;
                    self.build(next, built_tx.clone());
                } else {
                    latest_is_drawn = result.is_ok();
                }
                let message = match result {
                    Ok(mut new) => {
                        new.set_track(&track);
                        if let Some(old) = &mut renderer {
                            new.inherit(old);
                        }
                        renderer = Some(new);
                        None
                    }
                    Err(e) => Some(e),
                };
                if !building && message != problem {
                    problem = message;
                    emit(Event::Problem {
                        message: problem.clone(),
                    });
                }
            }
            if let Some(s) = &mut song {
                if s.player.sink.empty() {
                    // Start over, so there is always something to design with.
                    if let Err(e) = s.restart(0., volume, true) {
                        eprintln!("restart: {e:#}");
                        song = None;
                    }
                    emit(song_event(song.as_ref()));
                }
            }
            let shown = *self.size.lock().unwrap();
            let Some(r) = renderer.as_mut().filter(|_| !shown.contains(&0)) else {
                std::thread::sleep(Duration::from_millis(8));
                continue;
            };
            let want = match height {
                Some(h) => [
                    (h as f32 * shown[0] as f32 / shown[1] as f32)
                        .round()
                        .clamp(1., 8192.) as u32,
                    h,
                ],
                None => shown,
            };
            if want != configured {
                [self.config.width, self.config.height] = want;
                self.surface.configure(&self.device, &self.config);
                configured = want;
            }
            let frame = match self.surface.get_current_texture() {
                Ok(frame) => frame,
                Err(_) => {
                    self.surface.configure(&self.device, &self.config);
                    std::thread::sleep(Duration::from_millis(8));
                    continue;
                }
            };
            let t = start.elapsed().as_secs_f32();
            if let Some(s) = &song {
                let levels = if let Some(block) = s.player.latest() {
                    pcm = block.pcm;
                    stereo = block.stereo;
                    block.bands
                } else {
                    if s.player.sink.is_paused() {
                        pcm.fill(0.);
                        stereo = None;
                    }
                    [0.; 64]
                };
                for (band, level) in bands.iter_mut().zip(levels) {
                    *band = level.max(*band * 0.945);
                }
                r.set_track_position(s.player.sink.get_pos().as_secs());
            } else {
                belviz::sound::synthetic(t, &mut pcm, &mut bands);
                r.set_track_position(t as u64 % 185);
            }
            match &stereo {
                Some(stereo) => r.set_stereo_waveform(&pcm, stereo),
                None => r.set_waveform(&pcm),
            }
            let drawing = Instant::now();
            r.draw(
                &self.device,
                &self.queue,
                &frame.texture.create_view(&Default::default()),
                want,
                t,
                &bands,
            );
            frames += 1;
            if frames % 30 == 15 {
                // Waiting for the GPU costs time, so measure only sometimes.
                self.device.poll(wgpu::Maintain::Wait);
                ms = drawing.elapsed().as_secs_f32() * 1000.;
            }
            frame.present();
            if last_outlines.elapsed() > Duration::from_millis(30) {
                last_outlines = Instant::now();
                let outlines = r.outlines();
                if moved(&reported, &outlines) {
                    reported.clone_from(&outlines);
                    emit(Event::Outlines {
                        size: want,
                        outlines,
                    });
                }
            }
            let elapsed = since.elapsed().as_secs_f32();
            if elapsed >= 0.5 {
                emit(Event::Stats {
                    fps: frames as f32 / elapsed,
                    ms,
                    size: want,
                });
                if song.is_some() {
                    emit(song_event(song.as_ref()));
                }
                (frames, since) = (0, Instant::now());
            }
        }
    }
}
impl Song {
    fn seek(&mut self, to: f32, volume: f32) -> Result<()> {
        let to = to.max(0.).min(
            self.track
                .duration
                .map_or(f32::MAX, |d| d as f32 - 0.5)
                .max(0.),
        );
        let playing = !self.player.sink.is_paused();
        match self.player.sink.try_seek(Duration::from_secs_f32(to)) {
            Ok(()) => Ok(()),
            // Some formats only seek forwards: open the file again.
            Err(_) => self.restart(to, volume, playing),
        }
    }
    fn restart(&mut self, at: f32, volume: f32, play: bool) -> Result<()> {
        let player = audio::Player::open(&self.path)?;
        player.sink.set_volume(volume);
        if at > 0. {
            let _ = player.sink.try_seek(Duration::from_secs_f32(at));
        }
        if !play {
            player.sink.pause();
        }
        self.player = player;
        Ok(())
    }
}
fn song_event(song: Option<&Song>) -> Event {
    match song {
        None => Event::Song {
            title: String::new(),
            artist: String::new(),
            duration: None,
            position: 0.,
            playing: false,
            open: false,
        },
        Some(s) => Event::Song {
            title: s.track.title.clone(),
            artist: s.track.artist.clone(),
            duration: s.track.duration,
            position: s.player.sink.get_pos().as_secs_f32(),
            playing: !s.player.sink.is_paused(),
            open: true,
        },
    }
}
/// Ignore movement too small to see.
fn moved(a: &[Outline], b: &[Outline]) -> bool {
    a.len() != b.len()
        || a.iter().zip(b).any(|(a, b)| {
            a.component != b.component
                || (0..2).any(|k| {
                    (a.center[k] - b.center[k]).abs() > 0.0005 || (a.size[k] - b.size[k]).abs() > 1.
                })
                || (a.rotation - b.rotation).abs() > 0.002
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Needs an audio device and ffmpeg, so it is not part of the normal run.
    #[test]
    #[ignore = "requires an audio device and ffmpeg"]
    fn seeking_both_ways() {
        let file = std::env::temp_dir().join(format!("belviz-seek-{}.mp3", std::process::id()));
        let made = std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=440:duration=30",
            ])
            .arg(&file)
            .status()
            .unwrap();
        assert!(made.success());
        let path = file.to_str().unwrap().to_owned();
        let mut song = Song {
            track: Track::from_file(&path),
            player: audio::Player::open(&path).unwrap(),
            path,
        };
        song.player.sink.set_volume(0.);
        for to in [20f32, 5., 12., 0.] {
            song.seek(to, 0.).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            let at = song.player.sink.get_pos().as_secs_f32();
            assert!((at - to - 0.3).abs() < 0.4, "wanted {to}, at {at}");
            assert!(song.player.latest().is_some(), "no sound analysed at {to}");
        }
        song.player.sink.pause();
        song.seek(8., 0.).unwrap();
        assert!(song.player.sink.is_paused());
    }
}
