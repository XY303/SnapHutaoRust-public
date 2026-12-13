//! 我的角色模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `avatar_property_` 前缀，前端封装见 `front/src/api/modules/avatarProperty.js`。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::{AvatarSummary, AvatarDetail};
use super::service::AvatarPropertyService;

/// 列出本地缓存的角色。
#[tauri::command]
pub async fn avatar_property_list(service: State<'_, AvatarPropertyService>, uid: String) -> AppResult<Vec<AvatarSummary>> {
    service.list(uid).await
}

/// 从远端刷新角色数据。
#[tauri::command]
pub async fn avatar_property_refresh(service: State<'_, AvatarPropertyService>, uid: String) -> AppResult<Vec<AvatarSummary>> {
    service.refresh(uid).await
}

/// 获取角色详情。
#[tauri::command]
pub async fn avatar_property_get_detail(service: State<'_, AvatarPropertyService>, uid: String, avatar_id: u32) -> AppResult<AvatarDetail> {
    service.get_detail(uid, avatar_id).await
}
