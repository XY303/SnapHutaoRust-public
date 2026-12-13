//! Minecraft Brigadier 风格的命令行补全、实时灰字提示与语法高亮分类。

pub(crate) const ROOT_COMMANDS: &[(&str, &str)] = &[
    ("gacha", "祈愿记录调试命令"),
    ("clear", "清空命令输出区"),
    ("help", "显示帮助信息"),
];

pub(crate) const GACHA_SUBCOMMANDS: &[(&str, &str)] = &[
    ("clear", "清除匹配通配符的账号祈愿数据"),
    ("list", "列出所有祈愿档案 UID"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CompletionItem {
    pub label: String,
    pub description: String,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InlineHint {
    pub display: String,
    pub completion: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Whitespace,
    Root,
    Sub,
    Arg,
    Partial,
    Invalid,
}

/// 解析光标前的已完成 token 与当前正在输入的前缀及其起始字节偏移。
fn split_cursor_tokens(slice: &str) -> (Vec<&str>, &str, usize) {
    let trailing_space = slice.chars().last().is_some_and(char::is_whitespace);
    let parts: Vec<&str> = slice.split_whitespace().collect();
    if trailing_space {
        (parts, "", slice.len())
    } else if let Some((&current, completed)) = parts.split_last() {
        let start = slice.len() - current.len();
        (completed.to_vec(), current, start)
    } else {
        (Vec::new(), "", slice.len())
    }
}

pub(crate) fn compute_completions<F>(slice: &str, fetch_uids: F) -> (usize, Vec<CompletionItem>)
where
    F: FnOnce() -> Vec<String>,
{
    let (completed, current, start) = split_cursor_tokens(slice);
    let items = match completed.as_slice() {
        [] => ROOT_COMMANDS
            .iter()
            .filter(|(cmd, _)| cmd.starts_with(current))
            .map(|(cmd, desc)| CompletionItem {
                label: (*cmd).to_owned(),
                description: (*desc).to_owned(),
                replacement: if *cmd == "gacha" {
                    format!("{cmd} ")
                } else {
                    (*cmd).to_owned()
                },
            })
            .collect(),
        ["gacha"] => GACHA_SUBCOMMANDS
            .iter()
            .filter(|(sub, _)| sub.starts_with(current))
            .map(|(sub, desc)| CompletionItem {
                label: (*sub).to_owned(),
                description: (*desc).to_owned(),
                replacement: if *sub == "clear" {
                    format!("{sub} ")
                } else {
                    (*sub).to_owned()
                },
            })
            .collect(),
        ["gacha", "clear"] => {
            let mut list = Vec::new();
            if "*".starts_with(current) {
                list.push(CompletionItem {
                    label: "*".to_owned(),
                    description: "清除全部账号祈愿数据".to_owned(),
                    replacement: "*".to_owned(),
                });
            }
            for uid in fetch_uids() {
                if uid.starts_with(current) {
                    list.push(CompletionItem {
                        label: uid.clone(),
                        description: "祈愿档案 UID".to_owned(),
                        replacement: uid,
                    });
                }
            }
            list
        }
        _ => Vec::new(),
    };

    (start, items)
}

pub(crate) fn compute_hint<F>(line: &str, fetch_uids: F) -> Option<InlineHint>
where
    F: FnOnce() -> Vec<String>,
{
    if line.is_empty() {
        return Some(InlineHint {
            display: "gacha <clear|list> | clear | help".to_owned(),
            completion: None,
        });
    }

    let (completed, current, _) = split_cursor_tokens(line);
    match completed.as_slice() {
        [] => {
            let (cmd, _) = ROOT_COMMANDS
                .iter()
                .find(|(cmd, _)| cmd.starts_with(current) && *cmd != current)?;
            let suffix = &cmd[current.len()..];
            let display = if *cmd == "gacha" {
                format!("{suffix} <clear|list>")
            } else {
                suffix.to_owned()
            };
            Some(InlineHint {
                display,
                completion: Some(if *cmd == "gacha" {
                    format!("{suffix} ")
                } else {
                    suffix.to_owned()
                }),
            })
        }
        ["gacha"] if current.is_empty() => Some(InlineHint {
            display: "<clear|list>".to_owned(),
            completion: None,
        }),
        ["gacha"] => {
            let (sub, _) = GACHA_SUBCOMMANDS
                .iter()
                .find(|(sub, _)| sub.starts_with(current) && *sub != current)?;
            let suffix = &sub[current.len()..];
            let display = if *sub == "clear" {
                format!("{suffix} <uid通配符>")
            } else {
                suffix.to_owned()
            };
            Some(InlineHint {
                display,
                completion: Some(if *sub == "clear" {
                    format!("{suffix} ")
                } else {
                    suffix.to_owned()
                }),
            })
        }
        ["gacha", "clear"] if current.is_empty() => {
            let uids = fetch_uids();
            let preview = if uids.is_empty() {
                "<uid通配符: *>".to_owned()
            } else {
                let sample: Vec<&str> = uids.iter().take(3).map(String::as_str).collect();
                format!("<uid通配符: * | {}>", sample.join(" | "))
            };
            Some(InlineHint {
                display: preview,
                completion: None,
            })
        }
        ["gacha", "clear"] => {
            let uid = fetch_uids()
                .into_iter()
                .find(|uid| uid.starts_with(current) && uid != current)?;
            let suffix = uid[current.len()..].to_owned();
            Some(InlineHint {
                display: suffix.clone(),
                completion: Some(suffix),
            })
        }
        _ => None,
    }
}

pub(crate) fn classify_tokens(line: &str) -> Vec<(String, TokenKind)> {
    let mut out = Vec::new();
    let mut token_index = 0usize;
    let mut root_token = "";
    let mut sub_token = "";
    let mut chars = line.char_indices().peekable();

    while let Some(&(start, ch)) = chars.peek() {
        if ch.is_whitespace() {
            let mut end = start;
            while let Some(&(idx, c)) = chars.peek() {
                if !c.is_whitespace() {
                    break;
                }
                end = idx + c.len_utf8();
                chars.next();
            }
            out.push((line[start..end].to_owned(), TokenKind::Whitespace));
            continue;
        }

        let mut end = start;
        while let Some(&(idx, c)) = chars.peek() {
            if c.is_whitespace() {
                break;
            }
            end = idx + c.len_utf8();
            chars.next();
        }
        let token = &line[start..end];
        let kind = match token_index {
            0 => {
                root_token = token;
                if matches!(token, "gacha" | "clear" | "help" | "?") {
                    TokenKind::Root
                } else if ROOT_COMMANDS.iter().any(|(c, _)| c.starts_with(token)) {
                    TokenKind::Partial
                } else {
                    TokenKind::Invalid
                }
            }
            1 if root_token == "gacha" => {
                sub_token = token;
                if matches!(token, "clear" | "list") {
                    TokenKind::Sub
                } else if GACHA_SUBCOMMANDS.iter().any(|(s, _)| s.starts_with(token)) {
                    TokenKind::Partial
                } else {
                    TokenKind::Invalid
                }
            }
            2 if root_token == "gacha" && sub_token == "clear" => TokenKind::Arg,
            _ => TokenKind::Invalid,
        };

        out.push((token.to_owned(), kind));
        token_index += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::{compute_completions, compute_hint};

    #[test]
    fn completes_root_subcommands_and_uids() {
        let (start, root) = compute_completions("g", Vec::new);
        assert_eq!(start, 0);
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].replacement, "gacha ");

        let (start, subs) = compute_completions("gacha ", Vec::new);
        assert_eq!(start, 6);
        assert_eq!(subs.len(), 2);

        let (start, uids) = compute_completions("gacha clear 100", || {
            vec!["100012345".to_owned(), "200098765".to_owned()]
        });
        assert_eq!(start, 12);
        assert_eq!(uids.len(), 1);
        assert_eq!(uids[0].replacement, "100012345");
    }

    #[test]
    fn hints_inline_parameters_and_suffixes() {
        let hint = compute_hint("g", Vec::new).unwrap();
        assert_eq!(hint.display, "acha <clear|list>");
        assert_eq!(hint.completion.as_deref(), Some("acha "));

        let hint = compute_hint("gacha c", Vec::new).unwrap();
        assert_eq!(hint.display, "lear <uid通配符>");
        assert_eq!(hint.completion.as_deref(), Some("lear "));

        let hint = compute_hint("gacha clear 100", || vec!["100012345".to_owned()]).unwrap();
        assert_eq!(hint.display, "012345");
        assert_eq!(hint.completion.as_deref(), Some("012345"));
    }
}
