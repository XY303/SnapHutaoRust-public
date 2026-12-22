//! 每次游戏操作复用同一下载器。传输层只处理原始字节，Sophon 解码与缓存由业务层负责。
use crate::backend::core::{AppError, AppResult, config, http::HttpClient};
use download_api::{
    BuiltinDownloader, Checksum, DownloadConfig, DownloadError, DownloadRequest, DownloadTask,
    Downloader, ExistingFile, FailurePolicy, FileId, FileRequest, FileState, JobId, NetworkConfig,
    PartialFiles, Protocol, Proxy, ResourceLimits, ResumePolicy, RetryPolicy, Scheduler,
    Segmentation, Source, TaskState,
};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;
use tempfile::{TempDir, TempPath};

pub(super) const MAX_REQUESTS: usize = 8;
const SEGMENT_THRESHOLD: u64 = 8 << 20;
static SCHEDULER: OnceLock<Arc<Scheduler>> = OnceLock::new();

pub(super) fn parallelism() -> usize {
    std::thread::available_parallelism()
        .map_or(2, usize::from)
        .clamp(2, MAX_REQUESTS)
}

pub(super) struct GameClient {
    pub http: reqwest::Client,
    engine: Arc<BuiltinDownloader>,
    root: Arc<TempDir>,
    next: AtomicU64,
}

fn failure(error: DownloadError) -> AppError {
    AppError::internal(format!("下载失败（{:?}）：{}", error.kind, error.message))
}

impl GameClient {
    pub fn new(network: &config::NetworkConfig) -> AppResult<Self> {
        let http = HttpClient::game_download(network)?;
        let root = Arc::new(tempfile::Builder::new().prefix("sophon-").tempdir()?);
        let n = std::num::NonZeroUsize::new(parallelism()).unwrap();
        let limits = ResourceLimits {
            concurrent_files: n,
            concurrent_requests: n,
            requests_per_host: n,
            requests_per_file: n,
            buffer_bytes: (128 * 1024).try_into().unwrap(),
            bytes_per_second: None,
            reserve_bytes: 0,
            max_file_bytes: None,
        };
        let scheduler = SCHEDULER
            .get_or_init(|| Scheduler::from_resource_limits(&limits))
            .clone();
        let proxy = network
            .proxy
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .map(|v| Proxy::Custom(v.into()))
            .unwrap_or(Proxy::System);
        let timeout = Duration::from_secs(network.timeout_secs.max(1));
        let cfg = DownloadConfig {
            output_root: root.path().to_owned(),
            limits,
            network: NetworkConfig {
                proxy,
                protocol: Protocol::Http1Only,
                connect_timeout: timeout.min(Duration::from_secs(10)),
                idle_timeout: timeout.min(Duration::from_secs(15)),
                stall_threshold: (timeout / 2).min(Duration::from_secs(6)),
                request_timeout: None,
                max_redirects: 5,
                allow_plain_http: cfg!(test),
            },
            retry: RetryPolicy {
                max_retries: 3,
                initial_delay: Duration::from_millis(500),
                max_delay: Duration::from_secs(10),
                jitter: true,
                respect_retry_after: true,
            },
            segmentation: Segmentation::Auto {
                threshold_bytes: SEGMENT_THRESHOLD.try_into().unwrap(),
                segment_bytes: (2u64 << 20).try_into().unwrap(),
            },
            progress_interval: Duration::from_millis(150),
        };
        let engine = BuiltinDownloader::with_scheduler(cfg, scheduler).map_err(failure)?;
        Ok(Self {
            http,
            engine,
            root,
            next: AtomicU64::new(0),
        })
    }

    pub async fn fetch(
        &self,
        url: &str,
        size: Option<u64>,
        checksum: Option<Checksum>,
        mut report: impl FnMut(u64),
    ) -> AppResult<TempPath> {
        let id = self.next.fetch_add(1, Ordering::Relaxed).to_string();
        let path = TempPath::try_from_path(self.root.path().join(&id))?;
        let request = DownloadRequest {
            id: JobId(id.clone()),
            on_error: FailurePolicy::FailFast,
            files: vec![FileRequest {
                id: FileId(id.clone()),
                destination: id.into(),
                range: None,
                expected_bytes: size,
                checksum,
                sources: vec![Source {
                    url: url.to_owned(),
                    headers: vec![],
                }],
                existing: ExistingFile::Fail,
                // Never 会跳过 Range 探测。小块由 Sophon 自行缓存，
                // 大文件及未知长度资源允许下载器探测并安全分段。
                resume: if size.is_some_and(|bytes| bytes < SEGMENT_THRESHOLD) {
                    ResumePolicy::Never
                } else {
                    ResumePolicy::IfPossible
                },
            }],
        };
        let task = self.engine.submit(request).await.map_err(failure)?;
        let mut guard = Active {
            engine: self.engine.clone(),
            root: self.root.clone(),
            running: Some((task.clone(), path)),
        };
        let mut state = task.snapshot();
        loop {
            let file = &state.files[0];
            report(file.completed_bytes);
            if matches!(
                state.state,
                TaskState::Succeeded | TaskState::Failed | TaskState::Cancelled
            ) {
                self.engine.forget(task.id()).await.map_err(failure)?;
                let (_, path) = guard.running.take().unwrap();
                return match &file.state {
                    FileState::Completed => Ok(path),
                    FileState::Failed(e) => Err(failure(e.clone())),
                    _ => Err(AppError::internal("资源下载已取消")),
                };
            }
            state = task.changed(state.revision).await.map_err(failure)?;
        }
    }
}

// 外层取消或并行任务提前失败时，库的任务仍会独立运行，必须显式取消。
struct Active {
    engine: Arc<BuiltinDownloader>,
    root: Arc<TempDir>,
    running: Option<(Arc<dyn DownloadTask>, TempPath)>,
}
impl Drop for Active {
    fn drop(&mut self) {
        if let Some((task, path)) = self.running.take() {
            let root = self.root.clone();
            let engine = self.engine.clone();
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    let _ = task.cancel(PartialFiles::Discard).await;
                    let _ = engine.forget(task.id()).await;
                    drop(path);
                    drop(root);
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn dropping_fetch_cancels_in_flight_transfer() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/stall", listener.local_addr().unwrap());
        let client = GameClient::new(&Default::default()).unwrap();
        let id = JobId("0".to_owned());
        let mut fetch = Box::pin(client.fetch(&url, Some(128), None, |_| {}));
        let (_socket, _) = tokio::select! {
            accepted=listener.accept()=>accepted.unwrap(),
            result=&mut fetch=>panic!("下载意外结束 {result:?}"),
            _=tokio::time::sleep(Duration::from_secs(5))=>panic!("没有建立连接"),
        };
        let task = client.engine.lookup(&id).await.unwrap().unwrap();
        drop(fetch);
        let state = tokio::time::timeout(Duration::from_secs(3), task.wait())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.state, TaskState::Cancelled);
        tokio::time::timeout(Duration::from_secs(3), async {
            while client.engine.lookup(&id).await.unwrap().is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
}
