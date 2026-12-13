//! 元数据模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 本地元数据状态。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataStatus {
    pub locale: String,
    /// 本地元数据版本，未下载时为空
    pub version: Option<String>,
    /// 上次同步时间（Unix 毫秒）
    pub last_synced_at: Option<i64>,
}
