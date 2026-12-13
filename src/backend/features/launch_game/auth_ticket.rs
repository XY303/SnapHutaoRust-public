//! 米哈游 / HoYoLAB 账号免登录启动：一次性 `login_auth_ticket` 申请与注册表快照恢复。

use reqwest::header::{ACCEPT, COOKIE, HeaderMap, HeaderValue, USER_AGENT};
use serde::{Deserialize, Serialize};

use crate::backend::core::hoyolab::{
    HOYOPLAY_APP_ID_CN, HOYOPLAY_APP_ID_OVERSEA, HOYOPLAY_USER_AGENT, HoyolabResponse,
    device_id_53,
};
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::account::model::UserCredentials;

use super::model::GameChannel;

const CN_AUTH_TICKET_URL: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-verifier/app/createAuthTicketByGameBiz";
const OS_AUTH_TICKET_URL: &str =
    "https://sg-public-api.hoyoverse.com/account/ma-verifier/api/createAuthTicketBySToken";

#[cfg(target_os = "windows")]
const CN_REG_SUBKEY: &str = r"Software\miHoYo\原神";
#[cfg(target_os = "windows")]
const OS_REG_SUBKEY: &str = r"Software\miHoYo\Genshin Impact";
#[cfg(target_os = "windows")]
const CN_REG_VALUE_NAME: &str = "MIHOYOSDK_ADL_PROD_CN_h3123967166";
#[cfg(target_os = "windows")]
const OS_REG_VALUE_NAME: &str = "MIHOYOSDK_ADL_PROD_OVERSEA_h1158948810";

#[derive(Debug, Serialize)]
struct CnAuthTicketRequest<'a> {
    game_biz: &'static str,
    mid: &'a str,
    stoken: &'a str,
    uid: i64,
}

#[derive(Debug, Serialize)]
struct OsAuthTicketRequest<'a> {
    biz_name: &'static str,
    mid: &'a str,
    stoken: &'a str,
}

#[derive(Debug, Deserialize)]
struct AuthTicketData {
    ticket: String,
}

/// 拼装传入游戏进程的免登录命令行参数（无前导短横线，使用 `=` 连接）。
pub(super) fn format_auth_ticket_arg(ticket: &str) -> String {
    format!("login_auth_ticket={ticket}")
}

/// 为当前账号申请一次性 `login_auth_ticket`。
///
/// 对齐 C# `HoyoPlayPassportClient` / `HoyoPlayPassportClientOversea` 与 `LaunchExecutionGameIdentityHandler`。
pub(super) async fn create_auth_ticket(
    ctx: &CoreContext,
    creds: &UserCredentials,
    channel: GameChannel,
) -> AppResult<String> {
    validate_account_and_channel(creds, channel)?;

    let client = ctx.http().client();
    let resp: HoyolabResponse<AuthTicketData> = if creds.is_oversea {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(HOYOPLAY_USER_AGENT));
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert(
            "x-rpc-app_id",
            HeaderValue::from_static(HOYOPLAY_APP_ID_OVERSEA),
        );
        headers.insert("x-rpc-client_type", HeaderValue::from_static("3"));
        headers.insert(
            "x-rpc-device_id",
            HeaderValue::from_str(device_id_53())
                .map_err(|e| AppError::internal(format!("构造设备 ID 请求头失败：{e}")))?,
        );

        let body = OsAuthTicketRequest {
            biz_name: "hk4e_global",
            mid: &creds.mid,
            stoken: &creds.stoken,
        };

        client
            .post(OS_AUTH_TICKET_URL)
            .headers(headers)
            .json(&body)
            .send()
            .await?
            .json()
            .await?
    } else {
        let aid_num: i64 = creds
            .aid
            .trim()
            .parse()
            .map_err(|_| AppError::invalid_argument("当前账号的通行证 ID（aid）格式无效"))?;

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(HOYOPLAY_USER_AGENT));
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert("x-rpc-app_id", HeaderValue::from_static(HOYOPLAY_APP_ID_CN));
        headers.insert("x-rpc-client_type", HeaderValue::from_static("3"));

        let ltoken_cookie = build_cn_ltoken_cookie(creds);
        if !ltoken_cookie.is_empty() {
            if let Ok(val) = HeaderValue::from_str(&ltoken_cookie) {
                headers.insert(COOKIE, val);
            }
        }
        if let Some(fp) = creds.device_fp.as_deref().filter(|s| !s.is_empty()) {
            if let Ok(val) = HeaderValue::from_str(fp) {
                headers.insert("x-rpc-device_fp", val);
            }
        }

        let body = CnAuthTicketRequest {
            game_biz: "hk4e_cn",
            mid: &creds.mid,
            stoken: &creds.stoken,
            uid: aid_num,
        };

        client
            .post(CN_AUTH_TICKET_URL)
            .headers(headers)
            .json(&body)
            .send()
            .await?
            .json()
            .await?
    };

    let data = resp.into_result()?;
    if data.ticket.trim().is_empty() {
        return Err(AppError::internal("未获取到有效的免登录票据（ticket 为空）"));
    }
    Ok(data.ticket)
}

fn validate_account_and_channel(creds: &UserCredentials, channel: GameChannel) -> AppResult<()> {
    if channel == GameChannel::Bilibili {
        return Err(AppError::invalid_argument("B 服渠道不支持米哈游账号免登录启动"));
    }
    if creds.is_oversea != (channel == GameChannel::Oversea) {
        return Err(AppError::invalid_argument(
            "当前选中的米哈游账号区服与游戏客户端区服不匹配，无法免登录启动",
        ));
    }
    if creds.stoken.trim().is_empty() || creds.mid.trim().is_empty() {
        return Err(AppError::invalid_argument(
            "当前账号缺少 SToken 或 Mid 凭据，请重新登录后再使用免登录启动",
        ));
    }
    Ok(())
}

fn build_cn_ltoken_cookie(creds: &UserCredentials) -> String {
    if creds.ltoken.trim().is_empty() {
        return String::new();
    }
    format!(
        "ltuid={}; ltoken={}; ltuid_v2={}; ltoken_v2={}; ltmid_v2={}",
        creds.aid, creds.ltoken, creds.aid, creds.ltoken, creds.mid
    )
}

/// 启动前保存的注册表 `MIHOYOSDK_ADL_PROD_*` 快照，用于在游戏退出后恢复。
#[derive(Debug)]
pub(super) struct RegistrySnapshot {
    #[cfg(target_os = "windows")]
    subkey: &'static str,
    #[cfg(target_os = "windows")]
    value_name: &'static str,
    #[cfg(target_os = "windows")]
    raw: winreg::RegValue,
}

impl RegistrySnapshot {
    #[cfg(target_os = "windows")]
    pub(super) fn capture(channel: GameChannel) -> Option<Self> {
        let (subkey, value_name) = match channel {
            GameChannel::Official => (CN_REG_SUBKEY, CN_REG_VALUE_NAME),
            GameChannel::Oversea => (OS_REG_SUBKEY, OS_REG_VALUE_NAME),
            GameChannel::Bilibili => return None,
        };
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let key = hkcu.open_subkey(subkey).ok()?;
        let raw = key.get_raw_value(value_name).ok()?;
        if raw.bytes.is_empty() {
            return None;
        }
        Some(Self {
            subkey,
            value_name,
            raw,
        })
    }

    #[cfg(not(target_os = "windows"))]
    pub(super) fn capture(_channel: GameChannel) -> Option<Self> {
        None
    }

    #[cfg(target_os = "windows")]
    pub(super) fn restore(&self) {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        match hkcu.create_subkey(self.subkey) {
            Ok((key, _)) => {
                if let Err(err) = key.set_raw_value(self.value_name, &self.raw) {
                    log::warn!(
                        "恢复游戏登录注册表快照失败（{}\\{}）：{err}",
                        self.subkey,
                        self.value_name
                    );
                } else {
                    log::info!(
                        "已恢复游戏退出前的注册表登录快照（{}\\{}）",
                        self.subkey,
                        self.value_name
                    );
                }
            }
            Err(err) => {
                log::warn!("打开游戏注册表键失败（{}）：{err}", self.subkey);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub(super) fn restore(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_creds(is_oversea: bool) -> UserCredentials {
        UserCredentials {
            aid: "12345678".to_owned(),
            mid: "test_mid".to_owned(),
            nickname: "Traveler".to_owned(),
            avatar: None,
            is_oversea,
            stoken: "v2_stoken_value".to_owned(),
            ltoken: "v2_ltoken_value".to_owned(),
            cookie_token: String::new(),
            cookie_token_v2: String::new(),
            device_fp: Some("fp123".to_owned()),
            cookie_token_updated_at: 0,
        }
    }

    #[test]
    fn formats_login_auth_ticket_argument() {
        assert_eq!(
            format_auth_ticket_arg("abc123"),
            "login_auth_ticket=abc123"
        );
    }

    #[test]
    fn validates_account_region_against_game_channel() {
        assert!(validate_account_and_channel(&sample_creds(false), GameChannel::Official).is_ok());
        assert!(validate_account_and_channel(&sample_creds(true), GameChannel::Oversea).is_ok());
        assert!(validate_account_and_channel(&sample_creds(false), GameChannel::Oversea).is_err());
        assert!(validate_account_and_channel(&sample_creds(true), GameChannel::Official).is_err());
        assert!(validate_account_and_channel(&sample_creds(false), GameChannel::Bilibili).is_err());
    }

    #[test]
    fn serializes_cn_and_oversea_auth_ticket_payloads() {
        let cn = serde_json::to_value(CnAuthTicketRequest {
            game_biz: "hk4e_cn",
            mid: "m1",
            stoken: "s1",
            uid: 42,
        })
        .unwrap();
        assert_eq!(cn["game_biz"], "hk4e_cn");
        assert_eq!(cn["mid"], "m1");
        assert_eq!(cn["stoken"], "s1");
        assert_eq!(cn["uid"], 42);

        let os = serde_json::to_value(OsAuthTicketRequest {
            biz_name: "hk4e_global",
            mid: "m2",
            stoken: "s2",
        })
        .unwrap();
        assert_eq!(os["biz_name"], "hk4e_global");
        assert_eq!(os["mid"], "m2");
        assert_eq!(os["stoken"], "s2");
    }
}
