//! 设置模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `settings_` 前缀，前端封装见 `front/src/api/modules/settings.js`。

use tauri::State;

use crate::backend::core::AppResult;
use crate::backend::core::config::AppConfig;

use super::service::SettingsService;

/// 获取当前配置。
#[tauri::command]
pub async fn settings_get(service: State<'_, SettingsService>) -> AppResult<AppConfig> {
    service.get().await
}

/// 整体保存配置并返回保存后的结果。
#[tauri::command]
pub async fn settings_update(service: State<'_, SettingsService>, config: AppConfig) -> AppResult<AppConfig> {
    service.update(config).await
}

/// 恢复默认配置。
#[tauri::command]
pub async fn settings_reset(service: State<'_, SettingsService>) -> AppResult<AppConfig> {
    service.reset().await
}
