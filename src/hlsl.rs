//! MilkDrop 2 shader_body -> HLSL -> SPIR-V -> a callable WGSL function.
use anyhow::{ensure, Context, Result};
use naga::{
    valid::{Capabilities, ValidationFlags, Validator},
    Binding,
};
use std::fmt::Write;

fn portable_types(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(start) = rest.find(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let len = rest
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count();
        let (token, tail) = rest.split_at(len);
        out.push_str(match token {
            // Metal does not expose fp64. projectM's HLSL double values are
            // visual temporaries, so use the fp32 representation available on
            // every BelViz backend.
            "double" | "float1" => "float",
            "double2" => "float2",
            "double3" => "float3",
            "double4" => "float4",
            _ => token,
        });
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// Replace comments with whitespace so later textual scans only see code.
fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(start) = rest.find('/') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
        } else if let Some(comment) = rest.strip_prefix("/*") {
            out.push(' ');
            rest = comment.split_once("*/").map_or("", |(_, tail)| tail);
        } else {
            out.push('/');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Rewrite `while(c)` and `for(a;c;d)` so every loop shares one iteration
/// budget, and reject `do` loops. A runaway loop then ends instead of hanging
/// the GPU.
fn bound_loops(body: &str) -> Result<String> {
    const BUDGET: u32 = 512;
    let mut out = String::with_capacity(body.len() + 64);
    let mut rest = body;
    loop {
        let found = rest
            .match_indices(|c: char| c.is_ascii_alphabetic())
            .find_map(|(i, _)| {
                let before_ok = i == 0
                    || !(rest.as_bytes()[i - 1].is_ascii_alphanumeric()
                        || rest.as_bytes()[i - 1] == b'_');
                if !before_ok {
                    return None;
                }
                ["while", "for", "do"]
                    .into_iter()
                    .find(|kw| {
                        rest[i..].starts_with(kw)
                            && !rest[i + kw.len()..]
                                .starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    })
                    .map(|kw| (i, kw))
            });
        let Some((i, kw)) = found else {
            out.push_str(rest);
            return Ok(out);
        };
        ensure!(kw != "do", "unsupported shader statement: do");
        out.push_str(&rest[..i]);
        let after = &rest[i + kw.len()..];
        let open = after.find('(').context("malformed loop")?;
        ensure!(after[..open].trim().is_empty(), "malformed loop");
        let mut depth = 0;
        let mut close = None;
        for (j, c) in after[open..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + j);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close.context("malformed loop")?;
        let inner = &after[open + 1..close];
        let guard = format!("md_loop++<{BUDGET}");
        if kw == "while" {
            write!(out, "while(({inner})&&{guard})")?;
        } else {
            let mut parts = vec![];
            let (mut d, mut last) = (0, 0);
            for (j, c) in inner.char_indices() {
                match c {
                    '(' => d += 1,
                    ')' => d -= 1,
                    ';' if d == 0 => {
                        parts.push(&inner[last..j]);
                        last = j + 1;
                    }
                    _ => {}
                }
            }
            parts.push(&inner[last..]);
            ensure!(parts.len() == 3, "malformed for loop");
            let cond = if parts[1].trim().is_empty() {
                "true"
            } else {
                parts[1]
            };
            write!(out, "for({};({cond})&&{guard};{})", parts[0], parts[2])?;
        }
        rest = &after[close + 1..];
    }
}

pub fn translate(src: &str, names: &[String]) -> Result<String> {
    translate_stage(src, names, false)
}

// Resolve only literal branches and identifier aliases. Never send preset
// directives to the shader compiler or expand arbitrary macro bodies.
fn simple_directives(src: &str) -> Result<String> {
    let mut aliases = std::collections::BTreeMap::new();
    let mut out = String::new();
    let mut branch = None;
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() <= 96
            && !s.as_bytes()[0].is_ascii_digit()
            && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    for line in src.lines() {
        let line = line.split("//").next().unwrap().trim();
        if line.starts_with('#') {
            let parts: Vec<_> = line.split_whitespace().collect();
            match parts.as_slice() {
                ["#if", flag @ ("0" | "1")] if branch.is_none() => {
                    branch = Some((*flag == "1", false))
                }
                ["#else"] if matches!(branch, Some((_, false))) => {
                    branch = Some((!branch.unwrap().0, true))
                }
                ["#endif"] if branch.is_some() => branch = None,
                ["#define", key, value] if branch.is_none() && valid(key) && valid(value) => {
                    aliases.insert(*key, *value);
                }
                _ => anyhow::bail!("unsupported shader directive"),
            }
            continue;
        }
        if matches!(branch, Some((false, _))) {
            continue;
        }
        for word in line.split_inclusive(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            let name = word.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            out.push_str(aliases.get(name).copied().unwrap_or(name));
            out.push_str(&word[name.len()..]);
            ensure!(out.len() <= 32768, "expanded shader too large");
        }
        out.push('\n');
    }
    ensure!(
        branch.is_none() && !out.contains('#'),
        "invalid shader directive"
    );
    Ok(out)
}

#[test]
fn literal_shader_branches_and_aliases() {
    assert_eq!(
        simple_directives("#define src dst\n#if 0\nbad\n#else // fallback\nsrc + src2\n#endif")
            .unwrap(),
        "dst + src2\n"
    );
    for src in [
        "#include foo",
        "#if 1",
        "#define expr a+b",
        "#if 0\n#else\n#else\n#endif",
    ] {
        assert!(simple_directives(src).is_err());
    }
}

pub fn translate_stage(src: &str, names: &[String], warp: bool) -> Result<String> {
    ensure!(
        src.len() <= 32768 && !src.contains('\0'),
        "shader too large or contains preprocessing directives"
    );
    let mut src = strip_comments(src);
    if src.contains('#') {
        src = simple_directives(&src)?;
    }
    let (prefix, body) = src
        .split_once("shader_body")
        .context("missing shader_body")?;
    let body = body
        .trim()
        .trim_end_matches(';')
        .trim()
        .strip_prefix('{')
        .and_then(|b| b.strip_suffix('}'))
        .context("expected shader_body {{ ... }}")?;
    let mut depth = 0;
    for c in body.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        ensure!((0..=16).contains(&depth), "invalid shader nesting");
    }
    ensure!(depth == 0, "unbalanced shader body");
    for token in body.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        ensure!(
            !matches!(token, "discard" | "clip" | "return" | "asm"),
            "unsupported shader statement: {token}"
        );
    }
    let mut prelude = String::new();
    for i in 0..32 {
        writeln!(
            prelude,
            "#define q{} q{}.{}",
            i + 1,
            (b'a' + i / 4) as char,
            b"xyzw"[(i % 4) as usize] as char
        )?;
    }
    let prefix = bound_loops(&portable_types(prefix))?;
    let body = bound_loops(&portable_types(body))?;
    let resources = crate::milk_samplers::build(&prefix, &body, warp)?;
    let source = prelude
        + &include_str!("milk_hlsl.hlsl")
            .replace(
                "// TEXTURES",
                &format!(
                    "{}\nstatic int md_loop = 0;\n{}",
                    resources.code, resources.globals
                ),
            )
            .replace("// USER_BODY", &(resources.initializers + &body));
    let mut module = naga::front::spv::parse_u8_slice(&to_spirv(&source)?, &Default::default())?;
    let mut entry = module
        .entry_points
        .pop()
        .context("missing HLSL entry point")?
        .function;
    entry.name = Some("belviz_hlsl".into());
    let mut params = vec![];
    for arg in &mut entry.arguments {
        let Some(Binding::Location { location, .. }) = arg.binding.take() else {
            anyhow::bail!("unexpected shader input")
        };
        params.push(match location {
            0 => "vec4f(coords,original)".into(),
            1 => "vec4f(frame.bass,frame.audio.xy,frame.audio.w)".into(),
            2 => "vec4f(frame.size,frame.time,frame.motion.x)".into(),
            11 => "frame.attenuated".into(),
            12 => "frame.fx[2]".into(),
            13 => "frame.comparison[0]".into(),
            14 => "frame.comparison[1]".into(),
            15 => "frame.blur[0]".into(),
            16 => "frame.blur[1]".into(),
            17 => "frame.clock".into(),
            3..=10 => {
                let channels = [0, 1, 2, 3].map(|i| {
                    let name = format!("m_q{}", (location - 3) * 4 + i + 1);
                    names
                        .iter()
                        .position(|v| v == &name)
                        .map_or("0.".into(), |slot| format!("state({slot}u)"))
                });
                format!("vec4f({})", channels.join(","))
            }
            _ => anyhow::bail!("unsupported HLSL input"),
        });
    }
    entry
        .result
        .as_mut()
        .context("missing HLSL output")?
        .binding = None;
    module.functions.append(entry, naga::Span::UNDEFINED);
    let mut main_used = [false; 2];
    for (_, global) in module.global_variables.iter_mut() {
        if let Some(binding) = &global.binding {
            ensure!(
                binding.group == 0 && binding.binding > 0,
                "unexpected shader resource: {binding:?}"
            );
            let id = binding.binding;
            global.name = Some(match id {
                1 | 2 => {
                    main_used[(id - 1) as usize] = true;
                    if id == 1 { "md_history" } else { "md_linear" }.into()
                }
                3..=5 => format!("md_filter_{id}x"),
                _ => {
                    let key = resources
                        .textures
                        .get((id - 6) as usize)
                        .context("unknown texture")?;
                    let hex: String = key.bytes().map(|b| format!("{b:02x}")).collect();
                    format!("md_asset_{hex}x")
                }
            });
        }
    }
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut code =
        naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty())?;
    // Metal with wgpu 0.20 assigns implicit texture/sampler indices in declaration
    // order. Keep the emitted resource declarations in bind-group order as well.
    let mut declarations = std::collections::BTreeMap::new();
    if !main_used[0] {
        declarations.insert(
            1,
            "@group(0) @binding(1) var md_history:texture_2d<f32>;".to_owned(),
        );
    }
    if !main_used[1] {
        declarations.insert(2, "@group(0) @binding(2) var md_linear:sampler;".to_owned());
    }
    const MARKER: &str = "@group(0) @binding(";
    while let Some(start) = code.find(MARKER) {
        let number = code[start + MARKER.len()..]
            .split_once(')')
            .context("bad WGSL binding")?
            .0
            .parse::<u32>()?;
        let end = start
            + code[start..]
                .find(';')
                .context("missing WGSL declaration")?
            + 1;
        declarations.insert(number, code.drain(start..end).collect());
    }
    code.insert_str(
        0,
        &declarations.into_values().collect::<Vec<_>>().join("\n"),
    );
    writeln!(code, "fn md_run(coords:vec2f,original:vec2f)->vec3f {{")?;
    if !main_used.iter().all(|used| *used) {
        code.push_str("if frame.size.x < 0. {return textureSampleLevel(md_history,md_linear,coords,0.).rgb;}\n");
    }
    writeln!(code, "return belviz_hlsl({}).rgb;\n}}", params.join(","))?;
    let full = format!("{}\n{code}", crate::HEADER);
    let parsed = naga::front::wgsl::parse_str(&full)
        .map_err(|e| anyhow::anyhow!("{}", e.emit_to_string(&full)))?;
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&parsed)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok(code)
}

#[test]
fn translation() {
    let result = translate(
        "shader_body {ret=tex2D(sampler_main,uv).rgb*float3(q1,mid,time);}",
        &["m_q1".into()],
    )
    .unwrap();
    assert!(result.contains("state(0u)"));
    translate("shader_body {ret=1;}", &[]).unwrap();
}

#[test]
fn runaway_loops_are_bounded() {
    assert!(translate("shader_body { do { ret+=1; } while(true); }", &[]).is_err());
    translate("shader_body { while(true){ ret+=0.001; } }", &[]).unwrap();
    translate("shader_body { for(;;){ ret+=0.001; } }", &[]).unwrap();
}

#[test]
fn runaway_helper_loops_are_bounded() {
    let shader = |body: &str| {
        format!("float3 f(float3 c){{ {body} return c; }} shader_body {{ ret=f(ret); }}")
    };
    assert!(translate(&shader("do { c+=1; } while(true);"), &[]).is_err());
    for body in ["while(true){ c+=0.001; }", "for(;;){ c+=0.001; }"] {
        assert!(translate(&shader(body), &[]).unwrap().contains("512"));
    }
}

#[test]
fn comments_are_not_code() {
    let plain = translate(
        "sampler sampler_tiles; shader_body { ret=tex2D(sampler_tiles,uv).rgb; ret*=2/1; }",
        &[],
    )
    .unwrap();
    let commented = translate(
        "// for # shader_body {\nsampler sampler_tiles; /* do { */ shader_body { // return\n ret=tex2D(sampler_tiles,uv).rgb; /* clip\n while */ ret*=2/1; // boost for the glow }\n}",
        &[],
    )
    .unwrap();
    assert_eq!(plain, commented);
    assert_eq!(strip_comments("a/b /* open"), "a/b  ");
}

#[test]
fn helper_functions_survive() {
    translate(
        "static float k = 1; float3 f(float3 c){ c*=2; return c; } shader_body { ret=f(ret)*k; }",
        &[],
    )
    .unwrap();
}

#[test]
fn milkdrop_shader_constructs() {
    translate(
        "float3 color; double3 portable; shader_body { q25=1; color=lum(GetPixel(uv)); float n=0; while(n<3) { color+=roam_sin.xyz; n++; } for(int i=0;i<2;i++) { color+=slow_roam_cos.xyz; } ret=color+portable+tex2d(sampler_noise_lq,uv); }",
        &[],
    )
    .unwrap();
}

#[test]
fn scalar_and_vector_helpers() {
    translate(
        "shader_body {float1 p=uv.x; ret=float3(normalize(p),normalize(uv));}",
        &[],
    )
    .unwrap();
}
#[test]
fn flat_constant_table() {
    let src = "const float4 a[2]={1,2,3,4,5,6,7,8}; shader_body {ret=a[int(uv.x)].rgb;}";
    translate(src, &[]).unwrap();
    assert!(translate("const float4 a[1]={1,2}; shader_body {ret=0;}", &[]).is_err());
}
#[test]
fn globals_depend_on_q() {
    let src =
        "static float a=q1; static float b=a*2; float get(){return b;} shader_body {ret=get();}";
    assert!(translate(src, &["m_q1".into()])
        .unwrap()
        .contains("state(0u)"));
}

#[test]
fn sampler_used_only_in_helper() {
    let src="sampler sampler_tiles; float3 wall(float2 at){return tex2D(sampler_tiles,at).brg;} shader_body {ret=wall(uv);}";
    translate(src, &[]).unwrap();
}
#[cfg(feature = "milkdrop")]
fn to_spirv(source: &str) -> Result<Vec<u8>> {
    let compiler = shaderc::Compiler::new()?;
    let mut options = shaderc::CompileOptions::new()?;
    options.set_source_language(shaderc::SourceLanguage::HLSL);
    options.set_optimization_level(shaderc::OptimizationLevel::Performance);
    let binary = compiler.compile_into_spirv(
        source,
        shaderc::ShaderKind::Fragment,
        "milk.hlsl",
        "main",
        Some(&options),
    )?;
    Ok(binary.as_binary_u8().to_vec())
}
#[cfg(not(feature = "milkdrop"))]
fn to_spirv(_: &str) -> Result<Vec<u8>> {
    anyhow::bail!("MilkDrop shaders need the \"milkdrop\" feature")
}
