//! 共享 HTTP 客户端。
//!
//! 普通请求共享连接池，游戏分块请求使用独立连接池，
//! 这样代理、超时、User-Agent 能统一受配置控制。修改网络配置后调用
//! [`HttpClient::rebuild`] 即可生效。

use std::sync::RwLock;
use std::time::Duration;

use serde::de::DeserializeOwned;

use super::config::NetworkConfig;
use super::{AppError, AppResult};

const USER_AGENT: &str = concat!("SnapHutaoRust/", env!("CARGO_PKG_VERSION"));

pub struct HttpClient {
    inner: RwLock<reqwest::Client>,
}

impl HttpClient {
    pub fn new(config: &NetworkConfig) -> AppResult<Self> {
        Ok(Self {
            inner: RwLock::new(Self::build(config)?),
        })
    }

    /// 获取客户端。`reqwest::Client` 内部是 `Arc`，克隆开销很小。
    pub fn client(&self) -> reqwest::Client {
        self.inner.read().map(|c| c.clone()).unwrap_or_default()
    }

    /// 按新的网络配置重建客户端。
    pub fn rebuild(&self, config: &NetworkConfig) -> AppResult<()> {
        let client = Self::build(config)?;
        *self
            .inner
            .write()
            .map_err(|_| AppError::internal("HTTP 客户端锁已损坏"))? = client;
        Ok(())
    }

    /// GET 并解析 JSON。只用于简单场景；米游社等需要签名的接口建议在
    /// 对应 feature 中封装专用 client。
    pub async fn get_json<T: DeserializeOwned>(&self, url: &str) -> AppResult<T> {
        let response = self.client().get(url).send().await?.error_for_status()?;
        Ok(response.json().await?)
    }

    fn build(config: &NetworkConfig) -> AppResult<reqwest::Client> {
        Ok(Self::builder(config)?.build()?)
    }

    /// 分块并行下载不共用一条 HTTP/2 连接，避免一条慢连接阻塞全部文件。
    pub fn game_download(config: &NetworkConfig) -> AppResult<reqwest::Client> {
        Ok(Self::builder(config)?
            .http1_only()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(15))
            .build()?)
    }

    pub(crate) fn builder(config: &NetworkConfig) -> AppResult<reqwest::ClientBuilder> {
        let mut builder = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(config.timeout_secs.max(1)));

        if let Some(proxy) = config.proxy.as_deref().filter(|p| !p.trim().is_empty()) {
            let proxy = reqwest::Proxy::all(proxy)
                .map_err(|e| AppError::invalid_argument(format!("代理地址无效：{e}")))?;
            builder = builder.proxy(proxy);
        }

        Ok(builder)
    }
}
