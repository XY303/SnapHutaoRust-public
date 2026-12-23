use super::*;
impl Shell {
    fn toolbar(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.paint;
        let height = px((36. * p.scale).min(42.));
        let mut bar = row(0.)
            .h(height)
            .w_full()
            .flex_none()
            .bg(p.bg)
            .border_b_1()
            .border_color(p.line)
            .child(
                center()
                    .relative()
                    .id("pin-nav")
                    .w(px(40.))
                    .h_full()
                    .cursor_pointer()
                    .child(HoverTint(p.hover, 0.))
                    .child(switched(
                        if self.prefs.pinned { "menu" } else { "pin" },
                        if self.prefs.pinned { "pin" } else { "menu" },
                        16.,
                        self.pin_swap.sample(w),
                        if self.prefs.pinned {
                            p.accent_text
                        } else {
                            p.sub
                        },
                    ))
                    .on_click(act(cx, |s, _, _| {
                        s.prefs.pinned = !s.prefs.pinned;
                        s.nav.pin(s.prefs.pinned);
                        s.inset.go(if s.prefs.pinned { 1. } else { 0. }, 260);
                        s.pin_swap = Tween::fixed(0.);
                        s.pin_swap.go(1., 200);
                        s.save();
                    })),
            )
            .child(
                row(8.)
                    .pl(px(8.))
                    .h_full()
                    .flex_1()
                    .window_control_area(WindowControlArea::Drag)
                    .child(strong("Snap Hutao · 胡桃工具箱", 12.))
                    .child(
                        p.hint(env!("CARGO_PKG_VERSION"))
                            .px(px(6.))
                            .py(px(2.))
                            .bg(p.inset)
                            .rounded_full(),
                    ),
            )
            .child(
                center()
                    .relative()
                    .id("theme")
                    .w(px(40.))
                    .h_full()
                    .cursor_pointer()
                    .child(HoverTint(p.hover, 0.))
                    .child(switched(
                        if p.light { "moon" } else { "sun" },
                        if p.light { "sun" } else { "moon" },
                        16.,
                        self.theme_swap.sample(w),
                        p.sub,
                    ))
                    .on_click(act(cx, |s, w, cx| s.theme(w, cx))),
            );
        for (idx, icon) in [
            "minimize",
            if w.is_maximized() {
                "restore"
            } else {
                "maximize"
            },
            "close",
        ]
        .into_iter()
        .enumerate()
        {
            bar = bar.child(
                center()
                    .id(("control", idx))
                    .w(px(46.))
                    .h_full()
                    .text_color(p.sub)
                    .relative()
                    .child(HoverTint(
                        if idx == 2 {
                            rgb(0xc42b1c).into()
                        } else {
                            p.hover
                        },
                        0.,
                    ))
                    .child(glyph(icon, 13.).text_color(p.sub))
                    .on_click(move |_, w, _| match idx {
                        0 => w.minimize_window(),
                        1 => w.zoom_window(),
                        _ => w.remove_window(),
                    }),
            );
        }
        bar
    }
    fn sidebar(&self, w: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.paint;
        let t = self.nav.progress.sample(w);
        let current = self.next.unwrap_or(self.page);
        let mut items = col(0.)
            .flex_1()
            .min_h_0()
            .p(px(8.))
            .id("nav-scroll")
            .overflow_y_scroll();
        for (i, (page, label, icon)) in NAV.iter().copied().enumerate().take(9) {
            if i == 2 || i == 6 {
                items = items.child(
                    row(0.)
                        .flex_none()
                        .mt(px(4.))
                        .h(px(28.))
                        .text_color(p.sub)
                        .text_size(px(11.))
                        .when(t < 0.3, |r| r.justify_center().child("·"))
                        .when(t >= 0.3, |r| {
                            r.pl(px(10.)).child(if i == 2 { "工具" } else { "资料" })
                        }),
                );
            }
            if i == 6 {
                items = items.child(
                    self.nav_item(
                        "komaniya",
                        navpic("Backpack", 22.),
                        "狛荷屋",
                        false,
                        false,
                        t,
                    )
                    .mb(px(5.))
                    .on_click(act(cx, |s, _, _| s.open(Dialog::External))),
                );
            }
            items = items.child(
                self.nav_item(
                    icon,
                    navpic(icon, 22.),
                    label,
                    current == page,
                    i == 1 || i >= 6,
                    t,
                )
                .when(!matches!(i, 1 | 5 | 8), |el| el.mb(px(5.)))
                .on_click(act(cx, move |s, _, cx| {
                    s.hover_reveal(true, true, true, cx);
                    s.go(page, cx)
                })),
            );
        }
        let account = self
            .active()
            .map(|u| format!("{} · {}", u.nickname, u.uid))
            .unwrap_or("未登录".into());
        let initial = self
            .active()
            .and_then(|a| a.nickname.chars().next())
            .unwrap_or('游')
            .to_string();
        let avatar = || {
            center()
                .size(px(26.))
                .rounded_full()
                .bg(p.inset)
                .text_color(p.accent_text)
                .flex_none()
                .text_size(px(12.))
        };
        let foot = col(5.)
            .flex_none()
            .w_full()
            .border_t_1()
            .border_color(p.line)
            .p(px(8.))
            .child(
                self.nav_item(
                    "user",
                    avatar().child(initial),
                    &account,
                    self.dialog == Some(Dialog::Account),
                    false,
                    t,
                )
                .h(px(40.))
                .when(t > 0.8, |b| b.child(glyph("chevron-right", 14.)))
                .on_click(act(cx, |s, _, cx| s.open_accounts(cx))),
            )
            .child(
                self.nav_item(
                    "settings",
                    avatar().child(glyph("settings", 15.)),
                    "设置",
                    current == Page::Settings,
                    false,
                    t,
                )
                .h(px(40.))
                .on_click(act(cx, |s, _, cx| s.go(Page::Settings, cx))),
            );
        col(0.)
            .absolute()
            .left(px(11. * p.scale))
            .top(px(11. * p.scale))
            .bottom(px(11. * p.scale))
            .w(px((58. + 156. * t) * p.scale))
            .bg(if t > 0.01 {
                p.pop.opacity(0.97)
            } else {
                p.glass
            })
            .border_1()
            .border_color(p.line)
            .rounded(px(19. * p.scale))
            .shadow_lg()
            .overflow_hidden()
            .id("sidebar")
            .occlude()
            .child(items)
            .child(foot)
            .on_hover(
                cx.listener(|s, inside: &bool, _, cx| s.hover_reveal(true, *inside, false, cx)),
            )
    }
    fn nav_item(
        &self,
        id: &'static str,
        pic: impl IntoElement,
        label: &str,
        active: bool,
        wip: bool,
        t: f32,
    ) -> Button {
        let p = self.paint;
        let help = if wip {
            format!("{label}（开发中）")
        } else {
            label.to_owned()
        };
        row(0.)
            .id(id)
            .when(t < 0.1, |r| {
                r.tooltip(move |w, cx| {
                    gpui_component::tooltip::Tooltip::new(help.clone()).build(w, cx)
                })
            })
            .w_full()
            .h(px(38. * p.scale))
            .flex_none()
            .cursor_pointer()
            .rounded(px(10.))
            .overflow_hidden()
            .bg(if active { p.tint } else { p.inset })
            .border_1()
            .border_color(if active { p.outline } else { p.border })
            .relative()
            .child(HoverTint(
                if active {
                    p.accent.opacity(0.12)
                } else {
                    p.hover
                },
                10.,
            ))
            .active(|el| el.opacity(0.75))
            .child(
                center()
                    .w(px(38. + 58. * (p.scale - 1.)))
                    .h_full()
                    .flex_none()
                    .child(pic),
            )
            .when(t > 0.05, |r| {
                r.pr(px(8.))
                    .gap(px(2.))
                    .child(
                        text(label.to_owned(), 14.)
                            .truncate()
                            .flex_1()
                            .opacity(t)
                            .when(active, |l| l.font_weight(FontWeight::SEMIBOLD)),
                    )
                    .when(wip && t > 0.8, |r| {
                        r.child(
                            text("开发中", 10.)
                                .text_color(p.sub)
                                .bg(p.bg)
                                .rounded(px(4.))
                                .px(px(4.))
                                .py(px(1.))
                                .opacity(t),
                        )
                    })
            })
    }
    pub(super) fn modal(
        &self,
        title: impl Into<SharedString>,
        width: f32,
        body: impl IntoElement,
        footer: impl IntoElement,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.paint;
        let t = self.dialog_fade.value();
        col(0.)
            .relative()
            .top(px((1. - t) * 8.))
            .w(px(width * p.scale * (0.98 + 0.02 * t)))
            .max_w(relative(0.93))
            .max_h(relative(0.93))
            .bg(p.pop)
            .border_1()
            .border_color(p.border)
            .rounded(px(17.))
            .shadow_xl()
            .overflow_hidden()
            .occlude()
            .child(
                row(10.)
                    .h(px(61.))
                    .px(px(21.))
                    .border_b_1()
                    .border_color(p.line)
                    .flex_none()
                    .child(strong(title, 16.).flex_1().truncate())
                    .child(
                        p.icon("close-dialog", "close", 30.)
                            .on_click(act(cx, |s, _, _| s.close())),
                    ),
            )
            .child(
                col(12.)
                    .min_h_0()
                    .px(px(21.))
                    .py(px(18.))
                    .id("modal-scroll")
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(
                row(8.)
                    .px(px(21.))
                    .py(px(14.))
                    .bg(p.inset)
                    .flex_none()
                    .justify_end()
                    .child(footer),
            )
    }
}
impl Render for Shell {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if cx.reduce_motion() {
            for tween in [
                &mut self.nav.progress,
                &mut self.rail.progress,
                &mut self.theme_swap,
                &mut self.pin_swap,
                &mut self.inset,
                &mut self.ambient,
                &mut self.dialog_fade,
                &mut self.page_fade,
            ] {
                tween.finish();
            }
            self.sections.values_mut().for_each(Tween::finish);
        }
        if self.page_fade.done()
            && let Some(page) = self.next.take()
        {
            self.page = page;
            self.page_since = Instant::now();
            self.page_fade
                .go(1., if cx.reduce_motion() { 0 } else { 250 })
        }
        if !self.dialog_fade.target() && self.dialog_fade.done() {
            self.dialog = None
        }
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let scale = ((11.2 + width * 0.0015 + height * 0.0016) / 14.0162).clamp(1., 1.283);
        self.paint.scale = animate(w, cx, "dpi-layout", scale, None, 190);
        self.paint.width = animate(w, cx, "pane-layout", width, None, 190);
        let p = self.paint;
        let t = self.page_fade.sample(w);
        let left = (82. + 156. * self.inset.sample(w)) * p.scale;
        let area = p.width - left - 22. * p.scale;
        let home = self.page == Page::Home;
        let page = self.page_content(w, cx);
        #[cfg(windows)]
        self.video.update(
            home && w.is_visible()
                && w.is_window_active()
                && !self.prefs.pause_video
                && !cx.reduce_motion()
                && !self.offline,
            w,
            cx,
        );
        let background = self.background(w);
        let scroll = self.scroll.entry(self.page).or_default();
        let main = div()
            .relative()
            .top(px((1. - t) * if self.next.is_some() { -8. } else { 8. }))
            .size_full()
            .opacity(t)
            .when(home, |r| r.overflow_hidden())
            .when(!home, |r| {
                r.pl(px(left))
                    .pr(px(22. * p.scale))
                    .pt(px(12. * p.scale))
                    .pb(px(18. * p.scale))
            })
            .id(("viewport", self.page as usize))
            .track_scroll(scroll)
            .when(!home, |r| r.overflow_y_scroll())
            .child(page.w_full().when(!home, |r| {
                r.max_w(px((area * 0.94).clamp(952. * p.scale, 1512. * p.scale)))
                    .mx_auto()
            }));
        let mut shell = div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(background)
            .child(main)
            .child(self.sidebar(w, cx));
        if let Some(d) = self.dialog {
            let fade = self.dialog_fade.sample(w);
            let dialog = self.popup(d, w, cx);
            shell = shell.child(
                center()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .opacity(fade)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(if d == Dialog::Account && !self.login.add {
                                transparent_black()
                            } else {
                                rgba(0x05091299).into()
                            })
                            .id("dismiss")
                            .on_click(act(cx, |s, _, _| s.close())),
                    )
                    .child(dialog),
            );
        }
        if self.menu.as_ref().is_some_and(Choices::closing_finished) {
            self.menu = None;
        }
        if let Some(menu) = &self.menu {
            shell = shell.child(menu.render(w, cx))
        }
        media::finish_frame(w, cx);
        col(0.)
            .size_full()
            .bg(p
                .bg
                .opacity(if self.prefs.material == 3 { 0.80 } else { 0.96 }))
            .text_color(p.fg)
            .font_family("Microsoft YaHei UI")
            .text_size(px(14. * p.scale))
            .line_height(px(20. * p.scale))
            .border_1()
            .border_color(p.border)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    if let Some(menu) = s.menu.as_mut() {
                        menu.dismiss()
                    } else {
                        s.close()
                    }
                    cx.notify()
                }
            }))
            .child(self.toolbar(w, cx))
            .child(shell.child(self.toasts(w, cx)))
    }
}
