//! 轻量 JSON 文件读写，适合配置、少量本地状态。
//!
//! 大量结构化数据（祈愿记录、成就等）建议接入 SQLite，并把连接池放进
//! [`CoreContext`](super::CoreContext)。

use std::path::Path;

use serde::{Serialize, de::DeserializeOwned};

use super::AppResult;

/// 读取 JSON 文件；文件不存在时返回 `T::default()`。
pub fn load_json_or_default<T>(path: &Path) -> AppResult<T>
where
    T: DeserializeOwned + Default,
{
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(err) => Err(err.into()),
    }
}

/// 原子写入 JSON：先写临时文件再重命名，避免中途崩溃导致文件损坏。
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
