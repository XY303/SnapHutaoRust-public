//! 后端 → 前端事件。
//!
//! 业务线程通过非阻塞通道通知 GPUI 主线程，不持有窗口引用。
use serde::Serialize;
use serde_json::Value;

pub type Event = (&'static str, Value);
pub type EventBus = async_channel::Sender<Event>;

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

pub fn emit<P: Serialize>(bus: &EventBus, event: &'static str, payload: P) {
    match serde_json::to_value(payload) {
        Ok(value) => {
            let _ = bus.try_send((event, value));
        }
        Err(err) => log::warn!("发送事件 {event} 失败：{err}"),
    }
}
