//! 应用配置读写（参考实现：演示配置持久化、联动重建 HTTP 客户端与事件广播）。

use std::sync::Arc;

use crate::backend::core::config::AppConfig;
use crate::backend::core::events::{self, names};
use crate::backend::core::{AppResult, CoreContext};

pub struct SettingsService {
    ctx: Arc<CoreContext>,
}

impl SettingsService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 获取当前配置。
    pub async fn get(&self) -> AppResult<AppConfig> {
        Ok(self.ctx.config().get())
    }

    /// 整体保存配置并返回保存后的结果。
    pub async fn update(&self, config: AppConfig) -> AppResult<AppConfig> {
        // 先按新网络配置重建客户端，代理地址非法时直接报错，不落盘。
        self.ctx.http().rebuild(&config.network)?;
        let saved = self.ctx.config().replace(config)?;
        events::emit(self.ctx.app(), names::CONFIG_CHANGED, saved.clone());
        Ok(saved)
    }

    /// 恢复默认配置。
    pub async fn reset(&self) -> AppResult<AppConfig> {
        self.update(AppConfig::default()).await
    }
}
