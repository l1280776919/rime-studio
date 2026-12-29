//! Weasel reads dimensions below style/layout except for font sizes.
//! Read inherited values from the source file, never from an old build/ output.
use crate::backend::*;
use crate::{AppearanceConfig, RimeError};
use serde_yaml::{Mapping, Value};
use std::path::Path;

pub(super) fn read_source(user_dir: &Path) -> YamlConfig {
    let path = if user_dir.join("weasel.yaml").exists() {
        resolve_user_relative_path(user_dir, "weasel.yaml", true).ok()
    } else {
        system_data_dirs()
            .iter()
            .find_map(|dir| resolve_user_relative_path(dir, "weasel.yaml", true).ok())
    };
    path.and_then(|path| read_yaml_header(&path, false).ok())
        .map(|text| YamlConfig::inspect(&text))
        .unwrap_or_default()
}

fn dimension<'a>(doc: &'a YamlConfig, key: &str) -> Option<&'a Value> {
    doc.get(&format!("style/layout/{key}"))
        .or_else(|| doc.get("style/layout")?.get(key))
        .or_else(|| doc.get("style")?.get(format!("layout/{key}")))
}

pub(super) struct WeaselStyle<'a> {
    pub custom: &'a YamlConfig,
    pub base: &'a YamlConfig,
}

impl WeaselStyle<'_> {
    pub fn text(&self, path: &str) -> Option<String> {
        self.custom.string(path).or_else(|| self.base.string(path))
    }

    pub fn font_size(&self, key: &str, fallback: u32) -> u32 {
        self.text(key)
            .and_then(|s| s.parse().ok())
            .unwrap_or(fallback)
    }

    pub fn toggle(&self, key: &str) -> bool {
        self.custom
            .boolean(key)
            .or_else(|| self.base.boolean(key))
            .unwrap_or(true)
    }

    pub fn candidate_format(&self) -> String {
        if let Some(format) = self.text("style/label_format") {
            return format!("{}%@", format.replace("%s", "%c"));
        }
        self.custom
            .string("style/candidate_format")
            .unwrap_or_else(|| "%c. %@".into())
    }

    fn number(&self, keys: &[&str]) -> Option<i32> {
        // Weasel resolves aliases after applying the custom file. A more
        // specific inherited key can therefore win over a generic patch.
        keys.iter().find_map(|key| {
            let value = dimension(self.custom, key).or_else(|| dimension(self.base, key))?;
            yaml_value_to_string(value)?.parse().ok()
        })
    }

    pub fn size(&self, keys: &[&str], fallback: u32) -> u32 {
        self.number(keys).map(i32::unsigned_abs).unwrap_or(fallback)
    }

    pub fn margin(&self, key: &str, fallback: i32) -> i32 {
        // A negative margin deliberately hides the native candidate window.
        self.number(&[key]).unwrap_or(fallback)
    }

    pub fn customized(&self) -> bool {
        self.custom
            .number("style/font_point")
            .is_some_and(|value| value != 11)
            || [
                "style/label_font_point",
                "style/comment_font_point",
                "style/layout",
            ]
            .iter()
            .any(|key| self.custom.get(key).is_some())
            || self.custom.patch().is_some_and(|patch| {
                patch
                    .keys()
                    .filter_map(Value::as_str)
                    .any(|key| key.starts_with("style/layout/"))
            })
    }
}

// Preserve slash keys, grouped "style/layout" patches and nested mappings.
// A scalar parent or ambiguous duplicate cannot be updated without replacing
// someone else's layout. Unrelated font and palette edits remain possible.
fn set_dimension(patch: &mut Mapping, key: &str, number: i64) -> Result<(), RimeError> {
    let path = format!("style/layout/{key}");
    let local = format!("layout/{key}");
    let style = patch.get("style");
    let grouped = patch.get("style/layout");
    let nested = style.and_then(|s| s.get("layout"));
    let present = [
        patch.contains_key(&path),
        grouped.and_then(|map| map.get(key)).is_some(),
        nested.and_then(|map| map.get(key)).is_some(),
        style.and_then(|map| map.get(&local)).is_some(),
    ];
    if present.iter().filter(|flag| **flag).count() > 1
        || [style, grouped, nested]
            .into_iter()
            .flatten()
            .any(|v| !v.is_mapping())
    {
        return Err(RimeError::YamlParseError(format!(
            "无法安全更新 {path}，请先在配置中心检查重复或非映射的布局配置"
        )));
    }
    let value = Value::from(number);
    if present[0] {
        patch.insert(yaml_str(&path), value);
        return Ok(());
    }
    let (target, field) = if present[3] {
        (patch.get_mut("style"), local.as_str())
    } else if present[1] || (!present[2] && grouped.is_some()) {
        (patch.get_mut("style/layout"), key)
    } else if nested.is_some() {
        (
            patch
                .get_mut("style")
                .and_then(|value| value.get_mut("layout")),
            key,
        )
    } else {
        patch.insert(yaml_str(&path), value);
        return Ok(());
    };
    if let Some(Value::Mapping(map)) = target {
        map.insert(yaml_str(field), value);
    }
    Ok(())
}

pub(super) fn apply(
    patch: &mut Mapping,
    style: &WeaselStyle<'_>,
    before: &AppearanceConfig,
    next: &AppearanceConfig,
) -> Result<(), RimeError> {
    for (path, old, new) in [
        ("style/font_point", before.font_point, next.font_point),
        (
            "style/label_font_point",
            before.label_font_point,
            next.label_font_point,
        ),
        (
            "style/comment_font_point",
            before.comment_font_point,
            next.comment_font_point,
        ),
    ] {
        if old != new {
            set_patch_path(patch, path, Value::from(new));
        }
    }
    let preferred = |key: &'static str, fallback: &'static str| {
        if dimension(style.custom, key)
            .or_else(|| dimension(style.base, key))
            .is_some()
        {
            key
        } else {
            fallback
        }
    };
    let border = preferred("border", "border_width");
    // If the outer corner inherits round_corner, changing just the selection
    // radius must not also resize the window's corners.
    let inner_radius = if dimension(style.custom, "corner_radius")
        .or_else(|| dimension(style.base, "corner_radius"))
        .is_none()
        && before.corner_radius == next.corner_radius
    {
        "hilited_corner_radius"
    } else {
        preferred("hilited_corner_radius", "round_corner")
    };
    for (key, old, new) in [
        ("corner_radius", before.corner_radius, next.corner_radius),
        (inner_radius, before.round_corner, next.round_corner),
        (border, before.border_width, next.border_width),
        ("spacing", before.spacing, next.spacing),
        (
            "candidate_spacing",
            before.candidate_spacing,
            next.candidate_spacing,
        ),
        ("hilite_spacing", before.hilite_spacing, next.hilite_spacing),
        (
            "hilite_padding_x",
            before.hilite_padding_x,
            next.hilite_padding_x,
        ),
        (
            "hilite_padding_y",
            before.hilite_padding_y,
            next.hilite_padding_y,
        ),
    ] {
        if old != new {
            set_dimension(patch, key, i64::from(new))?;
        }
    }
    for (key, old, new) in [
        ("margin_x", before.margin_x, next.margin_x),
        ("margin_y", before.margin_y, next.margin_y),
    ] {
        if old != new {
            set_dimension(patch, key, i64::from(new))?;
        }
    }
    Ok(())
}
