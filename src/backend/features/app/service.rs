//! 应用信息与后台任务查询（参考实现：演示如何通过 `CoreContext` 读取共享资源）。

use std::fs;
use std::sync::Arc;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

use crate::backend::core::image_cache::dir_size_bytes;
use crate::backend::core::tasks::TaskSnapshot;
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::gacha_log::GachaLogService;

use super::model::{AppInfo, CacheStats};

pub struct AppService {
    ctx: Arc<CoreContext>,
}

impl AppService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 获取应用名称、版本与数据目录。
    pub async fn get_info(&self) -> AppResult<AppInfo> {
        let package = self.ctx.app().package_info();
        let paths = self.ctx.paths();
        Ok(AppInfo {
            name: package.name.clone(),
            version: package.version.to_string(),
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

    /// 新建（或聚焦）独立 WebView 窗口打开外部 HTTP/HTTPS 网址。
    pub async fn open_external_webview(
        &self,
        url: String,
        title: Option<String>,
        label: Option<String>,
    ) -> AppResult<()> {
        let parsed = url::Url::parse(url.trim())
            .map_err(|e| AppError::invalid_argument(format!("无效的外部网址：{e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(AppError::invalid_argument("仅支持打开 http 或 https 网址"));
        }

        let win_label = label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("external-webview")
            .to_owned();

        if let Some(existing) = self.ctx.app().get_webview_window(&win_label) {
            let _ = existing.unminimize();
            let _ = existing.show();
            let _ = existing.set_focus();
            return Ok(());
        }

        let win_title = title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("外部页面")
            .to_owned();

        WebviewWindowBuilder::new(self.ctx.app(), win_label, WebviewUrl::External(parsed))
            .title(win_title)
            .inner_size(1200.0, 800.0)
            .center()
            .visible(true)
            .focused(true)
            .build()
            .map_err(|e| AppError::internal(format!("打开外部 WebView 窗口失败：{e}")))?;

        Ok(())
    }

    /// 获取已缓存图像的 Data URL（未命中时下载并落盘）。
    pub async fn get_cached_image(&self, url: String) -> AppResult<String> {
        self.ctx.image_cache().get_data_url(&url).await
    }

    /// 统计图像与元数据缓存占用大小。
    pub async fn get_cache_stats(&self) -> AppResult<CacheStats> {
        let image_bytes = self.ctx.image_cache().total_size_bytes();
        let videos = &self.ctx.paths().cache_dir.join(super::super::home::video::VIDEO_CACHE);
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
        if let Some(gacha) = self.ctx.app().try_state::<GachaLogService>() {
            gacha.clear_icon_cache().await;
        }
        self.get_cache_stats().await
    }
}
