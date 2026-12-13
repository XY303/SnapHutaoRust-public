//! Snap Hutao（胡桃工具箱）Rust 版。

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
        .run(tauri::generate_context!())
        .expect("无法启动胡桃工具箱");
}
