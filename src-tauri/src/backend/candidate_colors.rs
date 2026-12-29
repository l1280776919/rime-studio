//! The UI uses Weasel's default ABGR order internally. Decode inherited
//! palettes for display and encode edited colors in their original order.
use crate::backend::{get_patch_path, normalize_color, yaml_value_to_string, YamlConfig};
use crate::ColorScheme;
use serde_yaml::{Mapping, Value};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum ColorFormat {
    Abgr,
    Argb,
    Rgba,
}

impl ColorFormat {
    // Both swaps are their own inverse. Six-digit colors have no alpha.
    pub fn convert(self, text: &str) -> String {
        let Some(hex) = text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .or_else(|| text.strip_prefix('#'))
        else {
            return text.to_owned();
        };
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return text.to_owned();
        }
        let expanded: String;
        let hex = if matches!(hex.len(), 3 | 4) {
            expanded = hex.chars().flat_map(|ch| [ch, ch]).collect();
            &expanded
        } else {
            hex
        };
        if !matches!(hex.len(), 6 | 8) {
            return text.to_owned();
        }
        let Ok(number) = u32::from_str_radix(hex, 16) else {
            return text.to_owned();
        };
        let value = match self {
            Self::Abgr => number,
            _ if hex.len() == 6 => number.swap_bytes() >> 8,
            Self::Argb => (number & 0xff00_0000) | ((number & 0xff_ffff).swap_bytes() >> 8),
            Self::Rgba => number.swap_bytes(),
        };
        format!("0x{value:0width$X}", width = hex.len())
    }
}

fn yaml_color_string(value: &Value) -> Option<String> {
    match value {
        Value::Number(num) => num.as_u64().map(|v| {
            if v > 0xFF_FFFF {
                format!("0x{v:08X}")
            } else {
                format!("0x{v:06X}")
            }
        }),
        _ => yaml_value_to_string(value),
    }
}

pub(super) struct Scheme<'a> {
    patch: &'a Mapping,
    base: Option<&'a Value>,
    prefix: String,
}

impl<'a> Scheme<'a> {
    pub fn new(patch: &'a Mapping, source: &'a YamlConfig, name: &str) -> Self {
        let prefix = format!("preset_color_schemes/{name}");
        Self {
            patch,
            base: source.get(&prefix),
            prefix,
        }
    }

    fn field(&self, key: &str) -> Option<&Value> {
        self.patch
            .get(format!("{}/{key}", self.prefix).as_str())
            .or_else(|| get_patch_path(self.patch, &self.prefix)?.get(key))
            .or_else(|| self.base?.get(key))
    }

    pub fn format(&self) -> ColorFormat {
        match self.field("color_format").and_then(Value::as_str) {
            Some("rgba") => ColorFormat::Rgba,
            Some("argb") => ColorFormat::Argb,
            _ => ColorFormat::Abgr,
        }
    }

    pub fn label(&self, name: &str) -> String {
        self.field("name")
            .and_then(yaml_value_to_string)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| name.into())
    }

    pub fn read(&self, name: &str) -> ColorScheme {
        let format = self.format();
        let color = |key: &str, fallback: &str| {
            let raw = self.field(key).and_then(yaml_color_string);
            normalize_color(raw.map(|s| format.convert(s.trim())), fallback)
        };
        let background = color("back_color", "0xFFFFFF");
        let text = color("text_color", "0x000000");
        let candidate = color("candidate_text_color", &text);
        let label = color("label_color", &candidate);
        let highlight = color("hilited_text_color", &text);
        let highlight_bg = color("hilited_back_color", &background);
        let active = color("hilited_candidate_text_color", &highlight);
        ColorScheme {
            name: name.into(),
            label: self.label(name),
            border_color: color("border_color", &text),
            comment_text_color: color("comment_text_color", &label),
            hilited_candidate_back_color: color("hilited_candidate_back_color", &highlight_bg),
            hilited_label_color: color("hilited_label_color", &active),
            back_color: background,
            text_color: text,
            candidate_text_color: candidate,
            label_color: label,
            hilited_text_color: highlight,
            hilited_back_color: highlight_bg,
            hilited_candidate_text_color: active,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_order_is_reversible_including_transparency() {
        for (format, source, abgr) in [
            (ColorFormat::Argb, "0xAABB1122", "0xAA2211BB"),
            (ColorFormat::Rgba, "0xBB1122AA", "0xAA2211BB"),
            (ColorFormat::Rgba, "0x112233", "0x332211"),
            (ColorFormat::Abgr, "0x00112233", "0x00112233"),
        ] {
            assert_eq!(format.convert(source), abgr);
            assert_eq!(format.convert(abgr), source);
        }
        assert_eq!(ColorFormat::Argb.convert("0xabc"), "0xCCBBAA");
        assert_eq!(ColorFormat::Abgr.convert("unknown"), "unknown");
    }
}
