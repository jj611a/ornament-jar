//! Decides when the jar has overflowed.
//!
//! An ornament is overflowing when it is older than `min_age`, its top is
//! above the danger line and it is nearly still. While any ornament is
//! overflowing the timer fills; when none is, it drains (at `decay` x the
//! fill rate). The run ends when the timer reaches `limit`.

use crate::config::GameConfig;

#[derive(Debug, Clone, Copy)]
pub struct OrnamentSnapshot {
    pub age: f32,
    /// y of the ornament's top edge, physics units, y-up.
    pub top_y: f32,
    pub speed: f32,
}

#[derive(Debug, Clone)]
pub struct OverflowMonitor {
    line_y: f32,
    min_age: f32,
    max_speed: f32,
    limit: f32,
    decay: f32,
    timer: f32,
    overflowing_now: bool,
}

impl OverflowMonitor {
    pub fn new(cfg: &GameConfig) -> Self {
        Self {
            line_y: cfg.danger_line_y(),
            min_age: cfg.overflow_min_age,
            max_speed: cfg.overflow_max_speed,
            limit: cfg.overflow_limit,
            decay: cfg.overflow_decay,
            timer: 0.0,
            overflowing_now: false,
        }
    }

    pub fn is_overflowing(&self, o: &OrnamentSnapshot) -> bool {
        o.age > self.min_age && o.top_y > self.line_y && o.speed < self.max_speed
    }

    /// Feeds one physics step. Returns true when the run must end.
    pub fn update<I: IntoIterator<Item = OrnamentSnapshot>>(&mut self, dt: f32, ornaments: I) -> bool {
        self.overflowing_now = ornaments.into_iter().any(|o| self.is_overflowing(&o));
        if self.overflowing_now {
            self.timer += dt;
        } else {
            self.timer = (self.timer - dt * self.decay).max(0.0);
        }
        // Small epsilon so 120 steps of 1/60 s reliably reach 2.0 s.
        self.timer + 1e-4 >= self.limit
    }

    pub fn timer(&self) -> f32 {
        self.timer
    }

    /// Restores a saved timer.
    pub fn set_timer(&mut self, t: f32) {
        self.timer = t.clamp(0.0, self.limit);
    }

    pub fn reset(&mut self) {
        self.timer = 0.0;
        self.overflowing_now = false;
    }

    /// 0..1, for the warning flash.
    pub fn danger(&self) -> f32 {
        (self.timer / self.limit).clamp(0.0, 1.0)
    }

    pub fn overflowing_now(&self) -> bool {
        self.overflowing_now
    }

    pub fn line_y(&self) -> f32 {
        self.line_y
    }
}
