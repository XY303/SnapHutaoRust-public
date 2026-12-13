//! 账号模块的数据模型（DTO）。

use serde::{Deserialize, Serialize};

/// 游戏角色（UID）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameAccount {
    pub uid: String,
    pub nickname: String,
    /// 服务器，例如 cn_gf01
    pub region: String,
    pub level: u32,
    /// 是否为当前选中的角色
    pub is_active: bool,
    pub is_oversea: bool,
}

/// 米游社 / HoYoLAB 账号。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MihoyoUser {
    /// 米游社账号 ID
    pub aid: String,
    pub mid: String,
    pub nickname: String,
    pub avatar: Option<String>,
    pub is_oversea: bool,
    pub game_accounts: Vec<GameAccount>,
}

/// 扫码登录会话。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrLoginSession {
    pub ticket: String,
    pub url: String,
    pub qr_svg: String,
}

/// 扫码状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QrLoginStatus {
    Created,
    Scanned,
    Confirmed,
    Expired,
}

/// 扫码轮询结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrLoginPollResult {
    pub status: QrLoginStatus,
    pub user: Option<MihoyoUser>,
}

/// 短信验证码发送结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileCaptchaResult {
    pub action_type: String,
    pub aigis: Option<String>,
    pub requires_captcha: bool,
}

/// 国际服密码登录结果（支持风控返回）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverseaLoginResult {
    pub user: Option<MihoyoUser>,
    pub aigis: Option<String>,
    pub verify: Option<String>,
    pub requires_verify: bool,
}

/// 国际服第三方登录平台类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverseaThirdPartyKind {
    Google,
    Apple,
    Facebook,
    Twitter,
}

/// 国际服邮箱风险验证信息。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverseaVerifyInfo {
    pub risk_ticket: String,
    pub action_ticket: String,
    pub email: String,
}

/// 国际服邮箱验证码发送结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverseaEmailCaptchaResult {
    pub aigis: Option<String>,
    pub requires_captcha: bool,
}

/// 内部持久化凭据，不直接序列化给前端。
#[derive(Debug, Clone)]
pub struct UserCredentials {
    pub aid: String,
    pub mid: String,
    pub nickname: String,
    pub avatar: Option<String>,
    pub is_oversea: bool,
    pub stoken: String,
    pub ltoken: String,
    pub cookie_token: String,
    pub cookie_token_v2: String,
    pub device_fp: Option<String>,
    pub cookie_token_updated_at: i64,
}
