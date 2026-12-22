//! What a browser does not have: threads and files. There everything runs on the one thread, and a
//! preset's files are handed over with [`files::put`] before it is loaded.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use std::thread::{scope, ScopedJoinHandle};

#[cfg(target_arch = "wasm32")]
pub(crate) use here::{scope, ScopedJoinHandle};

/// `std::thread::scope` whose threads are finished as soon as they are started.
#[cfg(target_arch = "wasm32")]
mod here {
    use std::marker::PhantomData;

    pub struct Scope;
    pub struct ScopedJoinHandle<'a, T>(T, PhantomData<&'a ()>);
    pub fn scope<T>(work: impl FnOnce(&Scope) -> T) -> T {
        work(&Scope)
    }
    impl Scope {
        pub fn spawn<'a, T>(&self, work: impl FnOnce() -> T) -> ScopedJoinHandle<'a, T> {
            ScopedJoinHandle(work(), PhantomData)
        }
    }
    impl<T> ScopedJoinHandle<'_, T> {
        pub fn join(self) -> std::thread::Result<T> {
            Ok(self.0)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod files {
    pub use std::fs::{read, read_to_string};
    pub fn size(path: &std::path::Path) -> u64 {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }
}
/// Files kept in memory, by the path a preset is loaded from.
#[cfg(target_arch = "wasm32")]
pub mod files {
    use std::{
        collections::HashMap,
        io::{Error, ErrorKind, Result},
        path::{Path, PathBuf},
        sync::Mutex,
    };
    static KEPT: Mutex<Option<HashMap<PathBuf, Vec<u8>>>> = Mutex::new(None);

    pub fn put(path: impl Into<PathBuf>, bytes: Vec<u8>) {
        KEPT.lock().unwrap().get_or_insert_with(HashMap::new).insert(path.into(), bytes);
    }
    /// Forgets all of them: a loaded preset does not need its files any more.
    pub fn clear() {
        *KEPT.lock().unwrap() = None;
    }
    pub(crate) fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        let kept = KEPT.lock().unwrap();
        let file = kept.as_ref().and_then(|k| k.get(path.as_ref()));
        file.cloned().ok_or_else(|| Error::new(ErrorKind::NotFound, "not handed over"))
    }
    pub(crate) fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
        String::from_utf8(read(path)?).map_err(|e| Error::new(ErrorKind::InvalidData, e))
    }
    pub(crate) fn size(path: &Path) -> u64 {
        read(path).map_or(0, |b| b.len() as u64)
    }
}
