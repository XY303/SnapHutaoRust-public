//! 图鉴业务逻辑。
//!
//! 每个方法目前都是占位实现，替换 `not_implemented!` 即可。

use std::sync::Arc;

use crate::backend::core::macros::not_implemented;
use crate::backend::core::{AppResult, CoreContext};

use super::model::{WikiAvatar, WikiAvatarDetail, WikiWeapon, WikiWeaponDetail, WikiMonster};

pub struct WikiService {
    #[allow(dead_code, reason = "填充业务逻辑后通过 ctx 访问配置、HTTP、任务等")]
    ctx: Arc<CoreContext>,
}

impl WikiService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 列出全部角色。
    pub async fn list_avatars(&self) -> AppResult<Vec<WikiAvatar>> {
        not_implemented!("wiki::list_avatars")
    }

    /// 获取角色详情。
    pub async fn get_avatar(&self, avatar_id: u32) -> AppResult<WikiAvatarDetail> {
        not_implemented!("wiki::get_avatar", avatar_id)
    }

    /// 列出全部武器。
    pub async fn list_weapons(&self) -> AppResult<Vec<WikiWeapon>> {
        not_implemented!("wiki::list_weapons")
    }

    /// 获取武器详情。
    pub async fn get_weapon(&self, weapon_id: u32) -> AppResult<WikiWeaponDetail> {
        not_implemented!("wiki::get_weapon", weapon_id)
    }

    /// 列出全部怪物。
    pub async fn list_monsters(&self) -> AppResult<Vec<WikiMonster>> {
        not_implemented!("wiki::list_monsters")
    }
}
