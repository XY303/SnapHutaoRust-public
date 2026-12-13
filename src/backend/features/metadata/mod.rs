//! 元数据：静态元数据（角色、武器、材料、成就等）的下载、校验与读取，图鉴和养成等模块依赖它。
//!
//! - C# 原版：`MetadataService`

pub mod commands;
pub mod model;
mod service;

pub use service::MetadataService;
