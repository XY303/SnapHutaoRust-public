//! 国服米哈游启动器的原神背景目录。
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::Mutex;

use crate::backend::core::{AppError, AppResult, hoyolab::HoyolabResponse};

use super::model::LauncherBackground;

const API: &str = "https://hyp-api.mihoyo.com/hyp/hyp-connect/api/getAllGameBasicInfo";
const GAME_BIZ: &str = "hk4e_cn";

#[derive(Default)]
pub(super) struct BackgroundCatalog {
    cached: Mutex<Option<(Instant, Vec<LauncherBackground>)>>,
}

impl BackgroundCatalog {
    pub(super) async fn list(
        &self,
        client: &reqwest::Client,
    ) -> AppResult<Vec<LauncherBackground>> {
        let mut cached = self.cached.lock().await;
        if let Some((time, items)) = cached.as_ref()
            && time.elapsed() < Duration::from_secs(1800)
        {
            return Ok(items.clone());
        }

        match fetch(client).await {
            Ok(items) => {
                *cached = Some((Instant::now(), items.clone()));
                Ok(items)
            }
            Err(error) => match cached.as_ref() {
                Some((_, items)) => Ok(items.clone()),
                None => Err(error),
            },
        }
    }
}

async fn fetch(client: &reqwest::Client) -> AppResult<Vec<LauncherBackground>> {
    client
        .get(API)
        .query(&[
            ("launcher_id", "jGHBHlcOq1"),
            ("language", "zh-cn"),
            ("game_id", "1Z8W5NHUQb"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<HoyolabResponse<Catalog>>()
        .await?
        .into_result()?
        .backgrounds()
}

#[derive(Deserialize)]
struct Catalog {
    game_info_list: Vec<GameInfo>,
}

#[derive(Deserialize)]
struct GameInfo {
    game: Game,
    #[serde(default)]
    backgrounds: Vec<Background>,
}

#[derive(Deserialize)]
struct Game {
    biz: String,
}

#[derive(Deserialize)]
struct Background {
    id: String,
    background: Option<Asset>,
    theme: Option<Asset>,
    video: Option<Asset>,
    icon: Option<Asset>,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Asset {
    #[serde(default)]
    url: String,
    #[serde(default)]
    link: String,
}

fn official(s: &str) -> Option<String> {
    let url = url::Url::parse(s.trim()).ok()?;
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(|h| h.ends_with(".mihoyo.com")))
    .then(|| url.into())
}

impl Catalog {
    fn backgrounds(self) -> AppResult<Vec<LauncherBackground>> {
        let info = self
            .game_info_list
            .into_iter()
            .find(|g| g.game.biz == GAME_BIZ);
        let Some(info) = info else {
            return Err(AppError::not_found("米哈游启动器未返回国服原神背景"));
        };
        Ok(info
            .backgrounds
            .into_iter()
            .filter_map(Background::into_view)
            .collect())
    }
}

impl Background {
    fn into_view(self) -> Option<LauncherBackground> {
        let url = |item: Option<&Asset>| item.and_then(|a| official(&a.url));
        let background_url = url(self.background.as_ref()).or_else(|| url(self.theme.as_ref()));
        let video_url = url(self.video.as_ref());
        if background_url.is_none() && video_url.is_none() {
            return None;
        }
        let link = [self.background.as_ref(), self.icon.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|a| official(&a.link));
        Some(LauncherBackground {
            id: self.id,
            background_url: background_url.unwrap_or_default(),
            video_url,
            icon_url: url(self.icon.as_ref()),
            link,
            kind: self.kind,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_cn_launcher_order_with_video_and_static_backgrounds() {
        let catalog: Catalog = serde_json::from_value(serde_json::json!({
            "game_info_list": [
                {"game":{"biz":"hk4e_global"},"backgrounds":[{"id":"global","background":{"url":"https://launcher-webstatic.hoyoverse.com/image"}}]},
                {"game":{"biz":"hk4e_cn"},"backgrounds":[
                    {"id":"video","video":{"url":"https://launcher-webstatic.mihoyo.com/a.webm"},"type":"BACKGROUND_TYPE_VIDEO"},
                    {"id":"still","background":{"url":"https://launcher-webstatic.mihoyo.com/a.webp"},"video":{"url":""}},
                    {"id":"invalid","video":{"url":"https://launcher-webstatic.mihoyo.com.example.org/a.webm"}}
                ]}
            ]
        })).unwrap();
        let items = catalog.backgrounds().unwrap();
        assert_eq!(
            items.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            ["video", "still"]
        );
        assert_eq!(
            items[0].video_url.as_deref(),
            Some("https://launcher-webstatic.mihoyo.com/a.webm")
        );
        assert!(items[1].video_url.is_none());
    }
}
