use crate::backend::{
    app_data_dir, get_local_ai_config_sync, http_agent_for_url, http_agent_with_read_timeout,
    save_local_ai_config_sync, suppress_console_window,
};
use crate::{AiBuiltinModelInfo, AiBuiltinStatus, AiDownloadProgress, RimeError};
use serde_json::Value as JsonValue;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const BUILTIN_SERVER_PORT: u16 = 19838;

struct ModelPreset {
    id: &'static str,
    name: &'static str,
    filename: &'static str,
    size_label: &'static str,
    urls: &'static [&'static str],
}

const MODEL_PRESETS: &[ModelPreset] = &[
    ModelPreset {
        id: "qwen2.5-0.5b",
        name: "Qwen2.5 0.5B Instruct (Q4_K_M)",
        filename: "qwen2.5-0.5b-instruct-q4_k_m.gguf",
        size_label: "约 400 MB",
        urls: &[
            "https://hf-mirror.com/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
        ],
    },
    ModelPreset {
        id: "qwen2.5-1.5b",
        name: "Qwen2.5 1.5B Instruct (Q4_K_M)",
        filename: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        size_label: "约 1.0 GB",
        urls: &[
            "https://hf-mirror.com/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
            "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        ],
    },
];

struct BuiltinServerHandle {
    model_id: String,
    child: Child,
}

static SERVER_STATE: OnceLock<Mutex<Option<BuiltinServerHandle>>> = OnceLock::new();

fn server_mutex() -> &'static Mutex<Option<BuiltinServerHandle>> {
    SERVER_STATE.get_or_init(|| Mutex::new(None))
}

fn ai_root_dir() -> Result<PathBuf, RimeError> {
    Ok(app_data_dir()?.join("ai"))
}

fn ai_bin_dir() -> Result<PathBuf, RimeError> {
    Ok(ai_root_dir()?.join("bin"))
}

fn ai_models_dir() -> Result<PathBuf, RimeError> {
    Ok(ai_root_dir()?.join("models"))
}

fn llama_server_exe_path() -> Result<PathBuf, RimeError> {
    Ok(ai_bin_dir()?.join("llama-server.exe"))
}

fn find_preset(model_id: &str) -> Result<&'static ModelPreset, RimeError> {
    MODEL_PRESETS
        .iter()
        .find(|preset| preset.id == model_id)
        .ok_or_else(|| RimeError::SettingsError(format!("未知的内置模型预设: {model_id}")))
}

fn emit_progress(
    app: Option<&AppHandle>,
    target: &str,
    downloaded: u64,
    total: Option<u64>,
    message: &str,
) {
    if let Some(handle) = app {
        let _ = handle.emit(
            "ai-download-progress",
            AiDownloadProgress {
                target: target.to_string(),
                downloaded,
                total,
                message: message.to_string(),
            },
        );
    }
}

fn stream_download_to_file(
    urls: &[&str],
    dest_path: &Path,
    target: &str,
    label: &str,
    app: Option<&AppHandle>,
) -> Result<(), RimeError> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| RimeError::NetworkError(format!("创建目录失败: {err}")))?;
    }
    let part_path = dest_path.with_extension("part");
    let agent = http_agent_with_read_timeout(Duration::from_secs(600));
    let mut last_err = String::new();

    for url in urls {
        emit_progress(app, target, 0, None, &format!("正在连接下载 {label}..."));
        let response = match agent.get(url).call() {
            Ok(resp) => resp,
            Err(err) => {
                last_err = format!("{url}: {err}");
                continue;
            }
        };

        let total = response
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok());
        let mut reader = response.into_reader();
        let mut file = File::create(&part_path)
            .map_err(|err| RimeError::NetworkError(format!("创建临时文件失败: {err}")))?;

        let mut buf = [0u8; 65536];
        let mut downloaded = 0u64;
        let mut last_emit = Instant::now();

        let copy_result: Result<(), RimeError> = loop {
            match reader.read(&mut buf) {
                Ok(0) => break Ok(()),
                Ok(n) => {
                    if let Err(err) = file.write_all(&buf[..n]) {
                        break Err(RimeError::NetworkError(format!("写入下载文件失败: {err}")));
                    }
                    downloaded += n as u64;
                    if last_emit.elapsed() >= Duration::from_millis(200) {
                        emit_progress(
                            app,
                            target,
                            downloaded,
                            total,
                            &format!("正在下载 {label}..."),
                        );
                        last_emit = Instant::now();
                    }
                }
                Err(err) => {
                    break Err(RimeError::NetworkError(format!("读取下载流失败: {err}")));
                }
            }
        };

        drop(file);
        if let Err(err) = copy_result {
            let _ = fs::remove_file(&part_path);
            last_err = err.to_string();
            continue;
        }

        if downloaded == 0 {
            let _ = fs::remove_file(&part_path);
            last_err = "下载文件为空".to_string();
            continue;
        }

        if dest_path.exists() {
            let _ = fs::remove_file(dest_path);
        }
        fs::rename(&part_path, dest_path)
            .map_err(|err| RimeError::NetworkError(format!("保存下载文件失败: {err}")))?;
        emit_progress(
            app,
            target,
            downloaded,
            Some(downloaded),
            &format!("{label} 下载完成"),
        );
        return Ok(());
    }

    Err(RimeError::NetworkError(format!(
        "下载 {label} 失败: {last_err}"
    )))
}

pub(crate) fn is_safe_engine_binary_name(entry_name: &str) -> Option<String> {
    let file_name = Path::new(entry_name).file_name()?.to_str()?;
    if file_name.is_empty()
        || file_name.contains("..")
        || file_name.contains('/')
        || file_name.contains('\\')
    {
        return None;
    }
    let lower = file_name.to_ascii_lowercase();
    if lower == "llama-server.exe" || lower.ends_with(".dll") {
        Some(file_name.to_string())
    } else {
        None
    }
}

fn resolve_llama_windows_zip_url() -> Result<Vec<String>, RimeError> {
    let agent = http_agent_with_read_timeout(Duration::from_secs(20));
    let resp = agent
        .get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=5")
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "rime-studio")
        .call()
        .map_err(|err| RimeError::NetworkError(format!("获取 llama.cpp 发布信息失败: {err}")))?;
    let releases: Vec<JsonValue> = resp
        .into_json()
        .map_err(|err| RimeError::NetworkError(format!("解析 llama.cpp 发布信息失败: {err}")))?;

    let download_url = releases
        .iter()
        .filter_map(|rel| rel.get("assets").and_then(JsonValue::as_array))
        .flatten()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("llama-")
                && lower.ends_with(".zip")
                && lower.contains("bin-win-cpu-x64")
            {
                Some(url.to_string())
            } else {
                None
            }
        })
        .next()
        .ok_or_else(|| {
            RimeError::NetworkError(
                "未在 llama.cpp 最近版本中找到 Windows CPU x64 安装包".to_string(),
            )
        })?;

    Ok(vec![
        format!("https://gh-proxy.com/{download_url}"),
        download_url,
    ])
}

pub(crate) fn download_ai_engine_sync(
    app: Option<AppHandle>,
) -> Result<AiBuiltinStatus, RimeError> {
    let bin_dir = ai_bin_dir()?;
    fs::create_dir_all(&bin_dir)
        .map_err(|err| RimeError::NetworkError(format!("创建引擎目录失败: {err}")))?;
    let zip_path = bin_dir.join("llama-server-win.zip");
    let urls = resolve_llama_windows_zip_url()?;
    let url_refs: Vec<&str> = urls.iter().map(String::as_str).collect();
    stream_download_to_file(
        &url_refs,
        &zip_path,
        "engine",
        "llama-server 推理引擎",
        app.as_ref(),
    )?;

    emit_progress(app.as_ref(), "engine", 0, None, "正在解压 llama-server...");
    let zip_file = File::open(&zip_path)
        .map_err(|err| RimeError::NetworkError(format!("打开引擎压缩包失败: {err}")))?;
    let mut archive = zip::ZipArchive::new(zip_file)
        .map_err(|err| RimeError::NetworkError(format!("解析引擎压缩包失败: {err}")))?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|err| RimeError::NetworkError(format!("读取压缩包条目失败: {err}")))?;
        if entry.is_dir() {
            continue;
        }
        let Some(safe_name) = is_safe_engine_binary_name(entry.name()) else {
            continue;
        };
        let target_path = bin_dir.join(safe_name);
        let mut out = File::create(&target_path)
            .map_err(|err| RimeError::NetworkError(format!("写入引擎文件失败: {err}")))?;
        let mut buf = [0u8; 32768];
        loop {
            let n = entry
                .read(&mut buf)
                .map_err(|err| RimeError::NetworkError(format!("解压引擎文件失败: {err}")))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .map_err(|err| RimeError::NetworkError(format!("写入引擎文件失败: {err}")))?;
        }
    }
    let _ = fs::remove_file(&zip_path);

    if !llama_server_exe_path()?.exists() {
        return Err(RimeError::NetworkError(
            "解压后未找到 llama-server.exe".to_string(),
        ));
    }
    emit_progress(app.as_ref(), "engine", 1, Some(1), "推理引擎已就绪");
    get_builtin_ai_status_sync()
}

pub(crate) fn download_ai_model_sync(
    app: Option<AppHandle>,
    model_id: String,
) -> Result<AiBuiltinStatus, RimeError> {
    let preset = find_preset(&model_id)?;
    let model_path = ai_models_dir()?.join(preset.filename);
    stream_download_to_file(preset.urls, &model_path, "model", preset.name, app.as_ref())?;
    get_builtin_ai_status_sync()
}

pub(crate) fn delete_ai_model_sync(model_id: String) -> Result<AiBuiltinStatus, RimeError> {
    let preset = find_preset(&model_id)?;
    if let Ok(guard) = server_mutex().lock() {
        if guard
            .as_ref()
            .is_some_and(|handle| handle.model_id == model_id)
        {
            return Err(RimeError::SettingsError(
                "该模型正在运行中，请先停止内置服务再删除".to_string(),
            ));
        }
    }
    let model_path = ai_models_dir()?.join(preset.filename);
    if model_path.exists() {
        fs::remove_file(&model_path)
            .map_err(|err| RimeError::SettingsError(format!("删除模型文件失败: {err}")))?;
    }
    get_builtin_ai_status_sync()
}

pub(crate) fn get_builtin_ai_status_sync() -> Result<AiBuiltinStatus, RimeError> {
    let exe_exists = llama_server_exe_path()?.exists();
    let models_dir = ai_models_dir()?;
    let models = MODEL_PRESETS
        .iter()
        .map(|preset| {
            let path = models_dir.join(preset.filename);
            let meta = fs::metadata(&path).ok();
            AiBuiltinModelInfo {
                id: preset.id.to_string(),
                name: preset.name.to_string(),
                filename: preset.filename.to_string(),
                size_label: preset.size_label.to_string(),
                installed: meta.is_some(),
                file_size: meta.map(|m| m.len()).unwrap_or(0),
            }
        })
        .collect();

    let mut running = false;
    let mut active_model_id = None;
    if let Ok(mut guard) = server_mutex().lock() {
        if let Some(handle) = guard.as_mut() {
            match handle.child.try_wait() {
                Ok(None) => {
                    running = true;
                    active_model_id = Some(handle.model_id.clone());
                }
                _ => {
                    *guard = None;
                }
            }
        }
    }

    Ok(AiBuiltinStatus {
        engine_installed: exe_exists,
        running,
        active_model_id,
        server_url: format!("http://127.0.0.1:{BUILTIN_SERVER_PORT}/v1"),
        models,
    })
}

pub(crate) fn start_builtin_ai_server_sync(model_id: String) -> Result<AiBuiltinStatus, RimeError> {
    let exe = llama_server_exe_path()?;
    if !exe.exists() {
        return Err(RimeError::SettingsError(
            "尚未下载内置推理引擎 (llama-server.exe)".to_string(),
        ));
    }
    let preset = find_preset(&model_id)?;
    let model_path = ai_models_dir()?.join(preset.filename);
    if !model_path.exists() {
        return Err(RimeError::SettingsError(format!(
            "模型 {} 尚未下载",
            preset.name
        )));
    }

    stop_builtin_ai_server_best_effort();

    let mut cmd = Command::new(&exe);
    cmd.arg("-m")
        .arg(&model_path)
        .arg("--host")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(BUILTIN_SERVER_PORT.to_string())
        .arg("-c")
        .arg("2048")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    suppress_console_window(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|err| RimeError::CommandExecutionFailed(format!("启动内置模型服务失败: {err}")))?;

    // Wait briefly until the HTTP server starts accepting /health or fails fast.
    let health_url = format!("http://127.0.0.1:{BUILTIN_SERVER_PORT}/health");
    let agent = http_agent_for_url(&health_url, Duration::from_secs(1));
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(RimeError::CommandExecutionFailed(format!(
                "内置模型服务提前退出 ({status})"
            )));
        }
        if agent.get(&health_url).call().is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    if let Ok(mut guard) = server_mutex().lock() {
        *guard = Some(BuiltinServerHandle {
            model_id: preset.id.to_string(),
            child,
        });
    }

    let mut cfg = get_local_ai_config_sync().unwrap_or_default();
    cfg.enabled = true;
    cfg.endpoint = format!("http://127.0.0.1:{BUILTIN_SERVER_PORT}/v1");
    cfg.model = preset.id.to_string();
    let _ = save_local_ai_config_sync(cfg);

    get_builtin_ai_status_sync()
}

pub(crate) fn stop_builtin_ai_server_best_effort() {
    if let Ok(mut guard) = server_mutex().lock() {
        if let Some(mut handle) = guard.take() {
            let _ = handle.child.kill();
            let _ = handle.child.wait();
        }
    }
}

pub(crate) fn stop_builtin_ai_server_sync() -> Result<AiBuiltinStatus, RimeError> {
    stop_builtin_ai_server_best_effort();
    get_builtin_ai_status_sync()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_engine_binary_names() {
        assert_eq!(
            is_safe_engine_binary_name("build/bin/llama-server.exe"),
            Some("llama-server.exe".to_string())
        );
        assert_eq!(
            is_safe_engine_binary_name("ggml.dll"),
            Some("ggml.dll".to_string())
        );
        assert_eq!(is_safe_engine_binary_name("README.md"), None);
        assert_eq!(is_safe_engine_binary_name(".."), None);
    }

    #[test]
    fn preset_lookup_finds_known_models() {
        let preset = find_preset("qwen2.5-0.5b").expect("known preset");
        assert!(preset.filename.ends_with(".gguf"));
        assert!(find_preset("nonexistent").is_err());
    }
}
