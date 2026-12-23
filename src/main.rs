mod audio;
use anyhow::{Context, Result};
use belviz::playlist::{self, Playlist};
use std::{sync::Arc, time::Instant};
use winit::{
    event::{Event, WindowEvent},
    event_loop::EventLoop,
    keyboard::{Key, NamedKey},
    window::Window,
};

#[allow(deprecated)]
fn main() -> Result<()> {
    let mut path = "presets/aurora.belviz".to_owned();
    let mut music = None;
    let mut options = playlist::Options::default();
    let mut smoke_frames = 30u64;
    let mut smoke = false;
    let mut mute = false;
    let mut import = None;
    let mut export = None;
    let mut output = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--effects" => {
                for effect in belviz::effects::EFFECTS {
                    println!("{} - {} (color {})", effect.name, effect.help, effect.color);
                    for p in effect.all_params() {
                        println!("  {:<11} {:<5} {}..{}  {}", p.name, p.default, p.min, p.max, p.help);
                    }
                }
                return Ok(());
            }
            "--export-effect" => export = Some(args.next().context("missing effect name")?),
            "--import" => import = Some(args.next().context("missing .milk file")?),
            "--output" => output = Some(args.next().context("missing .belviz path")?),
            "--preset" => path = args.next().context("missing preset")?,
            "--audio" => music = Some(args.next().context("missing audio")?),
            "--filter"=>options.filter.0.push(args.next().context("missing filter")?),
            "--auto"=>options.auto=true,
            "--beat-sync"=>options.sync=true,
            "--interval"=>options.interval=args.next().context("missing interval")?.parse()?,
            "--smoke-frames"=>{smoke=true;smoke_frames=args.next().context("missing frame count")?.parse()?;},
            "--smoke" => smoke = true,
            "--mute" => mute = true,
            _ => anyhow::bail!("belviz [--preset FILE|FOLDER] [--audio FILE|FOLDER] [--auto] [--filter RULE] [--interval SECONDS] [--beat-sync] [--mute] [--smoke] | --import FILE.milk [--output FILE.belviz] | --effects | --export-effect NAME [--output FILE.wgsl]"),
        }
    }
    if let Some(name) = export {
        let effect = belviz::effects::find(&name)?;
        let dest = output.unwrap_or_else(|| format!("{name}.wgsl"));
        // create_new: never replace a shader that may have been edited.
        std::fs::File::create_new(&dest)
            .and_then(|mut f| std::io::Write::write_all(&mut f, effect.shader.as_bytes()))
            .with_context(|| format!("cannot create {dest}"))?;
        println!("{dest}");
        return Ok(());
    }
    if let Some(file) = import {
        use std::path::Path;
        let src = Path::new(&file);
        let dest = output
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| src.with_extension("belviz"));
        anyhow::ensure!(
            dest.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("belviz")),
            "output must end in .belviz"
        );
        anyhow::ensure!(
            !dest.exists(),
            "Cannot create {} (existing files are preserved)",
            dest.display()
        );
        let (doc, mut warnings) = belviz::Document::open(&file)?;
        let (_, compile_warnings) = doc.compile_report()?;
        warnings.extend(compile_warnings);
        for warning in warnings {
            eprintln!("{warning}");
        }
        doc.save(dest.to_str().context("non-UTF-8 output path")?)?;
        println!("{}", dest.display());
        return Ok(());
    }
    anyhow::ensure!(
        output.is_none(),
        "--output requires --import or --export-effect"
    );
    anyhow::ensure!(
        options.interval.is_finite() && options.interval > 0. && smoke_frames > 0,
        "expected interval > 0 and a positive frame count"
    );
    // The songs of a folder play one after another.
    let mut songs = music.into_iter().collect::<Vec<_>>();
    if let Some(folder) = songs.first().filter(|m| std::path::Path::new(m).is_dir()) {
        let files = std::fs::read_dir(folder)?.flatten().map(|f| f.path());
        let mut found: Vec<String> = files
            .filter(|f| {
                let ext = f.extension().unwrap_or_default().to_ascii_lowercase();
                ["mp3", "flac", "wav", "ogg"].iter().any(|e| ext == *e)
            })
            .map(|f| f.to_string_lossy().into_owned())
            .collect();
        found.sort();
        anyhow::ensure!(!found.is_empty(), "no songs in {folder}");
        songs = found;
    }
    let (mut song, mut skip) = (0, false);
    let music = songs.first().cloned();
    let events = EventLoop::new()?;
    let win = Arc::new(
        events.create_window(
            Window::default_attributes()
                .with_title("BelViz")
                .with_inner_size(winit::dpi::LogicalSize::new(960, 540)),
        )?,
    );
    let instance = wgpu::Instance::default();
    let surface = instance.create_surface(win.clone())?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    }))
    .context("No GPU")?;
    eprintln!("{:?}", adapter.get_info());
    let (d, q) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            required_features: belviz::fast_features(&adapter),
            ..Default::default()
        },
        None,
    ))?;
    let size = win.inner_size();
    let mut cfg = surface
        .get_default_config(&adapter, size.width.max(1), size.height.max(1))
        .context("No surface format")?;
    surface.configure(&d, &cfg);
    let d = Arc::new(d);
    let track = music
        .as_deref()
        .map(belviz::Track::from_file)
        .unwrap_or_default();
    if smoke && music.is_some() {
        eprintln!(
            "Track: {} / {} / {} | duration {:?}s | cover {:?}",
            track.title,
            track.artist,
            track.album,
            track.duration,
            track.cover.as_ref().map(|img| img.dimensions())
        );
    }
    let mut list = Playlist::open(&path, d.clone(), cfg.format, options)?;
    list.set_track(track);
    let mut player = music.as_deref().map(audio::Player::open).transpose()?;
    // The picture still follows the sound: it is read before the volume.
    if let Some(p) = player.as_ref().filter(|_| mute) {
        p.sink.set_volume(0.);
    }
    let start = Instant::now();
    let mut sound = belviz::sound::Frame::default();
    let mut title = String::new();
    let mut frames = 0u64;
    let mut show_fps = true;
    let mut measured = None;
    let mut fps_start = None;
    events.run(move |event, el| {
        if matches!(event, Event::AboutToWait) {
            win.request_redraw();
        }
        if let Event::WindowEvent { event, .. } = event {
            match event {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::Resized(s) if s.width * s.height > 0 => {
                    cfg.width = s.width;
                    cfg.height = s.height;
                    surface.configure(&d, &cfg);
                    win.request_redraw();
                }
                WindowEvent::KeyboardInput { event, .. }
                    if event.state.is_pressed() && !event.repeat =>
                {
                    match event.logical_key.as_ref() {
                        Key::Named(NamedKey::Escape) => el.exit(),
                        Key::Named(NamedKey::Space) => {
                            if let Some(p) = &player {
                                if p.sink.is_paused() {
                                    p.sink.play()
                                } else {
                                    p.sink.pause()
                                }
                            }
                        }
                        Key::Character("m") => {
                            if let Some(p) = &player {
                                p.sink.set_volume(if p.sink.volume() > 0. { 0. } else { 1. });
                            }
                        }
                        Key::Character("n") => skip = songs.len() > 1,
                        Key::Character("f") => show_fps = !show_fps,
                        Key::Character("r") => list.select(0, 0.),
                        Key::Character("a") => list.toggle_auto(start.elapsed().as_secs_f32()),
                        Key::Character("b") => list.toggle_sync(),
                        Key::Named(NamedKey::ArrowRight) => {
                            list.select(1, start.elapsed().as_secs_f32())
                        }
                        Key::Named(NamedKey::ArrowLeft) => {
                            list.select(-1, start.elapsed().as_secs_f32())
                        }
                        _ => (),
                    }
                }
                WindowEvent::RedrawRequested => {
                    if win.inner_size().width == 0 || win.inner_size().height == 0 {
                        return;
                    }
                    win.request_redraw();
                    let t = start.elapsed().as_secs_f32();
                    if songs.len() > 1 && player.as_ref().is_some_and(|p| p.sink.empty()) {
                        skip = true;
                    }
                    if std::mem::take(&mut skip) {
                        song = (song + 1) % songs.len();
                        match audio::Player::open(&songs[song]) {
                            Ok(next) => {
                                next.sink
                                    .set_volume(player.as_ref().map_or(1., |p| p.sink.volume()));
                                player = Some(next);
                                list.set_track(belviz::Track::from_file(&songs[song]));
                            }
                            Err(e) => eprintln!("{}: {e:#}", songs[song]),
                        }
                    }
                    if let Some(p) = &player {
                        let levels = if let Some(block) = p.latest() {
                            sound.pcm = block.pcm;
                            sound.stereo = block.stereo;
                            block.bands
                        } else {
                            if p.sink.empty() || p.sink.is_paused() {
                                sound.pcm.fill(0.);
                                sound.stereo = None;
                            }
                            [0.; 64]
                        };
                        for i in 0..64 {
                            sound.bands[i] = levels[i].max(sound.bands[i] * 0.945);
                        }
                    } else {
                        belviz::sound::synthetic(t, &mut sound.pcm, &mut sound.bands);
                    }
                    match surface.get_current_texture() {
                        Ok(frame) => {
                            let view = frame.texture.create_view(&Default::default());
                            if let Some(p) = &player {
                                list.set_track_position(p.sink.get_pos().as_secs());
                                list.set_playing(!p.sink.is_paused() && !p.sink.empty());
                            }
                            list.set_fps_overlay(measured.filter(|_| show_fps), win.scale_factor());
                            list.draw(&d, &q, &view, [cfg.width, cfg.height], t, &sound);
                            for message in list.take_messages() {
                                eprintln!("{message}");
                            }
                            let now_playing = window_title(&list);
                            if title != now_playing {
                                title = now_playing;
                                win.set_title(&title);
                                eprintln!("{title}");
                            }
                            frame.present();
                            let now = Instant::now();
                            let (since, base) = *fps_start.get_or_insert((now, frames + 1));
                            frames += 1;
                            let elapsed = now.duration_since(since).as_secs_f64();
                            if elapsed >= 0.5 || (smoke && frames == 15) {
                                let fps = (frames - base) as f64 / elapsed;
                                measured = Some(fps as f32);
                                win.set_title(&format!("{title} • {fps:.1} FPS"));
                                if smoke {
                                    eprintln!("{fps:.1} FPS");
                                }
                                fps_start = Some((now, frames));
                            }
                            if smoke && frames == smoke_frames {
                                d.poll(wgpu::Maintain::Wait);
                                eprintln!("Presented {frames} frames");
                                el.exit();
                            }
                        }
                        Err(wgpu::SurfaceError::OutOfMemory) => el.exit(),
                        Err(wgpu::SurfaceError::Timeout) => (),
                        Err(_) => surface.configure(&d, &cfg),
                    }
                }
                _ => (),
            }
        }
    })?;
    Ok(())
}
fn window_title(list: &Playlist) -> String {
    let mut title = format!("BelViz • {}", list.title());
    if list.is_auto() {
        title.push_str(" • Auto");
    }
    if list.is_synced() {
        title.push_str(" • Beat");
    }
    title
}
