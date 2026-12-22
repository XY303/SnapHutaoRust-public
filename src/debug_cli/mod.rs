//! Debug 专属控制台调试命令行模块。
//!
//! 在调试构建中通过 debug-cli 功能启用。

mod helper;
mod tui;

use std::collections::VecDeque;
use std::io::{self, BufRead, Write};
use std::sync::{Mutex, OnceLock};
use std::thread;

use crate::backend::features::Services;
use chrono::Local;
use log::Level;
use std::sync::Arc;

#[derive(Clone)]
struct Console {
    services: Arc<Services>,
    runtime: tokio::runtime::Handle,
}

const MAX_LOG_ENTRIES: usize = 2000;

#[derive(Debug, Clone)]
pub(super) struct LogEntry {
    pub timestamp: String,
    pub level: Level,
    pub message: String,
}

static LOG_BUFFER: OnceLock<Mutex<VecDeque<LogEntry>>> = OnceLock::new();

fn log_buffer() -> &'static Mutex<VecDeque<LogEntry>> {
    LOG_BUFFER.get_or_init(|| Mutex::new(VecDeque::with_capacity(256)))
}

pub fn record(level: Level, message: String) {
    let entry = LogEntry {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        level,
        message,
    };
    if let Ok(mut buf) = log_buffer().lock() {
        if buf.len() >= MAX_LOG_ENTRIES {
            buf.pop_front();
        }
        buf.push_back(entry);
    }
}

pub(super) fn snapshot_logs() -> Vec<LogEntry> {
    log_buffer()
        .lock()
        .map(|buf| buf.iter().cloned().collect())
        .unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
enum Command<'a> {
    Help,
    GachaList,
    GachaClear(&'a str),
    Unknown,
}

/// 在后台线程启动分屏控制台调试命令行。
pub fn spawn(services: Arc<Services>) {
    let app = Console {
        services,
        runtime: tokio::runtime::Handle::current(),
    };
    let _ = thread::Builder::new()
        .name("debug-cli".to_owned())
        .spawn(move || {
            if tui::run_tui(app.clone()).is_err() {
                run_plain_loop(app);
            }
        });
}

fn run_plain_loop(app: Console) {
    println!("[debug-cli] 调试命令行已启动，输入 \"help\" 查看可用命令。");
    print_prompt();
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            for out in execute_line(&app, trimmed) {
                println!("{out}");
            }
        }
        print_prompt();
    }
}

fn print_prompt() {
    print!("debug> ");
    let _ = io::stdout().flush();
}

fn parse_command(line: &str) -> Command<'_> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        ["help"] | ["?"] => Command::Help,
        ["gacha", "list"] => Command::GachaList,
        ["gacha", "clear", pattern] => Command::GachaClear(pattern),
        _ => Command::Unknown,
    }
}

fn execute_line(app: &Console, line: &str) -> Vec<String> {
    match parse_command(line) {
        Command::Help => vec![
            "可用命令：".to_owned(),
            "  help                    显示帮助信息".to_owned(),
            "  clear                   清空命令输出区".to_owned(),
            "  gacha list              列出所有祈愿档案 UID 及抽数".to_owned(),
            "  gacha clear <通配符>    清除匹配 UID 的祈愿数据（支持 * 和 ? 通配符）".to_owned(),
            "                          示例: gacha clear 100* / gacha clear *5678 / gacha clear *"
                .to_owned(),
        ],
        Command::GachaList => {
            let service = &app.services.gacha_log;
            match app.runtime.block_on(service.list_archives()) {
                Ok(archives) if archives.is_empty() => {
                    vec!["当前没有任何祈愿档案。".to_owned()]
                }
                Ok(archives) => {
                    let mut out = vec![format!("共 {} 个祈愿档案：", archives.len())];
                    for archive in archives {
                        out.push(format!("  - {} ({} 抽)", archive.uid, archive.item_count));
                    }
                    out
                }
                Err(err) => vec![format!("读取祈愿档案失败: {err}")],
            }
        }
        Command::GachaClear(pattern) => {
            let service = &app.services.gacha_log;
            let result = app.runtime.block_on(async {
                let archives = service.list_archives().await?;
                let matched: Vec<_> = archives
                    .into_iter()
                    .filter(|archive| wildcard_match(pattern, &archive.uid))
                    .collect();

                // A debug wildcard must never remove the only copy of a user's history.
                if !matched.is_empty() {
                    let backup = app
                        .services
                        .ctx
                        .paths()
                        .data_dir
                        .join("backups")
                        .join(format!(
                            "gacha-before-clear-{}.json",
                            Local::now().format("%Y%m%d-%H%M%S-%f")
                        ));
                    service
                        .export_uigf(
                            matched.iter().map(|a| a.uid.clone()).collect(),
                            backup.display().to_string(),
                        )
                        .await?;
                }
                let mut cleared = Vec::with_capacity(matched.len());
                for archive in matched {
                    service.remove_archive(archive.uid.clone()).await?;
                    cleared.push((archive.uid, archive.item_count));
                }
                Ok::<_, crate::backend::core::AppError>(cleared)
            });

            match result {
                Ok(cleared) if cleared.is_empty() => {
                    vec![format!("未找到匹配 \"{pattern}\" 的祈愿档案。")]
                }
                Ok(cleared) => {
                    let total_items: u32 = cleared.iter().map(|(_, count)| *count).sum();
                    let mut out = vec![format!(
                        "已清除 {} 个账号的祈愿数据（共 {} 条记录）：",
                        cleared.len(),
                        total_items
                    )];
                    for (uid, count) in cleared {
                        out.push(format!("  - {uid} ({count} 抽)"));
                    }
                    out
                }
                Err(err) => vec![format!("清除祈愿数据失败: {err}")],
            }
        }
        Command::Unknown => {
            vec![format!("未知命令: \"{line}\"，输入 \"help\" 查看用法。")]
        }
    }
}

/// 通配符匹配：支持 `*`（匹配任意长度字符）与 `?`（匹配单个字符）。
pub(crate) fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(star) = star_idx {
            pi = star + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::{Command, parse_command, wildcard_match};

    #[test]
    fn wildcard_matches_expected_patterns() {
        assert!(wildcard_match("*", "100012345"));
        assert!(wildcard_match("100*", "100012345"));
        assert!(wildcard_match("*2345", "100012345"));
        assert!(wildcard_match("100*45", "100012345"));
        assert!(wildcard_match("1000?234?", "100012345"));
        assert!(wildcard_match("100012345", "100012345"));
        assert!(!wildcard_match("200*", "100012345"));
        assert!(!wildcard_match("1000?234", "100012345"));
    }

    #[test]
    fn parses_debug_commands() {
        assert_eq!(parse_command("help"), Command::Help);
        assert_eq!(parse_command("?"), Command::Help);
        assert_eq!(parse_command("gacha list"), Command::GachaList);
        assert_eq!(
            parse_command("gacha clear 100*"),
            Command::GachaClear("100*")
        );
        assert_eq!(parse_command("gacha clear"), Command::Unknown);
    }
}
