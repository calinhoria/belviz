//! Render a preset offscreen: PRESET AUDIO|-|silence OUTPUT_PREFIX [--at 2,5] [--size 1920x1080]
//! [--start SECONDS] [--video SECONDS] [--time FRAMES]. AUDIO is decoded with ffmpeg; `-` uses a
//! synthetic beat. [--title T] [--artist A] [--duration SECONDS] [--position SECONDS] give it a song that
//! goes on from that position; [--pause SECONDS] stops it, and its sound, then.
//! [--cover FILE] is its cover; [--next SECONDS] [--next-cover FILE] goes on to another song.
use anyhow::{ensure, Context, Result};
use belviz::{Preset, Renderer, Stereo, Track};
use std::{
    io::Write,
    process::{Command, Stdio},
    time::Instant,
};
use wgpu::*;
const RATE: usize = 48000;

fn music(source: &str, start: f32, seconds: f32) -> Result<Vec<f32>> {
    let count = (seconds * RATE as f32) as usize;
    if source == "silence" {
        return Ok(vec![0.; count * 2]);
    }
    if source == "-" {
        return Ok((0..count)
            .flat_map(|i| {
                let t = i as f32 / RATE as f32;
                let kick = (t % 0.5 * 2. * 3.14159 * 55.).sin() * (-(t % 0.5) * 9.).exp() * 0.8;
                let lead = (t * 6.2832 * 440.).sin() * 0.08 + (t * 6.2832 * 3100.).sin() * 0.03;
                [kick + lead, kick + lead * 0.8]
            })
            .collect());
    }
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-ss", &start.to_string()])
        .args(["-t", &seconds.to_string(), "-i", source])
        .args(["-f", "f32le", "-ac", "2", "-ar", "48000", "-"])
        .output()
        .context("ffmpeg")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out
        .stdout
        .chunks_exact(4)
        .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
        .collect())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(args.len() >= 3, "expected PRESET AUDIO|-|silence OUTPUT");
    let (mut at, mut size, mut start, mut video, mut timing) =
        (vec![3f32], [1920u32, 1080u32], 30f32, 0f32, 0usize);
    let (mut track, mut position, mut pause) = (Track::default(), 0f32, f32::MAX);
    let (mut next, mut change) = (Track::default(), f32::MAX);
    for pair in args[3..].chunks(2) {
        let value = pair.get(1).context("missing option value")?;
        match pair[0].as_str() {
            "--at" => at = value.split(',').map(str::parse).collect::<Result<_, _>>()?,
            "--size" => {
                let (w, h) = value.split_once('x').context("expected WxH")?;
                size = [w.parse()?, h.parse()?];
            }
            "--title" => track.title = value.clone(),
            "--artist" => track.artist = value.clone(),
            "--cover" => track.set_cover(&std::fs::read(value)?)?,
            "--next-cover" => next.set_cover(&std::fs::read(value)?)?,
            "--next" => change = value.parse()?,
            "--duration" => track.duration = Some(value.parse()?),
            "--position" => position = value.parse()?,
            "--pause" => pause = value.parse()?,
            "--start" => start = value.parse()?,
            "--video" => video = value.parse()?,
            "--time" => timing = value.parse()?,
            other => anyhow::bail!("unknown option {other}"),
        }
    }
    let seconds = at.iter().copied().fold(video, f32::max) + 0.1;
    let frames = timing.max((seconds * 60.) as usize);
    let pcm = music(&args[1], start, frames as f32 / 60. + 0.1)?;
    let adapter =
        pollster::block_on(Instance::default().request_adapter(&Default::default())).unwrap();
    let (d, q) = pollster::block_on(adapter.request_device(&Default::default(), None))?;
    let format = TextureFormat::Rgba8UnormSrgb;
    let extent = Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    };
    let tex = d.create_texture(&TextureDescriptor {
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
    let stride = (size[0] * 4).next_multiple_of(256);
    let buf = d.create_buffer(&BufferDescriptor {
        label: None,
        size: (stride * size[1]) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let pixels = || {
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            ImageCopyBuffer {
                buffer: &buf,
                layout: ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            extent,
        );
        q.submit([enc.finish()]);
        buf.slice(..).map_async(MapMode::Read, |v| v.unwrap());
        d.poll(Maintain::Wait);
        let data: Vec<u8> = buf
            .slice(..)
            .get_mapped_range()
            .chunks(stride as usize)
            .flat_map(|row| &row[..size[0] as usize * 4])
            .copied()
            .collect();
        buf.unmap();
        data
    };
    let mut renderer = pollster::block_on(Renderer::new(&d, format, &Preset::load(&args[0])?))?;
    renderer.set_track(&track);
    let mut encoder = (video > 0.)
        .then(|| {
            Command::new("ffmpeg")
                .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"])
                .args(["-s", &format!("{}x{}", size[0], size[1])])
                .args(["-r", "60", "-i", "-"])
                .args(["-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p"])
                .arg(format!("{}.mp4", args[2]))
                .stdin(Stdio::piped())
                .spawn()
        })
        .transpose()?;
    let mut fft = belviz::sound::analyzer(RATE as u32);
    let mut stereo = Stereo {
        pcm: [[0.; 2048]; 2],
        bands: [[0.; 64]; 2],
    };
    let mut times = Vec::new();
    let mut cpu = Vec::new();
    for frame in 0..frames {
        let now = frame as f32 / 60.;
        if now >= change {
            change = f32::MAX;
            next.title = "The Next Song".into();
            next.artist = track.artist.clone();
            next.duration = Some(200);
            position = -now;
            renderer.set_track(&next);
        }
        renderer.set_track_position((position + now.min(pause)) as u64);
        renderer.set_playing(now < pause);
        let chunk = pcm.chunks_exact(1600).nth(frame).filter(|_| now < pause);
        for ch in 0..2 {
            let x = &mut stereo.pcm[ch];
            x.copy_within(800.., 0);
            for (i, dst) in x[1248..].iter_mut().enumerate() {
                *dst = chunk.map_or(0., |c| c[2 * i + ch]);
            }
            stereo.bands[ch] = fft(*x);
        }
        let mono = std::array::from_fn(|j| (stereo.pcm[0][j] + stereo.pcm[1][j]) * 0.5);
        renderer.set_stereo_waveform(&mono, &stereo);
        let begin = Instant::now();
        renderer.draw(&d, &q, &view, size, frame as f32 / 60., &fft(mono));
        if timing > 0 {
            cpu.push(begin.elapsed().as_secs_f64() * 1000.);
            d.poll(Maintain::Wait);
            times.push(begin.elapsed().as_secs_f64() * 1000.);
        }
        for t in at.iter().filter(|t| (**t * 60.) as usize == frame) {
            let file = format!("{}-{t}.png", args[2]);
            image::save_buffer(
                &file,
                &pixels(),
                size[0],
                size[1],
                image::ExtendedColorType::Rgba8,
            )?;
            println!("{file}");
        }
        if let Some(child) = encoder.as_mut().filter(|_| (frame as f32) < video * 60.) {
            child.stdin.as_mut().unwrap().write_all(&pixels())?;
        }
    }
    if let Some(mut child) = encoder {
        drop(child.stdin.take());
        ensure!(child.wait()?.success(), "ffmpeg failed");
        println!("{}.mp4", args[2]);
    }
    if timing > 0 {
        for t in [&mut times, &mut cpu] {
            t.drain(..t.len().min(30));
            t.sort_by(f64::total_cmp);
        }
        println!(
            "median {:.2} ms, p95 {:.2} ms per frame (CPU median {:.2} ms, p95 {:.2} ms)",
            times[times.len() / 2],
            times[times.len() * 95 / 100],
            cpu[cpu.len() / 2],
            cpu[cpu.len() * 95 / 100]
        );
    }
    Ok(())
}
