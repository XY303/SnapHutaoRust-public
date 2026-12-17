//! 启动游戏模块暴露给前端的 Tauri 命令。

use tauri::{State, ipc::Channel};

use super::conversion_progress::ConversionProgress;

use crate::backend::core::AppResult;

use super::model::{
    ChannelConvertResult, GameChannel, GameInstallation, GameStatus, LaunchOptions,
};
use super::service::LaunchGameService;

/// 自动检测游戏安装位置。
#[tauri::command]
pub async fn launch_game_detect_installation(
    service: State<'_, LaunchGameService>,
) -> AppResult<Option<GameInstallation>> {
    service.detect_installation().await
}

/// 手动指定游戏路径。
#[tauri::command]
pub async fn launch_game_set_game_path(
    service: State<'_, LaunchGameService>,
    path: String,
) -> AppResult<GameInstallation> {
    service.set_game_path(path).await
}

/// 调用 Windows Explorer 选择游戏可执行文件。
#[tauri::command]
pub async fn launch_game_pick_game_path(
    service: State<'_, LaunchGameService>,
) -> AppResult<Option<GameInstallation>> {
    service.pick_game_path().await
}

/// 读取启动参数。
#[tauri::command]
pub async fn launch_game_get_options(
    service: State<'_, LaunchGameService>,
) -> AppResult<LaunchOptions> {
    service.get_options().await
}

/// 保存启动参数。
#[tauri::command]
pub async fn launch_game_save_options(
    service: State<'_, LaunchGameService>,
    options: LaunchOptions,
) -> AppResult<()> {
    service.save_options(options).await
}

/// 启动游戏，`uid` 为空时使用当前角色；若触发自动区服切换，通过 `on_progress` 推送转换进度。
#[tauri::command]
pub async fn launch_game_launch(
    service: State<'_, LaunchGameService>,
    uid: Option<String>,
    on_progress: Channel<ConversionProgress>,
) -> AppResult<()> {
    service
        .launch(uid, |progress| {
            let _ = on_progress.send(progress);
        })
        .await
}

/// 通过 `bettergi://start` 监听链接启动 BetterGI。
#[tauri::command]
pub async fn launch_game_launch_better_gi(service: State<'_, LaunchGameService>) -> AppResult<()> {
    service.launch_better_gi().await
}

/// 获取游戏进程状态。
#[tauri::command]
pub async fn launch_game_get_status(
    service: State<'_, LaunchGameService>,
) -> AppResult<GameStatus> {
    service.get_status().await
}

/// 获取最近一次 Island 注入/运行期错误信息。
#[tauri::command]
pub async fn launch_game_get_island_error(
    service: State<'_, LaunchGameService>,
) -> AppResult<Option<String>> {
    Ok(service.get_island_last_error())
}

/// 转换游戏区服 / 渠道（官服 ↔ B服 ↔ 国际服）。
#[tauri::command]
pub async fn launch_game_convert_channel(
    service: State<'_, LaunchGameService>,
    target: GameChannel,
    on_progress: Channel<ConversionProgress>,
) -> AppResult<ChannelConvertResult> {
    service
        .convert_channel(target, |progress| {
            let _ = on_progress.send(progress);
        })
        .await
}

use super::conversion::package::{self, Plan, Progress, Request};

#[tauri::command]
pub async fn launch_game_pick_install_dir() -> AppResult<Option<String>> {
    tokio::task::spawn_blocking(package::pick_directory)
        .await
        .map_err(|e| crate::backend::core::AppError::internal(format!("打开目录选择框失败：{e}")))?
}

#[tauri::command]
pub async fn launch_game_package_plan(
    service: State<'_, LaunchGameService>,
    request: Request,
) -> AppResult<Plan> {
    service.package(request, false, |_| {}).await
}

#[tauri::command]
pub async fn launch_game_package_run(
    service: State<'_, LaunchGameService>,
    request: Request,
    on_progress: Channel<Progress>,
) -> AppResult<Plan> {
    service
        .package(request, true, |p| {
            let _ = on_progress.send(p);
        })
        .await
}

#[tauri::command]
pub fn launch_game_package_cancel(service: State<'_, LaunchGameService>) {
    service.cancel_package.notify_waiters();
}
