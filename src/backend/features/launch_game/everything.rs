//! 通过 Everything Win32 IPC（`WM_COPYDATA`）毫秒级查询游戏可执行文件路径。
//!
//! 不依赖外部 DLL 或 `es.exe`；若 Everything 未运行或受权限限制（UIPI），静默返回 `None` 供上层回退。

use std::path::PathBuf;

/// 通过 Everything 查询 `YuanShen.exe` / `GenshinImpact.exe` 并返回最匹配的有效路径。
#[cfg(target_os = "windows")]
pub(super) fn query_game_exe_path() -> Option<PathBuf> {
    let candidates = query_everything("YuanShen.exe | GenshinImpact.exe", 32)?;
    select_best_candidate(candidates)
}

#[cfg(not(target_os = "windows"))]
pub(super) fn query_game_exe_path() -> Option<PathBuf> {
    None
}

pub(crate) fn select_best_candidate(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    let mut valid: Vec<PathBuf> = candidates
        .into_iter()
        .filter(|path| {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                return false;
            };
            (name.eq_ignore_ascii_case("YuanShen.exe")
                || name.eq_ignore_ascii_case("GenshinImpact.exe"))
                && path.is_file()
        })
        .collect();

    if valid.is_empty() {
        return None;
    }

    // 优先选择同目录存在 `config.ini` 的真实游戏安装目录，其次优先 Program Files 路径
    valid.sort_by_key(|path| {
        let has_config = path
            .parent()
            .is_some_and(|dir| dir.join("config.ini").is_file());
        let in_program_files = path
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("program files");
        (if has_config { 0 } else { 1 }, if in_program_files { 0 } else { 1 })
    });

    valid.into_iter().next()
}

#[cfg(target_os = "windows")]
fn query_everything(search: &str, max_results: u32) -> Option<Vec<PathBuf>> {
    use std::ffi::{OsStr, OsString, c_void};
    use std::mem::size_of;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU64, Ordering};

    const WM_COPYDATA: u32 = 0x004A;
    const EVERYTHING_IPC_COPYDATAQUERYW: usize = 2;
    const EVERYTHING_IPC_FOLDER: u32 = 0x0000_0001;
    const EVERYTHING_IPC_DRIVE: u32 = 0x0000_0002;
    const REPLY_ID: u32 = 0x5348_4741; // "SHGA"
    const GWLP_USERDATA: i32 = -21;
    const HWND_MESSAGE: *mut c_void = -3isize as *mut c_void;

    #[repr(C)]
    struct CopyDataStruct {
        dw_data: usize,
        cb_data: u32,
        lp_data: *const c_void,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct EverythingIpcQueryHeader {
        reply_hwnd: u32,
        reply_copydata_message: u32,
        search_flags: u32,
        offset: u32,
        max_results: u32,
    }

    #[repr(C)]
    struct EverythingIpcListHeader {
        totfolders: u32,
        totfiles: u32,
        totitems: u32,
        numfolders: u32,
        numfiles: u32,
        numitems: u32,
        offset: u32,
    }

    #[repr(C)]
    struct EverythingIpcItem {
        flags: u32,
        filename_offset: u32,
        path_offset: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> *mut c_void;
        fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
        fn UnregisterClassW(lp_class_name: *const u16, h_instance: *mut c_void) -> i32;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: *mut c_void,
            h_menu: *mut c_void,
            h_instance: *mut c_void,
            lp_param: *mut c_void,
        ) -> *mut c_void;
        fn DestroyWindow(h_wnd: *mut c_void) -> i32;
        fn DefWindowProcW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn SendMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn SetWindowLongPtrW(h_wnd: *mut c_void, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(h_wnd: *mut c_void, n_index: i32) -> isize;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    unsafe fn read_wide_z(base: *const u8, total_bytes: usize, offset: usize) -> Option<String> {
        if offset >= total_bytes || (total_bytes - offset) < 2 {
            return None;
        }
        let ptr = unsafe { base.add(offset) } as *const u16;
        let max_units = (total_bytes - offset) / 2;
        let mut len = 0usize;
        while len < max_units {
            if unsafe { *ptr.add(len) } == 0 {
                break;
            }
            len += 1;
        }
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        Some(OsString::from_wide(slice).to_string_lossy().into_owned())
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        if msg == WM_COPYDATA {
            let results_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Vec<PathBuf>;
            if !results_ptr.is_null() && l_param != 0 {
                let cds = unsafe { &*(l_param as *const CopyDataStruct) };
                if cds.dw_data == REPLY_ID as usize
                    && !cds.lp_data.is_null()
                    && (cds.cb_data as usize) >= size_of::<EverythingIpcListHeader>()
                {
                    let base = cds.lp_data as *const u8;
                    let total_bytes = cds.cb_data as usize;
                    let header = unsafe { &*(base as *const EverythingIpcListHeader) };
                    let items_offset = size_of::<EverythingIpcListHeader>();
                    let max_possible =
                        (total_bytes.saturating_sub(items_offset)) / size_of::<EverythingIpcItem>();
                    let count = (header.numitems as usize).min(max_possible);
                    let items_ptr =
                        unsafe { base.add(items_offset) } as *const EverythingIpcItem;
                    let out = unsafe { &mut *results_ptr };

                    for idx in 0..count {
                        let item = unsafe { &*items_ptr.add(idx) };
                        if (item.flags & (EVERYTHING_IPC_FOLDER | EVERYTHING_IPC_DRIVE)) != 0 {
                            continue;
                        }
                        if let (Some(dir), Some(name)) = (
                            unsafe { read_wide_z(base, total_bytes, item.path_offset as usize) },
                            unsafe { read_wide_z(base, total_bytes, item.filename_offset as usize) },
                        ) {
                            out.push(PathBuf::from(dir).join(name));
                        }
                    }
                }
            }
            return 1;
        }
        unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
    }

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    let everything_class = to_wide("EVERYTHING_IPC_TASKBAR_NOTIFICATION");
    let everything_hwnd = unsafe { FindWindowW(everything_class.as_ptr(), null()) };
    if everything_hwnd.is_null() {
        return None;
    }

    let h_instance = unsafe { GetModuleHandleW(null()) };
    let class_name_str = format!(
        "SnapHutaoEverythingReply_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let class_name = to_wide(&class_name_str);

    let wc = WndClassW {
        style: 0,
        lpfn_wnd_proc: wnd_proc,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: null_mut(),
        h_cursor: null_mut(),
        hbr_background: null_mut(),
        lpsz_menu_name: null(),
        lpsz_class_name: class_name.as_ptr(),
    };

    if unsafe { RegisterClassW(&wc) } == 0 {
        return None;
    }

    let reply_hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            h_instance,
            null_mut(),
        )
    };
    if reply_hwnd.is_null() {
        unsafe { UnregisterClassW(class_name.as_ptr(), h_instance) };
        return None;
    }

    let mut results: Vec<PathBuf> = Vec::new();
    unsafe {
        SetWindowLongPtrW(
            reply_hwnd,
            GWLP_USERDATA,
            (&mut results as *mut Vec<PathBuf>) as isize,
        );
    }

    let search_wide = to_wide(search);
    let header = EverythingIpcQueryHeader {
        reply_hwnd: reply_hwnd as usize as u32,
        reply_copydata_message: REPLY_ID,
        search_flags: 0,
        offset: 0,
        max_results,
    };

    let header_bytes = size_of::<EverythingIpcQueryHeader>();
    let search_bytes = search_wide.len() * size_of::<u16>();
    let mut query_buf = vec![0u8; header_bytes + search_bytes];
    unsafe {
        std::ptr::copy_nonoverlapping(
            (&header as *const EverythingIpcQueryHeader) as *const u8,
            query_buf.as_mut_ptr(),
            header_bytes,
        );
        std::ptr::copy_nonoverlapping(
            search_wide.as_ptr() as *const u8,
            query_buf.as_mut_ptr().add(header_bytes),
            search_bytes,
        );
    }

    let cds = CopyDataStruct {
        dw_data: EVERYTHING_IPC_COPYDATAQUERYW,
        cb_data: query_buf.len() as u32,
        lp_data: query_buf.as_ptr().cast::<c_void>(),
    };

    let sent = unsafe {
        SendMessageW(
            everything_hwnd,
            WM_COPYDATA,
            reply_hwnd as usize,
            (&cds as *const CopyDataStruct) as isize,
        )
    };

    unsafe {
        SetWindowLongPtrW(reply_hwnd, GWLP_USERDATA, 0);
        DestroyWindow(reply_hwnd);
        UnregisterClassW(class_name.as_ptr(), h_instance);
    }

    if sent == 0 {
        return None;
    }

    Some(results)
}

#[cfg(test)]
mod tests {
    use super::select_best_candidate;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn prefers_candidate_with_config_ini() {
        let dir_backup = tempdir().unwrap();
        let dir_real = tempdir().unwrap();

        let backup_exe = dir_backup.path().join("YuanShen.exe");
        fs::write(&backup_exe, b"stub").unwrap();

        let real_exe = dir_real.path().join("YuanShen.exe");
        fs::write(&real_exe, b"stub").unwrap();
        fs::write(dir_real.path().join("config.ini"), b"[General]\n").unwrap();

        let best = select_best_candidate(vec![backup_exe, real_exe.clone()]);
        assert_eq!(best.as_deref(), Some(real_exe.as_path()));
    }
}
