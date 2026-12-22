//! Native view that the engine draws into. It sits under the transparent web
//! view, exactly where the page leaves a hole.
use anyhow::{Context, Result};
use objc2::{rc::Retained, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView, NSWindowOrderingMode};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::{kCAGravityResize, CAMetalLayer, CATransaction};
use std::sync::{Arc, Mutex};
use wgpu::rwh;

/// Size of the canvas in device pixels, shared with the render thread.
pub type Size = Arc<Mutex<[u32; 2]>>;

pub struct Canvas {
    view: Retained<NSView>,
    page: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
    size: Size,
}

#[derive(Clone, Copy, serde::Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Visible page height (`innerHeight`).
    pub page: f64,
}

impl Canvas {
    /// Must run on the main thread. `page` is the live web view.
    pub unsafe fn new(
        page: *mut std::ffi::c_void,
        instance: &wgpu::Instance,
    ) -> Result<(Self, wgpu::Surface<'static>)> {
        let mtm = MainThreadMarker::new().context("canvas needs the main thread")?;
        let page = Retained::retain(page.cast::<NSView>()).context("no web view")?;
        let content = page.superview().context("web view is not in a window")?;
        let layer = CAMetalLayer::new();
        layer.setContentsGravity(kCAGravityResize);
        let view = NSView::initWithFrame(NSView::alloc(mtm), NSRect::ZERO);
        // Setting the layer first makes this a layer-hosting view, so wgpu
        // draws straight into our layer.
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(&page));
        let pointer = std::ptr::NonNull::from(&*view).cast();
        let surface = instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: rwh::RawDisplayHandle::AppKit(rwh::AppKitDisplayHandle::new()),
            raw_window_handle: rwh::RawWindowHandle::AppKit(rwh::AppKitWindowHandle::new(pointer)),
        })?;
        let size = Size::default();
        Ok((
            Self {
                view,
                page,
                layer,
                size,
            },
            surface,
        ))
    }

    pub fn size(&self) -> Size {
        self.size.clone()
    }

    /// Rect in CSS pixels, measured from the top left of the page.
    pub fn place(&self, r: Rect) {
        let (Some(window), Some(parent)) = (self.view.window(), unsafe { self.view.superview() })
        else {
            return;
        };
        // WebKit insets the page below the title bar inside its own view.
        let full = self.page.bounds().size.height;
        let top = r.y + full - r.page;
        let y = if self.page.isFlipped() {
            top
        } else {
            full - top - r.height
        };
        let frame = NSRect::new(
            NSPoint::new(r.x, y),
            NSSize::new(r.width.max(0.), r.height.max(0.)),
        );
        let frame = self.page.convertRect_toView(frame, Some(&parent));
        let scale = window.backingScaleFactor();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.setContentsScale(scale);
        self.view.setFrame(frame);
        CATransaction::commit();
        *self.size.lock().unwrap() = [
            (r.width * scale).round() as u32,
            (r.height * scale).round() as u32,
        ];
    }
}
