use std::sync::Arc;

use crate::backend::core::{AppResult, CoreContext};

use super::model::{DiagnosticsInfo, ServerStatus};

pub struct FeedbackService {
    ctx: Arc<CoreContext>,
}

impl FeedbackService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 获取诊断信息。
    pub async fn get_diagnostics(&self) -> AppResult<DiagnosticsInfo> {
        Ok(DiagnosticsInfo {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            os_version: std::env::consts::OS.to_string(),
            proxy: self
                .ctx
                .config()
                .get()
                .network
                .proxy
                .map(|_| "已配置".into()),
            ..Default::default()
        })
    }

    /// 检测各服务连通性。
    pub async fn check_servers(&self) -> AppResult<Vec<ServerStatus>> {
        let client = self.ctx.http().client();
        let check = |name: &'static str, url: &'static str| {
            let request = client.head(url).timeout(std::time::Duration::from_secs(5));
            async move {
                let start = std::time::Instant::now();
                let response = request.send().await;
                ServerStatus {
                    name: name.into(),
                    url: url.into(),
                    latency_ms: response
                        .as_ref()
                        .ok()
                        .map(|_| start.elapsed().as_millis() as u32),
                    online: response.is_ok_and(|r| !r.status().is_server_error()),
                }
            }
        };
        let (hutao, official) = tokio::join!(
            check("Snap Hutao API 服务", "https://api.snapgenshin.com/"),
            check("米哈游官方服务", "https://api-takumi.mihoyo.com/")
        );
        Ok(vec![hutao, official])
    }
}
