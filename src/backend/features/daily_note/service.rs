//! 实时便笺业务逻辑：拉取国服/国际服实时便笺、本地 SQLite 持久化、提醒配置与 Webhook 推送。

use std::sync::Arc;

use chrono::Utc;
use reqwest::header::{ACCEPT, CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT};
use serde::de::{self, Deserializer};
use serde::Deserialize;

use crate::backend::core::hoyolab::{
    CN_VERSION, CookieMap, HoyolabResponse, OS_VERSION, Region, SaltType, default_device_id, ds_gen2,
    user_agent,
};
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::account::model::UserCredentials;
use crate::backend::features::account::AccountService;

use super::fingerprint::ensure_fingerprint;
use super::model::{DailyNote, Expedition, NotifyOptions};

const NOTIFY_OPTIONS_STATE_KEY: &str = "daily_note.notify_options";

pub struct DailyNoteService {
    ctx: Arc<CoreContext>,
}

impl DailyNoteService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self { ctx }
    }

    /// 列出已添加的便笺（附带角色名称、区服与等级）。
    pub async fn list(&self) -> AppResult<Vec<DailyNote>> {
        self.load_all_from_db()
    }

    /// 添加角色便笺并立即拉取最新数据。
    pub async fn add(&self, uid: String) -> AppResult<DailyNote> {
        let uid = uid.trim().to_owned();
        if uid.is_empty() {
            return Err(AppError::invalid_argument("UID 不能为空"));
        }
        let note = self.fetch_and_save(&uid).await?;
        Ok(note)
    }

    /// 移除角色便笺。
    pub async fn remove(&self, uid: String) -> AppResult<()> {
        let uid = uid.trim().to_owned();
        self.ctx.database().with_connection(|conn| {
            conn.execute("DELETE FROM daily_notes WHERE uid = ?1", [&uid])?;
            Ok(())
        })
    }

    /// 刷新便笺，`uid` 为空时刷新全部已追踪角色（若尚未添加任何便笺则自动添加当前激活角色）。
    pub async fn refresh(&self, uid: Option<String>) -> AppResult<Vec<DailyNote>> {
        if let Some(target_uid) = uid.map(|u| u.trim().to_owned()).filter(|u| !u.is_empty()) {
            self.fetch_and_save(&target_uid).await?;
            return self.load_all_from_db();
        }

        let mut tracked_uids = self.list_tracked_uids()?;
        if tracked_uids.is_empty() {
            let account_svc = AccountService::new(self.ctx.clone());
            if let Some(active) = account_svc.get_active_game_account().await? {
                tracked_uids.push(active.uid);
            }
        }

        let mut last_err: Option<AppError> = None;
        let mut refreshed_any = false;
        for target_uid in tracked_uids {
            match self.fetch_and_save(&target_uid).await {
                Ok(_) => refreshed_any = true,
                Err(err) => {
                    log::warn!("刷新 UID {target_uid} 实时便笺失败：{err}");
                    last_err = Some(err);
                }
            }
        }

        if !refreshed_any {
            if let Some(err) = last_err {
                return Err(err);
            }
        }

        self.load_all_from_db()
    }

    /// 读取提醒设置。
    pub async fn get_notify_options(&self) -> AppResult<NotifyOptions> {
        self.load_notify_options()
    }

    /// 保存提醒设置。
    pub async fn save_notify_options(&self, mut options: NotifyOptions) -> AppResult<()> {
        if let Some(ref url) = options.webhook_url {
            let trimmed = url.trim();
            if trimmed.is_empty() {
                options.webhook_url = None;
            } else {
                let parsed = url::Url::parse(trimmed)
                    .map_err(|_| AppError::invalid_argument("Webhook 地址格式无效"))?;
                if parsed.scheme() != "http" && parsed.scheme() != "https" {
                    return Err(AppError::invalid_argument("Webhook 地址必须使用 http 或 https 协议"));
                }
                options.webhook_url = Some(trimmed.to_owned());
            }
        }
        if options.refresh_interval_secs < 300 {
            options.refresh_interval_secs = 300;
        }
        let json = serde_json::to_string(&options)?;
        self.ctx.database().set(NOTIFY_OPTIONS_STATE_KEY, &json)
    }

    fn load_notify_options(&self) -> AppResult<NotifyOptions> {
        match self.ctx.database().get(NOTIFY_OPTIONS_STATE_KEY)? {
            Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_default()),
            None => Ok(NotifyOptions::default()),
        }
    }

    fn list_tracked_uids(&self) -> AppResult<Vec<String>> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt =
                conn.prepare("SELECT uid FROM daily_notes ORDER BY updated_at DESC, uid ASC")?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    fn load_all_from_db(&self) -> AppResult<Vec<DailyNote>> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT d.uid, d.data_json, d.updated_at,
                        COALESCE(g.nickname, ''), COALESCE(g.region, ''), COALESCE(g.level, 0)
                 FROM daily_notes d
                 LEFT JOIN game_accounts g ON g.uid = d.uid
                 ORDER BY COALESCE(g.is_active, 0) DESC, d.updated_at DESC, d.uid ASC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    let uid: String = row.get(0)?;
                    let data_json: String = row.get(1)?;
                    let updated_at: i64 = row.get(2)?;
                    let nickname: String = row.get(3)?;
                    let region: String = row.get(4)?;
                    let level: u32 = row.get(5)?;
                    let mut note: DailyNote =
                        serde_json::from_str(&data_json).unwrap_or_default();
                    note.uid = uid;
                    note.updated_at = updated_at;
                    if !nickname.is_empty() {
                        note.nickname = nickname;
                    }
                    if !region.is_empty() {
                        note.region = region;
                    }
                    if level > 0 {
                        note.level = level;
                    }
                    Ok(note)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    fn save_to_db(&self, note: &DailyNote) -> AppResult<()> {
        let data_json = serde_json::to_string(note)?;
        self.ctx.database().with_connection(|conn| {
            conn.execute(
                "INSERT INTO daily_notes (uid, data_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(uid) DO UPDATE SET
                   data_json = excluded.data_json,
                   updated_at = excluded.updated_at",
                rusqlite::params![note.uid, data_json, note.updated_at],
            )?;
            Ok(())
        })
    }

    fn load_role_meta(&self, uid: &str) -> AppResult<(String, String, u32)> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT nickname, region, level FROM game_accounts WHERE uid = ?1 LIMIT 1",
            )?;
            let mut rows = stmt.query([uid])?;
            if let Some(row) = rows.next()? {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            } else {
                Ok((String::new(), String::new(), 0))
            }
        })
    }

    async fn fetch_and_save(&self, uid: &str) -> AppResult<DailyNote> {
        let account_svc = AccountService::new(self.ctx.clone());
        let mut creds = account_svc.get_credentials_for_uid(uid).await?;
        let region = Region::from_uid(uid)?;
        let is_oversea = region.is_oversea();
        if creds.is_oversea != is_oversea {
            return Err(AppError::invalid_argument("实时便笺角色区服与登录账号不一致"));
        }
        prepare_record_device(&self.ctx, &mut creds).await;
        let query = format!("role_id={uid}&server={}", region.as_str());
        let client = self.ctx.http().client();

        // C# 在实时便笺前先请求 index。业务错误仍由各自的响应处理。
        let _: HoyolabResponse<serde_json::Value> =
            query_game_record(&client, &account_svc, &creds, &query, "index").await?;
        let resp: HoyolabResponse<DailyNoteRaw> =
            query_game_record(&client, &account_svc, &creds, &query, "dailyNote").await?;

        if !is_oversea && resp.retcode == 5003 {
            log::warn!(
                "国服实时便笺返回 5003（server={}，设备指纹={}）",
                region.as_str(),
                creds.device_fp.as_deref().is_some_and(|fp| !fp.is_empty())
            );
            return Err(AppError::Api {
                code: 5003,
                message: "米游社暂未返回实时便笺数据。请用同一账号在米游社 App 打开实时便笺，按官方提示处理后再刷新。"
                    .to_owned(),
            });
        }
        if resp.retcode == 1034 {
            return Err(AppError::Api {
                code: 1034,
                message: "米游社实时便笺需要安全验证。请完成验证后重试。".to_owned(),
            });
        }
        if resp.retcode == 10102 {
            return Err(AppError::Api {
                code: 10102,
                message: "该角色未开启实时便笺展示，请先在米游社 / HoYoLAB 中开启实时便笺开关"
                    .to_owned(),
            });
        }

        let raw = resp.into_result()?;
        let (nickname, db_region, level) = self.load_role_meta(uid)?;
        let mut note = raw.into_daily_note(uid.to_owned(), Utc::now().timestamp_millis());
        note.nickname = nickname;
        note.region = if db_region.is_empty() {
            region.as_str().to_owned()
        } else {
            db_region
        };
        note.level = level;

        self.save_to_db(&note)?;
        self.try_post_webhook(&note);

        Ok(note)
    }

    fn try_post_webhook(&self, note: &DailyNote) {
        let Ok(options) = self.load_notify_options() else {
            return;
        };
        let Some(url) = options.webhook_url.filter(|u| !u.trim().is_empty()) else {
            return;
        };
        let client = self.ctx.http().client().clone();
        let uid = note.uid.clone();
        let payload = note.clone();
        tokio::spawn(async move {
            let res = client
                .post(&url)
                .header("x-uid", &uid)
                .json(&payload)
                .send()
                .await;
            if let Err(err) = res {
                log::warn!("实时便笺 Webhook 推送失败 ({url}): {err}");
            }
        });
    }
}

fn game_record_cookie(creds: &UserCredentials) -> String {
    let mut cookie = CookieMap::default();
    // 国服换票会更新 cookie_token，旧记录里的独立 v2 字段仅用于补缺。
    let cookie_token = if creds.cookie_token.is_empty() && !creds.is_oversea {
        &creds.cookie_token_v2
    } else {
        &creds.cookie_token
    };

    // 与 C# CookieType.Cookie 一致，仅发送 LToken 和 CookieToken。
    for (token, id_key, token_key, mid_key) in [
        (&creds.ltoken, "ltuid", "ltoken", "ltmid_v2"),
        (cookie_token, "account_id", "cookie_token", "account_mid_v2"),
    ] {
        if token.is_empty() || token.starts_with("v2_") == creds.is_oversea {
            continue;
        }
        if !creds.is_oversea {
            cookie.set(format!("{id_key}_v2"), &creds.aid);
            cookie.set(format!("{token_key}_v2"), token);
            if !creds.mid.is_empty() {
                cookie.set(mid_key, &creds.mid);
            }
        } else {
            cookie.set(id_key, &creds.aid);
            cookie.set(token_key, token);
        }
    }
    cookie.to_header_string()
}

const CN_RECORD: &str = "https://api-takumi-record.mihoyo.com/game_record/app";
const OS_RECORD: &str = "https://bbs-api-os.hoyolab.com/game_record/app";

fn game_record_url(is_oversea: bool, resource: &str) -> String {
    let base = if is_oversea { OS_RECORD } else { CN_RECORD };
    format!("{base}/genshin/api/{resource}")
}

pub(crate) async fn prepare_record_device(ctx: &CoreContext, creds: &mut UserCredentials) {
    static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    if !creds.is_oversea {
        let _guard = LOCK.lock().await;
        if let Err(error) = ensure_fingerprint(ctx, creds).await {
            log::warn!("国服设备指纹初始化失败：{error}");
        }
    }
}

pub(crate) async fn query_game_record<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    accounts: &AccountService,
    creds: &UserCredentials,
    query: &str,
    resource: &str,
) -> AppResult<HoyolabResponse<T>> {
    let endpoint = game_record_url(creds.is_oversea, resource);
    let url = format!("{endpoint}?{query}");

    let request = |challenge: Option<&str>| game_record_request(client, creds, &url, query, resource, challenge);
    send_record(client, accounts, creds, &endpoint, request).await
}

pub(crate) async fn post_game_record<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    accounts: &AccountService,
    creds: &UserCredentials,
    resource: &str,
    data: &serde_json::Value,
) -> AppResult<T> {
    let endpoint = game_record_url(creds.is_oversea, resource);
    // 签名与实际发送的 JSON 必须逐字节一致，验证重试时重新签名。
    let body = data.to_string();
    let request = |challenge: Option<&str>| {
        character_request(client, creds, &endpoint, &body, resource, challenge)
    };
    send_record(client, accounts, creds, &endpoint, request).await?.into_result()
}

fn character_request(
    client: &reqwest::Client,
    creds: &UserCredentials,
    endpoint: &str,
    body: &str,
    resource: &str,
    challenge: Option<&str>,
) -> AppResult<reqwest::RequestBuilder> {
    let headers = record_headers(creds, body, "", resource, challenge)?;
    Ok(client.post(endpoint).headers(headers)
        .header(CONTENT_TYPE, "application/json").body(body.to_owned()))
}

async fn send_record<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    accounts: &AccountService,
    creds: &UserCredentials,
    endpoint: &str,
    request: impl Fn(Option<&str>) -> AppResult<reqwest::RequestBuilder>,
) -> AppResult<HoyolabResponse<T>> {
    let first: HoyolabResponse<T> = request(None)?.send().await?.json().await?;
    if !creds.is_oversea && first.retcode == 1034 {
        match verify_record_challenge(client, accounts, creds, endpoint).await {
            Ok(Some(challenge)) => return Ok(request(Some(&challenge))?.send().await?.json().await?),
            Ok(None) => {}
            Err(error) => log::warn!("国服战绩验证未完成：{error}"),
        }
    }
    Ok(first)
}

fn game_record_request(
    client: &reqwest::Client,
    creds: &UserCredentials,
    url: &str,
    query: &str,
    resource: &str,
    challenge: Option<&str>,
) -> AppResult<reqwest::RequestBuilder> {
    Ok(client.get(url).headers(record_headers(creds, "", query, resource, challenge)?))
}

fn record_headers(
    creds: &UserCredentials,
    body: &str,
    query: &str,
    resource: &str,
    challenge: Option<&str>,
) -> AppResult<HeaderMap> {
    let mut headers = rpc_headers(creds, body, query)?;
    if !creds.is_oversea {
        headers.insert(REFERER, HeaderValue::from_static("https://webstatic.mihoyo.com/"));
        if resource == "dailyNote" {
            headers.insert("x-rpc-tool_verison", HeaderValue::from_static("v5.0.1-ys"));
        }
    }
    if let Some(value) = challenge {
        headers.insert("x-rpc-challenge", HeaderValue::from_str(value)
            .map_err(|_| AppError::internal("战绩验证返回了无效的 challenge"))?);
    }
    Ok(headers)
}

#[derive(Deserialize)]
struct RecordChallenge {
    gt: String,
    challenge: String,
}

#[derive(Deserialize)]
struct RecordVerification {
    challenge: String,
}

#[derive(Deserialize)]
struct GeetestAnswer {
    geetest_challenge: String,
    geetest_validate: String,
}

async fn verify_record_challenge(
    client: &reqwest::Client,
    accounts: &AccountService,
    creds: &UserCredentials,
    endpoint: &str,
) -> AppResult<Option<String>> {
    let headers = |body: &str, query: &str| -> AppResult<HeaderMap> {
        let mut headers = rpc_headers(creds, body, query)?;
        headers.insert("x-rpc-challenge_game", HeaderValue::from_static("2"));
        headers.insert("x-rpc-challenge_path", HeaderValue::from_str(endpoint)
            .map_err(|_| AppError::internal("战绩验证路径无效"))?);
        Ok(headers)
    };
    let challenge = client.get(format!("{CN_RECORD}/card/wapi/createVerification?is_high=true"))
        .headers(headers("", "is_high=true")?)
        .send().await?.json::<HoyolabResponse<RecordChallenge>>().await?.into_result()?;
    let Some(answer) = accounts.verify_game_record_geetest(&challenge.gt, &challenge.challenge).await? else {
        return Ok(None);
    };
    let answer: GeetestAnswer = serde_json::from_str(&answer)
        .map_err(|_| AppError::invalid_argument("极验返回的数据无效"))?;
    if answer.geetest_challenge.is_empty() || answer.geetest_validate.is_empty() {
        return Ok(None);
    }
    let body = serde_json::json!({
        "geetest_challenge": answer.geetest_challenge,
        "geetest_validate": answer.geetest_validate,
        "geetest_seccode": format!("{}|jordan", answer.geetest_validate)
    }).to_string();
    let verified = client.post(format!("{CN_RECORD}/card/wapi/verifyVerification"))
        .headers(headers(&body, "")?)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send().await?.json::<HoyolabResponse<RecordVerification>>().await?.into_result()?;
    Ok(Some(verified.challenge).filter(|value| !value.is_empty()))
}

fn rpc_headers(creds: &UserCredentials, body: &str, query: &str) -> AppResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    let cookie = game_record_cookie(creds);
    if !cookie.is_empty() {
        let mut value = HeaderValue::from_str(&cookie)
            .map_err(|_| AppError::internal("实时便笺 Cookie 请求头无效"))?;
        value.set_sensitive(true);
        headers.insert(COOKIE, value);
    }
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert(
        USER_AGENT,
        HeaderValue::from_str(&user_agent(creds.is_oversea))
            .map_err(|e| AppError::internal(format!("UA header 无效：{e}")))?,
    );
    headers.insert(
        "x-rpc-device_id",
        HeaderValue::from_str(default_device_id())
            .map_err(|e| AppError::internal(format!("device_id header 无效：{e}")))?,
    );
    if let Some(fp) = creds.device_fp.as_deref().filter(|value| !value.trim().is_empty()) {
        let value = HeaderValue::from_str(fp.trim())
            .map_err(|_| AppError::internal("实时便笺设备指纹请求头无效"))?;
        headers.insert("x-rpc-device_fp", value);
    }

    let (version, salt) = if creds.is_oversea {
        headers.insert("x-rpc-language", HeaderValue::from_static("zh-cn"));
        (OS_VERSION, SaltType::OsX4)
    } else {
        (CN_VERSION, SaltType::X4)
    };
    headers.insert("x-rpc-app_version", HeaderValue::from_static(version));
    headers.insert("x-rpc-client_type", HeaderValue::from_static("5"));
    headers.insert(
        "DS",
        HeaderValue::from_str(&ds_gen2(salt, false, body, query))
            .map_err(|e| AppError::internal(format!("DS header 无效：{e}")))?,
    );
    Ok(headers)
}

fn deserialize_u64_flexible<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    struct Visitor;
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = u64;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("u64 or numeric string")
        }
        fn visit_u64<E>(self, v: u64) -> Result<u64, E> {
            Ok(v)
        }
        fn visit_i64<E>(self, v: i64) -> Result<u64, E> {
            Ok(v.max(0) as u64)
        }
        fn visit_str<E>(self, v: &str) -> Result<u64, E> {
            Ok(v.trim().parse::<u64>().unwrap_or(0))
        }
    }
    deserializer.deserialize_any(Visitor)
}

fn deserialize_f64_flexible<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    struct Visitor;
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = f64;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("f64 or numeric string")
        }
        fn visit_f64<E>(self, v: f64) -> Result<f64, E> {
            Ok(v)
        }
        fn visit_u64<E>(self, v: u64) -> Result<f64, E> {
            Ok(v as f64)
        }
        fn visit_i64<E>(self, v: i64) -> Result<f64, E> {
            Ok(v as f64)
        }
        fn visit_str<E>(self, v: &str) -> Result<f64, E> {
            Ok(v.trim().parse::<f64>().unwrap_or(0.0))
        }
    }
    deserializer.deserialize_any(Visitor)
}

#[derive(Debug, Deserialize)]
struct DailyNoteRaw {
    #[serde(default)]
    current_resin: u32,
    #[serde(default = "default_max_resin")]
    max_resin: u32,
    #[serde(default, deserialize_with = "deserialize_u64_flexible")]
    resin_recovery_time: u64,
    #[serde(default)]
    finished_task_num: u32,
    #[serde(default = "default_total_tasks")]
    total_task_num: u32,
    #[serde(default)]
    is_extra_task_reward_received: bool,
    #[serde(default)]
    remain_resin_discount_num: u32,
    #[serde(default = "default_discount_limit")]
    resin_discount_num_limit: u32,
    #[serde(default)]
    current_expedition_num: u32,
    #[serde(default)]
    max_expedition_num: u32,
    #[serde(default)]
    expeditions: Vec<ExpeditionRaw>,
    #[serde(default)]
    current_home_coin: u32,
    #[serde(default)]
    max_home_coin: u32,
    #[serde(default, deserialize_with = "deserialize_u64_flexible")]
    home_coin_recovery_time: u64,
    #[serde(default)]
    transformer: Option<TransformerRaw>,
    #[serde(default)]
    daily_task: Option<DailyTaskRaw>,
}

fn default_max_resin() -> u32 {
    200
}

fn default_total_tasks() -> u32 {
    4
}

fn default_discount_limit() -> u32 {
    3
}

#[derive(Debug, Deserialize)]
struct ExpeditionRaw {
    #[serde(default)]
    avatar_side_icon: String,
    #[serde(default)]
    status: String,
    #[serde(default, deserialize_with = "deserialize_u64_flexible")]
    remained_time: u64,
}

#[derive(Debug, Deserialize)]
struct TransformerRaw {
    #[serde(default)]
    obtained: bool,
    #[serde(default)]
    recovery_time: Option<RecoveryTimeRaw>,
}

#[derive(Debug, Default, Deserialize)]
struct RecoveryTimeRaw {
    #[serde(rename = "Day", default)]
    day: u64,
    #[serde(rename = "Hour", default)]
    hour: u64,
    #[serde(rename = "Minute", default)]
    minute: u64,
    #[serde(rename = "Second", default)]
    second: u64,
    #[serde(default)]
    reached: bool,
}

#[derive(Debug, Deserialize)]
struct DailyTaskRaw {
    #[serde(default)]
    attendance_visible: bool,
    #[serde(default, deserialize_with = "deserialize_f64_flexible")]
    stored_attendance: f64,
    #[serde(default, deserialize_with = "deserialize_u64_flexible")]
    stored_attendance_refresh_countdown: u64,
}

impl DailyNoteRaw {
    fn into_daily_note(self, uid: String, updated_at: i64) -> DailyNote {
        let (transformer_obtained, transformer_ready, transformer_recovery_secs, transformer_recovery_text) =
            match self.transformer {
                Some(t) if t.obtained => {
                    let rt = t.recovery_time.unwrap_or_default();
                    if rt.reached {
                        (true, true, 0, "已就绪".to_owned())
                    } else {
                        let secs = rt.day * 86400 + rt.hour * 3600 + rt.minute * 60 + rt.second;
                        (true, false, secs, format_transformer_remaining(&rt))
                    }
                }
                _ => (false, false, 0, "未获取".to_owned()),
            };

        let (attendance_visible, stored_attendance, stored_attendance_refresh_secs) =
            match self.daily_task {
                Some(dt) => (
                    dt.attendance_visible,
                    dt.stored_attendance,
                    dt.stored_attendance_refresh_countdown,
                ),
                None => (false, 0.0, 0),
            };

        let expeditions = self
            .expeditions
            .into_iter()
            .map(|e| {
                let finished = e.status.eq_ignore_ascii_case("Finished") || e.remained_time == 0;
                Expedition {
                    avatar_icon: e.avatar_side_icon,
                    remaining_secs: if finished { 0 } else { e.remained_time },
                    finished,
                }
            })
            .collect();

        DailyNote {
            uid,
            nickname: String::new(),
            region: String::new(),
            level: 0,
            current_resin: self.current_resin,
            max_resin: self.max_resin,
            resin_recovery_secs: self.resin_recovery_time,
            home_coin: self.current_home_coin,
            max_home_coin: self.max_home_coin,
            home_coin_recovery_secs: self.home_coin_recovery_time,
            finished_tasks: self.finished_task_num,
            total_tasks: self.total_task_num,
            is_extra_task_reward_received: self.is_extra_task_reward_received,
            attendance_visible,
            stored_attendance,
            stored_attendance_refresh_secs,
            remain_discounts: self.remain_resin_discount_num,
            resin_discount_limit: self.resin_discount_num_limit,
            transformer_obtained,
            transformer_ready,
            transformer_recovery_secs,
            transformer_recovery_text,
            current_expedition_num: self.current_expedition_num,
            max_expedition_num: self.max_expedition_num,
            expeditions,
            updated_at,
        }
    }
}

fn format_transformer_remaining(rt: &RecoveryTimeRaw) -> String {
    if rt.day > 0 {
        format!("{}天{}小时", rt.day, rt.hour)
    } else if rt.hour > 0 {
        format!("{}小时{}分", rt.hour, rt.minute)
    } else if rt.minute > 0 {
        format!("{}分钟", rt.minute)
    } else {
        format!("{}秒", rt.second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cn_game_record_sends_only_single_cookie_token_and_ltoken_with_matching_keys() {
        let creds = UserCredentials {
            aid: "42".into(),
            mid: "example-mid".into(),
            nickname: String::new(),
            avatar: None,
            is_oversea: false,
            stoken: "passport-only".into(),
            ltoken: "v2_ltoken".into(),
            cookie_token: "v2_current".into(),
            cookie_token_v2: "v2_old".into(),
            device_fp: Some("example-fingerprint".into()),
            cookie_token_updated_at: 0,
        };
        let headers = rpc_headers(&creds, "", "role_id=100000001&server=cn_gf01")
            .unwrap();
        let cookie = CookieMap::parse(headers[COOKIE].to_str().unwrap());
        assert_eq!(cookie.0.len(), 6);
        assert_eq!(cookie.get("ltoken_v2"), Some("v2_ltoken"));
        assert_eq!(cookie.get("ltuid_v2"), Some("42"));
        assert_eq!(cookie.get("ltmid_v2"), Some("example-mid"));
        assert_eq!(cookie.get("cookie_token_v2"), Some("v2_current"));
        assert_eq!(cookie.get("account_id_v2"), Some("42"));
        assert_eq!(cookie.get("account_mid_v2"), Some("example-mid"));
        assert_eq!(headers["x-rpc-device_fp"], "example-fingerprint");
    }

    #[test]
    fn game_record_routes_and_headers_match_each_region() {
        let mut creds = UserCredentials {
            aid: "42".into(),
            mid: "example-mid".into(),
            nickname: String::new(),
            avatar: None,
            is_oversea: false,
            stoken: "passport-only".into(),
            ltoken: "v2_ltoken".into(),
            cookie_token: "v2_cookie".into(),
            cookie_token_v2: String::new(),
            device_fp: None,
            cookie_token_updated_at: 0,
        };
        let client = reqwest::Client::new();
        for (overseas, region) in [(false, "cn_qd01"), (true, "os_asia")] {
            creds.is_oversea = overseas;
            if overseas {
                creds.ltoken = "legacy-ltoken".into();
                creds.cookie_token = "legacy-cookie".into();
            }
            let query = format!("role_id=500000001&server={region}");
            for resource in ["character/list", "character/detail"] {
                let endpoint = game_record_url(overseas, resource);
                let body = serde_json::json!({"server":region,"role_id":"500000001","sort_type":1}).to_string();
                let request = character_request(&client, &creds, &endpoint, &body, resource,
                    (!overseas).then_some("verified-challenge")).unwrap().build().unwrap();
                assert_eq!(request.method(), reqwest::Method::POST);
                assert_eq!(request.url().path(), format!("/game_record/app/genshin/api/{resource}"));
                assert_eq!(request.url().host_str(), Some(if overseas {
                    "bbs-api-os.hoyolab.com"
                } else { "api-takumi-record.mihoyo.com" }));
                assert_eq!(request.body().unwrap().as_bytes(), Some(body.as_bytes()));
                let headers = request.headers();
                assert_eq!(headers[CONTENT_TYPE], "application/json");
                assert!(headers.contains_key("DS"));
                assert_eq!(headers.contains_key("x-rpc-challenge"), !overseas);
                assert_eq!(headers.contains_key(REFERER), !overseas);
            }
            for resource in ["index", "dailyNote"] {
                let endpoint = game_record_url(overseas, resource);
                let request = game_record_request(
                    &client, &creds, &format!("{endpoint}?{query}"), &query, resource,
                    (!overseas).then_some("verified-challenge"),
                ).unwrap().build().unwrap();
                assert_eq!(request.url().path(), format!("/game_record/app/genshin/api/{resource}"));
                assert_eq!(request.url().query(), Some(query.as_str()));
                let headers = request.headers();
                assert_eq!(headers[ACCEPT], "application/json");
                assert_eq!(headers["x-rpc-client_type"], "5");
                assert_eq!(headers.contains_key("x-rpc-language"), overseas);
                assert_eq!(headers.contains_key(REFERER), !overseas);
                assert_eq!(headers.contains_key("x-rpc-tool_verison"), !overseas && resource == "dailyNote");
                assert_eq!(headers.contains_key("x-rpc-challenge"), !overseas);
                let cookie = CookieMap::parse(headers[COOKIE].to_str().unwrap());
                assert!(cookie.get("stoken").is_none());
                assert_eq!(cookie.get("ltoken"), overseas.then_some("legacy-ltoken"));
                assert_eq!(cookie.get("cookie_token"), overseas.then_some("legacy-cookie"));
            }
        }
    }


    #[test]
    fn parses_daily_note_with_string_and_numeric_fields() {
        let sample = r#"{
            "current_resin": 145,
            "max_resin": 200,
            "resin_recovery_time": "26400",
            "finished_task_num": 4,
            "total_task_num": 4,
            "is_extra_task_reward_received": true,
            "remain_resin_discount_num": 2,
            "resin_discount_num_limit": 3,
            "current_expedition_num": 5,
            "max_expedition_num": 5,
            "expeditions": [
                {"avatar_side_icon": "https://example.com/a.png", "status": "Finished", "remained_time": "0"},
                {"avatar_side_icon": "https://example.com/b.png", "status": "Ongoing", "remained_time": "3600"}
            ],
            "current_home_coin": 1800,
            "max_home_coin": 2400,
            "home_coin_recovery_time": "72000",
            "transformer": {
                "obtained": true,
                "recovery_time": {"Day": 3, "Hour": 5, "Minute": 12, "Second": 0, "reached": false}
            },
            "daily_task": {
                "attendance_visible": true,
                "stored_attendance": "124.5",
                "stored_attendance_refresh_countdown": 864000
            }
        }"#;

        let raw: DailyNoteRaw = serde_json::from_str(sample).expect("parse daily note");
        let note = raw.into_daily_note("1817780981".to_owned(), 1700000000000);
        assert_eq!(note.current_resin, 145);
        assert_eq!(note.resin_recovery_secs, 26400);
        assert_eq!(note.home_coin_recovery_secs, 72000);
        assert_eq!(note.expeditions.len(), 2);
        assert!(note.expeditions[0].finished);
        assert!(!note.expeditions[1].finished);
        assert_eq!(note.expeditions[1].remaining_secs, 3600);
        assert!(note.transformer_obtained);
        assert!(!note.transformer_ready);
        assert_eq!(note.transformer_recovery_text, "3天5小时");
        assert!(note.attendance_visible);
        assert!((note.stored_attendance - 124.5).abs() < 1e-6);
    }
}
