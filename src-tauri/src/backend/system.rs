use crate::backend::*;
use crate::*;
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

static DEPLOY_LOCK: Mutex<()> = Mutex::new(());

static CANCEL_DEPLOY: AtomicBool = AtomicBool::new(false);

pub(crate) fn request_cancel_deploy() {
    CANCEL_DEPLOY.store(true, Ordering::SeqCst);
}

fn emit_deploy_progress(app: Option<&AppHandle>, stage: &str, log: &str, started: Instant) {
    let Some(app) = app else {
        return;
    };
    let _ = app.emit(
        "deploy-progress",
        DeployProgress {
            stage: stage.to_string(),
            log: log.to_string(),
            elapsed_ms: started.elapsed().as_millis() as u64,
        },
    );
}

fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let child = entry.path();
            if entry
                .file_type()
                .map(|kind| kind.is_symlink())
                .unwrap_or(true)
            {
                return 0;
            }
            if child.is_dir() {
                directory_size(&child)
            } else {
                entry.metadata().map(|meta| meta.len()).unwrap_or(0)
            }
        })
        .sum()
}

pub(crate) fn list_user_dicts(user_dir: &Path) -> Vec<UserDictInfo> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(user_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if !name.ends_with(".userdb") {
            continue;
        }
        let modified = file_mtime(&path)
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs());
        out.push(UserDictInfo {
            name: name.to_string(),
            path: path.display().to_string(),
            size_bytes: directory_size(&path),
            modified,
        });
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    out
}

pub(crate) fn open_in_explorer(path: &Path) -> Result<(), RimeError> {
    if !path.exists() {
        return Err(RimeError::FileOperationError(format!(
            "路径不存在: {}",
            path.display()
        )));
    }

    Command::new("explorer")
        .arg(path)
        .spawn()
        .map_err(|err| RimeError::CommandExecutionFailed(format!("打开资源管理器失败: {err}")))?;
    Ok(())
}

pub(crate) fn reveal_in_explorer(path: &Path) -> Result<(), RimeError> {
    if !path.exists() {
        return Err(RimeError::FileOperationError(format!(
            "路径不存在: {}",
            path.display()
        )));
    }

    Command::new("explorer")
        .arg("/select,")
        .arg(path)
        .spawn()
        .map_err(|err| RimeError::CommandExecutionFailed(format!("打开资源管理器失败: {err}")))?;
    Ok(())
}

pub(crate) fn run_command(mut command: Command) -> Result<(bool, String), RimeError> {
    let output = suppress_console_window(&mut command)
        .output()
        .map_err(|err| RimeError::CommandExecutionFailed(format!("运行命令失败: {err}")))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let log = format!("{stdout}{stderr}");

    Ok((output.status.success(), log))
}

pub(crate) fn ensure_plum(plum_dir: &Path) -> Result<String, RimeError> {
    let git = locate_git().ok_or_else(|| {
        RimeError::CommandExecutionFailed("安装 rime-ice 需要 Git，但未找到".to_string())
    })?;

    let proxy_envs = get_proxy_env_vars();
    let mut log = String::new();
    if plum_dir.join(".git").exists() {
        let mut command = Command::new(&git);
        command.arg("-C").arg(plum_dir).arg("pull").arg("--ff-only");
        for (key, value) in &proxy_envs {
            command.env(key, value);
        }
        let (success, command_log) = run_command(command)?;
        log.push_str(&command_log);
        if !success {
            return Err(RimeError::CommandExecutionFailed(format!(
                "更新 plum 失败:\n{log}"
            )));
        }
    } else {
        if let Some(parent) = plum_dir.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                RimeError::FileOperationError(format!("创建应用数据目录失败: {err}"))
            })?;
        }

        let mut command = Command::new(&git);
        command
            .arg("clone")
            .arg("--depth")
            .arg("1")
            .arg("https://github.com/rime/plum.git")
            .arg(plum_dir);
        for (key, value) in &proxy_envs {
            command.env(key, value);
        }
        let (success, command_log) = run_command(command)?;
        log.push_str(&command_log);
        if !success {
            return Err(RimeError::CommandExecutionFailed(format!(
                "克隆 plum 失败:\n{log}"
            )));
        }
    }

    Ok(log)
}

fn file_mtime(path: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
}

const LOG_MAX_BYTES: usize = 8_000;
const LOG_MAX_LINES: usize = 80;

fn read_log_tail(mut file: impl Read + Seek) -> io::Result<String> {
    // Allow for CRLF normalization, a trailing newline and a partial UTF-8
    // character at the seek position. The log can keep growing during a read.
    let read_limit = (LOG_MAX_BYTES + LOG_MAX_LINES + 4) as u64;
    let length = file.seek(SeekFrom::End(0))?;
    let start = length.saturating_sub(read_limit);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(length - start).read_to_end(&mut bytes)?;
    let contents = String::from_utf8_lossy(&bytes);
    let mut tail: Vec<_> = contents.lines().rev().take(LOG_MAX_LINES).collect();
    tail.reverse();
    Ok(tail.join("\n"))
}

fn limit_log_bytes(log: String) -> String {
    if log.len() <= LOG_MAX_BYTES {
        return log;
    }
    let mut start = log.len() - LOG_MAX_BYTES;
    while !log.is_char_boundary(start) {
        start += 1;
    }
    log[start..].to_string()
}

fn collect_weasel_logs(user_dir: &Path) -> String {
    let mut candidates = vec![
        user_dir.join("rime.log"),
        user_dir.join("weasel.log"),
        user_dir.join("build").join("rime.log"),
    ];
    if let Ok(tmp) = env::var("TEMP").or_else(|_| env::var("TMP")) {
        if let Ok(entries) = fs::read_dir(tmp) {
            let mut temp_logs: Vec<(std::time::SystemTime, PathBuf)> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    let name = path
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.contains("rime")
                        && (name.ends_with(".log") || name.ends_with(".txt"))
                        && path.is_file()
                })
                .filter_map(|path| file_mtime(&path).map(|mtime| (mtime, path)))
                .collect();
            temp_logs.sort_by_key(|left| std::cmp::Reverse(left.0));
            candidates.extend(temp_logs.into_iter().take(3).map(|(_, path)| path));
        }
    }

    let mut chunks = Vec::new();
    for path in candidates {
        let Ok(tail) = fs::File::open(&path).and_then(read_log_tail) else {
            continue;
        };
        if tail.trim().is_empty() {
            continue;
        }
        chunks.push(format!("# {}\n{tail}", path.display()));
    }

    limit_log_bytes(chunks.join("\n\n"))
}

fn diagnose_yaml_files(user_dir: &Path, hints: &mut Vec<String>) {
    let (issues, _) = inspect_config_diagnostics(user_dir);
    for issue in issues {
        let location = issue
            .line
            .map(|line| format!("第 {line} 行，第 {} 列", issue.column.unwrap_or(1)))
            .unwrap_or_default();
        hints.push(format!("{} {location}: {}", issue.filename, issue.message));
    }
}

pub(crate) fn deploy_rime_internal(app: Option<&AppHandle>) -> Result<DeployResult, RimeError> {
    let _guard = DEPLOY_LOCK.try_lock().map_err(|_| {
        RimeError::CommandExecutionFailed("已有部署正在进行，请等待完成".to_string())
    })?;
    CANCEL_DEPLOY.store(false, Ordering::SeqCst);
    let started = Instant::now();
    let mut hints = Vec::new();
    let deployer_path = match locate_deployer() {
        Some(path) => path,
        None => {
            return Ok(DeployResult {
                success: false,
                message: "未找到 WeaselDeployer.exe".to_string(),
                log: String::new(),
                hints: vec![
                    "请先安装小狼毫输入法".to_string(),
                    "安装完成后回到概览页重新扫描环境".to_string(),
                ],
                duration_ms: started.elapsed().as_millis() as u64,
            });
        }
    };

    let user_dir = rime_user_dir()?;
    if !user_dir.exists() {
        hints.push("Rime 用户目录不存在，部署器可能没有可编译的配置".to_string());
    }
    diagnose_yaml_files(&user_dir, &mut hints);

    let build_weasel = user_dir.join("build").join("weasel.yaml");
    let build_default = user_dir.join("build").join("default.yaml");
    let before_weasel = file_mtime(&build_weasel);
    let before_default = file_mtime(&build_default);

    let mut command = Command::new(&deployer_path);
    command
        .arg("/deploy")
        .current_dir(
            deployer_path
                .parent()
                .ok_or_else(|| RimeError::DeployerNotFound("部署器路径异常".to_string()))?,
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    suppress_console_window(&mut command);

    log::info!("Starting WeaselDeployer: {}", deployer_path.display());
    emit_deploy_progress(app, "正在启动 WeaselDeployer...", "", started);
    let mut child = command
        .spawn()
        .map_err(|err| RimeError::CommandExecutionFailed(format!("运行部署器失败: {err}")))?;

    let timeout = Duration::from_secs(90);
    let mut last_emit = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                let log = collect_weasel_logs(&user_dir);
                emit_deploy_progress(app, "部署超时", &log, started);
                return Ok(DeployResult {
                    success: false,
                    message: "部署超时（90 秒），已尝试结束部署器".to_string(),
                    log,
                    hints: vec![
                        "请手动运行「开始菜单 → 小狼毫输入法 → 重新部署」".to_string(),
                        "如果弹出 UAC 或部署窗口，请在窗口内确认".to_string(),
                    ],
                    duration_ms: started.elapsed().as_millis() as u64,
                });
            }
            Ok(None) => {
                if CANCEL_DEPLOY.swap(false, Ordering::SeqCst) {
                    let _ = child.kill();
                    let _ = child.wait();
                    let log = collect_weasel_logs(&user_dir);
                    emit_deploy_progress(app, "已取消部署", &log, started);
                    return Ok(DeployResult {
                        success: false,
                        message: "已取消部署".to_string(),
                        log,
                        hints: vec!["部署已被用户取消".to_string()],
                        duration_ms: started.elapsed().as_millis() as u64,
                    });
                }
                if last_emit.elapsed() >= Duration::from_secs(1) {
                    let log = collect_weasel_logs(&user_dir);
                    emit_deploy_progress(app, "正在部署小狼毫...", &log, started);
                    last_emit = Instant::now();
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err(err) => {
                return Err(RimeError::CommandExecutionFailed(format!(
                    "等待部署器失败: {err}"
                )));
            }
        }
    };

    let log = collect_weasel_logs(&user_dir);
    let success = status.success();
    if success && before_weasel == file_mtime(&build_weasel) && build_weasel.exists() {
        hints.push(
            "build/weasel.yaml 修改时间未变化。若刚改过主题，请再部署一次或检查 YAML。".to_string(),
        );
    }
    if success && before_default == file_mtime(&build_default) && !build_default.exists() {
        hints.push("build/default.yaml 不存在，方案可能没有成功编译。".to_string());
    }
    if !success {
        hints.push(format!(
            "部署器退出码: {}",
            status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "未知".to_string())
        ));
        hints.push("常见原因：YAML 语法错误、方案文件缺失，或部署窗口被取消。".to_string());
    }

    let duration_ms = started.elapsed().as_millis() as u64;
    let message = if !success {
        "部署失败".to_string()
    } else if hints.iter().any(|hint| hint.contains("语法错误")) {
        "部署器已退出，但配置仍有问题".to_string()
    } else {
        format!("部署完成（{duration_ms} ms），候选窗应已更新")
    };

    log::info!("Weasel deploy finished: success={success}, {message}");

    Ok(DeployResult {
        success,
        message,
        log,
        hints,
        duration_ms,
    })
}

pub(crate) fn scan_rime_environment_sync() -> Result<RimeEnvironment, RimeError> {
    let user_dir = rime_user_dir()?;
    let build_dir = user_dir.join("build");
    let plum_dir = app_data_dir()?.join("plum");
    let default = YamlConfig::inspect(&read_to_string(&user_dir.join("default.custom.yaml")));
    let weasel = YamlConfig::inspect(&read_to_string(&user_dir.join("weasel.custom.yaml")));
    let git_path = locate_git();
    let bash_path = locate_git_bash();
    let sync_dir = read_sync_settings(&user_dir)
        .map(|settings| PathBuf::from(settings.resolved_sync_dir))
        .unwrap_or_else(|_| user_dir.join("sync"));

    Ok(RimeEnvironment {
        user_dir: user_dir.display().to_string(),
        build_dir: build_dir.display().to_string(),
        deployer_path: locate_deployer().map(|path| path.display().to_string()),
        plum_dir: plum_dir.display().to_string(),
        git_available: git_path.is_some(),
        bash_available: bash_path.is_some(),
        git_path: git_path.map(|path| path.display().to_string()),
        bash_path: bash_path.map(|path| path.display().to_string()),
        active_schema: default.schemas().into_iter().next(),
        page_size: default.number("menu/page_size"),
        theme_name: Some(current_theme_name(&weasel)),
        font_point: Some(weasel.number("style/font_point").unwrap_or(11)),
        label_font_point: Some(weasel.number("style/label_font_point").unwrap_or(10)),
        custom_files: [
            "default.custom.yaml",
            "rime_ice.custom.yaml",
            "weasel.custom.yaml",
            "custom_phrase.txt",
            "rime_ice.schema.yaml",
            "rime_ice.dict.yaml",
            "rime_ice_ext.dict.yaml",
            "sogou_ext.dict.yaml",
        ]
        .into_iter()
        .map(|name| file_status(&user_dir, name))
        .collect(),
        sogou_health: None,
        user_dicts: list_user_dicts(&user_dir),
        sync_dir: FileStatus {
            name: "sync".to_string(),
            ..file_status(&sync_dir, "")
        },
    })
}

pub(crate) fn scan_dictionary_health_sync() -> Result<Option<DictHealth>, RimeError> {
    let path = rime_user_dir()?.join("sogou_ext.dict.yaml");
    Ok(analyze_dict_health(&path))
}

pub(crate) fn deploy_rime_sync(app: Option<AppHandle>) -> Result<DeployResult, RimeError> {
    deploy_rime_internal(app.as_ref())
}

pub(crate) fn install_rime_ice_sync(recipe: Option<String>) -> Result<InstallResult, RimeError> {
    let bash = locate_git_bash().ok_or_else(|| {
        RimeError::CommandExecutionFailed("运行 rime-install 需要 Git Bash，但未找到".to_string())
    })?;

    let recipe = recipe.unwrap_or_else(|| "iDvel/rime-ice:others/recipes/full".to_string());
    let user_dir = rime_user_dir()?;
    fs::create_dir_all(&user_dir)
        .map_err(|err| RimeError::FileOperationError(format!("创建 Rime 目录失败: {err}")))?;
    let backup_dir = backup_user_config(&user_dir, BackupKind::BeforeInstall)?;
    let backup_dir_display = backup_dir.display().to_string();
    let plum_dir = app_data_dir()?.join("plum");

    let mut log = String::new();
    log.push_str("已创建安装前备份: ");
    log.push_str(&backup_dir_display);
    log.push('\n');
    log.push_str("正在准备 plum...\n");
    log.push_str(&ensure_plum(&plum_dir)?);
    log.push_str("\n正在安装方案: ");
    log.push_str(&recipe);
    log.push('\n');

    let proxy_envs = get_proxy_env_vars();
    let mut command = Command::new(&bash);
    command
        .arg("rime-install")
        .arg(&recipe)
        .current_dir(&plum_dir)
        .env("rime_dir", &user_dir);
    for (key, value) in &proxy_envs {
        command.env(key, value);
    }
    let (install_success, install_log) = run_command(command)?;
    log.push_str(&install_log);

    if !install_success {
        return Ok(InstallResult {
            success: false,
            recipe,
            backup_dir: Some(backup_dir_display.clone()),
            log,
        });
    }

    log.push_str("\n正在部署小狼毫...\n");
    match deploy_rime_internal(None) {
        Ok(result) => {
            log.push_str(&result.message);
            Ok(InstallResult {
                success: result.success,
                recipe,
                backup_dir: Some(backup_dir_display.clone()),
                log,
            })
        }
        Err(err) => {
            log.push_str(&err.to_string());
            Ok(InstallResult {
                success: false,
                recipe,
                backup_dir: Some(backup_dir_display.clone()),
                log,
            })
        }
    }
}

pub(crate) fn restart_weasel_server_sync() -> Result<String, RimeError> {
    let server_path = locate_weasel_server().ok_or_else(|| {
        RimeError::DeployerNotFound(
            "未找到 WeaselServer.exe，请确认小狼毫是否已正确安装".to_string(),
        )
    })?;

    // Terminate existing WeaselServer.exe
    #[cfg(windows)]
    {
        let mut kill_cmd = Command::new("taskkill");
        kill_cmd.args(["/F", "/IM", "WeaselServer.exe"]);
        let _ = suppress_console_window(&mut kill_cmd).output();
    }

    thread::sleep(Duration::from_millis(300));

    // Spawn WeaselServer.exe
    let mut start_cmd = Command::new(&server_path);
    suppress_console_window(&mut start_cmd);
    start_cmd.spawn().map_err(|err| {
        RimeError::CommandExecutionFailed(format!("启动 WeaselServer 失败: {err}"))
    })?;

    Ok(format!("小狼毫服务已成功重启 ({})", server_path.display()))
}

// Resolving a path must not enumerate and read every device snapshot.
fn read_sync_settings(user_dir: &Path) -> Result<RimeSyncConfig, RimeError> {
    let install_file = user_dir.join("installation.yaml");
    let content = read_optional_config(&install_file)?;
    let yaml = serde_yaml::Value::Mapping(parse_yaml_mapping(&content)?);

    let installation_id = yaml
        .get("installation_id")
        .and_then(|v| v.as_str())
        .unwrap_or("rime-desktop")
        .to_string();

    if !valid_user_relative_path(&installation_id) || installation_id.contains('/') {
        return Err(RimeError::SettingsError(
            "同步设备 ID 必须是有效的单个目录名".to_string(),
        ));
    }

    let sync_dir = yaml
        .get("sync_dir")
        .and_then(|v| v.as_str())
        .filter(|path| !path.trim().is_empty())
        .map(str::to_string);

    let resolved_sync_dir = sync_dir
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| user_dir.join("sync"));

    Ok(RimeSyncConfig {
        installation_id,
        sync_dir,
        resolved_sync_dir: resolved_sync_dir.to_string_lossy().to_string(),
        last_sync_time: None,
        snapshot_files: Vec::new(),
    })
}

pub(crate) fn ensure_sync_directory(user_dir: &Path) -> Result<PathBuf, RimeError> {
    let config = read_sync_settings(user_dir)?;
    let path = std::path::absolute(config.resolved_sync_dir)?;
    fs::create_dir_all(&path)
        .map_err(|err| RimeError::FileOperationError(format!("创建同步目录失败: {err}")))?;
    Ok(path)
}

fn snapshot_folder(config: &RimeSyncConfig) -> Result<Option<PathBuf>, RimeError> {
    let root = Path::new(&config.resolved_sync_dir);
    if !root.join(&config.installation_id).is_dir() {
        return Ok(None);
    }
    resolve_user_relative_path(root, &config.installation_id, true).map(Some)
}

fn valid_snapshot_filename(name: &str) -> bool {
    name.ends_with(".txt") && !name.contains('/') && valid_user_relative_path(name)
}

pub(crate) fn get_sync_config_sync() -> Result<RimeSyncConfig, RimeError> {
    let mut config = read_sync_settings(&rime_user_dir()?)?;
    if let Some(directory) = snapshot_folder(&config)? {
        config.snapshot_files = list_snapshots(&directory)?;
        config.last_sync_time = config.snapshot_files.first().and_then(|file| file.modified);
    }
    Ok(config)
}

fn list_snapshots(directory: &Path) -> Result<Vec<UserdbSnapshotInfo>, RimeError> {
    let mut snapshots = Vec::new();
    for entry in fs::read_dir(directory)?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !valid_snapshot_filename(&name) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let entry_count = read_snapshot_page(&entry.path(), 0, 0, None)
            .map(|page| page.total)
            .unwrap_or(0);
        snapshots.push(UserdbSnapshotInfo {
            name,
            file_size: meta.len(),
            modified,
            entry_count,
        });
    }
    snapshots.sort_by_key(|file| std::cmp::Reverse(file.modified));
    Ok(snapshots)
}

pub(crate) fn save_sync_config_sync(
    installation_id: Option<String>,
    sync_dir: Option<String>,
) -> Result<(), RimeError> {
    let _config_guard = lock_config_write()?;
    let user_dir = rime_user_dir()?;
    let install_file = user_dir.join("installation.yaml");
    let content = read_optional_config(&install_file)?;
    let mut root = serde_yaml::Value::Mapping(parse_yaml_mapping(&content)?);

    if let serde_yaml::Value::Mapping(ref mut map) = root {
        if let Some(id) = installation_id {
            let id = id.trim();
            if !valid_user_relative_path(id) || id.contains('/') {
                return Err(RimeError::SettingsError(
                    "同步设备 ID 必须是有效的单个目录名".to_string(),
                ));
            }
            if !id.is_empty() {
                map.insert(
                    serde_yaml::Value::String("installation_id".to_string()),
                    serde_yaml::Value::String(id.to_string()),
                );
            }
        }
        if let Some(dir) = sync_dir {
            let dir = dir.trim();
            if dir.is_empty() {
                map.remove(serde_yaml::Value::String("sync_dir".to_string()));
            } else {
                map.insert(
                    serde_yaml::Value::String("sync_dir".to_string()),
                    serde_yaml::Value::String(dir.to_string()),
                );
            }
        }
    }

    let serialized = serde_yaml::to_string(&root).map_err(|err| {
        RimeError::FileOperationError(format!("序列化 installation.yaml 失败: {err}"))
    })?;
    fs::create_dir_all(&user_dir)?;
    // Keep an installation.yaml snapshot before changing sync settings.
    backup_user_config(&user_dir, BackupKind::BeforeSave)?;
    write_text_file(&install_file, &serialized, "写入 installation.yaml 失败")?;

    Ok(())
}

fn sync_completion(status: std::process::ExitStatus) -> Result<String, RimeError> {
    if status.success() {
        Ok("词库同步完成".to_string())
    } else {
        Err(RimeError::CommandExecutionFailed(format!(
            "词库同步失败（状态码: {:?}）",
            status.code()
        )))
    }
}

pub(crate) fn sync_rime_sync() -> Result<String, RimeError> {
    let deployer_path = locate_deployer()
        .ok_or_else(|| RimeError::DeployerNotFound("未找到 WeaselDeployer.exe".to_string()))?;

    let mut command = Command::new(&deployer_path);
    command
        .arg("/sync")
        .current_dir(
            deployer_path
                .parent()
                .ok_or_else(|| RimeError::DeployerNotFound("部署器路径异常".to_string()))?,
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    suppress_console_window(&mut command);

    let mut child = command
        .spawn()
        .map_err(|err| RimeError::CommandExecutionFailed(format!("运行同步失败: {err}")))?;

    let timeout = Duration::from_secs(60);
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return sync_completion(status);
            }
            Ok(None) if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RimeError::CommandExecutionFailed(
                    "词库同步超时（60 秒）".to_string(),
                ));
            }
            Ok(None) => {
                thread::sleep(Duration::from_millis(200));
            }
            Err(err) => {
                return Err(RimeError::CommandExecutionFailed(format!(
                    "等待同步进程失败: {err}"
                )));
            }
        }
    }
}

pub(crate) fn list_userdb_entries_sync(
    filename: String,
    limit: usize,
    offset: usize,
    query: Option<String>,
) -> Result<UserdbEntriesResult, RimeError> {
    if !valid_snapshot_filename(&filename) {
        return Err(RimeError::ConfigNotFound("同步快照名称无效".to_string()));
    }
    let sync_cfg = read_sync_settings(&rime_user_dir()?)?;
    let target_dir = snapshot_folder(&sync_cfg)?
        .ok_or_else(|| RimeError::ConfigNotFound("设备快照目录不存在".to_string()))?;
    let target_file = resolve_user_relative_path(&target_dir, &filename, true)?;
    read_snapshot_page(&target_file, limit, offset, query.as_deref())
        .map_err(|err| RimeError::FileOperationError(format!("读取快照失败: {err}")))
}

// The table needs a total even after the page is full. Reuse the line buffer
// and only allocate entries that will be sent back to the UI.
fn read_snapshot_page(
    path: &Path,
    limit: usize,
    offset: usize,
    query: Option<&str>,
) -> io::Result<UserdbEntriesResult> {
    let mut reader = BufReader::new(fs::File::open(path)?);
    let query = query.filter(|q| !q.is_empty()).map(str::to_lowercase);
    let mut entries = Vec::new();
    let mut total = 0;
    let mut buffer = String::new();
    loop {
        buffer.clear();
        if reader.read_line(&mut buffer)? == 0 {
            break;
        }
        let line = buffer.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let on_page = total >= offset && entries.len() < limit;
        if !on_page && query.is_none() {
            total += 1;
            continue;
        }
        let mut parts = line.split('\t');
        let word = parts.next().unwrap_or_default();
        let code = parts.next().unwrap_or_default();
        if let Some(ref q) = query {
            if !word.to_lowercase().contains(q) && !code.to_lowercase().contains(q) {
                continue;
            }
        }
        total += 1;
        if on_page {
            let count = parts
                .next()
                .and_then(|raw| {
                    raw.strip_prefix("c=")
                        .unwrap_or(raw)
                        .split_whitespace()
                        .next()
                })
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            entries.push(UserdbEntry {
                word: word.to_string(),
                code: code.to_string(),
                count,
            });
        }
    }
    Ok(UserdbEntriesResult { entries, total })
}

#[cfg(test)]
mod deep_system_tests {
    use super::*;

    #[test]
    fn log_tail_limits_lines_and_keeps_complete_utf8_characters() {
        let log = format!("旧行\r\n{}最后一行\r\n", "日志\r\n".repeat(79));
        let tail = read_log_tail(io::Cursor::new(log)).expect("read log");
        assert_eq!(tail.lines().count(), LOG_MAX_LINES);
        assert!(!tail.contains("旧行"));
        assert!(!tail.contains('\r'));
        assert!(tail.ends_with("最后一行"));

        let log = format!("{}完成", "中文".repeat(10_000));
        let tail = read_log_tail(io::Cursor::new(&log)).expect("read large log");
        assert!(tail.len() < LOG_MAX_BYTES * 2);
        let result = limit_log_bytes(tail);
        assert!(log.ends_with(&result));
        assert_eq!(result.len(), LOG_MAX_BYTES / 3 * 3);
    }

    #[test]
    fn sync_directory_respects_custom_path_and_rejects_invalid_device_ids() {
        let user = env::temp_dir().join(format!("rime-sync-settings-{}", std::process::id()));
        fs::create_dir(&user).expect("create fixture");
        let installation = user.join("installation.yaml");
        let default = ensure_sync_directory(&user).expect("default directory");
        assert_eq!(default, user.join("sync"));
        assert!(default.is_dir());
        let custom = user.join("云 同步");
        let dir = serde_yaml::to_string(&custom).expect("serialize path");
        fs::write(
            &installation,
            format!("installation_id: laptop\nsync_dir: {dir}"),
        )
        .expect("custom settings");
        assert_eq!(
            ensure_sync_directory(&user).expect("custom directory"),
            custom
        );
        assert!(custom.is_dir());
        let config = read_sync_settings(&user).expect("settings");
        assert!(snapshot_folder(&config)
            .expect("no snapshots yet")
            .is_none());
        fs::create_dir(custom.join("laptop")).expect("device folder");
        assert_eq!(
            snapshot_folder(&config).expect("snapshots"),
            Some(fs::canonicalize(custom.join("laptop")).expect("canonical path"))
        );
        fs::write(&installation, "sync_dir: ''\n").expect("empty path");
        assert_eq!(
            ensure_sync_directory(&user).expect("empty path fallback"),
            default
        );
        fs::write(&installation, "installation_id: ../other\n").expect("invalid settings");
        assert!(read_sync_settings(&user).is_err());
        for invalid in [
            "../file.txt",
            "nested/file.txt",
            r"nested\file.txt",
            "file.yaml",
            "NUL.txt",
        ] {
            assert!(!valid_snapshot_filename(invalid));
        }
        fs::remove_dir_all(user).expect("cleanup");
    }

    #[test]
    fn snapshot_summary_and_paginated_search_share_the_same_rows() {
        let dir = env::temp_dir().join(format!("rime-sync-page-{}", std::process::id()));
        fs::create_dir(&dir).expect("create fixture");
        let file = dir.join("luna.userdb.txt");
        fs::write(
            &file,
            concat!(
                "\u{feff}# Rime\r\n   # header\n  \n",
                "Rime\trm\tc=8 d=0.3 t=1\r\n",
                "词语\tci yu\t2\n",
                "输入法\trImE\t7 extra\n",
                "RIME工具\trmgj\tinvalid\n",
                "无编码",
            ),
        )
        .expect("write snapshot");
        fs::write(dir.join("ignored.yaml"), "ignored").expect("non snapshot");
        fs::create_dir(dir.join("folder.txt")).expect("not a file");
        let files = list_snapshots(&dir).expect("summary");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].entry_count, 5);
        let all = read_snapshot_page(&file, 10, 0, None).expect("all entries");
        assert_eq!(all.total, files[0].entry_count);
        assert_eq!(all.entries[0].word, "Rime");
        assert_eq!(all.entries[0].count, 8);
        assert_eq!(all.entries[3].count, 1);
        assert_eq!(all.entries[4].code, "");

        let page = read_snapshot_page(&file, 1, 1, Some("RiMe")).expect("filtered page");
        assert_eq!(page.total, 3);
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].word, "输入法");
        assert_eq!(page.entries[0].count, 7);
        let past = read_snapshot_page(&file, usize::MAX, usize::MAX, Some("")).expect("past end");
        assert_eq!(past.total, all.total);
        assert!(past.entries.is_empty());
        let count = read_snapshot_page(&file, 0, 0, Some("词")).expect("filtered count");
        assert_eq!(count.total, 1);
        assert!(count.entries.is_empty());

        fs::write(&file, "大词库\tda ci ku\t3\n".repeat(20_000)).expect("large fixture");
        let last = read_snapshot_page(&file, 50, 19_999, None).expect("last page");
        assert_eq!(last.total, 20_000);
        assert_eq!(last.entries.len(), 1);
        fs::write(&file, b"first\n\xff").expect("malformed snapshot");
        assert!(read_snapshot_page(&file, 1, 0, None).is_err());
        fs::remove_dir_all(dir).expect("cleanup");
    }

    #[test]
    fn failed_sync_process_is_an_error_and_success_is_reported() {
        for code in [0, 7] {
            #[cfg(windows)]
            let status = Command::new("cmd")
                .args(["/C", &format!("exit {code}")])
                .status()
                .expect("run fixture");
            #[cfg(not(windows))]
            let status = Command::new("sh")
                .args(["-c", &format!("exit {code}")])
                .status()
                .expect("run fixture");
            assert_eq!(sync_completion(status).is_ok(), code == 0);
        }
    }

    #[test]
    fn second_deploy_is_rejected_without_resetting_cancellation() {
        let _guard = DEPLOY_LOCK.lock().expect("hold deployment lock");
        request_cancel_deploy();
        assert!(deploy_rime_internal(None).is_err());
        assert!(CANCEL_DEPLOY.swap(false, Ordering::SeqCst));
    }
}
