use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg(windows)]
pub(crate) use std::os::windows::process::CommandExt;

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x08000000;

// ── Error types ────────────────────────────────────
#[derive(Debug, Error)]
pub(crate) enum RimeError {
    #[error("配置冲突: {0}")]
    ConfigConflict(String),
    #[error("YAML 解析失败: {0}")]
    YamlParseError(String),

    #[error("文件操作失败: {0}")]
    FileOperationError(String),

    #[error("词库路径无效: {0}")]
    InvalidDictionaryPath(String),

    #[error("词库文件不存在: {0}")]
    DictionaryNotFound(String),

    #[error("配置文件不存在: {0}")]
    ConfigNotFound(String),

    #[error("部署器未找到: {0}")]
    DeployerNotFound(String),

    #[error("命令执行失败: {0}")]
    CommandExecutionFailed(String),

    #[error("网络请求失败: {0}")]
    NetworkError(String),

    #[error("下载失败: {0}")]
    DownloadError(String),

    #[error("备份操作失败: {0}")]
    BackupError(String),

    #[error("方案操作失败: {0}")]
    SchemaError(String),

    #[error("设置操作失败: {0}")]
    SettingsError(String),

    #[error("JSON 序列化失败: {0}")]
    JsonSerializationError(String),

    #[error("环境变量不可用: {0}")]
    EnvVarNotFound(String),
}

impl RimeError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::ConfigConflict(_) => "config_conflict",
            Self::YamlParseError(_) => "yaml_parse",
            Self::FileOperationError(_) => "file_operation",
            Self::InvalidDictionaryPath(_) => "invalid_dictionary_path",
            Self::DictionaryNotFound(_) => "dictionary_not_found",
            Self::ConfigNotFound(_) => "config_not_found",
            Self::DeployerNotFound(_) => "deployer_not_found",
            Self::CommandExecutionFailed(_) => "command_failed",
            Self::NetworkError(_) => "network",
            Self::DownloadError(_) => "download",
            Self::BackupError(_) => "backup",
            Self::SchemaError(_) => "schema",
            Self::SettingsError(_) => "settings",
            Self::JsonSerializationError(_) => "json",
            Self::EnvVarNotFound(_) => "env_var",
        }
    }
}

impl Serialize for RimeError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("code", self.code())?;
        map.serialize_entry("message", &self.to_string())?;
        map.end()
    }
}

// 实现从各种错误类型到 RimeError 的转换
impl From<std::io::Error> for RimeError {
    fn from(err: std::io::Error) -> Self {
        RimeError::FileOperationError(err.to_string())
    }
}

impl From<serde_yaml::Error> for RimeError {
    fn from(err: serde_yaml::Error) -> Self {
        RimeError::YamlParseError(err.to_string())
    }
}

impl From<serde_json::Error> for RimeError {
    fn from(err: serde_json::Error) -> Self {
        RimeError::JsonSerializationError(err.to_string())
    }
}

impl From<ureq::Error> for RimeError {
    fn from(err: ureq::Error) -> Self {
        RimeError::NetworkError(err.to_string())
    }
}

pub(crate) type DictionaryEntry = (String, String, i32);
pub(crate) const AUTO_BACKUP_KEEP_LIMIT: usize = 30;
pub(crate) const MAX_DICTIONARY_DOWNLOAD_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_LMDG_DOWNLOAD_BYTES: usize = 256 * 1024 * 1024;
pub(crate) const MAX_LMDG_GRAMMAR_BYTES: usize = 512 * 1024 * 1024;

pub(crate) const SOGOU_BIN_PINYIN: &[&str] = &[
    "a", "ai", "an", "ang", "ao", "ba", "bai", "ban", "bang", "bao", "bei", "ben", "beng", "bi",
    "bian", "biao", "bie", "bin", "bing", "bo", "bu", "ca", "cai", "can", "cang", "cao", "ce",
    "cen", "ceng", "cha", "chai", "chan", "chang", "chao", "che", "chen", "cheng", "chi", "chong",
    "chou", "chu", "chua", "chuai", "chuan", "chuang", "chui", "chun", "chuo", "ci", "cong", "cou",
    "cu", "cuan", "cui", "cun", "cuo", "da", "dai", "dan", "dang", "dao", "de", "dei", "den",
    "deng", "di", "dia", "dian", "diao", "die", "ding", "diu", "dong", "dou", "du", "duan", "dui",
    "dun", "duo", "e", "ei", "en", "eng", "er", "fa", "fan", "fang", "fei", "fen", "feng", "fiao",
    "fo", "fou", "fu", "ga", "gai", "gan", "gang", "gao", "ge", "gei", "gen", "geng", "gong",
    "gou", "gu", "gua", "guai", "guan", "guang", "gui", "gun", "guo", "ha", "hai", "han", "hang",
    "hao", "he", "hei", "hen", "heng", "hong", "hou", "hu", "hua", "huai", "huan", "huang", "hui",
    "hun", "huo", "ji", "jia", "jian", "jiang", "jiao", "jie", "jin", "jing", "jiong", "jiu", "ju",
    "juan", "jue", "jun", "ka", "kai", "kan", "kang", "kao", "ke", "kei", "ken", "keng", "kong",
    "kou", "ku", "kua", "kuai", "kuan", "kuang", "kui", "kun", "kuo", "la", "lai", "lan", "lang",
    "lao", "le", "lei", "leng", "li", "lia", "lian", "liang", "liao", "lie", "lin", "ling", "liu",
    "lo", "long", "lou", "lu", "luan", "lve", "lun", "luo", "lv", "ma", "mai", "man", "mang",
    "mao", "me", "mei", "men", "meng", "mi", "mian", "miao", "mie", "min", "ming", "miu", "mo",
    "mou", "mu", "na", "nai", "nan", "nang", "nao", "ne", "nei", "nen", "neng", "ni", "nian",
    "niang", "niao", "nie", "nin", "ning", "niu", "nong", "nou", "nu", "nuan", "nve", "nun", "nuo",
    "nv", "o", "ou", "pa", "pai", "pan", "pang", "pao", "pei", "pen", "peng", "pi", "pian", "piao",
    "pie", "pin", "ping", "po", "pou", "pu", "qi", "qia", "qian", "qiang", "qiao", "qie", "qin",
    "qing", "qiong", "qiu", "qu", "quan", "que", "qun", "ran", "rang", "rao", "re", "ren", "reng",
    "ri", "rong", "rou", "ru", "rua", "ruan", "rui", "run", "ruo", "sa", "sai", "san", "sang",
    "sao", "se", "sen", "seng", "sha", "shai", "shan", "shang", "shao", "she", "shei", "shen",
    "sheng", "shi", "shou", "shu", "shua", "shuai", "shuan", "shuang", "shui", "shun", "shuo",
    "si", "song", "sou", "su", "suan", "sui", "sun", "suo", "ta", "tai", "tan", "tang", "tao",
    "te", "tei", "teng", "ti", "tian", "tiao", "tie", "ting", "tong", "tou", "tu", "tuan", "tui",
    "tun", "tuo", "wa", "wai", "wan", "wang", "wei", "wen", "weng", "wo", "wu", "xi", "xia",
    "xian", "xiang", "xiao", "xie", "xin", "xing", "xiong", "xiu", "xu", "xuan", "xue", "xun",
    "ya", "yan", "yang", "yao", "ye", "yi", "yin", "ying", "yo", "yong", "you", "yu", "yuan",
    "yue", "yun", "za", "zai", "zan", "zang", "zao", "ze", "zei", "zen", "zeng", "zha", "zhai",
    "zhan", "zhang", "zhao", "zhe", "zhei", "zhen", "zheng", "zhi", "zhong", "zhou", "zhu", "zhua",
    "zhuai", "zhuan", "zhuang", "zhui", "zhun", "zhuo", "zi", "zong", "zou", "zu", "zuan", "zui",
    "zun", "zuo",
];

// ── Struct definitions ────────────────────────────

#[derive(Debug, Serialize)]
pub(crate) struct FileStatus {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) exists: bool,
    pub(crate) size: Option<u64>,
    pub(crate) modified: Option<u64>,
}

#[derive(Debug, Serialize, Clone)]
pub(crate) struct DictHealth {
    pub(crate) entries: usize,
    pub(crate) duplicate_exact_lines: usize,
    pub(crate) long_low_weight_entries: usize,
    #[serde(default)]
    pub(crate) truncated: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct RimeEnvironment {
    pub(crate) user_dir: String,
    pub(crate) build_dir: String,
    pub(crate) deployer_path: Option<String>,
    pub(crate) plum_dir: String,
    pub(crate) git_available: bool,
    pub(crate) bash_available: bool,
    pub(crate) git_path: Option<String>,
    pub(crate) bash_path: Option<String>,
    pub(crate) active_schema: Option<String>,
    pub(crate) page_size: Option<u32>,
    pub(crate) theme_name: Option<String>,
    pub(crate) font_point: Option<u32>,
    pub(crate) label_font_point: Option<u32>,
    pub(crate) custom_files: Vec<FileStatus>,
    pub(crate) sogou_health: Option<DictHealth>,
    pub(crate) user_dicts: Vec<UserDictInfo>,
    pub(crate) sync_dir: FileStatus,
}

#[derive(Debug, Serialize, Clone)]
pub(crate) struct DeployResult {
    pub(crate) success: bool,
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) log: String,
    #[serde(default)]
    pub(crate) hints: Vec<String>,
    #[serde(default)]
    pub(crate) duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DeployProgress {
    pub(crate) stage: String,
    pub(crate) log: String,
    pub(crate) elapsed_ms: u64,
}

#[derive(Debug, Serialize)]
pub(crate) struct InstallResult {
    pub(crate) success: bool,
    pub(crate) recipe: String,
    pub(crate) backup_dir: Option<String>,
    pub(crate) log: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct BackupEntry {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) kind: String,
    pub(crate) modified: Option<u64>,
    pub(crate) files: usize,
    pub(crate) scope: String,
    pub(crate) note: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserDictInfo {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size_bytes: u64,
    pub(crate) modified: Option<u64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct RestoreResult {
    pub(crate) restored_files: usize,
    pub(crate) safety_backup_dir: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct PhraseEntry {
    pub(crate) text: String,
    pub(crate) code: String,
    pub(crate) weight: i32,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DictInfo {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) entry_count: usize,
    pub(crate) size_bytes: u64,
    pub(crate) modified: Option<u64>,
    pub(crate) display_name: Option<String>,
    pub(crate) source: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryImportResult {
    pub(crate) name: String,
    pub(crate) reference: String,
    pub(crate) path: String,
    pub(crate) imported_entries: usize,
    pub(crate) skipped_entries: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryPreviewEntry {
    pub(crate) text: String,
    pub(crate) code: String,
    pub(crate) weight: i32,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryImportPreview {
    pub(crate) name: String,
    pub(crate) reference: String,
    pub(crate) path: String,
    pub(crate) imported_entries: usize,
    pub(crate) skipped_entries: usize,
    pub(crate) sample_entries: Vec<DictionaryPreviewEntry>,
    pub(crate) will_overwrite: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryExportResult {
    pub(crate) name: String,
    pub(crate) contents: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryCleanResult {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) removed_duplicate_lines: usize,
    pub(crate) entries_after: usize,
    pub(crate) backup_dir: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub(crate) struct ColorScheme {
    pub(crate) name: String,
    pub(crate) label: String,
    pub(crate) back_color: String,
    pub(crate) border_color: String,
    pub(crate) text_color: String,
    pub(crate) candidate_text_color: String,
    pub(crate) label_color: String,
    pub(crate) hilited_label_color: String,
    pub(crate) comment_text_color: String,
    pub(crate) hilited_text_color: String,
    pub(crate) hilited_back_color: String,
    pub(crate) hilited_candidate_text_color: String,
    pub(crate) hilited_candidate_back_color: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub(crate) struct AppearanceConfig {
    pub(crate) theme_name: String,
    pub(crate) font_point: u32,
    pub(crate) label_font_point: u32,
    pub(crate) comment_font_point: u32,
    #[serde(default)]
    pub(crate) font_face: String,
    #[serde(default)]
    pub(crate) label_font_face: String,
    pub(crate) page_size: u32,
    pub(crate) switch_key: String,
    pub(crate) horizontal: bool,
    pub(crate) inline_preedit: bool,
    pub(crate) candidate_format: String,
    pub(crate) corner_radius: u32,
    pub(crate) round_corner: u32,
    pub(crate) border_width: u32,
    pub(crate) margin_x: i32,
    pub(crate) margin_y: i32,
    pub(crate) spacing: u32,
    pub(crate) candidate_spacing: u32,
    pub(crate) hilite_spacing: u32,
    pub(crate) hilite_padding_x: u32,
    pub(crate) hilite_padding_y: u32,
    pub(crate) layout_customized: bool,
    pub(crate) back_color: String,
    pub(crate) border_color: String,
    pub(crate) text_color: String,
    pub(crate) candidate_text_color: String,
    pub(crate) label_color: String,
    pub(crate) hilited_label_color: String,
    pub(crate) comment_text_color: String,
    pub(crate) hilited_text_color: String,
    pub(crate) hilited_back_color: String,
    pub(crate) hilited_candidate_text_color: String,
    pub(crate) hilited_candidate_back_color: String,
    #[serde(default)]
    pub(crate) custom_schemes: Vec<ColorScheme>,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct QuickSettingsConfig {
    #[serde(default)]
    pub(crate) schema_list: Vec<String>,
    pub(crate) schema_id: String,
    pub(crate) page_size: u32,
    pub(crate) switch_key: String,
    pub(crate) paging_keys: String,
    pub(crate) navigation_keys: String,
    pub(crate) horizontal: bool,
    pub(crate) inline_preedit: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct SettingsSnapshot {
    pub(crate) quick: QuickSettingsConfig,
    pub(crate) appearance: AppearanceConfig,
}

#[derive(Debug, Serialize)]
pub(crate) struct ConfigHealthCheck {
    pub(crate) name: String,
    pub(crate) status: String,
    pub(crate) detail: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ConfigHealthReport {
    pub(crate) summary: String,
    pub(crate) checks: Vec<ConfigHealthCheck>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ConfigPreviewFile {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) changed: bool,
    pub(crate) diff_lines: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ConfigPreview {
    pub(crate) files: Vec<ConfigPreviewFile>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub(crate) struct RimeIceSettings {
    pub(crate) emoji: bool,
    pub(crate) traditionalization: bool,
    pub(crate) ascii_punct: bool,
    pub(crate) full_shape: bool,
    pub(crate) search_single_char: bool,
    pub(crate) fuzzy_pinyin: bool,
    #[serde(default)]
    pub(crate) fuzzy_pairs: Option<Vec<String>>,
    #[serde(default)]
    pub(crate) typo_correction: bool,
    #[serde(default)]
    pub(crate) typo_rules: Option<Vec<String>>,
    pub(crate) traditional_preset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UserdbSnapshotInfo {
    pub(crate) name: String,
    pub(crate) file_size: u64,
    pub(crate) modified: Option<u64>,
    pub(crate) entry_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RimeSyncConfig {
    pub(crate) installation_id: String,
    pub(crate) sync_dir: Option<String>,
    pub(crate) resolved_sync_dir: String,
    pub(crate) last_sync_time: Option<u64>,
    pub(crate) snapshot_files: Vec<UserdbSnapshotInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UserdbEntry {
    pub(crate) word: String,
    pub(crate) code: String,
    pub(crate) count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UserdbEntriesResult {
    pub(crate) entries: Vec<UserdbEntry>,
    pub(crate) total: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryReference {
    pub(crate) reference: String,
    pub(crate) path: Option<String>,
    pub(crate) exists: bool,
    pub(crate) entry_count: Option<usize>,
    pub(crate) size_bytes: Option<u64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct DictionaryConfig {
    pub(crate) imports: Vec<String>,
    pub(crate) schema_id: Option<String>,
    pub(crate) schema_name: Option<String>,
    pub(crate) main_dictionary: Option<String>,
    pub(crate) main_dictionary_path: Option<String>,
    pub(crate) enabled: Vec<DictionaryReference>,
    pub(crate) available: Vec<DictInfo>,
    pub(crate) missing: Vec<DictionaryReference>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct OnlineDictionary {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) category: String,
    pub(crate) description: String,
    pub(crate) source: String,
    pub(crate) source_name: String,
    pub(crate) detail_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct OnlineDictionaryCategory {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) description: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LmdgInstallResult {
    pub(crate) installed_count: usize,
    pub(crate) target_dir: String,
    pub(crate) source_url: String,
    pub(crate) message: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LmdgGrammarInstallResult {
    pub(crate) model_name: String,
    pub(crate) model_path: String,
    pub(crate) patch_path: String,
    pub(crate) source_url: String,
    pub(crate) message: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LmdgGrammarUninstallResult {
    pub(crate) model_name: String,
    pub(crate) model_path: String,
    pub(crate) patch_path: String,
    pub(crate) removed_model: bool,
    pub(crate) message: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DownloadProgressPayload {
    pub(crate) kind: String,
    pub(crate) stage: String,
    pub(crate) downloaded_bytes: u64,
    pub(crate) total_bytes: Option<u64>,
    pub(crate) percent: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SchemaInfo {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) path: String,
    pub(crate) is_system: bool,
    pub(crate) is_active: bool,
    pub(crate) is_enabled: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct RimeDownloadResult {
    pub(crate) success: bool,
    pub(crate) installer_path: Option<String>,
    pub(crate) message: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct AppUpdateInfo {
    pub(crate) current_version: String,
    pub(crate) latest_version: Option<String>,
    pub(crate) release_name: Option<String>,
    pub(crate) release_notes: Option<String>,
    pub(crate) published_at: Option<String>,
    pub(crate) release_url: String,
    pub(crate) asset_name: Option<String>,
    pub(crate) asset_url: Option<String>,
    pub(crate) asset_size: Option<u64>,
    pub(crate) update_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CommunitySchema {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) recipe: String,
    pub(crate) author: String,
    pub(crate) tags: Vec<String>,
    pub(crate) installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct LocalAiConfig {
    pub(crate) enabled: bool,
    pub(crate) endpoint: String,
    pub(crate) model: String,
    #[serde(default)]
    pub(crate) api_key: String,
    #[serde(default)]
    pub(crate) bridge_enabled: bool,
    #[serde(default = "default_ai_bridge_port")]
    pub(crate) bridge_port: u16,
}

fn default_ai_bridge_port() -> u16 {
    19837
}

impl Default for LocalAiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: "http://127.0.0.1:11434/v1".to_string(),
            model: "qwen2.5:0.5b".to_string(),
            api_key: String::new(),
            bridge_enabled: false,
            bridge_port: default_ai_bridge_port(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AiConnectionStatus {
    pub(crate) ok: bool,
    pub(crate) latency_ms: u64,
    pub(crate) models: Vec<String>,
    pub(crate) message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AiExtractedPhrase {
    pub(crate) text: String,
    pub(crate) code: String,
    pub(crate) weight: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AiHabitRecommendation {
    pub(crate) fuzzy_pairs: Vec<String>,
    pub(crate) typo_rules: Vec<String>,
    pub(crate) reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AiLuaExtensionStatus {
    pub(crate) installed: bool,
    pub(crate) enabled: bool,
    pub(crate) bridge_running: bool,
    pub(crate) bridge_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AiBuiltinModelInfo {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) filename: String,
    pub(crate) size_label: String,
    pub(crate) installed: bool,
    pub(crate) file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AiBuiltinStatus {
    pub(crate) engine_installed: bool,
    pub(crate) running: bool,
    pub(crate) active_model_id: Option<String>,
    pub(crate) server_url: String,
    pub(crate) models: Vec<AiBuiltinModelInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AiDownloadProgress {
    pub(crate) target: String,
    pub(crate) downloaded: u64,
    pub(crate) total: Option<u64>,
    pub(crate) message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SystemProxyStatus {
    pub(crate) enabled: bool,
    pub(crate) proxy_url: Option<String>,
    pub(crate) source: String,
}
