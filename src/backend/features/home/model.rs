//! 主页模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 公告分类。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnnouncementKind {
    /// 活动公告
    #[default]
    Event,
    /// 游戏公告
    Game,
    /// 资讯
    News,
}

/// 公告条目。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub id: u64,
    pub title: String,
    pub subtitle: String,
    pub banner: Option<String>,
    /// HTML 正文
    pub content: String,
    pub kind: AnnouncementKind,
    /// Unix 毫秒
    pub start_time: i64,
    /// Unix 毫秒
    pub end_time: i64,
}

/// 签到奖励。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInReward {
    pub item_id: u32,
    pub name: String,
    pub icon: String,
    pub count: u32,
}

/// 米游社签到状态。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInStatus {
    pub uid: String,
    pub signed_today: bool,
    pub total_days: u32,
    pub missed_days: u32,
    /// 本月全部奖励
    pub rewards: Vec<SignInReward>,
}

/// 官方启动器（HoYoPlay）主页背景项。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherBackground {
    pub id: String,
    /// 静态背景图 URL（WebP/PNG/JPG）
    pub background_url: String,
    /// 动态背景视频 URL（若官方提供）
    pub video_url: Option<String>,
    /// 活动角标图标 URL
    pub icon_url: Option<String>,
    /// 关联跳转链接
    pub link: Option<String>,
    /// 官方背景类型标识
    pub kind: String,
}
