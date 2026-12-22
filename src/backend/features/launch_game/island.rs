//! 原神 Island（UnlockerIsland）独立线程注入与共享内存监控模块（方案 A）。
//!
//! 设计约束：
//! - 所有进程挂起创建、DLL 注入与 500ms 共享内存同步均在独立 OS 线程中执行。
//! - 线程内部通过 `Result` 与 `std::panic::catch_unwind` 完全隔离异常，任何错误或 panic
//!   均不会影响主线程，而是记录日志并通过事件/共享状态向主线程报错。

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde::Serialize;
use crate::backend::core::events::EventBus;

use crate::backend::core::events::{self, names};
use crate::backend::core::{AppError, AppResult, CoreContext};

use super::model::LaunchOptions;

/// 共享内存名称，与 C# `GameIslandInterop` 及 `UnlockerIsland.dll` 保持一致。
pub const ISLAND_ENVIRONMENT_NAME: &str = "4F3E8543-40F7-4808-82DC-21E48A6037A7";
/// 共享内存大小（字节）。
pub const ISLAND_SHARED_MEMORY_SIZE: usize = 1024;
/// `Snap.ContentDelivery` 子目录名。
pub const CONTENT_DELIVERY_DIR: &str = "Snap.ContentDelivery";

/// 推送给主线程 / 前端的 Island 错误事件载荷。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandErrorEvent {
    pub message: String,
    pub pid: Option<u32>,
}

/// 推送给主线程 / 前端的 Island 状态事件载荷。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandStatusEvent {
    pub connected: bool,
    pub state: &'static str,
    pub pid: Option<u32>,
    pub uid: Option<u32>,
}

/// 启动参数上下文，传递给独立 Island 线程。
pub struct IslandStartParams {
    pub app: EventBus,
    pub exe_path: PathBuf,
    pub work_dir: PathBuf,
    pub args: Vec<String>,
    pub is_oversea: bool,
    pub game_version: Option<String>,
    pub data_dir: PathBuf,
    pub options: Arc<RwLock<LaunchOptions>>,
    pub last_error: Arc<RwLock<Option<String>>>,
}

/// DLL 状态枚举（与 C# `IslandState` 一致）。
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandState {
    None = 0,
    Error = 1,
    Started = 2,
    Stopped = 3,
}

impl IslandState {
    pub fn from_raw(val: u32) -> Self {
        match val {
            1 => Self::Error,
            2 => Self::Started,
            3 => Self::Stopped,
            _ => Self::None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Error => "Error",
            Self::Started => "Started",
            Self::Stopped => "Stopped",
        }
    }
}

/// DLL 侧写回的状态视图（与 C# `IslandEnvironmentView` 一致）。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct IslandEnvironmentView {
    pub size: u32,
    pub state: u32,
    pub last_error: u32,
    pub uid: u32,
}

/// 共享内存结构体（与 C# `IslandEnvironment` 字段顺序及 4 字节 `BOOL` 对齐完全一致）。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct IslandEnvironment {
    pub view: IslandEnvironmentView,
    pub is_oversea: i32,
    pub provide_offsets: i32,

    pub enable_set_field_of_view: i32,
    pub field_of_view: f32,
    pub disable_player_perspective: i32,
    pub disable_fog: i32,
    pub enable_set_target_frame_rate: i32,
    pub target_frame_rate: i32,
    pub remove_open_team_progress: i32,
    pub hide_quest_banner: i32,
    pub disable_event_camera_move: i32,
    pub disable_show_damage_text: i32,
    pub using_touch_screen: i32,
    pub redirect_combine_entry: i32,
    pub resin_list_item_id_000106_allowed: i32,
    pub resin_list_item_id_000201_allowed: i32,
    pub resin_list_item_id_107009_allowed: i32,
    pub resin_list_item_id_107012_allowed: i32,
    pub resin_list_item_id_220007_allowed: i32,

    pub display_paimon: i32,
    pub debug_mode: i32,
    pub hide_player_info: i32,
    pub hide_grass: i32,
    pub gamepad_hot_switch_enabled: i32,
    pub enable_in_level_clock_page_speed_up: i32,
    pub combine_hotkey: i32,
    pub weak_map_check: i32,
    pub disable_player_dive_mosaic: i32,
    pub fast_skip_talk: i32,
    pub redirect_catherine: i32,
    pub legacy_paimon_menu: i32,
}

#[inline]
fn to_win_bool(value: bool) -> i32 {
    if value { 1 } else { 0 }
}

impl IslandEnvironment {
    /// 将 `LaunchOptions` 写入共享内存结构体（保留由 DLL 维护的 `view` 字段）。
    pub fn apply_options(&mut self, opts: &LaunchOptions, is_oversea: bool) {
        self.is_oversea = to_win_bool(is_oversea);
        self.provide_offsets = 0;

        self.enable_set_field_of_view = to_win_bool(opts.is_set_field_of_view_enabled);
        self.field_of_view = opts.target_fov;
        self.disable_player_perspective = to_win_bool(opts.disable_player_perspective);
        self.disable_player_dive_mosaic = to_win_bool(opts.disable_player_dive_mosaic);
        self.disable_fog = to_win_bool(opts.disable_fog);
        self.enable_set_target_frame_rate = to_win_bool(opts.unlock_fps);
        self.target_frame_rate = opts.target_fps as i32;
        self.remove_open_team_progress = to_win_bool(opts.remove_open_team_progress);
        self.hide_quest_banner = to_win_bool(opts.hide_quest_banner);
        self.disable_event_camera_move = to_win_bool(opts.disable_event_camera_move);
        self.disable_show_damage_text = to_win_bool(opts.disable_show_damage_text);
        self.using_touch_screen = to_win_bool(opts.using_touch_screen);
        self.redirect_combine_entry = to_win_bool(opts.redirect_combine_entry);
        self.resin_list_item_id_000106_allowed = to_win_bool(opts.resin_list_item_id_000106_allowed);
        self.resin_list_item_id_000201_allowed = to_win_bool(opts.resin_list_item_id_000201_allowed);
        self.resin_list_item_id_107009_allowed = to_win_bool(opts.resin_list_item_id_107009_allowed);
        self.resin_list_item_id_107012_allowed = to_win_bool(opts.resin_list_item_id_107012_allowed);
        self.resin_list_item_id_220007_allowed = to_win_bool(opts.resin_list_item_id_220007_allowed);
        self.display_paimon = to_win_bool(opts.display_paimon);
        self.debug_mode = 0; // 已在代码层面屏蔽：调试模式
        self.hide_player_info = to_win_bool(opts.hide_player_info);
        self.hide_grass = 0; // 已在代码层面屏蔽：隐藏草坪
        self.gamepad_hot_switch_enabled = to_win_bool(opts.gamepad_hot_switch_enabled);
        self.enable_in_level_clock_page_speed_up = 0; // 已在代码层面屏蔽：加速时钟
        self.combine_hotkey = opts.combine_menu_hotkey;
        self.weak_map_check = 0; // 已在代码层面屏蔽：弱地图校验
        self.fast_skip_talk = 0; // 已在代码层面屏蔽：跳过对话
        self.redirect_catherine = to_win_bool(opts.redirect_catherine);
        self.legacy_paimon_menu = 0; // 已在代码层面屏蔽：旧版派蒙
    }
}

/// 构造目标版本对应的 `UnlockerIsland` DLL 路径。
pub fn resolve_island_dll_path(data_dir: &Path, version: &str) -> PathBuf {
    data_dir
        .join(CONTENT_DELIVERY_DIR)
        .join(format!("Snap.Hutao.Remastered.UnlockerIsland_{version}.dll"))
}

fn is_valid_pe_dll(bytes: &[u8]) -> bool {
    bytes.len() > 16 * 1024 && bytes.starts_with(b"MZ")
}

fn is_valid_local_dll(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.len() <= 16 * 1024 {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 2];
    std::io::Read::read_exact(&mut file, &mut header).is_ok() && &header == b"MZ"
}

/// 从 Hutao 团队的 `Snap.ContentDelivery` 仓库实时检查并更新对应版本的 `UnlockerIsland` DLL。
///
/// 使用 `ETag` (`If-None-Match`) 避免重复传输未变更文件；若所有远端镜像均不可达且本地已有
/// 合法 DLL，则回退使用本地缓存并记录警告日志。
pub async fn sync_island_dll(ctx: &CoreContext, version: &str) -> AppResult<PathBuf> {
    let version = version.trim();
    if version.is_empty() {
        return Err(AppError::invalid_argument("游戏版本号为空，无法同步 UnlockerIsland DLL"));
    }

    let file_name = format!("Snap.Hutao.Remastered.UnlockerIsland_{version}.dll");
    let target_dir = ctx.paths().data_dir.join(CONTENT_DELIVERY_DIR);
    std::fs::create_dir_all(&target_dir)?;

    let dll_path = target_dir.join(&file_name);
    let etag_path = target_dir.join(format!("{file_name}.etag"));
    let local_valid = is_valid_local_dll(&dll_path);
    let cached_etag = if local_valid {
        std::fs::read_to_string(&etag_path)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let mirrors = [
        format!("https://gitcode.com/JWJUN233233/Snap.ContentDelivery/raw/main/{file_name}"),
        format!("http://cnccgit.snaphutaorp.org:19011/shadmin/Snap.ContentDelivery/raw/branch/main/{file_name}"),
        format!("https://raw.githubusercontent.com/SnapHutaoRemasteringProject/Snap.ContentDelivery/main/{file_name}"),
    ];

    let client = ctx.http().client();
    let mut last_err = String::new();

    for url in &mirrors {
        let mut req = client.get(url);
        if let Some(etag) = cached_etag.as_deref() {
            req = req.header(reqwest::header::IF_NONE_MATCH, etag);
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(err) => {
                last_err = format!("{url}: {err}");
                continue;
            }
        };

        if resp.status() == reqwest::StatusCode::NOT_MODIFIED && local_valid {
            log::info!("[Island] UnlockerIsland DLL 已是最新（304 Not Modified）：{file_name}");
            return Ok(dll_path);
        }

        if !resp.status().is_success() {
            last_err = format!("{url}: HTTP {}", resp.status());
            continue;
        }

        let new_etag = resp
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);

        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(err) => {
                last_err = format!("{url}: 读取响应体失败：{err}");
                continue;
            }
        };

        if !is_valid_pe_dll(&bytes) {
            last_err = format!("{url}: 返回内容不是有效的 PE DLL 文件");
            continue;
        }

        let tmp_path = target_dir.join(format!("{file_name}.tmp"));
        std::fs::write(&tmp_path, &bytes)?;
        if dll_path.exists() {
            let _ = std::fs::remove_file(&dll_path);
        }
        std::fs::rename(&tmp_path, &dll_path)?;
        if let Some(etag) = new_etag {
            let _ = std::fs::write(&etag_path, etag);
        }

        log::info!(
            "[Island] 已从 Hutao 仓库实时更新 UnlockerIsland DLL（{} bytes）：{}",
            bytes.len(),
            dll_path.display()
        );
        return Ok(dll_path);
    }

    if local_valid {
        log::warn!(
            "[Island] 实时更新 DLL 失败（{last_err}），将回退使用本地已有 DLL：{}",
            dll_path.display()
        );
        return Ok(dll_path);
    }

    Err(AppError::internal(format!(
        "无法从 Hutao 仓库下载 {file_name}：{last_err}"
    )))
}

fn report_error_to_main(
    app: &EventBus,
    last_error: &RwLock<Option<String>>,
    message: &str,
    pid: Option<u32>,
) {
    log::error!("[Island] {message}");
    if let Ok(mut guard) = last_error.write() {
        *guard = Some(message.to_owned());
    }
    events::emit(
        app,
        names::ISLAND_ERROR,
        IslandErrorEvent {
            message: message.to_owned(),
            pid,
        },
    );
    events::emit(
        app,
        names::ISLAND_STATUS_CHANGED,
        IslandStatusEvent {
            connected: false,
            state: "Error",
            pid,
            uid: None,
        },
    );
}

/// 在独立线程中启动游戏并注入 `UnlockerIsland` DLL。
///
/// 主线程仅等待初始“挂起创建 + 注入 + 恢复主线程”结果，随后该独立线程继续在后台运行
/// 500ms 共享内存同步与健康监控；任何错误或 panic 均被隔离并向主线程报错。
#[cfg(target_os = "windows")]
pub fn launch_with_island_isolated(params: IslandStartParams) -> AppResult<u32> {
    if let Ok(mut guard) = params.last_error.write() {
        *guard = None;
    }

    let (startup_tx, startup_rx) = std::sync::mpsc::sync_channel::<Result<u32, String>>(1);

    let spawn_res = std::thread::Builder::new()
        .name("game-island-worker".to_owned())
        .spawn(move || {
            let app = params.app.clone();
            let last_error = params.last_error.clone();
            let mut startup_tx = Some(startup_tx);

            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                windows_impl::run_island_worker(params, &mut startup_tx)
            }));

            match outcome {
                Ok(Ok(())) => {}
                Ok(Err((err_msg, pid))) => {
                    if let Some(tx) = startup_tx.take() {
                        let _ = tx.send(Err(err_msg.clone()));
                    }
                    report_error_to_main(&app, &last_error, &err_msg, pid);
                }
                Err(panic_payload) => {
                    let panic_msg = if let Some(s) = panic_payload.downcast_ref::<&str>() {
                        (*s).to_owned()
                    } else if let Some(s) = panic_payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "未知内部 panic".to_owned()
                    };
                    let err_msg = format!("Island 独立线程发生异常：{panic_msg}");
                    if let Some(tx) = startup_tx.take() {
                        let _ = tx.send(Err(err_msg.clone()));
                    }
                    report_error_to_main(&app, &last_error, &err_msg, None);
                }
            }
        });

    if let Err(err) = spawn_res {
        let msg = format!("无法创建 Island 独立线程：{err}");
        return Err(AppError::internal(msg));
    }

    match startup_rx.recv() {
        Ok(Ok(pid)) => Ok(pid),
        Ok(Err(err_msg)) => Err(AppError::internal(err_msg)),
        Err(_) => Err(AppError::internal("Island 独立线程意外提前退出")),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn launch_with_island_isolated(_params: IslandStartParams) -> AppResult<u32> {
    Err(AppError::internal("Island 注入优化仅支持 Windows 平台"))
}

/// 阻塞等待指定 PID 的进程退出（用于免登录注册表快照在游戏退出后还原）。
#[cfg(target_os = "windows")]
pub fn wait_for_process_exit_by_pid(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn wait_for_process_exit_by_pid(_pid: u32) {}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::sync::mpsc::SyncSender;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE,
        MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
        VirtualAllocEx, VirtualFreeEx,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_SUSPENDED, CreateProcessW, CreateRemoteThread, GetExitCodeThread,
        PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
    };

    use crate::backend::core::elevation::is_elevated;
    use crate::backend::core::events::{self, names};

    use super::{
        ISLAND_ENVIRONMENT_NAME, ISLAND_SHARED_MEMORY_SIZE, IslandEnvironment, IslandStartParams,
        IslandState, IslandStatusEvent, resolve_island_dll_path,
    };

    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct MappedView(*mut c_void);

    impl Drop for MappedView {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.0 });
                }
            }
        }
    }

    struct RemoteAlloc {
        process: HANDLE,
        addr: *mut c_void,
    }

    impl Drop for RemoteAlloc {
        fn drop(&mut self) {
            if !self.addr.is_null() {
                unsafe {
                    VirtualFreeEx(self.process, self.addr, 0, MEM_RELEASE);
                }
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn quote_arg(arg: &str) -> String {
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            return arg.to_owned();
        }
        let mut out = String::from('"');
        let mut backslashes = 0usize;
        for ch in arg.chars() {
            match ch {
                '\\' => backslashes += 1,
                '"' => {
                    out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    out.extend(std::iter::repeat_n('\\', backslashes));
                    out.push(ch);
                    backslashes = 0;
                }
            }
        }
        out.extend(std::iter::repeat_n('\\', backslashes * 2));
        out.push('"');
        out
    }

    fn build_command_line(exe_path: &Path, args: &[String]) -> String {
        let mut cmd = quote_arg(&exe_path.to_string_lossy());
        for arg in args {
            cmd.push(' ');
            cmd.push_str(&quote_arg(arg));
        }
        cmd
    }

    fn inject_dll_load_library(process: HANDLE, dll_path: &Path) -> Result<(), String> {
        let dll_wide = to_wide_null(&dll_path.to_string_lossy());
        let byte_len = dll_wide.len() * size_of::<u16>();

        let remote_mem = unsafe {
            VirtualAllocEx(
                process,
                null(),
                byte_len,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if remote_mem.is_null() {
            return Err(format!(
                "VirtualAllocEx 分配远程内存失败（错误码：{}）",
                unsafe { GetLastError() }
            ));
        }
        let _alloc_guard = RemoteAlloc {
            process,
            addr: remote_mem,
        };

        let mut written: usize = 0;
        let write_ok = unsafe {
            WriteProcessMemory(
                process,
                remote_mem,
                dll_wide.as_ptr().cast(),
                byte_len,
                &mut written,
            )
        };
        if write_ok == 0 || written != byte_len {
            return Err(format!(
                "WriteProcessMemory 写入 DLL 路径失败（错误码：{}）",
                unsafe { GetLastError() }
            ));
        }

        let kernel32_name = to_wide_null("kernel32.dll");
        let h_kernel32 = unsafe { GetModuleHandleW(kernel32_name.as_ptr()) };
        if h_kernel32.is_null() {
            return Err("无法获取 kernel32.dll 模块句柄".to_owned());
        }

        let load_library_proc =
            unsafe { GetProcAddress(h_kernel32, b"LoadLibraryW\0".as_ptr()) };
        let Some(start_routine) = load_library_proc else {
            return Err("无法解析 kernel32!LoadLibraryW 地址".to_owned());
        };

        let thread_start: unsafe extern "system" fn(*mut c_void) -> u32 =
            unsafe { std::mem::transmute(start_routine) };

        let remote_thread = unsafe {
            CreateRemoteThread(
                process,
                null(),
                0,
                Some(thread_start),
                remote_mem,
                0,
                null_mut(),
            )
        };
        if remote_thread.is_null() {
            return Err(format!(
                "CreateRemoteThread 注入失败（错误码：{}）",
                unsafe { GetLastError() }
            ));
        }
        let _thread_guard = OwnedHandle(remote_thread);

        let wait_res = unsafe { WaitForSingleObject(remote_thread, 10_000) };
        if wait_res != 0 {
            return Err(format!("等待远程注入线程完成超时或失败（状态：{wait_res}）"));
        }

        let mut exit_code: u32 = 0;
        if unsafe { GetExitCodeThread(remote_thread, &mut exit_code) } == 0 || exit_code == 0 {
            return Err(format!(
                "目标进程 LoadLibraryW 返回失败，请确认 {} 与游戏版本匹配且未被安全软件拦截",
                dll_path.display()
            ));
        }

        Ok(())
    }

    pub fn run_island_worker(
        params: IslandStartParams,
        startup_tx: &mut Option<SyncSender<Result<u32, String>>>,
    ) -> Result<(), (String, Option<u32>)> {
        if !is_elevated() {
            return Err((
                "启用 Island 注入优化需要以管理员权限运行本程序".to_owned(),
                None,
            ));
        }

        let version = params
            .game_version
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| ("无法识别当前游戏版本号，无法匹配 UnlockerIsland DLL".to_owned(), None))?;

        let dll_path = resolve_island_dll_path(&params.data_dir, version);
        if !dll_path.is_file() {
            return Err((
                format!(
                    "未找到对应版本的 UnlockerIsland 模块：{}，请先确保 Snap.ContentDelivery 资源已就绪",
                    dll_path.display()
                ),
                None,
            ));
        }

        // 1. 创建并初始化共享内存
        let map_name = to_wide_null(ISLAND_ENVIRONMENT_NAME);
        let mapping = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                ISLAND_SHARED_MEMORY_SIZE as u32,
                map_name.as_ptr(),
            )
        };
        if mapping.is_null() {
            return Err((
                format!("创建共享内存失败（错误码：{}）", unsafe { GetLastError() }),
                None,
            ));
        }
        let _mapping_guard = OwnedHandle(mapping);

        let view_ptr = unsafe {
            MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, ISLAND_SHARED_MEMORY_SIZE)
        };
        if view_ptr.Value.is_null() {
            return Err((
                format!("映射共享内存视图失败（错误码：{}）", unsafe {
                    GetLastError()
                }),
                None,
            ));
        }
        let _view_guard = MappedView(view_ptr.Value);

        let env_ptr = view_ptr.Value.cast::<IslandEnvironment>();
        unsafe {
            std::ptr::write_bytes(env_ptr.cast::<u8>(), 0, ISLAND_SHARED_MEMORY_SIZE);
            if let Ok(opts) = params.options.read() {
                (*env_ptr).apply_options(&opts, params.is_oversea);
            }
        }

        // 2. 以挂起状态启动游戏进程
        let exe_wide = to_wide_null(&params.exe_path.to_string_lossy());
        let mut cmd_wide = to_wide_null(&build_command_line(&params.exe_path, &params.args));
        let work_dir_wide = to_wide_null(&params.work_dir.to_string_lossy());

        let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

        let created = unsafe {
            CreateProcessW(
                exe_wide.as_ptr(),
                cmd_wide.as_mut_ptr(),
                null(),
                null(),
                0,
                CREATE_SUSPENDED,
                null(),
                work_dir_wide.as_ptr(),
                &si,
                &mut pi,
            )
        };
        if created == 0 {
            return Err((
                format!("挂起启动游戏进程失败（错误码：{}）", unsafe {
                    GetLastError()
                }),
                None,
            ));
        }
        let _process_guard = OwnedHandle(pi.hProcess);
        let _thread_guard = OwnedHandle(pi.hThread);
        let pid = pi.dwProcessId;

        // 3. 注入 UnlockerIsland DLL
        if let Err(err_msg) = inject_dll_load_library(pi.hProcess, &dll_path) {
            unsafe {
                TerminateProcess(pi.hProcess, 1);
            }
            return Err((err_msg, Some(pid)));
        }

        // 4. 恢复游戏主线程
        let resume_res = unsafe { ResumeThread(pi.hThread) };
        if resume_res == u32::MAX {
            let err_code = unsafe { GetLastError() };
            unsafe {
                TerminateProcess(pi.hProcess, 1);
            }
            return Err((
                format!("恢复游戏主线程失败（错误码：{err_code}）"),
                Some(pid),
            ));
        }

        // 通知主线程启动与注入已成功，后续进入后台独立监控循环
        if let Some(tx) = startup_tx.take() {
            let _ = tx.send(Ok(pid));
        }
        events::emit(
            &params.app,
            names::ISLAND_STATUS_CHANGED,
            IslandStatusEvent {
                connected: true,
                state: "Started",
                pid: Some(pid),
                uid: None,
            },
        );
        log::info!("[Island] 已成功注入 {} 并恢复游戏主线程（PID: {pid}）", dll_path.display());

        // 5. 500ms 周期监控与参数热更新
        let mut bad_state_count: u32 = 0;
        let mut last_uid: u32 = 0;

        loop {
            std::thread::sleep(Duration::from_millis(500));

            let wait_proc = unsafe { WaitForSingleObject(pi.hProcess, 0) };
            if wait_proc != WAIT_TIMEOUT {
                break;
            }

            if let Ok(opts) = params.options.read() {
                unsafe {
                    (*env_ptr).apply_options(&opts, params.is_oversea);
                }
            }

            let view = unsafe { (*env_ptr).view };
            let state = IslandState::from_raw(view.state);

            if view.uid != 0 && view.uid != last_uid {
                last_uid = view.uid;
                events::emit(
                    &params.app,
                    names::ISLAND_STATUS_CHANGED,
                    IslandStatusEvent {
                        connected: true,
                        state: state.as_str(),
                        pid: Some(pid),
                        uid: Some(view.uid),
                    },
                );
            }

            if matches!(state, IslandState::None | IslandState::Stopped) {
                bad_state_count += 1;
                if bad_state_count >= 10 {
                    unsafe {
                        TerminateProcess(pi.hProcess, 1);
                    }
                    return Err((
                        format!(
                            "UnlockerIsland 长时间处于异常状态（连续 {} 次，最后状态：{}，LastError：{}），已终止游戏进程",
                            bad_state_count,
                            state.as_str(),
                            view.last_error
                        ),
                        Some(pid),
                    ));
                }
            } else {
                if state == IslandState::Started
                    && (view.size as usize) < size_of::<IslandEnvironment>()
                {
                    unsafe {
                        TerminateProcess(pi.hProcess, 1);
                    }
                    return Err((
                        format!(
                            "IslandEnvironment 结构体大小不匹配（DLL: {} bytes < Host: {} bytes），已终止游戏进程",
                            view.size,
                            size_of::<IslandEnvironment>()
                        ),
                        Some(pid),
                    ));
                }
                bad_state_count = 0;
            }
        }

        events::emit(
            &params.app,
            names::ISLAND_STATUS_CHANGED,
            IslandStatusEvent {
                connected: false,
                state: "Stopped",
                pid: Some(pid),
                uid: None,
            },
        );
        log::info!("[Island] 游戏进程已退出（PID: {pid}），监控线程正常结束");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn island_environment_layout_matches_csharp() {
        // 4 个 u32 (IslandEnvironmentView) + 31 个 4 字节字段 = 35 * 4 = 140 字节
        assert_eq!(size_of::<IslandEnvironmentView>(), 16);
        assert_eq!(size_of::<IslandEnvironment>(), 140);
        assert_eq!(offset_of!(IslandEnvironment, view), 0);
        assert_eq!(offset_of!(IslandEnvironment, is_oversea), 16);
        assert_eq!(offset_of!(IslandEnvironment, field_of_view), 28);
        assert_eq!(offset_of!(IslandEnvironment, target_frame_rate), 44);
        assert_eq!(offset_of!(IslandEnvironment, legacy_paimon_menu), 136);
    }

    #[test]
    fn apply_options_preserves_dll_view_fields() {
        let mut env = IslandEnvironment::default();
        env.view = IslandEnvironmentView {
            size: 132,
            state: 2,
            last_error: 0,
            uid: 100000001,
        };
        let opts = LaunchOptions {
            unlock_fps: true,
            target_fps: 144,
            is_set_field_of_view_enabled: true,
            target_fov: 60.0,
            ..Default::default()
        };
        env.apply_options(&opts, true);
        assert_eq!(env.view.uid, 100000001);
        assert_eq!(env.view.state, 2);
        assert_eq!(env.is_oversea, 1);
        assert_eq!(env.enable_set_target_frame_rate, 1);
        assert_eq!(env.target_frame_rate, 144);
        assert_eq!(env.enable_set_field_of_view, 1);
        assert!((env.field_of_view - 60.0).abs() < f32::EPSILON);
    }
}
