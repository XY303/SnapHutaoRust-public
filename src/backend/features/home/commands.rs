//! 主页模块暴露给前端的 Tauri 命令。
//!
//! 命令层只做参数转发，业务逻辑放在 service 中。
//! 命令名统一带 `home_` 前缀，前端封装见 `front/src/api/modules/home.js`。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::{Announcement, AnnouncementKind, LauncherBackground, SignInStatus};
use super::service::HomeService;

/// 获取国服米哈游启动器《原神》背景列表。
#[tauri::command]
pub async fn home_list_launcher_backgrounds(
    service: State<'_, HomeService>,
) -> AppResult<Vec<LauncherBackground>> {
    service.list_launcher_backgrounds().await
}

/// 拉取官方背景图 Data URL，供前端采样全局主题色。
#[tauri::command]
pub async fn home_fetch_background_data_url(
    service: State<'_, HomeService>,
    url: String,
) -> AppResult<String> {
    service.fetch_background_data_url(url).await
}

/// 下载或复用已缓存的动态背景。
#[tauri::command]
pub async fn home_cache_background_video(
    service: State<'_, HomeService>,
    url: String,
) -> AppResult<std::path::PathBuf> {
    service.cache_background_video(&url).await
}

/// 获取公告列表，`kind` 为空时返回全部。
#[tauri::command]
pub async fn home_list_announcements(service: State<'_, HomeService>, kind: Option<AnnouncementKind>) -> AppResult<Vec<Announcement>> {
    service.list_announcements(kind).await
}

/// 获取指定角色本月签到状态。
#[tauri::command]
pub async fn home_get_sign_in_status(
    service: State<'_, HomeService>,
    uid: String,
    automatic: Option<bool>,
) -> AppResult<SignInStatus> {
    service.get_sign_in_status(uid, automatic.unwrap_or(false)).await
}

/// 执行今日签到。
#[tauri::command]
pub async fn home_sign_in(
    service: State<'_, HomeService>,
    uid: String,
    automatic: Option<bool>,
) -> AppResult<SignInStatus> {
    service.sign_in(uid, automatic.unwrap_or(false)).await
}

/// 补签。
#[tauri::command]
pub async fn home_resign(service: State<'_, HomeService>, uid: String) -> AppResult<SignInStatus> {
    service.resign(uid).await
}
