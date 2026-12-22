//! The open document and every edit on it. No window, GPU or audio here, so
//! all of it can be tested directly.
use crate::schema;
use anyhow::{bail, ensure, Context, Result};
use belviz::{Document, Preset, ShaderProblem};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub const LISTS: [&str; 6] = ["image", "text", "shape", "waveform", "particles", "effect"];
/// Lists of components: everything an effect can be on.
const COMPONENTS: [&str; 5] = ["image", "text", "shape", "waveform", "particles"];
/// The same lists in the order they are drawn when no block has a `z`.
const STACK: [&str; 5] = ["shape", "particles", "waveform", "image", "text"];
const SINGLES: [&str; 3] = ["feedback", "post", "foreground"];
const UNDO: usize = 200;

/// A block of the document: a list and the position in it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Block {
    pub list: String,
    pub index: usize,
}
impl Block {
    pub fn new(list: &str, index: usize) -> Self {
        Self {
            list: list.into(),
            index,
        }
    }
}
/// A row of the layer list: `on` is the component an effect is shown under.
#[derive(Clone, Debug, Deserialize)]
pub struct Row {
    pub block: Block,
    pub on: Option<Block>,
}
/// One value to change. `null` removes it, so its default applies again.
#[derive(Clone, Debug, Deserialize)]
pub struct Edit {
    pub path: Vec<Value>,
    pub value: Value,
}
#[derive(Clone)]
struct Snapshot {
    doc: Document,
    data: Value,
    /// Blocks hidden in the editor only.
    hidden: BTreeSet<Block>,
}
pub struct Model {
    now: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Edits with the same gesture, such as one slider drag, undo together.
    gesture: Option<u64>,
    pub path: Option<PathBuf>,
    saved: Value,
    /// File contents when last read or written, to notice outside changes.
    disk: Option<String>,
    pub warnings: Vec<String>,
    /// Suggested file name for documents that were never saved.
    pub suggestion: PathBuf,
}
/// What the interface shows.
#[derive(Serialize)]
pub struct View {
    doc: Value,
    path: Option<String>,
    title: String,
    dirty: bool,
    undo: bool,
    redo: bool,
    hidden: Vec<Block>,
    milkdrop: bool,
    warnings: Vec<String>,
    /// Why the document cannot be drawn, if it cannot.
    invalid: Option<String>,
}
/// A refused edit.
#[derive(Clone, Debug, Serialize)]
pub struct Refused {
    pub message: String,
    pub shaders: Vec<ShaderProblem>,
}
impl From<anyhow::Error> for Refused {
    fn from(e: anyhow::Error) -> Self {
        Self {
            message: format!("{e:#}"),
            shaders: vec![],
        }
    }
}
type Change<T = ()> = Result<T, Refused>;

fn data(doc: &Document) -> Result<Value> {
    Ok(serde_json::to_value(doc.to_table()?)?)
}
fn blocks<'a>(data: &'a mut Value, list: &str) -> Result<&'a mut Vec<Value>> {
    ensure!(LISTS.contains(&list), "unknown list {list:?}");
    let root = data.as_object_mut().context("invalid document")?;
    root.entry(list)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("invalid list")
}
/// Whether an effect is drawn over what it is on, as `effects::Source` decides.
fn in_front(effect: &Value) -> bool {
    match effect["layer"].as_str() {
        Some(layer) => layer == "front",
        None => {
            !targets(effect).is_empty()
                || effect["type"]
                    .as_str()
                    .is_some_and(|k| belviz::effects::find(k).is_ok_and(|e| e.atmosphere()))
        }
    }
}
fn targets(effect: &Value) -> Vec<String> {
    names(effect, "apply_to")
}
fn names(effect: &Value, key: &str) -> Vec<String> {
    match &effect[key] {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => vec![],
    }
}
fn set_targets(effect: &mut Value, ids: Vec<String>) {
    set_names(effect, "apply_to", ids);
}
fn set_names(effect: &mut Value, key: &str, ids: Vec<String>) {
    let Some(map) = effect.as_object_mut() else {
        return;
    };
    match ids.len() {
        0 => map.remove(key),
        1 => map.insert(key.into(), json!(ids[0])),
        _ => map.insert(key.into(), json!(ids)),
    };
}
fn ids(data: &Value) -> Vec<&str> {
    COMPONENTS
        .iter()
        .filter_map(|l| data[l].as_array())
        .flatten()
        .filter_map(|b| b["id"].as_str())
        .collect()
}
fn unique(data: &Value, base: &str) -> String {
    let used = ids(data);
    let base = if base.is_empty() || base == "all" {
        "item"
    } else {
        base
    };
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_owned()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|id| !used.contains(&id.as_str()))
        .unwrap()
}
/// A readable id for a component, from what it shows.
fn suggest_id(list: &str, block: &Value) -> String {
    match (list, block["type"].as_str()) {
        ("waveform", Some("spectrum" | "ring")) => return "spectrum".into(),
        ("waveform", _) => return "wave".into(),
        ("shape", Some(kind)) => return kind.into(),
        ("particles", _) => return "particles".into(),
        _ => (),
    }
    let text = block[if list == "image" { "source" } else { "value" }]
        .as_str()
        .unwrap_or("");
    if let Some((_, rest)) = text.split_once("${track.") {
        return rest.split('}').next().unwrap_or("item").to_owned();
    }
    let stem = if list == "image" {
        Path::new(text)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        text.to_owned()
    };
    let id: String = stem
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(24)
        .collect();
    let id = id.trim_matches('-').to_owned();
    if id.is_empty() {
        list.to_owned()
    } else {
        id
    }
}

impl Model {
    pub fn new(doc: Document) -> Result<Self> {
        let data = data(&doc)?;
        Ok(Self {
            saved: data.clone(),
            now: Snapshot {
                doc,
                data,
                hidden: BTreeSet::new(),
            },
            undo: vec![],
            redo: vec![],
            gesture: None,
            path: None,
            disk: None,
            warnings: vec![],
            suggestion: "Untitled.belviz".into(),
        })
    }
    pub fn open(path: &Path) -> Result<Self> {
        let path = std::path::absolute(path)?;
        let name = path.to_str().context("file name is not valid text")?;
        let (doc, mut warnings) =
            Document::open(name).with_context(|| format!("Cannot open {}", path.display()))?;
        let imported = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("milk"));
        if let Ok((_, more)) = doc.compile_report() {
            warnings.extend(more);
        }
        let mut model = Self::new(doc)?;
        model.warnings = warnings;
        if imported {
            model.suggestion = path.with_extension("belviz");
            // Nothing is on disk as .belviz yet.
            model.saved = Value::Null;
        } else {
            model.disk = Some(std::fs::read_to_string(&path)?);
            model.path = Some(path);
        }
        Ok(model)
    }
    pub fn view(&self) -> View {
        let file = self.path.as_deref().unwrap_or(&self.suggestion);
        View {
            doc: self.now.data.clone(),
            path: self.path.as_ref().map(|p| p.display().to_string()),
            title: file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            dirty: self.dirty(),
            undo: !self.undo.is_empty(),
            redo: !self.redo.is_empty(),
            hidden: self.now.hidden.iter().cloned().collect(),
            milkdrop: self.now.doc.is_milkdrop(),
            warnings: self.warnings.clone(),
            invalid: self.now.doc.compile().err().map(|e| format!("{e:#}")),
        }
    }
    pub fn dirty(&self) -> bool {
        self.now.data != self.saved
    }
    pub fn directory(&self) -> &Path {
        self.now.doc.directory()
    }
    pub fn block(&self, block: &Block) -> Option<&Value> {
        self.now.data.get(&block.list)?.get(block.index)
    }
    /// An image placed from the song without a picture of its own.
    pub fn needs_cover(&self) -> bool {
        self.now.data["image"].as_array().is_some_and(|images| {
            images
                .iter()
                .any(|i| i["source"] == "${track.cover}" && i["fallback"].is_null())
        })
    }

    /// The preset to draw: hidden blocks are made transparent, which keeps
    /// everything else running.
    pub fn preset(&self) -> Result<Preset> {
        if self.now.hidden.is_empty() {
            return self.now.doc.compile();
        }
        let mut data = self.now.data.clone();
        for b in &self.now.hidden {
            let keys: &[&str] = match b.list.as_str() {
                "shape" => &["opacity", "outline_opacity"],
                "particles" => &["brightness", "size"],
                _ => &["opacity"],
            };
            for key in keys {
                data[b.list.as_str()][b.index][*key] = json!(0);
            }
        }
        self.parse(&data)?.compile()
    }
    fn parse(&self, data: &Value) -> Result<Document> {
        Ok(self
            .now
            .doc
            .with_contents(serde_json::from_value(data.clone())?))
    }

    /// Apply a change if the result is a valid document.
    fn commit(&mut self, data: Value, hidden: BTreeSet<Block>, gesture: Option<u64>) -> Change {
        if data == self.now.data && hidden == self.now.hidden {
            return Ok(());
        }
        let doc = self
            .parse(&data)
            .map_err(|e| anyhow::anyhow!(friendly(&format!("{e:#}"))))?;
        // A file that was already broken when opened can be repaired step by step.
        if let Err(e) = doc.compile() {
            if self.now.doc.compile().is_ok() {
                return Err(e.into());
            }
        } else if shaders(&data) != shaders(&self.now.data) {
            let problems = doc.check_shaders()?;
            let already = self.now.doc.check_shaders().unwrap_or_default();
            if let Some(first) = problems.iter().find(|p| !already.contains(p)) {
                let message = match first.line {
                    Some(line) => format!("Line {line}: {}", first.message),
                    None => first.message.clone(),
                };
                return Err(Refused {
                    message,
                    shaders: problems,
                });
            }
        }
        let same = gesture.is_some() && gesture == self.gesture && !self.undo.is_empty();
        if !same {
            self.undo.push(self.now.clone());
            if self.undo.len() > UNDO {
                self.undo.remove(0);
            }
        }
        self.gesture = gesture;
        self.redo.clear();
        // Keep the short form the library would write.
        let data = crate::model::data(&doc)?;
        self.now = Snapshot { doc, data, hidden };
        Ok(())
    }
    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.now, previous));
            self.gesture = None;
        }
    }
    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.now, next));
            self.gesture = None;
        }
    }

    pub fn set(&mut self, edits: &[Edit], gesture: Option<u64>) -> Change {
        let mut data = self.now.data.clone();
        for edit in edits {
            if let [list, index, key] = edit.path.as_slice() {
                if key == "id" && COMPONENTS.iter().any(|l| list == l) {
                    let before = data[list.as_str().unwrap()][index.as_u64().unwrap_or(0) as usize]
                        ["id"]
                        .clone();
                    rename(&mut data, before.as_str(), edit.value.as_str())?;
                }
            }
            put(&mut data, &edit.path, &edit.value)?;
        }
        let hidden = self.now.hidden.clone();
        self.commit(data, hidden, gesture)
    }

    pub fn add(&mut self, list: &str, mut block: Value) -> Change<Block> {
        let mut data = self.now.data.clone();
        if COMPONENTS.contains(&list) && block["id"].is_null() {
            block["id"] = json!(unique(&data, &suggest_id(list, &block)));
        }
        // New components go on top of everything.
        if COMPONENTS.contains(&list) {
            let stack = Self::stack(&data);
            let rank = |l: &str| STACK.iter().position(|s| *s == l);
            let top = stack
                .iter()
                .filter_map(|b| data[&b.list][b.index]["z"].as_i64())
                .max()
                .unwrap_or(0);
            if top != 0 || stack.iter().any(|b| rank(&b.list) > rank(list)) {
                block["z"] = json!(top + 1);
            }
        }
        let items = blocks(&mut data, list)?;
        items.push(block);
        let index = items.len() - 1;
        self.commit(data, self.now.hidden.clone(), None)?;
        Ok(Block::new(list, index))
    }
    /// Turn feedback, post-processing or the foreground on or off.
    pub fn toggle(&mut self, name: &str, on: bool) -> Change {
        if !SINGLES.contains(&name) {
            return Err(anyhow::anyhow!("unknown section {name:?}").into());
        }
        let mut data = self.now.data.clone();
        let root = data.as_object_mut().context("invalid document")?;
        if !on {
            root.remove(name);
        } else if !root.contains_key(name) {
            root.insert(
                name.into(),
                schema::template(name, None).context("no template")?,
            );
        }
        self.commit(data, self.now.hidden.clone(), None)
    }
    /// Run several changes as one undo step, or none of them.
    fn together<T>(&mut self, f: impl FnOnce(&mut Self) -> Change<T>) -> Change<T> {
        let start = self.now.clone();
        let (undo, redo) = (
            std::mem::take(&mut self.undo),
            std::mem::take(&mut self.redo),
        );
        let result = f(self);
        let changed = result.is_ok() && !self.undo.is_empty();
        self.undo = undo;
        self.gesture = None;
        if changed {
            self.undo.push(start);
            if self.undo.len() > UNDO {
                self.undo.remove(0);
            }
        } else {
            self.redo = redo;
            if result.is_err() {
                self.now = start;
            }
        }
        result
    }
    /// Copy blocks; each copy is drawn right above its original. Returns the
    /// copies, starting with the one of the first block.
    pub fn duplicate_all(&mut self, blocks: &[Block]) -> Change<Vec<Block>> {
        let mut order = blocks.to_vec();
        order.sort();
        order.dedup();
        self.together(|m| {
            // From the last one, so the places of the others stay valid.
            for block in order.iter().rev() {
                m.duplicate(block)?;
            }
            Ok(())
        })?;
        Ok(blocks
            .iter()
            .map(|b| {
                let before = order
                    .iter()
                    .filter(|o| o.list == b.list && o.index < b.index)
                    .count();
                Block::new(&b.list, b.index + before + 1)
            })
            .collect())
    }
    /// Copy a block. The copy of a component gets its own copies of the
    /// effects on it and joins the effects it shares with others.
    fn duplicate(&mut self, block: &Block) -> Change<Block> {
        let mut data = self.now.data.clone();
        let mut copy = self.block(block).context("nothing to duplicate")?.clone();
        if block.list == "effect"
            && copy["type"]
                .as_str()
                .is_some_and(|k| belviz::effects::find(k).is_ok_and(|e| e.atmosphere()))
        {
            return Err(anyhow::anyhow!(
                "The scene can have only one {}",
                copy["type"].as_str().unwrap_or("")
            )
            .into());
        }
        let old = copy["id"].as_str().map(str::to_owned);
        let mut hidden = self.remap(&block.list, |i| {
            Some(if i > block.index { i + 1 } else { i })
        });
        if let Some(old) = old {
            let base = old
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .trim_end_matches('-');
            let id = unique(&data, if base.is_empty() { &old } else { base });
            copy["id"] = json!(id);
            let effects = std::mem::take(blocks(&mut data, "effect")?);
            let (mut all, mut off) = (Vec::new(), BTreeSet::new());
            for (i, mut effect) in effects.into_iter().enumerate() {
                let mut left = names(&effect, "exclude");
                if left.contains(&old) {
                    left.push(id.clone());
                    set_names(&mut effect, "exclude", left);
                }
                let mut on = targets(&effect);
                let own = (on == [old.clone()]).then(|| {
                    let mut own = effect.clone();
                    own["apply_to"] = json!(id);
                    own
                });
                if own.is_none() && on.contains(&old) {
                    on.push(id.clone());
                    set_targets(&mut effect, on);
                }
                for e in [Some(effect), own].into_iter().flatten() {
                    if hidden.contains(&Block::new("effect", i)) {
                        off.insert(Block::new("effect", all.len()));
                    }
                    all.push(e);
                }
            }
            hidden.retain(|b| b.list != "effect");
            hidden.extend(off);
            *blocks(&mut data, "effect")? = all;
        }
        // Shift it so that the copy can be seen and grabbed.
        if let Some(position) = copy.get_mut("position").and_then(Value::as_array_mut) {
            for v in position {
                if let Some(x) = v.as_f64() {
                    *v = json!(((x + 0.03) * 1000.).round() / 1000.);
                }
            }
        }
        // Right after the original, with the same `z`, is right above it.
        let next = Block::new(&block.list, block.index + 1);
        blocks(&mut data, &block.list)?.insert(next.index, copy);
        self.commit(data, hidden, None)?;
        Ok(next)
    }
    /// Delete rows of the layer list. A shared effect only leaves the
    /// component it was picked on.
    pub fn remove_all(&mut self, rows: &[Row]) -> Change {
        let mut rows = rows.to_vec();
        rows.sort_by(|a, b| b.block.cmp(&a.block));
        // Effects first, as they can go away with their components.
        rows.sort_by_key(|r| r.block.list != "effect");
        self.together(|m| {
            for Row { block, on } in &rows {
                let on = on.as_ref().filter(|_| {
                    let on = m.block(block).map(targets).unwrap_or_default();
                    block.list == "effect"
                        && (on.len() > 1 || on.first().is_some_and(|t| t == "all"))
                });
                match on {
                    Some(on) => m.detach(block.index, on)?,
                    None => m.remove(block)?,
                }
            }
            Ok(())
        })
    }
    fn remove(&mut self, block: &Block) -> Change {
        let mut data = self.now.data.clone();
        let items = blocks(&mut data, &block.list)?;
        if block.index >= items.len() {
            return Err(anyhow::anyhow!("nothing to delete").into());
        }
        let gone = items.remove(block.index);
        let mut hidden = self.remap(&block.list, |i| match i.cmp(&block.index) {
            std::cmp::Ordering::Less => Some(i),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(i - 1),
        });
        if let Some(id) = gone["id"].as_str() {
            // Effects that were only on this component go with it; without a
            // target they would spread over the whole scene.
            let empty = COMPONENTS
                .iter()
                .all(|l| data[l].as_array().is_none_or(|a| a.is_empty()));
            let mut kept = Vec::new();
            let effects = std::mem::take(blocks(&mut data, "effect")?);
            let mut moved = BTreeSet::new();
            for (i, mut effect) in effects.into_iter().enumerate() {
                let mut left = names(&effect, "exclude");
                if left.iter().any(|t| t == id) {
                    left.retain(|t| t != id);
                    set_names(&mut effect, "exclude", left);
                }
                let mut on = targets(&effect);
                let before = on.len();
                on.retain(|t| t != id && !(t == "all" && empty));
                if on.len() != before {
                    if on.is_empty() {
                        continue;
                    }
                    set_targets(&mut effect, on);
                }
                if hidden.contains(&Block::new("effect", i)) {
                    moved.insert(Block::new("effect", kept.len()));
                }
                kept.push(effect);
            }
            hidden.retain(|b| b.list != "effect");
            hidden.extend(moved);
            *blocks(&mut data, "effect")? = kept;
        }
        self.commit(data, hidden, None)
    }
    /// Components of every kind from the lowest to the highest, as drawn.
    fn stack(data: &Value) -> Vec<Block> {
        let z = |b: &Block| data[&b.list][b.index]["z"].as_i64().unwrap_or(0);
        let mut all: Vec<Block> = STACK
            .iter()
            .flat_map(|list| {
                (0..data[list].as_array().map_or(0, Vec::len)).map(|i| Block::new(list, i))
            })
            .collect();
        all.sort_by_key(z);
        all
    }
    /// Move a block to the place of another one.
    pub fn reorder(&mut self, block: &Block, to: &Block) -> Change<Block> {
        let mut data = self.now.data.clone();
        if self.block(block).is_none()
            || self.block(to).is_none()
            || (block.list == "effect") != (to.list == "effect")
        {
            return Err(anyhow::anyhow!("invalid position").into());
        }
        let stack = Self::stack(&data);
        let plain = stack.iter().all(|b| data[&b.list][b.index]["z"].is_null());
        if block.list != "effect" && (block.list != to.list || !plain) {
            let place = |b: &Block| {
                stack
                    .iter()
                    .position(|s| s == b)
                    .context("invalid position")
            };
            let (from, to) = (place(block)?, place(to)?);
            let mut stack = stack.clone();
            let moved = stack.remove(from);
            stack.insert(to, moved);
            for (z, b) in stack.iter().enumerate() {
                data[&b.list][b.index]["z"] = json!(z);
            }
            self.commit(data, self.now.hidden.clone(), None)?;
            return Ok(block.clone());
        }
        let place = if block.list == "effect" {
            self.block(to).map(in_front)
        } else {
            None
        };
        let to = to.index;
        let items = blocks(&mut data, &block.list)?;
        if let Some(front) = place.filter(|f| *f != in_front(&items[block.index])) {
            // Behind and in front are separate places; take the one of the target.
            items[block.index]["layer"] = json!(if front { "front" } else { "back" });
        }
        let item = items.remove(block.index);
        items.insert(to, item);
        let from = block.index;
        let hidden = self.remap(&block.list, |i| {
            Some(if i == from {
                to
            } else if from < i && i <= to {
                i - 1
            } else if to <= i && i < from {
                i + 1
            } else {
                i
            })
        });
        self.commit(data, hidden, None)?;
        Ok(Block::new(&block.list, to))
    }
    /// Move several components next to each other, to the place of another one.
    /// The first block is the one held by the pointer.
    pub fn reorder_all(&mut self, moved: &[Block], to: &Block) -> Change<Vec<Block>> {
        let first = moved.first().context("nothing to move")?;
        if moved.len() == 1 || first.list == "effect" {
            return Ok(vec![self.reorder(first, to)?]);
        }
        let mut data = self.now.data.clone();
        let stack = Self::stack(&data);
        let place = |b: &Block| {
            stack
                .iter()
                .position(|s| s == b)
                .context("invalid position")
        };
        let up = place(to)? > place(first)?;
        if !moved.contains(to) {
            let (group, mut rest): (Vec<Block>, Vec<Block>) =
                stack.iter().cloned().partition(|b| moved.contains(b));
            let at = rest
                .iter()
                .position(|b| b == to)
                .context("invalid position")?
                + usize::from(up);
            rest.splice(at..at, group);
            for (z, b) in rest.iter().enumerate() {
                data[&b.list][b.index]["z"] = json!(z);
            }
            self.commit(data, self.now.hidden.clone(), None)?;
        }
        Ok(moved.to_vec())
    }
    fn remap(&self, list: &str, f: impl Fn(usize) -> Option<usize>) -> BTreeSet<Block> {
        self.now
            .hidden
            .iter()
            .filter_map(|b| {
                if b.list == list {
                    Some(Block::new(list, f(b.index)?))
                } else {
                    Some(b.clone())
                }
            })
            .collect()
    }
    pub fn hide(&mut self, block: Block, on: bool) -> Change {
        self.block(&block).context("nothing to hide")?;
        // Not an edit of the document, so not an undo step either.
        if on {
            self.now.hidden.insert(block);
        } else {
            self.now.hidden.remove(&block);
        }
        Ok(())
    }

    /// Give a component an id if it has none. Returns the id.
    fn identify(data: &mut Value, component: &Block) -> Result<String> {
        ensure!(
            COMPONENTS.contains(&component.list.as_str()),
            "effects cannot be put on other effects"
        );
        let block = data[component.list.as_str()]
            .get(component.index)
            .context("no such component")?;
        ensure!(
            block["milk"].is_null(),
            "effects cannot follow a MilkDrop waveform"
        );
        if let Some(id) = block["id"].as_str() {
            return Ok(id.to_owned());
        }
        let id = unique(data, &suggest_id(&component.list, block));
        data[component.list.as_str()][component.index]["id"] = json!(id);
        Ok(id)
    }
    pub fn add_effect(&mut self, kind: &str, on: Option<&Block>) -> Change<Block> {
        let weather = belviz::effects::find(kind)?.atmosphere();
        let mut data = self.now.data.clone();
        if weather {
            // One is enough for the whole scene: show it instead of adding another.
            let all = blocks(&mut data, "effect")?;
            if let Some(i) = all.iter().position(|e| e["type"] == kind) {
                return Ok(Block::new("effect", i));
            }
        }
        let mut effect = json!({ "type": kind });
        if let Some(component) = on.filter(|_| !weather) {
            effect["apply_to"] = json!(Self::identify(&mut data, component)?);
        }
        let items = blocks(&mut data, "effect")?;
        items.push(effect);
        let index = items.len() - 1;
        self.commit(data, self.now.hidden.clone(), None)?;
        Ok(Block::new("effect", index))
    }
    /// Move an effect from one component to another; None is the whole scene.
    /// The other components of a shared effect keep it.
    pub fn move_effect(
        &mut self,
        effect: usize,
        from: Option<&Block>,
        to: Option<&Block>,
    ) -> Change {
        let mut data = self.now.data.clone();
        let from = from.map(|b| Self::identify(&mut data, b)).transpose()?;
        let to = to.map(|b| Self::identify(&mut data, b)).transpose()?;
        let all: Vec<String> = ids(&data).into_iter().map(str::to_owned).collect();
        let item = blocks(&mut data, "effect")?
            .get_mut(effect)
            .context("no such effect")?;
        if to.is_some()
            && item["type"]
                .as_str()
                .is_some_and(|k| belviz::effects::find(k).is_ok_and(|e| e.atmosphere()))
        {
            return Err(anyhow::anyhow!(
                "It covers the whole scene; choose its layers in its settings"
            )
            .into());
        }
        let mut list = targets(item);
        if list.iter().any(|t| t == "all") {
            list = all;
        }
        match to {
            // The scene cannot be shared with components.
            None => list.clear(),
            Some(to) => {
                list.retain(|t| Some(t) != from.as_ref() && *t != to);
                list.push(to);
            }
        }
        set_targets(item, list);
        self.commit(data, self.now.hidden.clone(), None)
    }
    /// Keep rain, snow or smoke off a component, or let it on again.
    pub fn exclude(&mut self, effect: usize, block: &Block, on: bool) -> Change {
        let mut data = self.now.data.clone();
        let id = Self::identify(&mut data, block)?;
        let item = blocks(&mut data, "effect")?
            .get_mut(effect)
            .context("no such effect")?;
        let mut list = names(item, "exclude");
        list.retain(|t| *t != id);
        if on {
            list.push(id);
        }
        set_names(item, "exclude", list);
        self.commit(data, self.now.hidden.clone(), None)
    }
    /// Take a shared effect off one component; the others keep it.
    fn detach(&mut self, effect: usize, from: &Block) -> Change {
        let mut data = self.now.data.clone();
        let from = Self::identify(&mut data, from)?;
        let all: Vec<String> = ids(&data).into_iter().map(str::to_owned).collect();
        let item = blocks(&mut data, "effect")?
            .get_mut(effect)
            .context("no such effect")?;
        let mut list = targets(item);
        if list.iter().any(|t| t == "all") {
            list = all;
        }
        list.retain(|t| *t != from);
        if list.is_empty() {
            return self.remove(&Block::new("effect", effect));
        }
        set_targets(item, list);
        self.commit(data, self.now.hidden.clone(), None)
    }
    /// Give every component of a shared effect a copy of its own.
    pub fn separate(&mut self, effect: usize) -> Change {
        let mut data = self.now.data.clone();
        let all: Vec<String> = ids(&data).into_iter().map(str::to_owned).collect();
        let items = blocks(&mut data, "effect")?;
        let item = items.get(effect).context("no such effect")?.clone();
        let mut list = targets(&item);
        if list.iter().any(|t| t == "all") {
            list = all;
        }
        if list.len() < 2 {
            return Ok(());
        }
        let extra = list.len() - 1;
        let copies = list.into_iter().map(|id| {
            let mut copy = item.clone();
            copy["apply_to"] = json!(id);
            copy
        });
        items.splice(effect..=effect, copies);
        let mut hidden = self.remap("effect", |i| Some(if i > effect { i + extra } else { i }));
        if hidden.contains(&Block::new("effect", effect)) {
            hidden.extend((1..=extra).map(|i| Block::new("effect", effect + i)));
        }
        self.commit(data, hidden, None)
    }

    /// How to refer to a chosen file: relative when it is in the preset's
    /// folder, so that the folder can be moved.
    pub fn reference(&self, file: &Path) -> Result<String> {
        let file = file.canonicalize()?;
        let name = match self.path.as_ref().and(self.directory().canonicalize().ok()) {
            Some(dir) => file.strip_prefix(dir).unwrap_or(&file),
            None => &file,
        };
        Ok(name
            .to_str()
            .context("file name is not valid text")?
            .replace('\\', "/"))
    }

    /// Save a copy of a built-in shader next to the preset and use it.
    pub fn customise(&mut self, effect: usize) -> Change<PathBuf> {
        let path = self
            .path
            .clone()
            .context("Save the preset first, so the shader has a place to go")?;
        let kind = self
            .block(&Block::new("effect", effect))
            .context("no such effect")?["type"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let built_in = belviz::effects::find(&kind)?;
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for n in 1..1000 {
            let name = if n == 1 {
                format!("{stem}-{kind}.wgsl")
            } else {
                format!("{stem}-{kind}-{n}.wgsl")
            };
            let file = path.with_file_name(&name);
            // create_new: never replace a shader that may have been edited.
            match std::fs::File::create_new(&file) {
                Ok(mut f) => {
                    std::io::Write::write_all(&mut f, built_in.shader.as_bytes())
                        .context("write shader")?;
                    let edit = Edit {
                        path: vec![json!("effect"), json!(effect), json!("shader")],
                        value: json!(name),
                    };
                    self.set(&[edit], None)?;
                    return Ok(file);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(anyhow::Error::from(e)
                        .context(format!("create {}", file.display()))
                        .into())
                }
            }
        }
        Err(anyhow::anyhow!("too many copies of {stem}-{kind}.wgsl").into())
    }
    fn shader_file(&self, effect: usize) -> Result<PathBuf> {
        let name = self
            .block(&Block::new("effect", effect))
            .and_then(|e| e["shader"].as_str())
            .context("this effect uses the built-in shader")?;
        // Only files that belong to the preset may be changed from here.
        ensure!(
            Path::new(name).is_relative()
                && !name.split(['/', '\\']).any(|p| p == "..")
                && name.ends_with(".wgsl"),
            "{name} is outside the preset's folder, so it can only be edited there"
        );
        Ok(self.directory().join(name))
    }
    pub fn read_shader(&self, effect: usize) -> Result<String> {
        let file = self.shader_file(effect)?;
        std::fs::read_to_string(&file).with_context(|| format!("read {}", file.display()))
    }
    /// Write a custom effect shader if it compiles.
    pub fn write_shader(&self, effect: usize, text: &str) -> Change {
        let file = self.shader_file(effect)?;
        let before = std::fs::read_to_string(&file).context("read shader")?;
        std::fs::write(&file, text).with_context(|| format!("write {}", file.display()))?;
        let problems = self.now.doc.check_shaders();
        let bad = match &problems {
            Ok(list) => list
                .iter()
                .find(|p| p.part == "effect" && p.index == effect),
            Err(_) => None,
        };
        if let Some(first) = bad {
            let message = match first.line {
                Some(line) => format!("Line {line}: {}", first.message),
                None => first.message.clone(),
            };
            std::fs::write(&file, before).context("restore shader")?;
            return Err(Refused {
                message,
                shaders: problems.unwrap_or_default(),
            });
        }
        Ok(())
    }

    /// True when another program changed the file since it was read.
    pub fn changed_outside(&self, path: &Path) -> bool {
        self.path.as_deref() == Some(path)
            && std::fs::read_to_string(path).is_ok_and(|text| Some(&text) != self.disk.as_ref())
    }
    pub fn save(&mut self, path: &Path) -> Result<()> {
        ensure!(
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("belviz")),
            "Presets are saved as .belviz files"
        );
        let path = std::path::absolute(path)?;
        let parent = path.parent().context("no folder")?.to_owned();
        let mut data = self.now.data.clone();
        if parent.canonicalize().ok() != self.directory().canonicalize().ok() {
            // Pictures and fonts stay where they are when the preset moves.
            for (list, keys) in [
                ("image", ["source", "fallback"]),
                ("text", ["font", "font"]),
            ] {
                for block in data
                    .get_mut(list)
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    for key in keys {
                        let file = block[key].as_str().map(|f| self.directory().join(f));
                        if let Some(file) = file.filter(|f| f.is_file()) {
                            let name = file
                                .strip_prefix(&parent)
                                .map(Path::to_owned)
                                .or_else(|_| file.canonicalize())?;
                            block[key] =
                                json!(name.to_str().context("file name is not valid text")?);
                        }
                    }
                }
            }
        }
        let name = path.to_str().context("file name is not valid text")?;
        self.parse(&data)?.save(name)?;
        let doc = Document::load(name)?;
        self.disk = Some(std::fs::read_to_string(&path)?);
        self.now.data = crate::model::data(&doc)?;
        self.now.doc = doc;
        self.saved = self.now.data.clone();
        self.path = Some(path);
        self.gesture = None;
        // Older steps must keep working from the new place and text.
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            let contents = serde_json::from_value(step.data.clone())?;
            step.doc = self.now.doc.with_contents(contents);
        }
        Ok(())
    }
}
fn shaders(data: &Value) -> [&Value; 5] {
    ["fragment", "foreground", "pixel_warp", "feedback", "effect"].map(|k| match k {
        // Only shader files matter, not parameter values.
        "effect" | "feedback" => &Value::Null,
        _ => &data[k],
    })
}
/// serde's wording for a wrong value is about Rust types.
fn friendly(message: &str) -> String {
    if message.contains("untagged enum Value") {
        "Expected a number or a formula".into()
    } else {
        message.to_owned()
    }
}
/// Follow a renamed component in every effect that uses it.
fn rename(data: &mut Value, from: Option<&str>, to: Option<&str>) -> Result<()> {
    let Some(from) = from.filter(|f| Some(*f) != to) else {
        return Ok(());
    };
    let effects = data
        .get_mut("effect")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten();
    for effect in effects {
        for key in ["apply_to", "exclude"] {
            let mut list = names(effect, key);
            if !list.iter().any(|t| t == from) {
                continue;
            }
            let Some(to) = to else {
                bail!("An effect uses this name; detach it before removing the name")
            };
            list.iter_mut()
                .filter(|t| *t == from)
                .for_each(|t| *t = to.to_owned());
            set_names(effect, key, list);
        }
    }
    Ok(())
}
fn put(data: &mut Value, path: &[Value], value: &Value) -> Result<()> {
    let (last, parents) = path.split_last().context("empty path")?;
    let mut at = data;
    for step in parents {
        at = match step {
            Value::String(key) => at.get_mut(key.as_str()),
            Value::Number(i) => at.get_mut(i.as_u64().context("invalid index")? as usize),
            _ => None,
        }
        .with_context(|| format!("no {step} in the document"))?;
    }
    match (last, at) {
        (Value::String(key), Value::Object(map)) if value.is_null() => {
            map.remove(key);
        }
        (Value::String(key), Value::Object(map)) => {
            map.insert(key.clone(), value.clone());
        }
        (Value::Number(i), Value::Array(list)) => {
            let i = i.as_u64().context("invalid index")? as usize;
            *list.get_mut(i).context("index out of range")? = value.clone();
        }
        _ => bail!("cannot set {last}"),
    }
    Ok(())
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
