//! 我的角色业务逻辑。
//!
//! 每个方法目前都是占位实现，替换 `not_implemented!` 即可。

use std::sync::Arc;

use crate::backend::core::macros::not_implemented;
use crate::backend::core::{AppResult, CoreContext};

use super::model::{AvatarSummary, AvatarDetail};

pub struct AvatarPropertyService {
    #[allow(dead_code, reason = "填充业务逻辑后通过 ctx 访问配置、HTTP、任务等")]
    ctx: Arc<CoreContext>,
}

impl AvatarPropertyService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 列出本地缓存的角色。
    pub async fn list(&self, uid: String) -> AppResult<Vec<AvatarSummary>> {
        not_implemented!("avatar_property::list", uid)
    }

    /// 从远端刷新角色数据。
    pub async fn refresh(&self, uid: String) -> AppResult<Vec<AvatarSummary>> {
        not_implemented!("avatar_property::refresh", uid)
    }

    /// 获取角色详情。
    pub async fn get_detail(&self, uid: String, avatar_id: u32) -> AppResult<AvatarDetail> {
        not_implemented!("avatar_property::get_detail", uid, avatar_id)
    }
}
