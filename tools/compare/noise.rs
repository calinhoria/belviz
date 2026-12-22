//! Generate canonical RGBA8 textures once for both comparison processes.
#[path = "../../src/milk_noise.rs"]
mod milk_noise;
#[allow(dead_code)]
#[path = "../../src/milk_seed.rs"]
mod milk_seed;
fn main() -> std::io::Result<()> {
    let seed = milk_seed::seed().expect("BELVIZ_SEED must be a decimal u32");
    for (name, grid, side, volume) in [
        ("noise_lq", 256, 256, false),
        ("noise_lq_lite", 32, 32, false),
        ("noise_mq", 64, 256, false),
        ("noise_hq", 32, 256, false),
        ("noisevol_lq", 32, 32, true),
        ("noisevol_hq", 8, 32, true),
    ] {
        let path = milk_seed::noise_file(seed, name);
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(
            path,
            milk_noise::generate(grid, side, volume, milk_seed::Stream::new(seed, name)),
        )?;
    }
    Ok(())
}
