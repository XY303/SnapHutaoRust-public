//! Local diagnostics for the native application. Never persist login payloads or URL queries.
use std::{fs::File, io::Write, path::Path, sync::Mutex};

struct Output(Mutex<File>);
pub fn init(dir: &Path) {
    let file = dir.join(format!(
        "hutao-{}.log",
        chrono::Local::now().format("%Y-%m-%d")
    ));
    if let Ok(file) = File::options().append(true).create(true).open(file) {
        if log::set_boxed_logger(Box::new(Output(Mutex::new(file)))).is_ok() {
            log::set_max_level(if cfg!(debug_assertions) {
                log::LevelFilter::Debug
            } else {
                log::LevelFilter::Info
            });
        }
    }
}
impl log::Log for Output {
    fn enabled(&self, meta: &log::Metadata<'_>) -> bool {
        meta.target().starts_with("snap_hutao_lib") || meta.level() <= log::Level::Warn
    }
    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let raw = record.args().to_string();
        let lower = raw.to_ascii_lowercase();
        let message = if [
            "authkey",
            "stoken",
            "ltoken",
            "cookie_token",
            "password",
            "ticket=",
            "token=",
            "aigis",
            "verify_str",
        ]
        .iter()
        .any(|v| lower.contains(v))
        {
            "已省略包含敏感字段的日志".into()
        } else {
            raw.split('?')
                .next()
                .unwrap_or_default()
                .chars()
                .take(2048)
                .collect::<String>()
                .replace(['\r', '\n'], " ")
        };
        if let Ok(mut file) = self.0.lock() {
            let _ = writeln!(
                file,
                "{} {} {} {message}",
                chrono::Local::now().format("%H:%M:%S"),
                record.level(),
                record.target()
            );
        }
        #[cfg(all(debug_assertions, feature = "debug-cli"))]
        crate::debug_cli::record(record.level(), message);
    }
    fn flush(&self) {
        if let Ok(mut f) = self.0.lock() {
            let _ = f.flush();
        }
    }
}
