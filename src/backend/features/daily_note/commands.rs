//! 实时便笺模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `daily_note_` 前缀，前端封装见 `front/src/api/modules/dailyNote.js`。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::{DailyNote, NotifyOptions};
use super::service::DailyNoteService;

/// 列出已添加的便笺。
#[tauri::command]
pub async fn daily_note_list(service: State<'_, DailyNoteService>) -> AppResult<Vec<DailyNote>> {
    service.list().await
}

/// 添加角色便笺。
#[tauri::command]
pub async fn daily_note_add(service: State<'_, DailyNoteService>, uid: String) -> AppResult<DailyNote> {
    service.add(uid).await
}

/// 移除角色便笺。
#[tauri::command]
pub async fn daily_note_remove(service: State<'_, DailyNoteService>, uid: String) -> AppResult<()> {
    service.remove(uid).await
}

/// 刷新便笺，`uid` 为空时刷新全部。
#[tauri::command]
pub async fn daily_note_refresh(service: State<'_, DailyNoteService>, uid: Option<String>) -> AppResult<Vec<DailyNote>> {
    service.refresh(uid).await
}

/// 读取提醒设置。
#[tauri::command]
pub async fn daily_note_get_notify_options(service: State<'_, DailyNoteService>) -> AppResult<NotifyOptions> {
    service.get_notify_options().await
}

/// 保存提醒设置。
#[tauri::command]
pub async fn daily_note_save_notify_options(service: State<'_, DailyNoteService>, options: NotifyOptions) -> AppResult<()> {
    service.save_notify_options(options).await
}
