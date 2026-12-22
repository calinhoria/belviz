#[path = "../../src/milk_audio.rs"]
mod milk_audio;
use std::io::{Read, Write};
fn main() -> std::io::Result<()> {
    let mut a = milk_audio::Analyzer::default();
    let mut data = [0u8; 6400];
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for i in 0..360 {
        std::io::stdin().read_exact(&mut data)?;
        a.push(data.chunks_exact(8).map(|v| {
            [
                f32::from_le_bytes(v[..4].try_into().unwrap()),
                f32::from_le_bytes(v[4..].try_into().unwrap()),
            ]
        }));
        a.analyze(if i == 0 { 0. } else { 1. / 60. });
        for v in a
            .levels
            .iter()
            .chain(a.spectrum.iter().flatten())
            .chain(a.waveform.iter().flatten())
        {
            out.write_all(&v.to_le_bytes())?;
        }
    }
    out.flush()
}
