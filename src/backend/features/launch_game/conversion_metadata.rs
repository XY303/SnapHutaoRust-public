//! HoyoPlay 渠道信息与 Sophon 主包清单。

use std::fs;
use std::path::Path;

use super::game_download::GameClient as Client;
use md5::{Digest, Md5};
use prost::Message;
use reqwest::RequestBuilder;
use serde::{Deserialize, de::DeserializeOwned};

use crate::backend::core::hoyolab::HoyolabResponse;
use crate::backend::core::{AppError, AppResult};

use super::model::GameChannel;

pub(super) struct Region {
    pub exe: &'static str,
    pub data: &'static str,
    connect: &'static str,
    downloader: &'static str,
    launcher: &'static str,
    game: &'static str,
}

pub(super) const CHINA: Region = Region {
    exe: "YuanShen.exe",
    data: "YuanShen_Data",
    connect: "https://hyp-api.mihoyo.com/hyp/hyp-connect/api",
    downloader: "https://downloader-api.mihoyo.com/downloader/sophon_chunk/api/getBuild",
    launcher: "jGHBHlcOq1",
    game: "1Z8W5NHUQb",
};

pub(super) const OVERSEA: Region = Region {
    exe: "GenshinImpact.exe",
    data: "GenshinImpact_Data",
    connect: "https://sg-hyp-api.hoyoverse.com/hyp/hyp-connect/api",
    downloader: "https://sg-downloader-api.hoyoverse.com/downloader/sophon_chunk/api/getBuild",
    launcher: "VYTpXlbWo8",
    game: "gopR6Cufr3",
};

pub(super) struct ChannelProfile {
    pub region: &'static Region,
    pub channel: &'static str,
    pub sub_channel: &'static str,
    pub cps: &'static str,
    launcher: &'static str,
    game: &'static str,
}

impl GameChannel {
    pub(super) fn profile(self) -> ChannelProfile {
        match self {
            Self::Official => ChannelProfile {
                region: &CHINA,
                channel: "1",
                sub_channel: "1",
                cps: "mihoyo",
                launcher: CHINA.launcher,
                game: CHINA.game,
            },
            Self::Bilibili => ChannelProfile {
                region: &CHINA,
                channel: "14",
                sub_channel: "0",
                cps: "bilibili",
                launcher: "umfgRO5gh5",
                game: "T2S0Gz4Dr2",
            },
            Self::Oversea => ChannelProfile {
                region: &OVERSEA,
                channel: "1",
                sub_channel: "0",
                cps: "hoyoverse",
                launcher: OVERSEA.launcher,
                game: OVERSEA.game,
            },
        }
    }
}

pub(super) struct ChannelResources {
    pub sdk: Option<SdkPackage>,
    pub deprecated: Vec<String>,
}

pub(super) async fn channel_resources(
    client: &Client,
    target: GameChannel,
) -> AppResult<ChannelResources> {
    let profile = target.profile();
    // B 服主包归属国服，但渠道资源使用 B 服的 launcher/game ID。
    let request = |endpoint| {
        client
            .http
            .get(format!("{}/{endpoint}", profile.region.connect))
            .query(&[
                ("game_ids[]", profile.game),
                ("launcher_id", profile.launcher),
                ("channel", profile.channel),
                ("sub_channel", profile.sub_channel),
            ])
    };
    let (sdks, deprecated): (SdkResponse, DeprecatedResponse) = tokio::try_join!(
        api(request("getGameChannelSDKs")),
        api(request("getGameDeprecatedFileConfigs")),
    )?;
    let sdk = sdks
        .game_channel_sdks
        .into_iter()
        .find(|item| item.game.id == profile.game)
        .map(|item| SdkPackage {
            version: item.version,
            version_file: item.pkg_version_file_name,
            ..item.channel_sdk_pkg
        });
    if target == GameChannel::Bilibili && sdk.is_none() {
        return Err(AppError::not_found("目标渠道未返回 B 服 SDK"));
    }
    Ok(ChannelResources {
        sdk,
        deprecated: deprecated
            .deprecated_file_configs
            .into_iter()
            .filter(|entry| entry.game.id == profile.game)
            .flat_map(|entry| entry.deprecated_files.into_iter().map(|file| file.name))
            .collect(),
    })
}

pub(super) struct Build {
    pub tag: String,
    pub chunks: Download,
    pub assets: Vec<Asset>,
}

pub(super) async fn game_build(
    client: &Client,
    region: &Region,
    installed_version: Option<&str>,
    cache: &Path,
) -> AppResult<Build> {
    package_build(client, region, installed_version, cache, false, &[]).await
}

pub(super) async fn package_build(
    client: &Client,
    region: &Region,
    installed_version: Option<&str>,
    cache: &Path,
    predownload: bool,
    languages: &[String],
) -> AppResult<Build> {
    let branches: BranchResponse = api(client
        .http
        .get(format!("{}/getGameBranches", region.connect))
        .query(&[
            ("game_ids[]", region.game),
            ("launcher_id", region.launcher),
        ]))
    .await?;
    let game = branches
        .game_branches
        .into_iter()
        .find(|item| item.game.id == region.game)
        .ok_or_else(|| AppError::not_found("未获取到对应游戏的主分支"))?;
    let branch = if predownload {
        game.pre_download
            .filter(|b| !b.tag.is_empty() && b.tag != game.main.tag)
            .ok_or_else(|| AppError::not_found("当前暂无可用的预下载版本"))?
    } else {
        game.main
    };

    let tag = installed_version.unwrap_or(&branch.tag);
    let mut request = client.http.get(region.downloader).query(&[
        ("branch", branch.branch.as_str()),
        ("package_id", branch.package_id.as_str()),
        ("password", branch.password.as_str()),
    ]);
    // HoyoPlay 的预下载分支不接受 tag 参数，仍须校验返回的版本。
    if !predownload {
        request = request.query(&[("tag", tag)]);
    }
    let response: BuildResponse = api(request).await?;
    if tag != response.tag {
        return Err(AppError::internal(format!(
            "Sophon 返回版本 {}，请求版本为 {tag}",
            response.tag
        )));
    }

    let mut assets = Vec::new();
    let mut chunks: Option<Download> = None;
    for field in std::iter::once("game").chain(languages.iter().map(String::as_str)) {
        let mut matching = response
            .manifests
            .iter()
            .filter(|item| item.matching_field == field);
        let meta = matching
            .next()
            .ok_or_else(|| AppError::not_found(format!("缺少 {field} 资源清单")))?;
        if matching.next().is_some() || !valid_md5(&meta.manifest.checksum) {
            return Err(AppError::internal(format!(
                "{field} 资源清单重复或校验值无效"
            )));
        }
        if chunks.as_ref().is_some_and(|d| d != &meta.chunk_download) {
            return Err(AppError::internal("语音包与主包下载源不一致"));
        }
        chunks = Some(meta.chunk_download.clone());
        assets.extend(load_manifest(client, cache, meta).await?);
    }
    Ok(Build {
        tag: response.tag,
        chunks: chunks.expect("至少有游戏主包"),
        assets,
    })
}

async fn load_manifest(
    client: &Client,
    cache: &Path,
    meta: &ManifestMeta,
) -> AppResult<Vec<Asset>> {
    // 每次在线确认 build 和清单身份，只复用内容校验通过的缓存。
    let checksum = meta.manifest.checksum.to_ascii_lowercase();
    let key = hex::encode(Md5::digest(meta.manifest.id.as_bytes()));
    let path = cache.join(format!("{key}-{checksum}.pb"));
    let cached = fs::read(&path)
        .ok()
        .and_then(|raw| decode_manifest(&raw, &checksum).ok());
    let assets = if let Some(assets) = cached {
        assets
    } else {
        let compressed = client
            .fetch(
                &meta.manifest_download.url(&meta.manifest.id)?,
                None,
                None,
                |_| {},
            )
            .await?;
        let raw = zstd::stream::decode_all(fs::File::open(&compressed)?)?;
        let assets = decode_manifest(&raw, &checksum)?;
        if let Err(error) = fs::create_dir_all(cache).and_then(|()| fs::write(&path, raw)) {
            log::warn!("无法写入 Sophon 清单缓存 {}：{error}", path.display());
        }
        assets
    };
    Ok(assets)
}

async fn api<T: DeserializeOwned>(request: RequestBuilder) -> AppResult<T> {
    request
        .send()
        .await
        .map_err(reqwest::Error::without_url)?
        .error_for_status()
        .map_err(reqwest::Error::without_url)?
        .json::<HoyolabResponse<T>>()
        .await
        .map_err(reqwest::Error::without_url)?
        .into_result()
}

pub(super) fn valid_md5(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn decode_manifest(raw: &[u8], checksum: &str) -> AppResult<Vec<Asset>> {
    if !hex::encode(Md5::digest(raw)).eq_ignore_ascii_case(checksum) {
        return Err(AppError::internal("Sophon 游戏主清单 MD5 校验失败"));
    }
    let manifest = Manifest::decode(raw)
        .map_err(|error| AppError::internal(format!("Sophon 清单解析失败：{error}")))?;
    if manifest.assets.is_empty() {
        return Err(AppError::internal("Sophon 游戏主清单没有资源"));
    }
    Ok(manifest.assets)
}

#[derive(Message)]
struct Manifest {
    #[prost(message, repeated, tag = "1")]
    assets: Vec<Asset>,
}

#[derive(Clone, Message)]
pub(super) struct Asset {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(message, repeated, tag = "2")]
    pub chunks: Vec<Chunk>,
    #[prost(int32, tag = "3")]
    pub asset_type: i32,
    #[prost(uint64, tag = "4")]
    pub size: u64,
    #[prost(string, tag = "5")]
    pub md5: String,
}

#[derive(Clone, Message)]
pub(super) struct Chunk {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(string, tag = "2")]
    pub md5: String,
    #[prost(uint64, tag = "3")]
    pub offset: u64,
    #[prost(uint64, tag = "4")]
    pub compressed_size: u64,
    #[prost(uint64, tag = "5")]
    pub size: u64,
}

#[derive(Deserialize)]
struct BranchResponse {
    game_branches: Vec<GameBranch>,
}

#[derive(Deserialize)]
struct GameId {
    id: String,
}

#[derive(Deserialize)]
struct GameBranch {
    game: GameId,
    main: Branch,
    pre_download: Option<Branch>,
}

#[derive(Deserialize)]
struct Branch {
    branch: String,
    package_id: String,
    password: String,
    tag: String,
}

#[derive(Deserialize)]
struct BuildResponse {
    tag: String,
    manifests: Vec<ManifestMeta>,
}

#[derive(Deserialize)]
struct ManifestMeta {
    matching_field: String,
    manifest: ManifestId,
    manifest_download: Download,
    chunk_download: Download,
}

#[derive(Deserialize)]
struct ManifestId {
    id: String,
    checksum: String,
}

#[derive(Clone, PartialEq, Deserialize)]
pub(super) struct Download {
    url_prefix: String,
    #[serde(default)]
    url_suffix: String,
}

impl Download {
    pub fn url(&self, name: &str) -> AppResult<String> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(AppError::internal("Sophon 清单或数据块 ID 无效"));
        }
        Ok(format!(
            "{}/{}{}",
            self.url_prefix.trim_end_matches('/'),
            name,
            self.url_suffix
        ))
    }
}

#[derive(Deserialize)]
struct SdkResponse {
    #[serde(default)]
    game_channel_sdks: Vec<Sdk>,
}

#[derive(Deserialize)]
struct Sdk {
    game: GameId,
    version: String,
    pkg_version_file_name: String,
    channel_sdk_pkg: SdkPackage,
}

#[derive(Deserialize)]
pub(super) struct SdkPackage {
    #[serde(skip)]
    pub version: String,
    #[serde(skip)]
    pub version_file: String,
    pub url: String,
    pub md5: String,
    // HoyoPlay 在 JSON 中使用十进制字符串表示包大小。
    pub size: String,
}

#[derive(Deserialize)]
struct DeprecatedResponse {
    #[serde(default)]
    deprecated_file_configs: Vec<DeprecatedConfig>,
}

#[derive(Deserialize)]
struct DeprecatedConfig {
    game: GameId,
    deprecated_files: Vec<DeprecatedFile>,
}

#[derive(Deserialize)]
struct DeprecatedFile {
    name: String,
}
