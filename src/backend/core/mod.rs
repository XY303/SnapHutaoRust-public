//! 基础设施层：错误、配置、路径、HTTP、事件、后台任务。
//!
//! 这一层不包含任何业务逻辑，feature 模块只通过 [`CoreContext`] 使用它。

pub mod config;
pub mod context;
pub mod data;
pub mod elevation;
pub mod error;
pub mod events;
pub mod hoyolab;
pub mod http;
pub mod image_cache;
pub mod macros;
pub mod paths;
pub mod store;
pub mod tasks;

pub use context::CoreContext;
pub use error::{AppError, AppResult};
