//! 祈愿记录：祈愿记录获取、统计与 UIGF 导入导出。
//!
//! - 前端路由：`/gacha-log`
//! - C# 原版：`GachaLogViewModel`

pub mod commands;
pub mod model;
mod service;

pub use service::GachaLogService;

pub(super) use service::local_icons;
