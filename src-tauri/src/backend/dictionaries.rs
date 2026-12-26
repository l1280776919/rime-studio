use crate::backend::*;
use crate::*;
use serde_yaml::Value;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read};
use std::sync::{OnceLock, RwLock};
use std::time::SystemTime;
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Default)]
struct DictionarySummary {
    entry_count: usize,
    display_name: Option<String>,
    source: Option<String>,
}

type DictCacheMap = HashMap<PathBuf, (u64, SystemTime, DictionarySummary)>;
static DICT_ENTRY_CACHE: OnceLock<RwLock<DictCacheMap>> = OnceLock::new();

fn dictionary_summary(
    path: &Path,
    size_bytes: u64,
    modified: Option<SystemTime>,
) -> DictionarySummary {
    // Use the file system's full timestamp, not the second-resolution UI value.
    let cache = DICT_ENTRY_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let (Some(time), Ok(entries)) = (modified, cache.read()) {
        if let Some((size, stamp, summary)) = entries.get(path) {
            if *size == size_bytes && *stamp == time {
                return summary.clone();
            }
        }
    }

    let Ok(file) = fs::File::open(path) else {
        return DictionarySummary::default();
    };
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut header = Vec::new();
    let mut entry_count = 0usize;
    let mut past_header = false;
    let complete = loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break true,
            Err(_) => break false,
            Ok(_) => {}
        }
        let trimmed = line.trim();
        if !past_header {
            // Keep only the bounded header needed for the name and source.
            let count = line.len().min(65_536 - header.len());
            header.extend_from_slice(&line.as_bytes()[..count]);
            past_header = trimmed == "...";
            continue;
        }
        if !trimmed.starts_with('#') && trimmed.contains('\t') {
            entry_count += 1;
        }
    };
    let (display_name, source) = parse_dictionary_metadata(header.as_slice());
    let summary = DictionarySummary {
        entry_count,
        display_name,
        source,
    };
    if complete {
        if let (Some(time), Ok(mut entries)) = (modified, cache.write()) {
            entries.insert(path.to_path_buf(), (size_bytes, time, summary.clone()));
        }
    }
    summary
}

pub(crate) fn list_dictionaries_sync() -> Result<Vec<DictInfo>, RimeError> {
    list_dictionaries_in(&rime_user_dir()?)
}

fn list_dictionaries_in(user_dir: &Path) -> Result<Vec<DictInfo>, RimeError> {
    if !user_dir.exists() {
        return Ok(Vec::new());
    }

    let mut dicts = Vec::new();
    let mut pending_dirs = vec![user_dir.to_path_buf()];

    while let Some(dir) = pending_dirs.pop() {
        if should_skip_dict_directory(&dir, user_dir) {
            continue;
        }

        let entries = fs::read_dir(&dir)
            .map_err(|err| RimeError::FileOperationError(format!("读取 Rime 目录失败: {err}")))?;

        for entry in entries {
            let entry = entry
                .map_err(|err| RimeError::FileOperationError(format!("检查文件失败: {err}")))?;
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                pending_dirs.push(path);
                continue;
            }

            if !kind.is_file() {
                continue;
            }

            let Some(name) = path.file_name().and_then(OsStr::to_str) else {
                continue;
            };

            if !name.ends_with(".dict.yaml") {
                continue;
            }

            let metadata = entry.metadata().ok();
            let size_bytes = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = metadata.and_then(|m| m.modified().ok());
            let summary = dictionary_summary(&path, size_bytes, modified);

            let relative_name = path
                .strip_prefix(user_dir)
                .ok()
                .map(|relative| relative.display().to_string().replace('\\', "/"))
                .unwrap_or_else(|| name.to_string());

            dicts.push(DictInfo {
                display_name: summary.display_name,
                source: summary.source,
                name: relative_name,
                path: path.display().to_string(),
                entry_count: summary.entry_count,
                size_bytes,
                modified: modified
                    .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs()),
            });
        }
    }

    dicts.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(dicts)
}

pub(crate) fn should_skip_dict_directory(dir: &Path, user_dir: &Path) -> bool {
    if dir == user_dir {
        return false;
    }
    let Some(name) = dir.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    name.eq_ignore_ascii_case("build")
        || name.eq_ignore_ascii_case("sync")
        || name.eq_ignore_ascii_case("trash")
        || name.eq_ignore_ascii_case("opencc")
        || name.starts_with("backup-")
        || name.ends_with(".userdb")
        || name == ".git"
}

pub(crate) const MAX_DICT_HEALTH_BYTES: u64 = 20 * 1024 * 1024;

pub(crate) fn analyze_dict_health(path: &Path) -> Option<DictHealth> {
    let metadata = fs::metadata(path).ok()?;
    let truncated = metadata.len() > MAX_DICT_HEALTH_BYTES;
    let file = fs::File::open(path).ok()?;
    let mut reader = BufReader::new(file).take(MAX_DICT_HEALTH_BYTES + 1);
    let mut entries = 0usize;
    let mut duplicate_exact_lines = 0usize;
    let mut long_low_weight_entries = 0usize;
    let mut seen = HashSet::new();
    let mut past_header = false;
    let mut line = String::new();

    loop {
        line.clear();
        // A record that crosses the byte limit must not be counted as a full row.
        let Ok(bytes) = reader.read_line(&mut line) else {
            break;
        };
        if bytes == 0 || reader.limit() == 0 {
            break;
        }

        let trimmed = line.trim();
        if trimmed == "..." {
            past_header = true;
            continue;
        }
        if !past_header && trimmed.starts_with("---") {
            continue;
        }
        if !is_dictionary_entry_line(trimmed) {
            continue;
        }

        entries += 1;
        if !seen.insert(trimmed.to_string()) {
            duplicate_exact_lines += 1;
        }

        if let Some((word, fields)) = trimmed.split_once('\t') {
            if fields.ends_with("\t1") && word.chars().nth(12).is_some() {
                long_low_weight_entries += 1;
            }
        }
    }

    Some(DictHealth {
        entries,
        duplicate_exact_lines,
        long_low_weight_entries,
        truncated,
    })
}

pub(crate) fn validate_dictionary_path(
    user_dir: &Path,
    dict_name: &str,
) -> Result<PathBuf, RimeError> {
    if !dict_name.ends_with(".dict.yaml") {
        return Err(RimeError::InvalidDictionaryPath(
            "只能操作 .dict.yaml 词库文件".to_string(),
        ));
    }

    let relative = dict_name.replace('\\', "/");
    let path = resolve_user_relative_path(user_dir, &relative, true)?;
    if !path.is_file() {
        return Err(RimeError::DictionaryNotFound("词库文件不存在".to_string()));
    }
    Ok(path)
}

pub(crate) fn dictionary_reference_from_name(name: &str) -> String {
    name.trim_end_matches(".dict.yaml").replace('\\', "/")
}

pub(crate) fn dictionary_file_name_from_reference(reference: &str) -> String {
    format!("{}.dict.yaml", reference.trim_end_matches(".dict.yaml"))
}

pub(crate) fn split_dictionary_header(contents: &str) -> (&str, &str) {
    let mut offset = 0;
    for line in contents.split_inclusive('\n') {
        if line.trim() == "..." {
            return (&contents[..offset], &contents[offset + line.len()..]);
        }
        offset += line.len();
    }
    (contents, "")
}

pub(crate) fn parse_import_tables(contents: &str) -> Vec<String> {
    let (header, _) = split_dictionary_header(contents);
    yaml_lookup(header, "import_tables")
        .and_then(|value| value.as_sequence().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(yaml_value_to_string)
        .map(|reference| {
            reference
                .trim()
                .trim_end_matches(".dict.yaml")
                .replace('\\', "/")
        })
        .filter(|reference| !reference.is_empty())
        .collect()
}

pub(crate) fn merge_dictionary_imports(
    existing: &str,
    dictionary_id: &str,
    imports: &[String],
) -> Result<String, RimeError> {
    let (header, body) = split_dictionary_header(existing);
    let mut root = parse_yaml_mapping(header)?;
    if root.is_empty() {
        root.insert(yaml_str("name"), yaml_str(dictionary_id));
        root.insert(yaml_str("version"), yaml_str(&timestamp()));
        root.insert(yaml_str("sort"), yaml_str("by_weight"));
    }
    root.insert(
        yaml_str("import_tables"),
        Value::Sequence(imports.iter().map(|entry| yaml_str(entry)).collect()),
    );
    let header = serde_yaml::to_string(&root)?;
    Ok(format!(
        "---\n{}...\n{body}",
        header.trim_start_matches("---\n")
    ))
}

pub(crate) fn resolve_schema_path(user_dir: &Path, schema_id: &str) -> Option<PathBuf> {
    let schema_id = sanitize_schema_id(schema_id).ok()?;
    let user_schema =
        resolve_user_relative_path(user_dir, &format!("{schema_id}.schema.yaml"), true).ok();
    if let Some(path) = user_schema {
        return Some(path);
    }
    locate_deployer()
        .and_then(|d| d.parent().map(|p| p.join("data")))
        .into_iter()
        .chain(std::iter::once(PathBuf::from(
            r"C:\Program Files\Rime\weasel-0.17.4\data",
        )))
        .chain(std::iter::once(PathBuf::from(
            r"C:\Program Files (x86)\Rime\weasel-0.17.4\data",
        )))
        .map(|dir| dir.join(format!("{schema_id}.schema.yaml")))
        .find(|path| path.exists())
}

pub(crate) fn current_schema_dictionary(
    user_dir: &Path,
) -> (Option<String>, Option<String>, Option<String>) {
    let schema_id = parse_schema(&read_to_string(&user_dir.join("default.custom.yaml")));
    let Some(schema_id_value) = schema_id.as_deref() else {
        return (schema_id, None, None);
    };

    let schema_path = resolve_schema_path(user_dir, schema_id_value);
    let schema_contents = schema_path
        .as_deref()
        .map(read_to_string)
        .unwrap_or_default();
    let schema_name = parse_quoted_value(&schema_contents, "schema/name")
        .or_else(|| parse_string_after_key(&schema_contents, "name:"));
    let schema_custom =
        resolve_user_relative_path(user_dir, &format!("{schema_id_value}.custom.yaml"), true)
            .ok()
            .map(|path| read_to_string(&path))
            .unwrap_or_default();
    let dictionary = parse_string_after_key(&schema_custom, "translator/dictionary")
        .or_else(|| parse_string_after_key(&schema_contents, "translator/dictionary"))
        .or_else(|| parse_string_after_key(&schema_contents, "dictionary:"))
        .or_else(|| Some(schema_id_value.to_string()));

    (schema_id, schema_name, dictionary)
}

// list_dictionaries_in has already normalized directory separators.
fn dict_info_to_reference(info: &DictInfo) -> &str {
    info.name.trim_end_matches(".dict.yaml")
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct DictionaryOverview {
    pub(crate) dictionaries: Vec<DictInfo>,
    pub(crate) config: DictionaryConfig,
}

pub(crate) fn get_dictionary_overview_sync() -> Result<DictionaryOverview, RimeError> {
    dictionary_overview_in(&rime_user_dir()?)
}

fn dictionary_overview_in(user_dir: &Path) -> Result<DictionaryOverview, RimeError> {
    let dictionaries = list_dictionaries_in(user_dir)?;
    let config = dictionary_config_for(user_dir, &dictionaries)?;
    Ok(DictionaryOverview {
        dictionaries,
        config,
    })
}

pub(crate) fn read_dictionary_config_sync() -> Result<DictionaryConfig, RimeError> {
    Ok(get_dictionary_overview_sync()?.config)
}

fn dictionary_config_for(
    user_dir: &Path,
    dictionaries: &[DictInfo],
) -> Result<DictionaryConfig, RimeError> {
    let (schema_id, schema_name, main_dictionary) = current_schema_dictionary(user_dir);
    let Some(main_dictionary_value) = main_dictionary.as_deref() else {
        return Ok(DictionaryConfig {
            imports: Vec::new(),
            schema_id,
            schema_name,
            main_dictionary: None,
            main_dictionary_path: None,
            enabled: Vec::new(),
            available: dictionaries.to_vec(),
            missing: Vec::new(),
        });
    };

    let main_path = resolve_user_relative_path(
        user_dir,
        &dictionary_file_name_from_reference(main_dictionary_value),
        false,
    )?;
    let imports = read_dictionary_import_header(&main_path).unwrap_or_default();
    let dict_by_ref = dictionaries
        .iter()
        .map(|dict| (dict_info_to_reference(dict), dict))
        .collect::<HashMap<_, _>>();

    let mut enabled = Vec::new();
    let mut missing = Vec::new();
    for reference in imports.iter().cloned() {
        if let Some(dict) = dict_by_ref.get(reference.as_str()) {
            enabled.push(DictionaryReference {
                reference,
                path: Some(dict.path.clone()),
                exists: true,
                entry_count: Some(dict.entry_count),
                size_bytes: Some(dict.size_bytes),
            });
        } else {
            missing.push(DictionaryReference {
                reference,
                path: None,
                exists: false,
                entry_count: None,
                size_bytes: None,
            });
        }
    }

    let imported = imports.iter().map(String::as_str).collect::<HashSet<_>>();
    let available = dictionaries
        .iter()
        .filter(|dict| {
            let reference = dict_info_to_reference(dict);
            reference != main_dictionary_value && !imported.contains(reference)
        })
        .cloned()
        .collect();

    Ok(DictionaryConfig {
        imports,
        schema_id,
        schema_name,
        main_dictionary,
        main_dictionary_path: if main_path.exists() {
            Some(main_path.display().to_string())
        } else {
            None
        },
        enabled,
        available,
        missing,
    })
}

// import_tables lives in the YAML header. A main dictionary may also have a
// large vocabulary body, which the directory scan has already counted.
fn read_dictionary_import_header(path: &Path) -> std::io::Result<Vec<String>> {
    let mut reader = BufReader::new(fs::File::open(path)?);
    let mut header = String::new();
    loop {
        let start = header.len();
        if reader.read_line(&mut header)? == 0 || header[start..].trim() == "..." {
            header.truncate(start);
            break;
        }
    }
    Ok(parse_import_tables(&header))
}

pub(crate) fn save_dictionary_imports_sync(
    imports: Vec<String>,
) -> Result<DictionaryConfig, RimeError> {
    let _config_guard = lock_config_write()?;
    save_dictionary_imports_sync_unlocked(imports)
}

fn save_dictionary_imports_sync_unlocked(
    imports: Vec<String>,
) -> Result<DictionaryConfig, RimeError> {
    let user_dir = rime_user_dir()?;
    fs::create_dir_all(&user_dir)
        .map_err(|err| RimeError::FileOperationError(format!("创建 Rime 目录失败: {err}")))?;
    let (_, _, main_dictionary) = current_schema_dictionary(&user_dir);
    let main_dictionary = main_dictionary
        .ok_or_else(|| RimeError::ConfigNotFound("当前方案未找到主词库".to_string()))?;
    let path = resolve_user_relative_path(
        &user_dir,
        &dictionary_file_name_from_reference(&main_dictionary),
        false,
    )?;
    let mut seen = std::collections::HashSet::new();
    let mut cleaned = Vec::new();
    for reference in imports {
        let reference = reference
            .trim()
            .trim_end_matches(".dict.yaml")
            .replace('\\', "/");
        if !valid_user_relative_path(&reference) || reference == main_dictionary {
            return Err(RimeError::InvalidDictionaryPath(
                "词库引用无效或引用了主词库自身".to_string(),
            ));
        }
        if seen.insert(reference.clone()) {
            cleaned.push(reference);
        }
    }
    let existing = read_optional_config(&path)?;
    let rendered = merge_dictionary_imports(&existing, &main_dictionary, &cleaned)?;
    backup_user_config(&user_dir, BackupKind::BeforeSave)?;
    write_text_file(&path, &rendered, "写入主词库配置失败")?;
    read_dictionary_config_sync()
}

fn read_current_dictionary_imports(config: &DictionaryConfig) -> Result<Vec<String>, RimeError> {
    let reference = config
        .main_dictionary
        .as_deref()
        .ok_or_else(|| RimeError::ConfigNotFound("当前方案未找到主词库".to_string()))?;
    let path = resolve_user_relative_path(
        &rime_user_dir()?,
        &dictionary_file_name_from_reference(reference),
        false,
    )?;
    Ok(parse_import_tables(&read_optional_config(&path)?))
}

pub(crate) fn add_dictionary_to_current_schema_sync(
    reference: String,
) -> Result<DictionaryConfig, RimeError> {
    let _config_guard = lock_config_write()?;
    let config = read_dictionary_config_sync()?;
    let reference = reference
        .trim()
        .trim_end_matches(".dict.yaml")
        .replace('\\', "/");
    if reference.is_empty() {
        return Err(RimeError::InvalidDictionaryPath(
            "词库引用不能为空".to_string(),
        ));
    }

    let mut imports = read_current_dictionary_imports(&config)?;
    if !imports.iter().any(|item| item == &reference) {
        imports.push(reference);
    }
    save_dictionary_imports_sync_unlocked(imports)
}

pub(crate) fn remove_dictionary_from_current_schema_sync(
    reference: String,
) -> Result<DictionaryConfig, RimeError> {
    let _config_guard = lock_config_write()?;
    let config = read_dictionary_config_sync()?;
    let reference = reference
        .trim()
        .trim_end_matches(".dict.yaml")
        .replace('\\', "/");
    let imports = read_current_dictionary_imports(&config)?
        .into_iter()
        .filter(|item| item != &reference)
        .collect::<Vec<_>>();
    save_dictionary_imports_sync_unlocked(imports)
}

pub(crate) fn get_dict_health_sync(dict_name: String) -> Result<DictHealth, RimeError> {
    let user_dir = rime_user_dir()?;
    let path = validate_dictionary_path(&user_dir, &dict_name)?;

    analyze_dict_health(&path)
        .ok_or_else(|| RimeError::DictionaryNotFound("词库分析失败".to_string()))
}

pub(crate) fn remove_duplicate_dictionary_lines(contents: &str) -> (String, usize) {
    let mut seen = std::collections::HashSet::new();
    let mut removed = 0usize;
    let mut lines = Vec::new();

    for line in contents.lines() {
        let trimmed = line.trim();
        if is_dictionary_entry_line(trimmed) && !seen.insert(trimmed.to_string()) {
            removed += 1;
            continue;
        }
        lines.push(line);
    }

    let mut cleaned = lines.join("\n");
    if contents.ends_with('\n') {
        cleaned.push('\n');
    }
    (cleaned, removed)
}

pub(crate) fn clean_dictionary_duplicates_sync(
    dict_name: String,
) -> Result<DictionaryCleanResult, RimeError> {
    let _config_guard = lock_config_write()?;
    let user_dir = rime_user_dir()?;
    let path = validate_dictionary_path(&user_dir, &dict_name)?;
    let contents = fs::read_to_string(&path)
        .map_err(|err| RimeError::FileOperationError(format!("读取词库失败: {err}")))?;
    let (cleaned, removed_duplicate_lines) = remove_duplicate_dictionary_lines(&contents);

    let backup_dir = if removed_duplicate_lines > 0 {
        let backup_dir = backup_user_config(&user_dir, BackupKind::BeforeSave)?;
        write_text_file(&path, &cleaned, "写入去重后的词库失败")?;
        Some(backup_dir.display().to_string())
    } else {
        None
    };

    let entries_after = analyze_dict_health(&path)
        .map(|health| health.entries)
        .unwrap_or_default();

    Ok(DictionaryCleanResult {
        name: dict_name,
        path: path.display().to_string(),
        removed_duplicate_lines,
        entries_after,
        backup_dir,
    })
}

pub(crate) fn sanitize_dict_id(source_name: &str) -> String {
    let stem = Path::new(source_name)
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("imported");
    let mut id = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            id.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() || ch == '.' {
            id.push('_');
        }
    }
    let id = id.trim_matches('_').replace('-', "_");
    if id.is_empty() {
        "imported".to_string()
    } else {
        id
    }
}

pub(crate) fn sanitize_dict_file_name(source_name: &str) -> String {
    let id = sanitize_dict_id(source_name);
    if id.ends_with(".dict") {
        format!("{id}.yaml")
    } else if id.ends_with("_dict") {
        format!("{}.yaml", id.replace("_dict", ".dict"))
    } else {
        format!("{id}.dict.yaml")
    }
}

fn parse_dictionary_metadata(reader: impl BufRead) -> (Option<String>, Option<String>) {
    let mut name = None;
    for line in reader.lines().take(200).map_while(Result::ok) {
        if let Some(value) = line.strip_prefix("# rime-studio-source: ") {
            if let Ok(meta) = serde_json::from_str::<serde_json::Value>(value) {
                return (
                    meta.get("name").and_then(|v| v.as_str()).map(str::to_owned),
                    meta.get("source")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned),
                );
            }
        }
        if line.trim() == "..." {
            break;
        }
        if let Some(value) = line.strip_prefix("name:") {
            name = serde_yaml::from_str::<String>(value.trim()).ok();
        }
    }
    (name, None)
}

#[cfg(test)]
mod metadata_tests {
    use super::*;

    fn fixture(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rime-dicts-{label}-{}", std::process::id()));
        fs::create_dir(&dir).expect("create fixture");
        dir
    }

    #[test]
    fn overview_keeps_all_files_and_matches_imports_in_schema_order() {
        let user = fixture("overview");
        for folder in ["dicts", "build", "sync"] {
            fs::create_dir(user.join(folder)).expect("create subdirectory");
            fs::write(
                user.join(folder).join("extra.dict.yaml"),
                "---\nname: extra\n...\n词条\tci tiao\t3\n# comment\n",
            )
            .expect("write dictionary");
        }
        fs::write(user.join("unused.dict.yaml"), "name: spare\n...\n").expect("available");
        let no_schema = dictionary_overview_in(&user).expect("no active schema");
        assert_eq!(no_schema.dictionaries.len(), 2);
        assert_eq!(no_schema.config.available.len(), 2);
        assert!(no_schema.config.main_dictionary.is_none());

        fs::write(
            user.join("default.custom.yaml"),
            "patch:\n  schema_list: [{schema: demo}]\n",
        )
        .expect("default");
        fs::write(
            user.join("demo.schema.yaml"),
            "schema: {name: 示例}\ntranslator: {dictionary: base}\n",
        )
        .expect("schema");
        fs::write(
            user.join("demo.custom.yaml"),
            "patch: {translator/dictionary: main}\n",
        )
        .expect("override");
        fs::write(user.join("main.dict.yaml"), concat!(
            "---\r\nname: main\r\nimport_tables: ['dicts\\extra.dict.yaml', missing, more]\r\n...\r\n",
            "主词条\tzhu ci tiao\t1\r\n"
        )).expect("main dictionary");
        fs::write(
            user.join("more.dict.yaml"),
            "name: additional\n...\n甲\tjia\n乙\tyi\n",
        )
        .expect("another import");
        let overview = dictionary_overview_in(&user).expect("overview");
        assert_eq!(overview.dictionaries.len(), 4);
        assert_eq!(overview.config.schema_name.as_deref(), Some("示例"));
        assert_eq!(overview.config.main_dictionary.as_deref(), Some("main"));
        assert_eq!(overview.config.imports, ["dicts/extra", "missing", "more"]);
        assert_eq!(overview.config.enabled.len(), 2);
        assert_eq!(overview.config.enabled[0].reference, "dicts/extra");
        assert_eq!(overview.config.enabled[0].entry_count, Some(1));
        assert_eq!(overview.config.enabled[1].entry_count, Some(2));
        assert_eq!(overview.config.missing.len(), 1);
        assert_eq!(overview.config.missing[0].reference, "missing");
        assert_eq!(overview.config.available.len(), 1);
        assert_eq!(overview.config.available[0].name, "unused.dict.yaml");
        let json = serde_json::to_value(overview).expect("serialize overview");
        assert_eq!(json["dictionaries"][0], json["config"]["available"][0]);
        fs::remove_dir_all(user).expect("cleanup");
    }

    #[test]
    fn summary_cache_distinguishes_same_size_edits_in_the_same_second() {
        let dir = fixture("cache");
        let path = dir.join("example.dict.yaml");
        let original = "name: one\n...\n词\tci\n";
        let edited = "name: two\n...\n词 ci\n";
        assert_eq!(original.len(), edited.len());
        let size = original.len() as u64;
        let first = SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(100);
        let second = first + std::time::Duration::from_millis(100);
        fs::write(&path, original).expect("write dictionary");
        let summary = dictionary_summary(&path, size, Some(first));
        assert_eq!(summary.entry_count, 1);
        assert_eq!(summary.display_name.as_deref(), Some("one"));
        fs::write(&path, edited).expect("update dictionary");
        let summary = dictionary_summary(&path, size, Some(second));
        assert_eq!(summary.entry_count, 0);
        assert_eq!(summary.display_name.as_deref(), Some("two"));
        fs::write(&path, original).expect("edit again");
        assert_eq!(dictionary_summary(&path, size, None).entry_count, 1);
        fs::remove_dir_all(dir).expect("cleanup");
    }

    #[test]
    fn import_header_stops_before_body_and_health_checks_whole_records() {
        let dir = fixture("body");
        let path = dir.join("main.dict.yaml");
        fs::write(&path, b"import_tables: [abc]\n...\n\xff").expect("invalid body");
        assert_eq!(
            read_dictionary_import_header(&path).expect("header"),
            ["abc"]
        );
        fs::write(
            &path,
            concat!(
                "name: main\r\n...\r\n",
                "词条\tci tiao\t2\r\n词条\tci tiao\t2\r\n",
                "一二三四五六七八九十百千万\tcode\t1\r\n",
                "一二三四五六七八九十百千万\t1\r\n",
            ),
        )
        .expect("check health");
        let health = analyze_dict_health(&path).expect("health");
        assert_eq!(health.entries, 4);
        assert_eq!(health.duplicate_exact_lines, 1);
        assert_eq!(health.long_low_weight_entries, 1);
        assert!(!health.truncated);
        fs::remove_dir_all(dir).expect("cleanup");
    }

    #[test]
    fn reads_import_provenance_and_legacy_names_without_reading_entries() {
        let header = "# rime-studio-source: {\"name\":\"医学词库.scel\",\"source\":\"https://example.com/dict\"}\n---\nname: imported\n...\n";
        assert_eq!(
            parse_dictionary_metadata(header.as_bytes()),
            (
                Some("医学词库.scel".into()),
                Some("https://example.com/dict".into())
            )
        );
        assert_eq!(
            parse_dictionary_metadata(b"---\nname: legacy\n...\nname: entry\n".as_slice()),
            (Some("legacy".into()), None)
        );
        assert_eq!(
            parse_dictionary_metadata(
                b"# rime-studio-source: invalid\nname: fallback\n...".as_slice()
            ),
            (Some("fallback".into()), None)
        );
    }
}
