//! 祈愿记录业务逻辑：WebCache / SToken / ManualUrl 获取、增量分页同步、统计与 UIGF v4.0 导入导出。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::stream::{self, StreamExt};
use md5::{Digest, Md5};
use rand::Rng;
use reqwest::header::{ACCEPT, COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{Mutex, RwLock};

use crate::backend::core::hoyolab::{
    CN_VERSION, HOYOLAB_APP_ID_OVERSEA, HOYOPLAY_APP_ID_OVERSEA, HoyolabResponse, OS_VERSION,
    Region, SaltType, default_device_id, ds_gen1, user_agent,
};
use crate::backend::core::{AppError, AppResult, CoreContext, store};
use crate::backend::features::account::model::UserCredentials;
use crate::backend::features::account::{AccountService, percent_decode_preserve_plus};
use crate::backend::features::launch_game::detect_game_exe_path;

use super::model::{
    GachaArchive, GachaItem, GachaRefreshProgress, GachaStatistics, PoolStatistics, RefreshMode,
};

const STATIC_ICON_HOST: &str = "https://api.snaphutaorp.org";

const METADATA_RAW_BASES: &[&str] = &[
    "http://cnccgit.snaphutaorp.org:19011/shadmin/Snap.Metadata/raw/branch/main/Genshin/CHS",
    "https://raw.githubusercontent.com/SnapHutaoRemasteringProject/Snap.Metadata/main/Genshin/CHS",
    "https://gitcode.com/JWJUN233233/Snap.Metadata/raw/main/Genshin/CHS",
];

const QUERY_POOLS: &[(u32, &str, u32)] = &[
    (301, "角色活动祈愿", 90),
    (302, "神铸赋形", 80),
    (200, "奔行世间", 90),
    (500, "集录祈愿", 90),
    (100, "新手祈愿", 20),
];

pub struct GachaLogService {
    ctx: Arc<CoreContext>,
    icon_cache: RwLock<Option<Arc<HashMap<String, String>>>>,
    icon_fetch_lock: Mutex<()>,
}

impl GachaLogService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self {
            ctx,
            icon_cache: RwLock::new(None),
            icon_fetch_lock: Mutex::new(()),
        }
    }

    /// 列出祈愿档案。
    pub async fn list_archives(&self) -> AppResult<Vec<GachaArchive>> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT a.uid, a.is_oversea, a.last_updated, COUNT(i.id)
                 FROM gacha_archives a
                 LEFT JOIN gacha_items i ON a.uid = i.uid
                 GROUP BY a.uid
                 ORDER BY a.last_updated DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                let last_updated: i64 = row.get(2)?;
                Ok(GachaArchive {
                    uid: row.get(0)?,
                    is_oversea: row.get::<_, i64>(1)? != 0,
                    last_updated: if last_updated > 0 { Some(last_updated) } else { None },
                    item_count: row.get(3)?,
                })
            })?;
            rows.collect()
        })
    }

    /// 获取档案统计。
    pub async fn get_statistics(&self, uid: String) -> AppResult<GachaStatistics> {
        let icon_map = self.get_or_load_icon_map().await;
        let items = self.load_items_asc(&uid)?;
        let mut by_pool: HashMap<u32, Vec<GachaItem>> = HashMap::new();
        for mut item in items {
            item.icon = icon_map.get(&item.name).cloned();
            let q = normalize_query_type(item.gacha_type, item.query_type);
            by_pool.entry(q).or_default().push(item);
        }

        let mut pools = Vec::new();
        let mut total_count = 0u32;

        for &(pool_id, pool_name, max_pity) in QUERY_POOLS {
            let list = by_pool.get(&pool_id).map(Vec::as_slice).unwrap_or(&[]);
            let total = list.len() as u32;
            total_count += total;

            let mut pity5 = 0u32;
            let mut pity4 = 0u32;
            let mut five_stars = Vec::new();
            let mut five_pities = Vec::new();

            for raw in list {
                pity5 += 1;
                pity4 += 1;
                if raw.rank == 5 {
                    let mut item = raw.clone();
                    item.pity = pity5;
                    five_pities.push(pity5);
                    five_stars.push(item);
                    pity5 = 0;
                    pity4 = 0;
                } else if raw.rank == 4 {
                    pity4 = 0;
                }
            }

            five_stars.reverse();
            let avg5 = if five_pities.is_empty() {
                0.0
            } else {
                five_pities.iter().sum::<u32>() as f64 / five_pities.len() as f64
            };
            let min5 = five_pities.iter().copied().min().unwrap_or(0);
            let max5 = five_pities.iter().copied().max().unwrap_or(0);
            let date_range = match (list.first(), list.last()) {
                (Some(first), Some(last)) => {
                    let s = first.time.split(' ').next().unwrap_or("").replace('-', ".");
                    let e = last.time.split(' ').next().unwrap_or("").replace('-', ".");
                    if s.is_empty() || e.is_empty() {
                        String::new()
                    } else {
                        format!("{s} - {e}")
                    }
                }
                _ => String::new(),
            };

            pools.push(PoolStatistics {
                gacha_type: pool_id,
                name: pool_name.to_owned(),
                total,
                pity5,
                pity4,
                max_pity,
                avg5: (avg5 * 100.0).round() / 100.0,
                min5,
                max5,
                date_range,
                five_stars,
            });
        }

        Ok(GachaStatistics {
            uid,
            total_count,
            pools,
        })
    }

    /// 列出祈愿记录，`gacha_type` 为空时返回全部（按时间倒序并附带保底抽数）。
    pub async fn list_items(
        &self,
        uid: String,
        gacha_type: Option<u32>,
    ) -> AppResult<Vec<GachaItem>> {
        let mut items = self.load_items_asc(&uid)?;
        let mut pity_map: HashMap<u32, u32> = HashMap::new();
        for item in &mut items {
            let q = normalize_query_type(item.gacha_type, item.query_type);
            let counter = pity_map.entry(q).or_insert(0);
            *counter += 1;
            item.pity = *counter;
            if item.rank == 5 {
                *counter = 0;
            }
        }
        items.reverse();
        if let Some(gt) = gacha_type {
            let target = normalize_query_type(gt, gt);
            items.retain(|i| normalize_query_type(i.gacha_type, i.query_type) == target);
        }
        Ok(items)
    }

    /// 刷新祈愿记录，`url` 仅在手动模式下使用，`full` 为 `true` 时执行全量刷新。
    pub async fn refresh(
        &self,
        mode: RefreshMode,
        url: Option<String>,
        full: bool,
        on_progress: impl Fn(GachaRefreshProgress),
    ) -> AppResult<GachaArchive> {
        let query_ctx = match mode {
            RefreshMode::WebCache => self.resolve_query_from_web_cache()?,
            RefreshMode::SToken => self.resolve_query_from_stoken().await?,
            RefreshMode::ManualUrl => {
                let raw = url.ok_or_else(|| AppError::invalid_argument("请提供祈愿记录链接"))?;
                resolve_query_from_url(&raw, &self.ctx.config().get().language)?
            }
        };

        let endpoint_base = if query_ctx.is_oversea {
            "https://public-operation-hk4e-sg.hoyoverse.com/gacha_info/api/getGachaLog"
        } else {
            "https://public-operation-hk4e.mihoyo.com/gacha_info/api/getGachaLog"
        };

        let icon_map = self.get_or_load_icon_map().await;
        let mut fetched_uid: Option<String> = None;
        let mut total_fetched_count = 0u32;

        for (pool_idx, &(pool_id, pool_name, _)) in QUERY_POOLS.iter().enumerate() {
            if pool_idx > 0 {
                // 对齐 C# GachaLogService：切换卡池间随机延迟 1000~2000ms
                let delay_ms = rand::thread_rng().gen_range(1000..=2000);
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            }

            on_progress(GachaRefreshProgress {
                uid: fetched_uid.clone(),
                gacha_type: pool_id,
                pool_name: pool_name.to_owned(),
                page: 0,
                fetched_count: total_fetched_count,
                pool_completed: false,
                recent_items: Vec::new(),
                statistics: None,
            });

            let mut end_id = "0".to_owned();
            let mut page_num = 0u32;
            let mut existing_ids: Option<HashSet<String>> = None;

            loop {
                page_num += 1;
                let page_url = format!(
                    "{endpoint_base}?{}&gacha_type={pool_id}&page=1&size=20&end_id={end_id}",
                    query_ctx.query_string
                );
                let mut attempts = 0u8;
                let page = loop {
                    let resp: HoyolabResponse<GachaPageData> = self
                        .ctx
                        .http()
                        .client()
                        .get(&page_url)
                        .send()
                        .await?
                        .json()
                        .await?;

                    if resp.retcode == -110 && attempts < 2 {
                        attempts += 1;
                        tokio::time::sleep(Duration::from_millis(2500)).await;
                        continue;
                    }
                    break resp.into_result()?;
                };
                if page.list.is_empty() {
                    break;
                }

                let uid = page.list[0].uid.clone();
                if fetched_uid.is_none() {
                    fetched_uid = Some(uid.clone());
                }

                let existing = match &existing_ids {
                    Some(ids) => ids,
                    None => existing_ids.insert(self.load_existing_ids_for_pool(&uid, pool_id)?),
                };

                let mut hit_existing = false;
                let mut page_new_items: Vec<FetchedGachaItem> = Vec::new();
                for item in &page.list {
                    if existing.contains(&item.id) {
                        if !full {
                            hit_existing = true;
                            break;
                        }
                        continue;
                    }
                    page_new_items.push(FetchedGachaItem {
                        id: item.id.clone(),
                        uid: item.uid.clone(),
                        gacha_type: item.gacha_type.parse().unwrap_or(pool_id),
                        query_type: pool_id,
                        item_id: item.item_id.parse().unwrap_or(0),
                        name: item.name.clone(),
                        item_type: item.item_type.clone(),
                        rank_type: item.rank_type.parse().unwrap_or(3),
                        time: item.time.clone(),
                    });
                }

                let is_oversea = Region::from_uid(&uid)
                    .map(|r| r.is_oversea())
                    .unwrap_or(query_ctx.is_oversea);
                if !page_new_items.is_empty() {
                    self.persist_fetched_items(&uid, is_oversea, &page_new_items)?;
                    total_fetched_count += page_new_items.len() as u32;
                }

                let recent_items: Vec<GachaItem> = page_new_items
                    .iter()
                    .map(|item| GachaItem {
                        id: item.id.clone(),
                        item_id: item.item_id,
                        name: item.name.clone(),
                        item_type: item.item_type.clone(),
                        rank: item.rank_type,
                        gacha_type: item.gacha_type,
                        query_type: item.query_type,
                        pool_name: gacha_pool_name(item.gacha_type, item.query_type),
                        time: item.time.clone(),
                        pity: 0,
                        icon: icon_map.get(&item.name).cloned(),
                    })
                    .collect();

                let live_stats = if !page_new_items.is_empty() {
                    self.get_statistics(uid.clone()).await.ok()
                } else {
                    None
                };

                on_progress(GachaRefreshProgress {
                    uid: Some(uid),
                    gacha_type: pool_id,
                    pool_name: pool_name.to_owned(),
                    page: page_num,
                    fetched_count: total_fetched_count,
                    pool_completed: false,
                    recent_items,
                    statistics: live_stats,
                });

                end_id = page.list.last().map(|i| i.id.clone()).unwrap_or_default();
                if hit_existing || page.list.len() < 20 || end_id.is_empty() {
                    break;
                }
                // 对齐 C# GachaLogService：翻页间随机延迟 1000~2000ms
                let delay_ms = rand::thread_rng().gen_range(1000..=2000);
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            }

            on_progress(GachaRefreshProgress {
                uid: fetched_uid.clone(),
                gacha_type: pool_id,
                pool_name: pool_name.to_owned(),
                page: page_num,
                fetched_count: total_fetched_count,
                pool_completed: true,
                recent_items: Vec::new(),
                statistics: None,
            });
        }

        let target_uid = match fetched_uid {
            Some(u) => u,
            None => {
                // 若所有池均为空，尝试从当前激活角色获取 UID 或报错
                let account_svc = AccountService::new(self.ctx.clone());
                account_svc
                    .get_active_game_account()
                    .await?
                    .map(|a| a.uid)
                    .ok_or_else(|| AppError::not_found("未获取到任何祈愿记录，请确认链接有效且近期有祈愿记录"))?
            }
        };

        let is_oversea = Region::from_uid(&target_uid)
            .map(|r| r.is_oversea())
            .unwrap_or(query_ctx.is_oversea);
        self.persist_fetched_items(&target_uid, is_oversea, &[])?;

        self.load_archive(&target_uid)
    }

    fn persist_fetched_items(
        &self,
        uid: &str,
        is_oversea: bool,
        items: &[FetchedGachaItem],
    ) -> AppResult<()> {
        let now = unix_now();
        self.ctx.database().with_connection(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO gacha_archives (uid, is_oversea, last_updated)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(uid) DO UPDATE SET last_updated = excluded.last_updated",
                params![uid, if is_oversea { 1 } else { 0 }, now],
            )?;
            {
                let mut stmt = tx.prepare_cached(
                    "INSERT OR IGNORE INTO gacha_items (id, uid, gacha_type, query_type, item_id, name, item_type, rank_type, time)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )?;
                for item in items {
                    stmt.execute(params![
                        item.id,
                        item.uid,
                        item.gacha_type,
                        item.query_type,
                        item.item_id,
                        item.name,
                        item.item_type,
                        item.rank_type,
                        item.time
                    ])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// 从 UIGF (v4.0 或 v3.0) 文件导入。
    pub async fn import_uigf(&self, path: String) -> AppResult<Vec<GachaArchive>> {
        let raw = fs::read_to_string(&path)?;
        let val: serde_json::Value = serde_json::from_str(&raw)?;

        let mut imported_uids = Vec::new();
        let now = unix_now();

        if let Some(hk4e) = val.get("hk4e").and_then(|v| v.as_array()) {
            // UIGF v4.0
            for entry in hk4e {
                let uid = entry
                    .get("uid")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| AppError::invalid_argument("UIGF v4.0 缺少 uid"))?
                    .to_owned();
                let list = entry
                    .get("list")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                self.insert_uigf_items(&uid, &list, now)?;
                imported_uids.push(uid);
            }
        } else if let (Some(info), Some(list)) = (
            val.get("info"),
            val.get("list").and_then(|v| v.as_array()),
        ) {
            // UIGF v3.0
            let uid = info
                .get("uid")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AppError::invalid_argument("UIGF v3.0 缺少 info.uid"))?
                .to_owned();
            self.insert_uigf_items(&uid, list, now)?;
            imported_uids.push(uid);
        } else {
            return Err(AppError::invalid_argument("无法识别的 UIGF JSON 格式"));
        }

        let mut result = Vec::new();
        for uid in imported_uids {
            result.push(self.load_archive(&uid)?);
        }
        Ok(result)
    }

    /// 导出为 UIGF v4.0 JSON 文件。
    pub async fn export_uigf(&self, uids: Vec<String>, path: String) -> AppResult<()> {
        let mut hk4e = Vec::new();
        for uid in uids {
            let region = Region::from_uid(&uid).unwrap_or(Region::CnGf01);
            let timezone = region.timezone_offset_secs() / 3600;
            let items = self.load_items_asc(&uid)?;
            let list: Vec<UigfV4Item> = items
                .into_iter()
                .map(|i| UigfV4Item {
                    uigf_gacha_type: normalize_query_type(i.gacha_type, i.query_type).to_string(),
                    gacha_type: i.gacha_type.to_string(),
                    item_id: i.item_id.to_string(),
                    count: "1".to_owned(),
                    time: i.time,
                    name: i.name,
                    item_type: i.item_type,
                    rank_type: i.rank.to_string(),
                    id: i.id,
                })
                .collect();
            hk4e.push(json!({
                "uid": uid,
                "timezone": timezone,
                "list": list,
            }));
        }

        let doc = json!({
            "info": {
                "export_timestamp": unix_now(),
                "export_app": "SnapHutaoRust",
                "export_app_version": env!("CARGO_PKG_VERSION"),
                "version": "v4.0"
            },
            "hk4e": hk4e
        });

        if let Some(parent) = Path::new(&path).parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(&path, serde_json::to_string_pretty(&doc)?)?;
        Ok(())
    }

    /// 删除档案。
    pub async fn remove_archive(&self, uid: String) -> AppResult<()> {
        self.ctx.database().with_connection(|conn| {
            conn.execute("DELETE FROM gacha_items WHERE uid = ?1", [&uid])?;
            conn.execute("DELETE FROM gacha_archives WHERE uid = ?1", [&uid])?;
            Ok(())
        })
    }

    fn resolve_query_from_web_cache(&self) -> AppResult<GachaQueryContext> {
        let configured = self.ctx.config().get().game.game_path;
        let exe_path = configured
            .filter(|p| !p.trim().is_empty() && Path::new(p).exists())
            .or_else(detect_game_exe_path)
            .ok_or_else(|| AppError::not_found("未找到游戏安装路径，请先在「启动游戏」页面设置或自动检测"))?;

        let cache_file = find_web_cache_file(Path::new(&exe_path))
            .ok_or_else(|| AppError::not_found("未找到游戏网页缓存 data_2，请先在游戏中打开一次祈愿历史记录"))?;

        let temp_copy = std::env::temp_dir().join(format!("snap_hutao_gacha_cache_{}", unix_now()));
        fs::copy(&cache_file, &temp_copy)?;
        let bytes = fs::read(&temp_copy);
        let _ = fs::remove_file(&temp_copy);
        let bytes = bytes?;

        let is_oversea = cache_file
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("genshinimpact_data");
        let needle: &[u8] = if is_oversea {
            b"https://gs.hoyoverse.com/genshin/event/e20190909gacha"
        } else {
            b"https://webstatic.mihoyo.com/hk4e/event/e20190909gacha"
        };

        let pos = bytes
            .windows(needle.len())
            .rposition(|w| w == needle)
            .ok_or_else(|| AppError::not_found("缓存中未找到祈愿记录链接，请在游戏中重新打开祈愿历史"))?;

        let tail = &bytes[pos..];
        let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        let raw_url = std::str::from_utf8(&tail[..end])
            .map_err(|_| AppError::internal("缓存中的祈愿链接编码无效"))?;

        resolve_query_from_url(raw_url, &self.ctx.config().get().language)
    }

    async fn resolve_query_from_stoken(&self) -> AppResult<GachaQueryContext> {
        let account_svc = AccountService::new(self.ctx.clone());
        let (active, creds) = account_svc.get_active_credentials().await?;
        let region = Region::from_uid(&active.uid)?;
        let is_oversea = region.is_oversea();
        let lang = map_gacha_lang(&self.ctx.config().get().language);

        let payload = json!({
            "auth_appid": "webview_gacha",
            "game_biz": region.game_biz(),
            "game_uid": active.uid.parse::<u64>().unwrap_or(0),
            "region": region.as_str(),
        });

        let auth_key_data: GenAuthKeyResp = if is_oversea {
            if creds.aid.is_empty() || creds.mid.is_empty() {
                return Err(AppError::invalid_argument("国际服祈愿刷新缺少账号 ID 或 MID"));
            }
            let cookie_token_v2 = if creds.cookie_token_v2.is_empty() {
                self.exchange_oversea_gacha_cookie_token(&creds).await?
            } else {
                creds.cookie_token_v2.clone()
            };
            let cookie = format!(
                "cookie_token_v2={}; account_id_v2={}; account_mid_v2={}",
                cookie_token_v2, creds.aid, creds.mid
            );
            let resp: HoyolabResponse<GenAuthKeyResp> = self
                .ctx
                .http()
                .client()
                .post("https://api-account-os.hoyoverse.com/binding/api/genAuthKeyByCookieToken")
                .header(COOKIE, cookie)
                .headers(oversea_gacha_headers())
                .json(&payload)
                .send()
                .await?
                .json()
                .await?;
            resp.into_result()?
        } else {
            let cookie = format!("stuid={}; stoken={}; mid={}", creds.aid, creds.stoken, creds.mid);
            let mut headers = HeaderMap::new();
            headers.insert(
                COOKIE,
                HeaderValue::from_str(&cookie)
                    .map_err(|e| AppError::internal(format!("Cookie header 无效：{e}")))?,
            );
            headers.insert(
                USER_AGENT,
                HeaderValue::from_str(&user_agent(false))
                    .map_err(|e| AppError::internal(format!("UA header 无效：{e}")))?,
            );
            headers.insert(REFERER, HeaderValue::from_static("https://app.mihoyo.com"));
            headers.insert("x-rpc-app_version", HeaderValue::from_static(CN_VERSION));
            headers.insert("x-rpc-client_type", HeaderValue::from_static("5"));
            headers.insert(
                "DS",
                HeaderValue::from_str(&ds_gen1(SaltType::Lk2, true))
                    .map_err(|e| AppError::internal(format!("DS header 无效：{e}")))?,
            );

            let resp: HoyolabResponse<GenAuthKeyResp> = self
                .ctx
                .http()
                .client()
                .post("https://api-takumi.mihoyo.com/binding/api/genAuthKey")
                .headers(headers)
                .json(&payload)
                .send()
                .await?
                .json()
                .await?;
            resp.into_result()?
        };

        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        ser.append_pair("lang", lang);
        ser.append_pair("auth_appid", "webview_gacha");
        ser.append_pair("game_biz", region.game_biz());
        ser.append_pair("region", region.as_str());
        if auth_key_data.authkey.is_empty() {
            return Err(AppError::invalid_argument("祈愿接口未返回 authkey"));
        }
        let authkey = if is_oversea {
            percent_decode_preserve_plus(&auth_key_data.authkey)
        } else {
            auth_key_data.authkey
        };
        ser.append_pair("authkey", &authkey);
        ser.append_pair("authkey_ver", &auth_key_data.authkey_ver.to_string());
        ser.append_pair("sign_type", &auth_key_data.sign_type.to_string());

        Ok(GachaQueryContext {
            query_string: ser.finish(),
            is_oversea,
        })
    }

    async fn exchange_oversea_gacha_cookie_token(&self, creds: &UserCredentials) -> AppResult<String> {
        if creds.stoken.is_empty() {
            return Err(AppError::invalid_argument("国际服祈愿刷新缺少 SToken 或 Cookie Token V2"));
        }

        let cookie = format!("stuid={}; stoken={}", creds.aid, creds.stoken);
        let mut app_id = HOYOPLAY_APP_ID_OVERSEA;
        let response = loop {
            let mut request = self
                .ctx
                .http()
                .client()
                .post("https://sg-public-api.hoyoverse.com/account/ma-passport/token/getBySToken")
                .headers(oversea_gacha_headers())
                .header(COOKIE, &cookie)
                .header("x-rpc-app_id", app_id)
                .header("DS", ds_gen1(SaltType::AppLogin, true))
                .json(&json!({ "dst_token_types": [4] }));
            if let Some(fp) = creds.device_fp.as_deref().filter(|fp| !fp.is_empty()) {
                request = request.header("x-rpc-device_fp", fp);
            }
            let response: HoyolabResponse<OverseaGachaTokenExchange> =
                request.send().await?.json().await?;
            if response.retcode == -100 && app_id == HOYOPLAY_APP_ID_OVERSEA {
                app_id = HOYOLAB_APP_ID_OVERSEA;
                continue;
            }
            break response;
        };
        response
            .into_result()?
            .tokens
            .into_iter()
            .find(|token| token.token_type == 4 && !token.token.is_empty())
            .map(|token| token.token)
            .ok_or_else(|| AppError::invalid_argument("国际服祈愿刷新未取得 Cookie Token V2"))
    }

    fn load_existing_ids_for_pool(&self, uid: &str, query_type: u32) -> AppResult<HashSet<String>> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id FROM gacha_items WHERE uid = ?1 AND query_type = ?2",
            )?;
            let rows = stmt.query_map(params![uid, query_type], |row| row.get::<_, String>(0))?;
            rows.collect()
        })
    }

    fn load_items_asc(&self, uid: &str) -> AppResult<Vec<GachaItem>> {
        self.ctx.database().with_connection(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, item_id, name, item_type, rank_type, gacha_type, query_type, time
                 FROM gacha_items
                 WHERE uid = ?1
                 ORDER BY CAST(id AS INTEGER) ASC, id ASC",
            )?;
            let rows = stmt.query_map([uid], |row| {
                let gacha_type: u32 = row.get(5)?;
                let query_type: u32 = row.get(6)?;
                Ok(GachaItem {
                    id: row.get(0)?,
                    item_id: row.get(1)?,
                    name: row.get(2)?,
                    item_type: row.get(3)?,
                    rank: row.get(4)?,
                    gacha_type,
                    query_type,
                    pool_name: gacha_pool_name(gacha_type, query_type),
                    time: row.get(7)?,
                    pity: 0,
                    icon: None,
                })
            })?;
            rows.collect()
        })
    }

    /// 清空内存中的图标元数据缓存（配合用户清理缓存使用）。
    pub async fn clear_icon_cache(&self) {
        *self.icon_cache.write().await = None;
    }

    /// 检查胡桃源 `Meta.json` 是否有更新；仅在上游有变化时才重新拉取并覆盖本地元数据缓存。
    pub async fn update_icon_metadata_if_needed(&self) -> AppResult<bool> {
        let _guard = self.icon_fetch_lock.lock().await;
        let version_path = self.ctx.paths().metadata_dir.join("gacha_meta_version.json");
        let cache_path = self.ctx.paths().metadata_dir.join("gacha_icons_v2.json");
        let current_digest: Option<String> = store::load_json_or_default(&version_path).ok();

        let client = self.ctx.http().client();
        for meta_base in METADATA_RAW_BASES {
            let meta_url = format!("{meta_base}/Meta.json");
            let Ok(resp) = client.get(&meta_url).send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(bytes) = resp.bytes().await else {
                continue;
            };
            let mut hasher = Md5::new();
            hasher.update(&bytes);
            let digest = hex::encode(hasher.finalize());

            if current_digest.as_deref() == Some(digest.as_str()) && cache_path.is_file() {
                return Ok(false);
            }

            let Ok(meta) = serde_json::from_slice::<HashMap<String, String>>(&bytes) else {
                continue;
            };
            let map = Self::fetch_icons_from_meta_base(&client, meta_base, meta).await;
            if map.len() > 50 {
                let _ = store::save_json(&cache_path, &map);
                let _ = store::save_json(&version_path, &digest);
                *self.icon_cache.write().await = Some(Arc::new(map));
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// 从本地独立缓存或胡桃元数据远端源加载角色/武器缩略图映射，本地命中时不校验远端。
    async fn get_or_load_icon_map(&self) -> Arc<HashMap<String, String>> {
        if let Some(cached) = self.icon_cache.read().await.as_ref() {
            return Arc::clone(cached);
        }

        let _guard = self.icon_fetch_lock.lock().await;
        if let Some(cached) = self.icon_cache.read().await.as_ref() {
            return Arc::clone(cached);
        }

        let cache_path = self.ctx.paths().metadata_dir.join("gacha_icons_v2.json");
        if let Ok(cached) = store::load_json_or_default::<HashMap<String, String>>(&cache_path) {
            if cached.len() > 50 {
                let arc = Arc::new(cached);
                *self.icon_cache.write().await = Some(Arc::clone(&arc));
                return arc;
            }
        }

        let version_path = self.ctx.paths().metadata_dir.join("gacha_meta_version.json");
        let mut map = HashMap::new();
        let client = self.ctx.http().client();
        for meta_base in METADATA_RAW_BASES {
            let meta_url = format!("{meta_base}/Meta.json");
            let Ok(resp) = client.get(&meta_url).send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(bytes) = resp.bytes().await else {
                continue;
            };
            let Ok(meta) = serde_json::from_slice::<HashMap<String, String>>(&bytes) else {
                continue;
            };
            let mut hasher = Md5::new();
            hasher.update(&bytes);
            let digest = hex::encode(hasher.finalize());

            map = Self::fetch_icons_from_meta_base(&client, meta_base, meta).await;
            if map.len() > 50 {
                let _ = store::save_json(&cache_path, &map);
                let _ = store::save_json(&version_path, &digest);
                break;
            }
        }

        let arc = Arc::new(map);
        if arc.len() > 50 {
            *self.icon_cache.write().await = Some(Arc::clone(&arc));
        }
        arc
    }

    async fn fetch_icons_from_meta_base(
        client: &reqwest::Client,
        meta_base: &str,
        meta: HashMap<String, String>,
    ) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let weapon_url = format!("{meta_base}/Weapon.json");
        let avatar_keys: Vec<String> = meta
            .into_keys()
            .filter(|k| k.starts_with("Avatar/"))
            .collect();

        let avatar_fut = stream::iter(avatar_keys)
            .map(|key| {
                let url = format!("{meta_base}/{key}.json");
                let client = client.clone();
                async move {
                    let resp = client.get(&url).send().await.ok()?;
                    if !resp.status().is_success() {
                        return None;
                    }
                    resp.json::<MetaIconEntry>().await.ok()
                }
            })
            .buffer_unordered(16)
            .collect::<Vec<_>>();

        let (fetched_avatars, weapon_res) = tokio::join!(avatar_fut, client.get(&weapon_url).send());

        for item in fetched_avatars.into_iter().flatten() {
            if !item.name.is_empty() && !item.icon.is_empty() {
                map.insert(
                    item.name,
                    format!("{STATIC_ICON_HOST}/static/raw/AvatarIcon/{}.png", item.icon),
                );
            }
        }

        if let Ok(resp) = weapon_res {
            if resp.status().is_success() {
                if let Ok(list) = resp.json::<Vec<MetaIconEntry>>().await {
                    for item in list {
                        if !item.name.is_empty() && !item.icon.is_empty() {
                            map.insert(
                                item.name,
                                format!("{STATIC_ICON_HOST}/static/raw/EquipIcon/{}.png", item.icon),
                            );
                        }
                    }
                }
            }
        }

        map
    }

    fn load_archive(&self, uid: &str) -> AppResult<GachaArchive> {
        self.ctx.database().with_connection(|conn| {
            conn.query_row(
                "SELECT a.uid, a.is_oversea, a.last_updated, COUNT(i.id)
                 FROM gacha_archives a
                 LEFT JOIN gacha_items i ON a.uid = i.uid
                 WHERE a.uid = ?1
                 GROUP BY a.uid",
                [uid],
                |row| {
                    let last_updated: i64 = row.get(2)?;
                    Ok(GachaArchive {
                        uid: row.get(0)?,
                        is_oversea: row.get::<_, i64>(1)? != 0,
                        last_updated: if last_updated > 0 { Some(last_updated) } else { None },
                        item_count: row.get(3)?,
                    })
                },
            )
        })
    }

    fn insert_uigf_items(
        &self,
        uid: &str,
        list: &[serde_json::Value],
        now: i64,
    ) -> AppResult<()> {
        let is_oversea = Region::from_uid(uid).map(|r| r.is_oversea()).unwrap_or(false);
        self.ctx.database().with_connection(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO gacha_archives (uid, is_oversea, last_updated)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(uid) DO UPDATE SET last_updated = excluded.last_updated",
                params![uid, if is_oversea { 1 } else { 0 }, now],
            )?;
            {
                let mut stmt = tx.prepare_cached(
                    "INSERT OR IGNORE INTO gacha_items (id, uid, gacha_type, query_type, item_id, name, item_type, rank_type, time)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )?;
                for item in list {
                    let id = item.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    if id.is_empty() {
                        continue;
                    }
                    let gacha_type: u32 = json_u32(item.get("gacha_type")).unwrap_or(301);
                    let query_type: u32 = json_u32(item.get("uigf_gacha_type"))
                        .unwrap_or_else(|| normalize_query_type(gacha_type, gacha_type));
                    let item_id: u32 = json_u32(item.get("item_id")).unwrap_or(0);
                    let name = item.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                    let item_type = item.get("item_type").and_then(|v| v.as_str()).unwrap_or_default();
                    let rank_type: u8 = json_u32(item.get("rank_type")).unwrap_or(3) as u8;
                    let time = item.get("time").and_then(|v| v.as_str()).unwrap_or_default();

                    stmt.execute(params![
                        id, uid, gacha_type, query_type, item_id, name, item_type, rank_type, time
                    ])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }
}

struct GachaQueryContext {
    query_string: String,
    is_oversea: bool,
}

pub fn find_web_cache_file(exe_path: &Path) -> Option<PathBuf> {
    let dir = exe_path.parent()?;
    let exe_name = exe_path.file_name()?.to_string_lossy();
    let data_folder = if exe_name.eq_ignore_ascii_case("GenshinImpact.exe") {
        "GenshinImpact_Data"
    } else {
        "YuanShen_Data"
    };
    let web_caches = dir.join(data_folder).join("webCaches");
    if !web_caches.is_dir() {
        return None;
    }

    let mut best_ver: Option<(Vec<u32>, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(&web_caches) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let parts: Option<Vec<u32>> = name.split('.').map(|s| s.parse::<u32>().ok()).collect();
            if let Some(ver) = parts {
                if ver.len() == 4
                    && best_ver
                        .as_ref()
                        .map(|(cur, _)| &ver > cur)
                        .unwrap_or(true)
                {
                    best_ver = Some((ver, path));
                }
            }
        }
    }

    let target_folder = best_ver.map(|(_, p)| p).unwrap_or(web_caches);
    let data_2 = target_folder.join("Cache").join("Cache_Data").join("data_2");
    if data_2.is_file() { Some(data_2) } else { None }
}

fn resolve_query_from_url(raw_url: &str, lang: &str) -> AppResult<GachaQueryContext> {
    let trimmed = raw_url
        .trim()
        .split('#')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .next()
        .unwrap_or("");
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| AppError::invalid_argument(format!("祈愿链接格式无效：{e}")))?;

    let mut pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| !matches!(k.as_ref(), "gacha_type" | "page" | "size" | "end_id" | "lang"))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    let has_authkey = pairs.iter().any(|(k, v)| k == "authkey" && !v.is_empty());
    if !has_authkey {
        return Err(AppError::invalid_argument("祈愿链接中缺少有效的 authkey 参数"));
    }
    let is_oversea = pairs
        .iter()
        .find(|(k, _)| k == "game_biz" || k == "region")
        .map(|(_, v)| v.contains("global") || v.starts_with("os_"))
        .unwrap_or_else(|| trimmed.contains("hoyoverse.com"));

    pairs.push(("lang".to_owned(), map_gacha_lang(lang).to_owned()));
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(&k, &v);
    }

    Ok(GachaQueryContext {
        query_string: ser.finish(),
        is_oversea,
    })
}

fn normalize_query_type(gacha_type: u32, query_type: u32) -> u32 {
    if gacha_type == 400 || query_type == 400 {
        301
    } else if query_type != 0 {
        query_type
    } else {
        gacha_type
    }
}

fn gacha_pool_name(gacha_type: u32, query_type: u32) -> String {
    if gacha_type == 400 {
        return "角色活动祈愿-2".to_owned();
    }
    if let Some(&(_, name, _)) = QUERY_POOLS.iter().find(|&&(id, _, _)| id == gacha_type) {
        return name.to_owned();
    }
    let normalized = normalize_query_type(gacha_type, query_type);
    if let Some(&(_, name, _)) = QUERY_POOLS.iter().find(|&&(id, _, _)| id == normalized) {
        return name.to_owned();
    }
    format!("未知卡池 ({gacha_type})")
}

fn oversea_gacha_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_str(&user_agent(true)).expect("valid HoYoLAB user agent"));
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert("x-rpc-app_version", HeaderValue::from_static(OS_VERSION));
    headers.insert("x-rpc-client_type", HeaderValue::from_static("5"));
    headers.insert("x-rpc-language", HeaderValue::from_static("zh-cn"));
    headers.insert("x-rpc-device_id", HeaderValue::from_static(default_device_id()));
    headers
}

fn map_gacha_lang(lang: &str) -> &'static str {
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

fn json_u32(val: Option<&serde_json::Value>) -> Option<u32> {
    let v = val?;
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_str().and_then(|s| s.parse::<u32>().ok()))
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

struct FetchedGachaItem {
    id: String,
    uid: String,
    gacha_type: u32,
    query_type: u32,
    item_id: u32,
    name: String,
    item_type: String,
    rank_type: u8,
    time: String,
}

#[derive(Debug, Deserialize)]
struct OverseaGachaTokenExchange {
    #[serde(default)]
    tokens: Vec<OverseaGachaToken>,
}

#[derive(Debug, Deserialize)]
struct OverseaGachaToken {
    token_type: u8,
    token: String,
}

#[derive(Debug, Deserialize)]
struct MetaIconEntry {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Icon", default)]
    icon: String,
}

#[derive(Debug, Deserialize)]
struct GenAuthKeyResp {
    authkey: String,
    authkey_ver: u32,
    sign_type: u32,
}

#[derive(Debug, Deserialize)]
struct GachaPageData {
    list: Vec<GachaPageItem>,
}

#[derive(Debug, Deserialize)]
struct GachaPageItem {
    uid: String,
    gacha_type: String,
    #[serde(default)]
    item_id: String,
    time: String,
    name: String,
    item_type: String,
    rank_type: String,
    id: String,
}

#[derive(Debug, Serialize)]
struct UigfV4Item {
    uigf_gacha_type: String,
    gacha_type: String,
    item_id: String,
    count: String,
    time: String,
    name: String,
    item_type: String,
    rank_type: String,
    id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_url_parses_authkey() {
        let url = "https://webstatic.mihoyo.com/hk4e/event/e20190909gacha-v3/index.html?authkey_ver=1&sign_type=2&auth_appid=webview_gacha&authkey=abc%2B123&game_biz=hk4e_cn#/log";
        let ctx = resolve_query_from_url(url, "zh-CN").unwrap();
        assert!(!ctx.is_oversea);
        assert!(ctx.query_string.contains("authkey=abc%2B123"));
        assert!(ctx.query_string.contains("lang=zh-cn"));
    }

    #[test]
    fn normalize_400_to_301() {
        assert_eq!(normalize_query_type(400, 400), 301);
        assert_eq!(normalize_query_type(302, 0), 302);
    }

    #[test]
    fn pool_name_resolves_known_and_unknown_types() {
        assert_eq!(gacha_pool_name(301, 301), "角色活动祈愿");
        assert_eq!(gacha_pool_name(400, 301), "角色活动祈愿-2");
        assert_eq!(gacha_pool_name(302, 302), "神铸赋形");
        assert_eq!(gacha_pool_name(200, 200), "奔行世间");
        assert_eq!(gacha_pool_name(500, 500), "集录祈愿");
        assert_eq!(gacha_pool_name(100, 100), "新手祈愿");
        assert_eq!(gacha_pool_name(999, 0), "未知卡池 (999)");
    }
}
