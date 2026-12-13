//! 祈愿记录模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `gacha_log_` 前缀，前端封装见 `front/src/api/modules/gachaLog.js`。

use tauri::ipc::Channel;
use tauri::State;

use crate::backend::core::AppResult;

use super::model::{
    GachaArchive, GachaItem, GachaRefreshProgress, GachaStatistics, RefreshMode,
};
use super::service::GachaLogService;

/// 列出祈愿档案。
#[tauri::command]
pub async fn gacha_log_list_archives(service: State<'_, GachaLogService>) -> AppResult<Vec<GachaArchive>> {
    service.list_archives().await
}

/// 获取档案统计。
#[tauri::command]
pub async fn gacha_log_get_statistics(service: State<'_, GachaLogService>, uid: String) -> AppResult<GachaStatistics> {
    service.get_statistics(uid).await
}

/// 列出祈愿记录，`gacha_type` 为空时返回全部。
#[tauri::command]
pub async fn gacha_log_list_items(service: State<'_, GachaLogService>, uid: String, gacha_type: Option<u32>) -> AppResult<Vec<GachaItem>> {
    service.list_items(uid, gacha_type).await
}

/// 刷新祈愿记录，`url` 仅在手动模式下使用，`full` 为 true 时执行全量刷新（不提前命中已有记录中止）。
#[tauri::command]
pub async fn gacha_log_refresh(
    service: State<'_, GachaLogService>,
    mode: RefreshMode,
    url: Option<String>,
    full: Option<bool>,
    on_progress: Channel<GachaRefreshProgress>,
) -> AppResult<GachaArchive> {
    service
        .refresh(mode, url, full.unwrap_or(false), |progress| {
            let _ = on_progress.send(progress);
        })
        .await
}

/// 从 UIGF 文件导入。
#[tauri::command]
pub async fn gacha_log_import_uigf(service: State<'_, GachaLogService>, path: String) -> AppResult<Vec<GachaArchive>> {
    service.import_uigf(path).await
}

/// 导出为 UIGF 文件。
#[tauri::command]
pub async fn gacha_log_export_uigf(service: State<'_, GachaLogService>, uids: Vec<String>, path: String) -> AppResult<()> {
    service.export_uigf(uids, path).await
}

/// 删除档案。
#[tauri::command]
pub async fn gacha_log_remove_archive(service: State<'_, GachaLogService>, uid: String) -> AppResult<()> {
    service.remove_archive(uid).await
}
