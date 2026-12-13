//! 游戏目录自动定位（分盘特征扫描，最大深度 3 层）与 Windows Explorer 文件选择对话框。

use std::fs;
use std::path::{Path, PathBuf};

#[cfg(not(target_os = "windows"))]
use crate::backend::core::AppError;
use crate::backend::core::AppResult;

const GAME_EXECUTABLES: &[&str] = &["YuanShen.exe", "GenshinImpact.exe"];
const MAX_SCAN_DEPTH: usize = 3;

/// 启动器与游戏目录的特征关键字（小写匹配）。
const FEATURE_KEYWORDS: &[&str] = &[
    "mihoyo launcher",
    "hoyoplay",
    "genshin impact",
    "yuanshen",
    "米哈游启动器",
    "原神",
    "games",
];

/// 扫描时跳过的系统或无关目录名（小写）。
const SKIP_DIRS: &[&str] = &[
    "$recycle.bin",
    "system volume information",
    "windows",
    "programdata",
    "recovery",
    "perflogs",
    "msocache",
    "users",
    "node_modules",
    ".git",
];

/// 自动定位游戏可执行文件路径。
///
/// 优先级：
/// 1. Everything IPC 实时查询（未运行或失败时静默回退，不提示用户）
/// 2. 每个可用盘符下的 `Program Files` 与 `Program Files (x86)`（特征目录优先，最大深度 3 层）
/// 3. 每个可用盘符根目录下的特征目录（最大深度 3 层）
pub fn detect_game_exe_path() -> Option<String> {
    if let Some(path) = super::everything::query_game_exe_path() {
        log::debug!("通过 Everything 定位到游戏路径：{}", path.display());
        return Some(path.to_string_lossy().into_owned());
    }
    let drives = list_candidate_drives();
    detect_game_exe_in_drives(&drives).map(|p| p.to_string_lossy().into_owned())
}

pub(crate) fn detect_game_exe_in_drives(drives: &[PathBuf]) -> Option<PathBuf> {
    // 第一阶段：优先扫描所有盘符下的 Program Files / Program Files (x86)
    for drive in drives {
        for pf in ["Program Files", "Program Files (x86)"] {
            let pf_dir = drive.join(pf);
            if pf_dir.is_dir() {
                if let Some(found) = scan_root_for_game(&pf_dir, MAX_SCAN_DEPTH) {
                    return Some(found);
                }
            }
        }
    }

    // 第二阶段：扫描各盘符根目录下的特征目录
    for drive in drives {
        if drive.is_dir() {
            if let Some(found) = scan_root_for_game(drive, MAX_SCAN_DEPTH) {
                return Some(found);
            }
        }
    }

    None
}

fn scan_root_for_game(root: &Path, max_depth: usize) -> Option<PathBuf> {
    if let Some(exe) = find_exe_in_dir(root) {
        return Some(exe);
    }
    if max_depth == 0 {
        return None;
    }

    let entries = fs::read_dir(root).ok()?;
    let mut feature_dirs: Vec<PathBuf> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if SKIP_DIRS.contains(&lower.as_str())
            || lower == "program files"
            || lower == "program files (x86)"
        {
            continue;
        }
        if matches_feature_name(name) {
            feature_dirs.push(path);
        }
    }

    // 启动器特征目录排在通用 `games` 之前
    feature_dirs.sort_by_key(|p| {
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.contains("mihoyo launcher") || name.contains("hoyoplay") || name.contains("米哈游") {
            0
        } else if name.contains("genshin") || name.contains("yuanshen") || name.contains("原神") {
            1
        } else {
            2
        }
    });

    for dir in feature_dirs {
        if let Some(found) = scan_feature_subtree(&dir, max_depth - 1) {
            return Some(found);
        }
    }

    None
}

fn scan_feature_subtree(dir: &Path, remaining_depth: usize) -> Option<PathBuf> {
    if let Some(exe) = find_exe_in_dir(dir) {
        return Some(exe);
    }
    if remaining_depth == 0 {
        return None;
    }

    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    // 优先进入特征命名的子目录（如 games / Genshin Impact Game）
    subdirs.sort_by_key(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if matches_feature_name(name) { 0 } else { 1 }
    });

    for sub in subdirs {
        if let Some(found) = scan_feature_subtree(&sub, remaining_depth - 1) {
            return Some(found);
        }
    }

    None
}

fn find_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    for exe in GAME_EXECUTABLES {
        let candidate = dir.join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn matches_feature_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    FEATURE_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

#[cfg(target_os = "windows")]
fn list_candidate_drives() -> Vec<PathBuf> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
    }

    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for i in 0..26u8 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let letter = (b'A' + i) as char;
        let root = format!("{letter}:\\");
        let wide: Vec<u16> = OsStr::new(&root)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if kind == DRIVE_FIXED || kind == DRIVE_REMOVABLE {
            drives.push(PathBuf::from(root));
        }
    }
    drives
}

#[cfg(not(target_os = "windows"))]
fn list_candidate_drives() -> Vec<PathBuf> {
    Vec::new()
}

/// 调用 Windows Explorer 原生文件选择对话框（`GetOpenFileNameW`）选择游戏可执行文件。
#[cfg(target_os = "windows")]
pub fn pick_game_exe_with_explorer() -> AppResult<Option<String>> {
    use std::ffi::{OsStr, OsString, c_void};
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr::{null, null_mut};

    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *const c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    let filter: Vec<u16> = OsStr::new(
        "原神主程序 (YuanShen.exe;GenshinImpact.exe)\0YuanShen.exe;GenshinImpact.exe\0可执行文件 (*.exe)\0*.exe\0\0",
    )
    .encode_wide()
    .collect();
    let title: Vec<u16> = OsStr::new("选择原神可执行文件")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut file_buf = vec![0u16; 32768];

    let mut ofn: OpenFileNameW = unsafe { zeroed() };
    ofn.l_struct_size = size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = null_mut();
    ofn.lpstr_filter = filter.as_ptr();
    ofn.n_filter_index = 1;
    ofn.lpstr_file = file_buf.as_mut_ptr();
    ofn.n_max_file = file_buf.len() as u32;
    ofn.lpstr_initial_dir = null();
    ofn.lpstr_title = title.as_ptr();
    ofn.flags = OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return Ok(None);
    }

    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = OsString::from_wide(&file_buf[..len])
        .to_string_lossy()
        .into_owned();
    Ok(Some(path))
}

#[cfg(not(target_os = "windows"))]
pub fn pick_game_exe_with_explorer() -> AppResult<Option<String>> {
    Err(AppError::internal("当前平台不支持 Windows Explorer 文件选择框"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn prioritizes_program_files_and_respects_depth_3() {
        let drive_c = tempdir().unwrap();
        let drive_d = tempdir().unwrap();

        // D:\miHoYo Launcher\games\Genshin Impact Game\YuanShen.exe (深度 3)
        let d_game = drive_d
            .path()
            .join("miHoYo Launcher")
            .join("games")
            .join("Genshin Impact Game");
        fs::create_dir_all(&d_game).unwrap();
        let d_exe = d_game.join("YuanShen.exe");
        fs::write(&d_exe, b"stub").unwrap();

        // C:\Program Files\HoYoPlay\games\Genshin Impact game\GenshinImpact.exe (Program Files 优先，深度 3)
        let c_pf_game = drive_c
            .path()
            .join("Program Files")
            .join("HoYoPlay")
            .join("games")
            .join("Genshin Impact game");
        fs::create_dir_all(&c_pf_game).unwrap();
        let c_pf_exe = c_pf_game.join("GenshinImpact.exe");
        fs::write(&c_pf_exe, b"stub").unwrap();

        let found = detect_game_exe_in_drives(&[
            drive_c.path().to_path_buf(),
            drive_d.path().to_path_buf(),
        ]);
        assert_eq!(found.as_deref(), Some(c_pf_exe.as_path()));
    }

    #[test]
    fn ignores_paths_deeper_than_3_levels() {
        let drive = tempdir().unwrap();
        // 深度 4：miHoYo Launcher/a/b/c/YuanShen.exe -> 不应命中
        let too_deep = drive
            .path()
            .join("miHoYo Launcher")
            .join("a")
            .join("b")
            .join("c");
        fs::create_dir_all(&too_deep).unwrap();
        fs::write(too_deep.join("YuanShen.exe"), b"stub").unwrap();

        let found = detect_game_exe_in_drives(&[drive.path().to_path_buf()]);
        assert_eq!(found, None);
    }
}
