//! Writes an edited document back into the text it came from, so comments,
//! order and number formatting survive for everything that did not change.
use crate::Document;
use anyhow::{Context, Result};
use toml::{Table, Value};
use toml_edit::{ArrayOfTables, DocumentMut, Item};

/// Serialised form with floats as short as the f32 they came from.
pub fn tree(doc: &Document) -> Result<Table> {
    let mut table = Table::try_from(doc).context("serialize BelViz document")?;
    table.iter_mut().for_each(|(_, v)| shorten(v));
    Ok(table)
}
fn shorten(value: &mut Value) {
    match value {
        Value::Float(x) if x.is_finite() && (*x as f32) as f64 == *x => {
            *x = (*x as f32).to_string().parse().unwrap_or(*x);
        }
        Value::Array(list) => list.iter_mut().for_each(shorten),
        Value::Table(table) => table.iter_mut().for_each(|(_, v)| shorten(v)),
        _ => (),
    }
}

pub fn merge(text: &str, doc: &Document) -> Result<String> {
    let old = tree(&Document::from_toml(text)?)?;
    let new = tree(doc)?;
    let mut edit: DocumentMut = text.parse().context("invalid TOML")?;
    for (alias, name) in [("shapes", "shape"), ("postprocessing", "post")] {
        if edit.contains_key(alias) && old.get(name) != new.get(name) {
            if let Some(item) = edit.remove(alias) {
                edit.insert(name, item);
            }
        }
    }
    merge_table(edit.as_table_mut(), &old, &new)?;
    let merged = edit.to_string();
    // The short form is a convenience; the content must always be exact.
    let exact = Document::from_toml(&merged).and_then(|d| tree(&d));
    if exact.is_ok_and(|t| t == new) {
        Ok(merged)
    } else {
        doc.to_toml()
    }
}

/// A value as it would appear in a fresh file.
fn fresh(key: &str, value: &Value) -> Result<Item> {
    let table = Table::from_iter([(key.to_owned(), value.clone())]);
    let mut doc: DocumentMut = toml::to_string_pretty(&table)?.parse()?;
    let mut item = doc.remove(key).context("empty value")?;
    tidy_item(&mut item);
    Ok(item)
}
/// Whole numbers without ".0" and lists on one line, as people write them.
fn tidy_item(item: &mut Item) {
    match item {
        Item::Value(v) => tidy(v),
        Item::Table(t) => t.iter_mut().for_each(|(_, i)| tidy_item(i)),
        Item::ArrayOfTables(list) => list
            .iter_mut()
            .for_each(|t| t.iter_mut().for_each(|(_, i)| tidy_item(i))),
        Item::None => (),
    }
}
fn tidy(value: &mut toml_edit::Value) {
    let whole = value
        .as_float()
        .filter(|x| x.fract() == 0. && x.abs() < 1e9);
    if let Some(x) = whole {
        let decor = value.decor().clone();
        *value = (x as i64).into();
        *value.decor_mut() = decor;
    } else if let Some(list) = value.as_array_mut() {
        list.iter_mut().for_each(tidy);
        list.fmt();
    }
}
fn merge_table(edit: &mut toml_edit::Table, old: &Table, new: &Table) -> Result<()> {
    for key in old.keys().filter(|k| !new.contains_key(*k)) {
        edit.remove(key);
    }
    for (key, value) in new {
        let before = old.get(key);
        if before == Some(value) {
            continue;
        }
        match (edit.get_mut(key), before, value) {
            (Some(Item::Table(t)), Some(Value::Table(a)), Value::Table(b)) => {
                merge_table(t, a, b)?;
            }
            (Some(Item::ArrayOfTables(t)), Some(Value::Array(a)), Value::Array(b)) => {
                let merged = merge_blocks(key, t, a, b)?;
                *t = merged;
            }
            (Some(Item::Value(v)), _, _) => {
                let mut item = fresh(key, value)?;
                if let Some(next) = item.as_value_mut() {
                    *next.decor_mut() = v.decor().clone();
                }
                edit[key.as_str()] = item;
            }
            _ => {
                let mut item = fresh(key, value)?;
                let end = last_position(edit);
                match &mut item {
                    Item::Table(t) => place(t, end),
                    Item::ArrayOfTables(list) => list.iter_mut().for_each(|t| place(t, end)),
                    _ => (),
                }
                edit.insert(key, item);
            }
        }
    }
    Ok(())
}
fn last_position(table: &toml_edit::Table) -> usize {
    let mut last = table.position().unwrap_or(0);
    for (_, item) in table.iter() {
        match item {
            Item::Table(t) => last = last.max(last_position(t)),
            Item::ArrayOfTables(list) => {
                last = list.iter().map(last_position).fold(last, usize::max)
            }
            _ => (),
        }
    }
    last
}
/// Tables print by position; nested ones stay with their parent.
fn place(table: &mut toml_edit::Table, position: usize) {
    table.set_position(position);
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(t) => place(t, position),
            Item::ArrayOfTables(list) => list.iter_mut().for_each(|t| place(t, position)),
            _ => (),
        }
    }
}
/// Find which old block each new one came from.
fn origins(old: &[Value], new: &[Value]) -> Vec<Option<usize>> {
    let mut found = vec![None; new.len()];
    let mut used = vec![false; old.len()];
    let tests: [fn(&Value, &Value) -> bool; 3] = [
        |a, b| a == b,
        |a, b| a.get("id").is_some() && a.get("id") == b.get("id"),
        |a, b| a.get("type") == b.get("type") && (a.get("id").is_none() || b.get("id").is_none()),
    ];
    for same in tests {
        for (j, block) in new.iter().enumerate() {
            if found[j].is_some() {
                continue;
            }
            // Prefer the same place, then the first free match.
            let i = std::iter::once(j)
                .chain(0..old.len())
                .find(|&i| i < old.len() && !used[i] && same(&old[i], block));
            if let Some(i) = i {
                used[i] = true;
                found[j] = Some(i);
            }
        }
    }
    found
}
fn merge_blocks(
    key: &str,
    edit: &ArrayOfTables,
    old: &[Value],
    new: &[Value],
) -> Result<ArrayOfTables> {
    let mut positions: Vec<_> = edit.iter().filter_map(|t| t.position()).collect();
    positions.sort_unstable();
    let mut out = ArrayOfTables::new();
    for (j, (origin, value)) in origins(old, new).into_iter().zip(new).enumerate() {
        let mut table = match origin.and_then(|i| Some((edit.get(i)?, old.get(i)?))) {
            Some((table, before)) => {
                let mut table = table.clone();
                if let (Some(a), Some(b)) = (before.as_table(), value.as_table()) {
                    merge_table(&mut table, a, b)?;
                }
                table
            }
            None => {
                let item = fresh(key, &Value::Array(vec![value.clone()]))?;
                let list = item.into_array_of_tables().ok();
                let mut table = list
                    .and_then(|l| l.into_iter().next())
                    .context("block is not a table")?;
                table.decor_mut().set_prefix("\n");
                table
            }
        };
        // Blocks past the old count follow the last one.
        if let Some(&p) = positions.get(j).or(positions.last()) {
            place(&mut table, p);
        }
        out.push(table);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const TEXT: &str = r##"# My preset
name = "t"   # title
version = 1
fragment = "fn visualize(uv: vec2f) -> vec3f { return vec3f(0.); }"

# the cover
[[image]]
id = "cover"
source = "a.png"
size = 0.40

[[text]]
id = "title"
value = "T"
size = 112 # big

# second
[[text]]
id = "artist"
value = "A"

# flames
[[effect]]
type = "fire"
apply_to = "cover"
height = 0.42
"##;
    fn edited(edit: impl Fn(&mut Document)) -> String {
        let mut doc = Document::from_toml(TEXT).unwrap();
        doc.original = Some(TEXT.into());
        edit(&mut doc);
        let text = doc.to_text().unwrap();
        // Whatever happens to the text, it must mean the edited document.
        let back = Document::from_toml(&text).unwrap();
        assert_eq!(tree(&back).unwrap(), tree(&doc).unwrap(), "{text}");
        text
    }
    fn number(v: f32) -> Option<crate::Value> {
        Some(crate::Value::Number(v))
    }
    #[test]
    fn untouched_documents_are_identical() {
        assert_eq!(edited(|_| ()), TEXT);
        for file in std::fs::read_dir("presets").unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "belviz") {
                let doc = Document::load(path.to_str().unwrap()).unwrap();
                let text = std::fs::read_to_string(&path).unwrap();
                assert_eq!(doc.to_text().unwrap(), text, "{}", path.display());
            }
        }
    }
    #[test]
    fn one_value_changes_one_line() {
        let text = edited(|d| d.text[0].size = number(96.5));
        assert_eq!(text, TEXT.replace("size = 112 # big", "size = 96.5 # big"));
        let text = edited(|d| d.image[0].opacity = number(0.1));
        assert_eq!(
            text,
            TEXT.replace("size = 0.40\n", "size = 0.40\nopacity = 0.1\n")
        );
        let text = edited(|d| d.image[0].size = None);
        assert_eq!(text, TEXT.replace("size = 0.40\n", ""));
    }
    #[test]
    fn moved_blocks_keep_their_comments() {
        let text = edited(|d| d.text.swap(0, 1));
        let at = |s: &str| {
            text.find(s)
                .unwrap_or_else(|| panic!("{s} missing in\n{text}"))
        };
        assert!(at("# second") < at("id = \"artist\"") && at("\"artist\"") < at("\"title\""));
        assert!(at("# big") > at("\"title\"") && at("# flames") > at("# big"));
    }
    #[test]
    fn added_and_deleted_blocks() {
        let text = edited(|d| {
            d.text.remove(0);
            let mut copy = d.image[0].clone();
            copy.id = Some("copy".into());
            d.image.push(copy);
            d.feedback = Some(crate::Feedback {
                decay: crate::Value::Number(0.9),
                zoom: Default::default(),
                rotation: Default::default(),
                warp: Default::default(),
                bass_response: Default::default(),
            });
        });
        assert!(!text.contains("# big") && text.contains("# second") && text.contains("# flames"));
        assert!(text.contains("[feedback]") && text.contains("decay = 0.9"));
        let copy = text.find("id = \"copy\"").unwrap();
        assert!(copy > text.find("id = \"cover\"").unwrap());
        assert!(copy < text.find("id = \"artist\"").unwrap(), "{text}");
    }
    #[test]
    fn new_blocks_read_like_handwritten_ones() {
        let text = edited(|d| {
            let mut copy = d.text[0].clone();
            copy.id = Some("copy".into());
            copy.position = Some([0.53, 0.5].map(crate::Value::Number));
            d.text.push(copy);
            d.image[0].size = number(1.);
        });
        assert!(text.contains("position = [0.53, 0.5]\n"), "{text}");
        assert_eq!(text.matches("size = 112").count(), 2, "{text}");
        assert!(
            !text.contains("112.0") && text.contains("size = 1\n"),
            "{text}"
        );
        assert!(text.contains("# big") && text.contains("# flames"));
    }
    #[test]
    fn first_block_of_a_kind() {
        let text = edited(|d| {
            d.particles = vec![toml::from_str("count = 64\nrate = 0.3").unwrap()];
            d.effect.clear();
        });
        assert!(text.contains("[[particles]]") && text.contains("rate = 0.3"));
        assert!(!text.contains("flames") && text.contains("# the cover"));
    }
    #[test]
    fn old_names_are_replaced_when_edited() {
        let source = TEXT.to_owned() + "\n[[shapes]]\ntype = \"circle\"\n";
        let mut doc = Document::from_toml(&source).unwrap();
        doc.original = Some(source.as_str().into());
        assert_eq!(doc.to_text().unwrap(), source);
        doc.shape[0].radius = number(0.3);
        let text = doc.to_text().unwrap();
        assert!(
            text.contains("[[shape]]") && !text.contains("[[shapes]]"),
            "{text}"
        );
        assert!(text.contains("# flames"));
    }
    #[test]
    fn floats_are_written_short() {
        let mut doc = Document::from_toml(TEXT).unwrap();
        doc.image[0].size = number(0.7);
        assert!(doc.to_toml().unwrap().contains("size = 0.7\n"));
    }
}
