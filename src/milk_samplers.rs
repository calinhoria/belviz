//! Build HLSL resource declarations for the names referenced by one stage.
use anyhow::{ensure, Result};
use std::{collections::BTreeSet, fmt::Write};

fn split(name: &str) -> (&str, &str) {
    for mode in ["fc", "fw", "pc", "pw"] {
        if let Some(base) = name.strip_prefix(mode).and_then(|s| s.strip_prefix('_')) {
            return (mode, base);
        }
    }
    (
        if matches!(name, "main" | "blur1" | "blur2" | "blur3") {
            "fc"
        } else {
            "fw"
        },
        name,
    )
}

pub struct Declarations {
    pub code: String,
    pub globals: String,
    pub initializers: String,
    pub textures: Vec<String>,
}

/// Split a shader prefix into top-level items: `;`-terminated declarations and
/// brace-delimited function definitions. The flag marks function definitions.
fn top_level_items(src: &str) -> Vec<(&str, bool)> {
    let mut items = Vec::new();
    let (mut depth, mut start, mut braced) = (0i32, 0, false);
    for (i, c) in src.char_indices() {
        match c {
            '{' => {
                depth += 1;
                braced = true;
            }
            '}' => {
                depth -= 1;
                if depth == 0 && braced {
                    items.push((&src[start..=i], true));
                    start = i + 1;
                    braced = false;
                }
            }
            ';' if depth == 0 => {
                if !src[start..i].trim().is_empty() {
                    items.push((&src[start..i], false));
                }
                start = i + 1;
                braced = false;
            }
            _ => {}
        }
    }
    if !src[start..].trim().is_empty() {
        items.push((&src[start..], false));
    }
    items
}

pub fn build(prefix: &str, body: &str, warp: bool) -> Result<Declarations> {
    let mut globals = String::new();
    let mut initializers = String::new();
    for (decl, is_function) in top_level_items(prefix) {
        let decl = decl.trim();
        let parts: Vec<_> = decl.split_whitespace().collect();
        // Resource declarations are replaced by the macros generated below.
        // Preserve ordinary global variables and helper functions for HLSL.
        if matches!(parts.as_slice(),["sampler"|"sampler2D"|"sampler3D",v] if v.starts_with("sampler_"))
            || matches!(parts.as_slice(),["float4",v] if v.starts_with("texsize_"))
        {
            continue;
        }
        // HLSL treats unqualified global variables as uniforms. MilkDrop uses
        // them as shader temporaries, so make them mutable static globals.
        let first = parts.first().copied().unwrap_or("");
        // MilkDrop allows flat scalar lists for constant vector tables.
        if let Some((head, list)) = decl.split_once('{') {
            if head.trim_start().starts_with("const float4 ") && head.trim_end().ends_with('=') {
                let values: Vec<_> = list
                    .trim_end_matches('}')
                    .trim_end_matches(',')
                    .split(',')
                    .collect();
                ensure!(values.len() % 4 == 0, "incomplete float4 array");
                write!(globals, "static {head}{{")?;
                for group in values.chunks_exact(4) {
                    write!(globals, "float4({}),", group.join(","))?;
                }
                globals.push_str("};\n");
                continue;
            }
        }
        // Mutable initializers can depend on q uniforms and earlier globals.
        // Assign them after the per-invocation inputs are available.
        if !is_function && first == "static" {
            if let Some((left, right)) = decl.split_once('=') {
                let tokens: Vec<_> = left.split_whitespace().collect();
                if let ["static", ty, name] = tokens.as_slice() {
                    if matches!(*ty, "float" | "float2" | "float3" | "float4")
                        && !name.contains('[')
                    {
                        writeln!(globals, "{left};")?;
                        writeln!(initializers, "{name} = {right};")?;
                        continue;
                    }
                }
            }
        }
        if is_function {
            globals.push_str(decl);
            globals.push('\n');
            continue;
        }
        if !matches!(first, "static" | "const") {
            globals.push_str("static ");
        }
        globals.push_str(decl);
        globals.push_str(";\n");
    }
    let mut keys = BTreeSet::<String>::from(["main".into()]);
    for token in [body, &globals, &initializers]
        .into_iter()
        .flat_map(|src| src.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
    {
        if let Some(name) = token
            .strip_prefix("sampler_")
            .or_else(|| token.strip_prefix("texsize_"))
        {
            ensure!(
                !name.is_empty() && name.len() <= 96,
                "invalid texture identifier"
            );
            keys.insert(name.to_owned());
        }
        if let Some(n) = token
            .strip_prefix("GetBlur")
            .filter(|v| matches!(*v, "1" | "2" | "3"))
        {
            keys.insert(format!("blur{n}"));
        }
    }
    let mut textures = Vec::new();
    let mut code = String::new();
    // PerPixelMesh rebinds unit zero after loading the shader samplers.
    let mut first_main = warp;
    for key in keys {
        let (mode, name) = split(&key);
        let sampler = match mode {
            "fw" => "md_wrap",
            "pc" => "md_point",
            "pw" => "md_point_wrap",
            _ => "md_linear",
        };
        let image = if name == "main" {
            "md_history".to_owned()
        } else {
            let dim = if matches!(name, "noisevol_lq" | "noisevol_hq") {
                3
            } else {
                2
            };
            let id = if let Some(i) = textures.iter().position(|v| v == name) {
                i
            } else {
                ensure!(
                    textures.len() < 15,
                    "maximum 15 additional textures per stage"
                );
                let i = textures.len();
                textures.push(name.to_owned());
                writeln!(
                    code,
                    "[[vk::binding({},0)]] Texture{dim}D<float4> md_img{i};",
                    6 + i
                )?;
                let depth = if dim == 3 { ",z" } else { "" };
                writeln!(code,"float4 md_size{i}() {{ uint w,h,z; md_img{i}.GetDimensions(w,h{depth}); return float4(w,h,1./w,1./h); }}")?;
                i
            };
            writeln!(code, "#define texsize_{key} md_size{id}()")?;
            format!("md_img{id}")
        };
        if name == "main" && first_main {
            first_main = false;
            writeln!(code, "#define sampler_{key}(U) (md_fx.z>0.0001 ? md_history.SampleLevel(md_wrap,(U),0.) : md_history.SampleLevel(md_linear,(U),0.))")?;
            continue;
        }
        writeln!(
            code,
            "#define sampler_{key}(U) {image}.SampleLevel({sampler},(U),0.)"
        )?;
    }
    Ok(Declarations {
        code,
        globals,
        initializers,
        textures,
    })
}
