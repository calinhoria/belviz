#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[allow(dead_code)]
#[path = "../../../src/audio.rs"]
mod audio;
mod canvas;
mod engine;
mod model;
#[cfg(feature = "probe")]
mod probe;
mod schema;

use anyhow::Result;
use engine::Message;
use model::{Block, Edit, Model, Refused, Row, View};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::{mpsc::Sender, Mutex, MutexGuard},
};
use tauri::{Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

thread_local! {
    // AppKit objects live on the main thread only.
    static CANVAS: RefCell<Option<canvas::Canvas>> = const { RefCell::new(None) };
}
struct App {
    model: Mutex<Model>,
    engine: Sender<Message>,
}
/// New state, and the block to select when there is a new one.
#[derive(Serialize)]
struct Reply {
    view: View,
    select: Option<Block>,
    /// Other blocks to select together with it.
    also: Vec<Block>,
}
type Answer = Result<Reply, Refused>;

impl App {
    fn model(&self) -> MutexGuard<'_, Model> {
        // A panic in one command must not lock the document away.
        self.model.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn show(&self, model: &Model, rebuild: bool) {
        if let Ok(preset) = model.preset() {
            let _ = self.engine.send(Message::Preset {
                preset: Box::new(preset),
                rebuild,
                cover: model.needs_cover(),
            });
        }
    }
    fn edit<T: Into<Option<Block>>>(
        &self,
        f: impl FnOnce(&mut Model) -> Result<T, Refused>,
    ) -> Answer {
        let mut model = self.model();
        let select = f(&mut model)?.into();
        self.show(&model, false);
        Ok(Reply {
            view: model.view(),
            select,
            also: vec![],
        })
    }
    /// An edit that selects all the blocks it returns.
    fn edit_all(&self, f: impl FnOnce(&mut Model) -> Result<Vec<Block>, Refused>) -> Answer {
        let mut also = vec![];
        let mut reply = self.edit(|m| {
            also = f(m)?;
            Ok((!also.is_empty()).then(|| also.remove(0)))
        })?;
        reply.also = also;
        Ok(reply)
    }
    fn replace(&self, next: Model) -> Answer {
        let mut model = self.model();
        *model = next;
        self.show(&model, true);
        Ok(Reply {
            view: model.view(),
            select: None,
            also: vec![],
        })
    }
    fn unchanged(&self) -> Answer {
        Ok(Reply {
            view: self.model().view(),
            select: None,
            also: vec![],
        })
    }
}

#[tauri::command(async)]
fn start(app: State<App>) -> Value {
    let model = app.model();
    app.show(&model, false);
    json!({ "schema": schema::all(), "view": model.view() })
}
#[tauri::command]
fn place_canvas(window: WebviewWindow, rect: canvas::Rect) -> Result<(), String> {
    window
        .run_on_main_thread(move || {
            CANVAS.with_borrow(|c| {
                if let Some(c) = c {
                    c.place(rect);
                }
            })
        })
        .map_err(|e| e.to_string())
}
#[tauri::command(async)]
fn set(app: State<App>, edits: Vec<Edit>, gesture: Option<u64>) -> Answer {
    app.edit(|m| m.set(&edits, gesture).map(|()| None))
}
#[tauri::command(async)]
fn add(app: State<App>, list: String, kind: Option<String>) -> Answer {
    app.edit(|m| {
        let block = schema::template(&list, kind.as_deref())
            .ok_or_else(|| anyhow::anyhow!("unknown component {list:?}"))?;
        m.add(&list, block)
    })
}
#[tauri::command(async)]
fn toggle(app: State<App>, name: String, on: bool) -> Answer {
    app.edit(|m| m.toggle(&name, on).map(|()| None))
}
#[tauri::command(async)]
fn duplicate(app: State<App>, blocks: Vec<Block>) -> Answer {
    app.edit_all(|m| m.duplicate_all(&blocks))
}
#[tauri::command(async)]
fn remove(app: State<App>, rows: Vec<Row>) -> Answer {
    app.edit(|m| m.remove_all(&rows).map(|()| None))
}
#[tauri::command(async)]
fn reorder(app: State<App>, blocks: Vec<Block>, to: Block) -> Answer {
    app.edit_all(|m| m.reorder_all(&blocks, &to))
}
#[tauri::command(async)]
fn hide(app: State<App>, blocks: Vec<Block>, on: bool) -> Answer {
    app.edit(|m| {
        blocks
            .into_iter()
            .try_for_each(|b| m.hide(b, on))
            .map(|()| None)
    })
}
#[tauri::command(async)]
fn add_effect(app: State<App>, kind: String, on: Option<Block>) -> Answer {
    app.edit(|m| m.add_effect(&kind, on.as_ref()))
}
#[tauri::command(async)]
fn move_effect(app: State<App>, effect: usize, from: Option<Block>, to: Option<Block>) -> Answer {
    app.edit(|m| {
        m.move_effect(effect, from.as_ref(), to.as_ref())
            .map(|()| None)
    })
}
#[tauri::command(async)]
fn exclude(app: State<App>, effect: usize, block: Block, on: bool) -> Answer {
    app.edit(|m| m.exclude(effect, &block, on).map(|()| None))
}
#[tauri::command(async)]
fn separate(app: State<App>, effect: usize) -> Answer {
    app.edit(|m| m.separate(effect).map(|()| None))
}
#[tauri::command(async)]
fn undo(app: State<App>) -> Answer {
    app.edit(|m| {
        m.undo();
        Ok(None)
    })
}
#[tauri::command(async)]
fn redo(app: State<App>) -> Answer {
    app.edit(|m| {
        m.redo();
        Ok(None)
    })
}
#[tauri::command(async)]
fn customise(app: State<App>, effect: usize) -> Answer {
    app.edit(|m| m.customise(effect).map(|_| None))
}
#[tauri::command(async)]
fn read_shader(app: State<App>, effect: usize) -> Result<String, Refused> {
    Ok(app.model().read_shader(effect)?)
}
#[tauri::command(async)]
fn write_shader(app: State<App>, effect: usize, text: String) -> Answer {
    let model = app.model();
    model.write_shader(effect, &text)?;
    // The document is the same, but a file it uses is not.
    app.show(&model, true);
    Ok(Reply {
        view: model.view(),
        select: None,
        also: vec![],
    })
}

/// Offer to save. False when the person cancels.
fn may_discard(window: &WebviewWindow, app: &App) -> Result<bool, Refused> {
    let (dirty, title) = {
        let model = app.model();
        (
            model.dirty(),
            json!(model.view())["title"]
                .as_str()
                .unwrap_or("")
                .to_owned(),
        )
    };
    if !dirty {
        return Ok(true);
    }
    let answer = window
        .dialog()
        .message("Your changes are lost if you don't save them.")
        .title(format!("Save the changes to {title}?"))
        .kind(MessageDialogKind::Warning)
        .parent(window)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            "Save".into(),
            "Don't Save".into(),
            "Cancel".into(),
        ))
        .blocking_show_with_result();
    match answer {
        MessageDialogResult::Yes => save_to(window, app, false),
        MessageDialogResult::No => Ok(true),
        MessageDialogResult::Custom(s) if s == "Save" => save_to(window, app, false),
        MessageDialogResult::Custom(s) if s == "Don't Save" => Ok(true),
        _ => Ok(false),
    }
}
/// False when the person cancels.
fn save_to(window: &WebviewWindow, app: &App, elsewhere: bool) -> Result<bool, Refused> {
    let (path, suggestion) = {
        let model = app.model();
        let path = model.path.clone();
        (
            path.clone().filter(|_| !elsewhere),
            path.unwrap_or_else(|| model.suggestion.clone()),
        )
    };
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = window
                .dialog()
                .file()
                .set_parent(window)
                .add_filter("BelViz preset", &["belviz"]);
            if let Some(dir) = suggestion.parent().filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            let name = suggestion
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let Some(file) = dialog.set_file_name(name).blocking_save_file() else {
                return Ok(false);
            };
            let file = file.into_path().map_err(anyhow::Error::from)?;
            if file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("belviz"))
            {
                file
            } else {
                // The system dialog asked about the name without the ending.
                let mut name = file.into_os_string();
                name.push(".belviz");
                let file = PathBuf::from(name);
                if file.exists()
                    && !confirm(window, &format!("Replace {}?", file.display()), "Replace")
                {
                    return Ok(false);
                }
                file
            }
        }
    };
    if app.model().changed_outside(&path)
        && !confirm(
            window,
            "Another program changed this file since you opened it. Saving replaces those changes.",
            "Save anyway",
        )
    {
        return Ok(false);
    }
    app.model().save(&path)?;
    Ok(true)
}
fn confirm(window: &WebviewWindow, message: &str, ok: &str) -> bool {
    window
        .dialog()
        .message(message)
        .title("BelViz Editor")
        .kind(MessageDialogKind::Warning)
        .parent(window)
        .buttons(MessageDialogButtons::OkCancelCustom(
            ok.into(),
            "Cancel".into(),
        ))
        .blocking_show()
}
#[tauri::command(async)]
fn new_document(window: WebviewWindow, app: State<App>, template: String) -> Answer {
    if !may_discard(&window, &app)? {
        return app.unchanged();
    }
    app.replace(starter(&template)?)
}
/// `path` is given for files dropped on the window.
#[tauri::command(async)]
fn open_document(window: WebviewWindow, app: State<App>, path: Option<PathBuf>) -> Answer {
    if !may_discard(&window, &app)? {
        return app.unchanged();
    }
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = window
                .dialog()
                .file()
                .set_parent(&window)
                .add_filter("Presets", &["belviz", "milk"]);
            if let Some(dir) = app.model().path.as_deref().and_then(Path::parent) {
                dialog = dialog.set_directory(dir);
            }
            match dialog.blocking_pick_file() {
                Some(file) => file.into_path().map_err(anyhow::Error::from)?,
                None => return app.unchanged(),
            }
        }
    };
    app.replace(Model::open(&path)?)
}
#[tauri::command(async)]
fn save_document(window: WebviewWindow, app: State<App>, elsewhere: bool) -> Answer {
    save_to(&window, &app, elsewhere)?;
    let model = app.model();
    app.show(&model, true);
    Ok(Reply {
        view: model.view(),
        select: None,
        also: vec![],
    })
}
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tga", "dds"];
const SONGS: &[&str] = &["mp3", "wav", "flac", "ogg"];
/// Choose a file for a value. Returns the text to store, or None.
#[tauri::command(async)]
fn pick_file(
    window: WebviewWindow,
    app: State<App>,
    accept: String,
) -> Result<Option<String>, Refused> {
    let dialog = window.dialog().file().set_parent(&window);
    let dialog = match accept.as_str() {
        "font" => dialog.add_filter("Fonts", &["ttf", "otf"]),
        _ => dialog.add_filter("Images", IMAGES),
    };
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let file = file.into_path().map_err(anyhow::Error::from)?;
    Ok(Some(app.model().reference(&file)?))
}
#[tauri::command(async)]
fn add_image(app: State<App>, path: PathBuf) -> Answer {
    app.edit(|m| {
        let source = m.reference(&path)?;
        m.add(
            "image",
            json!({ "source": source, "position": [0.5, 0.5], "size": 0.4 }),
        )
    })
}
#[tauri::command(async)]
fn open_song(window: WebviewWindow, app: State<App>, path: Option<PathBuf>) -> Result<(), Refused> {
    let path = match path {
        Some(path) => path,
        None => match window
            .dialog()
            .file()
            .set_parent(&window)
            .add_filter("Music", SONGS)
            .blocking_pick_file()
        {
            Some(file) => file.into_path().map_err(anyhow::Error::from)?,
            None => return Ok(()),
        },
    };
    let name = path.to_string_lossy().into_owned();
    let track = belviz::Track::from_file(&name);
    let _ = app
        .engine
        .send(Message::Song(Some(Box::new((name, track)))));
    Ok(())
}
#[tauri::command(async)]
fn close_song(app: State<App>) {
    let _ = app.engine.send(Message::Song(None));
}
#[tauri::command(async)]
fn play(app: State<App>, on: bool) {
    let _ = app.engine.send(Message::Play(on));
}
#[tauri::command(async)]
fn seek(app: State<App>, to: f32) {
    let _ = app.engine.send(Message::Seek(to));
}
#[tauri::command(async)]
fn volume(app: State<App>, value: f32) {
    let _ = app.engine.send(Message::Volume(value));
}
#[tauri::command(async)]
fn preview_height(app: State<App>, height: Option<u32>) {
    let _ = app
        .engine
        .send(Message::Height(height.map(|h| h.clamp(120, 2160))));
}

const BLANK: &str = r#"name = "Untitled"
version = 1
fragment = """
fn visualize(uv: vec2f) -> vec3f {
    return mix(vec3f(0.010, 0.012, 0.020), vec3f(0.002, 0.002, 0.005), uv.y);
}
"""
"#;
const NOW_PLAYING: &str = r##"
[[image]]
id = "cover"
source = "${track.cover}"
position = [0.5, 0.36]
size = 0.42
max_width = 0.6

[[text]]
id = "title"
value = "${track.title}"
font = "bold"
position = [0.5, 0.7]
size = 84
reference_height = 1080
max_width = 0.9

[[text]]
id = "artist"
value = "${track.artist}"
position = [0.5, 0.81]
size = 48
reference_height = 1080
color = "#A9B4C8"
max_width = 0.9
"##;
fn starter(name: &str) -> Result<Model> {
    let text = if name == "now-playing" {
        format!("{BLANK}{NOW_PLAYING}")
    } else {
        BLANK.to_owned()
    };
    Model::new(belviz::Document::from_toml(&text)?)
}

/// Menu bar. Items with an id of their own are handled by the page.
fn menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem as Item, Submenu};
    let item =
        |id: &str, text: &str, key: Option<&str>| MenuItem::with_id(app, id, text, true, key);
    let line = || Item::separator(app);
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                "BelViz Editor",
                true,
                &[
                    &Item::about(app, None, Some(AboutMetadata::default()))?,
                    &line()?,
                    &Item::hide(app, None)?,
                    &Item::hide_others(app, None)?,
                    &line()?,
                    // Not the system item, which would skip the question about saving.
                    &item("quit", "Quit BelViz Editor", Some("CmdOrCtrl+Q"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "File",
                true,
                &[
                    &item("new", "New", Some("CmdOrCtrl+N"))?,
                    &item("new-playing", "New with Cover, Title and Artist", None)?,
                    &item("open", "Open…", Some("CmdOrCtrl+O"))?,
                    &item("song", "Open Song…", Some("CmdOrCtrl+Shift+O"))?,
                    &line()?,
                    &item("save", "Save", Some("CmdOrCtrl+S"))?,
                    &item("save-as", "Save As…", Some("CmdOrCtrl+Shift+S"))?,
                    &line()?,
                    &Item::close_window(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &item("undo", "Undo", Some("CmdOrCtrl+Z"))?,
                    &item("redo", "Redo", Some("CmdOrCtrl+Shift+Z"))?,
                    &line()?,
                    &Item::cut(app, None)?,
                    &Item::copy(app, None)?,
                    &Item::paste(app, None)?,
                    &Item::select_all(app, None)?,
                    &line()?,
                    &item("duplicate", "Duplicate", Some("CmdOrCtrl+D"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Window",
                true,
                &[
                    &Item::minimize(app, None)?,
                    &Item::maximize(app, None)?,
                    &Item::fullscreen(app, None)?,
                ],
            )?,
        ],
    )
}

fn setup(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let window = tauri::WebviewWindowBuilder::new(app, "main", Default::default())
        .title("BelViz Editor")
        .inner_size(1440., 860.)
        .min_inner_size(1080., 640.)
        .transparent(true)
        .build()?;
    let instance = std::sync::Arc::new(wgpu::Instance::default());
    let (tx, rx) = std::sync::mpsc::channel();
    let gpu = instance.clone();
    // Runs at once: setup is already on the main thread.
    window.with_webview(move |page| {
        let made = unsafe { canvas::Canvas::new(page.inner(), &gpu) };
        let _ = tx.send(made.map(|(view, surface)| {
            let size = view.size();
            CANVAS.set(Some(view));
            (size, surface)
        }));
    })?;
    let (size, surface) = rx.recv()??;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    }))
    .ok_or("No GPU")?;
    let engine = engine::Engine::new(surface, &adapter, size)?;
    let (messages, inbox) = std::sync::mpsc::channel();
    let target = window.clone();
    std::thread::Builder::new()
        .name("render".into())
        .spawn(move || {
            engine.run(inbox, move |event| {
                let _ = target.emit("engine", event);
            })
        })?;
    let mut model = starter("now-playing")?;
    for arg in std::env::args().skip(1) {
        let path = PathBuf::from(&arg);
        let kind = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if SONGS.contains(&kind.as_str()) {
            let _ = messages.send(Message::Song(Some(Box::new((
                arg.clone(),
                belviz::Track::from_file(&arg),
            )))));
        } else {
            match Model::open(&path) {
                Ok(m) => model = m,
                Err(e) => eprintln!("{e:#}"),
            }
        }
    }
    app.manage(App {
        model: Mutex::new(model),
        engine: messages,
    });
    #[cfg(feature = "probe")]
    probe::start(window);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .menu(menu)
        .on_menu_event(|app, event| {
            let Some(window) = app.get_webview_window("main") else {
                return;
            };
            let _ = match event.id().as_ref() {
                "quit" => window.close(),
                id => window.emit("menu", id),
            };
        })
        .invoke_handler(tauri::generate_handler![
            start,
            place_canvas,
            set,
            add,
            toggle,
            duplicate,
            remove,
            reorder,
            hide,
            add_effect,
            move_effect,
            exclude,
            separate,
            undo,
            redo,
            customise,
            read_shader,
            write_shader,
            new_document,
            open_document,
            save_document,
            pick_file,
            add_image,
            open_song,
            close_song,
            play,
            seek,
            volume,
            preview_height
        ])
        .setup(setup)
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let Some(window) = window.get_webview_window("main") else {
                    return;
                };
                // Dialogs wait for an answer, which the main thread cannot do.
                std::thread::spawn(move || {
                    let app = window.state::<App>();
                    match may_discard(&window, &app) {
                        Ok(true) => {
                            let _ = window.destroy();
                        }
                        Ok(false) => (),
                        Err(e) => {
                            let _ = window.emit("refused", e);
                        }
                    }
                });
            }
        })
        .run(tauri::generate_context!())
        .expect("BelViz Editor failed to start");
}
