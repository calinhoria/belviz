//! Comparison-only random streams. See tools/compare/README.md.
use std::cell::Cell;

pub fn seed() -> Option<u32> {
    std::env::var("BELVIZ_SEED").ok()?.parse().ok()
}

#[derive(Clone, Copy)]
pub struct Stream(u32);
pub fn noise_file(seed: u32, key: &str) -> std::path::PathBuf {
    let dir = std::env::var_os("BELVIZ_NOISE_DIR").unwrap_or_else(|| "target/compare".into());
    std::path::PathBuf::from(dir).join(format!("{seed}-{key}.rgba"))
}
impl Stream {
    pub fn raw(state: u32) -> Self {
        Self(state)
    }
    pub fn new(seed: u32, name: &str) -> Self {
        let hash = name.bytes().fold(2166136261u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(16777619)
        });
        Self((hash ^ seed).max(1))
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn vector(&mut self) -> [f32; 4] {
        std::array::from_fn(|_| (self.next() >> 8) as f32 / 16777216.)
    }
}

thread_local! { static ACTIVE: Cell<Option<Stream>> = const { Cell::new(None) }; }
pub struct Scope<'a>(&'a mut Stream, Option<Stream>);
impl<'a> Scope<'a> {
    pub fn enter(stream: &'a mut Stream) -> Self {
        Self(stream, ACTIVE.with(|s| s.replace(Some(*stream))))
    }
}
impl Drop for Scope<'_> {
    fn drop(&mut self) {
        *self.0 = ACTIVE.with(|s| s.replace(self.1)).unwrap();
    }
}
pub fn random(limit: u32) -> Option<u32> {
    ACTIVE.with(|s| {
        let mut rng = s.get()?;
        let n = rng.next() % limit.max(1);
        s.set(Some(rng));
        Some(n)
    })
}
pub fn uniforms(seed: u32, frame: u32) -> [f32; 12] {
    let mut values = [0.; 12];
    values[..4].copy_from_slice(&Stream::new(seed, "rand_preset").vector());
    values[4..8].copy_from_slice(&Stream::new(seed ^ frame, "rand_frame").vector());
    let mut hue = Stream::new(seed, "hue");
    values[8..]
        .copy_from_slice(&[64841, 53751, 42661, 31571].map(|n| (hue.next() % n) as f32 * 0.01));
    values
}
#[test]
fn golden_eel() {
    let mut rng = Stream::new(1, "eel");
    for expected in [[15, 7, 94], [93, 50, 0]] {
        let _scope = Scope::enter(&mut rng);
        assert_eq!(expected.map(|_| random(100).unwrap()), expected);
    }
    assert_eq!(random(100), None);
}
#[test]
fn independent_uniforms() {
    let a = uniforms(1, 0);
    let b = uniforms(1, 1);
    assert_eq!(a[..4], b[..4]);
    assert_ne!(a[4..8], b[4..8]);
    assert_eq!(a[8..], b[8..]);
}
