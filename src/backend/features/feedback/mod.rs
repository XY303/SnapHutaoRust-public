//! 反馈中心：运行环境诊断与服务器状态检测。
//!
//! - 前端路由：`/feedback`
//! - C# 原版：`FeedbackViewModel`

pub mod commands;
pub mod model;
mod service;

pub use service::FeedbackService;
