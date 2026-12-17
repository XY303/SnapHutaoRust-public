//! 比对主清单、准备目标文件，再提交渠道和游戏资源变更。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
#[cfg(test)]
use std::io::Cursor;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::game_download::{GameClient as Client, parallelism};
use futures_util::{
    StreamExt, TryStreamExt,
    stream::{self, FuturesUnordered},
};
use md5::{Digest, Md5};

use crate::backend::core::{AppError, AppResult};

use super::conversion_fs::{ConversionFiles, STAGE, checked_path, game_path, metadata};
use super::conversion_metadata::{
    self as api, Asset, Build, CHINA, Chunk, Download, OVERSEA, Region, SdkPackage,
};
use super::conversion_progress::{ConversionItem, ConversionProgress, ItemStatus::*, report};
use super::model::{GameChannel, GameInstallation};

#[path = "package.rs"]
pub(super) mod package;

const SDK_FILES: [&str; 3] = [
    "PCGameSDK.dll",
    "EOSSDK-Win64-Shipping.dll",
    "PluginEOSSDK.dll",
];

const FILE_CONCURRENCY: usize = 3;

pub(super) async fn convert(
    client: &Client,
    cache: &Path,
    files: &ConversionFiles<'_>,
    installed: &GameInstallation,
    target: GameChannel,
    progress: &impl Fn(ConversionProgress),
    ensure_stopped: impl FnOnce() -> AppResult<()>,
) -> AppResult<bool> {
    let from = installed.channel.profile();
    let to = target.profile();
    let cross_region = from.region.exe != to.region.exe;
    let config_name = Path::new("config.ini");
    let config_path = checked_path(files.root, config_name)?;
    let old_config = match fs::read_to_string(config_path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    let sdk_path = Path::new(to.region.data).join("Plugins").join(SDK_FILES[0]);
    let has_sdk = checked_path(files.root, &sdk_path)?.is_file();
    let already_configured = installed.channel == target
        && has_sdk == (target == GameChannel::Bilibili)
        && old_config == channel_ini(&old_config, target, None);
    if already_configured && target != GameChannel::Bilibili {
        return Ok(false);
    }

    let channel = ConversionItem::new("fetchChannelMetadata", None);
    let source = ConversionItem::new("fetchSourceManifest", None);
    let destination = ConversionItem::new("fetchTargetManifest", None);
    let mut metadata_items = vec![channel.state(Pending)];
    if cross_region {
        metadata_items.extend([source.state(Pending), destination.state(Pending)]);
    }
    report(progress, "metadata", 0, 0, metadata_items);
    let resources = track_metadata(progress, channel, api::channel_resources(client, target));
    let builds = async {
        if !cross_region {
            return Ok(None);
        }
        let manifest_cache = cache.join("sophon-manifests");
        let (latest, target) = tokio::try_join!(
            track_metadata(
                progress,
                source,
                api::game_build(client, from.region, None, &manifest_cache)
            ),
            track_metadata(
                progress,
                destination,
                api::game_build(client, to.region, None, &manifest_cache)
            ),
        )?;
        tokio::try_join!(
            audit_region(client, cache, from.region, Some(&latest)),
            audit_region(client, cache, to.region, Some(&target)),
        )?;
        let source = match installed.version.as_deref() {
            Some(tag) if tag != latest.tag => {
                drop(latest);
                api::game_build(client, from.region, Some(tag), &manifest_cache).await?
            }
            _ => latest,
        };
        Ok::<_, AppError>(Some((source, target)))
    };
    let (resources, builds) = tokio::try_join!(resources, builds)?;
    let sdk_cache = checked_path(cache, Path::new("channel-sdk"))?;
    if !cross_region {
        tokio::try_join!(
            audit_region(client, cache, &CHINA, None),
            audit_region(client, cache, &OVERSEA, None),
        )?;
    }
    audit_sdks(client, &sdk_cache, target, &resources).await?;
    if already_configured
        && let Some(sdk) = &resources.sdk
        && let Some(archive) = verified_sdk_cache(&sdk_cache, sdk)?
        && installed_sdk_matches(files.root, sdk, archive)?
    {
        return Ok(false);
    }
    apply_conversion(
        client,
        files,
        &sdk_cache,
        from.region,
        target,
        &old_config,
        resources,
        builds.as_ref(),
        progress,
        ensure_stopped,
    )
    .await?;
    Ok(true)
}

// 只保存转换所需的完整文件。国服和 B 服共享主包，渠道 SDK 单独管理。
fn region_cache(cache: &Path, region: &Region) -> AppResult<PathBuf> {
    checked_path(cache, &Path::new("region-files").join(region.exe))
}

fn cache_files(dir: &Path, extension: &str) -> AppResult<Vec<PathBuf>> {
    let mut paths = Vec::new();
    if metadata(dir)?.is_some() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let path = Path::new(&name);
            if path.extension().is_some_and(|ext| ext == extension)
                && path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(api::valid_md5)
                && entry.file_type()?.is_file()
            {
                paths.push(checked_path(dir, path)?);
            }
        }
    }
    Ok(paths)
}

fn prune_files(paths: Vec<PathBuf>, expected: &HashMap<String, u64>) -> AppResult<()> {
    for path in paths {
        let digest = path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase();
        if let Some(&size) = expected.get(&digest) {
            let mut file = File::open(&path)?;
            if file.metadata()?.len() == size {
                let mut hash = Md5::new();
                if io::copy(&mut file, &mut hash)? == size && hex::encode(hash.finalize()) == digest
                {
                    continue;
                }
            }
        }
        fs::remove_file(path)?;
    }
    Ok(())
}

async fn audit_region(
    client: &Client,
    cache: &Path,
    region: &Region,
    current: Option<&Build>,
) -> AppResult<()> {
    let paths = cache_files(&region_cache(cache, region)?, "bin")?;
    if paths.is_empty() {
        return Ok(());
    }
    // 已安装版本可能落后于线上版本，不能用旧版源清单判定缓存是否过期。
    let latest;
    let build = match current {
        Some(build) => build,
        None => {
            latest = api::game_build(client, region, None, &cache.join("sophon-manifests")).await?;
            &latest
        }
    };
    let expected = index_assets(region, build)?
        .into_values()
        .map(|(_, file)| (file.md5.to_ascii_lowercase(), file.size))
        .collect();
    tokio::task::spawn_blocking(move || prune_files(paths, &expected))
        .await
        .map_err(|error| AppError::internal(format!("区服缓存检查失败：{error}")))?
}

async fn audit_sdks(
    client: &Client,
    dir: &Path,
    selected: GameChannel,
    resources: &api::ChannelResources,
) -> AppResult<()> {
    let paths = cache_files(dir, "zip")?;
    if paths.is_empty() {
        return Ok(());
    }
    let mut expected = HashMap::new();
    for channel in [
        selected,
        GameChannel::Bilibili,
        GameChannel::Official,
        GameChannel::Oversea,
    ] {
        let other;
        let info = if channel == selected {
            resources
        } else {
            other = api::channel_resources(client, channel).await?;
            &other
        };
        if let Some(sdk) = &info.sdk {
            let (_, size) = sdk_cache_entry(dir, sdk)?;
            expected.insert(sdk.md5.to_ascii_lowercase(), size);
        }
        if paths.iter().all(|p| {
            expected.contains_key(
                &p.file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .to_ascii_lowercase(),
            )
        }) {
            break;
        }
    }
    prune_files(paths, &expected)
}

// 使用独立副本，避免更新游戏时通过硬链接改坏缓存。先校验再原子发布。
fn copy_verified(src: &Path, dst: &Path, asset: &Asset) -> AppResult<bool> {
    if !metadata(src)?.is_some_and(|m| m.is_file() && m.len() == asset.size) {
        return Ok(false);
    }
    let parent = dst.parent().unwrap();
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    io::copy(&mut File::open(src)?, tmp.as_file_mut())?;
    if !verify_contents(tmp.as_file_mut(), asset)? {
        return Ok(false);
    }
    tmp.as_file().sync_all()?;
    tmp.persist(dst).map_err(|e| e.error)?;
    Ok(true)
}

async fn track_metadata<T>(
    progress: &impl Fn(ConversionProgress),
    item: ConversionItem,
    task: impl Future<Output = AppResult<T>>,
) -> AppResult<T> {
    report(progress, "metadata", 0, 0, vec![item.state(Running)]);
    let value = task.await?;
    report(progress, "metadata", 0, 0, vec![item.state(Completed)]);
    Ok(value)
}

fn path_item(operation: &'static str, path: &Path) -> ConversionItem {
    ConversionItem::new(operation, Some(path.to_string_lossy().replace('\\', "/")))
}

#[allow(clippy::too_many_arguments)]
async fn apply_conversion(
    client: &Client,
    files: &ConversionFiles<'_>,
    sdk_cache: &Path,
    from: &Region,
    target: GameChannel,
    old_config: &str,
    resources: api::ChannelResources,
    builds: Option<&(Build, Build)>,
    progress: &impl Fn(ConversionProgress),
    ensure_stopped: impl FnOnce() -> AppResult<()>,
) -> AppResult<()> {
    let to = target.profile().region;
    let cross_region = from.exe != to.exe;
    let config_name = Path::new("config.ini");
    let sdk_path = Path::new(to.data).join("Plugins").join(SDK_FILES[0]);
    if cross_region {
        let source_data = checked_path(files.root, Path::new(from.data))?;
        let target_data = checked_path(files.root, Path::new(to.data))?;
        if !source_data.is_dir() || metadata(&target_data)?.is_some_and(|entry| !entry.is_dir()) {
            return Err(AppError::internal(format!(
                "无法切换数据目录，请检查 {} 和 {}",
                source_data.display(),
                target_data.display()
            )));
        }
    }

    let target_version = builds.map(|(_, build)| build.tag.as_str());

    let staging = &files.work;
    fs::create_dir_all(staging)?;

    let scratch = tempfile::Builder::new()
        .prefix("preparing-")
        .tempdir_in(&files.work)?;
    let scratch_rel = scratch
        .path()
        .strip_prefix(files.root)
        .expect("暂存目录位于游戏目录内")
        .to_owned();
    let mut removed = BTreeMap::<String, PathBuf>::new();
    let mut installs = BTreeMap::<String, (PathBuf, PathBuf)>::new();

    if let Some((source, target)) = builds {
        let plan = resource_plan(files.root, from, to, source, target)?;
        for old in plan.removed {
            removed.insert(path_key(&old), old);
        }
        let total = plan.writes.len();
        let rows: Vec<_> = plan
            .writes
            .iter()
            .map(|write| {
                path_item("prepareFile", &write.destination).measured(
                    Pending,
                    0,
                    write.asset.size,
                    "bytes",
                )
            })
            .collect();
        report(progress, "resources", 0, total, Vec::new());
        for batch in rows.chunks(128) {
            report(progress, "resources", 0, total, batch.to_vec());
        }
        let completed = AtomicUsize::new(0);
        let completed = &completed;
        let root = files.root;

        // 安装和更新也调用此函数，不能把整个游戏存入转换缓存。
        let persistent = if cross_region {
            Some(region_cache(
                sdk_cache
                    .parent()
                    .ok_or_else(|| AppError::internal("无效的缓存目录"))?,
                to,
            )?)
        } else {
            None
        };
        let persistent = persistent.as_deref();
        let download = &target.chunks;
        let mut pending = plan.writes.into_iter().zip(rows);
        let mut jobs = FuturesUnordered::new();
        loop {
            while jobs.len() < FILE_CONCURRENCY {
                let Some((write, item)) = pending.next() else {
                    break;
                };
                jobs.push(async move {
                    let update = |row| {
                        report(
                            progress,
                            "resources",
                            completed.load(Ordering::Relaxed),
                            total,
                            vec![row],
                        )
                    };
                    update(item.measured(Running, 0, 0, "bytes"));
                    let (stage_rel, cache_rel) = write.staging_paths();
                    let stage = checked_path(root, &stage_rel)?;
                    let check_stage = stage.clone();
                    let asset = write.asset.clone();
                    let ready =
                        tokio::task::spawn_blocking(move || verified_file(&check_stage, &asset))
                            .await
                            .map_err(|error| {
                                AppError::internal(format!("缓存校验任务失败：{error}"))
                            })??;
                    let entry = persistent
                        .map(|dir| {
                            checked_path(
                                dir,
                                Path::new(&format!("{}.bin", write.asset.md5.to_ascii_lowercase())),
                            )
                        })
                        .transpose()?;
                    let hit = match &entry {
                        Some(path) if !ready => copy_verified(path, &stage, write.asset)?,
                        _ => false,
                    };
                    if !ready && !hit {
                        let chunk_cache = checked_path(root, &cache_rel)?;
                        let mut temporary = tempfile::NamedTempFile::new_in(staging)?;
                        assemble_file(
                            client,
                            download,
                            root,
                            &write,
                            &chunk_cache,
                            temporary.as_file_mut(),
                            |bytes, status| {
                                update(item.measured(status, bytes, write.asset.size, "bytes"));
                            },
                        )
                        .await?;
                        temporary.persist(&stage).map_err(|error| error.error)?;
                    }
                    if !hit && let Some(path) = &entry {
                        if !copy_verified(&stage, path, write.asset)? {
                            return Err(AppError::internal("写入区服缓存时文件校验失败"));
                        }
                    }
                    let count = completed.fetch_add(1, Ordering::Relaxed) + 1;
                    report(
                        progress,
                        "resources",
                        count,
                        total,
                        vec![item.measured(Completed, write.asset.size, write.asset.size, "bytes")],
                    );
                    Ok::<_, AppError>((stage_rel, write.destination))
                });
            }
            // 网络和写入任务都在本作用域内；任一文件失败时丢弃其余下载，
            // 只读校验任务不写盘。已通过校验的块可在下次继续使用。
            let Some((stage, destination)) = jobs.try_next().await? else {
                break;
            };
            installs.insert(path_key(&destination), (stage, destination));
        }
    }

    let sdk_download = ConversionItem::new("downloadSdk", None);
    let sdk_extract = ConversionItem::new("extractSdk", None);
    let config = path_item("prepareConfig", config_name);
    let mut channel_rows = Vec::new();
    if resources.sdk.is_some() {
        channel_rows.extend([sdk_download.state(Pending), sdk_extract.state(Pending)]);
    }
    channel_rows.push(config.state(Pending));
    report(progress, "channel", 0, 0, channel_rows);
    for region in [&CHINA, &OVERSEA] {
        for dll in SDK_FILES {
            let path = Path::new(region.data).join("Plugins").join(dll);
            removed.insert(path_key(&path), path);
        }
    }
    removed.insert("sdk_pkg_version".to_owned(), "sdk_pkg_version".into());

    // 渠道 SDK 覆盖主包中同路径的文件，废弃规则在 SDK 之后执行。
    for key in removed.keys() {
        installs.remove(key);
    }
    if let Some(sdk) = resources.sdk {
        let sdk_root = scratch.path().join("sdk");
        fs::create_dir(&sdk_root)?;
        report(progress, "channel", 0, 0, vec![sdk_download.state(Running)]);
        let version_file = game_path(&sdk.version_file)?;
        removed.insert(path_key(&version_file), version_file);

        for path in stage_sdk(client, &sdk, sdk_cache, &sdk_root, |step| {
            let item = match step {
                SdkProgress::Downloading(done, total) => {
                    sdk_download.measured(Running, done, total, "bytes")
                }
                SdkProgress::Downloaded(total) => {
                    sdk_download.measured(Completed, total, total, "bytes")
                }
                SdkProgress::Extracting(done, total) => {
                    sdk_extract.measured(Running, done, total, "entries")
                }
                SdkProgress::Extracted(total) => {
                    sdk_extract.measured(Completed, total, total, "entries")
                }
            };
            report(progress, "channel", 0, 0, vec![item]);
        })
        .await?
        {
            installs.insert(path_key(&path), (scratch_rel.join("sdk").join(&path), path));
        }
    }
    for name in resources.deprecated {
        let path = game_path(&name)?;
        let key = path_key(&path);
        if key == "config.ini" || key == to.exe.to_ascii_lowercase() {
            return Err(AppError::internal("渠道废弃文件清单包含目标启动所需的文件"));
        }
        installs.remove(&key);
        removed.insert(key, path);
    }

    report(progress, "channel", 0, 0, vec![config.state(Running)]);
    let updated_ini = channel_ini(old_config, target, target_version);
    let staged_ini = scratch.path().join("config.ini");
    write_synced(&staged_ini, updated_ini.as_bytes())?;
    report(progress, "channel", 0, 0, vec![config.state(Completed)]);
    let rollback_dir = scratch_rel.join("rollback");

    ensure_stopped()?;
    let move_data = path_item("moveDataDirectory", Path::new(to.data));
    let write_config = path_item("writeConfig", config_name);
    let verify = ConversionItem::new("verifyInstallation", None);
    let mut install_rows = Vec::new();
    if cross_region {
        install_rows.push(move_data.state(Pending));
    }
    install_rows.extend(removed.values().map(|path| path_item("removeFile", path)));
    install_rows.extend(
        installs
            .values()
            .map(|(_, path)| path_item("installFile", path)),
    );
    install_rows.extend([write_config.state(Pending), verify.state(Pending)]);
    let total = install_rows.len();
    for batch in install_rows.chunks(128) {
        report(progress, "install", 0, total, batch.to_vec());
    }
    let mut completed = 0;
    let mut step = |item: &ConversionItem, state| {
        if matches!(state, Completed) {
            completed += 1;
        }
        report(
            progress,
            "install",
            completed,
            total,
            vec![item.state(state)],
        );
    };
    // 恢复日志可能需要暂存路径。提交失败时保留该目录，供下次恢复。
    let scratch_path = scratch.keep();
    let committed = files.commit(|transaction| {
        if cross_region {
            step(&move_data, Running);
            let target_data = Path::new(to.data);
            if metadata(&checked_path(files.root, target_data)?)?.is_some() {
                transaction.move_path(
                    target_data,
                    &scratch_rel.join("previous-target-data").join(target_data),
                )?;
            }
            transaction.move_path(Path::new(from.data), target_data)?;
            step(&move_data, Completed);
        }
        for path in removed.values() {
            let item = path_item("removeFile", path);
            step(&item, Running);
            transaction.set_aside(path, &rollback_dir)?;
            step(&item, Completed);
        }
        for (key, (stage, destination)) in &installs {
            let item = path_item("installFile", destination);
            step(&item, Running);
            if !removed.contains_key(key) {
                transaction.set_aside(destination, &rollback_dir)?;
            }
            transaction.move_path(stage, destination)?;
            step(&item, Completed);
        }
        step(&write_config, Running);
        transaction.set_aside(config_name, &rollback_dir)?;
        transaction.move_path(&scratch_rel.join(config_name), config_name)?;
        step(&write_config, Completed);
        step(&verify, Running);
        let executable = checked_path(files.root, Path::new(to.exe))?;
        if !executable.is_file() {
            return Err(AppError::not_found(format!(
                "转换后的游戏程序不存在：{}",
                executable.display()
            )));
        }
        if target == GameChannel::Bilibili && !checked_path(files.root, &sdk_path)?.is_file() {
            return Err(AppError::not_found("目标 B 服 SDK 缺少 PCGameSDK.dll"));
        }
        step(&verify, Completed);
        Ok(())
    });
    if files.needs_recovery() {
        return committed;
    }
    if let Err(error) = fs::remove_dir_all(&scratch_path) {
        return Err(AppError::internal(format!(
            "{}无法清理转换暂存目录 {}：{error}",
            committed
                .as_ref()
                .err()
                .map(|e| format!("转换失败：{e}。"))
                .unwrap_or_default(),
            scratch_path.display()
        )));
    }
    committed
}

struct ResourcePlan<'a> {
    removed: Vec<PathBuf>,
    writes: Vec<ResourceWrite<'a>>,
}

struct ResourceWrite<'a> {
    asset: &'a Asset,
    destination: PathBuf,
    source: Option<(PathBuf, &'a Asset)>,
}

impl ResourceWrite<'_> {
    fn staging_paths(&self) -> (PathBuf, PathBuf) {
        let key = hex::encode(Md5::digest(path_key(&self.destination).as_bytes()));
        let md5 = self.asset.md5.to_ascii_lowercase();
        let stage = Path::new(STAGE);
        (
            stage.join(format!("{key}-{}-{md5}", self.asset.size)),
            stage.join(format!("{key}-{md5}.chunks")),
        )
    }
}

fn resource_plan<'a>(
    root: &Path,
    from: &Region,
    to: &Region,
    source: &'a Build,
    target: &'a Build,
) -> AppResult<ResourcePlan<'a>> {
    let mut source = index_assets(from, source)?;
    let target = index_assets(to, target)?;
    let mut writes = Vec::new();
    for (key, (destination, asset)) in target {
        let previous = source.remove(&key);
        let unchanged = if let Some((path, old)) = &previous {
            old.size == asset.size
                && old.md5.eq_ignore_ascii_case(&asset.md5)
                && metadata(&checked_path(root, path)?)?
                    .is_some_and(|m| m.is_file() && m.len() == asset.size)
        } else {
            false
        };
        if !unchanged {
            writes.push(ResourceWrite {
                asset,
                destination,
                source: previous,
            });
        }
    }
    let removed = source
        .into_iter()
        .map(|((is_data, key), (path, _))| {
            if is_data {
                Path::new(to.data).join(path.iter().skip(1).collect::<PathBuf>())
            } else {
                debug_assert_eq!(key, path_key(&path));
                path
            }
        })
        .collect();
    Ok(ResourcePlan { removed, writes })
}

fn index_assets<'a>(
    region: &Region,
    build: &'a Build,
) -> AppResult<BTreeMap<(bool, String), (PathBuf, &'a Asset)>> {
    let mut index = BTreeMap::new();
    for asset in &build.assets {
        if asset.chunks.is_empty() && asset.md5.is_empty() && asset.size == 0 {
            // 清单中的目录条目不参与文件差异；文件安装时创建所需目录。
            continue;
        }
        let path = game_path(&asset.name)?;
        if !api::valid_md5(&asset.md5) {
            return Err(AppError::internal(format!(
                "清单文件 {} 缺少有效 MD5",
                asset.name
            )));
        }
        let first = path.iter().next().expect("已验证的路径非空");
        let data = first.eq_ignore_ascii_case(region.data);
        let key = if data {
            path_key(&path.iter().skip(1).collect::<PathBuf>())
        } else {
            path_key(&path)
        };
        if index.insert((data, key), (path, asset)).is_some() {
            return Err(AppError::internal(format!(
                "清单包含重复游戏文件：{}",
                asset.name
            )));
        }
    }
    Ok(index)
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

fn verified_file(path: &Path, asset: &Asset) -> AppResult<bool> {
    match metadata(path)? {
        Some(meta) if meta.is_file() && meta.len() == asset.size => {
            verify_contents(&mut File::open(path)?, asset)
        }
        _ => Ok(false),
    }
}

fn verify_contents(file: &mut File, asset: &Asset) -> AppResult<bool> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Md5::new();
    let size = io::copy(file, &mut hash)?;
    Ok(size == asset.size && hex::encode(hash.finalize()).eq_ignore_ascii_case(&asset.md5))
}

fn ordered_chunks(asset: &Asset) -> AppResult<Vec<&Chunk>> {
    let mut chunks: Vec<_> = asset.chunks.iter().collect();
    chunks.sort_unstable_by_key(|chunk| chunk.offset);
    let mut end = 0u64;
    for chunk in &chunks {
        if chunk.offset != end || chunk.size == 0 || !api::valid_md5(&chunk.md5) {
            return Err(AppError::internal(format!(
                "{} 的 chunk 区间或校验值无效",
                asset.name
            )));
        }
        end = end
            .checked_add(chunk.size)
            .ok_or_else(|| AppError::internal("Sophon 文件大小溢出"))?;
    }
    if end != asset.size {
        return Err(AppError::internal(format!(
            "{} 的 chunk 长度与文件大小不符",
            asset.name
        )));
    }
    Ok(chunks)
}

async fn assemble_file(
    client: &Client,
    download: &Download,
    root: &Path,
    write: &ResourceWrite<'_>,
    chunk_cache: &Path,
    output: &mut File,
    mut progress: impl FnMut(u64, super::conversion_progress::ItemStatus),
) -> AppResult<()> {
    let chunks = ordered_chunks(write.asset)?;
    progress(0, Running);

    let source = write
        .source
        .as_ref()
        .map(|(path, asset)| checked_path(root, path).map(|path| (path, asset)))
        .transpose()?;
    let mut local = source.as_ref().and_then(|(path, _)| File::open(path).ok());
    let locations: HashMap<_, _> = source
        .into_iter()
        .flat_map(|(_, asset)| &asset.chunks)
        .map(|chunk| ((chunk.md5.to_ascii_lowercase(), chunk.size), chunk.offset))
        .collect();

    let mut downloads = BTreeMap::<_, Vec<Chunk>>::new();
    let mut assembled = 0;
    let mut last_report = Instant::now();
    for chunk in chunks {
        let key = (chunk.md5.to_ascii_lowercase(), chunk.size);
        if let (Some(file), Some(&offset)) = (local.as_mut(), locations.get(&key)) {
            if let Some(data) = read_local_chunk(file, chunk, offset)? {
                write_chunk(output, chunk, &data)?;
                assembled += chunk.size;
                if last_report.elapsed() >= Duration::from_millis(100) {
                    progress(assembled, Running);
                    last_report = Instant::now();
                }
                continue;
            }
        }
        downloads.entry(key).or_default().push(chunk.clone());
    }
    if !downloads.is_empty() {
        fs::create_dir_all(chunk_cache)?;
    }
    let mut pending = stream::iter(downloads.into_values().map(|group| async move {
        let data = cached_chunk(client, download, &group[0], chunk_cache)
            .await
            .map_err(|e| {
                let error = match e {
                    AppError::Http(err) if err.is_timeout() => "连接或读取超时".to_owned(),
                    AppError::Http(err) => err.without_url().to_string(),
                    other => other.to_string(),
                };
                AppError::internal(format!(
                    "准备 {} 失败：{error}。已校验的数据块已保留，可重试。",
                    write.asset.name
                ))
            })?;
        Ok::<_, AppError>((group, data))
    }))
    .buffer_unordered(parallelism());
    loop {
        // 仅给等待下一块设置提示计时器，不中断仍在传输的数据。
        let next = match tokio::time::timeout(Duration::from_secs(6), pending.try_next()).await {
            Ok(result) => result?,
            Err(_) => {
                progress(assembled, Waiting);
                pending.try_next().await?
            }
        };
        let Some((group, data)) = next else { break };
        for chunk in group {
            write_chunk(output, &chunk, &data)?;
            assembled += chunk.size;
        }
        if last_report.elapsed() >= Duration::from_millis(100) {
            progress(assembled, Running);
            last_report = Instant::now();
        }
    }
    progress(assembled, Running);
    if !verify_contents(output, write.asset)? {
        return Err(AppError::internal(format!(
            "暂存文件 {} 的长度或 MD5 校验失败",
            write.asset.name
        )));
    }
    output.sync_all()?;
    if let Err(error) = fs::remove_dir_all(chunk_cache) {
        if error.kind() != io::ErrorKind::NotFound {
            return Err(AppError::internal(format!(
                "无法清理数据块缓存 {}：{error}",
                chunk_cache.display()
            )));
        }
    }
    Ok(())
}

fn read_local_chunk(file: &mut File, chunk: &Chunk, offset: u64) -> AppResult<Option<Vec<u8>>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut data = Vec::new();
    file.take(chunk.size).read_to_end(&mut data)?;
    Ok(valid_chunk(chunk, &data).then_some(data))
}

fn chunk_path(cache: &Path, chunk: &Chunk) -> AppResult<PathBuf> {
    // 缓存使用目标块内容标识。校验通过后可直接重试，无需保留完整压缩包。
    let path = checked_path(
        cache,
        Path::new(&format!(
            "{}-{}",
            chunk.md5.to_ascii_lowercase(),
            chunk.size
        )),
    )?;
    Ok(path)
}

fn read_cached_chunk(chunk: &Chunk, cache: &Path) -> AppResult<Option<Vec<u8>>> {
    let path = chunk_path(cache, chunk)?;
    if metadata(&path)?.is_some_and(|meta| meta.is_file() && meta.len() == chunk.size) {
        let data = fs::read(&path)?;
        if valid_chunk(chunk, &data) {
            return Ok(Some(data));
        }
    }
    Ok(None)
}

async fn cached_chunk(
    client: &Client,
    download: &Download,
    chunk: &Chunk,
    cache: &Path,
) -> AppResult<Vec<u8>> {
    if let Some(data) = read_cached_chunk(chunk, cache)? {
        return Ok(data);
    }
    let path = chunk_path(cache, chunk)?;
    let url = download.url(&chunk.name)?;
    // 网络重试交给下载器，仅在传输成功而解压或明文校验失败时重新获取。
    let mut retries = 0;
    let data = loop {
        let raw = client
            .fetch(&url, Some(chunk.compressed_size), None, |_| {})
            .await?;
        let input = File::open(&raw)?;
        match decode_chunk(input, chunk) {
            Ok(data) => break data,
            Err(e) if retries < 3 => {
                retries += 1;
                log::warn!("块 {} 校验失败，第 {retries} 次重新下载：{e}", chunk.name);
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            Err(e) => return Err(e),
        }
    };
    let mut temp = tempfile::NamedTempFile::new_in(cache)?;
    temp.write_all(&data)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    Ok(data)
}

fn decode_chunk(input: File, chunk: &Chunk) -> AppResult<Vec<u8>> {
    let mut data = Vec::new();
    zstd::stream::read::Decoder::new(input)?
        .take(chunk.size.saturating_add(1))
        .read_to_end(&mut data)?;
    if !valid_chunk(chunk, &data) {
        return Err(AppError::internal(format!(
            "数据块 {} 长度或 MD5 校验失败",
            chunk.name
        )));
    }
    Ok(data)
}

fn valid_chunk(chunk: &Chunk, bytes: &[u8]) -> bool {
    bytes.len() as u64 == chunk.size
        && hex::encode(Md5::digest(bytes)).eq_ignore_ascii_case(&chunk.md5)
}

fn write_chunk(file: &mut File, chunk: &Chunk, data: &[u8]) -> AppResult<()> {
    file.seek(SeekFrom::Start(chunk.offset))?;
    file.write_all(data)?;
    Ok(())
}

enum SdkProgress {
    Downloading(u64, u64),
    Downloaded(u64),
    Extracting(u64, u64),
    Extracted(u64),
}

fn sdk_cache_entry(cache: &Path, package: &SdkPackage) -> AppResult<(PathBuf, u64)> {
    let size = package
        .size
        .parse::<u64>()
        .map_err(|_| AppError::internal("渠道 SDK 包大小无效"))?;
    if !api::valid_md5(&package.md5) {
        return Err(AppError::internal("渠道 SDK 缺少有效 MD5"));
    }
    let name = format!("{}.zip", package.md5.to_ascii_lowercase());
    Ok((checked_path(cache, Path::new(&name))?, size))
}

fn verified_sdk_cache(cache: &Path, package: &SdkPackage) -> AppResult<Option<File>> {
    let (path, size) = sdk_cache_entry(cache, package)?;
    if !metadata(&path)?.is_some_and(|meta| meta.is_file() && meta.len() == size) {
        return Ok(None);
    }
    let mut file = File::open(path)?;
    let mut hash = Md5::new();
    let count = io::copy(&mut file, &mut hash)?;
    if count != size || !hex::encode(hash.finalize()).eq_ignore_ascii_case(&package.md5) {
        return Ok(None);
    }
    file.rewind()?;
    Ok(Some(file))
}

fn installed_sdk_matches(root: &Path, package: &SdkPackage, zip: File) -> AppResult<bool> {
    let version_path = game_path(&package.version_file)?;
    let marker = checked_path(root, &version_path)?;
    let mut archive = zip::ZipArchive::new(zip)
        .map_err(|error| AppError::internal(format!("无法打开渠道 SDK：{error}")))?;
    let marker_matches = {
        let Ok(mut entry) = archive.by_name(&package.version_file) else {
            return Ok(false);
        };
        if entry.size() > 1024 * 1024
            || !metadata(&marker)?.is_some_and(|meta| meta.is_file() && meta.len() == entry.size())
        {
            return Ok(false);
        }
        let mut expected = Vec::new();
        entry.read_to_end(&mut expected)?;
        fs::read(&marker)? == expected
    };
    if !marker_matches {
        return Ok(false);
    }
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| AppError::internal(format!("无法读取渠道 SDK：{error}")))?;
        if !entry.is_dir() {
            let path = checked_path(root, &game_path(entry.name())?)?;
            if !metadata(&path)?.is_some_and(|meta| meta.is_file() && meta.len() == entry.size()) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

async fn download_sdk(
    client: &Client,
    package: &SdkPackage,
    cache: &Path,
    progress: &mut impl FnMut(SdkProgress),
) -> AppResult<File> {
    let (cache_path, expected_size) = sdk_cache_entry(cache, package)?;
    if let Some(file) = verified_sdk_cache(cache, package)? {
        log::debug!("复用渠道 SDK 缓存，版本 {}", package.version);
        progress(SdkProgress::Downloaded(expected_size));
        return Ok(file);
    }
    fs::create_dir_all(cache)?;
    progress(SdkProgress::Downloading(0, expected_size));
    let mut md5 = [0; 16];
    hex::decode_to_slice(&package.md5, &mut md5).map_err(|_| AppError::internal("SDK MD5 无效"))?;
    let raw = client
        .fetch(
            &package.url,
            Some(expected_size),
            Some(download_api::Checksum::Md5(md5)),
            |size| progress(SdkProgress::Downloading(size, expected_size)),
        )
        .await
        .map_err(|e| AppError::internal(format!("渠道 SDK 下载或 MD5 校验失败：{e}")))?;
    let mut zip = tempfile::NamedTempFile::new_in(cache)?;
    io::copy(&mut File::open(raw.as_ref() as &Path)?, zip.as_file_mut())?;
    let size = expected_size;
    zip.as_file().sync_all()?;
    let mut zip = zip.persist(&cache_path).map_err(|error| error.error)?;
    zip.rewind()?;
    progress(SdkProgress::Downloaded(size));
    Ok(zip)
}

async fn stage_sdk(
    client: &Client,
    package: &SdkPackage,
    cache: &Path,
    root: &Path,
    mut progress: impl FnMut(SdkProgress),
) -> AppResult<Vec<PathBuf>> {
    let zip = download_sdk(client, package, cache, &mut progress).await?;
    let mut archive = zip::ZipArchive::new(zip)
        .map_err(|error| AppError::internal(format!("无法打开渠道 SDK：{error}")))?;
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    let entries = archive.len() as u64;
    progress(SdkProgress::Extracting(0, entries));
    let mut last_report = Instant::now();
    for index in 0..archive.len() {
        if index != 0 && last_report.elapsed() >= Duration::from_millis(100) {
            progress(SdkProgress::Extracting(index as u64, entries));
            last_report = Instant::now();
        }
        let mut entry = archive
            .by_index(index)
            .map_err(|error| AppError::internal(format!("无法读取渠道 SDK：{error}")))?;
        let path = game_path(entry.name())?;
        if entry.is_dir() {
            continue;
        }
        let key = path_key(&path);
        if entry.is_symlink()
            || !seen.insert(key.clone())
            || ["config.ini", "yuanshen.exe", "genshinimpact.exe"].contains(&key.as_str())
        {
            return Err(AppError::internal(format!(
                "渠道 SDK 包含无效条目：{}",
                entry.name()
            )));
        }
        let destination = root.join(&path);
        fs::create_dir_all(destination.parent().expect("SDK 路径有父目录"))?;
        let mut file = File::create(&destination)?;
        io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
        files.push(path);
    }
    progress(SdkProgress::Extracted(entries));
    Ok(files)
}

fn write_synced(path: &Path, data: &[u8]) -> AppResult<()> {
    let mut file = File::create(path)?;
    file.write_all(data)?;
    file.sync_all()?;
    Ok(())
}

pub(super) fn read_channel_ini(content: &str) -> HashMap<String, String> {
    let mut general = true;
    let mut values = HashMap::new();
    for line in content.trim_start_matches('\u{feff}').lines() {
        if let Some(section) = section(line) {
            general = section.eq_ignore_ascii_case("General");
        } else if general {
            if let Some((key, value)) = line.split_once('=') {
                values.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
            }
        }
    }
    values
}

fn section(line: &str) -> Option<&str> {
    line.trim()
        .strip_prefix('[')?
        .split_once(']')
        .map(|(name, _)| name.trim())
}

fn channel_ini(content: &str, channel: GameChannel, version: Option<&str>) -> String {
    let profile = channel.profile();
    let mut fields = BTreeMap::from([
        ("channel", profile.channel),
        ("sub_channel", profile.sub_channel),
        ("cps", profile.cps),
    ]);
    if let Some(version) = version {
        fields.insert("game_version", version);
    }
    let newline = if content.is_empty() || content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut output = String::new();
    let mut general = true;
    let mut saw_general = false;
    let mut added = BTreeSet::new();
    if content.starts_with('\u{feff}') {
        output.push('\u{feff}');
    }
    for line in content.trim_start_matches('\u{feff}').lines() {
        if let Some(name) = section(line) {
            let next_general = name.eq_ignore_ascii_case("General");
            if general && saw_general && !next_general {
                append_missing(&mut output, &fields, &mut added, newline);
            }
            general = next_general;
            saw_general |= general;
        } else if general {
            if let Some((left, value)) = line.split_once('=') {
                let key = left.trim().to_ascii_lowercase();
                if let Some((&key, &replacement)) = fields.get_key_value(key.as_str()) {
                    added.insert(key);
                    if value.trim() != replacement {
                        output.push_str(left);
                        output.push('=');
                        output.push_str(replacement);
                        output.push_str(newline);
                        continue;
                    }
                }
            }
        }
        output.push_str(line);
        output.push_str(newline);
    }
    if !saw_general && added.len() != fields.len() {
        output.push_str("[General]");
        output.push_str(newline);
    }
    append_missing(&mut output, &fields, &mut added, newline);
    output
}

fn append_missing<'a>(
    output: &mut String,
    fields: &BTreeMap<&'a str, &str>,
    added: &mut BTreeSet<&'a str>,
    newline: &str,
) {
    for (&key, &value) in fields {
        if added.insert(key) {
            output.push_str(key);
            output.push('=');
            output.push_str(value);
            output.push_str(newline);
        }
    }
}

#[cfg(test)]
#[path = "conversion_tests.rs"]
mod tests;

#[cfg(test)]
#[tokio::test]
async fn conversion_cache_roundtrip() {
    use tests::{asset, chunk, chunk_server};
    let game = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let root = game.path();
    let client = Client::new(&Default::default()).unwrap();
    fs::create_dir(root.join(CHINA.data)).unwrap();
    fs::write(root.join(CHINA.exe), b"cn").unwrap();
    let (cn, cn_body) = chunk("cn", b"cn", 0);
    let (os, os_body) = chunk("os", b"os", 0);
    let (download, requests) = chunk_server(HashMap::from([
        ("/cn.zst".into(), cn_body),
        ("/os.zst".into(), os_body),
    ]))
    .await;
    let mut builds = (
        Build {
            tag: "1".into(),
            chunks: download.clone(),
            assets: vec![asset(CHINA.exe, b"cn", vec![cn])],
        },
        Build {
            tag: "1".into(),
            chunks: download,
            assets: vec![asset(OVERSEA.exe, b"os", vec![os])],
        },
    );
    let entry = |region: &Region, data: &[u8]| {
        region_cache(cache.path(), region)
            .unwrap()
            .join(format!("{}.bin", hex::encode(Md5::digest(data))))
    };
    let cn_path = entry(&CHINA, b"cn");
    let os_path = entry(&OVERSEA, b"os");
    let expired = entry(&CHINA, b"old");
    for turn in 0..5 {
        let (from, channel) = if turn % 2 == 0 {
            (&CHINA, GameChannel::Oversea)
        } else {
            (&OVERSEA, GameChannel::Official)
        };
        let to = channel.profile().region;
        if turn == 4 {
            fs::write(&expired, b"old").unwrap();
            fs::write(&cn_path, b"xx").unwrap();
            fs::write(&os_path, b"yy").unwrap();
        }
        audit_region(&client, cache.path(), from, Some(&builds.0))
            .await
            .unwrap();
        audit_region(&client, cache.path(), to, Some(&builds.1))
            .await
            .unwrap();
        if turn == 4 {
            assert!(!expired.exists() && !cn_path.exists() && !os_path.exists());
        }
        let files = ConversionFiles::open(root).unwrap();
        apply_conversion(
            &client,
            &files,
            &cache.path().join("channel-sdk"),
            from,
            channel,
            "",
            api::ChannelResources {
                sdk: None,
                deprecated: vec![],
            },
            Some(&builds),
            &|_| {},
            || Ok(()),
        )
        .await
        .unwrap();
        assert!(verified_file(&root.join(to.exe), &builds.1.assets[0]).unwrap());
        assert_eq!(requests.lock().unwrap().len(), [1, 2, 2, 2, 3][turn]);
        std::mem::swap(&mut builds.0, &mut builds.1);
    }
    assert_eq!(*requests.lock().unwrap(), ["/os.zst", "/cn.zst", "/os.zst"]);
    assert!(!cn_path.exists());
    assert_eq!(fs::read(os_path).unwrap(), b"os");
    assert!(!root.join(".snap-hutao-conversion").exists());
}
