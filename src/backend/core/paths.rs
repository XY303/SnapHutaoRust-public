//! 应用目录约定。所有落盘位置都从这里取，避免各模块各自拼路径。

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use super::AppResult;

/// 应用使用的目录与关键文件路径，启动时解析并确保目录存在。
#[derive(Debug, Clone)]
pub struct AppPaths {
    /// 持久数据目录，例如 `%APPDATA%/com.snaphutao.rust`。
    pub data_dir: PathBuf,
    /// 可随时清理的缓存目录（图片、元数据缓存等）。
    pub cache_dir: PathBuf,
    /// 日志目录。
    pub log_dir: PathBuf,
    /// 元数据（角色、武器、成就等静态数据）存放目录。
    pub metadata_dir: PathBuf,
    /// 应用配置文件。
    pub config_file: PathBuf,
    /// SQLite 业务数据库文件。
    pub database_file: PathBuf,
}

impl AppPaths {
    pub fn resolve(app: &AppHandle) -> AppResult<Self> {
        let resolver = app.path();
        let data_dir = resolver.app_data_dir()?;
        let cache_dir = resolver.app_cache_dir()?;
        let log_dir = resolver.app_log_dir()?;

        let paths = Self {
            metadata_dir: data_dir.join("metadata"),
            config_file: data_dir.join("config.json"),
            database_file: data_dir.join("userdata.db"),
            data_dir,
            cache_dir,
            log_dir,
        };
        paths.ensure_dirs()?;
        Ok(paths)
    }

    fn ensure_dirs(&self) -> AppResult<()> {
        for dir in [&self.data_dir, &self.cache_dir, &self.log_dir, &self.metadata_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}
