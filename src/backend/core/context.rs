//! 共享上下文：各 feature service 共同依赖的基础设施。
//!
//! 每个 service 持有一个 `Arc<CoreContext>`。需要新的共享资源（数据库连接池、
//! 米游社签名客户端、元数据缓存等）时加到这里，并在 [`CoreContext::new`] 中初始化。

use std::sync::Arc;

use tauri::AppHandle;

use super::AppResult;
use super::config::ConfigStore;
use super::data::Database;
use super::http::HttpClient;
use super::image_cache::ImageCache;
use super::paths::AppPaths;
use super::tasks::TaskManager;

pub struct CoreContext {
    app: AppHandle,
    paths: AppPaths,
    config: ConfigStore,
    database: Database,
    http: Arc<HttpClient>,
    image_cache: ImageCache,
    tasks: TaskManager,
}

impl CoreContext {
    pub fn new(app: AppHandle) -> AppResult<Self> {
        let paths = AppPaths::resolve(&app)?;
        let config = ConfigStore::load(paths.config_file.clone())?;
        let http = Arc::new(HttpClient::new(&config.get().network)?);
        let tasks = TaskManager::new(app.clone());
        let database = Database::open(&paths.database_file)?;
        let image_cache = ImageCache::new(&paths.cache_dir, Arc::clone(&http))?;

        log::info!("数据目录：{}", paths.data_dir.display());

        Ok(Self {
            app,
            paths,
            config,
            database,
            http,
            image_cache,
            tasks,
        })
    }

    pub fn app(&self) -> &AppHandle {
        &self.app
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn config(&self) -> &ConfigStore {
        &self.config
    }

    pub fn database(&self) -> &Database {
        &self.database
    }

    pub fn http(&self) -> &HttpClient {
        &self.http
    }

    pub fn image_cache(&self) -> &ImageCache {
        &self.image_cache
    }

    pub fn tasks(&self) -> &TaskManager {
        &self.tasks
    }
}
