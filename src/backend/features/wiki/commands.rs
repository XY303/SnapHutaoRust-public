//! 图鉴模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `wiki_` 前缀，前端封装见 `front/src/api/modules/wiki.js`。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::{WikiAvatar, WikiAvatarDetail, WikiWeapon, WikiWeaponDetail, WikiMonster};
use super::service::WikiService;

/// 列出全部角色。
#[tauri::command]
pub async fn wiki_list_avatars(service: State<'_, WikiService>) -> AppResult<Vec<WikiAvatar>> {
    service.list_avatars().await
}

/// 获取角色详情。
#[tauri::command]
pub async fn wiki_get_avatar(service: State<'_, WikiService>, avatar_id: u32) -> AppResult<WikiAvatarDetail> {
    service.get_avatar(avatar_id).await
}

/// 列出全部武器。
#[tauri::command]
pub async fn wiki_list_weapons(service: State<'_, WikiService>) -> AppResult<Vec<WikiWeapon>> {
    service.list_weapons().await
}

/// 获取武器详情。
#[tauri::command]
pub async fn wiki_get_weapon(service: State<'_, WikiService>, weapon_id: u32) -> AppResult<WikiWeaponDetail> {
    service.get_weapon(weapon_id).await
}

/// 列出全部怪物。
#[tauri::command]
pub async fn wiki_list_monsters(service: State<'_, WikiService>) -> AppResult<Vec<WikiMonster>> {
    service.list_monsters().await
}
