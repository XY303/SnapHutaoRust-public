//! 应用：应用信息与后台任务查询。
//!
//! - C# 原版：`App / MainViewModel`

pub mod commands;
pub mod model;
mod service;

pub use service::AppService;
