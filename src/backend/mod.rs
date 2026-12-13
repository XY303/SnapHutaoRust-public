//! Rust 后端。
//!
//! - [`core`]：基础设施（错误、配置、路径、HTTP、事件、后台任务），不含业务。
//! - [`features`]：按功能划分的业务模块，每个模块包含 model / service / commands。
//!
//! 详细约定见 `docs/BACKEND.md`。

pub mod core;
pub mod features;

use std::sync::Arc;

use tauri::Manager;

use self::core::CoreContext;

pub use features::invoke_handler;

/// 在 Tauri `setup` 阶段调用：初始化共享上下文并注册所有 service。
pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let ctx = Arc::new(CoreContext::new(app.handle().clone())?);
    if ctx.config().get().elevate_on_startup && !core::elevation::is_elevated() {
        if core::elevation::relaunch_elevated() {
            std::process::exit(0);
        }
    }
    app.manage(ctx.clone());
    features::register(app.handle(), &ctx);
    if let Some(win) = app.get_webview_window("main") {
        #[cfg(all(target_os = "windows", not(debug_assertions)))]
        let _ = win.with_webview(|webview| unsafe {
            if let Ok(core) = webview.controller().CoreWebView2() {
                if let Ok(settings) = core.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                }
            }
        });
        let _ = win.show();
        let _ = win.set_focus();
    }
    Ok(())
}
