use super::candidate_colors::Scheme;
use super::candidate_layout::{self, WeaselStyle};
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
    "rime_studio_midnight_cobalt",
    "rime_studio_slate_mist",
    "rime_studio_nord_frost",
    "rime_studio_forest_night",
    "rime_studio_paper_ink",
    "rime_studio_mac_light",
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

fn write_scheme_to_patch(
    patch: &mut Mapping,
    source: &YamlConfig,
    scheme: &ColorScheme,
    create: bool,
) {
    // A system or third-party scheme can inherit most of its colors. Reading it
    // fills in preview defaults that must not become overrides on a font change.
    let prefix = format!("preset_color_schemes/{}", scheme.name);
    let existing = Scheme::new(patch, source, &scheme.name);
    let previous = existing.read(&scheme.name);
    let format = existing.format();
    if create {
        set_patch_path(patch, &format!("{prefix}/author"), yaml_str("Rime Studio"));
    }
    let mut write = |key: &str, old: &str, new: &str| {
        if create || old != new {
            let path = format!("{prefix}/{key}");
            let encoded;
            let new = if key == "name" {
                new
            } else {
                encoded = format.convert(new);
                encoded.as_str()
            };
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
    write("label_color", &previous.label_color, &scheme.label_color);
    write(
        "hilited_label_color",
        &previous.hilited_label_color,
        &scheme.hilited_label_color,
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
        label_color: config.label_color.clone(),
        hilited_label_color: config.hilited_label_color.clone(),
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
    let source = candidate_layout::read_source(user_dir);
    Ok(appearance_from_documents(&weasel, &default, &source))
}

pub(super) fn appearance_from_documents(
    weasel: &YamlConfig,
    default: &YamlConfig,
    source: &YamlConfig,
) -> AppearanceConfig {
    let style = WeaselStyle {
        custom: weasel,
        base: source,
    };
    let empty = Mapping::new();
    let patch = weasel.patch().unwrap_or(&empty);
    let theme_name = weasel
        .string("style/color_scheme")
        .or_else(|| weasel.string("name"))
        .unwrap_or_else(|| current_theme_name(source));
    let current = Scheme::new(patch, source, &theme_name).read(&theme_name);
    let mut custom_schemes: Vec<_> = collect_color_scheme_names(patch)
        .into_iter()
        .filter(|name| !SYSTEM_THEME_NAMES.contains(&name.as_str()))
        .map(|name| Scheme::new(patch, source, &name).read(&name))
        .collect();
    // Include only the selected base scheme, never the whole inherited library.
    if !SYSTEM_THEME_NAMES.contains(&theme_name.as_str())
        && source
            .get(&format!("preset_color_schemes/{theme_name}"))
            .is_some()
        && !custom_schemes.iter().any(|s| s.name == theme_name)
    {
        custom_schemes.push(current.clone());
    }

    let font_point = style.font_size("style/font_point", 11);
    // Without a base document keep the editor's standalone defaults stable.
    // A real Weasel profile inherits both secondary sizes from font_point.
    let secondary = if source.get("style").is_some() {
        font_point
    } else {
        10
    };
    AppearanceConfig {
        theme_name,
        font_point,
        label_font_point: style.font_size("style/label_font_point", secondary),
        comment_font_point: style.font_size("style/comment_font_point", secondary),
        font_face: style.text("style/font_face").unwrap_or_default(),
        label_font_face: style.text("style/label_font_face").unwrap_or_default(),
        page_size: candidate_page_size(default, weasel),
        switch_key: default
            .string("ascii_composer/switch_key/Shift_L")
            .unwrap_or_else(|| "shift".to_string()),
        horizontal: style.toggle("style/horizontal"),
        inline_preedit: style.toggle("style/inline_preedit"),
        candidate_format: style.candidate_format(),
        corner_radius: style.size(&["corner_radius", "round_corner"], 8),
        round_corner: style.size(&["hilited_corner_radius", "round_corner"], 4),
        border_width: style.size(&["border", "border_width"], 1),
        margin_x: style.margin("margin_x", 6),
        margin_y: style.margin("margin_y", 4),
        spacing: style.size(&["spacing"], 6),
        candidate_spacing: style.size(&["candidate_spacing"], 10),
        hilite_spacing: style.size(&["hilite_spacing"], 3),
        hilite_padding_x: style.size(&["hilite_padding_x", "hilite_padding"], 4),
        hilite_padding_y: style.size(&["hilite_padding_y", "hilite_padding"], 2),
        layout_customized: style.customized(),
        back_color: current.back_color,
        border_color: current.border_color,
        text_color: current.text_color,
        candidate_text_color: current.candidate_text_color,
        label_color: current.label_color,
        hilited_label_color: current.hilited_label_color,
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
    source: &YamlConfig,
    before: &AppearanceConfig,
    config: &AppearanceConfig,
) {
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
        .unwrap_or_else(|| Scheme::new(patch, source, &current.name).label(&current.name));
    let mut keep = std::collections::HashSet::new();
    for scheme in std::iter::once(&current).chain(&config.custom_schemes) {
        if keep.insert(scheme.name.as_str()) {
            let create = scheme.name.starts_with("rime_studio_")
                && !existing.contains(&scheme.name)
                && (scheme.name != current.name || selection_changed);
            write_scheme_to_patch(patch, source, scheme, create);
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

#[cfg(test)]
pub(crate) fn merge_weasel_custom(
    existing: &str,
    config: &AppearanceConfig,
) -> Result<String, RimeError> {
    merge_weasel_with_source(existing, config, &YamlConfig::default())
}

pub(super) fn merge_weasel_with_source(
    existing: &str,
    config: &AppearanceConfig,
    source: &YamlConfig,
) -> Result<String, RimeError> {
    try_merge_with_snapshot(existing, |patch, original| {
        // Page size and Shift are owned by quick settings, so no default file
        // is needed to compare the appearance fields stored in this file.
        let before = appearance_from_documents(original, &YamlConfig::default(), source);
        let style = WeaselStyle {
            custom: original,
            base: source,
        };
        candidate_layout::apply(patch, &style, &before, config)?;
        apply_appearance_patch(patch, source, &before, config);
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
        &merge_weasel_with_source(&existing, config, &candidate_layout::read_source(user_dir))?,
        "写入外观配置文件失败",
    )
}

#[cfg(test)]
mod happy_hues_tests {
    use super::*;

    fn appearance_from_contents(weasel: &str, default: &str) -> AppearanceConfig {
        appearance_from_documents(
            &YamlConfig::inspect(weasel),
            &YamlConfig::inspect(default),
            &YamlConfig::default(),
        )
    }

    #[test]
    fn slimmer_layout_overrides_inherited_sizes_without_touching_the_palette_or_legacy_keys() {
        let source = YamlConfig::inspect(
            r#"
style:
  font_point: 15
  font_face: "Segoe UI, Microsoft YaHei"
  label_font_point: 14
  comment_font_point: 13
  label_format: "%s"
  layout:
    margin_x: 8
    margin_y: 8
    border_width: 2
    candidate_spacing: 22
    hilite_spacing: 6
    hilite_padding: 8
    spacing: 13
    round_corner: 8
    corner_radius: 8
"#,
        );
        let existing = "patch:\n  style/font_point: 11\n  style/corner_radius: 0\n  style/spacing: 2\n  style/color_scheme: nightly\n  preset_color_schemes/nightly/back_color: 0x3B291E\n";
        let read = |text: &str| {
            appearance_from_documents(&YamlConfig::inspect(text), &YamlConfig::default(), &source)
        };
        let mut config = read(existing);
        assert!(!config.layout_customized);
        assert_eq!(
            (
                config.font_point,
                config.label_font_point,
                config.comment_font_point
            ),
            (11, 14, 13)
        );
        assert_eq!(
            (
                config.spacing,
                config.candidate_spacing,
                config.corner_radius
            ),
            (13, 22, 8)
        );
        assert_eq!((config.hilite_padding_x, config.hilite_padding_y), (8, 8));
        assert_eq!(config.candidate_format, "%c%@");
        assert_eq!(
            merge_weasel_with_source(existing, &config, &source)
                .expect("merge appearance with inherited settings"),
            existing
        );
        config.label_font_point = 9;
        config.comment_font_point = 9;
        config.margin_x = 6;
        config.margin_y = 4;
        config.border_width = 1;
        config.candidate_spacing = 10;
        config.hilite_spacing = 3;
        config.hilite_padding_x = 4;
        config.hilite_padding_y = 2;
        config.spacing = 6;
        config.round_corner = 4;
        config.corner_radius = 7;
        let text = merge_weasel_with_source(existing, &config, &source)
            .expect("merge appearance with inherited settings");
        for line in existing.lines() {
            assert!(text.contains(line), "missing {line}");
        }
        assert!(text.contains("style/layout/candidate_spacing: 10"));
        assert!(text.contains("style/layout/corner_radius: 7"));
        assert!(!text.contains("font_face:"));
        assert!(!text.contains("style/line_spacing"));
        let saved = read(&text);
        assert!(saved.layout_customized);
        config.layout_customized = true;
        assert_eq!(saved, config);
        assert_eq!(
            merge_weasel_with_source(&text, &config, &source)
                .expect("merge appearance with inherited settings"),
            text
        );
    }

    #[test]
    fn native_aliases_nested_layouts_and_hidden_labels_survive_changes() {
        let source = YamlConfig::inspect(
            "style:\n  layout: {border: 1, hilited_corner_radius: 6, hilite_padding_x: 7}\n",
        );
        let existing = "patch:\n  style:\n    label_font_point: 0\n    layout:\n      margin_y: -5\n      min_width: 52\n  style/layout:\n    border_width: 6\n    hilite_padding: 8\n    spacing: 9\n";
        let read = |text: &str| {
            appearance_from_documents(&YamlConfig::inspect(text), &YamlConfig::default(), &source)
        };
        let mut config = read(existing);
        assert!(config.layout_customized);
        assert_eq!((config.hilite_padding_x, config.hilite_padding_y), (7, 8));
        assert_eq!(
            (
                config.border_width,
                config.round_corner,
                config.label_font_point
            ),
            (1, 6, 0)
        );
        assert_eq!(config.margin_y, -5);
        config.margin_y = 4;
        config.spacing = 6;
        config.round_corner = 3;
        config.border_width = 2;
        let text = merge_weasel_with_source(existing, &config, &source)
            .expect("merge appearance with inherited settings");
        assert!(text.contains("min_width: 52"));
        assert!(text.contains("border_width: 6"));
        assert!(text.contains("hilited_corner_radius: 3"));
        assert!(!text.contains("layout/margin_y"));
        assert!(!text.contains("layout/spacing"));
        assert_eq!(read(&text), config);
    }

    #[test]
    fn layout_writes_fail_closed_on_conflicting_or_non_mapping_parents() {
        for existing in [
            "patch:\n  style/layout: false\n",
            "patch:\n  style/layout/candidate_spacing: 7\n  style/layout: {candidate_spacing: 8}\n",
        ] {
            let mut config = appearance_from_contents(existing, "");
            config.font_point = 15;
            assert!(merge_weasel_custom(existing, &config).is_ok());
            config.candidate_spacing = 12;
            assert!(merge_weasel_custom(existing, &config).is_err());
        }
    }

    #[test]
    fn inheriting_a_palette_does_not_write_it_when_resizing() {
        let source = YamlConfig::inspect(
            r#"
style:
  font_point: 14
  color_scheme: sample
preset_color_schemes:
  sample:
    name: My Palette
    color_format: rgba
    text_color: 0x102030
    back_color: '0xFFFEFDDC'
    label_color: 0x56789A
    comment_text_color: 0xEEEEEE
    hilited_candidate_text_color: 0x778899
"#,
        );
        let existing = "patch:\n  style/font_point: 12\n  preset_color_schemes/sample/hilited_label_color: '0x40302080'\n";
        let read = |text: &str| {
            appearance_from_documents(&YamlConfig::inspect(text), &YamlConfig::default(), &source)
        };
        let mut config = read(existing);
        assert_eq!(config.theme_name, "sample");
        assert_eq!(config.custom_schemes[0].label, "My Palette");
        assert_eq!(config.label_color, "0x9A7856");
        assert_eq!(config.hilited_label_color, "0x80203040");
        assert_eq!(config.comment_text_color, "0xEEEEEE");
        assert_eq!(config.back_color, "0xDCFDFEFF");
        assert_eq!(config.candidate_text_color, "0x302010");
        config.font_point = 11;
        let text = merge_weasel_with_source(existing, &config, &source).expect("font only");
        assert_eq!(text, existing.replace("point: 12", "point: 11"));
        let mut config = read(&text);
        config.hilited_label_color = "0x71332211".into();
        let text =
            merge_weasel_with_source(&text, &config, &source).expect("change selected label");
        assert!(text.contains("0x11223371"));
        assert_eq!(read(&text).hilited_label_color, "0x71332211");
        assert!(!text.contains("/back_color"));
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
        let existing = "patch:\n  style/font_face: Custom\n  style/horizontal: false\n  style/layout/corner_radius: 0\n  style/label_font_point: '18'\n  style/color_scheme: third_party\n";
        let mut config = appearance_from_contents(existing, "");
        config.font_face.clear();
        config.horizontal = true;
        config.corner_radius = 8;
        config.label_font_point = 10;
        let rendered = merge_weasel_custom(existing, &config).expect("reset style");
        assert!(!rendered.contains("font_face"));
        assert!(rendered.contains("style/horizontal: true"));
        assert!(rendered.contains("style/layout/corner_radius: 8"));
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
