//! 后端 → 前端事件。
//!
//! 事件名集中定义在 [`names`]，前端对应常量在 `front/src/api/events.js`，
//! 两边修改时需同步。

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// 事件名常量。
pub mod names {
    /// 后台任务状态变化，载荷为 `TaskSnapshot`。
    pub const TASK_UPDATED: &str = "task://updated";
    /// 应用配置被修改，载荷为 `AppConfig`。
    pub const CONFIG_CHANGED: &str = "config://changed";
    /// 游戏进程状态变化，载荷由 `launch_game` 模块定义。
    pub const GAME_STATUS_CHANGED: &str = "game://status-changed";
    /// Island 注入或运行期错误，载荷由 `launch_game::island` 定义。
    pub const ISLAND_ERROR: &str = "game://island-error";
    /// Island 连接状态变化，载荷由 `launch_game::island` 定义。
    pub const ISLAND_STATUS_CHANGED: &str = "game://island-status";
}

/// 广播事件给所有窗口。发送失败只记录日志，不打断业务流程。
pub fn emit<P: Serialize + Clone>(app: &AppHandle, event: &str, payload: P) {
    if let Err(err) = app.emit(event, payload) {
        log::warn!("发送事件 {event} 失败：{err}");
    }
}
