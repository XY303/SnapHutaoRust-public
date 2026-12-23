use gpui::Window;
use std::time::{Duration, Instant};

/// A reversible scalar tween. Reversing mid-flight starts at the current value.
#[derive(Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}
impl Tween {
    pub fn fixed(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            start: Instant::now(),
            duration: Duration::ZERO,
        }
    }
    pub fn go(&mut self, to: f32, ms: u64) {
        if self.to == to {
            return;
        }
        *self = Self {
            from: self.value(),
            to,
            start: Instant::now(),
            duration: Duration::from_millis(ms),
        };
    }
    pub fn value(self) -> f32 {
        if self.done() {
            return self.to;
        }
        let t = (self.start.elapsed().as_secs_f32() / self.duration.as_secs_f32()).min(1.);
        self.from + (self.to - self.from) * (1. - (1. - t).powi(3))
    }
    pub fn done(self) -> bool {
        self.start.elapsed() >= self.duration
    }
    pub fn sample(self, window: &Window) -> f32 {
        if !self.done() {
            window.request_animation_frame()
        }
        self.value()
    }
    pub fn finish(&mut self) {
        *self = Self::fixed(self.to)
    }
    pub fn target(self) -> bool {
        self.to > 0.5
    }
}

/// Pinned and temporary expansion share geometry but use separate timers.
pub struct Reveal {
    pub progress: Tween,
    pub inside: bool,
    pub temporary: bool,
    pub generation: u64,
    pub collapsed_at: Option<Instant>,
}
impl Reveal {
    pub fn new(open: bool) -> Self {
        Self {
            progress: Tween::fixed(if open { 1. } else { 0. }),
            inside: false,
            temporary: false,
            generation: 0,
            collapsed_at: None,
        }
    }
    pub fn pin(&mut self, open: bool) {
        self.generation += 1;
        self.temporary = false;
        self.collapsed_at = None;
        self.progress.go(if open { 1. } else { 0. }, 260);
    }
    pub fn schedule(&mut self, inside: bool, clicked: bool) -> (u64, u64) {
        self.inside = inside;
        self.generation += 1;
        let ms = if !inside {
            300
        } else if clicked {
            3000
        } else if self
            .collapsed_at
            .is_some_and(|t| t.elapsed().as_millis() < 1500)
        {
            0
        } else {
            1000
        };
        (self.generation, ms)
    }
    pub fn apply(&mut self, generation: u64) {
        if generation != self.generation || self.temporary == self.inside {
            return;
        }
        self.temporary = self.inside;
        if !self.inside {
            self.collapsed_at = Some(Instant::now())
        }
        self.progress.go(if self.inside { 1. } else { 0. }, 250);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn reveal_cancels_and_reenters() {
        let mut r = Reveal::new(false);
        let (old, t) = r.schedule(true, false);
        assert_eq!(t, 1000);
        let (id, t) = r.schedule(true, true);
        assert_eq!(t, 3000);
        r.apply(old);
        assert!(!r.temporary);
        r.apply(id);
        assert!(r.temporary);
        let (id, t) = r.schedule(false, false);
        assert_eq!(t, 300);
        r.apply(id);
        assert!(!r.temporary);
        assert_eq!(r.schedule(true, false).1, 0);
        r.pin(true);
        r.apply(id);
        assert!(r.progress.target());
    }
    #[::core::prelude::v1::test]
    fn zero_length_animation_settles() {
        let mut a = Tween::fixed(0.);
        a.go(1., 0);
        assert_eq!(a.value(), 1.);
    }
}
use gpui::{
    App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, div, px, relative,
};

/// An absolute tint inside a keyed button. It never takes focus or swallows the button click.
/// Each view owns its own tween, so virtual rows can disappear without leaving animation tasks.
#[derive(IntoElement)]
pub struct HoverTint(pub Hsla, pub f32);
impl RenderOnce for HoverTint {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let opacity = w.use_keyed_state("hover-strength", cx, |_, _| Tween::fixed(0.));
        let t = opacity.read(cx).sample(w);
        let time = if cx.reduce_motion() { 0 } else { 150 };
        div()
            .absolute()
            .inset_0()
            .rounded(px(self.1))
            .bg(self.0.opacity(t))
            .id("surface-hover")
            .on_hover(move |inside, w, cx| {
                opacity.update(cx, |opacity, _| {
                    opacity.go(if *inside { 1. } else { 0. }, time)
                });
                w.refresh()
            })
    }
}

/// Retarget the indicator from its current geometry even when tabs change rapidly.
#[derive(IntoElement)]
pub struct Indicator {
    pub id: &'static str,
    pub x: f32,
    pub width: f32,
    pub color: Hsla,
}
impl RenderOnce for Indicator {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let pos = w.use_keyed_state(format!("{}-slide", self.id), cx, |_, _| {
            (Tween::fixed(self.x), Tween::fixed(self.width))
        });
        let ms = if cx.reduce_motion() { 0 } else { 230 };
        let (x, width) = pos.update(cx, |pair, _| {
            pair.0.go(self.x, ms);
            pair.1.go(self.width, ms);
            (pair.0.sample(w), pair.1.sample(w))
        });
        div()
            .absolute()
            .top(px(3.))
            .left(px(x))
            .h(px(28.))
            .w(px(width))
            .rounded(px(6.))
            .bg(self.color)
            .shadow_sm()
    }
}

#[derive(IntoElement)]
pub struct GrowingBar {
    pub id: ElementId,
    pub ratio: f32,
    pub color: Hsla,
    pub round: f32,
}
impl RenderOnce for GrowingBar {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = w.use_keyed_state(self.id, cx, |_, _| Tween::fixed(0.));
        let ms = if cx.reduce_motion() { 0 } else { 320 };
        let ratio = state.update(cx, |value, _| {
            value.go(self.ratio.clamp(0., 1.), ms);
            value.sample(w)
        });
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(relative(ratio))
            .bg(self.color)
            .rounded(px(self.round))
    }
}
pub fn switched(old: &str, new: &str, n: f32, t: f32, color: Hsla) -> Div {
    let layer = |name: &str, amount: f32| {
        let scale = 0.72 + 0.28 * amount;
        super::center().absolute().inset_0().opacity(amount).child(
            super::glyph(name, n)
                .text_color(color)
                .with_transformation(gpui::Transformation::scale(gpui::size(scale, scale))),
        )
    };
    super::center()
        .relative()
        .size(px(n))
        .child(layer(old, 1. - t))
        .child(layer(new, t))
}
/// A keyed scalar for changes to a control's measured value. With reduced motion,
/// jump directly to the target without scheduling a continuous frame loop.
pub fn animate(
    w: &mut Window,
    cx: &mut App,
    key: impl Into<ElementId>,
    target: f32,
    initial: Option<f32>,
    ms: u64,
) -> f32 {
    let state = w.use_keyed_state(key, cx, |_, _| Tween::fixed(initial.unwrap_or(target)));
    let ms = if cx.reduce_motion() { 0 } else { ms };
    state.update(cx, |t, _| {
        t.go(target, ms);
        t.sample(w)
    })
}
/// Text and selection move together when the tab changes.
#[derive(IntoElement)]
pub struct TabCaption {
    pub text: String,
    pub active: bool,
    pub normal: Hsla,
    pub selected: Hsla,
}
impl RenderOnce for TabCaption {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = animate(
            w,
            cx,
            "selection-color",
            if self.active { 1. } else { 0. },
            None,
            160,
        );
        super::text(self.text, 13.).text_color(self.normal.blend(self.selected.opacity(t)))
    }
}
/// Each mounted loading surface owns its clock. Removing the surface also
/// drops GPUI's animation state, so a later request starts at the leading edge.
#[derive(IntoElement)]
pub struct Shimmer {
    id: ElementId,
    bright: bool,
}
pub fn shimmer(id: impl Into<ElementId>) -> Shimmer {
    Shimmer {
        id: id.into(),
        bright: false,
    }
}
impl Shimmer {
    pub fn bright(mut self) -> Self {
        self.bright = true;
        self
    }
}
impl RenderOnce for Shimmer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui::{
            Animation, AnimationExt, linear_color_stop, linear_gradient, transparent_black, white,
        };
        let layer = div().absolute().inset_0().overflow_hidden();
        if cx.reduce_motion() {
            return layer;
        }
        let peak = if self.bright { 0.32 } else { 0.11 };
        layer.child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(relative(0.65))
                .bg(linear_gradient(
                    105.,
                    linear_color_stop(transparent_black(), 0.),
                    linear_color_stop(white().opacity(peak), 1.),
                ))
                .with_animation(
                    self.id,
                    Animation::new(Duration::from_millis(1350)).repeat(),
                    |band, t| band.left(relative(-0.65 + 1.65 * t)),
                ),
        )
    }
}
