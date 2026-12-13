//! 应用模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 应用基本信息。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub data_dir: String,
    pub cache_dir: String,
    pub log_dir: String,
    /// 是否为 debug 构建
    pub debug: bool,
}

/// 本地缓存占用统计。
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub image_bytes: u64,
    pub metadata_bytes: u64,
    pub total_bytes: u64,
}
