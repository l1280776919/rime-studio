use crate::backend::{
    ai_analyze_habits_sync, ai_explain_diagnostic_sync, ai_extract_phrases_sync,
    delete_ai_model_sync, download_ai_engine_sync, download_ai_model_sync, get_ai_lua_status_sync,
    get_builtin_ai_status_sync, get_local_ai_config_sync, install_ai_lua_extension_sync,
    save_local_ai_config_sync, start_builtin_ai_server_sync, stop_builtin_ai_server_sync,
    test_local_ai_connection_sync, uninstall_ai_lua_extension_sync,
};
use crate::commands::run_blocking;
use crate::{
    AiBuiltinStatus, AiConnectionStatus, AiExtractedPhrase, AiHabitRecommendation,
    AiLuaExtensionStatus, LocalAiConfig, RimeError,
};
use tauri::AppHandle;

#[tauri::command]
pub(crate) async fn get_local_ai_config() -> Result<LocalAiConfig, RimeError> {
    run_blocking(get_local_ai_config_sync).await
}

#[tauri::command]
pub(crate) async fn save_local_ai_config(
    config: LocalAiConfig,
) -> Result<LocalAiConfig, RimeError> {
    run_blocking(move || save_local_ai_config_sync(config)).await
}

#[tauri::command]
pub(crate) async fn test_local_ai_connection(
    config: LocalAiConfig,
) -> Result<AiConnectionStatus, RimeError> {
    run_blocking(move || test_local_ai_connection_sync(config)).await
}

#[tauri::command]
pub(crate) async fn ai_extract_phrases(
    raw_text: String,
) -> Result<Vec<AiExtractedPhrase>, RimeError> {
    run_blocking(move || ai_extract_phrases_sync(raw_text)).await
}

#[tauri::command]
pub(crate) async fn ai_analyze_habits(
    sample_text: String,
) -> Result<AiHabitRecommendation, RimeError> {
    run_blocking(move || ai_analyze_habits_sync(sample_text)).await
}

#[tauri::command]
pub(crate) async fn ai_explain_diagnostic(error_text: String) -> Result<String, RimeError> {
    run_blocking(move || ai_explain_diagnostic_sync(error_text)).await
}

#[tauri::command]
pub(crate) async fn get_ai_lua_status() -> Result<AiLuaExtensionStatus, RimeError> {
    run_blocking(get_ai_lua_status_sync).await
}

#[tauri::command]
pub(crate) async fn install_ai_lua_extension() -> Result<AiLuaExtensionStatus, RimeError> {
    run_blocking(install_ai_lua_extension_sync).await
}

#[tauri::command]
pub(crate) async fn uninstall_ai_lua_extension() -> Result<AiLuaExtensionStatus, RimeError> {
    run_blocking(uninstall_ai_lua_extension_sync).await
}

#[tauri::command]
pub(crate) async fn get_builtin_ai_status() -> Result<AiBuiltinStatus, RimeError> {
    run_blocking(get_builtin_ai_status_sync).await
}

#[tauri::command]
pub(crate) async fn download_ai_engine(app: AppHandle) -> Result<AiBuiltinStatus, RimeError> {
    run_blocking(move || download_ai_engine_sync(Some(app))).await
}

#[tauri::command]
pub(crate) async fn download_ai_model(
    app: AppHandle,
    model_id: String,
) -> Result<AiBuiltinStatus, RimeError> {
    run_blocking(move || download_ai_model_sync(Some(app), model_id)).await
}

#[tauri::command]
pub(crate) async fn delete_ai_model(model_id: String) -> Result<AiBuiltinStatus, RimeError> {
    run_blocking(move || delete_ai_model_sync(model_id)).await
}

#[tauri::command]
pub(crate) async fn start_builtin_ai_server(
    model_id: String,
) -> Result<AiBuiltinStatus, RimeError> {
    run_blocking(move || start_builtin_ai_server_sync(model_id)).await
}

#[tauri::command]
pub(crate) async fn stop_builtin_ai_server() -> Result<AiBuiltinStatus, RimeError> {
    run_blocking(stop_builtin_ai_server_sync).await
}
