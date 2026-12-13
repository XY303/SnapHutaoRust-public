//! 设置：读取、修改与重置应用配置。
//!
//! - 前端路由：`/settings`
//! - C# 原版：`SettingViewModel`

pub mod commands;
mod service;

pub use service::SettingsService;
