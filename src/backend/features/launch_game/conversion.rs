//! 比对主清单、准备目标文件，再提交渠道和游戏资源变更。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use futures_util::{
    StreamExt, TryStreamExt,
    stream::{self, FuturesUnordered},
};
use md5::{Digest, Md5};
use reqwest::Client;

use crate::backend::core::{AppError, AppResult};

use super::conversion_fs::{ConversionFiles, checked_path, game_path, metadata};
use super::conversion_metadata::{
    self as api, Asset, Build, CHINA, Chunk, Download, OVERSEA, Region, SdkPackage,
};
use super::conversion_progress::{ConversionItem, ConversionProgress, ItemStatus::*, report};
use super::model::{GameChannel, GameInstallation};

const SDK_FILES: [&str; 3] = [
    "PCGameSDK.dll",
    "EOSSDK-Win64-Shipping.dll",
    "PluginEOSSDK.dll",
];
const DOWNLOAD_CONCURRENCY: usize = 4;
const FILE_CONCURRENCY: usize = 3;

pub(super) async fn convert(
    client: &Client,
    cache: &Path,
    files: &ConversionFiles<'_>,
    installed: &GameInstallation,
    target: GameChannel,
    progress: &impl Fn(ConversionProgress),
    ensure_stopped: impl Fn() -> AppResult<()>,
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
        let (source, target) = tokio::try_join!(
            track_metadata(
                progress,
                source,
                api::game_build(
                    client,
                    from.region,
                    installed.version.as_deref(),
                    &manifest_cache
                )
            ),
            track_metadata(
                progress,
                destination,
                api::game_build(client, to.region, None, &manifest_cache)
            ),
        )?;
        Ok::<_, AppError>(Some((source, target)))
    };
    let (resources, builds) = tokio::try_join!(resources, builds)?;
    if already_configured && let Some(sdk) = &resources.sdk {
        let cache = sdk_cache_dir(files)?;
        if let Some(archive) = verified_sdk_cache(&cache, sdk)?
            && installed_sdk_matches(files.root, sdk, archive)?
        {
            return Ok(false);
        }
    }
    apply_conversion(
        client,
        files,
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
    from: &Region,
    target: GameChannel,
    old_config: &str,
    resources: api::ChannelResources,
    builds: Option<&(Build, Build)>,
    progress: &impl Fn(ConversionProgress),
    ensure_stopped: impl Fn() -> AppResult<()>,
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
    let work_rel = files
        .work
        .strip_prefix(files.root)
        .expect("转换目录位于游戏目录内");
    let staging_rel = work_rel.join("staged");
    let staging = checked_path(files.root, &staging_rel)?;
    fs::create_dir_all(&staging)?;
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
        let backups: Arc<[PathBuf]> = files.backup_directories()?.into();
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
        let staging_rel = &staging_rel;
        let staging = &staging;
        let backups = &backups;
        let download = &target.chunks;
        let mut pending = plan.writes.into_iter().zip(rows);
        let mut jobs = FuturesUnordered::new();
        let mut failure = None;
        loop {
            while failure.is_none() && jobs.len() < FILE_CONCURRENCY {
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
                    let key = hex::encode(Md5::digest(path_key(&write.destination).as_bytes()));
                    let md5 = write.asset.md5.to_ascii_lowercase();
                    let stage_rel = staging_rel.join(format!("{key}-{}-{md5}", write.asset.size));
                    let stage = checked_path(root, &stage_rel)?;
                    let check_stage = stage.clone();
                    let root_path = root.to_owned();
                    let destination = write.destination.clone();
                    let asset = write.asset.clone();
                    let backup_paths = Arc::clone(backups);
                    let staging_dir = staging.clone();
                    let ready = tokio::task::spawn_blocking(move || {
                        prepare_cached_file(
                            &root_path,
                            &backup_paths,
                            &destination,
                            &check_stage,
                            &staging_dir,
                            &asset,
                        )
                    })
                    .await
                    .map_err(|error| AppError::internal(format!("缓存校验任务失败：{error}")))??;
                    if !ready {
                        let chunk_cache =
                            checked_path(root, &staging_rel.join(format!("{key}-{md5}.chunks")))?;
                        let mut temporary = tempfile::NamedTempFile::new_in(staging)?;
                        assemble_file(
                            client,
                            download,
                            root,
                            &write,
                            &chunk_cache,
                            temporary.as_file_mut(),
                            |bytes| {
                                update(item.measured(Running, bytes, write.asset.size, "bytes"));
                            },
                        )
                        .await?;
                        temporary.persist(&stage).map_err(|error| error.error)?;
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
            // 等待已经启动的磁盘任务退出，然后才释放游戏目录锁。
            match jobs.next().await {
                Some(Ok((stage, destination))) => {
                    installs.insert(path_key(&destination), (stage, destination));
                }
                Some(Err(error)) => {
                    failure.get_or_insert(error);
                }
                None => break,
            }
        }
        if let Some(error) = failure {
            return Err(error);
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
        let sdk_cache = sdk_cache_dir(files)?;
        for path in stage_sdk(client, &sdk, &sdk_cache, &sdk_root, |step| {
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
            transaction.backup(path, &rollback_dir)?;
            step(&item, Completed);
        }
        for (key, (stage, destination)) in &installs {
            let item = path_item("installFile", destination);
            step(&item, Running);
            if !removed.contains_key(key) {
                transaction.backup(destination, &rollback_dir)?;
            }
            transaction.move_path(stage, destination)?;
            step(&item, Completed);
        }
        step(&write_config, Running);
        transaction.backup(config_name, &rollback_dir)?;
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

fn prepare_cached_file(
    root: &Path,
    backups: &[PathBuf],
    destination: &Path,
    stage: &Path,
    staging: &Path,
    asset: &Asset,
) -> AppResult<bool> {
    if verified_file(stage, asset)? {
        return Ok(true);
    }
    let mut buffer = Vec::new();
    for backup in backups {
        let candidate = checked_path(root, &backup.join(destination))?;
        if !metadata(&candidate)?.is_some_and(|meta| meta.is_file() && meta.len() == asset.size) {
            continue;
        }
        let mut input = File::open(candidate)?;
        let mut temporary = tempfile::NamedTempFile::new_in(staging)?;
        if buffer.is_empty() {
            buffer.resize(256 * 1024, 0);
        }
        let mut hash = Md5::new();
        let mut size = 0;
        loop {
            let read = input.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            size += read as u64;
            if size > asset.size {
                break;
            }
            hash.update(&buffer[..read]);
            temporary.write_all(&buffer[..read])?;
        }
        // 仅发布实际复制内容通过校验的文件。旧版或损坏的备份继续尝试下一份。
        if size == asset.size && hex::encode(hash.finalize()).eq_ignore_ascii_case(&asset.md5) {
            temporary.as_file().sync_all()?;
            temporary.persist(stage).map_err(|error| error.error)?;
            return Ok(true);
        }
    }
    Ok(false)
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
    mut progress: impl FnMut(u64),
) -> AppResult<()> {
    let chunks = ordered_chunks(write.asset)?;
    progress(0);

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
                    progress(assembled);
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
        let data = cached_chunk(client, download, &group[0], chunk_cache).await?;
        Ok::<_, AppError>((group, data))
    }))
    .buffer_unordered(DOWNLOAD_CONCURRENCY);
    while let Some((group, data)) = pending.try_next().await? {
        for chunk in group {
            write_chunk(output, &chunk, &data)?;
            assembled += chunk.size;
        }
        if last_report.elapsed() >= Duration::from_millis(100) {
            progress(assembled);
            last_report = Instant::now();
        }
    }
    progress(assembled);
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

async fn cached_chunk(
    client: &Client,
    download: &Download,
    chunk: &Chunk,
    cache: &Path,
) -> AppResult<Vec<u8>> {
    // 缓存使用目标块内容标识。校验通过后可直接重试，无需保留完整压缩包。
    let path = checked_path(
        cache,
        Path::new(&format!(
            "{}-{}",
            chunk.md5.to_ascii_lowercase(),
            chunk.size
        )),
    )?;
    if metadata(&path)?.is_some_and(|meta| meta.is_file() && meta.len() == chunk.size) {
        let data = fs::read(&path)?;
        if valid_chunk(chunk, &data) {
            return Ok(data);
        }
    }
    let data = download_chunk(client, download, chunk).await?;
    let mut temp = tempfile::NamedTempFile::new_in(cache)?;
    temp.write_all(&data)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    Ok(data)
}

async fn download_chunk(client: &Client, download: &Download, chunk: &Chunk) -> AppResult<Vec<u8>> {
    let mut response = client
        .get(download.url(&chunk.name)?)
        .send()
        .await?
        .error_for_status()?;
    let mut raw = Vec::new();
    while let Some(bytes) = response.chunk().await? {
        if raw.len() as u64 + bytes.len() as u64 > chunk.compressed_size {
            return Err(AppError::internal(format!(
                "压缩数据块 {} 超出清单长度",
                chunk.name
            )));
        }
        raw.extend_from_slice(&bytes);
    }
    if raw.len() as u64 != chunk.compressed_size {
        return Err(AppError::internal(format!(
            "压缩数据块 {} 长度校验失败",
            chunk.name
        )));
    }
    let mut data = Vec::new();
    zstd::stream::read::Decoder::new(Cursor::new(raw))?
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

fn sdk_cache_dir(files: &ConversionFiles<'_>) -> AppResult<PathBuf> {
    let relative = files
        .work
        .strip_prefix(files.root)
        .expect("转换目录位于游戏目录内");
    checked_path(files.root, &relative.join("sdk-cache"))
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
    let mut last_report = Instant::now();
    let mut response = client.get(&package.url).send().await?.error_for_status()?;
    let mut zip = tempfile::NamedTempFile::new_in(cache)?;
    let mut hash = Md5::new();
    let mut size = 0;
    while let Some(bytes) = response.chunk().await? {
        size += bytes.len() as u64;
        if size > expected_size {
            return Err(AppError::internal("渠道 SDK 超出预期长度"));
        }
        hash.update(&bytes);
        zip.write_all(&bytes)?;
        if last_report.elapsed() >= Duration::from_millis(100) {
            progress(SdkProgress::Downloading(size, expected_size));
            last_report = Instant::now();
        }
    }
    if size != expected_size || !hex::encode(hash.finalize()).eq_ignore_ascii_case(&package.md5) {
        return Err(AppError::internal("渠道 SDK 长度或 MD5 校验失败"));
    }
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
