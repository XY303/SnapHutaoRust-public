//! 反馈中心模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 运行环境诊断信息。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsInfo {
    pub app_version: String,
    pub os_version: String,
    pub webview_version: Option<String>,
    pub device_id: String,
    pub proxy: Option<String>,
}

/// 服务可用性。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub name: String,
    pub url: String,
    pub online: bool,
    pub latency_ms: Option<u32>,
}
