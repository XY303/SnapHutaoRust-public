//! 游戏安装、预下载和更新共用转换器的文件校验、暂存和事务提交。
use super::super::{
    conversion_progress::ItemStatus,
    service::{LaunchGameService, inspect_installation},
};
use super::*;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Install,
    Predownload,
    Update,
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct Request {
    pub kind: Kind,
    pub directory: PathBuf,
    pub channel: GameChannel,
    pub languages: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub version: String,
    pub download_bytes: u64,
    pub install_bytes: u64,
    pub available_bytes: u64,
    pub required_bytes: u64,
    pub finished: bool,
}

#[derive(Serialize)]
pub struct Progress {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
    pub file: String,
}

const AUDIO: [(&str, &str); 4] = [
    ("zh-cn", "Audio_Chinese_pkg_version"),
    ("en-us", "Audio_English(US)_pkg_version"),
    ("ja-jp", "Audio_Japanese_pkg_version"),
    ("ko-kr", "Audio_Korean_pkg_version"),
];

fn numeric_version(version: &str) -> AppResult<Vec<u32>> {
    version
        .split('.')
        .map(|s| {
            s.parse()
                .map_err(|_| AppError::invalid_argument("游戏版本号无效"))
        })
        .collect()
}

impl Request {
    fn validate(&mut self) -> AppResult<Option<String>> {
        let root = &self.directory;
        if !root.is_absolute() || root.parent().is_none() || !root.is_dir() {
            return Err(AppError::invalid_argument(
                "请选择有效的游戏目录，不能使用磁盘根目录",
            ));
        }
        if self.languages.is_empty()
            || self
                .languages
                .iter()
                .any(|lang| !AUDIO.iter().any(|(id, _)| lang == id))
        {
            return Err(AppError::invalid_argument("请选择有效的语音包"));
        }
        if self.kind != Kind::Install {
            for (id, name) in AUDIO {
                if checked_path(root, Path::new(name))?.is_file() {
                    self.languages.push(id.to_owned());
                }
            }
        }
        self.languages.sort();
        self.languages.dedup();
        if self.kind == Kind::Install {
            for entry in fs::read_dir(root)? {
                let name = entry?.file_name();
                if name != STAGE && name != super::super::conversion_fs::LOCK {
                    return Err(AppError::invalid_argument(
                        "首次安装请选择空目录，已有游戏请使用更新",
                    ));
                }
            }
            return Ok(None);
        }
        let exe = checked_path(root, Path::new(self.channel.profile().region.exe))?;
        checked_path(root, Path::new("config.ini"))?;
        if !exe.is_file() {
            return Err(AppError::not_found("未找到已安装的游戏程序"));
        }
        let current = inspect_installation(&exe)?;
        if current.channel != self.channel {
            return Err(AppError::invalid_argument("所选渠道与已安装的游戏不符"));
        }
        current
            .version
            .map(Some)
            .ok_or_else(|| AppError::not_found("无法读取当前游戏版本"))
    }
}

#[cfg(windows)]
fn available(root: &Path) -> AppResult<u64> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};
    let mut bytes = 0;
    // 目录字符串和输出指针在同步调用期间均有效。
    unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(root.as_os_str()),
            Some(&mut bytes),
            None,
            None,
        )
    }
    .map_err(|e| AppError::internal(format!("无法读取磁盘可用空间：{e}")))?;
    Ok(bytes)
}
#[cfg(not(windows))]
fn available(_: &Path) -> AppResult<u64> {
    Err(AppError::internal("仅支持 Windows 游戏安装"))
}

#[cfg(windows)]
pub fn pick_directory() -> AppResult<Option<String>> {
    use windows::Win32::{Foundation::ERROR_CANCELLED, System::Com::*, UI::Shell::*};
    use windows::core::HRESULT;
    // 对话框和 COM 对象只在当前 STA 线程中使用，返回前释放。
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| AppError::internal(e.to_string()))?;
        let result = (|| -> windows::core::Result<Option<String>> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(
                dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST,
            )?;
            if let Err(e) = dialog.Show(None) {
                if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    return Ok(None);
                }
                return Err(e);
            }
            let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let value = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            Ok(Some(value?))
        })();
        CoUninitialize();
        result.map_err(|e| AppError::internal(format!("选择安装目录失败：{e}")))
    }
}
#[cfg(not(windows))]
pub fn pick_directory() -> AppResult<Option<String>> {
    Err(AppError::internal("仅支持 Windows 文件夹选择器"))
}

struct Missing<'a> {
    cache: PathBuf,
    chunk: &'a Chunk,
    file: &'a str,
}

async fn plan_files<'a>(
    root: &Path,
    kind: Kind,
    region: &Region,
    builds: &'a (Build, Build),
) -> AppResult<(Plan, Vec<Missing<'a>>)> {
    let (source, target) = builds;
    let diff = resource_plan(root, region, region, source, target)?;
    let mut missing = Vec::new();
    let mut install_bytes = 0;
    let mut work_bytes = 0;
    let mut concurrent = [0u64; FILE_CONCURRENCY];
    for write in diff.writes {
        // 大型清单和本地缓存的校验期间也要响应取消。
        tokio::task::yield_now().await;
        let (stage, cache) = write.staging_paths();
        let asset = write.asset;
        install_bytes += asset.size;
        if verified_file(&checked_path(root, &stage)?, asset)? {
            continue;
        }
        let cache = checked_path(root, &cache)?;
        let mut known = BTreeSet::new();
        if let Some((path, old)) = &write.source
            && metadata(&checked_path(root, path)?)?
                .is_some_and(|m| m.is_file() && m.len() == old.size)
        {
            known.extend(
                old.chunks
                    .iter()
                    .map(|c| (c.md5.to_ascii_lowercase(), c.size)),
            );
        }
        let mut extra = 0;
        for (i, chunk) in ordered_chunks(asset)?.into_iter().enumerate() {
            if i % 16 == 15 {
                tokio::task::yield_now().await;
            }
            if !known.insert((chunk.md5.to_ascii_lowercase(), chunk.size))
                || read_cached_chunk(chunk, &cache)?.is_some()
            {
                continue;
            }
            extra += chunk.size;
            missing.push(Missing {
                cache: cache.clone(),
                chunk,
                file: &asset.name,
            });
        }
        if kind == Kind::Predownload {
            work_bytes += extra
        } else {
            work_bytes += asset.size;
            // 组装时每个并发文件都会暂存尚未下载的数据块。
            if extra > concurrent[0] {
                concurrent[0] = extra;
                concurrent.sort_unstable();
            }
        }
    }
    let plan = Plan {
        version: target.tag.clone(),
        download_bytes: missing.iter().map(|m| m.chunk.compressed_size).sum(),
        install_bytes,
        available_bytes: available(root)?,
        required_bytes: work_bytes + concurrent.iter().sum::<u64>(),
        finished: kind == Kind::Predownload && missing.is_empty(),
    };
    Ok((plan, missing))
}

async fn predownload(
    client: &Client,
    download: &Download,
    missing: Vec<Missing<'_>>,
    total: u64,
    send: &impl Fn(Progress),
) -> AppResult<()> {
    let mut tasks = FuturesUnordered::new();
    let mut missing = missing.into_iter();
    let mut completed = 0;
    let mut last = Instant::now();
    loop {
        while tasks.len() < parallelism() {
            let Some(item) = missing.next() else { break };
            tasks.push(async move {
                fs::create_dir_all(&item.cache)?;
                cached_chunk(client, download, item.chunk, &item.cache).await?;
                Ok::<_, AppError>((item.file, item.chunk.compressed_size))
            });
        }
        let Some((file, size)) = tasks.try_next().await? else {
            break;
        };
        completed += size;
        if last.elapsed() >= Duration::from_millis(100) || completed == total {
            send(Progress {
                phase: "download",
                completed,
                total,
                file: file.into(),
            });
            last = Instant::now();
        }
    }
    Ok(())
}

async fn cancellable<T>(
    cancel: &tokio::sync::Notify,
    operation: impl Future<Output = AppResult<T>>,
) -> AppResult<T> {
    // 取消只发生在异步等待点，已开始的同步事务会完整提交或回滚。
    tokio::select! {
        biased;
        _ = cancel.notified() => Err(AppError::internal("下载已取消，已校验的资源可在下次继续使用")),
        result = operation => result,
    }
}

impl LaunchGameService {
    pub async fn package(
        &self,
        request: Request,
        run: bool,
        send: impl Fn(Progress),
    ) -> AppResult<Plan> {
        // 切换选项时允许并行查询，查询不应持有游戏操作锁或修改游戏目录。
        if !run {
            return self.package_inner(request, false, send).await;
        }
        let _guard = self.lock_operation()?;
        cancellable(
            &self.cancel_package,
            self.package_inner(request, true, send),
        )
        .await
    }

    async fn package_inner(
        &self,
        mut request: Request,
        run: bool,
        send: impl Fn(Progress),
    ) -> AppResult<Plan> {
        let kind = request.kind;
        let channel = request.channel;
        let region = channel.profile().region;
        let root = request.directory.clone();
        if !root.is_absolute() || root.parent().is_none() || !root.is_dir() {
            return Err(AppError::invalid_argument("请选择有效的游戏目录"));
        }
        let files = if run {
            if ConversionFiles::pending(&root)? || kind != Kind::Predownload {
                self.ensure_game_stopped()?;
            }
            Some(ConversionFiles::open(&root)?)
        } else {
            if ConversionFiles::pending(&root)? {
                return Err(AppError::internal("上一次操作尚未恢复，请先重新检测游戏"));
            }
            None
        };
        let current = request.validate()?;
        send(Progress {
            phase: "metadata",
            completed: 0,
            total: 0,
            file: String::new(),
        });
        let client = Client::new(&self.ctx.config().get().network)?;
        let cache = &self.ctx.paths().cache_dir;
        let manifests = cache.join("sophon-manifests");
        let target = api::package_build(
            &client,
            region,
            None,
            &manifests,
            kind == Kind::Predownload,
            &request.languages,
        )
        .await?;
        if !target
            .assets
            .iter()
            .any(|a| a.name.eq_ignore_ascii_case(region.exe))
        {
            return Err(AppError::internal("目标清单缺少游戏主程序"));
        }
        let source = if let Some(version) = &current {
            if version == &target.tag {
                return Err(AppError::invalid_argument("当前已是目标版本"));
            }
            if numeric_version(version)? > numeric_version(&target.tag)? {
                return Err(AppError::invalid_argument(
                    "本地游戏版本高于目标版本，已取消操作",
                ));
            }
            api::package_build(
                &client,
                region,
                Some(version),
                &manifests,
                false,
                &request.languages,
            )
            .await?
        } else {
            Build {
                tag: String::new(),
                chunks: target.chunks.clone(),
                assets: Vec::new(),
            }
        };
        let builds = (source, target);
        let (mut plan, missing) = plan_files(&root, kind, region, &builds).await?;
        let Some(files) = files else { return Ok(plan) };
        if plan.required_bytes > plan.available_bytes {
            return Err(AppError::internal("游戏目录所在磁盘空间不足"));
        }
        if kind == Kind::Predownload {
            predownload(
                &client,
                &builds.1.chunks,
                missing,
                plan.download_bytes,
                &send,
            )
            .await?;
        } else {
            drop(missing);
            let old = if current.is_some() {
                fs::read_to_string(root.join("config.ini"))?
            } else {
                String::new()
            };
            let resources = api::channel_resources(&client, channel).await?;
            let tracker = Mutex::new(Tracker::default());
            let progress = |event| {
                tracker
                    .lock()
                    .unwrap()
                    .report(event, plan.install_bytes, &send)
            };
            apply_conversion(
                &client,
                &files,
                &checked_path(cache, Path::new("channel-sdk"))?,
                region,
                channel,
                &old,
                resources,
                Some(&builds),
                &progress,
                || {
                    self.ensure_game_stopped()?;
                    if request.validate()? != current {
                        return Err(AppError::internal("游戏版本已发生变化，请重新检查"));
                    }
                    Ok(())
                },
            )
            .await?;
            let exe = root.join(region.exe);
            self.save_game_path_to_config(&exe.to_string_lossy(), channel)?;
        }
        plan.finished = true;
        let total = if kind == Kind::Predownload {
            plan.download_bytes
        } else {
            plan.install_bytes
        };
        send(Progress {
            phase: "finish",
            completed: total,
            total,
            file: String::new(),
        });
        Ok(plan)
    }
}

#[derive(Default)]
struct Tracker {
    bytes: HashMap<String, u64>,
    completed: u64,
    last: Option<Instant>,
    installing: bool,
}
impl Tracker {
    fn report(&mut self, event: ConversionProgress, total: u64, send: &impl Fn(Progress)) {
        if event.phase == "install" && !self.installing {
            self.installing = true;
            send(Progress {
                phase: "install",
                completed: total,
                total,
                file: String::new(),
            });
            return;
        }
        for item in event.items {
            if item.operation != "prepareFile" || matches!(item.status, ItemStatus::Pending) {
                continue;
            }
            let Some(p) = item.progress else { continue };
            let old = self.bytes.insert(item.id, p.completed).unwrap_or(0);
            self.completed += p.completed.saturating_sub(old);
            if self.completed == total
                || self
                    .last
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
            {
                self.last = Some(Instant::now());
                send(Progress {
                    phase: "download",
                    completed: self.completed,
                    total,
                    file: item.path.unwrap_or_default(),
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
