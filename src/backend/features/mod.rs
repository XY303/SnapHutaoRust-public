//! 业务功能模块。
//!
//! 每个子模块是一个垂直切片：`model`（数据结构）→ `service`（业务逻辑）→ `commands`（Tauri 命令）。
//! 新增模块的步骤见 `docs/BACKEND.md`。

use std::sync::Arc;

use tauri::{AppHandle, Manager, Wry};

use super::core::CoreContext;

pub mod app;
pub mod settings;
pub mod metadata;
pub mod home;
pub mod account;
pub mod feedback;
pub mod launch_game;
pub mod gacha_log;
pub mod daily_note;
pub mod avatar_property;
pub mod wiki;

/// 创建所有 service 并注册为 Tauri 托管状态，命令通过 `State<'_, XxxService>` 获取。
pub fn register(app: &AppHandle, ctx: &Arc<CoreContext>) {
    app.manage(app::AppService::new(ctx.clone()));
    app.manage(settings::SettingsService::new(ctx.clone()));
    app.manage(metadata::MetadataService::new(ctx.clone()));
    app.manage(home::HomeService::new(ctx.clone()));
    app.manage(account::AccountService::new(ctx.clone()));
    app.manage(feedback::FeedbackService::new(ctx.clone()));
    app.manage(launch_game::LaunchGameService::new(ctx.clone()));
    app.manage(gacha_log::GachaLogService::new(ctx.clone()));
    app.manage(daily_note::DailyNoteService::new(ctx.clone()));
    app.manage(avatar_property::AvatarPropertyService::new(ctx.clone()));
    app.manage(wiki::WikiService::new(ctx.clone()));
}

/// 汇总所有命令。新增命令后必须加到这里，否则前端调用会报 "command not found"。
pub fn invoke_handler() -> impl Fn(tauri::ipc::Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        // 应用
        app::commands::app_get_info,
        app::commands::app_list_tasks,
        app::commands::app_open_external_webview,
        app::commands::app_get_cached_image,
        app::commands::app_get_cache_stats,
        app::commands::app_clear_cache,
        // 设置
        settings::commands::settings_get,
        settings::commands::settings_update,
        settings::commands::settings_reset,
        // 元数据
        metadata::commands::metadata_get_status,
        metadata::commands::metadata_sync,
        // 主页
        home::commands::home_list_launcher_backgrounds,
        home::commands::home_fetch_background_data_url,
        home::commands::home_cache_background_video,
        home::commands::home_list_announcements,
        home::commands::home_get_sign_in_status,
        home::commands::home_sign_in,
        home::commands::home_resign,
        // 账号
        account::commands::account_list_users,
        account::commands::account_add_user_by_cookie,
        account::commands::account_create_qr_login,
        account::commands::account_query_qr_login,
        account::commands::account_create_login_captcha,
        account::commands::account_login_by_mobile_captcha,
        account::commands::account_login_by_password_oversea,
        account::commands::account_open_third_party_webview,
        account::commands::account_login_by_third_party_oversea,
        account::commands::account_parse_oversea_verify,
        account::commands::account_send_oversea_email_captcha,
        account::commands::account_submit_oversea_email_captcha,
        account::commands::account_open_login_webview,
        account::commands::account_open_geetest_webview,
        account::commands::account_remove_user,
        account::commands::account_refresh_user,
        account::commands::account_get_active_game_account,
        account::commands::account_set_active_game_account,
        // 反馈中心
        feedback::commands::feedback_get_diagnostics,
        feedback::commands::feedback_check_servers,
        // 启动游戏
        launch_game::commands::launch_game_detect_installation,
        launch_game::commands::launch_game_set_game_path,
        launch_game::commands::launch_game_pick_game_path,
        launch_game::commands::launch_game_get_options,
        launch_game::commands::launch_game_save_options,
        launch_game::commands::launch_game_launch,
        launch_game::commands::launch_game_launch_better_gi,
        launch_game::commands::launch_game_get_status,
        launch_game::commands::launch_game_get_island_error,
        launch_game::commands::launch_game_convert_channel,
        launch_game::commands::launch_game_pick_install_dir,
        launch_game::commands::launch_game_package_plan,
        launch_game::commands::launch_game_package_run,
        launch_game::commands::launch_game_package_cancel,
        // 祈愿记录
        gacha_log::commands::gacha_log_list_archives,
        gacha_log::commands::gacha_log_get_statistics,
        gacha_log::commands::gacha_log_list_items,
        gacha_log::commands::gacha_log_refresh,
        gacha_log::commands::gacha_log_import_uigf,
        gacha_log::commands::gacha_log_export_uigf,
        gacha_log::commands::gacha_log_remove_archive,
        // 实时便笺
        daily_note::commands::daily_note_list,
        daily_note::commands::daily_note_add,
        daily_note::commands::daily_note_remove,
        daily_note::commands::daily_note_refresh,
        daily_note::commands::daily_note_get_notify_options,
        daily_note::commands::daily_note_save_notify_options,
        // 我的角色
        avatar_property::commands::avatar_property_list,
        avatar_property::commands::avatar_property_refresh,
        avatar_property::commands::avatar_property_get_detail,
        // 图鉴
        wiki::commands::wiki_list_avatars,
        wiki::commands::wiki_get_avatar,
        wiki::commands::wiki_list_weapons,
        wiki::commands::wiki_get_weapon,
        wiki::commands::wiki_list_monsters,
    ]
}
