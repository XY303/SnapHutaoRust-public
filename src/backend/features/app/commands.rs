//! 应用模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `app_` 前缀，前端封装见 `front/src/api/modules/app.js`。

use tauri::State;

use crate::backend::core::AppResult;
use crate::backend::core::tasks::TaskSnapshot;

use super::model::{AppInfo, CacheStats};
use super::service::AppService;

/// 获取应用名称、版本与数据目录。
#[tauri::command]
pub async fn app_get_info(service: State<'_, AppService>) -> AppResult<AppInfo> {
    service.get_info().await
}

/// 获取最近的后台任务。
#[tauri::command]
pub async fn app_list_tasks(service: State<'_, AppService>) -> AppResult<Vec<TaskSnapshot>> {
    service.list_tasks().await
}

/// 新建 WebView 窗口打开外部网址。
#[tauri::command]
pub async fn app_open_external_webview(
    service: State<'_, AppService>,
    url: String,
    title: Option<String>,
    label: Option<String>,
) -> AppResult<()> {
    service.open_external_webview(url, title, label).await
}

/// 获取本地缓存图像 Data URL。
#[tauri::command]
pub async fn app_get_cached_image(
    service: State<'_, AppService>,
    url: String,
) -> AppResult<String> {
    service.get_cached_image(url).await
}

/// 统计本地图像与元数据缓存大小。
#[tauri::command]
pub async fn app_get_cache_stats(service: State<'_, AppService>) -> AppResult<CacheStats> {
    service.get_cache_stats().await
}

/// 清理所有本地图像与元数据缓存。
#[tauri::command]
pub async fn app_clear_cache(service: State<'_, AppService>) -> AppResult<CacheStats> {
    service.clear_cache().await
}
