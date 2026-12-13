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
    pub main_property: PropertyValue,
    pub sub_properties: Vec<PropertyValue>,
    pub score: Option<f32>,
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
    pub properties: Vec<PropertyValue>,
    pub weapon: Option<EquippedWeapon>,
    pub reliquaries: Vec<Reliquary>,
    pub skills: Vec<SkillLevel>,
}
