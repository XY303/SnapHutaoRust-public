//! 启动游戏模块的数据模型（DTO）。

use serde::{Deserialize, Serialize};

/// 游戏渠道 / 区服。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameChannel {
    /// 国服官服 (天空岛)
    #[default]
    Official,
    /// 国服 B 服 (世界树)
    Bilibili,
    /// 国际服 (Global)
    Oversea,
}

/// 游戏安装信息。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInstallation {
    pub path: String,
    pub version: Option<String>,
    pub channel: GameChannel,
    pub is_oversea: bool,
}

fn default_true() -> bool {
    true
}

fn default_fov() -> f32 {
    45.0
}

fn default_target_fps() -> u32 {
    120
}

/// 启动参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOptions {
    pub fullscreen: bool,
    pub borderless: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub monitor: Option<u32>,
    pub unlock_fps: bool,
    #[serde(default = "default_target_fps")]
    pub target_fps: u32,
    #[serde(default = "default_true")]
    pub using_hoyolab_account: bool,
    #[serde(default = "default_true")]
    pub auto_convert_channel: bool,
    #[serde(default)]
    pub using_better_genshin_impact_automation: bool,
    #[serde(default)]
    pub extra_args: Vec<String>,

    // ---- Island 注入优化参数 ----
    #[serde(default)]
    pub is_island_enabled: bool,
    #[serde(default = "default_true")]
    pub is_set_field_of_view_enabled: bool,
    #[serde(default = "default_fov")]
    pub target_fov: f32,
    #[serde(default = "default_true")]
    pub disable_player_perspective: bool,
    #[serde(default)]
    pub disable_player_dive_mosaic: bool,
    #[serde(default)]
    pub disable_fog: bool,
    #[serde(default)]
    pub remove_open_team_progress: bool,
    #[serde(default)]
    pub hide_quest_banner: bool,
    #[serde(default)]
    pub disable_event_camera_move: bool,
    #[serde(default)]
    pub disable_show_damage_text: bool,
    #[serde(default)]
    pub using_touch_screen: bool,
    #[serde(default)]
    pub redirect_combine_entry: bool,
    #[serde(default)]
    pub combine_menu_hotkey: i32,
    #[serde(default = "default_true")]
    pub resin_list_item_id_000106_allowed: bool,
    #[serde(default = "default_true")]
    pub resin_list_item_id_000201_allowed: bool,
    #[serde(default = "default_true")]
    pub resin_list_item_id_107009_allowed: bool,
    #[serde(default = "default_true")]
    pub resin_list_item_id_107012_allowed: bool,
    #[serde(default = "default_true")]
    pub resin_list_item_id_220007_allowed: bool,
    #[serde(default)]
    pub display_paimon: bool,
    #[serde(default)]
    pub hide_player_info: bool,
    #[serde(default)]
    pub gamepad_hot_switch_enabled: bool,
    #[serde(default)]
    pub redirect_catherine: bool,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            fullscreen: false,
            borderless: false,
            width: None,
            height: None,
            monitor: None,
            unlock_fps: false,
            target_fps: default_target_fps(),
            using_hoyolab_account: true,
            auto_convert_channel: true,
            using_better_genshin_impact_automation: false,
            extra_args: Vec::new(),
            is_island_enabled: false,
            is_set_field_of_view_enabled: true,
            target_fov: default_fov(),
            disable_player_perspective: true,
            disable_player_dive_mosaic: false,
            disable_fog: false,
            remove_open_team_progress: false,
            hide_quest_banner: false,
            disable_event_camera_move: false,
            disable_show_damage_text: false,
            using_touch_screen: false,
            redirect_combine_entry: false,
            combine_menu_hotkey: 0,
            resin_list_item_id_000106_allowed: true,
            resin_list_item_id_000201_allowed: true,
            resin_list_item_id_107009_allowed: true,
            resin_list_item_id_107012_allowed: true,
            resin_list_item_id_220007_allowed: true,
            display_paimon: false,
            hide_player_info: false,
            gamepad_hot_switch_enabled: false,
            redirect_catherine: false,
        }
    }
}

/// 游戏进程状态。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    pub running: bool,
    pub pid: Option<u32>,
    /// 游戏主窗口是否已可见（用于启动加载态在窗口出现后结束）。
    pub window_ready: bool,
}

/// 渠道 / 区服转换结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelConvertResult {
    pub previous_channel: GameChannel,
    pub current_channel: GameChannel,
    pub installation: GameInstallation,
    pub message: String,
}
