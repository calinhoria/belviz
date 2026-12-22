use super::*;

const TEXT: &str = r##"# Mine
name = "t"
version = 1
fragment = "fn visualize(uv: vec2f) -> vec3f { return vec3f(0.); }"
[[image]]
id = "cover"
source = "${track.cover}"
[[text]]
value = "${track.title}" # the title
[[text]]
id = "artist"
value = "x"
[[effect]]
type = "fire"
[[effect]]
type = "fire"
apply_to = "cover"
[[effect]]
type = "fire"
apply_to = ["cover", "artist"]
"##;
fn dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("belviz-model-{}-{label}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn model(label: &str) -> Model {
    let file = dir(label).join("a.belviz");
    std::fs::write(&file, TEXT).unwrap();
    Model::open(&file).unwrap()
}
fn edit(path: Value, value: Value) -> Edit {
    Edit {
        path: path.as_array().unwrap().clone(),
        value,
    }
}
fn apply(m: &Model, i: usize) -> Value {
    m.now.data["effect"][i]["apply_to"].clone()
}

#[test]
fn values_undo_and_gestures() {
    let mut m = model("undo");
    for i in 1..=5 {
        m.set(
            &[edit(json!(["image", 0, "size"]), json!(i as f64 / 10.))],
            Some(7),
        )
        .unwrap();
    }
    assert!(m.dirty() && m.undo.len() == 1);
    m.set(
        &[edit(json!(["image", 0, "size"]), json!("0.2+0.1*bass"))],
        Some(8),
    )
    .unwrap();
    assert_eq!(m.now.data["image"][0]["size"], "0.2+0.1*bass");
    m.undo();
    assert_eq!(m.now.data["image"][0]["size"], 0.5);
    m.undo();
    assert!(!m.dirty() && m.undo.is_empty());
    m.undo();
    m.redo();
    m.redo();
    assert_eq!(m.now.data["image"][0]["size"], "0.2+0.1*bass");
    m.set(&[edit(json!(["image", 0, "size"]), Value::Null)], None)
        .unwrap();
    assert!(!m.dirty() && m.redo.is_empty(), "default restored");
    // A drag changes two values in one step.
    let steps = m.undo.len();
    m.set(
        &[
            edit(json!(["image", 0, "position"]), json!([0.2, 0.3])),
            edit(json!(["image", 0, "size"]), json!(0.6)),
        ],
        None,
    )
    .unwrap();
    assert_eq!(m.undo.len(), steps + 1);
}
#[test]
fn bad_input_changes_nothing() {
    let mut m = model("bad");
    let before = m.now.data.clone();
    let bad = [
        (json!(["image", 0, "size"]), json!("0.2+nope")),
        (json!(["image", 0, "size"]), json!("(")),
        (json!(["image", 0, "size"]), json!([1, 2, 3])),
        (json!(["image", 0, "color"]), json!("red")),
        (json!(["image", 0, "unknown"]), json!(1)),
        (json!(["image", 4, "size"]), json!(1)),
        (json!(["image", 0, "id"]), json!("artist")),
        (json!(["image", 0, "id"]), Value::Null),
        (json!(["effect", 0, "height"]), json!(99)),
        (json!(["effect", 0, "apply_to"]), json!("nobody")),
        (json!(["effect", 0, "shader"]), json!("../x.wgsl")),
        (json!(["version"]), json!(2)),
        (
            json!(["fragment"]),
            json!("fn visualize(uv: vec2f) -> vec3f {\n return vec3f(a);\n}"),
        ),
        (json!([]), json!(1)),
    ];
    for (path, value) in bad {
        let label = format!("{path} {value}");
        // A missing shader file is only noticed when shaders are checked.
        if label.contains("x.wgsl") {
            continue;
        }
        let e = m.set(&[edit(path, value)], None).expect_err(&label);
        assert!(!e.message.is_empty());
    }
    assert!(m.now.data == before && m.undo.is_empty());
    assert!(m.add("nothing", json!({})).is_err());
    assert!(m.add_effect("lava", None).is_err());
    assert!(m.add_effect("fire", Some(&Block::new("image", 9))).is_err());
    assert!(m.add_effect("fire", Some(&Block::new("shape", 0))).is_err());
    assert!(m.remove(&Block::new("image", 9)).is_err());
    assert!(m.duplicate(&Block::new("text", 9)).is_err());
    assert!(m
        .reorder(&Block::new("text", 0), &Block::new("text", 9))
        .is_err());
    assert!(m
        .move_effect(9, None, Some(&Block::new("image", 0)))
        .is_err());
    assert!(m.toggle("version", false).is_err());
    assert!(m.hide(Block::new("image", 9), true).is_err());
    assert!(m.now.data == before && m.undo.is_empty());
    let e = m
        .set(
            &[edit(
                json!(["fragment"]),
                json!("fn visualize(uv: vec2f) -> vec3f {\n return vec3f(a);\n}"),
            )],
            None,
        )
        .unwrap_err();
    assert_eq!(e.shaders[0].line, Some(2));
}
#[test]
fn effects_follow_their_components() {
    let mut m = model("effects");
    // A component without an id gets one from what it shows.
    let fx = m.add_effect("fire", Some(&Block::new("text", 0))).unwrap();
    assert_eq!(m.now.data["text"][0]["id"], "title");
    assert_eq!((fx.index, apply(&m, 3)), (3, json!("title")));
    m.set(&[edit(json!(["image", 0, "id"]), json!("art"))], None)
        .unwrap();
    assert_eq!(
        (apply(&m, 1), apply(&m, 2)),
        (json!("art"), json!(["art", "artist"]))
    );
    let (cover, artist) = (Block::new("image", 0), Block::new("text", 1));
    m.move_effect(1, Some(&cover), Some(&artist)).unwrap();
    assert_eq!(apply(&m, 1), json!("artist"));
    m.move_effect(1, Some(&artist), None).unwrap();
    assert!(apply(&m, 1).is_null());
    m.move_effect(1, None, Some(&cover)).unwrap();
    assert_eq!(apply(&m, 1), json!("art"));
    // Deleting the cover removes the effect only it had and trims the shared one.
    m.hide(Block::new("effect", 2), true).unwrap();
    m.remove(&Block::new("image", 0)).unwrap();
    assert_eq!(m.now.data["effect"].as_array().unwrap().len(), 3);
    assert_eq!(
        (apply(&m, 0), apply(&m, 1), apply(&m, 2)),
        (Value::Null, json!("artist"), json!("title"))
    );
    assert_eq!(m.view().hidden, [Block::new("effect", 1)]);
    m.undo();
    assert_eq!(m.now.data["effect"].as_array().unwrap().len(), 4);
    // Only one attachment of a shared effect moves.
    m.move_effect(2, Some(&cover), Some(&Block::new("text", 0)))
        .unwrap();
    assert_eq!(apply(&m, 2), json!(["artist", "title"]));
    m.separate(2).unwrap();
    assert_eq!(
        (apply(&m, 2), apply(&m, 3), apply(&m, 4)),
        (json!("artist"), json!("title"), json!("title"))
    );
}
#[test]
fn weather_is_one_for_the_scene_and_can_skip_layers() {
    let mut m = model("weather");
    let cover = Block::new("image", 0);
    let rain = m.add_effect("rain", Some(&cover)).unwrap();
    assert_eq!(apply(&m, rain.index), Value::Null);
    assert_eq!(m.add_effect("rain", None).unwrap(), rain);
    let left = |m: &Model| m.now.data["effect"][rain.index]["exclude"].clone();
    m.exclude(rain.index, &cover, true).unwrap();
    assert_eq!(left(&m), json!("cover"));
    m.exclude(rain.index, &Block::new("text", 1), true).unwrap();
    assert_eq!(left(&m), json!(["cover", "artist"]));
    assert!(m.move_effect(rain.index, None, Some(&cover)).is_err());
    // Names follow, and deleted layers are forgotten.
    m.set(&[edit(json!(["text", 1, "id"]), json!("band"))], None)
        .unwrap();
    m.exclude(rain.index, &cover, false).unwrap();
    assert_eq!(left(&m), json!("band"));
    m.remove(&Block::new("text", 1)).unwrap();
    let all = m.now.data["effect"].as_array().unwrap();
    let rain = all.iter().find(|e| e["type"] == "rain").unwrap();
    assert!(rain["exclude"].is_null());
}
#[test]
fn a_shared_effect_leaves_one_component() {
    let mut m = model("detach");
    let before = m.now.data["effect"].as_array().unwrap().len();
    m.set(
        &[edit(
            json!(["effect", 2, "apply_to"]),
            json!(["cover", "artist"]),
        )],
        None,
    )
    .unwrap();
    m.detach(2, &Block::new("image", 0)).unwrap();
    assert_eq!(apply(&m, 2), json!("artist"));
    // The last one takes the effect with it instead of leaving it on the scene.
    m.detach(2, &Block::new("text", 1)).unwrap();
    assert_eq!(m.now.data["effect"].as_array().unwrap().len(), before - 1);
}
#[test]
fn all_is_expanded_when_one_is_moved() {
    let mut m = model("all");
    m.set(
        &[edit(json!(["effect", 1, "apply_to"]), json!("all"))],
        None,
    )
    .unwrap();
    m.add("text", schema::template("text", None).unwrap())
        .unwrap();
    m.move_effect(
        1,
        Some(&Block::new("image", 0)),
        Some(&Block::new("text", 1)),
    )
    .unwrap();
    assert_eq!(apply(&m, 1), json!(["title", "artist"]));
    m.undo();
    m.undo();
    m.set(
        &[edit(json!(["effect", 0, "apply_to"]), json!("all"))],
        None,
    )
    .unwrap();
    for block in [
        Block::new("text", 1),
        Block::new("text", 0),
        Block::new("image", 0),
    ] {
        m.remove(&block).unwrap();
    }
    assert!(m.now.data["effect"].as_array().is_none_or(|e| e.is_empty()));
}
#[test]
fn effects_go_on_every_kind_of_component() {
    let mut m = model("kinds");
    for (list, kind, id) in [
        ("shape", Some("polygon"), "polygon"),
        ("waveform", Some("spectrum"), "spectrum"),
        ("particles", None, "particles"),
    ] {
        let block = m.add(list, schema::template(list, kind).unwrap()).unwrap();
        let fx = m.add_effect("fire", Some(&block)).unwrap();
        assert_eq!(apply(&m, fx.index), id);
        m.preset().unwrap();
        m.remove(&block).unwrap();
        assert!(m.block(&fx).is_none());
    }
}
#[test]
fn any_component_can_go_above_any_other() {
    let mut m = model("stack");
    // New ones start on top; then this one goes below the cover.
    let ball = m
        .add("shape", schema::template("shape", Some("sphere")).unwrap())
        .unwrap();
    assert_eq!(Model::stack(&m.now.data).last(), Some(&ball));
    let cover = Block::new("image", 0);
    assert_eq!(m.reorder(&ball, &cover).unwrap(), ball);
    assert_eq!(
        Model::stack(&m.now.data)[..2],
        [ball.clone(), cover.clone()]
    );
    m.reorder(&cover, &Block::new("text", 1)).unwrap();
    assert_eq!(Model::stack(&m.now.data).last(), Some(&cover));
    m.preset().unwrap();
    assert!(m.reorder(&ball, &Block::new("effect", 0)).is_err());
}
#[test]
fn order_copies_and_hiding() {
    let mut m = model("order");
    m.hide(Block::new("text", 0), true).unwrap();
    assert!(!m.dirty() && m.undo.is_empty(), "hiding is not an edit");
    assert!(m.preset().is_ok());
    let to = m
        .reorder(&Block::new("text", 0), &Block::new("text", 1))
        .unwrap();
    assert_eq!(
        (to.index, m.view().hidden),
        (1, vec![Block::new("text", 1)])
    );
    let copy = m.duplicate(&Block::new("text", 0)).unwrap();
    assert_eq!(m.block(&copy).unwrap()["id"], "artist-2");
    assert_eq!(m.view().hidden, [Block::new("text", 2)]);
    let again = m.duplicate(&copy).unwrap();
    assert_eq!(m.block(&again).unwrap()["id"], "artist-3");
    for (list, kind) in [
        ("image", None),
        ("text", None),
        ("shape", Some("polygon")),
        ("waveform", Some("spectrum")),
        ("particles", None),
    ] {
        let block = m.add(list, schema::template(list, kind).unwrap()).unwrap();
        m.hide(block, true).unwrap();
        m.preset().unwrap();
    }
    for name in SINGLES {
        m.toggle(name, true).unwrap();
        assert!(!m.now.data[name].is_null());
        m.toggle(name, false).unwrap();
        assert!(m.now.data[name].is_null());
    }
}
#[test]
fn saving() {
    let mut m = model("save");
    let file = m.path.clone().unwrap();
    m.set(&[edit(json!(["text", 0, "size"]), json!(48))], None)
        .unwrap();
    m.save(&file).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("# Mine") && text.contains("# the title") && text.contains("size = 48"),
        "{text}"
    );
    assert!(!m.dirty() && !m.changed_outside(&file));
    m.undo();
    assert!(m.dirty(), "undo past a save");
    m.redo();
    assert!(!m.dirty());
    std::fs::write(&file, TEXT).unwrap();
    assert!(m.changed_outside(&file));
    assert!(m.save(&file.with_extension("toml")).is_err());
}
#[test]
fn saving_elsewhere_keeps_pictures() {
    let mut m = model("from");
    let here = m.directory().to_owned();
    image::RgbaImage::new(2, 2)
        .save_with_format(here.join("p.png"), image::ImageFormat::Png)
        .unwrap();
    let reference = m.reference(&here.join("p.png")).unwrap();
    assert_eq!(reference, "p.png");
    m.set(
        &[edit(json!(["image", 0, "fallback"]), json!(reference))],
        None,
    )
    .unwrap();
    let there = dir("to").join("b.belviz");
    m.save(&there).unwrap();
    let name = m.now.data["image"][0]["fallback"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        Path::new(&name).is_absolute() && Path::new(&name).is_file(),
        "{name}"
    );
    assert_eq!(m.now.data["image"][0]["source"], "${track.cover}");
}
#[test]
fn custom_shaders() {
    let mut m = model("shader");
    let first = m.customise(0).unwrap();
    let second = m.customise(1).unwrap();
    assert_eq!(first.file_name().unwrap(), "a-fire.wgsl");
    assert_eq!(second.file_name().unwrap(), "a-fire-2.wgsl");
    let text = m.read_shader(0).unwrap();
    assert!(text.contains("fn effect("));
    let e = m
        .write_shader(0, &format!("{text}\nfn broken( {{"))
        .unwrap_err();
    assert!(e.shaders[0].line.is_some(), "{e:?}");
    assert_eq!(std::fs::read_to_string(&first).unwrap(), text, "restored");
    m.write_shader(0, &format!("{text}\n// mine")).unwrap();
    assert!(std::fs::read_to_string(&first)
        .unwrap()
        .ends_with("// mine"));
    assert!(m.read_shader(2).is_err());
    m.set(
        &[edit(json!(["effect", 0, "shader"]), json!("/etc/hosts"))],
        None,
    )
    .unwrap();
    assert!(m.read_shader(0).is_err() && m.write_shader(0, "x").is_err());
    let mut unsaved = Model::new(Document::from_toml(TEXT).unwrap()).unwrap();
    assert!(unsaved
        .customise(0)
        .unwrap_err()
        .message
        .contains("Save the preset first"));
}
#[test]
fn milkdrop_is_saved_as_belviz_only() {
    let file = dir("milk").join("old.milk");
    std::fs::write(
        &file,
        "[preset00]\nzoom=1.01\nper_frame_1=rot=0.1*sin(time);",
    )
    .unwrap();
    let mut m = Model::open(&file).unwrap();
    assert!(m.path.is_none() && m.dirty() && m.view().milkdrop);
    m.add("text", schema::template("text", None).unwrap())
        .unwrap();
    assert!(m.save(&file).is_err());
    let out = m.suggestion.clone();
    assert_eq!(out.file_name().unwrap(), "old.belviz");
    m.save(&out).unwrap();
    assert!(!m.dirty() && Model::open(&out).unwrap().preset().is_ok());
}
#[test]
fn broken_files_can_be_repaired() {
    let file = dir("broken").join("a.belviz");
    std::fs::write(
        &file,
        TEXT.replace("\"cover\", \"artist\"", "\"cover\", \"nobody\""),
    )
    .unwrap();
    let mut m = Model::open(&file).unwrap();
    assert!(m.view().invalid.unwrap().contains("nobody"));
    m.set(&[edit(json!(["text", 0, "size"]), json!(20))], None)
        .unwrap();
    m.set(
        &[edit(json!(["effect", 2, "apply_to"]), json!("artist"))],
        None,
    )
    .unwrap();
    assert!(m.view().invalid.is_none());
}
#[test]
fn bundled_presets_open_edit_and_save() {
    let out = dir("bundled");
    let mut count = 0;
    for folder in ["../../presets", "../../presets/effects"] {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "belviz") {
                continue;
            }
            let mut m = Model::open(&path).unwrap();
            m.set(&[edit(json!(["name"]), json!("Edited"))], None)
                .unwrap();
            m.add("text", schema::template("text", None).unwrap())
                .unwrap();
            let file = out.join(path.file_name().unwrap());
            m.save(&file).unwrap();
            let back = Model::open(&file).unwrap();
            assert_eq!(back.now.data, m.now.data);
            back.preset().unwrap();
            count += 1;
        }
    }
    assert!(count >= 8);
}
/// The interface tests run on real data. Set UPDATE_FIXTURE=1 to refresh it.
#[test]
fn interface_fixture_is_current() {
    let m = Model::open(Path::new("../e2e/preset.belviz")).unwrap();
    let mut view = json!(m.view());
    view["path"] = json!("/presets/now-playing-fire.belviz");
    let now = json!({ "schema": schema::all(), "view": view });
    let file = "../e2e/fixture.json";
    if std::env::var("UPDATE_FIXTURE").is_ok() {
        std::fs::write(file, serde_json::to_string_pretty(&now).unwrap() + "\n").unwrap();
    }
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert!(
        kept == now,
        "run: UPDATE_FIXTURE=1 cargo test -p belviz-editor interface_fixture"
    );
}

/// editor/dist is kept in git; it must match the sources it was built from.
#[test]
fn built_interface_is_current() {
    fn collect(dir: &Path, names: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, names);
                continue;
            }
            let name = path
                .strip_prefix("..")
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            let source = [".ts", ".tsx", ".css"].iter().any(|e| name.ends_with(e));
            if source && !name.ends_with(".test.ts") {
                names.push(name);
            }
        }
    }
    let mut names = ["index.html", "package-lock.json", "vite.config.ts"]
        .map(String::from)
        .to_vec();
    collect(Path::new("../src"), &mut names);
    names.sort();
    let mut hash = 0xcbf29ce484222325u64;
    for name in names {
        let text = std::fs::read(Path::new("..").join(&name)).unwrap();
        for byte in name.bytes().chain(text).filter(|b| *b != b'\r') {
            hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
        }
    }
    let built = std::fs::read_to_string("../dist/source.txt").unwrap_or_default();
    assert!(
        built.trim() == format!("{hash:016x}"),
        "run: npm --prefix editor run build"
    );
}
#[test]
fn several_layers_change_in_one_step() {
    let mut m = model("several");
    let (cover, title, artist) = (
        Block::new("image", 0),
        Block::new("text", 0),
        Block::new("text", 1),
    );
    let before = m.now.data.clone();
    // Copies go right above their originals and bring their effects along.
    m.hide(Block::new("effect", 1), true).unwrap();
    let copies = m
        .duplicate_all(&[artist.clone(), cover.clone(), title.clone()])
        .unwrap();
    assert_eq!(
        copies,
        [
            Block::new("text", 3),
            Block::new("image", 1),
            Block::new("text", 1)
        ]
    );
    assert_eq!(m.block(&copies[0]).unwrap()["id"], "artist-2");
    let stack = Model::stack(&m.now.data);
    assert_eq!(stack[..2], [cover.clone(), copies[1].clone()]);
    assert_eq!(
        (apply(&m, 1), apply(&m, 2)),
        (json!("cover"), json!("cover-2"))
    );
    assert_eq!(
        apply(&m, 3),
        json!(["cover", "artist", "artist-2", "cover-2"])
    );
    assert_eq!(
        m.view().hidden,
        [Block::new("effect", 1), Block::new("effect", 2)]
    );
    assert_eq!(m.undo.len(), 1);
    m.preset().unwrap();
    m.undo();
    assert_eq!(m.now.data, before);
    // A shared effect leaves one layer; the rest goes with its component.
    let row = |block: &Block, on: Option<&Block>| Row {
        block: block.clone(),
        on: on.cloned(),
    };
    m.remove_all(&[
        row(&title, None),
        row(&Block::new("effect", 2), Some(&cover)),
        row(&Block::new("effect", 0), None),
    ])
    .unwrap();
    assert_eq!(
        (m.undo.len(), m.now.data["text"].as_array().unwrap().len()),
        (1, 1)
    );
    assert_eq!(
        (apply(&m, 0), apply(&m, 1)),
        (json!("cover"), json!("artist"))
    );
    m.undo();
    assert_eq!(m.now.data, before);
    // All or nothing.
    assert!(m
        .remove_all(&[row(&title, None), row(&Block::new("image", 5), None)])
        .is_err());
    assert!(m.now.data == before && m.undo.is_empty());
    // Moved together, they keep their order.
    m.reorder_all(&[cover.clone(), title.clone()], &artist)
        .unwrap();
    assert_eq!(
        Model::stack(&m.now.data),
        [artist.clone(), cover.clone(), title.clone()]
    );
    m.reorder_all(&[title.clone(), cover.clone()], &artist)
        .unwrap();
    assert_eq!(Model::stack(&m.now.data), [cover, title, artist]);
    let rain = m.add_effect("rain", None).unwrap();
    assert!(m.duplicate_all(&[rain.clone()]).is_err());
    // An effect dropped among those in front of the scene is drawn there too.
    let fire = m.reorder(&Block::new("effect", 0), &rain).unwrap();
    assert_eq!(m.block(&fire).unwrap()["layer"], "front");
}
