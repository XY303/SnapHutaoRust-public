//! 主页：游戏公告、米游社签到等主页卡片数据。
//!
//! - 前端路由：`/`
//! - C# 原版：`AnnouncementViewModel`

pub mod commands;
pub mod model;
mod service;

pub use service::HomeService;
