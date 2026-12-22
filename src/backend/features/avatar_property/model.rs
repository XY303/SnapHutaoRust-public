//! 我的角色模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 角色概要。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvatarSummary {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub element: String,
    pub rarity: u8,
    pub level: u32,
    pub constellation: u8,
    pub fetter: u8,
}

/// 属性键值。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyValue {
    pub name: String,
    pub value: String,
    /// 战绩返回的副词条强化次数，缺失时不推算。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times: Option<u32>,
}

/// 装备武器。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquippedWeapon {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub level: u32,
    pub refinement: u8,
}

/// 圣遗物。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reliquary {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub position: u8,
    pub level: u32,
    pub set_name: String,
    pub position_name: String,
    pub rarity: u8,
    pub main_property: PropertyValue,
    pub sub_properties: Vec<PropertyValue>,
    pub score: Option<f64>,
}

/// 天赋等级。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillLevel {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub level: u32,
}

/// 角色详情。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvatarDetail {
    pub summary: AvatarSummary,
    /// 官方立绘。历史快照或未提供立绘时为空。
    #[serde(default)]
    pub image: String,
    pub properties: Vec<PropertyValue>,
    pub weapon: Option<EquippedWeapon>,
    pub reliquaries: Vec<Reliquary>,
    pub skills: Vec<SkillLevel>,
    pub total_score: Option<f64>,
    pub recommended_sub_properties: Vec<String>,
    pub refreshed_at: i64,
}
