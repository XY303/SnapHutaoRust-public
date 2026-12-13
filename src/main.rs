// Release 构建隐藏控制台窗口；Debug 构建保留控制台以便查看日志。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    snap_hutao_lib::run();
}
