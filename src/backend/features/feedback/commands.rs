//! 反馈中心模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `feedback_` 前缀，前端封装见 `front/src/api/modules/feedback.js`。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::{DiagnosticsInfo, ServerStatus};
use super::service::FeedbackService;

/// 获取诊断信息。
#[tauri::command]
pub async fn feedback_get_diagnostics(service: State<'_, FeedbackService>) -> AppResult<DiagnosticsInfo> {
    service.get_diagnostics().await
}

/// 检测各服务连通性。
#[tauri::command]
pub async fn feedback_check_servers(service: State<'_, FeedbackService>) -> AppResult<Vec<ServerStatus>> {
    service.check_servers().await
}
