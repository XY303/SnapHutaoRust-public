//! 祈愿记录模块的数据模型（DTO）。

use serde::{Deserialize, Serialize};

/// 祈愿记录获取方式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RefreshMode {
    /// 读取游戏网页缓存
    #[default]
    WebCache,
    /// 使用账号 SToken
    SToken,
    /// 手动输入链接
    ManualUrl,
}

/// 按 UID 划分的祈愿档案。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GachaArchive {
    pub uid: String,
    pub item_count: u32,
    pub last_updated: Option<i64>,
    pub is_oversea: bool,
}

/// 单条祈愿记录。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GachaItem {
    pub id: String,
    pub item_id: u32,
    pub name: String,
    pub item_type: String,
    pub rank: u8,
    pub gacha_type: u32,
    pub query_type: u32,
    pub pool_name: String,
    pub time: String,
    pub pity: u32,
    pub icon: Option<String>,
}

/// 单个卡池统计。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolStatistics {
    pub gacha_type: u32,
    pub name: String,
    pub total: u32,
    /// 距上次五星抽数
    pub pity5: u32,
    /// 距上次四星抽数
    pub pity4: u32,
    pub max_pity: u32,
    pub avg5: f64,
    pub min5: u32,
    pub max5: u32,
    pub date_range: String,
    pub five_stars: Vec<GachaItem>,
}

/// 档案统计。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GachaStatistics {
    pub uid: String,
    pub total_count: u32,
    pub pools: Vec<PoolStatistics>,
}

/// 祈愿记录刷新实时进度事件。
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GachaRefreshProgress {
    pub uid: Option<String>,
    pub gacha_type: u32,
    pub pool_name: String,
    pub page: u32,
    pub fetched_count: u32,
    pub pool_completed: bool,
    pub recent_items: Vec<GachaItem>,
    pub statistics: Option<GachaStatistics>,
}
