//! 启动游戏：游戏路径检测、启动参数与进程管理。
//!
//! - 前端路由：`/launch-game`
//! - C# 原版：`LaunchGameViewModel`

mod auth_ticket;
mod conversion;
mod conversion_fs;
mod conversion_metadata;
pub mod conversion_progress;
pub use conversion::package;
mod everything;
mod game_download;
pub mod island;
mod locator;
pub mod model;
mod service;

pub use locator::detect_game_exe_path;
pub use service::LaunchGameService;
