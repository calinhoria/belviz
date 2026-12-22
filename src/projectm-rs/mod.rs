//! Direct MilkDrop loader. Compile preset state and shader programs once.
//! Native TOML deserialization is kept separate in Preset::load.
mod file;
use crate::{eel, expr::Expr, Preset};
use anyhow::{ensure, Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    path::Path,
};
pub struct Loaded {
    pub preset: Preset,
    pub warnings: Vec<String>,
    pub equations: usize,
    pub pixel_equations: usize,
    pub object_equations: usize,
    pub shaders: Vec<String>,
}
impl Loaded {
    pub fn report(&self) -> String {
        format!("MilkDrop: {} init/frame and {} per_pixel equations, {} custom equations compiled. WGSL stages: {:?}. Stereo PCM enables projectM audio analysis. Feedback decay applied once per frame.\n{}",self.equations,self.pixel_equations,self.object_equations,self.shaders,self.warnings.join("\n"))
    }
}
pub fn load(path: &Path) -> Result<Loaded> {
    ensure!(
        path.metadata()?.len() <= 4 * 1024 * 1024,
        "preset too large"
    );
    let bytes = std::fs::read(path)?;
    let name = path
        .file_stem()
        .context("missing filename")?
        .to_string_lossy();
    let mut loaded = parse(&name, &String::from_utf8_lossy(&bytes))?;
    loaded.preset.root = path.parent().unwrap_or(Path::new(".")).to_owned();
    Ok(loaded)
}
#[derive(Default)]
struct Fields {
    data: BTreeMap<String, String>,
    used: BTreeSet<String>,
    warnings: BTreeSet<String>,
}
impl Fields {
    fn number(&mut self, key: &str, default: f32) -> f32 {
        let Some(value) = self.data.get(key) else {
            return default;
        };
        self.used.insert(key.into());
        if let Ok(n) = value
            .trim()
            .split(['/', ';', ' '])
            .next()
            .unwrap()
            .parse::<f32>()
        {
            if n.is_finite() {
                return n;
            }
        }
        self.warnings
            .insert(format!("Invalid {key}, using {default}"));
        default
    }
    fn extras(&mut self, out: &mut Vec<crate::custom::Source>) -> Result<usize> {
        let mut count = 0;
        for kind in ["shape", "wave"] {
            for i in 0..4 {
                let prefix = format!("{kind}code_{i}_");
                let script = format!("{kind}_{i}_");
                let enabled = self.number(&format!("{prefix}enabled"), 0.) != 0.;
                let keys: Vec<_> = self
                    .data
                    .keys()
                    .filter(|k| k.starts_with(&prefix) || k.starts_with(&script))
                    .cloned()
                    .collect();
                if !enabled {
                    self.used.extend(keys);
                    continue;
                }
                let mut src = crate::custom::Source {
                    kind: kind.to_owned(),
                    persistent_points: kind == "wave",
                    wave_scale: (kind == "wave").then(|| self.number("fwavescale", 1.)),
                    projectm: true,
                    projectm_runtime: true,
                    ..Default::default()
                };
                let mut lines = BTreeMap::new();
                for key in keys {
                    if let Some(field) = key.strip_prefix(&prefix) {
                        if kind == "shape" && field == "image" {
                            self.used.insert(key.clone());
                            let image = self.data[&key].trim();
                            if !image.is_empty() {
                                src.image = Some(
                                    std::path::Path::new(image)
                                        .file_stem()
                                        .context("missing shape image name")?
                                        .to_string_lossy()
                                        .to_ascii_lowercase(),
                                );
                            }
                            continue;
                        }
                        let name = match field {
                            "bspectrum" => "spectrum_mode",
                            "busedots" => "dots",
                            "bdrawthick" | "thickoutline" => "thick",
                            "badditive" => "additive",
                            "num_inst" | "instances" => "num_inst",
                            _ => field,
                        };
                        if crate::custom::FIELDS.contains(&name) {
                            let value = self.number(&key, 0.);
                            src.params.insert(name.to_owned(), value);
                        }
                        continue;
                    }
                    let field = &key[script.len()..];
                    for (phase, start) in ["init", "per_frame", "per_point"].iter().enumerate() {
                        if let Some(index) = field
                            .strip_prefix(start)
                            .and_then(|v| v.trim_start_matches('_').parse::<u32>().ok())
                        {
                            self.used.insert(key.clone());
                            lines.insert(
                                (phase, index),
                                (key.clone(), self.data[&key].to_ascii_lowercase()),
                            );
                            break;
                        }
                    }
                }
                for (phase, key, line) in join_lines(
                    lines
                        .into_iter()
                        .map(|((phase, _), (key, line))| (phase, key, line)),
                ) {
                    for stmt in eel::statements(&line) {
                        let statement =
                            translation(stmt, &[], &BTreeMap::new(), &mut self.warnings);
                        if !src.accept(phase, &statement) {
                            self.warnings
                                .insert(format!("Skipped {key}: unsupported statement"));
                            continue;
                        }
                        count += 1;
                    }
                }
                out.push(src);
            }
        }
        Ok(count)
    }
}
// Numbered MilkDrop lines can split an equation across several keys.
// Keep the first key for diagnostics and never join across execution phases.
fn join_lines<P: PartialEq, K>(
    lines: impl IntoIterator<Item = (P, K, String)>,
) -> Vec<(P, K, String)> {
    let mut out: Vec<(P, K, String)> = Vec::new();
    let mut depth = 0i32;
    let merges = |c: u8| !c.is_ascii_whitespace() && !b";,()[]?:".contains(&c);
    for (phase, key, line) in lines {
        if line.is_empty() {
            continue;
        }
        let delta = line.matches('(').count() as i32 - line.matches(')').count() as i32;
        if let Some((prev, _, text)) = out.last_mut() {
            if *prev == phase && (depth > 0 || !text.ends_with(';')) {
                depth += delta;
                if !merges(*text.as_bytes().last().unwrap()) || !merges(line.as_bytes()[0]) {
                    text.push(' ');
                }
                text.push_str(&line);
                continue;
            }
        }
        depth = delta;
        out.push((phase, key, line));
    }
    out
}

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 60
        && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn qvar(name: &str) -> bool {
    name.strip_prefix('q')
        .and_then(|n| n.parse::<u32>().ok())
        .is_some_and(|n| (1..=32).contains(&n))
}
/// MilkDrop name of a script variable. Documents can also declare native
/// variables, which have no `m_` prefix and are not visible to MilkDrop code.
fn milk_name(name: &str) -> Option<&str> {
    name.strip_prefix("m_")
}
fn tokens(expr: &str) -> Vec<&str> {
    let mut parts = vec![];
    let mut rest = expr;
    while !rest.is_empty() {
        let len = rest
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count();
        let n = if len == 0 {
            rest.chars().next().unwrap().len_utf8()
        } else {
            len
        };
        parts.push(&rest[..n]);
        rest = &rest[n..];
    }
    parts
}
fn translation(
    rhs: &str,
    names: &[String],
    base: &BTreeMap<&str, f32>,
    _warnings: &mut BTreeSet<String>,
) -> String {
    let mut s = String::new();
    for token in tokens(rhs) {
        match token {
            "treb" => s.push_str("treble"),

            _ if names.iter().any(|n| milk_name(n) == Some(token)) => {
                s.push_str("m_");
                s.push_str(token);
            }
            _ if base.contains_key(token) => s.push_str(&format!("({})", base[token])),
            _ => s.push_str(token),
        }
    }
    s
}
fn pixel_shader(
    lines: &BTreeMap<u32, String>,
    base: &BTreeMap<&str, f32>,
    frame_names: &[String],
    warnings: &mut BTreeSet<String>,
) -> Result<(String, usize, Vec<String>)> {
    let mut ordered = Vec::new();
    let mut ordered_used = false;
    let mut independent = BTreeMap::<String, String>::new();
    let mut assigned_locals = BTreeSet::<String>::new();
    let mut body = String::new();
    let mut names = vec!["x".into(), "y".into(), "rad".into(), "ang".into()];
    // x, y, rad and ang are writable per-pixel variables, so use mutable copies.
    let mut symbols: Vec<String> = ["md_px", "md_py", "md_prad", "md_pang"]
        .map(String::from)
        .into();
    body.push_str(
        "    var md_px:f32 = uv.x;\n    var md_py:f32 = uv.y;\n    var md_prad:f32 = md_rad;\n    var md_pang:f32 = md_ang;\n",
    );

    for key in [
        "zoom", "zoomexp", "rot", "warp", "cx", "cy", "sx", "sy", "dx", "dy",
    ] {
        let initial = if let Some(i) = frame_names.iter().position(|v| milk_name(v) == Some(key)) {
            format!("state({i}u)")
        } else {
            format!("{:?}f", base[key])
        };
        writeln!(body, "    var md_{key}:f32 = {initial};")?;
        names.push(key.to_owned());
        symbols.push(format!("md_{key}"));
    }
    let mut count = 0;
    for (_, i, line) in join_lines(lines.iter().map(|(i, line)| ((), i, line.clone()))) {
        for stmt in eel::statements(&line) {
            if count >= 64 || body.len() > 65536 {
                warnings.insert("GPU equation budget reached".into());
                break;
            }
            let key = format!("per_pixel_{i}");
            let Some((lhs, ref rhs)) = eel::eel_assignment(stmt) else {
                warnings.insert(format!("Skipped {key}: expected assignment"));
                continue;
            };
            let lhs = lhs.trim();
            if !valid(lhs)
                || ["treb", "bass_att", "mid_att", "treb_att", "fps"].contains(&lhs)
                || (crate::expr::BUILTINS.contains(&lhs) && lhs != "pi")
                || rhs.len() > 1024
            {
                warnings.insert(format!("Skipped {key}: invalid destination or length"));
                continue;
            }
            // Only indexed symbols are emitted for user variables.
            for token in std::iter::once(lhs).chain(tokens(rhs).into_iter().filter(|v| valid(v))) {
                if names.iter().any(|v| v == token) || names.len() >= 96 {
                    continue;
                }
                let slot = frame_names.iter().position(|v| milk_name(v) == Some(token));
                let builtin = match token {
                    "meshx" => Some(format!("{}.0", crate::milk_grid::X)),
                    "meshy" => Some(format!("{}.0", crate::milk_grid::Y)),
                    "pixelsx" => Some("frame.size.x".into()),
                    "pixelsy" => Some("frame.size.y".into()),
                    _ => None,
                };
                if token == lhs || slot.is_some() || qvar(token) || builtin.is_some() {
                    let id = format!("md_v{}", names.len());
                    let start = slot
                        .map(|j| format!("state({j}u)"))
                        .or(builtin)
                        .unwrap_or_else(|| "0.".into());
                    writeln!(body, "    var {id}:f32 = {start};")?;
                    names.push(token.to_owned());
                    symbols.push(id);
                }
            }
            let Some(slot) = names.iter().position(|v| v == lhs) else {
                warnings.insert(format!("Skipped {key}: local variable limit"));
                continue;
            };
            let translated = translation(rhs, &[], &BTreeMap::new(), warnings);
            match Expr::wgsl(&translated, &names, &symbols, count) {
                Ok((code, result)) => {
                    if count == ordered.len()
                        && count < 4
                        && slot == 14 + count
                        && !frame_names.iter().any(|v| milk_name(v) == Some(lhs))
                    {
                        ordered.push(format!("{lhs}={translated}"));
                        if crate::milk_grid::compile(&ordered, frame_names, true).is_ok() {
                            writeln!(body, "    {} = initial[{count}];", symbols[slot])?;
                            count += 1;
                            continue;
                        }
                        ordered.pop();
                    }
                    // Expand vertex-independent dependencies of a late recurrence.
                    // Only CPU-compilable expressions without mesh inputs qualify.
                    if slot >= 14 {
                        let mut expanded = String::new();
                        let mut recursive = false;
                        for t in tokens(&translated) {
                            if t == lhs {
                                recursive = true;
                                expanded.push_str(t);
                            } else if let Some(value) = independent.get(t) {
                                expanded.push_str(value);
                            } else if qvar(t) {
                                expanded.push_str("m_");
                                expanded.push_str(t);
                            } else {
                                expanded.push_str(t);
                            }
                            if expanded.len() > 1024 {
                                break;
                            }
                        }
                        independent.remove(lhs);
                        if expanded.len() <= 1024 && !expanded.contains("rand") {
                            if !recursive && Expr::script_expr(&expanded, frame_names, true).is_ok()
                            {
                                independent.insert(lhs.into(), format!("({expanded})"));
                            } else if recursive
                                && !assigned_locals.contains(lhs)
                                && !frame_names.iter().any(|n| milk_name(n) == Some(lhs))
                                && ordered.len() < 4
                                && !ordered.iter().any(|s| s.split_once('=').unwrap().0 == lhs)
                            {
                                let index = ordered.len();
                                ordered.push(format!("{lhs}={expanded}"));
                                if crate::milk_grid::compile(&ordered, frame_names, true).is_ok() {
                                    writeln!(body, "    {} = initial[{index}];", symbols[slot])?;
                                    ordered_used = true;
                                    count += 1;
                                    continue;
                                }
                                ordered.pop();
                            }
                        }
                    }
                    // Pure, unused local recurrences need no CPU work or vertex uploads.
                    ordered_used |= tokens(&translated)
                        .iter()
                        .any(|token| names[14..14 + ordered.len()].iter().any(|n| n == token));
                    body.push_str(&code);
                    writeln!(body, "    {} = {result};", symbols[slot])?;
                    if slot >= 14 {
                        assigned_locals.insert(lhs.to_owned());
                    }
                    count += 1;
                }
                Err(e) => {
                    warnings.insert(format!("Skipped {key}: {lhs} ({e})"));
                }
            }
        }
    }
    if !ordered_used {
        ordered.clear();
    }
    Ok((
        include_str!("../milk_pixel.wgsl").replace("// BODY", &body),
        count,
        ordered,
    ))
}

pub(crate) struct BuildMeta {
    pub(crate) warnings: BTreeSet<String>,
    pub(crate) equations: usize,
    pub(crate) object_equations: usize,
}

pub(crate) struct CompileMeta {
    pub(crate) warnings: BTreeSet<String>,
    pub(crate) pixel_equations: usize,
    pub(crate) shaders: Vec<String>,
}

/// Parse MilkDrop fields into the editable document. Runtime and GPU state are
/// produced later by `compile_document`.
pub(crate) fn build_document(name: &str, text: &str) -> Result<(crate::Document, BuildMeta)> {
    ensure!(text.len() <= 4 * 1024 * 1024, "preset too large");
    let mut f = Fields::default();
    ensure!(!text.contains('\0'), "binary preset");
    let mut stages = [BTreeMap::new(), BTreeMap::new()];
    let mut pixels = BTreeMap::new();
    let mut equations = BTreeMap::new();
    let mut skipped = BTreeMap::<String, usize>::new();
    for (key, value) in file::read(text, &mut f.warnings) {
        if let Some((stage, index)) =
            ["warp_", "comp_"]
                .iter()
                .enumerate()
                .find_map(|(stage, prefix)| {
                    Some((stage, key.strip_prefix(prefix)?.parse::<u32>().ok()?))
                })
        {
            stages[stage].insert(index, value.to_owned());
            continue;
        }
        if let Some(i) = key
            .strip_prefix("per_pixel_")
            .and_then(|v| v.parse::<u32>().ok())
        {
            pixels.insert(i, value.to_ascii_lowercase());
            continue;
        }
        let mut equation = false;
        for (phase, prefix) in ["per_frame_init_", "per_frame_"].iter().enumerate() {
            if let Some(i) = key.strip_prefix(prefix).and_then(|v| v.parse::<u32>().ok()) {
                equations.insert((phase, i), value.to_ascii_lowercase());
                equation = true;
                break;
            }
        }
        if equation {
            continue;
        }
        if let Some(prefix) = ["per_pixel_", "warp_", "comp_"]
            .into_iter()
            .find(|p| key.starts_with(p))
        {
            *skipped.entry(prefix.into()).or_default() += 1;
            continue;
        }
        f.data.insert(key, value.into());
    }
    let preset_version = f.number("milkdrop_preset_version", 100.) as i32;
    let (warp_active, comp_active) = if preset_version < 200 {
        (false, false)
    } else if preset_version == 200 {
        let version = f.number("psversion", 2.) as i32;
        (version > 0, version > 0)
    } else {
        (
            f.number("psversion_warp", 2.) as i32 > 0,
            f.number("psversion_comp", 2.) as i32 > 0,
        )
    };
    for (stage, active) in [("warp", warp_active), ("comp", comp_active)] {
        let lines = &mut stages[if stage == "warp" { 0 } else { 1 }];
        if !active && !lines.is_empty() {
            lines.clear();
            f.warnings
                .insert(format!("Skipped {stage}_*: shader version disabled"));
        }
    }
    let has_shader = stages.iter().any(|s| !s.is_empty());
    ensure!(
        has_shader || !pixels.is_empty() || !equations.is_empty() || !f.data.is_empty(),
        "empty preset"
    );
    ensure!(
        has_shader
            || !pixels.is_empty()
            || !equations.is_empty()
            || f.data.keys().any(|k| matches!(
                k.as_str(),
                "zoom"
                    | "rot"
                    | "warp"
                    | "fdecay"
                    | "fgammaadj"
                    | "nwavemode"
                    | "fwavealpha"
                    | "fwavescale"
                    | "bwavethick"
            ) || crate::milk_fx::CONTROLS
                .iter()
                .any(|(field, _, _)| field == k)
                || k.starts_with("wave_")
                || k.starts_with("wavecode_")
                || k.starts_with("shapecode_")),
        "no supported MilkDrop parameters"
    );
    let mode = f.number("nwavemode", 0.) as i32;
    let kind = if mode >= 0 { "milkdrop" } else { "linear" };
    let thick = if f.number("bwavethick", 0.) != 0. {
        3
    } else {
        1
    };
    let mut base = BTreeMap::new();
    for (field, key, default) in crate::milk_fx::CONTROLS {
        let fallback = if key == "mv_a" && f.number("bmotionvectorson", 0.).trunc() > 0. {
            1.
        } else {
            default
        };
        base.insert(key, f.number(field, fallback));
    }
    for (key, var, d) in crate::milk_blur::FIELDS {
        base.insert(var, f.number(key, d));
    }
    for (key, var, d) in [
        ("fdecay", "decay", 0.98),
        ("zoom", "zoom", 1.),
        ("fzoomexponent", "zoomexp", 1.),
        ("cx", "cx", 0.5),
        ("cy", "cy", 0.5),
        ("sx", "sx", 1.),
        ("sy", "sy", 1.),
        ("dx", "dx", 0.),
        ("dy", "dy", 0.),
        ("rot", "rot", 0.),
        ("warp", "warp", 1.),
        ("fwavealpha", "wave_a", 0.8),
        ("nwavemode", "wave_mode", 0.),
        ("fwaveparam", "wave_mystery", 0.),
        ("bwavedots", "wave_usedots", 0.),
        ("bwavethick", "wave_thick", 0.),
        ("badditivewaves", "wave_additive", 0.),
        ("bmaximizewavecolor", "wave_brighten", 1.),
        ("fwavescale", "wave_scale", 1.),
        ("wave_r", "wave_r", 1.),
        ("wave_g", "wave_g", 1.),
        ("wave_b", "wave_b", 1.),
        ("wave_x", "wave_x", 0.5),
        ("wave_y", "wave_y", 0.5),
    ] {
        base.insert(var, f.number(key, d));
    }
    let mut lines = vec![];
    let mut names = Vec::<String>::new();
    let mut reads = Vec::<String>::new();
    for (phase, i, line) in join_lines(
        equations
            .into_iter()
            .map(|((phase, i), line)| (phase, i, line)),
    ) {
        for stmt in eel::statements(&line) {
            let key = format!(
                "{}{}",
                if phase == 0 {
                    "per_frame_init_"
                } else {
                    "per_frame_"
                },
                i
            );
            if stmt.len() > 8192 || lines.len() >= eel::STATEMENTS * 2 {
                f.warnings.insert(format!("Skipped {key}: script limit"));
                continue;
            }
            // Collect assignments inside loop bodies before resolving forward references.
            let parts = tokens(stmt);
            let mut lhs = String::new();
            for (j, &token) in parts.iter().enumerate() {
                if !valid(token) || eel::register(token).is_some() {
                    continue;
                }
                let mut tail = parts[j + 1..]
                    .iter()
                    .copied()
                    .filter(|v| !v.trim().is_empty());
                let mut next = tail.next();
                let function = next == Some("(");
                if matches!(next, Some("+" | "-" | "*" | "/" | "%" | "^")) {
                    next = tail.next();
                }
                let assigned = next == Some("=") && tail.next() != Some("=");
                if assigned && lhs.is_empty() {
                    lhs = token.to_owned();
                }
                // projectM creates unknown MilkDrop variables with value zero.
                // Assigning a built-in such as vol or dt creates a local override.
                if assigned || qvar(token) {
                    let id = format!("m_{token}");
                    if !names.contains(&id) && names.len() < eel::VARS {
                        names.push(id);
                    }
                } else if !function && !crate::expr::BUILTINS.contains(&token) {
                    // Read-only names are allocated after all assigned names,
                    // so they cannot starve real variables of the budget.
                    let id = format!("m_{token}");
                    if !reads.contains(&id) {
                        reads.push(id);
                    }
                }
            }
            lines.push((phase, key, lhs, stmt.to_owned()));
        }
    }
    // Keep one hidden slot per q register for the per-frame reset.
    let reserve = names
        .iter()
        .filter(|v| milk_name(v).is_some_and(qvar))
        .count();
    for id in reads {
        if names.contains(&id) {
            continue;
        }
        if names.len() + reserve >= eel::VARS {
            f.warnings
                .insert("Script variable limit reached: some read-only names are ignored".into());
            break;
        }
        names.push(id);
    }
    let mut init = vec![];
    let mut frame = vec![];
    for var in &names {
        let k = &var[2..];
        let assignment = format!("{var}={}", base.get(k).copied().unwrap_or(0.));
        init.push(assignment.clone());
        if base.contains_key(k)
            && lines
                .iter()
                .any(|(phase, _, lhs, _)| *phase == 1 && lhs == k)
        {
            frame.push(assignment);
        }
    }
    // projectM saves q1..q32 after per_frame_init and restores them at the
    // start of every frame. Snapshot them in hidden variables for the frame.
    let q_pairs: Vec<(String, String, String)> = names
        .iter()
        .filter_map(|var| {
            let q = var.strip_prefix("m_")?;
            qvar(q).then(|| {
                let mut hidden = format!("__qreset_{q}");
                while names.contains(&hidden) {
                    hidden.push('_');
                }
                (var.clone(), q.to_owned(), hidden)
            })
        })
        .collect();
    let frame_code_start = frame.len();
    let mut count = 0;
    for (phase, key, lhs, rhs) in lines {
        let out = if phase == 0 { &mut init } else { &mut frame };
        let expr = translation(&rhs, &names, &base, &mut f.warnings);
        if out.len() >= eel::STATEMENTS
            || eel::compile(&expr, &mut names, crate::script::existing, true).is_err()
        {
            f.warnings.insert(format!(
                "Skipped {key}: {lhs} (unsupported expression or script limit)"
            ));
            continue;
        }
        if !base.contains_key(lhs.as_str())
            && !qvar(&lhs)
            && [
                "mv_", "ob_", "ib_", "cx", "cy", "dx", "dy", "sx", "sy", "echo_",
            ]
            .iter()
            .any(|p| lhs.starts_with(p))
        {
            f.warnings
                .insert(format!("{lhs} retained as a variable only"));
        }
        out.push(expr);
        count += 1;
    }
    let room = eel::VARS
        .saturating_sub(names.len())
        .min(eel::STATEMENTS.saturating_sub(init.len()))
        .min(eel::STATEMENTS.saturating_sub(frame.len()));
    let q_pairs = &q_pairs[..q_pairs.len().min(room)];
    if q_pairs.len()
        < names
            .iter()
            .filter(|v| milk_name(v).is_some_and(qvar))
            .count()
    {
        f.warnings
            .insert("Script limit reached: some q registers are not reset per frame".into());
    }
    let mut resets = Vec::with_capacity(q_pairs.len());
    for (var, _q, hidden) in q_pairs {
        init.push(format!("{hidden}={var}"));
        resets.push(format!("{var}={hidden}"));
    }
    frame.splice(frame_code_start..frame_code_start, resets);
    let var = |key: &str| {
        let id = format!("m_{key}");
        if names.contains(&id) {
            id
        } else {
            base[key].to_string()
        }
    };
    let mut milk_warp_source = None;
    let mut milk_comp_source = None;
    for (stage, lines) in ["warp", "comp"].into_iter().zip(stages) {
        if lines.is_empty() {
            continue;
        }
        let source = lines.into_values().collect::<Vec<_>>().join("\n");
        if stage == "warp" {
            milk_warp_source = Some(source);
        } else {
            milk_comp_source = Some(source);
        }
    }
    // An enabled composite stage bypasses the legacy echo and filters even
    // when the preset supplies no shader (projectM FinalComposite).
    let mut milk_comp = None;
    if comp_active && milk_comp_source.is_none() {
        milk_comp = Some(crate::hlsl::translate(
            "shader_body { ret = tex2D(sampler_main, uv).rgb; }",
            &names,
        )?);
    }
    let milk_blur = crate::milk_blur::Settings {
        projectm: true,
        edge: base["blur1_edge_darken"],
        ranges: std::array::from_fn(|i| {
            [
                base[crate::milk_blur::FIELDS[2 * i].1],
                base[crate::milk_blur::FIELDS[2 * i + 1].1],
            ]
        }),
    };
    let field = |key: &str| crate::Value::Formula(var(key));
    let controls = crate::milk_fx::CONTROLS
        .iter()
        .map(|&(_, key, _)| (key.to_owned(), field(key)))
        .collect();
    let feedback = crate::Feedback {
        decay: crate::Value::Formula(format!("clamp({},0,1)", var("decay"))),
        zoom: crate::Value::Formula(format!("60*log(max(0.01,{}))", var("zoom"))),
        rotation: crate::Value::Formula(format!("-60*({})", var("rot"))),
        warp: crate::Value::Formula(format!("0.1*({})", var("warp"))),
        bass_response: Default::default(),
    };
    let milk = (kind == "milkdrop").then(|| crate::milk_wave::Source {
        wave_mode: field("wave_mode"),
        wave_mystery: field("wave_mystery"),
        wave_scale: field("wave_scale"),
        wave_usedots: field("wave_usedots"),
        wave_thick: field("wave_thick"),
        wave_additive: field("wave_additive"),
        wave_brighten: field("wave_brighten"),
        smoothing: f.number("fwavesmoothing", 0.75),
        volume: (f.number("bmodwavealphabyvolume", 0.) != 0.).then(|| {
            [
                f.number("fmodwavealphastart", 0.75),
                f.number("fmodwavealphaend", 0.95),
            ]
        }),
    });
    let wave = crate::wave::Source::projectm(var, milk, thick as f32);
    let mut sources = Vec::new();
    let object_equations = f.extras(&mut sources)?;
    for (k, n) in skipped {
        f.warnings.insert(format!("Skipped {k}* ({n} lines)"));
    }
    let unused: Vec<_> = f
        .data
        .keys()
        .filter(|k| !f.used.contains(*k) && k.as_str() != "frating")
        .cloned()
        .collect();
    if !unused.is_empty() {
        f.warnings
            .insert(format!("Ignored keys: {}", unused.join(", ")));
    }
    let document = crate::Document {
        scene: None,
        coarse: None,
        nation: false,
        aspect: None,
        name: name.to_owned(),
        version: 1,
        fragment: "fn visualize(uv:vec2f)->vec3f { return vec3f(0.); }".into(),
        ordered: vec![],
        per_pixel: pixels.into_values().collect(),
        pixel_warp: None,
        milk_warp: None,
        milk_comp,
        milk_warp_source,
        milk_comp_source,
        script: crate::script::Source {
            init: init.join(";"),
            frame: frame.join(";"),
            beat: String::new(),
            projectm: true,
        },
        feedback: Some(feedback),
        milk_fx: Some(controls),
        milk_blur,
        milk_base: base.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
        text: vec![],
        image: vec![],
        post: None,
        foreground: None,
        effect: vec![],
        waveform: vec![wave],
        shape: vec![],
        particles: vec![],
        milk_object: sources,
        original: None,
        root: Default::default(),
    };
    Ok((
        document,
        BuildMeta {
            warnings: f.warnings,
            equations: count,
            object_equations,
        },
    ))
}

/// Compile a MilkDrop document into temporary render state.
pub(crate) fn compile_document(document: &crate::Document) -> Result<(Preset, CompileMeta)> {
    let mut warnings = BTreeSet::new();
    let script = document.script.clone().compile_with_dialect(true)?;
    let clean_names: Vec<String> = script
        .names
        .iter()
        .filter(|name| !name.starts_with("__qreset_"))
        .cloned()
        .collect();
    // Start from the defaults: an edited document may keep only some values.
    let mut base = BTreeMap::<&str, f32>::new();
    for (_, key, default) in crate::milk_fx::CONTROLS {
        base.insert(key, default);
    }
    for (_, key, default) in crate::milk_blur::FIELDS {
        base.insert(key, default);
    }
    for (key, default) in [
        ("decay", 0.98),
        ("zoom", 1.),
        ("zoomexp", 1.),
        ("cx", 0.5),
        ("cy", 0.5),
        ("sx", 1.),
        ("sy", 1.),
        ("dx", 0.),
        ("dy", 0.),
        ("rot", 0.),
        ("warp", 1.),
        ("wave_a", 0.8),
        ("wave_mode", 0.),
        ("wave_mystery", 0.),
        ("wave_usedots", 0.),
        ("wave_thick", 0.),
        ("wave_additive", 0.),
        ("wave_brighten", 1.),
        ("wave_scale", 1.),
        ("wave_r", 1.),
        ("wave_g", 1.),
        ("wave_b", 1.),
        ("wave_x", 0.5),
        ("wave_y", 0.5),
    ] {
        base.insert(key, default);
    }
    base.extend(document.milk_base.iter().map(|(k, v)| (k.as_str(), *v)));
    let pixels: BTreeMap<u32, String> = document
        .per_pixel
        .iter()
        .enumerate()
        .map(|(i, line)| ((i + 1) as u32, line.clone()))
        .collect();
    let (shader, pixel_equations, ordered) =
        pixel_shader(&pixels, &base, &clean_names, &mut warnings)?;
    let (mut milk_warp, mut milk_comp) = (None, None);
    let mut shaders = Vec::new();
    for (stage, source, cached) in [
        (
            "warp",
            document.milk_warp_source.as_ref(),
            document.milk_warp.as_ref(),
        ),
        (
            "comp",
            document.milk_comp_source.as_ref(),
            document.milk_comp.as_ref(),
        ),
    ] {
        if let Some(source) = source {
            match crate::hlsl::translate_stage(source, &clean_names, stage == "warp") {
                Ok(code) => {
                    if stage == "warp" {
                        milk_warp = Some(code)
                    } else {
                        milk_comp = Some(code)
                    }
                    shaders.push(stage.to_owned());
                    for (token, note) in [
                        ("hue_shader", "procedural hue"),
                        ("rand_preset", "fixed random seed"),
                    ] {
                        if source.contains(token) {
                            warnings.insert(format!("{stage}: approximation using {note}"));
                        }
                    }
                }
                Err(e) => {
                    warnings.insert(format!("Skipped {stage}_*: {e:#}"));
                }
            }
        } else if let Some(code) = cached {
            if stage == "warp" {
                milk_warp = Some(code.clone());
            } else {
                milk_comp = Some(code.clone());
            }
        }
    }
    if document.milk_comp_source.is_some() && milk_comp.is_none() {
        milk_comp = Some(crate::hlsl::translate(
            "shader_body { ret = tex2D(sampler_main, uv).rgb; }",
            &clean_names,
        )?);
    }
    let script_names = &script.names;
    let feedback = document
        .feedback
        .clone()
        .map(|f| f.compile(script_names))
        .transpose()?;
    ensure!(
        document.milk_object.len() <= 8 && (document.milk_object.is_empty() || feedback.is_some()),
        "custom objects require feedback and at most eight slots"
    );
    let objects = document
        .milk_object
        .iter()
        .cloned()
        .map(|o| o.compile(script_names))
        .collect::<Result<_>>()?;
    let milk_fx = document
        .milk_fx
        .clone()
        .map(|s| crate::milk_fx::compile(s, script_names))
        .transpose()?;
    let waves = document
        .waveform
        .iter()
        .cloned()
        .map(|w| w.compile(script_names))
        .collect::<Result<_>>()?;
    let media = {
        ensure!(
            document.text.len() + document.image.len() <= 32,
            "maximum 32 media layers"
        );
        document
            .image
            .iter()
            .cloned()
            .map(|s| s.compile(script_names, false))
            .chain(
                document
                    .text
                    .iter()
                    .cloned()
                    .map(|s| s.compile(script_names, true)),
            )
            .collect::<Result<Vec<_>>>()?
    };
    let post = document
        .post
        .clone()
        .map(|src| src.compile(script_names))
        .transpose()?;
    let foreground = document
        .foreground
        .clone()
        .map(|src| src.compile(None))
        .transpose()?;
    let components = crate::effects::components(document)?;
    let effects = crate::effects::compile(document.effect.clone(), script_names, &components)?;
    ensure!(document.particles.len() <= 8, "maximum 8 emitters");
    let particles = document
        .particles
        .iter()
        .cloned()
        .map(|src| src.compile(script_names))
        .collect::<Result<_>>()?;
    ensure!(document.shape.len() <= 32, "maximum 32 shapes");
    let shapes = document
        .shape
        .iter()
        .cloned()
        .map(|s| s.compile(script_names))
        .collect::<Result<_>>()?;
    let preset = Preset {
        scene: None,
        nation: false,
        coarse: 1,
        aspect: None,
        name: document.name.clone(),
        objects,
        ordered: crate::milk_grid::compile(&ordered, script_names, true)?,
        milk_fx,
        milk_blur: document.milk_blur,
        pixel_warp: Some(shader),
        milk_warp,
        milk_comp,
        root: Default::default(),
        media,
        post,
        foreground,
        effects,
        particles,
        waves,
        shapes,
        order: crate::stack::order(document),
        fragment: document.fragment.clone(),
        feedback,
        script,
    };
    preset.validate_feedback()?;
    Ok((
        preset,
        CompileMeta {
            warnings,
            pixel_equations,
            shaders,
        },
    ))
}

pub fn parse(name: &str, text: &str) -> Result<Loaded> {
    let (document, build) = build_document(name, text)?;
    let (preset, compile) = compile_document(&document)?;
    let mut warnings = build.warnings;
    warnings.extend(compile.warnings);
    Ok(Loaded {
        preset,
        warnings: warnings.into_iter().collect(),
        equations: build.equations,
        pixel_equations: compile.pixel_equations,
        object_equations: build.object_equations,
        shaders: compile.shaders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previously_exported_objects_still_load() {
        let p: Preset = toml::from_str(
            r#"
name = "old export"
version = 1
fragment = "fn visualize(uv:vec2f)->vec3f { return vec3f(0.); }"
pixel_warp = ""
milk_fx = { gamma = "2" }
[feedback]
decay = 0.95
[[milk_object]]
kind = "wave"
per_point = ["x=sample"]
"#,
        )
        .unwrap();
        assert_eq!(p.objects.len(), 1);
        assert!(p.milk_fx.is_some());
    }
    #[test]
    fn edited_documents_compile_with_native_names_and_partial_base() {
        let (mut doc, _) = build_document(
            "edited",
            "[preset00]\nzoom=1.5\nper_frame_1=rot=0.1;\nper_pixel_1=s=s+x; zoom=zoom+s*0.1;",
        )
        .unwrap();
        // One-character and look-alike names are native only.
        doc.script.init.push_str(";s=0;xxzoom=3");
        let full = compile_document(&doc).unwrap().0.pixel_warp.unwrap();
        assert!(full.contains("var md_zoom:f32 = 1.5f;"), "{full}");
        doc.milk_base.retain(|key, _| key == "zoom");
        let partial = compile_document(&doc).unwrap().0.pixel_warp.unwrap();
        assert_eq!(partial, full);
    }
    #[test]
    fn motion_vectors_legacy_flag_precedes_explicit_alpha() {
        let input = crate::expr::Inputs::new(0., 0., 0., &[0.; 64]);
        let i = crate::milk_fx::CONTROLS
            .iter()
            .position(|v| v.1 == "mv_a")
            .unwrap();
        for (suffix, expected) in [("", 1.), ("\nmv_a=0.25", 0.25)] {
            let loaded = parse(
                "flag",
                &format!("[preset00]\nfDecay=1\nbMotionVectorsOn=1{suffix}"),
            )
            .unwrap();
            assert_eq!(loaded.preset.milk_fx.unwrap()[i].eval(&input), expected);
        }
    }
    #[test]
    fn eval_sequences_and_local_memory() {
        let r=parse("eval","[preset00]\nper_frame_1=q1=exec3(assign(a,5),a+=2,a);q2=memset(1,9,3);q3=memcpy(2,1,3);q4=exec2(freembuf(1),megabuf(4));").unwrap();
        assert_eq!(r.equations, 4, "{}", r.report());
        let mut runtime = crate::script::Runtime::default();
        let s = &r.preset.script;
        let input = runtime.step(s, 0., 0., &[0.; 64]);
        for (i, want) in [7., 1., 2., 9.].into_iter().enumerate() {
            let slot = s
                .names
                .iter()
                .position(|v| v == &format!("m_q{}", i + 1))
                .unwrap();
            assert_eq!(input.vars[slot], want);
        }
    }
    #[test]
    fn shape_texture_key_is_not_a_numeric_parameter() {
        let r=parse("shape","[preset00]\nshapecode_2_enabled=1\nshapecode_2_textured=1\nshapecode_2_image=Cells.JPG").unwrap();
        assert_eq!(r.preset.objects[0].image.as_deref(), Some("cells"));
        assert!(!r.report().contains("Ignored keys"));
    }
    #[test]
    fn ordered_equations() {
        let result=parse("Demo 'Șir'", "\u{feff}[Preset00]\r\nfDecay=0.93\r\nwave_r=.1\r\nper_frame_2=wave_r=if(above(q32,1),treb,0);\r\nper_frame_1=q32=q32+1; // counter\r\nper_frame_init_1=q32=1;").unwrap();
        assert_eq!(result.equations, 3);
        let p: Preset = result.preset;
        assert_eq!(p.name, "Demo 'Șir'");
        let mut runtime = crate::script::Runtime::default();
        for n in 0..2 {
            let input = runtime.step(&p.script, n as f32, 0., &[0.75; 64]);
            // q registers restart each frame from their per_frame_init value.
            assert_eq!(
                input.vars[p.script.names.iter().position(|v| v == "m_q32").unwrap()],
                2.
            );
            let mut slot = [0.; 12];
            p.waves[0].update(&input, &mut slot);
            assert_eq!(slot[8], 0.75);
        }
    }
    #[test]
    fn memory_demo() {
        let r = parse("memory", include_str!("../../examples/eel-memory.milk")).unwrap();
        assert_eq!(r.equations, 5, "{}", r.report());
        assert_eq!(r.object_equations, 17, "{}", r.report());
        let p: Preset = r.preset;
        let mut runtime = crate::script::Runtime::default();
        let inputs = runtime.step(&p.script, 0., 0., &[0.; 64]);
        assert_eq!(inputs.vars[0], 64.);
        let v = runtime
            .global
            .read(&crate::eel::Buffer::default(), true, 16.);
        assert!((v - 0.27).abs() < 0.00001);
    }
    #[test]
    fn extended_eel() {
        let r = parse(
            "eel",
            r#"[preset00]
per_frame_init_1=q1=1;
per_frame_2=2^2,1/0);
per_frame_1=beat=1;q1+=if(band(beat,time>=0),
per_pixel_1=zoom*=1+sigmoid(x,$pi);
wavecode_0_enabled=1
wave_0_per_point1=x+=sin($pi*
wave_0_per_point2=sample);
"#,
        )
        .unwrap();
        assert_eq!(
            (r.equations, r.pixel_equations, r.object_equations),
            (3, 1, 1)
        );
        let p: Preset = r.preset;
        let mut runtime = crate::script::Runtime::default();
        for n in 0..2 {
            let input = runtime.step(&p.script, n as f32, 0., &[0.; 64]);
            assert_eq!(input.vars[0], 5.);
        }
    }
    #[test]
    fn partial_import() {
        let result=parse("Mixed","[preset00]\nnWaveMode=0\nshapecode_0_enabled=1\nshapecode_0_sides=5\nwavecode_1_enabled=1\nwavecode_1_bSpectrum=1\nper_frame_1=rot=sin(time);q1=unknown(2);\nwarp_1=`shader_body\nper_pixel_1=zoom=rad;").unwrap();
        assert_eq!(result.equations, 1);
        assert!(
            result.pixel_equations == 1
                && result.report().contains("warp_")
                && result.report().contains("q1")
        );
        assert!(result.preset.milk_warp.is_none());
        let p: Preset = result.preset;
        assert_eq!(p.objects.len(), 2);
        assert_eq!(p.waves.len(), 1);
    }
    #[test]
    fn wave_reads_names_assigned_later() {
        let r = parse(
            "forward",
            "[preset00]\nwavecode_1_enabled=1\nwave_1_per_point1=x=0.5+ox;\nwave_1_per_point2=ox=0.1;\nwave_1_per_point3=y=sample+late;late=0.2;",
        )
        .unwrap();
        assert!(!r.report().contains("Skipped wave_1"), "{}", r.report());
    }
    #[test]
    fn pixel_limits_and_fallback() {
        let r = parse(
            "test",
            "[preset00]\nper_pixel_1=zoom=rad+1;dx=unknown(ang);treb=0;rot=sin(time);",
        )
        .unwrap();
        assert_eq!(r.pixel_equations, 2);
        assert!(r.report().contains("Skipped per_pixel_1"));
        assert!(!r.preset.pixel_warp.as_ref().unwrap().contains("unknown"));
        let src = format!("[preset00]\nper_pixel_1={}", "zoom=zoom+0.001;".repeat(66));
        let r = parse("budget", &src).unwrap();
        assert_eq!(r.pixel_equations, 64);
        assert!(r.report().contains("budget"));
    }
    #[test]
    fn version_headers_before_preset_section() {
        let src = "MILKDROP_PRESET_VERSION=201\nPSVERSION_WARP=2\nPSVERSION_COMP=0\n[preset00]\nwarp_1=`shader_body { ret=tex2D(sampler_main,uv).rgb; }\ncomp_1=`shader_body { ret=0; }";
        let result = parse("headers", src).unwrap();
        assert_eq!(result.shaders, ["warp"], "{}", result.report());
        assert!(!result
            .report()
            .contains("Skipped warp_*: shader version disabled"));
    }
    #[test]
    fn ordered_does_not_override_gpu_computed_locals() {
        let src = include_str!("../../examples/Phat_Eo.S. Eyes_spiral_mix.milk");
        let result = parse("eyes", src).unwrap();
        assert!(
            result.preset.ordered.is_empty(),
            "position-dependent star/zm recurrences must stay in the GPU shader"
        );
        let warp = result.preset.pixel_warp.as_ref().unwrap();
        assert!(!warp.contains("initial["), "{warp}");
        assert!(warp.contains("md_v23 = md_t11_6"), "{warp}");
    }

    #[test]
    fn late_pixel_accumulator_reads_frame_state() {
        let src = "[preset00]\nper_frame_1=q2=0.1;\nper_pixel_1=x=x-0.5;v=q2*2;ay=ay+v;dy=ay;";
        let result = parse("accumulator", src).unwrap();
        let p = result.preset;
        let mut slots = vec![0.; 4 + p.script.names.len()];
        slots[0] = 0.3;
        slots[4 + p.script.names.iter().position(|k| k == "m_q2").unwrap()] = 0.1;
        let input = crate::expr::Inputs::new(0., 0., 0., &[0.; 64]);
        assert_eq!(p.ordered[0].eval_slots(&input, &slots), 0.5);
    }
    #[test]
    fn warp_overrides_first_main_sampler() {
        let src = "shader_body {ret=tex2D(sampler_fc_main,uv).rgb;}";
        assert!(crate::hlsl::translate_stage(src, &[], true)
            .unwrap()
            .contains("frame.fx[2]"));
        assert!(!crate::hlsl::translate(src, &[])
            .unwrap()
            .contains("frame.fx[2]"));
    }
    #[test]
    fn pixel_dimensions_use_render_grid_and_viewport() {
        let src = "[preset00]\nper_pixel_1=dx=meshx/pixelsx;dy=meshy/pixelsy;";
        let result = parse("dimensions", src).unwrap();
        assert_eq!(result.pixel_equations, 2);
        for value in ["32.0", "24.0", "frame.size.x", "frame.size.y"] {
            assert!(result.preset.pixel_warp.as_ref().unwrap().contains(value));
        }
    }
    #[test]
    fn pixel_forward_reads_are_zero_only_for_variables() {
        let src = "[preset00]\nper_pixel_1=dx=cos(dir);dir=1;dy=dir;rot=unknown(1);";
        let result = parse("forward", src).unwrap();
        assert_eq!(result.pixel_equations, 3, "{}", result.report());
        assert!(result.report().contains("unknown name: unknown"));
        assert!(Expr::compile("dir", &[]).is_err());
    }
    #[test]
    fn default_composite_respects_shader_version() {
        for version in [0, 2] {
            let src = format!(
                "MILKDROP_PRESET_VERSION=201\nPSVERSION_COMP={version}\n[preset00]\nfGammaAdj=3"
            );
            let result = parse("empty", &src).unwrap();
            assert_eq!(result.preset.milk_comp.is_some(), version > 0);
            assert!(result.shaders.is_empty());
        }
    }
    #[test]
    fn independent_shader_fallback() {
        let src="[preset00]\nMILKDROP_PRESET_VERSION=201\nwarp_1=`shader_body {ret=unsupported_texture(uv); }\ncomp_1=`shader_body { ret=1-tex2D(sampler_main,uv).xyz; }";
        let result = parse("partial", src).unwrap();
        assert_eq!(result.shaders, ["comp"]);
        assert!(result.report().contains("Skipped warp_"));
        assert!(result.preset.milk_warp.is_none());
        let src="[preset00]\nMILKDROP_PRESET_VERSION=201\nwarp_1=`shader_body { ret=GetBlur1(uv); }\ncomp_1=`shader_body { return; }";
        let result = parse("partial", src).unwrap();
        assert_eq!(result.shaders, ["warp"]);
        assert!(result.report().contains("Skipped comp_"));
        let old="[preset00]\nMILKDROP_PRESET_VERSION=100\nfDecay=0.9\nwarp_1=`shader_body { ret=tex2D(sampler_main,uv).rgb; }";
        let result = parse("partial", old).unwrap();
        assert!(result.shaders.is_empty());
        assert!(result.report().contains("shader version disabled"));
    }
    #[test]
    fn clock_matches_render_context() {
        let p = parse("clock", "per_frame_1=q1=frame;q2=progress;q3=fps;")
            .unwrap()
            .preset;
        let mut rt = crate::script::Runtime::default();
        for (t, want) in [
            (7., [0., 0., 60.]),
            (22., [1., 0.5, 60.]),
            (60., [2., 1., 60.]),
        ] {
            let input = rt.step(&p.script, t, 0., &[0.; 64]);
            for (key, n) in ["m_q1", "m_q2", "m_q3"].into_iter().zip(want) {
                assert_eq!(
                    input.vars[p.script.names.iter().position(|v| v == key).unwrap()],
                    n
                );
            }
        }
    }
    #[test]
    fn headerless_split_tokens_and_gap() {
        let result = parse(
            "split",
            "zoom 1\rper_frame_1=q1=1;rot+\rper_frame_2==q1;\rper_frame_4=q1=7;",
        )
        .unwrap();
        assert_eq!(result.equations, 2);
        assert!(result.report().contains("outside consecutive series"));
    }
    #[test]
    fn invalid() {
        for src in ["", "[preset00]", "[preset00]\nunknown=1", "zoom=1\0"] {
            assert!(parse("bad", src).is_err());
        }
    }
}
