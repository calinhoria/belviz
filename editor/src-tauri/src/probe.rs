//! Development self-test: sends real AppKit events to the window and saves
//! pictures of it. Only built with `--features probe`.
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSWindow};
use objc2_foundation::{NSPoint, NSString};
use std::{ffi::c_void, ffi::CString, time::Duration};
use tauri::WebviewWindow;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect([f64; 4]);
type Capture = unsafe extern "C" fn(CGRect, u32, u32, u32) -> *mut c_void;

#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageDestinationCreateWithURL(
        url: *const c_void,
        kind: *const c_void,
        n: usize,
        o: *const c_void,
    ) -> *mut c_void;
    fn CGImageDestinationAddImage(d: *mut c_void, image: *mut c_void, o: *const c_void);
    fn CGImageDestinationFinalize(d: *mut c_void) -> bool;
}
extern "C" {
    fn dlsym(handle: *mut c_void, name: *const i8) -> *mut c_void;
}

fn on_main(w: &WebviewWindow, f: impl FnOnce(&NSWindow) + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    let target = w.clone();
    w.run_on_main_thread(move || {
        f(unsafe { &*target.ns_window().unwrap().cast() });
        let _ = tx.send(());
    })
    .unwrap();
    let _ = rx.recv();
}

pub fn shot(w: &WebviewWindow, path: String) {
    on_main(w, move |n| unsafe {
        let name = CString::new("CGWindowListCreateImage").unwrap();
        let f = dlsym(-2isize as *mut c_void, name.as_ptr().cast());
        if f.is_null() {
            return eprintln!("shot: unavailable");
        }
        let f: Capture = std::mem::transmute(f);
        // CGRectNull, this window only, ignore the shadow.
        let image = f(
            CGRect([f64::INFINITY, f64::INFINITY, 0., 0.]),
            8,
            n.windowNumber() as u32,
            1,
        );
        if image.is_null() {
            return eprintln!("shot: refused");
        }
        let url = objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str(&path));
        let kind = NSString::from_str("public.png");
        let d = CGImageDestinationCreateWithURL(
            (&*url as *const objc2_foundation::NSURL).cast(),
            (&*kind as *const NSString).cast(),
            1,
            std::ptr::null(),
        );
        CGImageDestinationAddImage(d, image, std::ptr::null());
        eprintln!("shot {path}: {}", CGImageDestinationFinalize(d));
    });
}

/// Page coordinates, top left origin.
fn mouse(w: &WebviewWindow, kind: NSEventType, x: f64, y: f64, page: f64) {
    on_main(w, move |n| {
        let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, NSPoint::new(x, page - y), NSEventModifierFlags::empty(), 0., n.windowNumber(), None, 0, 1, 1.,
        );
        n.sendEvent(&e.unwrap());
    });
    std::thread::sleep(Duration::from_millis(16));
}
/// One key with optional modifiers, through the same path as real typing:
/// the menu bar sees it as well.
fn key(w: &WebviewWindow, text: &str, code: u16, flags: NSEventModifierFlags) {
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let text = text.to_owned();
        on_main(w, move |n| {
            let s = NSString::from_str(&text);
            let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind, NSPoint::ZERO, flags, 0., n.windowNumber(), None, &s, &s, false, code,
            );
            let app = objc2_app_kit::NSApplication::sharedApplication(
                objc2::MainThreadMarker::new().unwrap(),
            );
            app.sendEvent(&e.unwrap());
        });
    }
    std::thread::sleep(Duration::from_millis(12));
}
fn eval(w: &WebviewWindow, js: &str) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    let code =
        format!("(() => {{ try {{ return {js} }} catch (e) {{ return 'error: ' + e }} }})()");
    if w.eval_with_callback(code, move |r| drop(tx.send(r)))
        .is_err()
    {
        return "eval failed".into();
    }
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| "no answer".into())
}

/// Runs the steps in the file named by BELVIZ_PROBE, one per line.
pub fn start(w: WebviewWindow) {
    let Ok(file) = std::env::var("BELVIZ_PROBE") else {
        return;
    };
    let steps = std::fs::read_to_string(&file).expect("probe file");
    std::thread::spawn(move || {
        // Only the scripted events count, and the first click is not lost.
        on_main(&w, |n| {
            n.setIgnoresMouseEvents(true);
            #[allow(deprecated)]
            objc2_app_kit::NSApplication::sharedApplication(
                objc2::MainThreadMarker::new().unwrap(),
            )
            .activateIgnoringOtherApps(true);
            n.makeKeyAndOrderFront(None);
        });
        for step in steps
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (name, rest) = step.split_once(' ').unwrap_or((step, ""));
            let n: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            let page = || eval(&w, "innerHeight").parse::<f64>().unwrap_or(0.);
            match name {
                "shot" => shot(&w, rest.to_owned()),
                "print" => eprintln!("{rest} => {}", eval(&w, rest)),
                "until" => {
                    let begin = std::time::Instant::now();
                    while eval(&w, &format!("!!({rest})")) != "true" {
                        if begin.elapsed() > Duration::from_secs(20) {
                            eprintln!("TIMEOUT {rest}");
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(30));
                    }
                }
                // click X Y, or click SELECTOR
                "click" => {
                    let at = if n.len() == 2 {
                        n
                    } else {
                        let js = format!("(() => {{ const r = document.querySelector({rest:?}).getBoundingClientRect(); return (r.x + r.width / 2) + ' ' + (r.y + r.height / 2) }})()");
                        eval(&w, &js)
                            .trim_matches('"')
                            .split(' ')
                            .filter_map(|v| v.parse().ok())
                            .collect()
                    };
                    if let [x, y] = at[..] {
                        let h = page();
                        for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                            mouse(&w, kind, x, y, h);
                        }
                    } else {
                        eprintln!("NOT FOUND {rest}");
                    }
                }
                "drag" => {
                    if let [x0, y0, x1, y1] = n[..] {
                        let h = page();
                        mouse(&w, NSEventType::LeftMouseDown, x0, y0, h);
                        for i in 1..=30 {
                            let t = i as f64 / 30.;
                            mouse(
                                &w,
                                NSEventType::LeftMouseDragged,
                                x0 + (x1 - x0) * t,
                                y0 + (y1 - y0) * t,
                                h,
                            );
                        }
                        mouse(&w, NSEventType::LeftMouseUp, x1, y1, h);
                    }
                }
                "type" => rest
                    .chars()
                    .for_each(|c| key(&w, &c.to_string(), 0, NSEventModifierFlags::empty())),
                "enter" => key(&w, "\r", 36, NSEventModifierFlags::empty()),
                "cmd" => {
                    let code = match rest {
                        "z" => 6,
                        "s" => 1,
                        "a" => 0,
                        "d" => 2,
                        "q" => 12,
                        _ => 0,
                    };
                    key(&w, rest, code, NSEventModifierFlags::Command);
                }
                "cmdenter" => key(&w, "\r", 36, NSEventModifierFlags::Command),
                "resize" => drop(w.set_size(tauri::LogicalSize::new(n[0], n[1]))),
                "sleep" => std::thread::sleep(Duration::from_secs_f64(n[0])),
                "exit" => w.app_handle().exit(0),
                _ => eprintln!("UNKNOWN {step}"),
            }
        }
    });
}
use tauri::Manager;
