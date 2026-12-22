//! Offscreen comparison harness. Pass PRESET PCM_FILE RGBA_FILE (or - for timing).
use belviz::{Preset, Renderer, Stereo};
use std::{io::Write, time::Instant};
use wgpu::*;
const W: u32 = 640;
const H: u32 = 360;
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "expected preset, PCM and output");
    let bytes = std::fs::read(&args[2])?;
    anyhow::ensure!(
        bytes.len() == 360 * 1600 * 4,
        "expected 6s stereo float PCM at 48 kHz"
    );
    let music: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
        .collect();
    let mut out = if args[3] == "-" {
        None
    } else {
        Some(std::fs::File::create(&args[3])?)
    };
    let adapter =
        pollster::block_on(Instance::default().request_adapter(&Default::default())).unwrap();
    eprintln!("{:?}", adapter.get_info());
    let (d, q) = pollster::block_on(adapter.request_device(&Default::default(), None))?;
    let format = TextureFormat::Rgba8Unorm;
    let size = Extent3d {
        width: W,
        height: H,
        depth_or_array_layers: 1,
    };
    let tex = d.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let buf = d.create_buffer(&BufferDescriptor {
        label: None,
        size: (W * H * 4) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut r = pollster::block_on(Renderer::new(&d, format, &Preset::load(&args[1])?))?;
    let mut fft = belviz::sound::analyzer(48000);
    let mut stereo = Stereo {
        pcm: [[0.; 2048]; 2],
        bands: [[0.; 64]; 2],
    };
    for (i, samples) in music.chunks_exact(1600).enumerate() {
        let t = Instant::now();
        for ch in 0..2 {
            let x = &mut stereo.pcm[ch];
            x.copy_within(800.., 0);
            for (dst, src) in x[1248..].iter_mut().zip(samples.chunks_exact(2)) {
                *dst = src[ch];
            }
            stereo.bands[ch] = fft(*x);
        }
        let mono = std::array::from_fn(|j| (stereo.pcm[0][j] + stereo.pcm[1][j]) * 0.5);
        r.set_stereo_waveform(&mono, &stereo);
        r.draw(&d, &q, &view, [W, H], i as f32 / 60., &fft(mono));
        d.poll(Maintain::Wait);
        let ms = t.elapsed().as_secs_f64() * 1000.;
        anyhow::ensure!(!r.eel_limit_reached(), "EEL budget reached at {i}");
        if let Some(f) = &mut out {
            let mut enc = d.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                ImageCopyBuffer {
                    buffer: &buf,
                    layout: ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(W * 4),
                        rows_per_image: None,
                    },
                },
                size,
            );
            q.submit(Some(enc.finish()));
            buf.slice(..).map_async(MapMode::Read, |v| v.unwrap());
            d.poll(Maintain::Wait);
            f.write_all(&buf.slice(..).get_mapped_range())?;
            buf.unmap();
        } else {
            println!("{ms}");
        }
    }
    Ok(())
}
