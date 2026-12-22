//! Stacked notifications: temporary messages expire, errors stay available in the bell.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Info,
    Success,
    Warning,
    Error,
}
struct Notice {
    id: u64,
    message: String,
    time: String,
    tone: Tone,
    remaining: Duration,
    fade: Tween,
}
impl Notice {
    fn persistent(&self) -> bool {
        matches!(self.tone, Tone::Warning | Tone::Error)
    }
}
pub struct Notices {
    list: Vec<Notice>,
    seq: u64,
    timer: u64,
    last: Instant,
    paused: bool,
    host: Tween,
    expanded: Tween,
    fold_after: Option<Duration>,
}
impl Default for Notices {
    fn default() -> Self {
        Self {
            list: vec![],
            seq: 0,
            timer: 0,
            last: Instant::now(),
            paused: false,
            host: Tween::fixed(0.),
            expanded: Tween::fixed(1.),
            fold_after: None,
        }
    }
}
const DISPLAY: Duration = Duration::from_secs(5);
impl Notices {
    pub(super) fn fold(&mut self) {
        self.expanded.go(0., 190)
    }
    fn update(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last);
        self.last = now;
        if self.paused {
            return;
        }
        for n in &mut self.list {
            if n.persistent() {
                continue;
            }
            n.remaining = n.remaining.saturating_sub(elapsed);
            if n.remaining.is_zero() {
                n.fade.go(0., 190)
            }
        }
        if let Some(delay) = &mut self.fold_after {
            *delay = delay.saturating_sub(elapsed);
            if delay.is_zero() {
                self.fold_after = None;
                if self.list.iter().any(Notice::persistent) {
                    self.expanded.go(0., 180)
                }
            }
        }
        self.reconcile()
    }
    fn reconcile(&mut self) {
        if !self.list.iter().any(|n| n.fade.target()) {
            self.host.go(0., 200);
            self.paused = false
        }
    }
    fn push(&mut self, msg: String, tone: Tone) {
        self.update(Instant::now());
        self.seq += 1;
        let mut fade = Tween::fixed(0.);
        fade.go(1., 220);
        self.list.insert(
            0,
            Notice {
                id: self.seq,
                message: msg,
                time: chrono::Local::now().format("%H:%M:%S").to_string(),
                tone,
                remaining: DISPLAY,
                fade,
            },
        );
        self.list.truncate(8);
        self.host.go(1., 230);
        self.expanded.go(1., 190);
        self.fold_after = self.list.iter().any(Notice::persistent).then_some(DISPLAY);
    }
    fn schedule(&mut self, cx: &mut Context<Shell>) {
        self.timer += 1;
        let epoch = self.timer;
        if self.paused {
            return;
        }
        let next = self
            .list
            .iter()
            .filter(|n| !n.persistent() && n.fade.target())
            .map(|n| n.remaining)
            .chain(self.fold_after)
            .min();
        if let Some(time) = next {
            Shell::after(cx, time.as_millis() as u64 + 1, move |s, cx| {
                if s.notices.timer == epoch {
                    s.notices.update(Instant::now());
                    s.notices.schedule(cx)
                }
            });
        }
    }
    fn dismiss(&mut self, id: Option<u64>) {
        for n in &mut self.list {
            if id.is_none_or(|v| v == n.id) {
                n.fade.go(0., 170)
            }
        }
        self.reconcile()
    }
}
impl Shell {
    pub(super) fn toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        let msg = msg.into();
        let tone = if ["失败", "发生错误", "异常", "不可用"]
            .iter()
            .any(|s| msg.contains(s))
        {
            Tone::Error
        } else if [
            "请先",
            "请添加",
            "请输入",
            "验证码过期",
            "已存在",
            "请指定",
            "至少需要",
            "未检测到",
        ]
        .iter()
        .any(|s| msg.contains(s))
        {
            Tone::Warning
        } else if ["成功", "已完成", "已更新", "已保存", "已刷新", "已导"]
            .iter()
            .any(|s| msg.contains(s))
        {
            Tone::Success
        } else {
            Tone::Info
        };
        self.notices.push(msg, tone);
        self.notices.schedule(cx);
        cx.notify()
    }
    pub(super) fn error(&mut self, error: impl std::fmt::Display, cx: &mut Context<Self>) {
        self.notices.push(error.to_string(), Tone::Error);
        self.notices.schedule(cx);
        cx.notify()
    }
    pub(super) fn toasts(&mut self, w: &Window, cx: &Context<Self>) -> Div {
        let state = &mut self.notices;
        let p = self.paint;
        state.list.retain(|n| n.fade.target() || !n.fade.done());
        let alpha = state.host.sample(w);
        if state.list.is_empty() {
            return div().absolute();
        }
        let progress = state.expanded.sample(w);
        let count = state.list.len();
        use NotificationPosition::*;
        let (top, left) = match self.config.notification_position {
            TopLeft => (true, true),
            TopRight => (true, false),
            BottomLeft => (false, true),
            BottomRight => (false, false),
            Smart => (self.page == Page::Home, self.page == Page::Home),
        };
        let offset = px(16. + (1. - alpha) * 10.);
        let width = (f32::from(w.viewport_size().width) * 0.26).clamp(238., 336.);
        let mut body = col(0.)
            .absolute()
            .opacity(alpha)
            .w(px(42. + (width - 42.) * progress))
            .max_h(px(f32::from(w.viewport_size().height) - 76.))
            .when(top, |r| r.top(offset))
            .when(!top, |r| r.bottom(offset))
            .when(left, |r| {
                r.left(px(if self.prefs.pinned { 238. } else { 82. }))
            })
            .when(!left, |r| r.right(px(16.)));
        let mut host = col(0.)
            .id("notifications")
            .w_full()
            .bg(p.pop)
            .border_1()
            .border_color(p.border)
            .rounded(px(14.))
            .shadow_lg()
            .occlude()
            .overflow_hidden()
            .on_hover(cx.listener(|s, hover: &bool, _, cx| {
                s.notices.update(Instant::now());
                s.notices.paused = *hover;
                s.notices.schedule(cx)
            }));
        if progress < 0.45 {
            host = host.child(
                center()
                    .id("bell-open")
                    .h(px(42.))
                    .relative()
                    .cursor_pointer()
                    .child(HoverTint(p.hover, 12.))
                    .child(glyph("bell", 18.).text_color(p.fg))
                    .child(
                        strong(count.to_string(), 10.)
                            .absolute()
                            .right(px(2.))
                            .top(px(2.))
                            .px(px(4.))
                            .rounded_full()
                            .bg(p.accent)
                            .text_color(p.on_accent),
                    )
                    .on_click(act(cx, |s, _, _| s.notices.expanded.go(1., 220))),
            );
        } else {
            let head = row(6.)
                .px(px(10.))
                .h(px(38.))
                .flex_none()
                .border_b_1()
                .border_color(p.line)
                .child(
                    row(6.)
                        .id("bell-fold")
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .child(div().size(px(7.)).rounded_full().bg(p.accent))
                        .child(strong(format!("通知 ({count})"), 13.))
                        .child(glyph("chevron-down", 13.).text_color(p.sub))
                        .on_click(act(cx, |s, _, _| s.notices.fold())),
                )
                .child(
                    p.small("bell-clear", "清空")
                        .on_click(act(cx, |s, _, _| s.notices.dismiss(None))),
                );
            let mut list = col(6.)
                .min_h_0()
                .max_h(px(448.))
                .p(px(7.))
                .overflow_hidden()
                .id("notices")
                .overflow_y_scroll();
            for n in &state.list {
                let id = n.id;
                let (icon, color) = match n.tone {
                    Tone::Success => ("check", p.ok),
                    Tone::Warning => ("alert-triangle", p.warn),
                    Tone::Error => ("alert-circle", p.danger),
                    Tone::Info => ("info", p.accent_text),
                };
                let t = n.fade.sample(w);
                list = list.child(
                    row(7.)
                        .flex_none()
                        .relative()
                        .left(px((1. - t) * if left { -12. } else { 12. }))
                        .opacity(t)
                        .rounded(px(8.))
                        .bg(p.inset)
                        .p(px(8.))
                        .overflow_hidden()
                        .when(!n.fade.target(), |r| r.max_h(px(65. * t)))
                        .child(
                            center()
                                .size(px(20.))
                                .flex_none()
                                .bg(color.opacity(0.16))
                                .rounded_full()
                                .child(glyph(icon, 12.).text_color(color)),
                        )
                        .child(
                            col(2.)
                                .flex_1()
                                .child(text(n.message.clone(), 12.))
                                .child(p.hint(n.time.clone())),
                        )
                        .child(
                            p.icon(("remove-note-toast", id), "close", 24.)
                                .on_click(act(cx, move |s, _, _| s.notices.dismiss(Some(id)))),
                        ),
                );
            }
            host = host.child(head).child(list).opacity(progress);
        }
        body = body.child(host);
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn countdown_pauses_and_errors_survive() {
        let mut n = Notices::default();
        n.push("a".into(), Tone::Success);
        n.push("b".into(), Tone::Error);
        let t = n.last;
        n.update(t + Duration::from_secs(2));
        n.paused = true;
        n.update(t + Duration::from_secs(20));
        n.paused = false;
        assert!(n.list[1].fade.target());
        n.update(t + Duration::from_secs(24));
        assert!(!n.list[1].fade.target());
        assert!(n.list[0].fade.target());
        assert!(!n.expanded.target());
        n.dismiss(None);
        assert!(!n.host.target());
    }
    #[::core::prelude::v1::test]
    fn limit_is_eight_newest() {
        let mut n = Notices::default();
        for i in 0..20 {
            n.push(i.to_string(), Tone::Info)
        }
        assert_eq!(n.list.len(), 8);
        assert_eq!(n.list[0].message, "19");
    }
}
