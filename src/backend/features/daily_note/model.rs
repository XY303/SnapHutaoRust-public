//! 实时便笺模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 探索派遣。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expedition {
    pub avatar_icon: String,
    pub remaining_secs: u64,
    pub finished: bool,
}

/// 实时便笺。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyNote {
    pub uid: String,
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub level: u32,
    pub current_resin: u32,
    pub max_resin: u32,
    pub resin_recovery_secs: u64,
    pub home_coin: u32,
    pub max_home_coin: u32,
    #[serde(default)]
    pub home_coin_recovery_secs: u64,
    pub finished_tasks: u32,
    pub total_tasks: u32,
    #[serde(default)]
    pub is_extra_task_reward_received: bool,
    #[serde(default)]
    pub attendance_visible: bool,
    #[serde(default)]
    pub stored_attendance: f64,
    #[serde(default)]
    pub stored_attendance_refresh_secs: u64,
    pub remain_discounts: u32,
    #[serde(default = "default_resin_discount_limit")]
    pub resin_discount_limit: u32,
    #[serde(default)]
    pub transformer_obtained: bool,
    pub transformer_ready: bool,
    #[serde(default)]
    pub transformer_recovery_secs: u64,
    #[serde(default)]
    pub transformer_recovery_text: String,
    #[serde(default)]
    pub current_expedition_num: u32,
    #[serde(default)]
    pub max_expedition_num: u32,
    pub expeditions: Vec<Expedition>,
    /// Unix 毫秒
    pub updated_at: i64,
}

fn default_resin_discount_limit() -> u32 {
    3
}

/// 提醒设置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyOptions {
    #[serde(default = "default_resin_threshold")]
    pub resin_threshold: Option<u32>,
    #[serde(default = "default_home_coin_threshold")]
    pub home_coin_threshold: Option<u32>,
    #[serde(default)]
    pub notify_transformer: bool,
    #[serde(default)]
    pub notify_daily_task: bool,
    #[serde(default)]
    pub notify_expedition: bool,
    #[serde(default)]
    pub webhook_url: Option<String>,
    #[serde(default)]
    pub silent: bool,
    #[serde(default)]
    pub auto_refresh: bool,
    #[serde(default = "default_refresh_interval_secs")]
    pub refresh_interval_secs: u64,
}

fn default_resin_threshold() -> Option<u32> {
    Some(160)
}

fn default_home_coin_threshold() -> Option<u32> {
    Some(2000)
}

fn default_refresh_interval_secs() -> u64 {
    1800
}

impl Default for NotifyOptions {
    fn default() -> Self {
        Self {
            resin_threshold: default_resin_threshold(),
            home_coin_threshold: default_home_coin_threshold(),
            notify_transformer: false,
            notify_daily_task: false,
            notify_expedition: false,
            webhook_url: None,
            silent: false,
            auto_refresh: false,
            refresh_interval_secs: default_refresh_interval_secs(),
        }
    }
}
