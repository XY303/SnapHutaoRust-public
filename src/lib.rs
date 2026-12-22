//! Snap Hutao 桌面应用。
pub mod backend;
#[cfg(all(debug_assertions, feature = "debug-cli"))]
mod debug_cli;
mod logging;
mod ui;

pub fn run() {
    if let Err(error) = start() {
        eprintln!("{error:#}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("胡桃工具箱启动失败")
            .set_description(format!("{error:#}"))
            .show();
    }
}

fn start() -> anyhow::Result<()> {
    use backend::core::{CoreContext, elevation, paths::AppPaths};
    use backend::features::Services;
    let root = std::env::var_os("HUTAO_PROFILE_DIR").map(std::path::PathBuf::from);
    let isolated = root.is_some();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    let _guard = runtime.enter();
    let (tx, rx) = async_channel::unbounded();
    let paths = AppPaths::resolve(root)?;
    logging::init(&paths.log_dir);
    let ctx = CoreContext::new(paths, tx)?;
    if !isolated
        && ctx.config().get().elevate_on_startup
        && !elevation::is_elevated()
        && elevation::relaunch_elevated()
    {
        return Ok(());
    }
    let services = std::sync::Arc::new(Services::new(ctx));
    #[cfg(all(debug_assertions, feature = "debug-cli"))]
    if !isolated {
        debug_cli::spawn(services.clone())
    }
    ui::run(
        services,
        rx,
        isolated && std::env::var_os("HUTAO_OFFLINE").is_some(),
    );
    Ok(())
}
