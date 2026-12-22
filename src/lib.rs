//! Snap Hutao（胡桃工具箱）Rust 版。

// Release 必须嵌入前端，不允许依赖本机的 Vite 服务。
#[cfg(all(not(debug_assertions), not(feature = "custom-protocol")))]
compile_error!("Release builds require the custom-protocol feature. Remove --no-default-features or add --features custom-protocol.");

pub mod backend;
#[cfg(debug_assertions)]
mod debug_cli;

/// 应用入口，由 `main.rs` 调用。
pub fn run() {
    if backend::core::elevation::maybe_relaunch_before_ui() {
        std::process::exit(0);
    }

    let log_level = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };

    let log_plugin = {
        let builder = tauri_plugin_log::Builder::new().level(log_level);
        #[cfg(debug_assertions)]
        let builder = builder.clear_targets().targets([
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                file_name: None,
            }),
            debug_cli::log_target(),
        ]);
        builder.build()
    };

    let context = tauri::generate_context!();
    // 在 WebView2 创建前设置环境选项，打包版本不会开启调试端口。
    #[cfg(all(windows, debug_assertions, not(feature = "custom-protocol")))]
    let context = {
        let mut context = context;
        let elevated = backend::core::elevation::is_elevated();
        if tauri::is_dev() && allow_cdp(elevated, std::env::args_os().skip(1)) {
            for window in &mut context.config_mut().app.windows {
                if window.label == "main" {
                    window.data_directory = Some(if elevated {
                        "webview-cdp-elevated".into()
                    } else {
                        "webview-cdp".into()
                    });
                    let args = window.additional_browser_args.get_or_insert_with(|| {
                        // Wry 的自定义参数会替换默认参数，保留原有 WebView2 行为。
                        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required".into()
                    });
                    args.push_str(
                        " --remote-debugging-address=127.0.0.1 --remote-debugging-port=9222",
                    );
                }
            }
        }
        context
    };

    tauri::Builder::default()
        // Release 输出到日志目录；Debug 分流到日志目录与分屏控制台日志区。
        .plugin(log_plugin)
        .setup(|app| {
            backend::setup(app)?;
            #[cfg(debug_assertions)]
            debug_cli::spawn(app.handle().clone());
            Ok(())
        })
        .invoke_handler(backend::invoke_handler())
        .run(context)
        .expect("无法启动胡桃工具箱");
}

#[cfg(all(windows, debug_assertions, not(feature = "custom-protocol")))]
fn allow_cdp(elevated: bool, mut args: impl Iterator<Item = std::ffi::OsString>) -> bool {
    !elevated || args.any(|arg| arg == "--allow-elevated-cdp")
}

#[cfg(all(test, windows, debug_assertions, not(feature = "custom-protocol")))]
#[test]
fn elevated_cdp_requires_explicit_flag() {
    use std::ffi::OsString;

    let check = |elevated, args: &[&str]| allow_cdp(elevated, args.iter().map(OsString::from));
    assert!(check(false, &[]));
    assert!(!check(true, &[]));
    assert!(check(true, &["--allow-elevated-cdp"]));
    assert!(check(true, &["--allow-elevated-cdp", "--elevated-retry"]));
    assert!(!check(true, &["--elevated-retry", "--allow-elevated-cdp=false"]));
}
