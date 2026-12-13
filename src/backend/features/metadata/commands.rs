//! 元数据模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `metadata_` 前缀，前端封装见 `front/src/api/modules/metadata.js`。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::MetadataStatus;
use super::service::MetadataService;

/// 获取本地元数据状态。
#[tauri::command]
pub async fn metadata_get_status(service: State<'_, MetadataService>) -> AppResult<MetadataStatus> {
    service.get_status().await
}

/// 在后台同步元数据，返回后台任务 ID。
#[tauri::command]
pub async fn metadata_sync(service: State<'_, MetadataService>) -> AppResult<u64> {
    service.sync().await
}
