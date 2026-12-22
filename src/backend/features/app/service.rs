//! 应用信息与后台任务查询（参考实现：演示如何通过 `CoreContext` 读取共享资源）。

use std::fs;
use std::sync::Arc;

use crate::backend::core::image_cache::dir_size_bytes;
use crate::backend::core::tasks::TaskSnapshot;
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::gacha_log::GachaLogService;

use super::model::{AppInfo, CacheStats};

pub struct AppService {
    ctx: Arc<CoreContext>,
    gacha: Arc<GachaLogService>,
}

impl AppService {
    pub fn new(ctx: Arc<CoreContext>, gacha: Arc<GachaLogService>) -> Self {
        Self { ctx, gacha }
    }

    /// 获取应用名称、版本与数据目录。
    pub async fn get_info(&self) -> AppResult<AppInfo> {
        let paths = self.ctx.paths();
        Ok(AppInfo {
            name: "Snap Hutao".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            data_dir: paths.data_dir.display().to_string(),
            cache_dir: paths.cache_dir.display().to_string(),
            log_dir: paths.log_dir.display().to_string(),
            debug: cfg!(debug_assertions),
        })
    }

    /// 获取最近的后台任务。
    pub async fn list_tasks(&self) -> AppResult<Vec<TaskSnapshot>> {
        Ok(self.ctx.tasks().list())
    }

    pub fn open_external(url: &str) -> AppResult<()> {
        let parsed = url::Url::parse(url.trim())
            .map_err(|e| AppError::invalid_argument(format!("无效的外部网址：{e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(AppError::invalid_argument("仅支持打开 http 或 https 网址"));
        }
        open::that(parsed.as_str())?;
        Ok(())
    }

    /// 获取已缓存图像的路径（未命中时下载并落盘）。
    pub async fn get_cached_image(&self, url: String) -> AppResult<std::path::PathBuf> {
        self.ctx.image_cache().get_path(&url).await
    }

    /// 统计图像与元数据缓存占用大小。
    pub async fn get_cache_stats(&self) -> AppResult<CacheStats> {
        let image_bytes = self.ctx.image_cache().total_size_bytes();
        let videos = &self
            .ctx
            .paths()
            .cache_dir
            .join(super::super::home::video::VIDEO_CACHE);
        let video_bytes = dir_size_bytes(videos);
        let metadata_bytes = dir_size_bytes(&self.ctx.paths().metadata_dir);
        Ok(CacheStats {
            image_bytes,
            metadata_bytes,
            total_bytes: image_bytes + metadata_bytes + video_bytes,
        })
    }

    /// 清理所有本地图像缓存与元数据缓存（仅在用户手动触发时执行）。
    pub async fn clear_cache(&self) -> AppResult<CacheStats> {
        self.ctx.image_cache().clear()?;
        super::super::home::video::clear(&self.ctx.paths().cache_dir).await?;
        let meta_dir = &self.ctx.paths().metadata_dir;
        for name in ["gacha_icons_v2.json", "gacha_meta_version.json"] {
            let path = meta_dir.join(name);
            if path.is_file() {
                let _ = fs::remove_file(path);
            }
        }
        self.gacha.clear_icon_cache().await;
        self.get_cache_stats().await
    }
}
