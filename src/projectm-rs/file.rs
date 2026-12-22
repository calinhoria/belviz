//! PresetFileParser, projectM 569b46e. All code streams start at one.
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn read<'a>(
    text: &'a str,
    warnings: &mut BTreeSet<String>,
) -> BTreeMap<String, &'a str> {
    let mut fields = BTreeMap::new();
    for line in text.trim_start_matches('\u{feff}').split(['\r', '\n']) {
        let Some((key, value)) = line.split_once([' ', '=']) else {
            continue;
        };
        if !key.is_empty() {
            fields.entry(key.to_ascii_lowercase()).or_insert(value);
        }
    }
    let mut prefixes = [
        "per_frame_init_",
        "per_frame_",
        "per_pixel_",
        "warp_",
        "comp_",
    ]
    .map(String::from)
    .to_vec();
    for i in 0..4 {
        for phase in ["init", "per_frame", "per_point"] {
            prefixes.push(format!("wave_{i}_{phase}"));
            if phase != "per_point" {
                prefixes.push(format!("shape_{i}_{phase}"));
            }
        }
    }
    for prefix in prefixes {
        let mut next = 1;
        while next <= 99999 && fields.contains_key(&format!("{prefix}{next}")) {
            next += 1;
        }
        let shader = matches!(prefix.as_str(), "warp_" | "comp_");
        fields.retain(|key, value| {
            let Some(suffix) = key.strip_prefix(&prefix) else {
                return true;
            };
            if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
                return true;
            }
            if suffix.starts_with('0') || !matches!(suffix.parse::<u32>(),Ok(i) if i<next) {
                warnings.insert(format!(
                    "Skipped {prefix}* outside consecutive series 1..{next}"
                ));
                return false;
            }
            *value = value.strip_prefix('`').unwrap_or(value);
            if !shader {
                *value = value
                    .split("//")
                    .next()
                    .unwrap()
                    .split(r"\\")
                    .next()
                    .unwrap();
            }
            true
        });
    }
    fields
}

#[test]
fn delimiters_and_series() {
    let mut warnings = BTreeSet::new();
    let f=read("Zoom 1.5\rzoom=2\r\nwave_0_per_point1=`x=1;\\\\note\nwave_0_per_point3=x=0;\nwarp_1=`//shader\nwarp_2=\nwarp_3=`end",&mut warnings);
    assert_eq!(f["zoom"], "1.5");
    assert_eq!(f["wave_0_per_point1"], "x=1;");
    assert!(!f.contains_key("wave_0_per_point3"));
    assert_eq!(f["warp_1"], "//shader");
    assert_eq!(f["warp_3"], "end");
}
