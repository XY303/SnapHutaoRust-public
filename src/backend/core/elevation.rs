//! Windows 启动提权辅助：检测当前进程是否已具备管理员权限，以及通过 UAC (`runas`) 重新拉起。

/// 检测当前进程是否以管理员权限运行。
#[cfg(target_os = "windows")]
pub fn is_elevated() -> bool {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::null_mut;

    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION_CLASS: u32 = 20;

    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(
            process_handle: *mut c_void,
            desired_access: u32,
            token_handle: *mut *mut c_void,
        ) -> i32;
        fn GetTokenInformation(
            token_handle: *mut c_void,
            token_information_class: u32,
            token_information: *mut c_void,
            token_information_length: u32,
            return_length: *mut u32,
        ) -> i32;
    }

    unsafe {
        let mut token: *mut c_void = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TokenElevation = zeroed();
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            (&mut elevation as *mut TokenElevation).cast::<c_void>(),
            size_of::<TokenElevation>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.token_is_elevated != 0
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_elevated() -> bool {
    false
}

/// 通过 Windows `ShellExecuteW("runas")` 以管理员权限重新启动当前可执行文件。
///
/// 返回 `true` 表示已成功拉起提权进程，调用方可安全退出当前普通权限进程。
#[cfg(target_os = "windows")]
pub fn relaunch_elevated() -> bool {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;

    const SW_SHOWNORMAL: i32 = 1;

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

    fn to_wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    // 防止因异常环境导致反复拉起。
    if std::env::args().any(|arg| arg == "--elevated-retry") {
        return false;
    }

    let Ok(exe) = std::env::current_exe() else {
        log::warn!("启动提权失败：无法获取当前可执行文件路径");
        return false;
    };

    let mut params: Vec<String> = std::env::args()
        .skip(1)
        .map(|a| {
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a
            }
        })
        .collect();
    params.push("--elevated-retry".to_owned());
    let params_str = params.join(" ");

    let verb = to_wide(OsStr::new("runas"));
    let file = to_wide(exe.as_os_str());
    let parameters = to_wide(OsStr::new(&params_str));
    let work_dir = exe.parent().map(|p| to_wide(p.as_os_str()));

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            work_dir.as_ref().map_or(null(), |v| v.as_ptr()),
            SW_SHOWNORMAL,
        )
    };

    if result > 32 {
        true
    } else {
        log::warn!("启动提权未执行（ShellExecuteW 返回 {result}，可能已取消 UAC）");
        false
    }
}

#[cfg(not(target_os = "windows"))]
pub fn relaunch_elevated() -> bool {
    false
}

/// 在 Tauri 初始化任何窗口/UI 之前检查配置中的 `elevateOnStartup`：
/// - 若已具备管理员权限，直接返回 `false` 继续启动 UI；
/// - 若未提权且配置开启了启动提权，则触发 UAC：
///   - 用户同意提权（新进程已拉起）返回 `true`，调用方应立即退出当前进程且不显示 UI；
///   - 用户拒绝 UAC 或拉起失败返回 `false`，按普通用户继续启动 UI。
pub fn maybe_relaunch_before_ui() -> bool {
    #[cfg(target_os = "windows")]
    {
        let Some(appdata) = std::env::var_os("APPDATA") else {
            return false;
        };
        let config_path = std::path::PathBuf::from(appdata)
            .join("com.snaphutao.rust")
            .join("config.json");
        let Ok(config) = crate::backend::core::store::load_json_or_default::<
            crate::backend::core::config::AppConfig,
        >(&config_path) else {
            return false;
        };
        if config.elevate_on_startup && !is_elevated() {
            return relaunch_elevated();
        }
    }
    false
}
