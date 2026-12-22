use crate::{milk_blur::Chain, Preset};
use anyhow::{ensure, Context, Result};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use wgpu::*;

enum Resource {
    Filter(u32),
    Image(String),
    Blur(usize),
}
type Bindings = Vec<(u32, Resource)>;

// Reflect only resources that survived shader optimisation. The hex suffix keeps
// arbitrary sampler names intact through Naga's WGSL identifier normalisation.
fn reflect(code: Option<&str>) -> Result<Bindings> {
    let Some(code) = code else { return Ok(vec![]) };
    let module = naga::front::wgsl::parse_str(&format!("{}\n{code}", crate::HEADER))?;
    let mut result = vec![];
    for (_, var) in module.global_variables.iter() {
        let Some(binding) = &var.binding else {
            continue;
        };
        let id = binding.binding;
        if id <= 2 {
            continue;
        }
        let res = if id <= 5 {
            Resource::Filter(id)
        } else {
            let hex = var
                .name
                .as_deref()
                .and_then(|v| v.strip_prefix("md_asset_"))
                .and_then(|v| v.strip_suffix('x'))
                .context("invalid MilkDrop texture name")?;
            ensure!(hex.is_ascii() && hex.len() % 2 == 0, "bad sampler");
            let name = String::from_utf8(
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                    .collect::<Result<Vec<_>, _>>()?,
            )?;
            match name.as_str() {
                "blur1" => Resource::Blur(0),
                "blur2" => Resource::Blur(1),
                "blur3" => Resource::Blur(2),
                _ => Resource::Image(name),
            }
        };
        result.push((id, res));
    }
    Ok(result)
}

fn random_key(key: &str) -> Option<&str> {
    let s = key.strip_prefix("rand")?;
    if !s.as_bytes().get(..2)?.iter().all(u8::is_ascii_digit) {
        return None;
    }
    match &s[2..] {
        "" => Some(""),
        suffix => suffix.strip_prefix('_'),
    }
}
pub(crate) fn candidates(root: &Path, key: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("BELVIZ_TEXTURES") {
        dirs.push(PathBuf::from(dir));
    }
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    dirs.extend([
        root.join("textures"),
        root.join("../textures"),
        root.to_owned(),
    ]);
    let mut paths = Vec::new();
    let prefix = random_key(key);
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut matches = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let stem = stem.to_ascii_lowercase();
            if !prefix.map_or(stem == key, |v| stem.starts_with(v)) {
                continue;
            }
            let ext = p
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            let Some(order) = ["jpg", "jpeg", "dds", "png", "tga", "bmp", "webp"]
                .iter()
                .position(|v| *v == ext)
            else {
                continue;
            };
            if p.is_file() {
                matches.push((order, p));
            }
        }
        matches.sort();
        paths.extend(matches.into_iter().map(|(_, p)| p));
    }
    if prefix.is_some() && !paths.is_empty() {
        use std::hash::{BuildHasher, RandomState};
        let index = if let Some(seed) = crate::milk_seed::seed() {
            paths.sort_by_key(|p| p.file_stem().unwrap().to_ascii_lowercase());
            paths.dedup_by(|a, b| {
                a.file_stem()
                    .unwrap()
                    .eq_ignore_ascii_case(b.file_stem().unwrap())
            });
            crate::milk_seed::Stream::new(seed, key).next() as usize % paths.len()
        } else {
            RandomState::new().hash_one(key) as usize % paths.len()
        };
        paths.rotate_left(index);
    }
    paths
}

fn external(root: &Path, key: &str) -> Option<image::RgbaImage> {
    for path in candidates(root, &key.to_ascii_lowercase()) {
        let load = || -> Result<_> {
            let reader = image::ImageReader::open(&path)?.with_guessed_format()?;
            crate::media::decode_reader(reader)
        };
        match load() {
            Ok(img) => return Some(img),
            Err(e) => eprintln!("{}: {e:#}", path.display()),
        }
    }
    None
}

fn noise(grid: usize, side: usize, volume: bool) -> Vec<u8> {
    let seed = 0x9e3779b9u32 ^ grid as u32 ^ ((side as u32) << 16) ^ volume as u32;
    crate::milk_noise::generate(grid, side, volume, crate::milk_seed::Stream::raw(seed))
}

struct Image {
    view: TextureView,
    upload: Option<(Texture, Vec<u8>)>,
}
impl Image {
    fn new(d: &Device, root: &Path, key: &str) -> Result<Self> {
        let config = match key {
            "noise_lq" => Some((256, 256, false)),
            "noise_lq_lite" => Some((32, 32, false)),
            "noise_mq" => Some((64, 256, false)),
            "noise_hq" => Some((32, 256, false)),
            "noisevol_lq" => Some((32, 32, true)),
            "noisevol_hq" => Some((8, 32, true)),
            _ => None,
        };
        let (w, h, depth, pixels) = if let Some((grid, side, vol)) = config {
            (
                side as u32,
                side as u32,
                if vol { side as u32 } else { 1 },
                if let Some(seed) = crate::milk_seed::seed() {
                    let path = crate::milk_seed::noise_file(seed, key);
                    let bytes = std::fs::read(&path)
                        .with_context(|| format!("reading {}", path.display()))?;
                    ensure!(
                        bytes.len() == 4 * side * side * if vol { side } else { 1 },
                        "invalid noise size for {key}"
                    );
                    bytes
                } else {
                    noise(grid, side, vol)
                },
            )
        } else {
            let image = external(root, key).unwrap_or_else(|| {
                eprintln!("MilkDrop: missing or unreadable sampler_{key}, using neutral gray");
                image::RgbaImage::from_pixel(1, 1, image::Rgba([128, 128, 128, 255]))
            });
            (image.width(), image.height(), 1, image.into_raw())
        };
        Ok(Self::pixels(d, key, w, h, depth, pixels))
    }
    fn pixels(d: &Device, key: &str, w: u32, h: u32, depth: u32, pixels: Vec<u8>) -> Self {
        let tex = d.create_texture(&TextureDescriptor {
            label: Some(key),
            size: Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: depth,
            },
            dimension: if depth == 1 {
                TextureDimension::D2
            } else {
                TextureDimension::D3
            },
            mip_level_count: 1,
            sample_count: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            view: tex.create_view(&Default::default()),
            upload: Some((tex, pixels)),
        }
    }
}

#[derive(Default)]
pub struct Resources {
    bindings: [Bindings; 2],
    images: BTreeMap<String, Image>,
    filters: BTreeMap<u32, Sampler>,
    shape_images: BTreeMap<String, Image>,
    pub depth: usize,
}
impl Resources {
    pub fn new(d: &Device, p: &Preset) -> Result<Self> {
        let bindings = [
            reflect(p.milk_warp.as_deref())?,
            reflect(p.milk_comp.as_deref())?,
        ];
        let mut result = Self {
            bindings,
            ..Default::default()
        };
        for (_, res) in result.bindings.iter().flatten() {
            match res {
                Resource::Image(key) => {
                    if let std::collections::btree_map::Entry::Vacant(entry) =
                        result.images.entry(key.clone())
                    {
                        entry.insert(Image::new(d, &p.root, key)?);
                    }
                }
                Resource::Blur(i) => result.depth = result.depth.max(*i + 1),
                Resource::Filter(id) => {
                    let address = if *id == 4 {
                        AddressMode::ClampToEdge
                    } else {
                        AddressMode::Repeat
                    };
                    let filter = if *id == 3 {
                        FilterMode::Linear
                    } else {
                        FilterMode::Nearest
                    };
                    result.filters.entry(*id).or_insert_with(|| {
                        d.create_sampler(&SamplerDescriptor {
                            address_mode_u: address,
                            address_mode_v: address,
                            address_mode_w: address,
                            min_filter: filter,
                            mag_filter: filter,
                            ..Default::default()
                        })
                    });
                }
            }
        }
        for key in p.objects.iter().filter_map(|obj| obj.image.as_deref()) {
            if result.shape_images.contains_key(key) {
                continue;
            }
            if let Some(img) = external(&p.root, key) {
                result.shape_images.insert(
                    key.into(),
                    Image::pixels(d, key, img.width(), img.height(), 1, img.into_raw()),
                );
            } else {
                eprintln!("MilkDrop: missing shape image {key}, using history");
            }
        }
        Ok(result)
    }
    pub fn shape_view(&self, key: &str) -> Option<&TextureView> {
        self.shape_images.get(key).map(|img| &img.view)
    }
    pub fn upload(&mut self, q: &Queue) {
        for image in self
            .images
            .values_mut()
            .chain(self.shape_images.values_mut())
        {
            if let Some((tex, pixels)) = image.upload.take() {
                q.write_texture(
                    tex.as_image_copy(),
                    &pixels,
                    ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * tex.width()),
                        rows_per_image: Some(tex.height()),
                    },
                    tex.size(),
                );
            }
        }
    }
    pub fn append<'a>(
        &'a self,
        stage: usize,
        chain: Option<&'a Chain>,
        entries: &mut Vec<BindGroupEntry<'a>>,
    ) {
        for (binding, res) in &self.bindings[stage] {
            let resource = match res {
                Resource::Filter(id) => BindingResource::Sampler(&self.filters[id]),
                Resource::Image(key) => BindingResource::TextureView(&self.images[key].view),
                Resource::Blur(i) => BindingResource::TextureView(chain.unwrap().view(*i)),
            };
            entries.push(BindGroupEntry {
                binding: *binding,
                resource,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_periodic_noise() {
        let a = noise(4, 16, true);
        assert_eq!(a.len(), 16 * 16 * 16 * 4);
        assert_eq!(a, noise(4, 16, true));
        assert_ne!(a[..16], a[16..32]);
        assert_eq!(noise(32, 32, false).len(), 32 * 32 * 4);
    }
    #[test]
    fn optimized_resources() {
        let src = "shader_body {float3 unused=GetBlur3(uv);ret=tex2D(sampler_fc_noise_lq,uv).rgb;}";
        let code = crate::hlsl::translate(src, &[]).unwrap();
        let bindings = reflect(Some(&code)).unwrap();
        assert_eq!(bindings.len(), 1);
        assert!(matches!(&bindings[0].1, Resource::Image(k) if k=="noise_lq"));
    }
}
