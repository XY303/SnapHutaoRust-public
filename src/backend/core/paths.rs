//! 应用目录约定。所有落盘位置都从这里取，避免各模块各自拼路径。

use std::path::PathBuf;

use super::AppError;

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
    /// Tests and UI previews can provide a separate root without changing Windows profile variables.
    pub fn resolve(root: Option<PathBuf>) -> AppResult<Self> {
        let (data_dir, cache_dir) = if let Some(root) = root {
            (root.join("data"), root.join("cache"))
        } else {
            let dir = |key| {
                std::env::var_os(key)
                    .map(|p| PathBuf::from(p).join("com.snaphutao.rust"))
                    .ok_or_else(|| AppError::internal(format!("未找到 {key} 目录")))
            };
            (dir("APPDATA")?, dir("LOCALAPPDATA")?)
        };
        let log_dir = cache_dir.join("logs");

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
        for dir in [
            &self.data_dir,
            &self.cache_dir,
            &self.log_dir,
            &self.metadata_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}
