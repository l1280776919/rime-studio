use crate::backend::*;
use crate::*;
use serde_yaml::{Mapping, Value};
use std::{fs, path::Path};

pub(crate) const SYSTEM_THEME_NAMES: &[&str] = &[
    "rime_studio_blue",
    "rime_studio_ice",
    "rime_studio_night_blue",
    "rime_studio_dark",
    "rime_studio_warm",
    "rime_studio_bamboo",
    // Happy Hues 内置方案：加载时排除自定义列表，切换主题时保留已保存的配色。
    "rime_studio_happy_hues_1",
    "rime_studio_happy_hues_2",
    "rime_studio_happy_hues_3",
    "rime_studio_happy_hues_4",
    "rime_studio_happy_hues_5",
    "rime_studio_happy_hues_6",
    "rime_studio_happy_hues_7",
    "rime_studio_happy_hues_8",
    "rime_studio_happy_hues_9",
    "rime_studio_happy_hues_10",
    "rime_studio_happy_hues_11",
    "rime_studio_happy_hues_12",
    "rime_studio_happy_hues_13",
    "rime_studio_happy_hues_14",
    "rime_studio_happy_hues_15",
    "rime_studio_happy_hues_16",
    "rime_studio_happy_hues_17",
];

fn yaml_u32(value: u32) -> Value {
    Value::from(i64::from(value))
}

fn yaml_color_string(value: &Value) -> Option<String> {
    match value {
        // YAML parses unquoted 0xBBGGRR literals as integers; restore 0x hex for frontend CSS conversion.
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

fn scheme_field<'a>(patch: &'a Mapping, name: &str, key: &str) -> Option<&'a Value> {
    // Weasel configs also commonly group all properties under one slash key,
    // for example "preset_color_schemes/blue": {name: Blue, ...}.
    let prefix = format!("preset_color_schemes/{name}");
    patch
        .get(format!("{prefix}/{key}").as_str())
        .or_else(|| get_patch_path(patch, &prefix)?.get(key))
}

fn scheme_color(patch: &Mapping, name: &str, key: &str, fallback: &str) -> String {
    normalize_color(
        scheme_field(patch, name, key).and_then(yaml_color_string),
        fallback,
    )
}

fn scheme_label(patch: &Mapping, name: &str) -> String {
    scheme_field(patch, name, "name")
        .and_then(yaml_value_to_string)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| name.to_string())
}

fn read_scheme_from_patch(patch: &Mapping, name: &str) -> ColorScheme {
    ColorScheme {
        name: name.to_string(),
        label: scheme_label(patch, name),
        back_color: scheme_color(patch, name, "back_color", "0xFFF8F0"),
        border_color: scheme_color(patch, name, "border_color", "0xE8CFAF"),
        text_color: scheme_color(patch, name, "text_color", "0x4A2F18"),
        candidate_text_color: scheme_color(patch, name, "candidate_text_color", "0x4A2F18"),
        comment_text_color: scheme_color(patch, name, "comment_text_color", "0x8A735E"),
        hilited_text_color: scheme_color(patch, name, "hilited_text_color", "0xFFFFFF"),
        hilited_back_color: scheme_color(patch, name, "hilited_back_color", "0xD37D2F"),
        hilited_candidate_text_color: scheme_color(
            patch,
            name,
            "hilited_candidate_text_color",
            "0xFFFFFF",
        ),
        hilited_candidate_back_color: scheme_color(
            patch,
            name,
            "hilited_candidate_back_color",
            "0xD37D2F",
        ),
    }
}

fn write_scheme_to_patch(patch: &mut Mapping, scheme: &ColorScheme, create: bool) {
    // A system or third-party scheme can inherit most of its colors. Reading it
    // fills in preview defaults that must not become overrides on a font change.
    let prefix = format!("preset_color_schemes/{}", scheme.name);
    let previous = read_scheme_from_patch(patch, &scheme.name);
    if create {
        set_patch_path(patch, &format!("{prefix}/author"), yaml_str("Rime Studio"));
    }
    let mut write = |key: &str, old: &str, new: &str| {
        if create || old != new {
            let path = format!("{prefix}/{key}");
            if !patch.contains_key(path.as_str()) {
                if let Some(Value::Mapping(fields)) = patch.get_mut(prefix.as_str()) {
                    fields.insert(yaml_str(key), yaml_str(new));
                    return;
                }
            }
            set_patch_path(patch, &path, yaml_str(new));
        }
    };
    write("name", &previous.label, &scheme.label);
    write("back_color", &previous.back_color, &scheme.back_color);
    write("border_color", &previous.border_color, &scheme.border_color);
    write("text_color", &previous.text_color, &scheme.text_color);
    write(
        "candidate_text_color",
        &previous.candidate_text_color,
        &scheme.candidate_text_color,
    );
    write(
        "comment_text_color",
        &previous.comment_text_color,
        &scheme.comment_text_color,
    );
    write(
        "hilited_text_color",
        &previous.hilited_text_color,
        &scheme.hilited_text_color,
    );
    write(
        "hilited_back_color",
        &previous.hilited_back_color,
        &scheme.hilited_back_color,
    );
    write(
        "hilited_candidate_text_color",
        &previous.hilited_candidate_text_color,
        &scheme.hilited_candidate_text_color,
    );
    write(
        "hilited_candidate_back_color",
        &previous.hilited_candidate_back_color,
        &scheme.hilited_candidate_back_color,
    );
}

fn appearance_as_scheme(config: &AppearanceConfig) -> ColorScheme {
    ColorScheme {
        name: config.theme_name.clone(),
        label: config.theme_name.clone(),
        back_color: config.back_color.clone(),
        border_color: config.border_color.clone(),
        text_color: config.text_color.clone(),
        candidate_text_color: config.candidate_text_color.clone(),
        comment_text_color: config.comment_text_color.clone(),
        hilited_text_color: config.hilited_text_color.clone(),
        hilited_back_color: config.hilited_back_color.clone(),
        hilited_candidate_text_color: config.hilited_candidate_text_color.clone(),
        hilited_candidate_back_color: config.hilited_candidate_back_color.clone(),
    }
}

pub(crate) fn current_theme_name(weasel: &YamlConfig) -> String {
    weasel
        .string("style/color_scheme")
        .or_else(|| weasel.string("name"))
        .unwrap_or_else(|| "rime_studio_blue".to_string())
}

pub(crate) fn read_appearance_config_checked(
    user_dir: &Path,
) -> Result<AppearanceConfig, RimeError> {
    let weasel = YamlConfig::read_custom(user_dir, "weasel.custom.yaml")?;
    let default = YamlConfig::read_custom(user_dir, "default.custom.yaml")?;
    Ok(appearance_from_documents(&weasel, &default))
}

fn appearance_from_documents(weasel: &YamlConfig, default: &YamlConfig) -> AppearanceConfig {
    let empty = Mapping::new();
    let patch = weasel.patch().unwrap_or(&empty);
    let theme_name = current_theme_name(weasel);
    let current = read_scheme_from_patch(patch, &theme_name);
    let custom_schemes = collect_color_scheme_names(patch)
        .into_iter()
        .filter(|name| !SYSTEM_THEME_NAMES.contains(&name.as_str()))
        .map(|name| read_scheme_from_patch(patch, &name))
        .collect();

    AppearanceConfig {
        theme_name,
        font_point: weasel.number("style/font_point").unwrap_or(11),
        label_font_point: weasel.number("style/label_font_point").unwrap_or(10),
        font_face: weasel.string("style/font_face").unwrap_or_default(),
        label_font_face: weasel.string("style/label_font_face").unwrap_or_default(),
        page_size: weasel
            .number("style/page_size")
            .or_else(|| default.number("menu/page_size"))
            .unwrap_or(7),
        switch_key: default
            .string("ascii_composer/switch_key/Shift_L")
            .unwrap_or_else(|| "shift".to_string()),
        horizontal: weasel.boolean("style/horizontal").unwrap_or(true),
        inline_preedit: weasel.boolean("style/inline_preedit").unwrap_or(true),
        candidate_format: weasel
            .string("style/candidate_format")
            .unwrap_or_else(|| "%c. %@".to_string()),
        corner_radius: weasel.number("style/corner_radius").unwrap_or(8),
        border_height: weasel.number("style/border_height").unwrap_or(4),
        border_width: weasel.number("style/border_width").unwrap_or(4),
        line_spacing: weasel.number("style/line_spacing").unwrap_or(6),
        spacing: weasel.number("style/spacing").unwrap_or(8),
        back_color: current.back_color,
        border_color: current.border_color,
        text_color: current.text_color,
        candidate_text_color: current.candidate_text_color,
        comment_text_color: current.comment_text_color,
        hilited_text_color: current.hilited_text_color,
        hilited_back_color: current.hilited_back_color,
        hilited_candidate_text_color: current.hilited_candidate_text_color,
        hilited_candidate_back_color: current.hilited_candidate_back_color,
        custom_schemes,
    }
}

fn apply_appearance_patch(
    patch: &mut Mapping,
    before: &AppearanceConfig,
    config: &AppearanceConfig,
) {
    // Compare with the same defaults as the reader. A missing option may be
    // inherited from another file and must stay missing until explicitly edited.
    for (path, old, new) in [
        ("style/font_point", before.font_point, config.font_point),
        (
            "style/label_font_point",
            before.label_font_point,
            config.label_font_point,
        ),
        (
            "style/corner_radius",
            before.corner_radius,
            config.corner_radius,
        ),
        (
            "style/border_height",
            before.border_height,
            config.border_height,
        ),
        (
            "style/border_width",
            before.border_width,
            config.border_width,
        ),
        (
            "style/line_spacing",
            before.line_spacing,
            config.line_spacing,
        ),
        ("style/spacing", before.spacing, config.spacing),
    ] {
        if old != new {
            set_patch_path(patch, path, yaml_u32(new));
        }
    }
    for (path, old, new) in [
        ("style/font_face", &before.font_face, &config.font_face),
        (
            "style/label_font_face",
            &before.label_font_face,
            &config.label_font_face,
        ),
    ] {
        if old == new {
            continue;
        }
        if new.trim().is_empty() {
            remove_patch_path(patch, path);
        } else {
            set_patch_path(patch, path, yaml_str(new.trim()));
        }
    }
    if before.horizontal != config.horizontal {
        set_patch_path(patch, "style/horizontal", Value::from(config.horizontal));
    }
    if before.inline_preedit != config.inline_preedit {
        set_patch_path(
            patch,
            "style/inline_preedit",
            Value::from(config.inline_preedit),
        );
    }
    if before.candidate_format != config.candidate_format {
        set_patch_path(
            patch,
            "style/candidate_format",
            yaml_str(&config.candidate_format),
        );
    }
    let existing: std::collections::HashSet<_> =
        collect_color_scheme_names(patch).into_iter().collect();
    let mut current = appearance_as_scheme(config);
    let selection_changed = current != appearance_as_scheme(before);
    if selection_changed {
        set_patch_path(patch, "style/color_scheme", yaml_str(&config.theme_name));
    }
    current.label = config
        .custom_schemes
        .iter()
        .find(|item| item.name == current.name)
        .map(|item| item.label.clone())
        .unwrap_or_else(|| scheme_label(patch, &current.name));
    let mut keep = std::collections::HashSet::new();
    for scheme in std::iter::once(&current).chain(&config.custom_schemes) {
        if keep.insert(scheme.name.as_str()) {
            let create = scheme.name.starts_with("rime_studio_")
                && !existing.contains(&scheme.name)
                && (scheme.name != current.name || selection_changed);
            write_scheme_to_patch(patch, scheme, create);
        }
    }
    for name in existing {
        if name.starts_with("rime_studio_")
            && !SYSTEM_THEME_NAMES.contains(&name.as_str())
            && !keep.contains(name.as_str())
        {
            remove_color_scheme(patch, &name);
        }
    }
}

pub(crate) fn merge_weasel_custom(
    existing: &str,
    config: &AppearanceConfig,
) -> Result<String, RimeError> {
    try_merge_with_snapshot(existing, |patch, original| {
        // Page size and Shift are owned by quick settings, so no default file
        // is needed to compare the appearance fields stored in this file.
        let before = appearance_from_documents(original, &YamlConfig::default());
        apply_appearance_patch(patch, &before, config);
        Ok(())
    })
}

pub(crate) fn write_appearance_config(
    user_dir: &Path,
    config: &AppearanceConfig,
) -> Result<(), RimeError> {
    fs::create_dir_all(user_dir)
        .map_err(|err| RimeError::FileOperationError(format!("创建 Rime 目录失败: {err}")))?;
    let path = resolve_user_relative_path(user_dir, "weasel.custom.yaml", false)?;
    let existing = read_optional_config(&path)?;
    write_text_file(
        &path,
        &merge_weasel_custom(&existing, config)?,
        "写入外观配置文件失败",
    )
}

#[cfg(test)]
mod happy_hues_tests {
    use super::*;

    fn appearance_from_contents(weasel: &str, default: &str) -> AppearanceConfig {
        appearance_from_documents(&YamlConfig::inspect(weasel), &YamlConfig::inspect(default))
    }

    #[test]
    fn grouped_scheme_keys_keep_their_original_layout_and_individual_overrides() {
        let existing = r#"patch:
  style/color_scheme: shared
  preset_color_schemes/shared:
    name: 外部主题
    author: Author
    back_color: 0x3B291E
    custom_key: keep
  preset_color_schemes/shared/text_color: 0xFFFFFF
"#;
        let mut config = appearance_from_contents(existing, "");
        assert_eq!(config.custom_schemes[0].label, "外部主题");
        assert_eq!(config.back_color, "0x3B291E");
        assert_eq!(config.text_color, "0xFFFFFF");
        config.back_color = "0x80664422".into();
        config.text_color = "0x123456".into();
        let updated = merge_weasel_custom(existing, &config).expect("save grouped scheme");
        assert!(!updated.contains("shared/back_color"));
        assert!(updated.contains("author: Author"));
        assert!(updated.contains("custom_key: keep"));
        assert!(updated.contains("shared/text_color:"));
        let reloaded = appearance_from_contents(&updated, "");
        assert_eq!(reloaded.back_color, "0x80664422");
        assert_eq!(reloaded.text_color, "0x123456");
    }

    #[test]
    fn font_only_change_produces_a_one_line_diff_without_writing_layout_defaults() {
        let existing = "\u{feff}# personal settings\r\npatch: # weasel\r\n  style/font_point: 13  # 字号\r\n  style/untouched_setting: test\r\n";
        let mut config = appearance_from_contents(existing, "");
        config.font_point = 17;
        let rendered = merge_weasel_custom(existing, &config).expect("change size");
        assert_eq!(rendered, existing.replace(": 13", ": 17"));
        assert_eq!(
            build_text_diff(existing, &rendered),
            [
                "-   style/font_point: 13  # 字号",
                "+   style/font_point: 17  # 字号"
            ]
        );
        assert_eq!(
            merge_weasel_custom(&rendered, &config).expect("save again"),
            rendered
        );
    }

    #[test]
    fn explicitly_resetting_style_to_defaults_still_updates_existing_overrides() {
        let existing = "patch:\n  style/font_face: Custom\n  style/horizontal: false\n  style/corner_radius: 0\n  style/label_font_point: '18'\n  style/color_scheme: third_party\n";
        let mut config = appearance_from_contents(existing, "");
        config.font_face.clear();
        config.horizontal = true;
        config.corner_radius = 8;
        config.label_font_point = 10;
        let rendered = merge_weasel_custom(existing, &config).expect("reset style");
        assert!(!rendered.contains("font_face"));
        assert!(rendered.contains("style/horizontal: true"));
        assert!(rendered.contains("style/corner_radius: 8"));
        assert!(rendered.contains("style/label_font_point: 10"));
        assert!(!rendered.contains("preset_color_schemes"));
        assert!(!rendered.contains("inline_preedit"));
    }

    #[test]
    fn changing_fonts_does_not_materialize_inherited_colors_or_rewrite_authors() {
        let existing = r#"
patch:
  style/color_scheme: shared_theme
  preset_color_schemes/another/author: Original
  preset_color_schemes/another/name: 另一套
  preset_color_schemes/another/back_color: 0x3B291E
  preset_color_schemes/another/custom_field: keep
"#;
        let mut config = appearance_from_contents(existing, "");
        config.font_face = "Test Font".into();
        // The UI includes the active inherited theme alongside saved copies.
        config.custom_schemes.push(appearance_as_scheme(&config));
        let rendered = merge_weasel_custom(existing, &config).expect("save a font");
        assert!(!rendered.contains("preset_color_schemes/shared_theme/"));
        assert!(!rendered.contains("preset_color_schemes/another/text_color"));
        assert!(rendered.contains("another/author: Original"));
        assert!(rendered.contains("another/custom_field: keep"));
        let loaded = appearance_from_contents(&rendered, "");
        assert_eq!(loaded.font_face, "Test Font");
        assert_eq!(loaded.custom_schemes.len(), 1);
        assert_eq!(loaded.custom_schemes[0].back_color, "0x3B291E");
    }

    #[test]
    fn editing_an_existing_theme_preserves_unmanaged_keys_and_round_trips_alpha() {
        let existing = r#"
patch:
  style/color_scheme: rime_studio_personal
  preset_color_schemes:
    rime_studio_personal:
      author: Original
      name: 原名称
      back_color: '0xFFFFFF'
      extra: keep
"#;
        let mut config = appearance_from_contents(existing, "");
        config.custom_schemes[0].label = "新名称".into();
        config.back_color = "0x80664422".into();
        let rendered = merge_weasel_custom(existing, &config).expect("update existing scheme");
        let loaded = appearance_from_contents(&rendered, "");
        assert_eq!(loaded.theme_name, "rime_studio_personal");
        assert_eq!(loaded.custom_schemes[0].label, "新名称");
        assert_eq!(loaded.back_color, "0x80664422");
        assert!(rendered.contains("author: Original"));
        assert!(rendered.contains("extra: keep"));
        assert!(!rendered.contains("border_color"));
        let again = merge_weasel_custom(&rendered, &loaded).expect("save again");
        assert_eq!(again, rendered);
    }

    /// 内置方案保存再读取不能变成重复的自定义卡片；副本仍需可编辑。
    #[test]
    fn happy_hues_round_trip_preserves_presets_and_custom_copies() {
        let mut contents = String::new();
        for id in 1..=17 {
            let mut config = appearance_from_contents(&contents, "");
            config.theme_name = format!("rime_studio_happy_hues_{id}");
            config.back_color = "0x17430F".to_string();
            let mut copy = appearance_as_scheme(&config);
            copy.name = format!("{}_copy", config.theme_name);
            config.custom_schemes.push(copy);
            contents = merge_weasel_custom(&contents, &config).expect("save preset and copy");
            let loaded = appearance_from_contents(&contents, "");
            assert_eq!(loaded.theme_name, config.theme_name);
            assert_eq!(loaded.back_color, config.back_color);
            assert_eq!(loaded.custom_schemes.len(), id);
            assert!(loaded
                .custom_schemes
                .iter()
                .all(|scheme| scheme.name.ends_with("_copy")));
        }
        // 切换后，之前保存的全部内置方案仍保留在 YAML 中。
        let root = parse_yaml_mapping(&contents).expect("parse saved YAML");
        let patch = root
            .get(yaml_str("patch"))
            .and_then(Value::as_mapping)
            .expect("patch mapping");
        let names = collect_color_scheme_names(patch);
        for id in 1..=17 {
            assert!(names.contains(&format!("rime_studio_happy_hues_{id}")));
        }
    }

    #[test]
    fn unquoted_hex_colors_in_weasel_yaml_preserve_hex_format() {
        let weasel = r#"
patch:
  "style/color_scheme": "rime_studio_night_blue"
  "preset_color_schemes/rime_studio_night_blue/back_color": 0x3B291E
  "preset_color_schemes/rime_studio_night_blue/hilited_candidate_text_color": 0xFFFFFF
  "preset_color_schemes/rime_studio_night_blue/hilited_candidate_back_color": 0xF6823B
"#;
        let loaded = appearance_from_contents(weasel, "");
        assert_eq!(loaded.back_color, "0x3B291E");
        assert_eq!(loaded.hilited_candidate_text_color, "0xFFFFFF");
        assert_eq!(loaded.hilited_candidate_back_color, "0xF6823B");
    }
}
