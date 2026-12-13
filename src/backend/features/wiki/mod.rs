//! 图鉴：角色、武器、怪物图鉴，数据来自 metadata 模块。
//!
//! - 前端路由：`/wiki-avatar`
//! - C# 原版：`WikiAvatarViewModel / WikiWeaponViewModel / WikiMonsterViewModel`

pub mod commands;
pub mod model;
mod service;

pub use service::WikiService;
