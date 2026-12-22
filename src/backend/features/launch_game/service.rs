//! 启动游戏与多区服/渠道转换业务逻辑。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, RwLock};

use crate::backend::core::hoyolab::Region;
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::account::AccountService;
use tokio::sync::Mutex;

use super::auth_ticket::{RegistrySnapshot, create_auth_ticket, format_auth_ticket_arg};
use super::island::{
    IslandStartParams, launch_with_island_isolated, sync_island_dll, wait_for_process_exit_by_pid,
};
use super::locator::{detect_game_exe_path, pick_game_exe_with_explorer};
use super::model::{
    ChannelConvertResult, GameChannel, GameInstallation, GameStatus, LaunchOptions,
};

use super::conversion;
use super::conversion_fs::ConversionFiles;
use super::conversion_metadata::{CHINA, OVERSEA};
use super::conversion_progress::ConversionProgress;

pub struct LaunchGameService {
    pub(super) ctx: Arc<CoreContext>,
    pub(super) cancel_package: tokio::sync::Notify,
    operation: Mutex<()>,
    island_options: Arc<RwLock<LaunchOptions>>,
    island_last_error: Arc<RwLock<Option<String>>>,
}

impl LaunchGameService {
    pub fn cancel_package(&self) { self.cancel_package.notify_waiters(); }

    pub fn new(ctx: Arc<CoreContext>) -> Self {
        Self {
            ctx,
            operation: Mutex::new(()),
            cancel_package: tokio::sync::Notify::new(),
            island_options: Arc::new(RwLock::new(LaunchOptions::default())),
            island_last_error: Arc::new(RwLock::new(None)),
        }
    }

    /// 获取最近一次 Island 注入/运行期错误信息。
    pub fn get_island_last_error(&self) -> Option<String> {
        self.island_last_error
            .read()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// 自动检测游戏安装位置。
    pub async fn detect_installation(&self) -> AppResult<Option<GameInstallation>> {
        let _operation = self.lock_operation()?;
        let Some(path) = self.installation_path()? else {
            return Ok(None);
        };
        let inst = inspect_installation(&path)?;
        self.save_game_path_to_config(&inst.path, inst.channel)?;
        Ok(Some(inst))
    }

    pub(super) fn lock_operation(&self) -> AppResult<tokio::sync::MutexGuard<'_, ()>> {
        self.operation
            .try_lock()
            .map_err(|_| AppError::internal("正在处理游戏启动、下载或区服转换，请稍候"))
    }

    fn installation_path(&self) -> AppResult<Option<PathBuf>> {
        if let Some(path) = self
            .ctx
            .config()
            .get()
            .game
            .game_path
            .filter(|p| !p.trim().is_empty())
        {
            let path = PathBuf::from(path);
            if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
                if ConversionFiles::pending(parent)? {
                    self.ensure_game_stopped()?;
                    let _files = ConversionFiles::open(parent)?;
                }
                if path.is_file() {
                    return Ok(Some(path));
                }
                // 上次转换可能已提交，但应用配置还未来得及保存。
                for region in [&CHINA, &OVERSEA] {
                    let candidate = parent.join(region.exe);
                    if candidate.is_file() {
                        return Ok(Some(candidate));
                    }
                }
            }
        }
        Ok(detect_game_exe_path().map(PathBuf::from))
    }

    /// 手动指定游戏路径。
    pub async fn set_game_path(&self, path: String) -> AppResult<GameInstallation> {
        let _operation = self.lock_operation()?;
        let p = Path::new(path.trim());
        if !p.is_file() {
            return Err(AppError::not_found(format!("游戏可执行文件不存在：{path}")));
        }
        let inst = inspect_installation(p)?;
        self.save_game_path_to_config(&inst.path, inst.channel)?;
        Ok(inst)
    }

    /// 调用 Windows Explorer 文件选择框选择游戏可执行文件并保存。
    pub async fn pick_game_path(&self) -> AppResult<Option<GameInstallation>> {
        let _operation = self.lock_operation()?;
        let picked = tokio::task::spawn_blocking(pick_game_exe_with_explorer)
            .await
            .map_err(|e| AppError::internal(format!("打开文件选择框失败：{e}")))??;
        let Some(path) = picked else {
            return Ok(None);
        };
        let p = Path::new(path.trim());
        if !p.is_file() {
            return Err(AppError::not_found(format!("游戏可执行文件不存在：{path}")));
        }
        let inst = inspect_installation(p)?;
        self.save_game_path_to_config(&inst.path, inst.channel)?;
        Ok(Some(inst))
    }

    /// 读取启动参数。
    pub async fn get_options(&self) -> AppResult<LaunchOptions> {
        if let Some(raw) = self.ctx.database().get("launch_options")? {
            if let Ok(opts) = serde_json::from_str::<LaunchOptions>(&raw) {
                return Ok(opts);
            }
        }
        Ok(LaunchOptions {
            borderless: true,
            unlock_fps: false,
            target_fps: 120,
            using_hoyolab_account: true,
            auto_convert_channel: true,
            ..Default::default()
        })
    }

    /// 保存启动参数。
    pub async fn save_options(&self, options: LaunchOptions) -> AppResult<()> {
        if let Ok(mut guard) = self.island_options.write() {
            *guard = options.clone();
        }
        let raw = serde_json::to_string(&options)?;
        self.ctx.database().set("launch_options", &raw)
    }

    /// 启动游戏，`uid` 为空时使用当前角色；开启自动区服切换时会在启动前自动转换客户端渠道。
    pub async fn launch(
        &self,
        uid: Option<String>,
        progress: impl Fn(ConversionProgress),
    ) -> AppResult<()> {
        let _operation = self.lock_operation()?;
        let path = self
            .installation_path()?
            .ok_or_else(|| AppError::not_found("未找到游戏安装路径，请先配置游戏路径"))?;
        let mut inst = inspect_installation(&path)?;
        self.save_game_path_to_config(&inst.path, inst.channel)?;
        let opts = self.get_options().await?;

        let account_svc = AccountService::new(self.ctx.clone());
        let resolved_uid: Option<String> = match uid
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(u) => Some(u.to_owned()),
            None => account_svc
                .get_active_game_account()
                .await
                .ok()
                .flatten()
                .map(|acc| acc.uid),
        };

        if opts.auto_convert_channel {
            if let Some(target_channel) = resolved_uid.as_deref().and_then(channel_for_uid) {
                if target_channel != inst.channel {
                    log::info!(
                        "账号区服与当前客户端不一致（{:?} -> {:?}），开始自动切换区服",
                        inst.channel,
                        target_channel
                    );
                    let converted = self
                        .convert_channel_locked(&path, target_channel, &progress)
                        .await?;
                    inst = converted.installation;
                }
            }
        }

        // 启动前快照当前注册表登录态，避免免登票据登录覆盖原有账号状态。
        let registry_snapshot = RegistrySnapshot::capture(inst.channel);
        let mut auth_ticket: Option<String> = None;

        if opts.using_hoyolab_account && inst.channel != GameChannel::Bilibili {
            let creds = match resolved_uid.as_deref() {
                Some(u) => Some(account_svc.get_credentials_for_uid(u).await?),
                None => match account_svc.get_active_credentials().await {
                    Ok((_, creds)) => Some(creds),
                    Err(AppError::NotFound(_)) => None,
                    Err(err) => return Err(err),
                },
            };

            if let Some(creds) = creds {
                let ticket = create_auth_ticket(&self.ctx, &creds, inst.channel).await?;
                log::info!(
                    "已为账号 {}（{}）获取免登录启动票据",
                    creds.aid,
                    if creds.is_oversea { "国际服" } else { "国服" }
                );
                auth_ticket = Some(ticket);
            }
        }

        let mut args: Vec<String> = Vec::new();
        if opts.borderless {
            args.push("-popupwindow".to_owned());
        }
        if opts.fullscreen {
            args.push("-screen-fullscreen".to_owned());
            args.push("1".to_owned());
        }
        if let Some(w) = opts.width {
            args.push("-screen-width".to_owned());
            args.push(w.to_string());
        }
        if let Some(h) = opts.height {
            args.push("-screen-height".to_owned());
            args.push(h.to_string());
        }
        if let Some(m) = opts.monitor {
            args.push("-monitor".to_owned());
            args.push(m.to_string());
        }
        for extra in &opts.extra_args {
            if !extra.trim().is_empty() {
                args.push(extra.clone());
            }
        }
        let used_auth_ticket = if let Some(ticket) = auth_ticket.as_deref() {
            args.push(format_auth_ticket_arg(ticket));
            true
        } else {
            false
        };

        let exe_path = Path::new(&inst.path);
        let work_dir = exe_path
            .parent()
            .ok_or_else(|| AppError::internal("无法获取游戏目录"))?;

        if let Ok(mut guard) = self.island_options.write() {
            *guard = opts.clone();
        }

        let (child_pid, child_handle) = if opts.is_island_enabled {
            let version = inst
                .version
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| {
                    AppError::internal("无法识别当前游戏版本号，无法更新并注入 UnlockerIsland DLL")
                })?;
            sync_island_dll(&self.ctx, version).await?;

            let pid = launch_with_island_isolated(IslandStartParams {
                app: self.ctx.app().clone(),
                exe_path: exe_path.to_path_buf(),
                work_dir: work_dir.to_path_buf(),
                args,
                is_oversea: inst.is_oversea,
                game_version: inst.version.clone(),
                data_dir: self.ctx.paths().data_dir.clone(),
                options: self.island_options.clone(),
                last_error: self.island_last_error.clone(),
            })?;
            (pid, None)
        } else {
            let child = Command::new(exe_path)
                .args(&args)
                .current_dir(work_dir)
                .spawn()
                .map_err(|e| AppError::internal(format!("启动游戏进程失败：{e}")))?;
            (child.id(), Some(child))
        };

        if opts.using_better_genshin_impact_automation {
            if is_better_gi_protocol_registered() {
                let _ = std::thread::Builder::new()
                    .name("bettergi-auto-launch".to_owned())
                    .spawn(move || {
                        if wait_for_game_window_sync(child_pid, std::time::Duration::from_secs(60))
                        {
                            if let Err(err) = open_better_gi_uri() {
                                log::warn!("自动启动 BetterGI 失败：{err}");
                            } else {
                                log::info!("检测到原神窗口已就绪，已通过 bettergi://start 启动 BetterGI");
                            }
                        }
                    });
            } else {
                log::warn!("已启用 BetterGI 自动启动，但系统未注册 bettergi:// URL 协议");
            }
        }

        // 若本次使用免登录票据且存在启动前注册表快照，在游戏退出后自动还原。
        if used_auth_ticket {
            if let Some(snapshot) = registry_snapshot {
                let _ = std::thread::Builder::new()
                    .name("game-registry-restore".to_owned())
                    .spawn(move || {
                        if let Some(mut child) = child_handle {
                            let _ = child.wait();
                        } else {
                            wait_for_process_exit_by_pid(child_pid);
                        }
                        snapshot.restore();
                    });
            }
        }

        Ok(())
    }

    /// 通过 `bettergi://start` 监听链接启动 BetterGI。
    pub async fn launch_better_gi(&self) -> AppResult<()> {
        if !is_better_gi_protocol_registered() {
            return Err(AppError::not_found(
                "未检测到 BetterGI URL 协议（bettergi://），请先安装并在 BetterGI 中启用链接监听",
            ));
        }
        open_better_gi_uri()
    }

    /// 获取游戏进程状态。
    pub async fn get_status(&self) -> AppResult<GameStatus> {
        self.game_status()
    }

    fn game_status(&self) -> AppResult<GameStatus> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;

            const CREATE_NO_WINDOW: u32 = 0x0800_0000;

            for exe in [CHINA.exe, OVERSEA.exe] {
                let output = Command::new("tasklist")
                    .creation_flags(CREATE_NO_WINDOW)
                    .args(["/FI", &format!("IMAGENAME eq {exe}"), "/FO", "CSV", "/NH"])
                    .output()?;
                if !output.status.success() {
                    return Err(AppError::internal("无法检查游戏进程状态"));
                }
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    let mut fields = line.split(',');
                    if fields
                        .next()
                        .is_some_and(|name| name.trim_matches('"').eq_ignore_ascii_case(exe))
                    {
                        let pid = fields
                            .next()
                            .and_then(|pid| pid.trim_matches('"').parse().ok());
                        let window_ready = pid.is_some_and(has_visible_game_window);
                        return Ok(GameStatus {
                            running: true,
                            pid,
                            window_ready,
                        });
                    }
                }
            }
        }
        Ok(GameStatus {
            running: false,
            pid: None,
            window_ready: false,
        })
    }

    pub(super) fn ensure_game_stopped(&self) -> AppResult<()> {
        if self.game_status()?.running {
            return Err(AppError::internal("请先退出游戏，再进行安装、更新或区服转换"));
        }
        Ok(())
    }

    /// 多区服 / 渠道转换（官服 ↔ B服 ↔ 国际服）。
    pub async fn convert_channel(
        &self,
        target: GameChannel,
        progress: impl Fn(ConversionProgress),
    ) -> AppResult<ChannelConvertResult> {
        let _operation = self.lock_operation()?;
        let path = self
            .installation_path()?
            .ok_or_else(|| AppError::not_found("未找到游戏安装路径，请先配置游戏路径"))?;
        self.convert_channel_locked(&path, target, &progress).await
    }

    async fn convert_channel_locked(
        &self,
        path: &Path,
        target: GameChannel,
        progress: &impl Fn(ConversionProgress),
    ) -> AppResult<ChannelConvertResult> {
        self.ensure_game_stopped()?;
        let game_dir = path
            .parent()
            .ok_or_else(|| AppError::internal("无法定位游戏根目录"))?;
        let files = ConversionFiles::open(game_dir)?;
        let inst = inspect_installation(path)?;
        let previous = inst.channel;
        let changed = conversion::convert(
            &super::game_download::GameClient::new(&self.ctx.config().get().network)?,
            &self.ctx.paths().cache_dir,
            &files,
            &inst,
            target,
            progress,
            || self.ensure_game_stopped(),
        )
        .await?;
        let updated = inspect_installation(&game_dir.join(target.profile().region.exe))?;
        self.save_game_path_to_config(&updated.path, updated.channel)?;
        Ok(ChannelConvertResult {
            previous_channel: previous,
            current_channel: updated.channel,
            installation: updated,
            message: if changed {
                "渠道/区服转换完成"
            } else {
                "当前安装已符合目标渠道"
            }
            .to_owned(),
        })
    }

    pub(super) fn save_game_path_to_config(&self, path: &str, channel: GameChannel) -> AppResult<()> {
        let ch_str = match channel {
            GameChannel::Official => "official",
            GameChannel::Bilibili => "bilibili",
            GameChannel::Oversea => "oversea",
        };
        self.ctx.config().update(|cfg| {
            cfg.game.game_path = Some(path.to_owned());
            cfg.game.game_channel = ch_str.to_owned();
        })?;
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn has_visible_game_window(target_pid: u32) -> bool {
    use std::ffi::c_void;

    #[repr(C)]
    struct EnumState {
        target_pid: u32,
        found: bool,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        fn GetWindowTextLengthW(hwnd: *mut c_void) -> i32;
    }

    unsafe extern "system" fn enum_cb(hwnd: *mut c_void, l_param: isize) -> i32 {
        let state = unsafe { &mut *(l_param as *mut EnumState) };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == state.target_pid
            && unsafe { IsWindowVisible(hwnd) } != 0
            && unsafe { GetWindowTextLengthW(hwnd) } > 0
        {
            state.found = true;
            return 0;
        }
        1
    }

    let mut state = EnumState {
        target_pid,
        found: false,
    };
    unsafe {
        EnumWindows(enum_cb, (&mut state as *mut EnumState) as isize);
    }
    state.found
}

#[cfg(not(target_os = "windows"))]
fn has_visible_game_window(_target_pid: u32) -> bool {
    false
}

fn wait_for_game_window_sync(pid: u32, timeout: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        if has_visible_game_window(pid) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    false
}

#[cfg(target_os = "windows")]
fn is_better_gi_protocol_registered() -> bool {
    let hkcr = winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT);
    hkcr.open_subkey(r"bettergi\shell\open\command").is_ok()
        || hkcr.open_subkey("bettergi").is_ok()
}

#[cfg(not(target_os = "windows"))]
fn is_better_gi_protocol_registered() -> bool {
    false
}

#[cfg(target_os = "windows")]
fn open_better_gi_uri() -> AppResult<()> {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};

    const SW_SHOWNORMAL: i32 = 1;
    const BETTER_GI_URI: &str = "bettergi://start";

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let verb = to_wide("open");
    let uri = to_wide(BETTER_GI_URI);
    let ret = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            uri.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if ret > 32 {
        Ok(())
    } else {
        Err(AppError::internal(format!(
            "通过 {BETTER_GI_URI} 启动 BetterGI 失败（ShellExecuteW 返回 {ret}）"
        )))
    }
}

#[cfg(not(target_os = "windows"))]
fn open_better_gi_uri() -> AppResult<()> {
    Err(AppError::internal("当前平台不支持 bettergi:// 协议启动"))
}

fn channel_for_uid(uid: &str) -> Option<GameChannel> {
    match Region::from_uid(uid).ok()? {
        Region::CnGf01 => Some(GameChannel::Official),
        Region::CnQd01 => Some(GameChannel::Bilibili),
        Region::OsUsa | Region::OsEuro | Region::OsAsia | Region::OsCht => {
            Some(GameChannel::Oversea)
        }
    }
}

pub(super) fn inspect_installation(exe_path: &Path) -> AppResult<GameInstallation> {
    let dir = exe_path
        .parent()
        .ok_or_else(|| AppError::invalid_argument("游戏路径无效"))?;
    let exe_name = exe_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let config = fs::read_to_string(dir.join("config.ini")).unwrap_or_default();
    let values = conversion::read_channel_ini(&config);
    let channel = if exe_name.eq_ignore_ascii_case(OVERSEA.exe) {
        GameChannel::Oversea
    } else if values.get("channel").is_some_and(|value| value == "14")
        || values
            .get("cps")
            .is_some_and(|value| value.eq_ignore_ascii_case("bilibili"))
    {
        GameChannel::Bilibili
    } else {
        GameChannel::Official
    };
    let version = values
        .get("game_version")
        .filter(|value| !value.is_empty())
        .cloned();
    Ok(GameInstallation {
        path: exe_path.to_string_lossy().to_string(),
        version,
        channel,
        is_oversea: channel == GameChannel::Oversea,
    })
}
