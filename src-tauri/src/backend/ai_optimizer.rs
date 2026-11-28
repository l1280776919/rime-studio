use crate::backend::{
    app_data_dir, backup_user_config, parse_yaml_mapping, read_optional_config,
    resolve_user_relative_path, rime_user_dir, try_merge_custom_yaml, write_text_file, yaml_str,
    BackupKind,
};
use crate::{
    AiConnectionStatus, AiExtractedPhrase, AiHabitRecommendation, AiLuaExtensionStatus,
    LocalAiConfig, RimeError,
};
use serde_json::{json, Value as JsonValue};
use serde_yaml::Value as YamlValue;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const AI_CONFIG_FILE: &str = "ai_config.json";
const AI_LUA_FILE: &str = "lua/ai_assist.lua";
const AI_TRANSLATOR_REF: &str = "translator@*ai_assist";

const VALID_FUZZY_KEYS: &[&str] = &[
    "z_zh", "c_ch", "s_sh", "l_n", "f_h", "r_l", "an_ang", "en_eng", "in_ing", "ian_iang",
    "uan_uang", "ui_uei", "un_uen", "iu_iou",
];

const VALID_TYPO_KEYS: &[&str] = &[
    "mg_ng", "gn_ng", "ia_swap", "an_swap", "en_swap", "in_swap", "un_swap", "ian_swap",
    "uai_swap", "uan_swap",
];

struct BridgeHandle {
    port: u16,
    stop: Arc<AtomicBool>,
}

static BRIDGE_STATE: OnceLock<Mutex<Option<BridgeHandle>>> = OnceLock::new();

fn bridge_mutex() -> &'static Mutex<Option<BridgeHandle>> {
    BRIDGE_STATE.get_or_init(|| Mutex::new(None))
}

fn ai_config_path() -> Result<PathBuf, RimeError> {
    Ok(app_data_dir()?.join(AI_CONFIG_FILE))
}

fn normalized_endpoint(endpoint: &str) -> Result<String, RimeError> {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err(RimeError::SettingsError(
            "本地模型端点必须以 http:// 或 https:// 开头".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub(crate) fn get_local_ai_config_sync() -> Result<LocalAiConfig, RimeError> {
    let path = ai_config_path()?;
    if !path.exists() {
        return Ok(LocalAiConfig::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|err| RimeError::SettingsError(format!("读取本地模型配置失败: {err}")))?;
    serde_json::from_str::<LocalAiConfig>(&raw)
        .map_err(|err| RimeError::SettingsError(format!("解析本地模型配置失败: {err}")))
}

pub(crate) fn save_local_ai_config_sync(
    mut config: LocalAiConfig,
) -> Result<LocalAiConfig, RimeError> {
    config.endpoint = normalized_endpoint(&config.endpoint)?;
    config.model = config.model.trim().to_string();
    if config.model.is_empty() {
        return Err(RimeError::SettingsError("模型名称不能为空".to_string()));
    }
    if config.bridge_port < 1024 {
        return Err(RimeError::SettingsError(
            "本地桥接端口需在 1024-65535 之间".to_string(),
        ));
    }

    let path = ai_config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| RimeError::SettingsError(format!("创建配置目录失败: {err}")))?;
    }
    let serialized = serde_json::to_string_pretty(&config)
        .map_err(|err| RimeError::SettingsError(format!("序列化本地模型配置失败: {err}")))?;
    write_text_file(&path, &serialized, "写入本地模型配置失败")?;
    sync_ai_bridge(&config)?;
    Ok(config)
}

fn http_agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(timeout).build()
}

fn call_chat_completion(
    config: &LocalAiConfig,
    system_prompt: &str,
    user_prompt: &str,
    timeout: Duration,
) -> Result<String, RimeError> {
    let endpoint = normalized_endpoint(&config.endpoint)?;
    let url = format!("{endpoint}/chat/completions");
    let mut req = http_agent(timeout)
        .post(&url)
        .set("Content-Type", "application/json");
    if !config.api_key.trim().is_empty() {
        req = req.set(
            "Authorization",
            &format!("Bearer {}", config.api_key.trim()),
        );
    }

    let body = json!({
        "model": config.model,
        "temperature": 0.2,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ]
    });

    let resp = req
        .send_json(body)
        .map_err(|err| RimeError::NetworkError(format!("调用本地模型失败: {err}")))?;
    let payload: JsonValue = resp
        .into_json()
        .map_err(|err| RimeError::NetworkError(format!("解析本地模型响应失败: {err}")))?;

    payload
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RimeError::NetworkError("本地模型返回内容为空".to_string()))
}

pub(crate) fn test_local_ai_connection_sync(
    config: LocalAiConfig,
) -> Result<AiConnectionStatus, RimeError> {
    let endpoint = normalized_endpoint(&config.endpoint)?;
    let models_url = format!("{endpoint}/models");
    let started = Instant::now();
    let mut req = http_agent(Duration::from_secs(5)).get(&models_url);
    if !config.api_key.trim().is_empty() {
        req = req.set(
            "Authorization",
            &format!("Bearer {}", config.api_key.trim()),
        );
    }

    match req.call() {
        Ok(resp) => {
            let latency_ms = started.elapsed().as_millis() as u64;
            let json_val: JsonValue = resp.into_json().unwrap_or(JsonValue::Null);
            let models: Vec<String> = json_val
                .get("data")
                .and_then(|d| d.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| item.get("id").and_then(|v| v.as_str()))
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let message = if models.is_empty() {
                "连接成功，未列出模型名称".to_string()
            } else {
                format!("连接成功，发现 {} 个可用模型", models.len())
            };
            Ok(AiConnectionStatus {
                ok: true,
                latency_ms,
                models,
                message,
            })
        }
        Err(err) => Ok(AiConnectionStatus {
            ok: false,
            latency_ms: started.elapsed().as_millis() as u64,
            models: Vec::new(),
            message: format!("无法连接本地模型服务: {err}"),
        }),
    }
}

pub(crate) fn strip_markdown_json_fence(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        return rest.trim().strip_suffix("```").unwrap_or(rest).trim();
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        return rest.trim().strip_suffix("```").unwrap_or(rest).trim();
    }
    trimmed
}

pub(crate) fn parse_extracted_phrases_json(raw: &str) -> Result<Vec<AiExtractedPhrase>, RimeError> {
    let cleaned = strip_markdown_json_fence(raw);
    let parsed: Vec<AiExtractedPhrase> = serde_json::from_str(cleaned)
        .map_err(|err| RimeError::SettingsError(format!("模型返回的短语 JSON 格式无效: {err}")))?;
    Ok(parsed
        .into_iter()
        .filter_map(|item| {
            let text = item.text.trim().to_string();
            let code = item.code.trim().to_lowercase();
            if text.is_empty() || code.is_empty() {
                return None;
            }
            Some(AiExtractedPhrase {
                text,
                code,
                weight: item.weight.clamp(1, 10000),
            })
        })
        .take(25)
        .collect())
}

pub(crate) fn ai_extract_phrases_sync(
    raw_text: String,
) -> Result<Vec<AiExtractedPhrase>, RimeError> {
    let text = raw_text.trim();
    if text.is_empty() {
        return Err(RimeError::SettingsError(
            "请输入需要提取短语的文本".to_string(),
        ));
    }
    let config = get_local_ai_config_sync()?;
    let system_prompt = "你是 Rime 输入法短语整理助手。请从用户文本中提取适合加入 custom_phrase.txt 的高频词组、专有名词或固定短语，输出纯 JSON 数组（不要解释文字），每项格式为 {\"text\":\"词条\",\"code\":\"小写简拼或全拼编码\",\"weight\":10}，最多 20 条。";
    let reply = call_chat_completion(&config, system_prompt, text, Duration::from_secs(25))?;
    parse_extracted_phrases_json(&reply)
}

pub(crate) fn parse_habit_recommendation_json(
    raw: &str,
) -> Result<AiHabitRecommendation, RimeError> {
    let cleaned = strip_markdown_json_fence(raw);
    let parsed: AiHabitRecommendation = serde_json::from_str(cleaned)
        .map_err(|err| RimeError::SettingsError(format!("模型返回的推荐 JSON 格式无效: {err}")))?;
    Ok(AiHabitRecommendation {
        fuzzy_pairs: parsed
            .fuzzy_pairs
            .into_iter()
            .filter(|k| VALID_FUZZY_KEYS.contains(&k.as_str()))
            .collect(),
        typo_rules: parsed
            .typo_rules
            .into_iter()
            .filter(|k| VALID_TYPO_KEYS.contains(&k.as_str()))
            .collect(),
        reason: parsed.reason.trim().to_string(),
    })
}

pub(crate) fn ai_analyze_habits_sync(
    sample_text: String,
) -> Result<AiHabitRecommendation, RimeError> {
    let text = sample_text.trim();
    if text.is_empty() {
        return Err(RimeError::SettingsError(
            "请输入常见的打错拼音示例或输入习惯描述".to_string(),
        ));
    }
    let config = get_local_ai_config_sync()?;
    let system_prompt = format!(
        "你是 Rime 拼音输入习惯分析助手。根据用户描述或错拼示例，从以下可选 ID 中挑选最匹配的规则并输出纯 JSON（不要额外解释）：\
         可选 fuzzy_pairs: {VALID_FUZZY_KEYS:?}；\
         可选 typo_rules: {VALID_TYPO_KEYS:?}。\
         JSON 格式：{{\"fuzzy_pairs\":[...],\"typo_rules\":[...],\"reason\":\"简短中文说明\"}}。"
    );
    let reply = call_chat_completion(&config, &system_prompt, text, Duration::from_secs(20))?;
    parse_habit_recommendation_json(&reply)
}

pub(crate) fn ai_explain_diagnostic_sync(error_text: String) -> Result<String, RimeError> {
    let text = error_text.trim();
    if text.is_empty() {
        return Err(RimeError::SettingsError(
            "请粘贴需要诊断的报错或日志".to_string(),
        ));
    }
    let config = get_local_ai_config_sync()?;
    let system_prompt = "你是 Rime / 小狼毫 (Weasel) 排错助手。请用简洁中文指出报错原因、涉及配置文件及具体修改步骤，不要废话。";
    call_chat_completion(&config, system_prompt, text, Duration::from_secs(20))
}

pub(crate) fn render_ai_assist_lua(port: u16) -> String {
    format!(
        r#"-- Managed by Rime Studio: 本地小模型触发式纠错与润色 (/fix, /ai)
local M = {{}}

local function query_bridge(mode, text)
  local ok, http = pcall(require, "socket.http")
  if not ok or not http then
    return nil, "当前 librime-lua 未内置 socket.http"
  end
  http.TIMEOUT = 3
  local encoded = text:gsub("([^%w%-_%.~])", function(c)
    return string.format("%%%02X", string.byte(c))
  end)
  local url = string.format("http://127.0.0.1:{port}/v1/rime-assist?mode=%s&text=%s", mode, encoded)
  local body, code = http.request(url)
  if code == 200 and body and #body > 0 then
    return body, nil
  end
  return nil, "本地桥接服务未响应"
end

function M.func(input, seg, env)
  local mode, query = input:match("^/(fix|ai)%s+(.+)$")
  if not mode then
    if input == "/fix" or input == "/ai" then
      yield(Candidate("ai", seg.start, seg._end, "", "继续输入文本并加空格触发本地模型"))
    end
    return
  end
  local result, err = query_bridge(mode, query)
  if result then
    yield(Candidate("ai", seg.start, seg._end, result, mode == "fix" and "AI 纠错" or "AI 润色"))
  else
    yield(Candidate("ai", seg.start, seg._end, query, err or "AI 不可用"))
  end
end

return M
"#
    )
}

fn has_ai_translator_in_custom(contents: &str) -> bool {
    parse_yaml_mapping(contents)
        .ok()
        .and_then(|root| root.get(yaml_str("patch")).cloned())
        .and_then(|patch| patch.as_mapping().cloned())
        .and_then(|patch| {
            patch
                .get(yaml_str("engine/translators/+"))
                .and_then(YamlValue::as_sequence)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(YamlValue::as_str)
                        .any(|item| item == AI_TRANSLATOR_REF)
                })
        })
        .unwrap_or(false)
}

pub(crate) fn get_ai_lua_status_sync() -> Result<AiLuaExtensionStatus, RimeError> {
    let config = get_local_ai_config_sync()?;
    let user_dir = rime_user_dir()?;
    let lua_path = resolve_user_relative_path(&user_dir, AI_LUA_FILE, false)?;
    let custom_path = resolve_user_relative_path(&user_dir, "rime_ice.custom.yaml", false)?;
    let custom = read_optional_config(&custom_path)?;
    let bridge_running = bridge_mutex()
        .lock()
        .map(|guard| guard.is_some())
        .unwrap_or(false);

    Ok(AiLuaExtensionStatus {
        installed: lua_path.exists(),
        enabled: lua_path.exists() && has_ai_translator_in_custom(&custom),
        bridge_running,
        bridge_url: format!("http://127.0.0.1:{}", config.bridge_port),
    })
}

pub(crate) fn install_ai_lua_extension_sync() -> Result<AiLuaExtensionStatus, RimeError> {
    let config = get_local_ai_config_sync()?;
    let user_dir = rime_user_dir()?;
    let lua_path = resolve_user_relative_path(&user_dir, AI_LUA_FILE, false)?;
    if let Some(parent) = lua_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| RimeError::SettingsError(format!("创建 lua 目录失败: {err}")))?;
    }
    write_text_file(
        &lua_path,
        &render_ai_assist_lua(config.bridge_port),
        "写入 ai_assist.lua 失败",
    )?;

    let custom_path = resolve_user_relative_path(&user_dir, "rime_ice.custom.yaml", false)?;
    let existing = read_optional_config(&custom_path)?;
    backup_user_config(&user_dir, BackupKind::BeforeSave)?;
    let merged = try_merge_custom_yaml(&existing, |patch| {
        let key = yaml_str("engine/translators/+");
        let list = match patch.get_mut(&key) {
            Some(YamlValue::Sequence(seq)) => seq,
            _ => {
                patch.insert(key.clone(), YamlValue::Sequence(Vec::new()));
                match patch.get_mut(&key) {
                    Some(YamlValue::Sequence(seq)) => seq,
                    _ => return Ok(()),
                }
            }
        };
        let target = yaml_str(AI_TRANSLATOR_REF);
        if !list.contains(&target) {
            list.push(target);
        }
        Ok(())
    })?;
    write_text_file(&custom_path, &merged, "更新 rime_ice.custom.yaml 失败")?;
    get_ai_lua_status_sync()
}

pub(crate) fn uninstall_ai_lua_extension_sync() -> Result<AiLuaExtensionStatus, RimeError> {
    let user_dir = rime_user_dir()?;
    let lua_path = resolve_user_relative_path(&user_dir, AI_LUA_FILE, false)?;
    if lua_path.exists() {
        fs::remove_file(&lua_path)
            .map_err(|err| RimeError::SettingsError(format!("删除 ai_assist.lua 失败: {err}")))?;
    }
    let custom_path = resolve_user_relative_path(&user_dir, "rime_ice.custom.yaml", false)?;
    if custom_path.exists() {
        let existing = read_optional_config(&custom_path)?;
        backup_user_config(&user_dir, BackupKind::BeforeSave)?;
        let merged = try_merge_custom_yaml(&existing, |patch| {
            let key = yaml_str("engine/translators/+");
            if let Some(YamlValue::Sequence(seq)) = patch.get_mut(&key) {
                seq.retain(|item| item.as_str() != Some(AI_TRANSLATOR_REF));
            }
            Ok(())
        })?;
        write_text_file(&custom_path, &merged, "更新 rime_ice.custom.yaml 失败")?;
    }
    get_ai_lua_status_sync()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn handle_bridge_connection(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let path = first_line.split_whitespace().nth(1).unwrap_or("/");

    let (status, body) = if path == "/health" {
        ("200 OK", "{\"ok\":true}".to_string())
    } else if let Some(query) = path.strip_prefix("/v1/rime-assist?") {
        let mut mode = "fix";
        let mut text = String::new();
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                match k {
                    "mode" => {
                        if v == "polish" {
                            mode = "polish";
                        }
                    }
                    "text" => text = percent_decode(v),
                    _ => {}
                }
            }
        }
        if text.trim().is_empty() {
            ("400 Bad Request", "missing text".to_string())
        } else {
            let prompt = if mode == "polish" {
                "请将下面的中文句子润色得更通顺自然，只输出结果本身，不要任何解释："
            } else {
                "请纠正下面中文句子中的错别字或明显语法错误，只输出纠正后的句子本身，不要任何解释："
            };
            match get_local_ai_config_sync().and_then(|cfg| {
                call_chat_completion(&cfg, prompt, text.trim(), Duration::from_secs(4))
            }) {
                Ok(res) => ("200 OK", res),
                Err(_) => ("502 Bad Gateway", String::new()),
            }
        }
    } else {
        ("404 Not Found", "not found".to_string())
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

pub(crate) fn sync_ai_bridge(config: &LocalAiConfig) -> Result<(), RimeError> {
    let mut guard = bridge_mutex()
        .lock()
        .map_err(|_| RimeError::SettingsError("AI 桥接状态锁不可用".to_string()))?;

    if let Some(existing) = guard.as_ref() {
        if config.enabled && config.bridge_enabled && existing.port == config.bridge_port {
            return Ok(());
        }
        existing.stop.store(true, Ordering::Relaxed);
        *guard = None;
    }

    if !(config.enabled && config.bridge_enabled) {
        return Ok(());
    }

    let listener = TcpListener::bind(("127.0.0.1", config.bridge_port)).map_err(|err| {
        RimeError::SettingsError(format!(
            "启动本地 AI 桥接端口 {} 失败: {err}",
            config.bridge_port
        ))
    })?;
    listener
        .set_nonblocking(true)
        .map_err(|err| RimeError::SettingsError(format!("配置桥接监听失败: {err}")))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    std::thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    std::thread::spawn(move || handle_bridge_connection(stream));
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(80));
                }
                Err(_) => break,
            }
        }
    });

    *guard = Some(BridgeHandle {
        port: config.bridge_port,
        stop,
    });
    Ok(())
}

pub(crate) fn init_ai_bridge_if_enabled() {
    if let Ok(cfg) = get_local_ai_config_sync() {
        let _ = sync_ai_bridge(&cfg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_extracted_phrases_and_filters_invalid_rows() {
        let raw = r#"```json
[
  {"text": "雾凇拼音", "code": "WSPY", "weight": 20},
  {"text": "", "code": "empty", "weight": 5},
  {"text": "小狼毫", "code": "xlh", "weight": 99999}
]
```"#;
        let parsed = parse_extracted_phrases_json(raw).expect("parse phrases");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "雾凇拼音");
        assert_eq!(parsed[0].code, "wspy");
        assert_eq!(parsed[1].weight, 10000);
    }

    #[test]
    fn filters_habit_recommendations_to_known_keys() {
        let raw = r#"{"fuzzy_pairs":["z_zh","invalid_pair"],"typo_rules":["mg_ng","bad_typo"],"reason":"测试推荐"}"#;
        let rec = parse_habit_recommendation_json(raw).expect("parse recommendation");
        assert_eq!(rec.fuzzy_pairs, vec!["z_zh"]);
        assert_eq!(rec.typo_rules, vec!["mg_ng"]);
        assert_eq!(rec.reason, "测试推荐");
    }

    #[test]
    fn renders_ai_assist_lua_with_configured_port() {
        let lua = render_ai_assist_lua(19837);
        assert!(lua.contains("127.0.0.1:19837/v1/rime-assist"));
        assert!(lua.contains("/(fix|ai)"));
    }
}
