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
