//! 账号业务逻辑：Cookie/SToken 导入、扫码登录、短信验证码登录、国际服密码登录、WebView 验证与角色管理。

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use qrcode::QrCode;
use qrcode::render::svg;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::backend::core::hoyolab::{
    CN_PASSPORT_PUBLIC_KEY, CN_VERSION, CookieMap, HOYOPLAY_APP_ID_CN, HOYOPLAY_APP_ID_OVERSEA,
    HOYOPLAY_USER_AGENT, HoyolabResponse, OS_PASSPORT_PUBLIC_KEY, PASSPORT_SDK_VERSION, Region,
    SaltType, default_device_id, device_id_53, ds_gen1, ds_gen2, mobile_user_agent,
    rsa_encrypt_base64, user_agent,
};
use crate::backend::core::{AppError, AppResult, CoreContext};

use super::model::{
    GameAccount, MihoyoUser, MobileCaptchaResult, OverseaEmailCaptchaResult, OverseaLoginResult,
    OverseaThirdPartyKind, OverseaVerifyInfo, QrLoginPollResult, QrLoginSession, QrLoginStatus,
    UserCredentials,
};

const CN_APP_ID: &str = "bll8iq97cem8";

pub struct AccountService {
    ctx: Arc<CoreContext>,
}

impl AccountService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 列出所有已登录的米游社/HoYoLAB 账号。
    pub async fn list_users(&self) -> AppResult<Vec<MihoyoUser>> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT aid, mid, nickname, avatar, is_oversea FROM users ORDER BY rowid ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)? != 0,
                ))
            })?;

            let mut users = Vec::new();
            for row in rows {
                let (aid, mid, nickname, avatar, is_oversea) = row?;
                let game_accounts = load_roles_for_aid(conn, &aid, is_oversea)?;
                users.push(MihoyoUser {
                    aid,
                    mid,
                    nickname,
                    avatar,
                    is_oversea,
                    game_accounts,
                });
            }
            Ok(users)
        })
    }

    /// 通过 Cookie / SToken 添加或更新账号。
    pub async fn add_user_by_cookie(
        &self,
        cookie: String,
        is_oversea: Option<bool>,
    ) -> AppResult<MihoyoUser> {
        let is_oversea = is_oversea.unwrap_or(false);
        let parsed = CookieMap::parse(&cookie);
        let aid = parsed
            .get_aid()
            .ok_or_else(|| AppError::invalid_argument("Cookie 中缺少 stuid / account_id"))?
            .to_owned();
        let mid = parsed.get_mid().unwrap_or_default().to_owned();

        let mut stoken = parsed
            .get("stoken")
            .or_else(|| parsed.get("stoken_v2"))
            .unwrap_or_default()
            .to_owned();

        let mut resolved_mid = mid;
        if !is_oversea && !stoken.is_empty() && !stoken.starts_with("v2_") {
            if let Ok((v2, m)) = self.exchange_v1_stoken(&parsed.to_header_string()).await {
                stoken = v2;
                if resolved_mid.is_empty() {
                    resolved_mid = m;
                }
            }
        }

        let ltoken = parsed
            .get("ltoken_v2")
            .or_else(|| parsed.get("ltoken"))
            .unwrap_or_default()
            .to_owned();
        let imported_cookie_token_v2 = parsed.get("cookie_token_v2").unwrap_or_default();
        let cookie_token_v2 = if is_oversea {
            imported_cookie_token_v2.to_owned()
        } else {
            String::new()
        };
        let cookie_token = if is_oversea {
            parsed.get("cookie_token")
        } else {
            parsed.get("cookie_token_v2").or_else(|| parsed.get("cookie_token"))
        }
        .unwrap_or_default()
        .to_owned();

        if stoken.is_empty() && ltoken.is_empty() && cookie_token.is_empty() && cookie_token_v2.is_empty() {
            return Err(AppError::invalid_argument(
                "Cookie 中未包含有效的 stoken、ltoken 或 cookie_token",
            ));
        }

        let mut creds = UserCredentials {
            aid,
            mid: resolved_mid,
            nickname: String::new(),
            avatar: None,
            is_oversea,
            stoken,
            ltoken,
            cookie_token,
            cookie_token_v2,
            device_fp: None,
            cookie_token_updated_at: 0,
        };

        self.initialize_and_save_user(&mut creds).await
    }

    /// 创建米游社扫码登录二维码（国服）。
    pub async fn create_qr_login(&self) -> AppResult<QrLoginSession> {
        let headers = hoyoplay_headers(HOYOPLAY_APP_ID_CN)?;

        let resp: HoyolabResponse<QrCreateData> = self
            .ctx
            .http()
            .client()
            .post("https://passport-api.mihoyo.com/account/ma-cn-passport/app/createQRLogin")
            .headers(headers)
            .json(&json!({}))
            .send()
            .await?
            .json()
            .await?;

        let data = resp.into_result()?;
        let code = QrCode::new(data.url.as_bytes())
            .map_err(|e| AppError::internal(format!("二维码生成失败：{e}")))?;
        let qr_svg = code
            .render::<svg::Color>()
            .min_dimensions(200, 200)
            .dark_color(svg::Color("#111111"))
            .light_color(svg::Color("#ffffff"))
            .build();

        Ok(QrLoginSession {
            ticket: data.ticket,
            url: data.url,
            qr_svg,
        })
    }

    /// 轮询米游社扫码状态。
    pub async fn query_qr_login(&self, ticket: String) -> AppResult<QrLoginPollResult> {
        let headers = hoyoplay_headers(HOYOPLAY_APP_ID_CN)?;

        let resp: HoyolabResponse<QrQueryData> = self
            .ctx
            .http()
            .client()
            .post("https://passport-api.mihoyo.com/account/ma-cn-passport/app/queryQRLoginStatus")
            .headers(headers)
            .json(&json!({ "ticket": ticket }))
            .send()
            .await?
            .json()
            .await?;

        if resp.retcode == -106 || resp.retcode == -3501 {
            return Ok(QrLoginPollResult {
                status: QrLoginStatus::Expired,
                user: None,
            });
        }
        let data = resp.into_result()?;
        match data.status.as_str() {
            "Created" => Ok(QrLoginPollResult {
                status: QrLoginStatus::Created,
                user: None,
            }),
            "Scanned" => Ok(QrLoginPollResult {
                status: QrLoginStatus::Scanned,
                user: None,
            }),
            "Confirmed" => {
                let token = data
                    .tokens
                    .and_then(|mut t| t.drain(..).next())
                    .map(|t| t.token)
                    .filter(|t| !t.is_empty())
                    .ok_or_else(|| AppError::Api {
                        code: -1,
                        message: "扫码确认但未返回凭据".to_owned(),
                    })?;
                let user_info = data.user_info.ok_or_else(|| AppError::Api {
                    code: -1,
                    message: "扫码确认但未返回用户信息".to_owned(),
                })?;
                let mut creds = creds_from_login_result(
                    LoginResultPayload {
                        token: LoginTokenData { token },
                        user_info,
                    },
                    false,
                )?;
                let user = self.initialize_and_save_user(&mut creds).await?;
                Ok(QrLoginPollResult {
                    status: QrLoginStatus::Confirmed,
                    user: Some(user),
                })
            }
            _ => Ok(QrLoginPollResult {
                status: QrLoginStatus::Expired,
                user: None,
            }),
        }
    }

    /// 发送国服手机短信验证码。
    pub async fn create_login_captcha(
        &self,
        mobile: String,
        aigis: Option<String>,
    ) -> AppResult<MobileCaptchaResult> {
        let body = serde_json::to_string(&json!({
            "area_code": rsa_encrypt_base64(CN_PASSPORT_PUBLIC_KEY, "+86")?,
            "mobile": rsa_encrypt_base64(CN_PASSPORT_PUBLIC_KEY, mobile.trim())?,
        }))?;

        let mut headers = passport_mobile_headers();
        headers.insert(REFERER, HeaderValue::from_static("https://user.miyoushe.com/"));
        headers.insert(
            "DS",
            HeaderValue::from_str(&ds_gen2(SaltType::Passport, true, &body, ""))
                .map_err(|e| AppError::internal(format!("DS 构造失败：{e}")))?,
        );
        if let Some(ref a) = aigis {
            if !a.is_empty() {
                headers.insert(
                    "x-rpc-aigis",
                    HeaderValue::from_str(a)
                        .map_err(|e| AppError::internal(format!("aigis 构造失败：{e}")))?,
                );
            }
        }

        let response = self
            .ctx
            .http()
            .client()
            .post("https://passport-api.mihoyo.com/account/ma-cn-verifier/verifier/createLoginCaptcha")
            .headers(headers)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?;

        let rpc_aigis = response
            .headers()
            .get("X-Rpc-Aigis")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);

        let parsed: HoyolabResponse<MobileCaptchaData> = response.json().await?;
        if parsed.retcode == -3101 || rpc_aigis.is_some() {
            return Ok(MobileCaptchaResult {
                action_type: String::new(),
                aigis: rpc_aigis,
                requires_captcha: true,
            });
        }
        let data = parsed.into_result()?;
        Ok(MobileCaptchaResult {
            action_type: data.action_type,
            aigis: rpc_aigis,
            requires_captcha: false,
        })
    }

    /// 使用手机短信验证码登录（国服）。
    pub async fn login_by_mobile_captcha(
        &self,
        action_type: String,
        mobile: String,
        captcha: String,
        aigis: Option<String>,
    ) -> AppResult<MihoyoUser> {
        let body = serde_json::to_string(&json!({
            "area_code": rsa_encrypt_base64(CN_PASSPORT_PUBLIC_KEY, "+86")?,
            "action_type": action_type,
            "captcha": captcha.trim(),
            "mobile": rsa_encrypt_base64(CN_PASSPORT_PUBLIC_KEY, mobile.trim())?,
        }))?;

        let mut headers = passport_mobile_headers();
        headers.insert(
            "DS",
            HeaderValue::from_str(&ds_gen2(SaltType::Passport, true, &body, ""))
                .map_err(|e| AppError::internal(format!("DS 构造失败：{e}")))?,
        );
        if let Some(ref a) = aigis {
            if !a.is_empty() {
                headers.insert(
                    "x-rpc-aigis",
                    HeaderValue::from_str(a)
                        .map_err(|e| AppError::internal(format!("aigis 构造失败：{e}")))?,
                );
            }
        }

        let resp: HoyolabResponse<LoginResultPayload> = self
            .ctx
            .http()
            .client()
            .post("https://passport-api.mihoyo.com/account/ma-cn-passport/app/loginByMobileCaptcha")
            .headers(headers)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?
            .json()
            .await?;

        let data = resp.into_result()?;
        let mut creds = creds_from_login_result(data, false)?;
        self.initialize_and_save_user(&mut creds).await
    }

    /// 国际服邮箱 / 密码登录。
    pub async fn login_by_password_oversea(
        &self,
        account: String,
        password: String,
        aigis: Option<String>,
        verify: Option<String>,
    ) -> AppResult<OverseaLoginResult> {
        let payload = json!({
            "account": rsa_encrypt_base64(OS_PASSPORT_PUBLIC_KEY, account.trim())?,
            "password": rsa_encrypt_base64(OS_PASSPORT_PUBLIC_KEY, &password)?,
            "token_type": 2,
        });

        let mut headers = hoyoplay_headers(HOYOPLAY_APP_ID_OVERSEA)?;
        if let Some(ref a) = aigis {
            if !a.is_empty() {
                headers.insert(
                    "x-rpc-aigis",
                    HeaderValue::from_str(a)
                        .map_err(|e| AppError::internal(format!("aigis 构造失败：{e}")))?,
                );
            }
        }
        if let Some(ref v) = verify {
            if !v.is_empty() {
                headers.insert(
                    "x-rpc-verify",
                    HeaderValue::from_str(v)
                        .map_err(|e| AppError::internal(format!("verify 构造失败：{e}")))?,
                );
            }
        }

        let response = self
            .ctx
            .http()
            .client()
            .post("https://sg-public-api.hoyoverse.com/account/ma-passport/api/appLoginByPassword")
            .headers(headers)
            .json(&payload)
            .send()
            .await?;

        let rpc_aigis = response
            .headers()
            .get("X-Rpc-Aigis")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let rpc_verify = response
            .headers()
            .get("X-Rpc-Verify")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);

        let parsed: HoyolabResponse<LoginResultPayload> = response.json().await?;
        log::info!(
            "login_by_password_oversea: retcode={}, msg={}, has_aigis={}, has_verify={}, sent_aigis={}, sent_verify={}",
            parsed.retcode,
            parsed.message,
            rpc_aigis.is_some(),
            rpc_verify.is_some(),
            aigis.is_some(),
            verify.is_some()
        );
        if parsed.retcode == -3101 || parsed.retcode == -3239 || rpc_aigis.is_some() || rpc_verify.is_some() {
            return Ok(OverseaLoginResult {
                user: None,
                aigis: rpc_aigis,
                verify: rpc_verify,
                requires_verify: true,
            });
        }
        let data = parsed.into_result()?;
        let mut creds = creds_from_login_result(data, true)?;
        let user = self.initialize_and_save_user(&mut creds).await?;
        Ok(OverseaLoginResult {
            user: Some(user),
            aigis: None,
            verify: None,
            requires_verify: false,
        })
    }

    /// 打开国际服第三方 OAuth 登录窗口（对齐 C# OverseaThirdPartyLoginWebView2ContentProvider）。
    pub async fn open_third_party_webview(&self, kind: OverseaThirdPartyKind) -> AppResult<()> {
        let (route, type_code, client_id, extra) = match kind {
            OverseaThirdPartyKind::Google => (
                "google",
                "gl",
                "332303543001-mt3n63m59a8o33vs496a55ct6l42vipc.apps.googleusercontent.com",
                "&scope=email%20profile%20openid&response_type=id_token%20token",
            ),
            OverseaThirdPartyKind::Apple => (
                "apple",
                "ap",
                "com.hoyoverse.platoversealogin",
                "&response_mode=fragment&response_id=code%20id_token",
            ),
            OverseaThirdPartyKind::Facebook => (
                "facebook",
                "fb",
                "2099441543493930",
                "&scope=email&response_type=token",
            ),
            OverseaThirdPartyKind::Twitter => (
                "twitter",
                "tw",
                "R1liQ2o1TE8xWW43MUJaRFZzenE6MTpjaQ",
                "&scope=users.read%20tweet.read",
            ),
        };

        let lang = map_oversea_oauth_lang(&self.ctx.config().get().language);
        let msg_id = crate::backend::core::hoyolab::random_alnum(32);
        let msg_uuid = format!(
            "{}-{}-{}-{}-{}",
            &msg_id[0..8],
            &msg_id[8..12],
            &msg_id[12..16],
            &msg_id[16..20],
            &msg_id[20..32]
        );

        let url_str = format!(
            "https://account.hoyoverse.com/single-page/third-party-oauth.html?client_id={client_id}&route={route}&callback_method=deeplink&message_id={msg_uuid}&lang={lang}&scheme=about%3Ablank{extra}"
        );
        let parsed = url::Url::parse(&url_str)
            .map_err(|e| AppError::internal(format!("第三方登录 URL 构造失败：{e}")))?;

        let label = format!("oversea-oauth-{}", unix_now());
        let app_handle = self.ctx.app().clone();
        let win_label = label.clone();
        let title = format!("HoYoLAB 第三方登录 ({:?})", kind);

        WebviewWindowBuilder::new(self.ctx.app(), label, WebviewUrl::External(parsed))
            .title(title)
            .inner_size(520.0, 680.0)
            .center()
            .visible(true)
            .focused(true)
            .on_navigation(move |nav_url| {
                let s = nav_url.as_str();
                if s.to_ascii_lowercase().starts_with("about:blank") && s.len() > 12 {
                    let rest = &s[11..];
                    let rest = rest.trim_start_matches(&['?', '#'][..]);
                    let token_raw = rest
                        .split('&')
                        .find_map(|kv| kv.strip_prefix("token="))
                        .unwrap_or_else(|| {
                            if s.len() > 18 {
                                s[18..].split('&').next().unwrap_or("")
                            } else {
                                ""
                            }
                        });
                    let token = percent_decode_preserve_plus(token_raw);
                    if !token.is_empty() {
                        let _ = app_handle.emit(
                            "account:third_party_token",
                            json!({
                                "thirdpartyType": type_code,
                                "token": token
                            }),
                        );
                    }
                    if let Some(win) = app_handle.get_webview_window(&win_label) {
                        let _ = win.close();
                    }
                    return false;
                }
                true
            })
            .build()?;

        Ok(())
    }

    /// 使用国际服第三方 OAuth Token 登录（对齐 C# HoyoPlayPassportClientOversea.LoginByThirdPartyAsync）。
    pub async fn login_by_third_party_oversea(
        &self,
        thirdparty_type: String,
        token: String,
        verify: Option<String>,
    ) -> AppResult<OverseaLoginResult> {
        let mut headers = hoyoplay_headers(HOYOPLAY_APP_ID_OVERSEA)?;
        if let Some(ref v) = verify {
            if !v.is_empty() {
                headers.insert(
                    "x-rpc-verify",
                    HeaderValue::from_str(v)
                        .map_err(|e| AppError::internal(format!("verify 构造失败：{e}")))?,
                );
            }
        }

        let response = self
            .ctx
            .http()
            .client()
            .post("https://sg-public-api.hoyoverse.com/account/ma-passport/api/appLoginByThirdParty")
            .headers(headers)
            .json(&json!({
                "thirdparty_type": thirdparty_type,
                "token": token
            }))
            .send()
            .await?;

        let rpc_verify = response
            .headers()
            .get("X-Rpc-Verify")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);

        let parsed: HoyolabResponse<LoginResultPayload> = response.json().await?;
        log::info!(
            "login_by_third_party_oversea: retcode={}, msg={}, has_verify={}",
            parsed.retcode,
            parsed.message,
            rpc_verify.is_some()
        );
        if parsed.retcode == -3239 || rpc_verify.is_some() {
            return Ok(OverseaLoginResult {
                user: None,
                aigis: None,
                verify: rpc_verify,
                requires_verify: true,
            });
        }
        let data = parsed.into_result()?;
        let mut creds = creds_from_login_result(data, true)?;
        let user = self.initialize_and_save_user(&mut creds).await?;
        Ok(OverseaLoginResult {
            user: Some(user),
            aigis: None,
            verify: None,
            requires_verify: false,
        })
    }

    /// 解析国际服 X-Rpc-Verify 风控头并获取脱敏邮箱。
    pub async fn parse_oversea_verify(&self, raw_verify: String) -> AppResult<OverseaVerifyInfo> {
        let risk: OverseaRiskHeader = serde_json::from_str(&raw_verify)
            .map_err(|e| AppError::invalid_argument(format!("Verify 头解析失败：{e}")))?;
        let verify_str = risk
            .verify_str
            .ok_or_else(|| AppError::invalid_argument("Verify 头缺少 verify_str"))?;
        let risk_verify: OverseaRiskVerify = serde_json::from_str(&verify_str)
            .map_err(|e| AppError::invalid_argument(format!("verify_str 解析失败：{e}")))?;
        if risk_verify.ticket.trim().is_empty() {
            return Err(AppError::invalid_argument("安全验证缺少 action_ticket"));
        }
        if risk.risk_ticket.trim().is_empty() {
            return Err(AppError::invalid_argument("安全验证缺少 risk_ticket"));
        }

        let headers = hoyoplay_headers(HOYOPLAY_APP_ID_OVERSEA)?;
        let response = self
            .ctx
            .http()
            .client()
            .post("https://sg-public-api.hoyoverse.com/account/ma-verifier/api/getActionTicketInfo")
            .headers(headers)
            .json(&json!({
                "action_type": "verify_for_component",
                "action_ticket": risk_verify.ticket,
            }))
            .send()
            .await?;
        let status = response.status();
        let resp: HoyolabResponse<ActionTicketInfoData> = response.json().await?;
        log::info!(
            "getActionTicketInfo: http_status={}, retcode={}, has_data={}",
            status.as_u16(),
            resp.retcode,
            resp.data.is_some()
        );

        let info = resp.into_result().map_err(|error| match error {
            AppError::Api { code, message } => AppError::Api {
                code,
                message: format!("获取安全验证信息（getActionTicketInfo）失败：{message}"),
            },
            error => error,
        })?;
        Ok(OverseaVerifyInfo {
            risk_ticket: risk.risk_ticket,
            action_ticket: risk_verify.ticket,
            email: info.user_info.email,
        })
    }

    /// 发送国际服风控邮箱验证码。
    pub async fn send_oversea_email_captcha(
        &self,
        action_ticket: String,
        aigis: Option<String>,
    ) -> AppResult<OverseaEmailCaptchaResult> {
        let mut headers = hoyoplay_headers(HOYOPLAY_APP_ID_OVERSEA)?;
        if let Some(ref a) = aigis {
            if !a.is_empty() {
                headers.insert(
                    "x-rpc-aigis",
                    HeaderValue::from_str(a)
                        .map_err(|e| AppError::internal(format!("aigis 构造失败：{e}")))?,
                );
            }
        }

        let response = self
            .ctx
            .http()
            .client()
            .post("https://sg-public-api.hoyoverse.com/account/ma-verifier/api/createEmailCaptchaByActionTicket")
            .headers(headers)
            .json(&json!({
                "action_type": "verify_for_component",
                "action_ticket": action_ticket,
            }))
            .send()
            .await?;

        let rpc_aigis = response
            .headers()
            .get("X-Rpc-Aigis")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);

        let parsed: HoyolabResponse<serde_json::Value> = response.json().await?;
        if parsed.retcode == -3101 || rpc_aigis.is_some() {
            return Ok(OverseaEmailCaptchaResult {
                aigis: rpc_aigis,
                requires_captcha: true,
            });
        }
        if parsed.retcode != 0 {
            return Err(AppError::Api {
                code: parsed.retcode,
                message: parsed.message,
            });
        }
        Ok(OverseaEmailCaptchaResult {
            aigis: None,
            requires_captcha: false,
        })
    }

    /// 提交国际服风控邮箱验证码，返回用于重试登录的 x-rpc-verify 字符串。
    pub async fn submit_oversea_email_captcha(
        &self,
        action_ticket: String,
        captcha: String,
        risk_ticket: String,
    ) -> AppResult<String> {
        let headers = hoyoplay_headers(HOYOPLAY_APP_ID_OVERSEA)?;
        let resp: HoyolabResponse<serde_json::Value> = self
            .ctx
            .http()
            .client()
            .post("https://sg-public-api.hoyoverse.com/account/ma-verifier/api/verifyActionTicketPartly")
            .headers(headers)
            .json(&json!({
                "action_type": "verify_for_component",
                "action_ticket": action_ticket,
                "email_captcha": captcha.trim(),
                "verify_method": 2,
            }))
            .send()
            .await?
            .json()
            .await?;

        if resp.retcode != 0 {
            return Err(AppError::Api {
                code: resp.retcode,
                message: resp.message,
            });
        }

        Ok(serde_json::to_string(&json!({ "risk_ticket": risk_ticket }))?)
    }

    /// 打开 Tauri WebView 窗口用于人机验证或第三方登录页面。
    pub async fn open_login_webview(&self, url: String, title: Option<String>) -> AppResult<()> {
        let parsed = url::Url::parse(&url)
            .map_err(|e| AppError::invalid_argument(format!("WebView URL 无效：{e}")))?;
        let label = format!("auth-webview-{}", unix_now());
        WebviewWindowBuilder::new(self.ctx.app(), label, WebviewUrl::External(parsed))
            .title(title.unwrap_or_else(|| "米哈游安全验证 / 登录".to_owned()))
            .inner_size(480.0, 680.0)
            .center()
            .build()?;
        Ok(())
    }

    /// 打开 Geetest V3/V4 人机验证弹窗（对齐 C# GeetestWebView2ContentProvider）。
    pub async fn open_geetest_webview(&self, raw_aigis: String, is_oversea: bool) -> AppResult<()> {
        let session: AigisSession = serde_json::from_str(&raw_aigis)
            .map_err(|e| AppError::invalid_argument(format!("Aigis 数据解析失败：{e}")))?;
        if session.session_id.trim().is_empty() {
            return Err(AppError::invalid_argument("Aigis 缺少 session_id"));
        }

        let data_val: serde_json::Value = match &session.data {
            serde_json::Value::String(s) => serde_json::from_str(s)
                .map_err(|e| AppError::invalid_argument(format!("Aigis data 解析失败：{e}")))?,
            other => other.clone(),
        };

        let gt = data_val.get("gt").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
        let challenge = data_val.get("challenge").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
        let mut captcha_id = data_val.get("captcha_id").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
        let risk_type = data_val.get("risk_type").and_then(|v| v.as_str()).unwrap_or_default().to_owned();

        if captcha_id.is_empty() && challenge.is_empty() {
            captcha_id = gt.clone();
        }
        let is_v4 = !captcha_id.is_empty();
        log::info!(
            "open_geetest_webview: is_v4={}, is_oversea={}, session_id_len={}, has_gt={}, has_challenge={}, has_captcha_id={}",
            is_v4,
            is_oversea,
            session.session_id.len(),
            !gt.is_empty(),
            !challenge.is_empty(),
            !captcha_id.is_empty()
        );
        if !is_v4 && (gt.is_empty() || challenge.is_empty()) {
            return Err(AppError::invalid_argument("Aigis 缺少 Geetest 验证参数"));
        }

        let html = build_geetest_html(
            is_v4,
            if is_v4 { &captcha_id } else { &gt },
            &challenge,
            &session.session_id,
            &risk_type,
            is_oversea,
        )?;

        let app_handle = self.ctx.app().clone();
        let session_id = session.session_id;
        self.open_geetest_page(html, move |response| {
            let aigis = format!("{};{}", session_id, BASE64.encode(response.as_bytes()));
            let _ = app_handle.emit("account:geetest_verified", json!({ "aigis": aigis }));
        }).await?;
        Ok(())
    }

    pub(crate) async fn verify_game_record_geetest(
        &self,
        gt: &str,
        challenge: &str,
    ) -> AppResult<Option<String>> {
        if gt.is_empty() || challenge.is_empty() {
            return Err(AppError::invalid_argument("战绩验证缺少极验参数"));
        }
        let html = build_geetest_html(false, gt, challenge, "", "", false)?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        let window = self.open_geetest_page(html, move |response| {
            let _ = tx.send(response);
        }).await?;
        let (closed, window_closed) = tokio::sync::oneshot::channel();
        let closed = std::sync::Mutex::new(Some(closed));
        window.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                if let Some(sender) = closed.lock().ok().and_then(|mut sender| sender.take()) {
                    let _ = sender.send(());
                }
            }
        });
        let response = tokio::select! {
            biased;
            result = rx => result.ok(),
            _ = window_closed => None,
            _ = tokio::time::sleep(std::time::Duration::from_secs(180)) => None,
        };
        let _ = window.close();
        Ok(response)
    }

    async fn open_geetest_page(
        &self,
        html: String,
        on_success: impl FnOnce(String) + Send + 'static,
    ) -> AppResult<tauri::WebviewWindow> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let local_url = url::Url::parse(&format!("http://127.0.0.1:{port}/"))
            .map_err(|e| AppError::internal(format!("Geetest 本地 URL 构造失败：{e}")))?;

        let label = format!("geetest-{}", crate::backend::core::hoyolab::random_device_uuid());
        let app_handle = self.ctx.app().clone();
        let win_label = label.clone();
        let mut on_success = Some(on_success);

        let window = WebviewWindowBuilder::new(self.ctx.app(), label, WebviewUrl::External(local_url))
            .title("米哈游安全验证 (Geetest)")
            .inner_size(420.0, 520.0)
            .center()
            .visible(true)
            .focused(true)
            .build()?;

        let listener_task = tauri::async_runtime::spawn(async move {
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(180);
            loop {
                let accept_res = tokio::time::timeout_at(deadline, listener.accept()).await;
                let Ok(Ok((mut stream, _))) = accept_res else {
                    break;
                };
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut content_length: Option<usize> = None;
                let mut header_end: Option<usize> = None;
                loop {
                    let Ok(Ok(n)) = tokio::time::timeout_at(deadline, stream.read(&mut tmp)).await else {
                        break;
                    };
                    if n == 0 || buf.len() + n > 32 * 1024 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if header_end.is_none() {
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = Some(pos + 4);
                            let hdr = String::from_utf8_lossy(&buf[..pos]);
                            for line in hdr.lines() {
                                if let Some((k, v)) = line.split_once(':') {
                                    if k.trim().eq_ignore_ascii_case("content-length") {
                                        content_length = v.trim().parse::<usize>().ok();
                                    }
                                }
                            }
                        }
                    }
                    if let Some(hend) = header_end {
                        let expected = content_length.unwrap_or(0);
                        if buf.len() >= hend + expected {
                            break;
                        }
                    }
                }
                let req = String::from_utf8_lossy(&buf);
                if req.starts_with("POST /submit") {
                    if let Some((_, body)) = req.split_once("\r\n\r\n") {
                        let trimmed = body.trim();
                        if !trimmed.is_empty() {
                            if let Some(callback) = on_success.take() {
                                callback(trimmed.to_owned());
                            }
                        }
                    }
                    let resp = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                    let _ = stream.write_all(resp.as_bytes()).await;
                    if let Some(win) = app_handle.get_webview_window(&win_label) {
                        let _ = win.close();
                    }
                    break;
                } else {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        html.len(),
                        html
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                }
            }
        });

        window.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                listener_task.abort();
            }
        });
        Ok(window)
    }

    /// 移除账号及其关联的游戏角色。
    pub async fn remove_user(&self, aid: String) -> AppResult<()> {
        self.ctx.database().with_connection(|conn| {
            conn.execute("DELETE FROM game_accounts WHERE aid = ?1", [&aid])?;
            conn.execute("DELETE FROM users WHERE aid = ?1", [&aid])?;
            ensure_one_active_role(conn)?;
            Ok(())
        })
    }

    /// 刷新账号凭据与角色列表。
    pub async fn refresh_user(&self, aid: String) -> AppResult<MihoyoUser> {
        let mut creds = self.load_user_by_aid(&aid)?;
        self.initialize_and_save_user(&mut creds).await
    }

    /// 获取当前选中的游戏角色。
    pub async fn get_active_game_account(&self) -> AppResult<Option<GameAccount>> {
        self.ctx.database().with_connection(|conn| {
            conn.query_row(
                "SELECT g.uid, g.nickname, g.region, g.level, g.is_active, u.is_oversea
                 FROM game_accounts g
                 JOIN users u ON g.aid = u.aid
                 WHERE g.is_active = 1
                 LIMIT 1",
                [],
                |row| {
                    Ok(GameAccount {
                        uid: row.get(0)?,
                        nickname: row.get(1)?,
                        region: row.get(2)?,
                        level: row.get(3)?,
                        is_active: row.get::<_, i64>(4)? != 0,
                        is_oversea: row.get::<_, i64>(5)? != 0,
                    })
                },
            )
            .optional()
        })
    }

    /// 切换当前游戏角色。
    pub async fn set_active_game_account(&self, uid: String) -> AppResult<()> {
        self.ctx.database().with_connection(|conn| {
            conn.execute("UPDATE game_accounts SET is_active = 0", [])?;
            let changed = conn.execute(
                "UPDATE game_accounts SET is_active = 1 WHERE uid = ?1",
                [&uid],
            )?;
            if changed == 0 {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            }
            Ok(())
        })
    }

    /// 供其他服务模块读取指定 UID 对应的账号凭据（必要时自动刷新 CookieToken）。
    pub async fn get_credentials_for_uid(&self, uid: &str) -> AppResult<UserCredentials> {
        let mut creds = self.load_credentials_for_uid(uid)?;
        self.ensure_fresh_tokens(&mut creds).await?;
        Ok(creds)
    }

    fn load_credentials_for_uid(&self, uid: &str) -> AppResult<UserCredentials> {
        self.ctx.database().with_connection(|conn| {
            conn.query_row(
                "SELECT u.aid, u.mid, u.nickname, u.avatar, u.is_oversea, u.stoken, u.ltoken, u.cookie_token, u.device_fp, u.cookie_token_updated_at, u.cookie_token_v2
                 FROM users u
                 JOIN game_accounts g ON g.aid = u.aid
                 WHERE g.uid = ?1
                 LIMIT 1",
                [uid],
                row_to_credentials,
            )
        })
    }

    /// 供其他服务模块读取当前激活角色及其账号凭据。
    pub async fn get_active_credentials(&self) -> AppResult<(GameAccount, UserCredentials)> {
        let active = self
            .get_active_game_account()
            .await?
            .ok_or(AppError::Unauthorized)?;
        let creds = self.load_credentials_for_uid(&active.uid)?;
        Ok((active, creds))
    }

    fn load_user_by_aid(&self, aid: &str) -> AppResult<UserCredentials> {
        self.ctx.database().with_connection(|conn| {
            conn.query_row(
                "SELECT aid, mid, nickname, avatar, is_oversea, stoken, ltoken, cookie_token, device_fp, cookie_token_updated_at, cookie_token_v2
                 FROM users WHERE aid = ?1",
                [aid],
                row_to_credentials,
            )
        })
    }

    async fn exchange_v1_stoken(&self, cookie_header: &str) -> AppResult<(String, String)> {
        let body = "{}";
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_str(cookie_header)
                .map_err(|e| AppError::internal(format!("Cookie header 无效：{e}")))?,
        );
        headers.insert("x-rpc-app_id", HeaderValue::from_static(CN_APP_ID));
        headers.insert(
            "DS",
            HeaderValue::from_str(&ds_gen2(SaltType::Prod, true, body, ""))
                .map_err(|e| AppError::internal(format!("DS 构造失败：{e}")))?,
        );

        let resp: HoyolabResponse<LoginResultPayload> = self
            .ctx
            .http()
            .client()
            .post("https://passport-api.mihoyo.com/account/ma-cn-session/app/getTokenBySToken")
            .headers(headers)
            .send()
            .await?
            .json()
            .await?;
        let data = resp.into_result()?;
        Ok((data.token.token, data.user_info.mid))
    }

    async fn ensure_fresh_tokens(&self, creds: &mut UserCredentials) -> AppResult<()> {
        let now = unix_now();
        let need_cookie = creds.cookie_token.is_empty()
            || (!creds.is_oversea && now - creds.cookie_token_updated_at >= 86_400);
        let need_ltoken = creds.ltoken.is_empty();

        if (!need_cookie && !need_ltoken) || creds.stoken.is_empty() {
            return Ok(());
        }

        if creds.is_oversea {
            if need_ltoken {
                creds.ltoken = self.fetch_os_ltoken_by_stoken(creds).await?;
            }
            if need_cookie {
                if let Ok(ct) = self.fetch_os_cookie_token_by_stoken(creds).await {
                    creds.cookie_token = ct;
                    creds.cookie_token_updated_at = now;
                }
            }
        } else {
            if need_ltoken {
                match self.exchange_cn_token(creds, 2).await {
                    Ok(lt) => creds.ltoken = lt,
                    Err(err) => log::warn!("国服换取 LToken 失败：{err}"),
                }
            }
            if need_cookie {
                match self.exchange_cn_token(creds, 4).await {
                    Ok(ct) => {
                        creds.cookie_token = ct;
                        creds.cookie_token_updated_at = now;
                    }
                    Err(err) => log::warn!("国服换取 CookieToken 失败：{err}"),
                }
            }
        }

        let _ = self.ctx.database().with_connection(|conn| {
            conn.execute(
                "UPDATE users SET ltoken = ?1, cookie_token = ?2, cookie_token_updated_at = ?3 WHERE aid = ?4",
                params![creds.ltoken, creds.cookie_token, creds.cookie_token_updated_at, creds.aid],
            )?;
            Ok(())
        });

        Ok(())
    }

    async fn exchange_cn_token(&self, creds: &UserCredentials, dst_type: u8) -> AppResult<String> {
        let body = serde_json::to_string(&json!({
            "dst_token_type": dst_type,
            "src_token": {
                "token": creds.stoken,
                "token_type": 1
            },
            "mid": creds.mid
        }))?;
        let mut headers = passport_mobile_headers();
        if let Some(ref fp) = creds.device_fp {
            if !fp.trim().is_empty() {
                if let Ok(val) = HeaderValue::from_str(fp.trim()) {
                    headers.insert("x-rpc-device_fp", val);
                }
            }
        }
        headers.insert(
            "DS",
            HeaderValue::from_str(&ds_gen2(SaltType::Passport, true, &body, ""))
                .map_err(|e| AppError::internal(format!("DS 构造失败：{e}")))?,
        );

        let resp: HoyolabResponse<CnExchangeResult> = self
            .ctx
            .http()
            .client()
            .post("https://passport-api.mihoyo.com/account/ma-cn-session/app/exchange")
            .headers(headers)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?
            .json()
            .await?;
        let data = resp.into_result()?;
        if let Some(tok) = data.token {
            if !tok.token.is_empty() {
                return Ok(tok.token);
            }
        }
        data.tokens
            .into_iter()
            .find(|t| t.token_type == dst_type)
            .map(|t| t.token)
            .ok_or_else(|| AppError::Api {
                code: -1,
                message: "Token 换取失败".to_owned(),
            })
    }

    async fn fetch_os_cookie_token_by_stoken(&self, creds: &UserCredentials) -> AppResult<String> {
        let cookie = format!("stuid={}; stoken={}", creds.aid, creds.stoken);
        let resp: HoyolabResponse<OsCookieTokenData> = self
            .ctx
            .http()
            .client()
            .post("https://api-account-os.hoyoverse.com/account/auth/api/getCookieAccountInfoBySToken")
            .header(COOKIE, cookie)
            .json(&json!({ "stoken": creds.stoken, "uid": creds.aid }))
            .send()
            .await?
            .json()
            .await?;
        Ok(resp.into_result()?.cookie_token)
    }

    async fn fetch_os_ltoken_by_stoken(&self, creds: &UserCredentials) -> AppResult<String> {
        let cookie = format!("stuid={}; stoken={}", creds.aid, creds.stoken);
        let resp: HoyolabResponse<OsLTokenData> = self
            .ctx
            .http()
            .client()
            .post("https://api-account-os.hoyoverse.com/account/auth/api/getLTokenBySToken")
            .header(COOKIE, cookie)
            .json(&json!({ "stoken": creds.stoken, "uid": creds.aid }))
            .send()
            .await?
            .json()
            .await?;
        log::info!("getLTokenBySToken: retcode={}", resp.retcode);
        if resp.retcode != 0 {
            return Err(AppError::Api {
                code: resp.retcode,
                message: format!("登录后获取国际服 LToken 失败：{}", resp.message),
            });
        }
        Ok(resp.into_result()?.ltoken)
    }

    async fn initialize_and_save_user(&self, creds: &mut UserCredentials) -> AppResult<MihoyoUser> {
        self.ensure_fresh_tokens(creds).await?;

        if let Ok((nickname, avatar)) = self.fetch_user_profile(creds).await {
            creds.nickname = nickname;
            creds.avatar = avatar;
        }
        if creds.nickname.is_empty() {
            creds.nickname = format!("旅行者 {}", creds.aid);
        }

        let roles = self.fetch_game_roles(creds).await?;
        if roles.is_empty() {
            return Err(AppError::not_found("未在该账号下找到原神游戏角色"));
        }

        self.ctx.database().with_connection(|conn| {
            conn.execute(
                "INSERT INTO users (aid, mid, nickname, avatar, is_oversea, stoken, ltoken, cookie_token, device_fp, cookie_token_updated_at, cookie_token_v2)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(aid) DO UPDATE SET
                    mid = excluded.mid,
                    nickname = excluded.nickname,
                    avatar = excluded.avatar,
                    is_oversea = excluded.is_oversea,
                    stoken = CASE WHEN excluded.stoken != '' THEN excluded.stoken ELSE users.stoken END,
                    ltoken = CASE WHEN excluded.ltoken != '' THEN excluded.ltoken ELSE users.ltoken END,
                    cookie_token = CASE WHEN excluded.cookie_token != '' THEN excluded.cookie_token ELSE users.cookie_token END,
                    cookie_token_v2 = CASE WHEN excluded.cookie_token_v2 != '' THEN excluded.cookie_token_v2 ELSE users.cookie_token_v2 END,
                    cookie_token_updated_at = excluded.cookie_token_updated_at",
                params![
                    creds.aid,
                    creds.mid,
                    creds.nickname,
                    creds.avatar,
                    if creds.is_oversea { 1 } else { 0 },
                    creds.stoken,
                    creds.ltoken,
                    creds.cookie_token,
                    creds.device_fp,
                    creds.cookie_token_updated_at,
                    creds.cookie_token_v2
                ],
            )?;

            let active_uid: Option<String> = conn
                .query_row("SELECT uid FROM game_accounts WHERE is_active = 1 LIMIT 1", [], |r| r.get(0))
                .optional()?;

            for role in &roles {
                let is_active = active_uid.as_deref() == Some(role.uid.as_str());
                conn.execute(
                    "INSERT INTO game_accounts (uid, aid, nickname, region, level, is_active)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(uid) DO UPDATE SET
                        aid = excluded.aid,
                        nickname = excluded.nickname,
                        region = excluded.region,
                        level = excluded.level",
                    params![
                        role.uid,
                        creds.aid,
                        role.nickname,
                        role.region,
                        role.level,
                        if is_active { 1 } else { 0 }
                    ],
                )?;
            }

            ensure_one_active_role(conn)?;
            let saved_roles = load_roles_for_aid(conn, &creds.aid, creds.is_oversea)?;
            Ok(MihoyoUser {
                aid: creds.aid.clone(),
                mid: creds.mid.clone(),
                nickname: creds.nickname.clone(),
                avatar: creds.avatar.clone(),
                is_oversea: creds.is_oversea,
                game_accounts: saved_roles,
            })
        })
    }

    async fn fetch_user_profile(&self, creds: &UserCredentials) -> AppResult<(String, Option<String>)> {
        let cookie = build_cookie_for_bbs(creds);
        let url = if creds.is_oversea {
            "https://bbs-api-os.hoyolab.com/community/user/wapi/getUserFullInfo?gid=2"
        } else {
            "https://bbs-api.mihoyo.com/user/wapi/getUserFullInfo?gids=2"
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&user_agent(creds.is_oversea))
                .map_err(|e| AppError::internal(format!("UA 构造失败：{e}")))?,
        );
        headers.insert(
            COOKIE,
            HeaderValue::from_str(&cookie)
                .map_err(|e| AppError::internal(format!("Cookie 构造失败：{e}")))?,
        );
        if !creds.is_oversea {
            headers.insert(REFERER, HeaderValue::from_static("https://bbs.mihoyo.com/"));
        }

        let resp: HoyolabResponse<UserFullInfoWrapper> = self
            .ctx
            .http()
            .client()
            .get(url)
            .headers(headers)
            .send()
            .await?
            .json()
            .await?;
        let data = resp.into_result()?;
        Ok((data.user_info.nickname, data.user_info.avatar_url))
    }

    async fn fetch_game_roles(&self, creds: &UserCredentials) -> AppResult<Vec<GameAccount>> {
        if creds.is_oversea {
            if creds.ltoken.is_empty() {
                return Err(AppError::invalid_argument("查询国际服角色前缺少 LToken"));
            }
            let cookie = format!("ltoken={}; ltuid={}", creds.ltoken, creds.aid);
            let resp: HoyolabResponse<GameRoleList> = self
                .ctx
                .http()
                .client()
                .get("https://api-os-takumi.hoyoverse.com/binding/api/getUserGameRolesByCookie?game_biz=hk4e_global")
                .header(COOKIE, cookie)
                .header(USER_AGENT, user_agent(true))
                .send()
                .await?
                .json()
                .await?;
            log::info!("getUserGameRolesByCookie (oversea): retcode={}", resp.retcode);
            if resp.retcode != 0 {
                return Err(AppError::Api {
                    code: resp.retcode,
                    message: format!("登录后查询国际服角色失败：{}", resp.message),
                });
            }
            let data = resp.into_result()?;
            Ok(data
                .list
                .into_iter()
                .filter(|r| Region::from_region_str(&r.region).is_ok())
                .map(|r| GameAccount {
                    uid: r.game_uid,
                    nickname: r.nickname,
                    region: r.region,
                    level: r.level,
                    is_active: false,
                    is_oversea: true,
                })
                .collect())
        } else {
            let stoken_cookie = format!(
                "stuid={}; stoken={}; mid={}",
                creds.aid, creds.stoken, creds.mid
            );
            let mut headers = HeaderMap::new();
            headers.insert(
                COOKIE,
                HeaderValue::from_str(&stoken_cookie)
                    .map_err(|e| AppError::internal(format!("Cookie 构造失败：{e}")))?,
            );
            headers.insert(
                USER_AGENT,
                HeaderValue::from_str(&user_agent(false))
                    .map_err(|e| AppError::internal(format!("UA 构造失败：{e}")))?,
            );
            headers.insert("x-rpc-client_type", HeaderValue::from_static("2"));
            headers.insert("x-rpc-app_version", HeaderValue::from_static(CN_VERSION));
            headers.insert(REFERER, HeaderValue::from_static("https://app.mihoyo.com"));
            headers.insert(
                "DS",
                HeaderValue::from_str(&ds_gen1(SaltType::K2, true))
                    .map_err(|e| AppError::internal(format!("DS 构造失败：{e}")))?,
            );

            let resp: HoyolabResponse<GameRoleList> = self
                .ctx
                .http()
                .client()
                .get("https://api-takumi.miyoushe.com/binding/api/getUserGameRolesByStoken")
                .headers(headers)
                .send()
                .await?
                .json()
                .await?;
            let data = resp.into_result()?;
            Ok(data
                .list
                .into_iter()
                .filter(|r| r.game_biz.eq_ignore_ascii_case("hk4e_cn") && Region::from_region_str(&r.region).is_ok())
                .map(|r| GameAccount {
                    uid: r.game_uid,
                    nickname: r.nickname,
                    region: r.region,
                    level: r.level,
                    is_active: false,
                    is_oversea: false,
                })
                .collect())
        }
    }
}

pub fn build_cookie_for_bbs(creds: &UserCredentials) -> String {
    let mut parts = Vec::new();
    if !creds.stoken.is_empty() {
        parts.push(format!("stuid={}; stoken={}", creds.aid, creds.stoken));
        if !creds.mid.is_empty() {
            parts.push(format!("mid={}", creds.mid));
        }
    }
    if !creds.ltoken.is_empty() {
        if creds.ltoken.starts_with("v2_") {
            parts.push(format!("ltuid_v2={}; ltoken_v2={}", creds.aid, creds.ltoken));
            if !creds.mid.is_empty() {
                parts.push(format!("ltmid_v2={}", creds.mid));
            }
        } else {
            parts.push(format!("ltuid={}; ltoken={}", creds.aid, creds.ltoken));
            if !creds.is_oversea {
                parts.push(format!("ltuid_v2={}; ltoken_v2={}", creds.aid, creds.ltoken));
                if !creds.mid.is_empty() {
                    parts.push(format!("ltmid_v2={}", creds.mid));
                }
            }
        }
    }
    if !creds.cookie_token.is_empty() {
        if creds.cookie_token.starts_with("v2_") {
            parts.push(format!(
                "account_id_v2={}; cookie_token_v2={}",
                creds.aid, creds.cookie_token
            ));
            if !creds.mid.is_empty() {
                parts.push(format!("account_mid_v2={}", creds.mid));
            }
        } else {
            parts.push(format!(
                "account_id={}; cookie_token={}",
                creds.aid, creds.cookie_token
            ));
            if !creds.is_oversea {
                parts.push(format!(
                    "account_id_v2={}; cookie_token_v2={}",
                    creds.aid, creds.cookie_token
                ));
                if !creds.mid.is_empty() {
                    parts.push(format!("account_mid_v2={}", creds.mid));
                }
            }
        }
    }
    if !creds.cookie_token_v2.is_empty() && creds.cookie_token_v2 != creds.cookie_token {
        parts.push(format!(
            "account_id_v2={}; cookie_token_v2={}",
            creds.aid, creds.cookie_token_v2
        ));
        if !creds.mid.is_empty() {
            parts.push(format!("account_mid_v2={}", creds.mid));
        }
    }
    parts.join("; ")
}

fn hoyoplay_headers(app_id: &'static str) -> AppResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static(HOYOPLAY_USER_AGENT));
    headers.insert("Accept", HeaderValue::from_static("application/json"));
    headers.insert("x-rpc-app_id", HeaderValue::from_static(app_id));
    headers.insert("x-rpc-client_type", HeaderValue::from_static("3"));
    headers.insert(
        "x-rpc-device_id",
        HeaderValue::from_str(device_id_53())
            .map_err(|e| AppError::internal(format!("device_id 构造失败：{e}")))?,
    );
    Ok(headers)
}

fn passport_base_headers(client_type: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("x-rpc-app_id", HeaderValue::from_static(CN_APP_ID));
    if let Ok(ct) = HeaderValue::from_str(client_type) {
        headers.insert("x-rpc-client_type", ct);
    }
    headers.insert("x-rpc-sdk_version", HeaderValue::from_static(PASSPORT_SDK_VERSION));
    headers
}

fn passport_mobile_headers() -> HeaderMap {
    let mut headers = passport_base_headers("2");
    if let Ok(ua) = HeaderValue::from_str(&mobile_user_agent(false)) {
        headers.insert(USER_AGENT, ua);
    }
    headers.insert("x-rpc-app_version", HeaderValue::from_static(CN_VERSION));
    headers.insert("x-rpc-account_version", HeaderValue::from_static(PASSPORT_SDK_VERSION));
    headers.insert("x-rpc-sys_version", HeaderValue::from_static("12"));
    headers.insert(
        "x-rpc-device_id",
        HeaderValue::from_str(default_device_id()).unwrap_or_else(|_| HeaderValue::from_static("0000")),
    );
    headers.insert(
        "x-rpc-lifecycle_id",
        HeaderValue::from_str(default_device_id()).unwrap_or_else(|_| HeaderValue::from_static("0000")),
    );
    headers
}

fn creds_from_login_result(data: LoginResultPayload, is_oversea: bool) -> AppResult<UserCredentials> {
    Ok(UserCredentials {
        aid: data.user_info.aid,
        mid: data.user_info.mid,
        nickname: String::new(),
        avatar: None,
        is_oversea,
        stoken: data.token.token,
        ltoken: String::new(),
        cookie_token: String::new(),
        cookie_token_v2: String::new(),
        device_fp: None,
        cookie_token_updated_at: 0,
    })
}

fn row_to_credentials(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserCredentials> {
    Ok(UserCredentials {
        aid: row.get(0)?,
        mid: row.get(1)?,
        nickname: row.get(2)?,
        avatar: row.get(3)?,
        is_oversea: row.get::<_, i64>(4)? != 0,
        stoken: row.get(5)?,
        ltoken: row.get(6)?,
        cookie_token: row.get(7)?,
        device_fp: row.get(8)?,
        cookie_token_updated_at: row.get(9)?,
        cookie_token_v2: row.get(10)?,
    })
}

fn load_roles_for_aid(
    conn: &rusqlite::Connection,
    aid: &str,
    is_oversea: bool,
) -> rusqlite::Result<Vec<GameAccount>> {
    let mut stmt = conn.prepare(
        "SELECT uid, nickname, region, level, is_active FROM game_accounts WHERE aid = ?1 ORDER BY uid ASC",
    )?;
    let rows = stmt.query_map([aid], |row| {
        Ok(GameAccount {
            uid: row.get(0)?,
            nickname: row.get(1)?,
            region: row.get(2)?,
            level: row.get(3)?,
            is_active: row.get::<_, i64>(4)? != 0,
            is_oversea,
        })
    })?;
    rows.collect()
}

fn ensure_one_active_role(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    let has_active: Option<String> = conn
        .query_row(
            "SELECT uid FROM game_accounts WHERE is_active = 1 LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if has_active.is_none() {
        conn.execute(
            "UPDATE game_accounts SET is_active = 1 WHERE uid = (SELECT uid FROM game_accounts ORDER BY rowid ASC LIMIT 1)",
            [],
        )?;
    }
    Ok(())
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn map_oversea_oauth_lang(lang: &str) -> &'static str {
    let lower = lang.to_ascii_lowercase();
    if lower.starts_with("en") {
        "en-us"
    } else if lower.starts_with("ja") {
        "ja-jp"
    } else if lower.starts_with("ko") {
        "ko-kr"
    } else if lower.contains("tw") || lower.contains("hk") || lower.contains("hant") {
        "zh-tw"
    } else {
        "zh-cn"
    }
}

pub(crate) fn percent_decode_preserve_plus(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn build_geetest_html(
    is_v4: bool,
    gt_or_captcha_id: &str,
    challenge: &str,
    session_id: &str,
    risk_type: &str,
    is_oversea: bool,
) -> AppResult<String> {
    let gt_json = serde_json::to_string(gt_or_captcha_id)?;
    let challenge_json = serde_json::to_string(challenge)?;
    let session_json = serde_json::to_string(session_id)?;
    let risk_json = serde_json::to_string(risk_type)?;
    let api_server = serde_json::to_string(if is_oversea { "api-na.geetest.com" } else { "api.geetest.com" })?;
    let script_src = if is_v4 {
        "https://static.geetest.com/v4/gt4.js"
    } else {
        "https://static.geetest.com/static/js/gt.0.5.0.js"
    };

    Ok(format!(
        r##"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>安全验证</title>
  <style>
    body {{ color-scheme: light dark; font-family: system-ui, sans-serif; margin: 0; }}
    main {{ box-sizing: border-box; min-height: 100vh; display: grid; place-content: center; padding: 1rem; text-align: center; }}
    #geetest-div {{ display: flex; justify-content: center; }}
  </style>
</head>
<body>
  <main>
    <p id="status" role="status">正在加载人机验证...</p>
    <div id="geetest-div"></div>
  </main>
  <script>
    const status = document.getElementById("status");
    const timeout = setTimeout(() => showError(), 20000);
    const showError = () => {{
      clearTimeout(timeout);
      status.hidden = false;
      status.textContent = "人机验证加载失败，请检查网络后关闭重试";
    }};
    const isV4 = {is_v4};
    const loader = document.createElement("script");
    loader.src = "{script_src}";
    loader.onerror = showError;
    loader.onload = () => {{
      const initFn = isV4 ? window.initGeetest4 : window.initGeetest;
      if (typeof initFn !== "function") {{ showError(); return; }}
      const options = isV4 ? {{
        captchaId: {gt_json},
        riskType: {risk_json} || undefined,
        userInfo: JSON.stringify({{ session_id: {session_json} }}),
        protocol: "https://",
        https: true,
        product: "popup",
        onError: showError
      }} : {{
        protocol: "https://",
        gt: {gt_json},
        challenge: {challenge_json},
        new_captcha: true,
        offline: false,
        product: "popup",
        api_server: {api_server}
      }};
      initFn(options, (captcha) => {{
        captcha.onError(showError);
        captcha.onReady(() => {{ clearTimeout(timeout); status.hidden = true; }});
        captcha.onSuccess(() => {{
          const result = captcha.getValidate();
          if (result) {{
            fetch("/submit", {{ method: "POST", body: JSON.stringify(result) }});
          }}
        }});
        captcha.appendTo("#geetest-div");
      }});
    }};
    document.head.appendChild(loader);
  </script>
</body>
</html>"##
    ))
}

#[derive(Debug, Deserialize)]
struct OverseaRiskHeader {
    risk_ticket: String,
    verify_str: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OverseaRiskVerify {
    ticket: String,
}

#[derive(Debug, Deserialize)]
struct ActionTicketInfoData {
    user_info: ActionTicketUserInfo,
}

#[derive(Debug, Deserialize)]
struct ActionTicketUserInfo {
    #[serde(default)]
    email: String,
}

#[derive(Debug, Deserialize)]
struct AigisSession {
    session_id: String,
    #[serde(default)]
    data: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct QrCreateData {
    url: String,
    ticket: String,
}

#[derive(Debug, Deserialize)]
struct QrQueryData {
    status: String,
    #[serde(default)]
    tokens: Option<Vec<LoginTokenData>>,
    #[serde(default)]
    user_info: Option<LoginUserInfoData>,
}

#[derive(Debug, Deserialize)]
struct LoginResultPayload {
    token: LoginTokenData,
    user_info: LoginUserInfoData,
}

#[derive(Debug, Deserialize)]
struct LoginTokenData {
    token: String,
}

#[derive(Debug, Deserialize)]
struct LoginUserInfoData {
    aid: String,
    mid: String,
}

#[derive(Debug, Deserialize)]
struct MobileCaptchaData {
    action_type: String,
}

#[derive(Debug, Deserialize)]
struct CnExchangeResult {
    #[serde(default)]
    token: Option<CnExchangedToken>,
    #[serde(default)]
    tokens: Vec<CnExchangedToken>,
}

#[derive(Debug, Deserialize)]
struct CnExchangedToken {
    #[serde(default)]
    token_type: u8,
    token: String,
}

#[derive(Debug, Deserialize)]
struct OsCookieTokenData {
    cookie_token: String,
}

#[derive(Debug, Deserialize)]
struct OsLTokenData {
    ltoken: String,
}

#[derive(Debug, Deserialize)]
struct UserFullInfoWrapper {
    user_info: UserProfileData,
}

#[derive(Debug, Deserialize)]
struct UserProfileData {
    nickname: String,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GameRoleList {
    list: Vec<GameRoleItem>,
}

#[derive(Debug, Deserialize)]
struct GameRoleItem {
    game_biz: String,
    region: String,
    game_uid: String,
    nickname: String,
    level: u32,
}
