//! 图鉴模块的数据模型（DTO）。
//!
//! 字段统一以 camelCase 序列化给前端。按需增删字段，前端无需同步类型声明。

use serde::{Deserialize, Serialize};

/// 技能或命座。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiSkill {
    pub name: String,
    pub description: String,
    pub icon: String,
}

/// 角色列表项。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiAvatar {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub element: String,
    pub weapon_type: String,
    pub rarity: u8,
    pub region: String,
}

/// 角色详情。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiAvatarDetail {
    pub base: WikiAvatar,
    pub description: String,
    pub skills: Vec<WikiSkill>,
    pub constellations: Vec<WikiSkill>,
    /// 培养材料物品 ID
    pub materials: Vec<u32>,
}

/// 武器列表项。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiWeapon {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub weapon_type: String,
    pub rarity: u8,
}

/// 武器详情。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiWeaponDetail {
    pub base: WikiWeapon,
    pub description: String,
    /// 武器特效
    pub affix: Option<String>,
    pub materials: Vec<u32>,
}

/// 怪物。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiMonster {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub category: String,
    pub drops: Vec<u32>,
}
