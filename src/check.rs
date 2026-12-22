//! Shader checks without a GPU, with line numbers of the text the author wrote.
use crate::{effects, foreground, Document, Preset};
use anyhow::Result;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShaderProblem {
    /// `fragment`, `scene`, `foreground` or `effect`.
    pub part: &'static str,
    /// Position in the effect list when `part` is `effect`.
    pub index: usize,
    /// Counted from 1, absent when the mistake is not inside the text itself.
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
}

impl Document {
    /// Compile and validate every WGSL text of a native document. MilkDrop
    /// shaders are checked when their renderer is built.
    pub fn check_shaders(&self) -> Result<Vec<ShaderProblem>> {
        let (preset, _) = self.compile_report()?;
        let mut out = Vec::new();
        if crate::live::structure(&preset).is_some() {
            let code = crate::scene_code(&preset);
            out.extend(check("fragment", 0, &code, &preset.fragment));
        }
        if let Some(scene) = &preset.scene {
            match scene.text(&preset.root) {
                Ok(text) => out.extend(check("scene", 0, &crate::scene::code(&text), &text)),
                Err(e) => out.push(ShaderProblem {
                    part: "scene",
                    index: 0,
                    line: None,
                    column: None,
                    message: format!("{e:#}"),
                }),
            }
        }
        if let Some(fg) = &preset.foreground {
            out.extend(check("foreground", 0, &foreground::code(fg), fg.parts().0));
        }
        for (i, fx) in preset.effects.iter().enumerate() {
            match effect_source(&preset, fx) {
                Ok(None) => (),
                Ok(Some(text)) => out.extend(check("effect", i, &fx.code(&text), &text)),
                Err(e) => out.push(ShaderProblem {
                    part: "effect",
                    index: i,
                    line: None,
                    column: None,
                    message: format!("{e:#}"),
                }),
            }
        }
        Ok(out)
    }
}
fn effect_source(preset: &Preset, fx: &effects::Config) -> Result<Option<String>> {
    fx.custom_source(&preset.root)
}

/// Validate `code`, which contains the author's `text` somewhere.
fn check(part: &'static str, index: usize, code: &str, text: &str) -> Option<ShaderProblem> {
    let (message, location) = match naga::front::wgsl::parse_str(code) {
        Err(e) => {
            let detail = e.labels().next().map(|(_, l)| l.to_owned());
            let message = match detail.filter(|l| !l.is_empty()) {
                Some(label) if label != e.message() => format!("{} ({label})", e.message()),
                _ => e.message().to_owned(),
            };
            (message, e.location(code))
        }
        Ok(module) => {
            let e = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .err()?;
            // The outermost message only names the function.
            let mut source: &dyn std::error::Error = e.as_inner();
            let mut message = source.to_string();
            while let Some(next) = source.source() {
                message = format!("{message}: {next}");
                source = next;
            }
            let location = e
                .spans()
                // The smallest one is the most specific.
                .filter_map(|s| Some((s.0.to_range()?.len(), s)))
                .min_by_key(|(len, _)| *len)
                .map(|(_, s)| s)
                .map(|(span, _)| span.location(code));
            (message, location)
        }
    };
    let start = code.find(text).unwrap_or(0);
    let first = code[..start].matches('\n').count() as u32;
    let lines = text.lines().count().max(1) as u32;
    let line = location
        .map(|l| l.line_number)
        .and_then(|n| n.checked_sub(first))
        .filter(|n| (1..=lines).contains(n));
    Some(ShaderProblem {
        part,
        index,
        line,
        column: line.and(location.map(|l| l.line_position)),
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn problems(fragment: &str, rest: &str) -> Vec<ShaderProblem> {
        let mut doc = Document {
            name: "t".into(),
            fragment: fragment.into(),
            ..Default::default()
        };
        let extra: Document =
            Document::from_toml(&format!("name='x'\nversion=1\nfragment=''\n{rest}")).unwrap();
        doc.foreground = extra.foreground;
        doc.effect = extra.effect;
        doc.check_shaders().unwrap()
    }
    const GOOD: &str = "fn visualize(uv: vec2f) -> vec3f { return vec3f(uv, 0.); }";
    #[test]
    fn bundled_presets_are_clean() {
        for dir in ["presets", "presets/effects", "presets/scenes"] {
            for file in std::fs::read_dir(dir).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_some_and(|e| e == "belviz") {
                    let doc = Document::load(path.to_str().unwrap()).unwrap();
                    assert_eq!(doc.check_shaders().unwrap(), [], "{}", path.display());
                }
            }
        }
    }
    #[test]
    fn lines_are_counted_in_the_authors_text() {
        let found = problems(
            "\nfn visualize(uv: vec2f) -> vec3f {\n    return vec3f(nope);\n}",
            "",
        );
        assert_eq!((found.len(), found[0].line), (1, Some(3)), "{found:?}");
        assert!(found[0].message.contains("nope"), "{found:?}");
        // Found by the validator, not the parser.
        let found = problems(
            "fn visualize(uv: vec2f) -> vec3f {\n    let a = uv * 2;\n    let b = uv + vec3f(1.);\n    return vec3f(b.x);\n}",
            "",
        );
        assert_eq!(
            (found[0].part, found[0].line),
            ("fragment", Some(3)),
            "{found:?}"
        );
        // Only the function is known for a wrong return type.
        let found = problems(
            "\nfn visualize(uv: vec2f) -> vec3f {\n    return uv;\n}",
            "",
        );
        assert_eq!(found[0].line, Some(2), "{found:?}");
        let found = problems(GOOD, "[foreground]\nshader='''\nfn foreground(uv: vec2f) -> vec4f {\n return vec4f(1.) +;\n}'''");
        assert_eq!(
            (found[0].part, found[0].line),
            ("foreground", Some(2)),
            "{found:?}"
        );
    }
    #[test]
    fn mistakes_outside_the_text_have_no_line() {
        let found = problems("fn other() {}", "");
        assert_eq!(found[0].line, None, "{found:?}");
    }
    #[test]
    fn custom_effect_files() {
        let found = problems(GOOD, "[[effect]]\ntype='fire'\nshader='missing.wgsl'");
        assert!(found[0].part == "effect" && found[0].message.contains("missing.wgsl"));
        assert_eq!(problems(GOOD, "[[effect]]\ntype='fire'"), []);
    }
}
