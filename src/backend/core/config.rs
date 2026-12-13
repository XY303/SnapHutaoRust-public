//! 应用配置：结构定义与持久化。
//!
//! 新增配置项时直接往结构体里加字段即可；因为启用了 `#[serde(default)]`，
//! 旧配置文件缺少的字段会自动使用默认值，不需要迁移。

use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use super::{AppError, AppResult, store};

/// 界面主题。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

/// 网络设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkConfig {
    /// 代理地址，例如 `http://127.0.0.1:7890`；为空时不使用代理。
    pub proxy: Option<String>,
    /// 单次请求超时（秒）。
    pub timeout_secs: u64,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self { proxy: None, timeout_secs: 30 }
    }
}

/// 游戏相关设置。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameConfig {
    /// 游戏可执行文件路径。
    pub game_path: Option<String>,
    /// 公告区服，例如 `cn_gf01` / `os_asia`。
    pub announcement_region: String,
    /// 当前游戏渠道，例如 `official` / `bilibili` / `oversea`。
    pub game_channel: String,
}

/// 通知位置。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationPosition {
    #[default]
    Smart,
    #[serde(alias = "topRight")]
    TopRight,
    #[serde(alias = "topLeft")]
    TopLeft,
    #[serde(alias = "bottomRight")]
    BottomRight,
    #[serde(alias = "bottomLeft")]
    BottomLeft,
}

/// 应用配置根节点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub theme: Theme,
    /// 界面与元数据语言，例如 `zh-CN`。
    pub language: String,
    /// 关闭主窗口时最小化到托盘。
    pub close_to_tray: bool,
    /// 启动时自动请求管理员权限（Windows UAC）。
    pub elevate_on_startup: bool,
    /// 通知位置。
    pub notification_position: NotificationPosition,
    pub network: NetworkConfig,
    pub game: GameConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            language: "zh-CN".to_owned(),
            close_to_tray: false,
            elevate_on_startup: false,
            notification_position: NotificationPosition::default(),
            network: NetworkConfig::default(),
            game: GameConfig {
                game_path: None,
                announcement_region: "cn_gf01".to_owned(),
                game_channel: "official".to_owned(),
            },
        }
    }
}

/// 线程安全的配置存储，修改后自动落盘。
pub struct ConfigStore {
    path: PathBuf,
    inner: RwLock<AppConfig>,
}

impl ConfigStore {
    pub fn load(path: PathBuf) -> AppResult<Self> {
        let config = store::load_json_or_default(&path)?;
        Ok(Self { path, inner: RwLock::new(config) })
    }

    /// 返回当前配置的快照。
    pub fn get(&self) -> AppConfig {
        self.inner.read().map(|c| c.clone()).unwrap_or_default()
    }

    /// 在闭包中修改配置并保存，返回修改后的配置。
    pub fn update(&self, f: impl FnOnce(&mut AppConfig)) -> AppResult<AppConfig> {
        let mut guard = self.inner.write().map_err(|_| AppError::internal("配置锁已损坏"))?;
        let mut next = guard.clone();
        f(&mut next);
        store::save_json(&self.path, &next)?;
        *guard = next.clone();
        Ok(next)
    }

    /// 整体替换配置并保存。
    pub fn replace(&self, config: AppConfig) -> AppResult<AppConfig> {
        self.update(|current| *current = config)
    }
}
