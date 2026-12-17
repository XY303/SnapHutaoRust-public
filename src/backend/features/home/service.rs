//! 主页业务逻辑：游戏公告拉取与米游社/HoYoLAB 每日签到、补签。

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use chrono::NaiveDateTime;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, USER_AGENT};
use serde::Deserialize;
use serde_json::json;

use crate::backend::core::hoyolab::{
    CN_LUNA_ACT_ID, CN_VERSION, HoyolabResponse, OS_SOL_ACT_ID, Region, SaltType, ds_gen1,
    mobile_user_agent, user_agent,
};
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::account::model::UserCredentials;
use crate::backend::features::account::{AccountService, build_cookie_for_bbs};

use super::model::{
    Announcement, AnnouncementKind, LauncherBackground, SignInReward, SignInStatus,
};

struct CachedAnnouncements {
    key: String,
    fetched_at: Instant,
    items: Vec<Announcement>,
}

struct CachedBackgrounds {
    key: String,
    fetched_at: Instant,
    items: Vec<LauncherBackground>,
}

// 所有自动签到账号共用，上一条请求结束（包括失败）后再计时。
#[derive(Default)]
struct AutoSignInGate(tokio::sync::Mutex<Option<tokio::time::Instant>>);

impl AutoSignInGate {
    async fn run<T>(&self, automatic: bool, request: impl std::future::Future<Output = T>) -> T {
        if !automatic {
            return request.await;
        }
        let mut next = self.0.lock().await;
        if let Some(deadline) = *next {
            tokio::time::sleep_until(deadline).await;
        }
        let result = request.await;
        *next = Some(tokio::time::Instant::now() + Duration::from_secs(1));
        result
    }
}

pub struct HomeService {
    auto_sign_in: AutoSignInGate,
    ctx: Arc<CoreContext>,
    ann_cache: RwLock<Option<CachedAnnouncements>>,
    bg_cache: RwLock<Option<CachedBackgrounds>>,
}

impl HomeService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self {
            ctx,
            auto_sign_in: AutoSignInGate::default(),
            ann_cache: RwLock::new(None),
            bg_cache: RwLock::new(None),
        }
    }

    /// 代理拉取官方背景图并返回 Data URL，供前端无 CORS 限制地采样全局主题色。
    pub async fn fetch_background_data_url(&self, image_url: String) -> AppResult<String> {
        let trimmed = image_url.trim();
        let parsed = url::Url::parse(trimmed)
            .map_err(|_| AppError::invalid_argument("无效的背景图 URL"))?;
        if parsed.scheme() != "https" {
            return Err(AppError::invalid_argument("仅允许 HTTPS 背景图链接"));
        }
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        let allowed = host.ends_with(".mihoyo.com")
            || host.ends_with(".hoyoverse.com")
            || host.ends_with(".hoyolab.com");
        if !allowed {
            return Err(AppError::invalid_argument("仅允许采样官方米哈游域名背景图"));
        }

        self.ctx.image_cache().get_data_url(trimmed).await
    }

    /// 获取官方启动器（HoYoPlay）主页背景列表。
    pub async fn list_launcher_backgrounds(&self) -> AppResult<Vec<LauncherBackground>> {
        let cfg = self.ctx.config().get();
        let region_str = if cfg.game.announcement_region.is_empty() {
            "cn_gf01".to_owned()
        } else {
            cfg.game.announcement_region.clone()
        };
        let lang = map_ann_lang(&cfg.language);
        let is_oversea = Region::from_region_str(&region_str)
            .map(|r| r.is_oversea())
            .unwrap_or(false);
        let cache_key = format!("{lang}:{is_oversea}");

        if let Ok(guard) = self.bg_cache.read() {
            if let Some(ref cached) = *guard {
                if cached.key == cache_key
                    && cached.fetched_at.elapsed() < Duration::from_secs(1800)
                {
                    return Ok(cached.items.clone());
                }
            }
        }

        let mut items = self
            .fetch_hoyoplay_backgrounds(is_oversea, lang)
            .await
            .unwrap_or_default();

        if items.is_empty() && is_oversea {
            items = self
                .fetch_hoyoplay_backgrounds(false, lang)
                .await
                .unwrap_or_default();
        }

        if !items.is_empty() {
            if let Ok(mut guard) = self.bg_cache.write() {
                *guard = Some(CachedBackgrounds {
                    key: cache_key,
                    fetched_at: Instant::now(),
                    items: items.clone(),
                });
            }
        }

        Ok(items)
    }

    async fn fetch_hoyoplay_backgrounds(
        &self,
        is_oversea: bool,
        lang: &str,
    ) -> AppResult<Vec<LauncherBackground>> {
        let (url, target_biz) = if is_oversea {
            (
                format!(
                    "https://sg-hyp-api.hoyoverse.com/hyp/hyp-connect/api/getAllGameBasicInfo?launcher_id=VYTpXlbWo8&language={lang}&game_id=gopR6Cufr3"
                ),
                "hk4e_global",
            )
        } else {
            (
                format!(
                    "https://hyp-api.mihoyo.com/hyp/hyp-connect/api/getAllGameBasicInfo?launcher_id=jGHBHlcOq1&language={lang}&game_id=1Z8W5NHUQb"
                ),
                "hk4e_cn",
            )
        };

        let resp: HoyolabResponse<HoyoPlayBasicInfoData> = self
            .ctx
            .http()
            .client()
            .get(&url)
            .send()
            .await?
            .json()
            .await?;

        let data = resp.into_result()?;
        let game_info = data
            .game_info_list
            .iter()
            .find(|g| g.game.biz == target_biz)
            .or_else(|| data.game_info_list.first());

        let Some(info) = game_info else {
            return Ok(Vec::new());
        };

        let mut out = Vec::new();
        for bg in &info.backgrounds {
            let static_url = bg
                .background
                .as_ref()
                .map(|b| b.url.trim())
                .filter(|u| !u.is_empty())
                .or_else(|| {
                    bg.theme
                        .as_ref()
                        .map(|t| t.url.trim())
                        .filter(|u| !u.is_empty())
                })
                .unwrap_or("");
            let video_url = bg
                .video
                .as_ref()
                .map(|v| v.url.trim())
                .filter(|u| !u.is_empty())
                .map(str::to_owned);

            if static_url.is_empty() && video_url.is_none() {
                continue;
            }

            let icon_url = bg
                .icon
                .as_ref()
                .map(|i| i.url.trim())
                .filter(|u| !u.is_empty())
                .map(str::to_owned);
            let link = bg
                .background
                .as_ref()
                .map(|b| b.link.trim())
                .filter(|u| !u.is_empty())
                .or_else(|| {
                    bg.icon
                        .as_ref()
                        .map(|i| i.link.trim())
                        .filter(|u| !u.is_empty())
                })
                .map(str::to_owned);

            out.push(LauncherBackground {
                id: bg.id.clone(),
                background_url: static_url.to_owned(),
                video_url,
                icon_url,
                link,
                kind: bg.kind.clone(),
            });
        }

        Ok(out)
    }

    /// 获取公告列表，`kind` 为空时返回全部。
    pub async fn list_announcements(
        &self,
        kind: Option<AnnouncementKind>,
    ) -> AppResult<Vec<Announcement>> {
        let cfg = self.ctx.config().get();
        let region_str = if cfg.game.announcement_region.is_empty() {
            "cn_gf01".to_owned()
        } else {
            cfg.game.announcement_region.clone()
        };
        let lang = map_ann_lang(&cfg.language);
        let cache_key = format!("{lang}:{region_str}");

        if let Ok(guard) = self.ann_cache.read() {
            if let Some(ref cached) = *guard {
                if cached.key == cache_key
                    && cached.fetched_at.elapsed() < Duration::from_secs(1800)
                {
                    return Ok(filter_announcements(&cached.items, kind));
                }
            }
        }

        let region = Region::from_region_str(&region_str).unwrap_or(Region::CnGf01);
        let is_oversea = region.is_oversea();
        let (list_url, content_url) = if is_oversea {
            let query = format!(
                "game=hk4e&game_biz=hk4e_global&lang={lang}&bundle_id=hk4e_global&platform=pc&region={}&level=55&uid=100000000",
                region.as_str()
            );
            (
                format!("https://sg-hk4e-api.hoyoverse.com/common/hk4e_global/announcement/api/getAnnList?{query}"),
                format!("https://sg-hk4e-api.hoyoverse.com/common/hk4e_global/announcement/api/getAnnContent?{query}"),
            )
        } else {
            let query = format!(
                "game=hk4e&game_biz=hk4e_cn&lang={lang}&bundle_id=hk4e_cn&platform=pc&region={}&level=55&uid=100000000",
                region.as_str()
            );
            (
                format!("https://hk4e-ann-api.mihoyo.com/common/hk4e_cn/announcement/api/getAnnList?{query}"),
                format!("https://hk4e-ann-api.mihoyo.com/common/hk4e_cn/announcement/api/getAnnContent?{query}"),
            )
        };

        let client = self.ctx.http().client();
        let (list_res, content_res) = tokio::try_join!(
            async {
                Ok::<_, AppError>(
                    client
                        .get(&list_url)
                        .send()
                        .await?
                        .json::<HoyolabResponse<AnnListWrapper>>()
                        .await?,
                )
            },
            async {
                Ok::<_, AppError>(
                    client
                        .get(&content_url)
                        .send()
                        .await?
                        .json::<HoyolabResponse<AnnContentWrapper>>()
                        .await?,
                )
            }
        )?;

        let list_data = list_res.into_result()?;
        let content_data = content_res.into_result()?;

        let content_map: HashMap<u64, String> = content_data
            .list
            .into_iter()
            .map(|c| (c.ann_id, strip_xml_time_tags(&c.content)))
            .collect();

        let mut all = Vec::new();
        for group in list_data.list {
            let group_kind = match group.type_id {
                1 => AnnouncementKind::Event,
                2 => AnnouncementKind::Game,
                _ => AnnouncementKind::News,
            };
            for item in group.list {
                let subtitle = item
                    .subtitle
                    .replace("\r<br>", "")
                    .replace("<br />", "")
                    .trim()
                    .to_owned();
                let banner = if item.banner.trim().is_empty() {
                    None
                } else {
                    Some(item.banner)
                };
                all.push(Announcement {
                    id: item.ann_id,
                    title: item.title,
                    subtitle,
                    banner,
                    content: content_map.get(&item.ann_id).cloned().unwrap_or_default(),
                    kind: group_kind,
                    start_time: parse_ann_time(&item.start_time),
                    end_time: parse_ann_time(&item.end_time),
                });
            }
        }

        if let Ok(mut guard) = self.ann_cache.write() {
            *guard = Some(CachedAnnouncements {
                key: cache_key,
                fetched_at: Instant::now(),
                items: all.clone(),
            });
        }

        Ok(filter_announcements(&all, kind))
    }

    /// 获取指定角色本月签到状态。
    pub async fn get_sign_in_status(&self, uid: String, automatic: bool) -> AppResult<SignInStatus> {
        let account_svc = AccountService::new(self.ctx.clone());
        let creds = account_svc.get_credentials_for_uid(&uid).await?;
        let region = Region::from_uid(&uid)?;
        let is_oversea = region.is_oversea();
        let lang = map_ann_lang(&self.ctx.config().get().language);
        let act_id = if is_oversea { OS_SOL_ACT_ID } else { CN_LUNA_ACT_ID };

        let (home_url, info_url) = if is_oversea {
            (
                format!("https://sg-hk4e-api.hoyoverse.com/event/sol/home?lang={lang}&act_id={act_id}"),
                format!(
                    "https://sg-hk4e-api.hoyoverse.com/event/sol/info?lang={lang}&act_id={act_id}&region={}&uid={uid}",
                    region.as_str()
                ),
            )
        } else {
            (
                format!("https://api-takumi.mihoyo.com/event/luna/home?lang={lang}&act_id={act_id}"),
                format!(
                    "https://api-takumi.mihoyo.com/event/luna/info?lang={lang}&act_id={act_id}&region={}&uid={uid}",
                    region.as_str()
                ),
            )
        };

        let client = self.ctx.http().client();
        let (home_res, info_res) = tokio::try_join!(
            self.auto_sign_in.run(automatic, async {
                Ok::<_, AppError>(
                    client
                        .get(&home_url)
                        .headers(sign_in_headers(&creds, is_oversea, false)?)
                        .send()
                        .await?
                        .json::<HoyolabResponse<SignInHomeData>>()
                        .await?,
                )
            }),
            self.auto_sign_in.run(automatic, async {
                Ok::<_, AppError>(
                    client
                        .get(&info_url)
                        .headers(sign_in_headers(&creds, is_oversea, !is_oversea)?)
                        .send()
                        .await?
                        .json::<HoyolabResponse<SignInInfoData>>()
                        .await?,
                )
            })
        )?;

        let home_data = home_res.into_result()?;
        let info_data = info_res.into_result()?;

        let rewards = home_data
            .awards
            .into_iter()
            .enumerate()
            .map(|(idx, a)| SignInReward {
                item_id: (idx + 1) as u32,
                name: a.name,
                icon: a.icon,
                count: a.cnt,
            })
            .collect();

        Ok(SignInStatus {
            uid,
            signed_today: info_data.is_sign,
            total_days: info_data.total_sign_day,
            missed_days: info_data.sign_cnt_missed,
            rewards,
        })
    }

    /// 执行今日签到。
    pub async fn sign_in(&self, uid: String, automatic: bool) -> AppResult<SignInStatus> {
        self.execute_sign_action(&uid, false, automatic).await?;
        self.get_sign_in_status(uid, automatic).await
    }

    /// 补签。
    pub async fn resign(&self, uid: String) -> AppResult<SignInStatus> {
        self.execute_sign_action(&uid, true, false).await?;
        self.get_sign_in_status(uid, false).await
    }

    async fn execute_sign_action(&self, uid: &str, is_resign: bool, automatic: bool) -> AppResult<()> {
        let account_svc = AccountService::new(self.ctx.clone());
        let creds = account_svc.get_credentials_for_uid(uid).await?;
        let region = Region::from_uid(uid)?;
        let is_oversea = region.is_oversea();
        let lang = map_ann_lang(&self.ctx.config().get().language);
        let act_id = if is_oversea { OS_SOL_ACT_ID } else { CN_LUNA_ACT_ID };

        let url = match (is_oversea, is_resign) {
            (false, false) => "https://api-takumi.mihoyo.com/event/luna/sign".to_owned(),
            (false, true) => "https://api-takumi.mihoyo.com/event/luna/resign".to_owned(),
            (true, false) => "https://sg-hk4e-api.hoyoverse.com/event/sol/sign?lang=zh-cn".to_owned(),
            (true, true) => format!("https://sg-hk4e-api.hoyoverse.com/event/sol/resign?lang={lang}"),
        };

        let body = json!({
            "act_id": act_id,
            "region": region.as_str(),
            "uid": uid,
        });

        let resp = self.auto_sign_in.run(automatic, async {
            Ok::<_, AppError>(
                self.ctx
                    .http()
                    .client()
                    .post(&url)
                    .headers(sign_in_headers(&creds, is_oversea, !is_oversea)?)
                    .json(&body)
                    .send()
                    .await?
                    .json::<HoyolabResponse<SignInResultData>>()
                    .await?,
            )
        }).await?;

        if resp.retcode == -5003 {
            // 今日已签到，视为幂等成功
            return Ok(());
        }
        let data = resp.into_result()?;
        if data.success == 1 {
            return Err(AppError::Api {
                code: data.risk_code,
                message: "签到触发米游社人机风控验证，请通过 WebView 完成验证后重试".to_owned(),
            });
        }
        Ok(())
    }
}

fn sign_in_headers(
    creds: &UserCredentials,
    is_oversea: bool,
    with_ds: bool,
) -> AppResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    let cookie = build_cookie_for_bbs(creds);
    headers.insert(
        COOKIE,
        HeaderValue::from_str(&cookie)
            .map_err(|e| AppError::internal(format!("Cookie header 无效：{e}")))?,
    );
    let ua = if is_oversea {
        user_agent(true)
    } else {
        mobile_user_agent(false)
    };
    headers.insert(
        USER_AGENT,
        HeaderValue::from_str(&ua)
            .map_err(|e| AppError::internal(format!("UA header 无效：{e}")))?,
    );
    if !is_oversea {
        headers.insert("x-rpc-signgame", HeaderValue::from_static("hk4e"));
        headers.insert("x-rpc-app_version", HeaderValue::from_static(CN_VERSION));
        headers.insert("x-rpc-client_type", HeaderValue::from_static("5"));
    }
    if with_ds {
        headers.insert(
            "DS",
            HeaderValue::from_str(&ds_gen1(SaltType::Lk2, true))
                .map_err(|e| AppError::internal(format!("DS header 无效：{e}")))?,
        );
    }
    Ok(headers)
}

fn filter_announcements(items: &[Announcement], kind: Option<AnnouncementKind>) -> Vec<Announcement> {
    match kind {
        Some(k) => items.iter().filter(|a| a.kind == k).cloned().collect(),
        None => items.to_vec(),
    }
}

fn map_ann_lang(lang: &str) -> &'static str {
    let lower = lang.to_ascii_lowercase();
    if lower.starts_with("en") {
        "en"
    } else if lower.starts_with("ja") {
        "ja"
    } else if lower.starts_with("ko") {
        "ko"
    } else if lower.contains("tw") || lower.contains("hk") || lower.contains("hant") {
        "zh-tw"
    } else {
        "zh-cn"
    }
}

fn parse_ann_time(raw: &str) -> i64 {
    NaiveDateTime::parse_from_str(raw.trim(), "%Y-%m-%d %H:%M:%S")
        .map(|dt| dt.and_utc().timestamp_millis())
        .unwrap_or(0)
}

fn strip_xml_time_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("<t ") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        if let Some(tag_end) = after.find('>') {
            let inner_start = &after[tag_end + 1..];
            if let Some(close) = inner_start.find("</t>") {
                out.push_str(&inner_start[..close]);
                rest = &inner_start[close + 4..];
                continue;
            }
        }
        out.push_str("<t ");
        rest = &rest[start + 3..];
    }
    out.push_str(rest);
    out
}

#[derive(Debug, Deserialize)]
struct AnnListWrapper {
    list: Vec<AnnGroup>,
}

#[derive(Debug, Deserialize)]
struct AnnGroup {
    #[serde(rename = "type_id")]
    type_id: u32,
    list: Vec<AnnItemRaw>,
}

#[derive(Debug, Deserialize)]
struct AnnItemRaw {
    ann_id: u64,
    title: String,
    #[serde(default)]
    subtitle: String,
    #[serde(default)]
    banner: String,
    #[serde(default)]
    start_time: String,
    #[serde(default)]
    end_time: String,
}

#[derive(Debug, Deserialize)]
struct AnnContentWrapper {
    list: Vec<AnnContentItem>,
}

#[derive(Debug, Deserialize)]
struct AnnContentItem {
    ann_id: u64,
    content: String,
}

#[derive(Debug, Deserialize)]
struct SignInHomeData {
    awards: Vec<SignInAwardRaw>,
}

#[derive(Debug, Deserialize)]
struct SignInAwardRaw {
    icon: String,
    name: String,
    cnt: u32,
}

#[derive(Debug, Deserialize)]
struct SignInInfoData {
    total_sign_day: u32,
    is_sign: bool,
    #[serde(default)]
    sign_cnt_missed: u32,
}

#[derive(Debug, Deserialize)]
struct SignInResultData {
    #[serde(default)]
    success: i32,
    #[serde(default)]
    risk_code: i64,
}

#[derive(Debug, Deserialize)]
struct HoyoPlayBasicInfoData {
    #[serde(default)]
    game_info_list: Vec<HoyoPlayGameInfo>,
}

#[derive(Debug, Deserialize)]
struct HoyoPlayGameInfo {
    #[serde(default)]
    game: HoyoPlayGameMeta,
    #[serde(default)]
    backgrounds: Vec<HoyoPlayBackgroundItem>,
}

#[derive(Debug, Default, Deserialize)]
struct HoyoPlayGameMeta {
    #[serde(default)]
    biz: String,
}

#[derive(Debug, Deserialize)]
struct HoyoPlayBackgroundItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    background: Option<HoyoPlayLinkAsset>,
    #[serde(default)]
    icon: Option<HoyoPlayLinkAsset>,
    #[serde(default)]
    video: Option<HoyoPlayVideoAsset>,
    #[serde(default)]
    theme: Option<HoyoPlayLinkAsset>,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Debug, Default, Deserialize)]
struct HoyoPlayLinkAsset {
    #[serde(default)]
    url: String,
    #[serde(default)]
    link: String,
}

#[derive(Debug, Default, Deserialize)]
struct HoyoPlayVideoAsset {
    #[serde(default)]
    url: String,
}

#[cfg(test)]
mod auto_sign_in_tests {
    use super::*;

    #[tokio::test]
    async fn spaces_automatic_requests_even_after_failure() {
        let gate = AutoSignInGate::default();
        let (finished, started) = tokio::join!(
            biased;
            gate.run(true, async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                Err::<(), _>(Instant::now())
            }),
            gate.run(true, async { Instant::now() }),
        );
        assert!(started.duration_since(finished.unwrap_err()) >= Duration::from_secs(1));
        tokio::time::timeout(Duration::from_millis(100), gate.run(false, async {}))
            .await
            .expect("manual sign-in bypasses the interval");
    }
}
