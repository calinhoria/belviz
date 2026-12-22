//! Photographs the materials are built on, see assets/README.md. They are only
//! decoded and uploaded when an effect uses them.
use std::sync::OnceLock;
use wgpu::{util::DeviceExt, *};

const WOOD_SIDE: u32 = 1024;
const WOODS: [&[u8]; 3] = [
    include_bytes!("assets/walnut.jpg"),
    include_bytes!("assets/mahogany.jpg"),
    include_bytes!("assets/oak.jpg"),
];
/// Six sizes, each blurred for a rougher surface than the one before.
const STUDIO: &[u8] = include_bytes!("assets/studio.rgb9e5");
const STUDIO_SIZE: [u32; 2] = [512, 256];

fn upload(
    d: &Device,
    q: &Queue,
    label: &str,
    [width, height, layers]: [u32; 3],
    mips: u32,
    format: TextureFormat,
    data: &[u8],
) -> TextureView {
    d.create_texture_with_data(
        q,
        &TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        util::TextureDataOrder::LayerMajor,
        data,
    )
    .create_view(&TextureViewDescriptor {
        dimension: Some(if layers > 1 {
            TextureViewDimension::D2Array
        } else {
            TextureViewDimension::D2
        }),
        ..Default::default()
    })
}
pub fn studio(d: &Device, q: &Queue) -> TextureView {
    let [w, h] = STUDIO_SIZE;
    let format = TextureFormat::Rgb9e5Ufloat;
    upload(d, q, "Studio", [w, h, 1], 6, format, STUDIO)
}
pub fn wood(d: &Device, q: &Queue) -> TextureView {
    static PIXELS: OnceLock<Vec<u8>> = OnceLock::new();
    let pixels = PIXELS.get_or_init(|| {
        crate::platform::scope(|scope| {
            let all = WOODS.map(|jpg| scope.spawn(|| mips(jpg)));
            all.map(|t| t.join().unwrap()).concat()
        })
    });
    let levels = WOOD_SIDE.ilog2() + 1;
    let format = TextureFormat::Rgba8UnormSrgb;
    upload(
        d,
        q,
        "Wood",
        [WOOD_SIDE, WOOD_SIDE, 3],
        levels,
        format,
        pixels,
    )
}
/// A photo followed by its halves, down to one pixel.
fn mips(jpg: &[u8]) -> Vec<u8> {
    let photo = image::load_from_memory(jpg)
        .expect("bundled photo")
        .to_rgba8();
    let mut side = photo.width() as usize;
    let mut out = photo.into_raw();
    let mut from = 0;
    while side > 1 {
        let half = side / 2;
        let next = out.len();
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |dx, dy| out[from + ((2 * y + dy) * side + 2 * x + dx) * 4 + c] as u32;
                    let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                    out.push((sum / 4) as u8);
                }
            }
        }
        (from, side) = (next, half);
    }
    out
}
/// Stand-ins while no effect uses the photos.
pub fn none(d: &Device, layers: u32) -> TextureView {
    d.create_texture(&TextureDescriptor {
        label: Some("No photo"),
        size: Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
    .create_view(&TextureViewDescriptor {
        dimension: Some(if layers > 1 {
            TextureViewDimension::D2Array
        } else {
            TextureViewDimension::D2
        }),
        ..Default::default()
    })
}
#[cfg(test)]
#[test]
fn photos_are_complete() {
    let chain: u32 = (0..6).map(|i| (512 >> i) * (256 >> i) * 4).sum();
    assert_eq!(STUDIO.len() as u32, chain);
    for jpg in WOODS {
        let chain: u32 = (0..=10).map(|i| (WOOD_SIDE >> i).pow(2) * 4).sum();
        assert_eq!(mips(jpg).len() as u32, chain);
    }
}
