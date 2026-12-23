//! Shared visual language, measured at the Vue baseline of 1150 × 682 DIPs.
use super::*;

pub type Button = Stateful<Div>;
pub struct Section {
    pub id: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    pub expanded: bool,
}
pub fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).min_w_0()
}
pub fn col(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).min_w_0()
}
pub fn center() -> Div {
    row(0.).justify_center()
}
pub fn space() -> Div {
    div().flex_1()
}
pub fn text(s: impl Into<SharedString>, n: f32) -> Div {
    div()
        .text_size(px(n))
        .line_height(px(n * 1.4))
        .child(s.into())
}
pub fn strong(s: impl Into<SharedString>, n: f32) -> Div {
    text(s, n).font_weight(FontWeight::BOLD)
}
pub fn picture(path: impl Into<ImageSource>, n: f32) -> Img {
    img(path)
        .size(px(n))
        .flex_none()
        .object_fit(ObjectFit::Contain)
}
pub fn navpic(name: &str, n: f32) -> Img {
    picture(format!("navigation/{name}.png"), n)
}
pub fn glyph(name: &str, n: f32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .text_color(rgb(0x9caabe))
        .size(px(n))
        .flex_none()
}
pub fn act<F: Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static>(
    cx: &Context<Shell>,
    action: F,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<F> {
    let weak = cx.weak_entity();
    move |_, w, app| {
        let _ = weak.update(app, |s, c| {
            c.stop_propagation();
            action(s, w, c);
            c.notify();
        });
    }
}
#[derive(Copy, Clone)]
pub struct Paint {
    pub scale: f32,
    pub width: f32,
    pub light: bool,
    pub bg: Hsla,
    pub surface: Hsla,
    pub glass: Hsla,
    pub pop: Hsla,
    pub inset: Hsla,
    pub hover: Hsla,
    pub line: Hsla,
    pub border: Hsla,
    pub fg: Hsla,
    pub sub: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub on_accent: Hsla,
    pub tint: Hsla,
    pub outline: Hsla,
    pub ok: Hsla,
    pub warn: Hsla,
    pub danger: Hsla,
}
impl Paint {
    pub fn new(light: bool) -> Self {
        let c = |a, b| Hsla::from(rgb(if light { b } else { a }));
        let a = |x, y| Hsla::from(rgba(if light { y } else { x }));
        Self {
            light,
            scale: 1.,
            width: 1150.,
            bg: c(0x11151f, 0xeef2f8),
            surface: a(0x141824dc, 0xfcfdffdf),
            glass: a(0x10141ed8, 0xf8faffdc),
            pop: c(0x1b202e, 0xfafbff),
            inset: a(0xffffff0f, 0x0f172a0d),
            hover: a(0xffffff21, 0x0f172a18),
            line: a(0xffffff14, 0x0f172a14),
            border: a(0xffffff24, 0x0f172a21),
            fg: c(0xf3f5f8, 0x141821),
            sub: c(0xcdd3de, 0x373f4d),
            muted: c(0xaeb6c4, 0x505868),
            accent: c(0x48aedc, 0x1d86bd),
            accent_text: c(0x63c2ec, 0x0d75a8),
            on_accent: c(0x0e1720, 0xffffff),
            tint: a(0x48aedc2e, 0x1d86bd21),
            outline: a(0x48aedc70, 0x1d86bd57),
            ok: c(0x71cc6a, 0x1d7a36),
            warn: c(0xe2b354, 0x946008),
            danger: c(0xe86868, 0xc62828),
        }
    }
    pub fn note(self, s: impl Into<SharedString>) -> Div {
        text(s, 12. * self.scale).text_color(self.sub)
    }
    pub fn hint(self, s: impl Into<SharedString>) -> Div {
        text(s, 11. * self.scale).text_color(self.muted)
    }
    pub fn panel(self) -> Div {
        col(0.)
            .rounded(px(19. * self.scale))
            .bg(self.surface)
            .border_1()
            .border_color(self.line)
            .overflow_hidden()
            .flex_none()
    }
    pub fn card(self) -> Div {
        self.panel()
            .gap(px(10. * self.scale))
            .p(px(12. * self.scale))
    }
    pub fn inset(self) -> Div {
        col(5.)
            .rounded(px(7.))
            .p(px(10.))
            .bg(self.inset)
            .border_1()
            .border_color(self.line)
    }
    pub fn badge(self, label: impl Into<SharedString>, color: Hsla) -> Div {
        text(label, 11.)
            .text_color(color)
            .bg(color.opacity(0.14))
            .rounded_full()
            .px(px(8.))
            .py(px(2.))
            .flex_none()
    }
    pub fn icon(self, id: impl Into<ElementId>, name: &str, n: f32) -> Button {
        center()
            .id(id)
            .size(px(n))
            .flex_none()
            .rounded(px(6.))
            .cursor_pointer()
            .text_color(self.sub)
            .relative()
            .child(HoverTint(self.hover, 6.))
            .active(move |el| el.bg(self.tint))
            .child(glyph(name, n.min(32.) * 0.5).text_color(self.sub))
    }
    pub fn button(self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        self.base(id, false).child(label.into())
    }
    pub fn base(self, id: impl Into<ElementId>, primary: bool) -> Button {
        center()
            .id(id)
            .flex_none()
            .h(px(33.))
            .gap(px(6.))
            .px(px(12.))
            .rounded(px(6.))
            .bg(if primary { self.accent } else { self.inset })
            .border_1()
            .border_color(if primary { self.outline } else { self.border })
            .text_color(if primary { self.on_accent } else { self.fg })
            .text_size(px(13.))
            .whitespace_nowrap()
            .cursor_pointer()
            .when(primary, |b| b.font_weight(FontWeight::SEMIBOLD))
            .relative()
            .child(HoverTint(
                if primary {
                    white().opacity(0.16)
                } else {
                    self.hover
                },
                6.,
            ))
            .active(|el| el.opacity(0.72))
    }
    pub fn primary(self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        self.base(id, true).child(label.into())
    }
    pub fn small(self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        self.button(id, label)
            .h(px(26.))
            .px(px(9.))
            .text_size(px(12.))
    }
    pub fn chip(
        self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
    ) -> Button {
        self.small(id, label)
            .h(px(28.))
            .rounded_full()
            .px(px(11.))
            .when(active, |x| {
                x.bg(self.tint)
                    .text_color(self.accent_text)
                    .border_color(self.outline)
            })
    }
    pub fn bar(self, id: impl Into<ElementId>, ratio: f32, color: Hsla) -> Div {
        div()
            .w_full()
            .h(px(5.))
            .rounded_full()
            .bg(self.hover)
            .overflow_hidden()
            .relative()
            .child(GrowingBar {
                id: id.into(),
                ratio,
                color,
                round: 20.,
            })
    }
    pub fn field(
        self,
        icon: &str,
        title: impl Into<SharedString>,
        desc: impl Into<SharedString>,
        control: impl IntoElement,
    ) -> Div {
        let desc = desc.into();
        row(12. * self.scale)
            .w_full()
            .min_h(px(65. * self.scale))
            .flex_none()
            .px(px(16. * self.scale))
            .py(px(10. * self.scale))
            .border_b_1()
            .border_color(self.line)
            .when(!icon.is_empty(), |r| {
                r.child(
                    center()
                        .size(px(32.))
                        .rounded(px(8.))
                        .flex_none()
                        .bg(self.inset)
                        .text_color(self.accent_text)
                        .child(glyph(icon, 18.).text_color(self.accent_text)),
                )
            })
            .child(
                col(3.)
                    .flex_1()
                    .child(text(title, 14. * self.scale))
                    .when(!desc.is_empty(), |c| c.child(self.note(desc))),
            )
            .child(control)
    }
    pub fn header(
        self,
        icon: &str,
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
        actions: impl IntoElement,
    ) -> Div {
        row(10.)
            .w_full()
            .min_h(px(43.))
            .flex_none()
            .when(!icon.is_empty(), |r| {
                r.child(
                    center()
                        .size(px(41.))
                        .rounded(px(12.))
                        .bg(self.surface)
                        .border_1()
                        .border_color(self.line)
                        .child(navpic(icon, 24.)),
                )
            })
            .child(
                col(0.)
                    .flex_1()
                    .child(strong(title, 20. * self.scale).line_height(px(25. * self.scale)))
                    .child(self.note(subtitle)),
            )
            .child(actions)
    }
    pub fn empty(self, title: &str, desc: &str) -> Div {
        self.card()
            .min_h(px(184.))
            .justify_center()
            .items_center()
            .text_color(self.sub)
            .child(glyph("inbox", 32.).text_color(self.muted))
            .child(strong(title.to_owned(), 15.))
            .child(self.note(desc.to_owned()))
    }
    pub fn segments(
        self,
        id: &'static str,
        labels: &[&str],
        selected: usize,
        cx: &Context<Shell>,
        f: impl Fn(&mut Shell, usize, &mut Context<Shell>) + 'static,
    ) -> Div {
        let f = std::rc::Rc::new(f);
        let widths: Vec<f32> = labels
            .iter()
            .map(|v| {
                v.chars()
                    .map(|c| if c.is_ascii() { 7.5 } else { 13.5 })
                    .sum::<f32>()
                    + 25.
            })
            .collect();
        let left = 3. + widths.iter().take(selected).map(|w| w + 1.).sum::<f32>();
        let mut r = row(1.)
            .relative()
            .flex_none()
            .rounded(px(10.))
            .border_1()
            .border_color(self.line)
            .bg(self.inset)
            .p(px(3.))
            .child(Indicator {
                id,
                x: left,
                width: widths.get(selected).copied().unwrap_or_default(),
                color: if self.light {
                    white()
                } else {
                    rgb(0x293042).into()
                },
            });
        for (i, label) in labels.iter().enumerate() {
            let f = f.clone();
            r = r.child(
                center()
                    .id((id, i))
                    .h(px(28.))
                    .w(px(widths[i]))
                    .whitespace_nowrap()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(self.sub)
                    .relative()
                    .child(HoverTint(self.hover, 6.))
                    .when(i == selected, |b| {
                        b.text_color(self.fg).font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(TabCaption {
                        text: label.to_string(),
                        active: i == selected,
                        normal: self.sub,
                        selected: self.fg,
                    })
                    .on_click(act(cx, move |s, _, cx| f(s, i, cx))),
            );
        }
        r
    }
}

use gpui_component::switch::Switch;
use std::rc::Rc;

type Pick = Rc<dyn Fn(&mut Shell, usize, &mut Window, &mut Context<Shell>)>;
pub struct Choices {
    labels: Vec<String>,
    selected: usize,
    position: Point<Pixels>,
    pick: Pick,
    fade: Tween,
}
impl Choices {
    pub fn closing_finished(&self) -> bool {
        !self.fade.target() && self.fade.done()
    }
    pub fn dismiss(&mut self) {
        self.fade.go(0., 120)
    }
    pub fn render(&self, w: &Window, cx: &Context<Shell>) -> Div {
        let t = self.fade.sample(w);
        let mut menu = col(2.)
            .id("choices-scroll")
            .p(px(5.))
            .min_w(px(160.))
            .max_w(px(450.))
            .max_h(px(340.))
            .overflow_y_scroll()
            .rounded(px(12.))
            .occlude()
            .shadow_lg()
            .opacity(t);
        let style = gpui_component::Theme::global(cx);
        let paint = Paint::new(style.mode == ThemeMode::Light);
        menu = menu.bg(paint.pop).border_1().border_color(paint.border);
        for (i, label) in self.labels.iter().enumerate() {
            let f = self.pick.clone();
            menu = menu.child(
                row(8.)
                    .id(("option", i))
                    .flex_none()
                    .px(px(11.))
                    .h(px(32.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .rounded(px(6.))
                    .when(i == self.selected, |b| {
                        b.bg(paint.tint).text_color(paint.accent_text)
                    })
                    .relative()
                    .child(HoverTint(paint.hover, 6.))
                    .child(label.clone())
                    .child(space())
                    .when(i == self.selected, |r| {
                        r.child(glyph("check", 13.).text_color(paint.accent_text))
                    })
                    .on_click(act(cx, move |s, w, cx| {
                        if let Some(menu) = s.menu.as_mut() {
                            menu.dismiss()
                        }
                        f(s, i, w, cx)
                    })),
            );
        }
        div()
            .absolute()
            .inset_0()
            .occlude()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .id("menu-shield")
                    .on_click(act(cx, |s, _, _| {
                        if let Some(menu) = s.menu.as_mut() {
                            menu.dismiss()
                        }
                    })),
            )
            .child(
                anchored()
                    .position(self.position)
                    .offset(point(px(0.), px((1. - t) * 7.)))
                    .snap_to_window_with_margin(px(10.))
                    .child(menu),
            )
    }
}
impl Shell {
    pub fn select(
        &self,
        id: impl Into<ElementId>,
        labels: &[&str],
        selected: usize,
        cx: &Context<Self>,
        f: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let p = self.paint;
        let caption = labels.get(selected).copied().unwrap_or("").to_owned();
        let labels: Vec<_> = labels.iter().map(|s| s.to_string()).collect();
        let pick: Pick = Rc::new(f);
        p.button(id, caption)
            .gap(px(12.))
            .child(
                glyph("chevron-down", 13.).text_color(if selected == usize::MAX {
                    p.on_accent
                } else {
                    p.sub
                }),
            )
            .on_click(act(cx, move |s, w, _| {
                let mut fade = Tween::fixed(0.);
                fade.go(1., 140);
                s.menu = Some(Choices {
                    labels: labels.clone(),
                    selected,
                    position: w.mouse_position(),
                    pick: pick.clone(),
                    fade,
                });
            }))
    }
    pub fn toggle(
        &self,
        id: impl Into<ElementId>,
        checked: bool,
        cx: &Context<Self>,
        f: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
    ) -> Switch {
        let weak = cx.weak_entity();
        Switch::new(id)
            .checked(checked)
            .color(self.paint.accent)
            .on_change(move |value, _, cx| {
                let _ = weak.update(cx, |s, cx| {
                    f(s, *value, cx);
                    cx.notify()
                });
            })
    }
    pub fn expander(
        &self,
        section: Section,
        description: impl Into<SharedString>,
        body: Div,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let Section {
            id,
            icon,
            title,
            expanded: default,
        } = section;
        let p = self.paint;
        let tween = self
            .sections
            .get(id)
            .copied()
            .unwrap_or(Tween::fixed(if default { 1. } else { 0. }));
        let t = tween.sample(w);
        let title = p
            .field(
                icon,
                title.to_owned(),
                description,
                glyph("chevron-down", 14.)
                    .text_color(p.sub)
                    .with_transformation(Transformation::rotate(radians(t * std::f32::consts::PI))),
            )
            .id(id)
            .cursor_pointer()
            .relative()
            .child(HoverTint(p.inset, 10.))
            .on_click(act(cx, move |s, _, _| {
                let tween = s.sections.entry(id).or_insert(tween);
                tween.go(if tween.target() { 0. } else { 1. }, 260);
            }));
        p.panel().child(title).when(t > 0., |panel| {
            panel.child(
                body.bg(p.inset)
                    .opacity(t)
                    .when(t < 1., |b| b.max_h(px(680. * t)).overflow_hidden()),
            )
        })
    }
    pub fn cancel(&self, cx: &Context<Self>) -> Button {
        self.paint
            .button("cancel", "取消")
            .on_click(act(cx, |s, _, _| s.close()))
    }
    pub fn confirm(
        &self,
        title: &str,
        description: &str,
        ok: &str,
        cx: &Context<Self>,
        done: impl Fn(&mut Shell, &mut Context<Shell>) + 'static,
    ) -> Div {
        let buttons = row(8.).child(self.cancel(cx)).child(
            self.paint
                .primary("accept", ok.to_owned())
                .on_click(act(cx, move |s, _, cx| {
                    s.close();
                    done(s, cx)
                })),
        );
        self.modal(
            title.to_owned(),
            500.,
            text(description.to_owned(), 14.).line_height(px(23.)),
            buttons,
            cx,
        )
    }
    pub fn browse(&mut self, url: &str, cx: &mut Context<Self>) {
        if let Err(e) = crate::backend::features::app::AppService::open_external(url) {
            self.toast(e.to_string(), cx)
        }
    }
    pub fn search(
        &mut self,
        id: &'static str,
        hint: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.paint;
        div().w(px(280. * p.scale)).child(
            self.input(id, hint, "", false, w, cx)
                .prefix(glyph("search", 14.).text_color(p.sub))
                .cleanable(true),
        )
    }
    pub fn stagger(&self, i: usize, w: &Window) -> Div {
        let ms = self.page_since.elapsed().as_millis() as f32;
        let t = ((ms - 100. * i.min(4) as f32) / 300.).clamp(0., 1.);
        if t < 1. {
            w.request_animation_frame()
        }
        let y = (1. - t).powi(3);
        div().relative().top(px(12. * y)).opacity(1. - y)
    }
}
pub fn size_string(bytes: u64) -> String {
    if bytes == 0 {
        "0 KB".into()
    } else if bytes < 1048576 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else if bytes < 1073741824 {
        format!("{:.2} MB", bytes as f64 / 1048576.)
    } else {
        format!("{:.2} GB", bytes as f64 / 1073741824.)
    }
}
pub fn sweep(p: Paint, id: impl Into<ElementId>) -> Div {
    div()
        .relative()
        .h(px(4.))
        .w_full()
        .rounded_full()
        .overflow_hidden()
        .bg(p.inset)
        .child(BarSweep(id.into()))
}

// Indeterminate progress bars keep their blue band independently of card styling.
#[derive(IntoElement)]
struct BarSweep(ElementId);
impl RenderOnce for BarSweep {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let layer = div().absolute().inset_0().overflow_hidden();
        if cx.reduce_motion() {
            return layer.bg(rgba(0x69c9f111));
        }
        layer.child(
            div()
                .absolute()
                .top_0()
                .size_full()
                .child(img("loading.svg").size_full().object_fit(ObjectFit::Fill))
                .with_animation(
                    self.0,
                    Animation::new(Duration::from_millis(1400)).repeat(),
                    |band, t| band.left(relative(-1. + 2. * t)),
                ),
        )
    }
}
