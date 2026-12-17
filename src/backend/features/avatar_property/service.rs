//! 战绩角色按 UID 整批刷新，列表和详情始终从上次成功的快照读取。
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::Mutex;

use super::model::{AvatarDetail, AvatarSummary};
use crate::backend::core::{
    AppError, AppResult, CoreContext,
    data::Database,
    hoyolab::{HoyolabResponse, Region},
};
use crate::backend::features::{
    account::AccountService,
    daily_note::{post_game_record, prepare_record_device, query_game_record},
    gacha_log::local_icons,
};

#[path = "record.rs"]
mod record;
use record::Character;

#[derive(Deserialize)]
struct List<T> {
    list: Vec<T>,
}
#[derive(Deserialize)]
struct CharacterId {
    id: u32,
}

pub struct AvatarPropertyService {
    ctx: Arc<CoreContext>,
    refresh_lock: Mutex<()>,
}

impl AvatarPropertyService {
    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self {
            ctx,
            refresh_lock: Mutex::new(()),
        }
    }

    pub async fn list(&self, uid: String) -> AppResult<Vec<AvatarSummary>> {
        load_list(self.ctx.database(), &uid)
    }

    pub async fn refresh(&self, uid: String) -> AppResult<Vec<AvatarSummary>> {
        let _guard = self.refresh_lock.lock().await;
        let region = Region::from_uid(&uid)?;
        let accounts = AccountService::new(self.ctx.clone());
        let mut creds = accounts.get_credentials_for_uid(&uid).await?;
        if creds.is_oversea != region.is_oversea() {
            return Err(AppError::invalid_argument("游戏区服和登录账号不匹配"));
        }
        prepare_record_device(&self.ctx, &mut creds).await;
        let client = self.ctx.http().client();
        let query = format!("role_id={uid}&server={}", region.as_str());
        // 与 C# 相同，先请求玩家概览触发战绩更新，角色接口决定最终结果。
        let _: HoyolabResponse<Value> =
            query_game_record(&client, &accounts, &creds, &query, "index").await?;
        let mut body = json!({"role_id":uid, "server":region.as_str(), "sort_type":1});
        let roster: List<CharacterId> =
            post_game_record(&client, &accounts, &creds, "character/list", &body).await?;
        let ids: Vec<_> = roster.list.into_iter().map(|item| item.id).collect();
        if ids.is_empty() {
            return Err(AppError::not_found(
                "战绩未返回角色，请检查账号和战绩隐私设置",
            ));
        }
        body["character_ids"] = json!(ids);
        let details: List<Character> =
            post_game_record(&client, &accounts, &creds, "character/detail", &body).await?;
        let icons = local_icons(&self.ctx.paths().data_dir).unwrap_or_else(|err| {
            log::warn!("角色图片索引加载失败：{err}");
            HashMap::new()
        });
        let snapshot = assemble(&ids, details.list, &icons)?;
        replace(self.ctx.database(), &uid, &snapshot)?;
        Ok(snapshot.into_iter().map(|d| d.summary).collect())
    }

    pub async fn get_detail(&self, uid: String, avatar_id: u32) -> AppResult<AvatarDetail> {
        load_detail(self.ctx.database(), &uid, avatar_id)
    }
}

fn assemble(
    ids: &[u32],
    characters: Vec<Character>,
    icons: &HashMap<String, String>,
) -> AppResult<Vec<AvatarDetail>> {
    let expected: HashSet<_> = ids.iter().copied().collect();
    if expected.len() != ids.len() || expected.contains(&0) {
        return Err(AppError::internal("战绩角色 ID 无效或重复"));
    }
    let now = chrono::Utc::now().timestamp();
    let mut details = HashMap::new();
    for character in characters {
        let id = character.base.id;
        if !expected.contains(&id) || details.insert(id, character).is_some() {
            return Err(AppError::internal("角色详情与列表不匹配"));
        }
    }
    let mut result = Vec::new();
    for id in ids {
        // C# AvatarIds.IsPlayer 排除旅行者和奇偶。
        if matches!(*id, 10000005 | 10000007 | 10000117 | 10000118) {
            continue;
        }
        let ch = details
            .remove(id)
            .ok_or_else(|| AppError::internal(format!("战绩缺少角色 {id} 的详情")))?;
        result.push(ch.convert(icons, now)?);
    }
    if result.is_empty() {
        return Err(AppError::not_found("没有可展示的角色数据"));
    }
    Ok(result)
}

fn replace(db: &Database, uid: &str, details: &[AvatarDetail]) -> AppResult<()> {
    let rows = details
        .iter()
        .map(|d| {
            Ok((
                d.summary.id,
                serde_json::to_string(&d.summary)?,
                serde_json::to_string(d)?,
            ))
        })
        .collect::<serde_json::Result<Vec<_>>>()?;
    db.with_connection(|conn| {
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM avatar_details WHERE uid=?1", [uid])?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO avatar_details(uid, avatar_id, ordinal, summary_json, detail_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (ordinal, (id, summary, detail)) in rows.iter().enumerate() {
                insert.execute(params![uid, id, ordinal as i64, summary, detail])?;
            }
        }
        tx.commit()
    })
}

fn load_list(db: &Database, uid: &str) -> AppResult<Vec<AvatarSummary>> {
    let data = db.with_connection(|conn| {
        let mut stmt =
            conn.prepare("SELECT summary_json FROM avatar_details WHERE uid=?1 ORDER BY ordinal")?;
        stmt.query_map([uid], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    data.iter().map(|s| Ok(serde_json::from_str(s)?)).collect()
}

fn load_detail(db: &Database, uid: &str, id: u32) -> AppResult<AvatarDetail> {
    let data: Option<String> = db.with_connection(|conn| {
        conn.query_row(
            "SELECT detail_json FROM avatar_details WHERE uid=?1 AND avatar_id=?2",
            params![uid, id],
            |row| row.get(0),
        )
        .optional()
    })?;
    let data = data.ok_or_else(|| AppError::not_found("未找到该账号的角色详情，请刷新角色数据"))?;
    Ok(serde_json::from_str(&data)?)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
