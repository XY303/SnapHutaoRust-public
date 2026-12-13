//! 反馈中心业务逻辑。
//!
//! 每个方法目前都是占位实现，替换 `not_implemented!` 即可。

use std::sync::Arc;

use crate::backend::core::macros::not_implemented;
use crate::backend::core::{AppResult, CoreContext};

use super::model::{DiagnosticsInfo, ServerStatus};

pub struct FeedbackService {
    #[allow(dead_code, reason = "填充业务逻辑后通过 ctx 访问配置、HTTP、任务等")]
    ctx: Arc<CoreContext>,
}

impl FeedbackService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 获取诊断信息。
    pub async fn get_diagnostics(&self) -> AppResult<DiagnosticsInfo> {
        not_implemented!("feedback::get_diagnostics")
    }

    /// 检测各服务连通性。
    pub async fn check_servers(&self) -> AppResult<Vec<ServerStatus>> {
        not_implemented!("feedback::check_servers")
    }
}
