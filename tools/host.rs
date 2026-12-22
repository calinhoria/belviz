//! How another program uses BelViz: it plays the music itself, hands over the samples
//! and gets pictures from a folder of presets. FOLDER OUTPUT_PREFIX
//! Runs without any sound output: cargo run --no-default-features --example host
use anyhow::{Context, Result};
use belviz::{
    playlist::{Options, Playlist},
    sound::Sound,
    Track,
};
use std::sync::Arc;
use wgpu::*;
const SIZE: [u32; 2] = [1280, 720];

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().context("expected FOLDER OUTPUT_PREFIX")?;
    let output = args.next().context("expected FOLDER OUTPUT_PREFIX")?;
    let adapter = pollster::block_on(Instance::default().request_adapter(&Default::default()))
        .context("No GPU")?;
    let (d, q) = pollster::block_on(adapter.request_device(&Default::default(), None))?;
    let d = Arc::new(d);
    let format = TextureFormat::Rgba8UnormSrgb;
    let extent = Extent3d {
        width: SIZE[0],
        height: SIZE[1],
        depth_or_array_layers: 1,
    };
    let target = d.create_texture(&TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());

    let mut list = Playlist::open(&folder, d.clone(), format, Options::default())?;
    let mut sound = Sound::new(48000);
    let mut time = 0f32;
    for (song, hz) in [("First song", 110.), ("Second song", 220.)] {
        list.set_track(Track {
            title: song.into(),
            artist: "Host".into(),
            ..Default::default()
        });
        let begin = time;
        let mut shown = list.index();
        if begin > 0. {
            list.select(1, time);
        }
        // Until the next preset has come and settled, at most 20 seconds.
        let mut settled = time;
        while time - settled < 1.5 && time - begin < 20. {
            // A real host pushes what its audio player is about to play.
            let pcm: Vec<f32> = (0..800)
                .map(|i| time + i as f32 / 48000.)
                .flat_map(|t| {
                    let beat = (-(t % 0.5) * 8.).exp();
                    let v = 0.6 * beat * (t * hz * std::f32::consts::TAU).sin();
                    [v, v]
                })
                .collect();
            sound.push(&pcm, 2);
            list.set_track_position((time - begin) as u64);
            list.draw(&d, &q, &view, SIZE, time, sound.frame(time));
            d.poll(Maintain::Wait);
            for message in list.take_messages() {
                eprintln!("{message}");
            }
            time += 1. / 60.;
            if begin > 0. && list.index() == shown && list.files().len() > 1 {
                settled = time;
                // Loading takes real time, and this loop runs faster than that.
                std::thread::sleep(std::time::Duration::from_millis(5));
            } else {
                shown = usize::MAX;
            }
        }
        let file = format!("{output}-{}.png", list.index());
        save(&d, &q, &target, extent, &file)?;
        println!("{song}: {} -> {file}", list.title());
    }
    Ok(())
}
fn save(d: &Device, q: &Queue, target: &Texture, extent: Extent3d, file: &str) -> Result<()> {
    let stride = extent.width * 4;
    let buffer = d.create_buffer(&BufferDescriptor {
        label: None,
        size: (stride * extent.height) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = d.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        ImageCopyBuffer {
            buffer: &buffer,
            layout: ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        extent,
    );
    q.submit([enc.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |v| v.unwrap());
    d.poll(Maintain::Wait);
    let pixels = buffer.slice(..).get_mapped_range().to_vec();
    image::save_buffer(
        file,
        &pixels,
        extent.width,
        extent.height,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(())
}
