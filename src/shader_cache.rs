//! Compiled shaders, kept in a file. A small chip takes seconds to compile those of one
//! preset, so each is compiled once and read back from then on. Only Vulkan can do this;
//! elsewhere the driver keeps them itself.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use wgpu::*;

struct Kept {
    device: Arc<Device>,
    cache: Arc<PipelineCache>,
    file: PathBuf,
    /// Size of what is in the file.
    saved: usize,
}
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

/// Keeps the compiled shaders of this device in `folder`, and uses those already there.
/// The device needs the features of [`crate::fast_features`]. Without support it does nothing.
pub fn open(adapter: &Adapter, device: &Arc<Device>, folder: &Path) {
    let name = util::pipeline_cache_key(&adapter.get_info());
    let Some(name) = name.filter(|_| device.features().contains(Features::PIPELINE_CACHE)) else {
        return;
    };
    let file = folder.join(name);
    let data = std::fs::read(&file).unwrap_or_default();
    // SAFETY: the file is the app's own and was written by `save`, whole or not at all. With
    // `fallback` wgpu starts an empty cache if it comes from another driver or is damaged.
    let cache = unsafe {
        device.create_pipeline_cache(&PipelineCacheDescriptor {
            label: Some("Compiled shaders"),
            data: (!data.is_empty()).then_some(&data[..]),
            fallback: true,
        })
    };
    *KEPT.lock().unwrap() = Some(Kept {
        device: device.clone(),
        cache: Arc::new(cache),
        file,
        saved: data.len(),
    });
}
/// Writes down what was compiled since the last time.
pub fn save() {
    let mut kept = KEPT.lock().unwrap();
    let Some(kept) = kept.as_mut() else { return };
    let Some(data) = kept.cache.get_data().filter(|d| d.len() != kept.saved) else {
        return;
    };
    // Under another name until it is whole.
    let part = kept.file.with_extension("part");
    let done = kept.file.parent().map_or(Ok(()), std::fs::create_dir_all);
    if done
        .and_then(|_| std::fs::write(&part, &data))
        .and_then(|_| std::fs::rename(&part, &kept.file))
        .is_ok()
    {
        kept.saved = data.len();
    }
}
/// Forgets this device, when it is not used any more.
pub fn close(device: &Arc<Device>) {
    let mut kept = KEPT.lock().unwrap();
    if kept
        .as_ref()
        .is_some_and(|k| Arc::ptr_eq(&k.device, device))
    {
        *kept = None;
    }
}
pub(crate) fn of(device: &Device) -> Option<Arc<PipelineCache>> {
    let kept = KEPT.lock().unwrap();
    let kept = kept.as_ref()?;
    std::ptr::eq(&*kept.device, device).then(|| kept.cache.clone())
}
