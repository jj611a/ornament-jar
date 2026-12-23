//! Gameplay tuning that is not part of the theme.

/// Physics units per jar width. The jar is 10 x 15 units; ornaments are
/// 0.5 .. 2.35 units in radius, which suits Rapier's default tolerances.
pub const JAR_W: f32 = 10.0;
/// Jar height is 1.5 x the jar width.
pub const JAR_H: f32 = JAR_W * 1.5;

#[derive(Debug, Clone)]
pub struct GameConfig {
    /// Fixed physics step.
    pub dt: f32,
    pub gravity: f32,
    pub drop_cooldown: f32,
    /// Danger line distance below the jar top, as a fraction of jar height.
    pub danger_line_frac: f32,
    /// Ornaments younger than this never count as overflowing.
    pub overflow_min_age: f32,
    /// "Nearly still": speed below this (units/s).
    pub overflow_max_speed: f32,
    /// Accumulated overflow time that ends the run.
    pub overflow_limit: f32,
    /// How much faster the overflow timer drains than it fills when clear.
    pub overflow_decay: f32,
    /// Upward velocity added to a freshly merged ornament (units/s).
    pub merge_pop: f32,
    /// A merged ornament grows from the parents' radius to its own over this
    /// time, so it never appears overlapping its neighbours at full size.
    pub merge_grow_time: f32,
    /// Two equal ornaments merge when the gap between them is below this.
    pub merge_touch_slop: f32,
    pub restitution: f32,
    pub friction: f32,
    /// Spawn height above the jar top, units.
    pub spawn_above_top: f32,
    /// Off switch used by the performance test to keep 80 bodies alive.
    pub merging_enabled: bool,
    /// Velocity change (units/s, beyond gravity) in one step that counts as
    /// a landing, for the squash effect and the landing sound.
    pub impact_min: f32,
    /// A rewarded revive removes every ornament whose top is above this
    /// fraction of the jar height.
    pub revive_clear_from: f32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            dt: 1.0 / 60.0,
            gravity: 30.0,
            drop_cooldown: 0.45,
            danger_line_frac: 0.08,
            overflow_min_age: 1.2,
            overflow_max_speed: 0.6,
            overflow_limit: 2.0,
            overflow_decay: 1.0,
            merge_pop: 2.5,
            merge_grow_time: 0.10,
            merge_touch_slop: 0.05,
            restitution: 0.05,
            friction: 0.35,
            spawn_above_top: 1.2,
            merging_enabled: true,
            impact_min: 5.0,
            revive_clear_from: 0.5,
        }
    }
}

impl GameConfig {
    /// Danger line height in physics units (y-up, 0 = jar floor).
    pub fn danger_line_y(&self) -> f32 {
        JAR_H * (1.0 - self.danger_line_frac)
    }
}
