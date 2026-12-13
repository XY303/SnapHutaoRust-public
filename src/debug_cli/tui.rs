//! 分屏控制台 TUI：上方为实时滚动日志区，下方为命令输入与输出区（带 Minecraft 风格补全浮层）。

use std::io::{self, IsTerminal};
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use log::Level;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use tauri::{AppHandle, Manager};

use crate::backend::features::gacha_log::GachaLogService;

use super::helper::{CompletionItem, TokenKind, classify_tokens, compute_completions, compute_hint};
use super::{execute_line, snapshot_logs};

const MAX_OUTPUT_LINES: usize = 500;

struct TuiState {
    input: String,
    cursor_byte: usize,
    history: Vec<String>,
    history_index: Option<usize>,
    output_lines: Vec<String>,
    log_scroll_from_bottom: usize,
    completion_index: usize,
    cached_uids: Vec<String>,
}

impl TuiState {
    fn new() -> Self {
        Self {
            input: String::new(),
            cursor_byte: 0,
            history: Vec::new(),
            history_index: None,
            output_lines: vec![
                "调试命令行已启动：Tab 补全 / → 采纳灰字提示 / ↑↓ 历史 / PgUp·PgDn 滚动日志"
                    .to_owned(),
                "输入 help 查看可用命令，输入 clear 清空输出区。".to_owned(),
            ],
            log_scroll_from_bottom: 0,
            completion_index: 0,
            cached_uids: Vec::new(),
        }
    }

    fn push_output(&mut self, lines: impl IntoIterator<Item = String>) {
        self.output_lines.extend(lines);
        if self.output_lines.len() > MAX_OUTPUT_LINES {
            let excess = self.output_lines.len() - MAX_OUTPUT_LINES;
            self.output_lines.drain(..excess);
        }
    }

    fn refresh_uid_cache(&mut self, app: &AppHandle) {
        let service = app.state::<GachaLogService>();
        self.cached_uids = tauri::async_runtime::block_on(service.list_archives())
            .map(|archives| archives.into_iter().map(|a| a.uid).collect())
            .unwrap_or_default();
    }

    fn move_left(&mut self) {
        if self.cursor_byte == 0 {
            return;
        }
        if let Some((idx, _)) = self.input[..self.cursor_byte].char_indices().next_back() {
            self.cursor_byte = idx;
        }
    }

    fn move_right(&mut self) {
        if self.cursor_byte >= self.input.len() {
            return;
        }
        if let Some(ch) = self.input[self.cursor_byte..].chars().next() {
            self.cursor_byte += ch.len_utf8();
        }
    }

    fn insert_char(&mut self, ch: char) {
        self.input.insert(self.cursor_byte, ch);
        self.cursor_byte += ch.len_utf8();
        self.completion_index = 0;
        self.history_index = None;
    }

    fn backspace(&mut self) {
        if self.cursor_byte == 0 {
            return;
        }
        if let Some((idx, _)) = self.input[..self.cursor_byte].char_indices().next_back() {
            self.input.remove(idx);
            self.cursor_byte = idx;
            self.completion_index = 0;
        }
    }

    fn delete(&mut self) {
        if self.cursor_byte < self.input.len() {
            self.input.remove(self.cursor_byte);
            self.completion_index = 0;
        }
    }
}

pub(super) fn run_tui(app: AppHandle) -> io::Result<()> {
    if !io::stdout().is_terminal() || !io::stdin().is_terminal() {
        return Err(io::Error::other("non-interactive terminal"));
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut state = TuiState::new();
    state.refresh_uid_cache(&app);

    let result = event_loop(&mut terminal, &app, &mut state);

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    result
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &AppHandle,
    state: &mut TuiState,
) -> io::Result<()> {
    loop {
        let logs = snapshot_logs();
        let (comp_start, completions) = compute_completions(&state.input[..state.cursor_byte], || {
            state.cached_uids.clone()
        });
        if !completions.is_empty() && state.completion_index >= completions.len() {
            state.completion_index = 0;
        }
        let hint = if state.cursor_byte == state.input.len() {
            compute_hint(&state.input, || state.cached_uids.clone())
        } else {
            None
        };

        terminal.draw(|frame| {
            render_ui(frame, state, &logs, &completions, hint.as_ref());
        })?;

        if event::poll(Duration::from_millis(80))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if handle_key(app, state, key, comp_start, &completions, hint.as_ref()) {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// 返回 `true` 表示退出 TUI 循环。
fn handle_key(
    app: &AppHandle,
    state: &mut TuiState,
    key: KeyEvent,
    comp_start: usize,
    completions: &[CompletionItem],
    hint: Option<&super::helper::InlineHint>,
) -> bool {
    match key.code {
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if state.input.is_empty() {
                return true;
            }
            state.input.clear();
            state.cursor_byte = 0;
            state.completion_index = 0;
        }
        KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            state.output_lines.clear();
        }
        KeyCode::PageUp => {
            state.log_scroll_from_bottom = state.log_scroll_from_bottom.saturating_add(5);
        }
        KeyCode::PageDown => {
            state.log_scroll_from_bottom = state.log_scroll_from_bottom.saturating_sub(5);
        }
        KeyCode::Tab => {
            if let Some(item) = completions.get(state.completion_index) {
                state
                    .input
                    .replace_range(comp_start..state.cursor_byte, &item.replacement);
                state.cursor_byte = comp_start + item.replacement.len();
                state.completion_index = (state.completion_index + 1) % completions.len();
                if state.input.starts_with("gacha clear ") {
                    state.refresh_uid_cache(app);
                }
            }
        }
        KeyCode::Right => {
            if state.cursor_byte == state.input.len() {
                if let Some(completion) = hint.and_then(|h| h.completion.as_deref()) {
                    state.input.push_str(completion);
                    state.cursor_byte = state.input.len();
                    if state.input.starts_with("gacha clear ") {
                        state.refresh_uid_cache(app);
                    }
                }
            } else {
                state.move_right();
            }
        }
        KeyCode::Left => state.move_left(),
        KeyCode::Home => state.cursor_byte = 0,
        KeyCode::End => state.cursor_byte = state.input.len(),
        KeyCode::Backspace => state.backspace(),
        KeyCode::Delete => state.delete(),
        KeyCode::Up => {
            if !state.history.is_empty() {
                let next = match state.history_index {
                    None => state.history.len() - 1,
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                state.history_index = Some(next);
                state.input = state.history[next].clone();
                state.cursor_byte = state.input.len();
            }
        }
        KeyCode::Down => {
            if let Some(idx) = state.history_index {
                if idx + 1 < state.history.len() {
                    let next = idx + 1;
                    state.history_index = Some(next);
                    state.input = state.history[next].clone();
                } else {
                    state.history_index = None;
                    state.input.clear();
                }
                state.cursor_byte = state.input.len();
            }
        }
        KeyCode::Enter => {
            let line = state.input.trim().to_owned();
            state.input.clear();
            state.cursor_byte = 0;
            state.completion_index = 0;
            state.history_index = None;

            if !line.is_empty() {
                if state.history.last().map(String::as_str) != Some(line.as_str()) {
                    state.history.push(line.clone());
                }
                if line == "clear" {
                    state.output_lines.clear();
                } else {
                    state.push_output([format!("debug> {line}")]);
                    let out = execute_line(app, &line);
                    state.push_output(out);
                    state.refresh_uid_cache(app);
                }
            }
        }
        KeyCode::Char(ch) => {
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT)
            {
                state.insert_char(ch);
                if state.input == "gacha clear " {
                    state.refresh_uid_cache(app);
                }
            }
        }
        _ => {}
    }
    false
}

fn render_ui(
    frame: &mut ratatui::Frame<'_>,
    state: &TuiState,
    logs: &[super::LogEntry],
    completions: &[CompletionItem],
    hint: Option<&super::helper::InlineHint>,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(frame.area());

    render_log_pane(frame, chunks[0], logs, state.log_scroll_from_bottom);
    render_command_pane(frame, chunks[1], state, completions, hint);
}

fn render_log_pane(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    logs: &[super::LogEntry],
    scroll_from_bottom: usize,
) {
    let title = if scroll_from_bottom == 0 {
        format!(" 日志输出 ({}) [实时跟随] ", logs.len())
    } else {
        format!(
            " 日志输出 ({}) [向上滚动 +{} 行 · PgDn 回到底部] ",
            logs.len(),
            scroll_from_bottom
        )
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner_height = block.inner(area).height as usize;

    let total = logs.len();
    let end = total.saturating_sub(scroll_from_bottom);
    let start = end.saturating_sub(inner_height.max(1));

    let lines: Vec<Line<'_>> = logs[start..end]
        .iter()
        .map(|entry| {
            let level_style = match entry.level {
                Level::Error => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                Level::Warn => Style::default().fg(Color::Yellow),
                Level::Info => Style::default().fg(Color::Cyan),
                Level::Debug => Style::default().fg(Color::DarkGray),
                Level::Trace => Style::default().fg(Color::DarkGray),
            };
            Line::from(vec![
                Span::styled(
                    format!("{} ", entry.timestamp),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(format!("[{:5}] ", entry.level), level_style),
                Span::raw(entry.message.as_str()),
            ])
        })
        .collect();

    let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
    frame.render_widget(paragraph, area);
}

fn render_command_pane(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    state: &TuiState,
    completions: &[CompletionItem],
    hint: Option<&super::helper::InlineHint>,
) {
    let block = Block::default()
        .title(" 调试命令行 (Tab 补全 · → 采纳提示 · Ctrl+L 清空) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    let inner_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let output_area = inner_chunks[0];
    let input_area = inner_chunks[1];

    // 命令输出区（自动跟随底部）
    let out_height = output_area.height as usize;
    let out_start = state.output_lines.len().saturating_sub(out_height.max(1));
    let out_lines: Vec<Line<'_>> = state.output_lines[out_start..]
        .iter()
        .map(|line| {
            if line.starts_with("debug> ") {
                Line::from(Span::styled(
                    line.as_str(),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ))
            } else {
                Line::from(line.as_str())
            }
        })
        .collect();
    frame.render_widget(
        Paragraph::new(out_lines).wrap(Wrap { trim: false }),
        output_area,
    );

    // Minecraft 风格候选补全浮层（在输入行上方）
    if !state.input.is_empty() && !completions.is_empty() && output_area.height >= 3 {
        let popup_rows = completions.len().min(5) as u16;
        let popup_height = popup_rows + 2;
        if output_area.height >= popup_height {
            let popup_width = output_area.width.min(54);
            let popup_area = Rect {
                x: output_area.x,
                y: input_area.y.saturating_sub(popup_height),
                width: popup_width,
                height: popup_height,
            };
            let comp_lines: Vec<Line<'_>> = completions
                .iter()
                .take(5)
                .enumerate()
                .map(|(idx, item)| {
                    let selected = idx == state.completion_index;
                    let label_style = if selected {
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Yellow)
                    };
                    let desc_style = if selected {
                        Style::default().fg(Color::Black).bg(Color::Cyan)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    Line::from(vec![
                        Span::styled(format!(" {:<14} ", item.label), label_style),
                        Span::styled(format!("{} ", item.description), desc_style),
                    ])
                })
                .collect();
            let popup = Paragraph::new(comp_lines).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray)),
            );
            frame.render_widget(Clear, popup_area);
            frame.render_widget(popup, popup_area);
        }
    }

    // 底部输入行（带语法高亮 + 灰字提示）
    let mut spans = vec![Span::styled(
        "debug> ",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )];
    for (token, kind) in classify_tokens(&state.input) {
        let style = match kind {
            TokenKind::Whitespace => Style::default(),
            TokenKind::Root => Style::default().fg(Color::Cyan),
            TokenKind::Sub => Style::default().fg(Color::Yellow),
            TokenKind::Arg => Style::default().fg(Color::Green),
            TokenKind::Partial => Style::default().fg(Color::White),
            TokenKind::Invalid => Style::default().fg(Color::Red),
        };
        spans.push(Span::styled(token, style));
    }
    if let Some(h) = hint {
        spans.push(Span::styled(
            h.display.as_str(),
            Style::default().fg(Color::DarkGray),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), input_area);

    let cursor_chars = state.input[..state.cursor_byte].chars().count() as u16;
    let cursor_x = (input_area.x + 7 + cursor_chars).min(input_area.x + input_area.width - 1);
    frame.set_cursor_position((cursor_x, input_area.y));
}
