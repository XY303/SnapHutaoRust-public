//! 账号模块暴露给前端的 Tauri 命令。

use tauri::State;

use crate::backend::core::AppResult;

use super::model::{
    GameAccount, MihoyoUser, MobileCaptchaResult, OverseaEmailCaptchaResult, OverseaLoginResult,
    OverseaThirdPartyKind, OverseaVerifyInfo, QrLoginPollResult, QrLoginSession,
};
use super::service::AccountService;

/// 列出所有已登录的米游社账号。
#[tauri::command]
pub async fn account_list_users(service: State<'_, AccountService>) -> AppResult<Vec<MihoyoUser>> {
    service.list_users().await
}

/// 通过 Cookie 添加账号。
#[tauri::command]
pub async fn account_add_user_by_cookie(
    service: State<'_, AccountService>,
    cookie: String,
    is_oversea: Option<bool>,
) -> AppResult<MihoyoUser> {
    service.add_user_by_cookie(cookie, is_oversea).await
}

/// 创建米游社扫码登录会话（国服）。
#[tauri::command]
pub async fn account_create_qr_login(service: State<'_, AccountService>) -> AppResult<QrLoginSession> {
    service.create_qr_login().await
}

/// 轮询米游社扫码状态。
#[tauri::command]
pub async fn account_query_qr_login(
    service: State<'_, AccountService>,
    ticket: String,
) -> AppResult<QrLoginPollResult> {
    service.query_qr_login(ticket).await
}

/// 发送手机短信登录验证码（国服）。
#[tauri::command]
pub async fn account_create_login_captcha(
    service: State<'_, AccountService>,
    mobile: String,
    aigis: Option<String>,
) -> AppResult<MobileCaptchaResult> {
    service.create_login_captcha(mobile, aigis).await
}

/// 手机短信验证码登录（国服）。
#[tauri::command]
pub async fn account_login_by_mobile_captcha(
    service: State<'_, AccountService>,
    action_type: String,
    mobile: String,
    captcha: String,
    aigis: Option<String>,
) -> AppResult<MihoyoUser> {
    service
        .login_by_mobile_captcha(action_type, mobile, captcha, aigis)
        .await
}

/// 国际服邮箱密码登录。
#[tauri::command]
pub async fn account_login_by_password_oversea(
    service: State<'_, AccountService>,
    account: String,
    password: String,
    aigis: Option<String>,
    verify: Option<String>,
) -> AppResult<OverseaLoginResult> {
    service
        .login_by_password_oversea(account, password, aigis, verify)
        .await
}

/// 打开国际服第三方 OAuth 登录窗口。
#[tauri::command]
pub async fn account_open_third_party_webview(
    service: State<'_, AccountService>,
    kind: OverseaThirdPartyKind,
) -> AppResult<()> {
    service.open_third_party_webview(kind).await
}

/// 使用国际服第三方 OAuth Token 登录。
#[tauri::command]
pub async fn account_login_by_third_party_oversea(
    service: State<'_, AccountService>,
    thirdparty_type: String,
    token: String,
    verify: Option<String>,
) -> AppResult<OverseaLoginResult> {
    service
        .login_by_third_party_oversea(thirdparty_type, token, verify)
        .await
}

/// 解析国际服 X-Rpc-Verify 风控信息。
#[tauri::command]
pub async fn account_parse_oversea_verify(
    service: State<'_, AccountService>,
    verify: String,
) -> AppResult<OverseaVerifyInfo> {
    service.parse_oversea_verify(verify).await
}

/// 发送国际服风控邮箱验证码。
#[tauri::command]
pub async fn account_send_oversea_email_captcha(
    service: State<'_, AccountService>,
    action_ticket: String,
    aigis: Option<String>,
) -> AppResult<OverseaEmailCaptchaResult> {
    service.send_oversea_email_captcha(action_ticket, aigis).await
}

/// 验证国际服风控邮箱验证码。
#[tauri::command]
pub async fn account_submit_oversea_email_captcha(
    service: State<'_, AccountService>,
    action_ticket: String,
    captcha: String,
    risk_ticket: String,
) -> AppResult<String> {
    service
        .submit_oversea_email_captcha(action_ticket, captcha, risk_ticket)
        .await
}

/// 打开 WebView 人机验证或第三方登录窗口。
#[tauri::command]
pub async fn account_open_login_webview(
    service: State<'_, AccountService>,
    url: String,
    title: Option<String>,
) -> AppResult<()> {
    service.open_login_webview(url, title).await
}

/// 打开 Geetest V3/V4 人机验证弹窗。
#[tauri::command]
pub async fn account_open_geetest_webview(
    service: State<'_, AccountService>,
    aigis: String,
    is_oversea: Option<bool>,
) -> AppResult<()> {
    service
        .open_geetest_webview(aigis, is_oversea.unwrap_or(false))
        .await
}

/// 移除账号。
#[tauri::command]
pub async fn account_remove_user(service: State<'_, AccountService>, aid: String) -> AppResult<()> {
    service.remove_user(aid).await
}

/// 刷新账号凭据与角色列表。
#[tauri::command]
pub async fn account_refresh_user(
    service: State<'_, AccountService>,
    aid: String,
) -> AppResult<MihoyoUser> {
    service.refresh_user(aid).await
}

/// 获取当前选中的游戏角色。
#[tauri::command]
pub async fn account_get_active_game_account(
    service: State<'_, AccountService>,
) -> AppResult<Option<GameAccount>> {
    service.get_active_game_account().await
}

/// 切换当前游戏角色。
#[tauri::command]
pub async fn account_set_active_game_account(
    service: State<'_, AccountService>,
    uid: String,
) -> AppResult<()> {
    service.set_active_game_account(uid).await
}
