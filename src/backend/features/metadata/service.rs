//! 静态元数据管理（参考实现：演示后台任务与进度汇报）。

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use tauri::Manager;

use crate::backend::core::tasks::TaskReporter;
use crate::backend::core::{AppResult, CoreContext, store};
use crate::backend::features::gacha_log::GachaLogService;

use super::model::MetadataStatus;

/// 本地元数据清单，保存在 `metadata/manifest.json`。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LocalManifest {
    version: Option<String>,
    last_synced_at: Option<i64>,
}

pub struct MetadataService {
    ctx: Arc<CoreContext>,
}

impl MetadataService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 获取本地元数据状态。
    pub async fn get_status(&self) -> AppResult<MetadataStatus> {
        let manifest: LocalManifest = store::load_json_or_default(&manifest_path(&self.ctx))?;
        Ok(MetadataStatus {
            locale: self.ctx.config().get().language,
            version: manifest.version,
            last_synced_at: manifest.last_synced_at,
        })
    }

    /// 在后台同步元数据，返回后台任务 ID。
    pub async fn sync(&self) -> AppResult<u64> {
        let ctx = self.ctx.clone();
        let task_id = self
            .ctx
            .tasks()
            .spawn("静态元数据同步", move |reporter| sync_metadata(ctx, reporter));
        Ok(task_id)
    }
}

fn manifest_path(ctx: &CoreContext) -> PathBuf {
    ctx.paths().metadata_dir.join("manifest.json")
}

/// 元数据同步流程。建议步骤：
/// 1. 下载远端清单，与本地 `manifest.json` 比对出需要更新的文件；
/// 2. 逐个下载并校验，期间调用 `reporter.progress` 汇报进度；
/// 3. 全部成功后写回 `manifest.json`。
async fn sync_metadata(ctx: Arc<CoreContext>, reporter: TaskReporter) -> AppResult<()> {
    reporter.progress(0.1, Some("正在检查胡桃源元数据更新"));
    if let Some(gacha) = ctx.app().try_state::<GachaLogService>() {
        let updated = gacha.update_icon_metadata_if_needed().await?;
        reporter.progress(
            1.0,
            Some(if updated {
                "元数据已更新"
            } else {
                "本地元数据已是最新，无需更新"
            }),
        );
    } else {
        reporter.progress(1.0, Some("跳过：祈愿服务未就绪"));
    }
    Ok(())
}
