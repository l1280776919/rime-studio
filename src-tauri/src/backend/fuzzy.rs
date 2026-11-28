use crate::backend::{parse_yaml_mapping, yaml_str};
use crate::{RimeError, RimeIceSettings};
use serde_yaml::{Mapping, Value};

const FUZZY_PAIRS: &[&str] = &[
    "z_zh", "c_ch", "s_sh", "l_n", "f_h", "r_l", "an_ang", "en_eng", "in_ing", "ian_iang",
    "uan_uang", "ui_uei", "un_uen", "iu_iou",
];

const TYPO_KEYS: &[&str] = &[
    "mg_ng", "gn_ng", "ia_swap", "an_swap", "en_swap", "in_swap", "un_swap", "ian_swap",
    "uai_swap", "uan_swap",
];

// Rime accepts slash keys, nested maps, and combinations of both. Keep the
// original location when editing, and never silently choose between duplicates.
const APPEND_PATHS: &[&[&str]] = &[
    &["speller/algebra/+"],
    &["speller", "algebra/+"],
    &["speller/algebra", "+"],
    &["speller", "algebra", "+"],
];

fn at_path<'a>(mapping: &'a Mapping, path: &[&str]) -> Option<&'a Value> {
    let (head, tail) = path.split_first()?;
    let value = mapping.get(yaml_str(head))?;
    if tail.is_empty() {
        Some(value)
    } else {
        at_path(value.as_mapping()?, tail)
    }
}

fn replace_at_path(mapping: &mut Mapping, path: &[&str], value: Value) {
    if let Some((head, tail)) = path.split_first() {
        if tail.is_empty() {
            mapping.insert(yaml_str(head), value);
        } else if let Some(Value::Mapping(child)) = mapping.get_mut(yaml_str(head)) {
            replace_at_path(child, tail, value);
        }
    }
}

fn rule_matches_pair(rule: &str, pair: &str) -> bool {
    rules_for_fuzzy_pairs(&[pair.to_string()]).contains(&rule)
        || match rule {
            "derive/^([zcs])h/$1/" | "derive/^([zcs])([^h])/$1h$2/" => {
                matches!(pair, "z_zh" | "c_ch" | "s_sh")
            }
            "derive/^z/zh/" => pair == "z_zh",
            "derive/^c/ch/" => pair == "c_ch",
            "derive/^s/sh/" => pair == "s_sh",
            _ => false,
        }
}

fn keys_in_rules<'a>(
    known_keys: &[&str],
    rule_matches: fn(&str, &str) -> bool,
    rules: impl Iterator<Item = &'a Value>,
) -> Vec<String> {
    let rules: Vec<_> = rules.filter_map(Value::as_str).collect();
    known_keys
        .iter()
        .filter(|key| rules.iter().any(|rule| rule_matches(rule, key)))
        .map(|key| (*key).to_string())
        .collect()
}

fn keys_in_patch(
    patch: &Mapping,
    known_keys: &[&str],
    rule_matches: fn(&str, &str) -> bool,
) -> Vec<String> {
    keys_in_rules(
        known_keys,
        rule_matches,
        APPEND_PATHS.iter().flat_map(|path| {
            at_path(patch, path)
                .and_then(Value::as_sequence)
                .into_iter()
                .flatten()
        }),
    )
}

fn detect_keys_in_yaml(
    contents: &str,
    known_keys: &[&str],
    rule_matches: fn(&str, &str) -> bool,
) -> Vec<String> {
    parse_yaml_mapping(contents)
        .ok()
        .and_then(|root| {
            root.get(yaml_str("patch"))
                .and_then(Value::as_mapping)
                .map(|patch| keys_in_patch(patch, known_keys, rule_matches))
        })
        .unwrap_or_default()
}

pub(crate) fn detect_fuzzy_pinyin_pairs(contents: &str) -> Vec<String> {
    detect_keys_in_yaml(contents, FUZZY_PAIRS, rule_matches_pair)
}

pub(crate) fn detect_typo_correction_rules(contents: &str) -> Vec<String> {
    detect_keys_in_yaml(contents, TYPO_KEYS, typo_rule_matches_key)
}

struct AlgebraRuleSpec<'a> {
    known_keys: &'a [&'a str],
    rule_matches: fn(&str, &str) -> bool,
    rules_for_keys: fn(&[String]) -> Vec<&'static str>,
    default_rules: fn() -> Vec<&'static str>,
    unknown_key_error: &'a str,
}

fn merge_algebra_rule_set(
    patch: &mut Mapping,
    enabled: bool,
    selected_keys: Option<&[String]>,
    spec: &AlgebraRuleSpec<'_>,
) -> Result<(), RimeError> {
    let rules = if enabled {
        match selected_keys {
            Some(keys) if !keys.is_empty() => {
                if keys
                    .iter()
                    .any(|key| !spec.known_keys.contains(&key.as_str()))
                {
                    return Err(RimeError::YamlParseError(spec.unknown_key_error.into()));
                }
                (spec.rules_for_keys)(keys)
            }
            // Keep compatibility with clients predating individual key selection.
            _ => (spec.default_rules)(),
        }
    } else {
        Vec::new()
    };
    let desired: Vec<_> = rules.into_iter().map(yaml_str).collect();
    let current_keys = keys_in_patch(patch, spec.known_keys, spec.rule_matches);
    let desired_keys = keys_in_rules(spec.known_keys, spec.rule_matches, desired.iter());
    if current_keys == desired_keys {
        // An unrelated settings save must not normalize one-way rules, reorder
        // algebra, or rewrite an advanced/reference-based configuration.
        return Ok(());
    }

    let paths: Vec<_> = APPEND_PATHS
        .iter()
        .filter(|path| at_path(patch, path).is_some())
        .collect();
    if paths.len() > 1 {
        return Err(RimeError::YamlParseError(
            "speller/algebra/+ 存在多处定义，已中止写入以免覆盖自定义拼写规则".into(),
        ));
    }
    let path = paths.first().copied().copied().unwrap_or(APPEND_PATHS[0]);
    let existing = at_path(patch, path);
    let removes_rule = |rule: &str| {
        spec.known_keys.iter().any(|key| {
            (spec.rule_matches)(rule, key) && !desired_keys.iter().any(|selected| selected == key)
        })
    };
    let mut kept = match existing {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Sequence(items)) => items
            .iter()
            .filter(|item| {
                // Retained keys stay in place, including one-way rules.
                // Algebra is order-sensitive even around custom entries.
                !item.as_str().is_some_and(removes_rule)
            })
            .cloned()
            .collect(),
        _ => {
            return Err(RimeError::YamlParseError(
                "无法合并 speller/algebra/+ 的配置格式，已中止写入以免覆盖自定义拼写规则".into(),
            ))
        }
    };
    let retained_keys = keys_in_rules(spec.known_keys, spec.rule_matches, kept.iter());
    // A removed legacy group may supply one direction while a retained
    // individual rule supplies the other. Key presence alone would lose the
    // group's still-selected direction, so regenerate those affected keys too.
    let loses_shared_rule = |key: &str| {
        existing.and_then(Value::as_sequence).is_some_and(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .any(|rule| (spec.rule_matches)(rule, key) && removes_rule(rule))
        })
    };
    let missing_keys: Vec<_> = desired_keys
        .iter()
        .filter(|key| !retained_keys.contains(key) || loses_shared_rule(key))
        .cloned()
        .collect();
    let additions = if current_keys.is_empty() {
        desired
    } else {
        (spec.rules_for_keys)(&missing_keys)
            .into_iter()
            .map(yaml_str)
            .collect()
    };
    for item in additions {
        if !kept.contains(&item) {
            kept.push(item);
        }
    }
    // Retain an empty append at nested locations instead of leaving an empty
    // parent map that could replace inherited speller/algebra configuration.
    replace_at_path(patch, path, Value::Sequence(kept));
    Ok(())
}

pub(crate) fn merge_fuzzy_pinyin_rules(
    patch: &mut Mapping,
    settings: &RimeIceSettings,
) -> Result<(), RimeError> {
    merge_algebra_rule_set(
        patch,
        settings.fuzzy_pinyin,
        settings.fuzzy_pairs.as_deref(),
        &AlgebraRuleSpec {
            known_keys: FUZZY_PAIRS,
            rule_matches: rule_matches_pair,
            rules_for_keys: rules_for_fuzzy_pairs,
            default_rules: fuzzy_pinyin_algebra_rules,
            unknown_key_error: "存在无法识别的模糊音选项，已中止写入以免覆盖自定义拼写规则",
        },
    )
}

pub(crate) fn merge_typo_correction_rules(
    patch: &mut Mapping,
    settings: &RimeIceSettings,
) -> Result<(), RimeError> {
    merge_algebra_rule_set(
        patch,
        settings.typo_correction,
        settings.typo_rules.as_deref(),
        &AlgebraRuleSpec {
            known_keys: TYPO_KEYS,
            rule_matches: typo_rule_matches_key,
            rules_for_keys: rules_for_typo_keys,
            default_rules: default_typo_algebra_rules,
            unknown_key_error: "存在无法识别的拼音纠错选项，已中止写入以免覆盖自定义拼写规则",
        },
    )
}

pub(crate) fn rules_for_fuzzy_pairs(pairs: &[String]) -> Vec<&'static str> {
    let mut rules = Vec::new();
    for pair in pairs {
        match pair.as_str() {
            "z_zh" => {
                rules.push("derive/^z([^h])/zh$1/");
                rules.push("derive/^zh/z/");
            }
            "c_ch" => {
                rules.push("derive/^c([^h])/ch$1/");
                rules.push("derive/^ch/c/");
            }
            "s_sh" => {
                rules.push("derive/^s([^h])/sh$1/");
                rules.push("derive/^sh/s/");
            }
            "l_n" => {
                rules.push("derive/^l/n/");
                rules.push("derive/^n/l/");
            }
            "f_h" => {
                rules.push("derive/^f/h/");
                rules.push("derive/^h/f/");
            }
            "r_l" => {
                rules.push("derive/^r/l/");
                rules.push("derive/^l/r/");
            }
            "an_ang" => {
                rules.push("derive/ang$/an/");
                rules.push("derive/an$/ang/");
            }
            "en_eng" => {
                rules.push("derive/eng$/en/");
                rules.push("derive/en$/eng/");
            }
            "in_ing" => {
                rules.push("derive/in$/ing/");
                rules.push("derive/ing$/in/");
            }
            "ian_iang" => {
                rules.push("derive/ian$/iang/");
                rules.push("derive/iang$/ian/");
            }
            "uan_uang" => {
                rules.push("derive/uan$/uang/");
                rules.push("derive/uang$/uan/");
            }
            "ui_uei" => {
                rules.push("derive/ui$/uei/");
            }
            "un_uen" => {
                rules.push("derive/un$/uen/");
            }
            "iu_iou" => {
                rules.push("derive/iu$/iou/");
            }
            _ => {}
        }
    }
    rules.dedup();
    rules
}

pub(crate) fn fuzzy_pinyin_algebra_rules() -> Vec<&'static str> {
    vec![
        "derive/^([zcs])h/$1/",
        "derive/^([zcs])([^h])/$1h$2/",
        "derive/^l/n/",
        "derive/^n/l/",
        "derive/ang$/an/",
        "derive/an$/ang/",
        "derive/eng$/en/",
        "derive/en$/eng/",
        "derive/in$/ing/",
        "derive/ing$/in/",
        "derive/ian$/iang/",
        "derive/iang$/ian/",
        "derive/uan$/uang/",
        "derive/uang$/uan/",
        "derive/un$/uen/",
        "derive/ui$/uei/",
        "derive/iu$/iou/",
    ]
}

fn typo_rule_matches_key(rule: &str, key: &str) -> bool {
    rules_for_typo_keys(&[key.to_string()]).contains(&rule)
        || (key == "uai_swap" && rule == "derive/([g|h|k|zh|ch|sh])uai$/$1uia/")
}

pub(crate) fn rules_for_typo_keys(keys: &[String]) -> Vec<&'static str> {
    let mut rules = Vec::new();
    for key in keys {
        match key.as_str() {
            "mg_ng" => rules.push("derive/([aeio])ng$/$1mg/"),
            "gn_ng" => rules.push("derive/([aeio])ng$/$1gn/"),
            "ia_swap" => rules.push("derive/([qjx])ia$/$1ai/"),
            "an_swap" => rules.push("derive/([wrtypsdfghklzcbnm])an$/$1na/"),
            "en_swap" => rules.push("derive/([wrpsdfghklzcbnm])en$/$1ne/"),
            "in_swap" => rules.push("derive/([qypjlxbnm])in$/$1ni/"),
            "un_swap" => rules.push("derive/([qrtysdghjklzxc])un$/$1nu/"),
            "ian_swap" => rules.push("derive/([qtpdjlxbnm])ian$/$1ain/"),
            "uai_swap" => rules.push("derive/([ghk]|[zcs]h)uai$/$1uia/"),
            "uan_swap" => rules.push("derive/([qrtysdghjklzxcn])uan$/$1una/"),
            _ => {}
        }
    }
    rules.dedup();
    rules
}

pub(crate) fn default_typo_algebra_rules() -> Vec<&'static str> {
    let defaults: Vec<String> = TYPO_KEYS.iter().map(|k| (*k).to_string()).collect();
    rules_for_typo_keys(&defaults)
}
