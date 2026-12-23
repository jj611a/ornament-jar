//! Score keeping, plus the displayed value that counts up towards it.

use crate::ornaments::OrnamentTable;

#[derive(Debug, Clone, Default)]
pub struct Score {
    total: u64,
    displayed: f64,
    max_level: u8,
}

impl Score {
    pub fn new() -> Self {
        Self::default()
    }

    /// A score restored from a save; the display starts at the total.
    pub fn restored(total: u64, max_level: u8) -> Self {
        Self { total, displayed: total as f64, max_level }
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn max_level(&self) -> u8 {
        self.max_level
    }

    /// Records the creation of an ornament of `level` (dropped or merged).
    pub fn note_level(&mut self, level: u8) {
        self.max_level = self.max_level.max(level);
    }

    /// Two ornaments of `from_level` merged. Returns the points awarded.
    pub fn on_merge(&mut self, table: &OrnamentTable, from_level: u8) -> u32 {
        let pts = if from_level >= table.max_level() {
            table.top_merge_bonus
        } else {
            let created = from_level + 1;
            self.note_level(created);
            table.def(created).points
        };
        self.total += pts as u64;
        pts
    }

    /// The number the HUD shows; it eases towards the real total.
    pub fn displayed(&self) -> u64 {
        self.displayed.round() as u64
    }

    pub fn tick_display(&mut self, dt: f32) {
        let target = self.total as f64;
        let gap = target - self.displayed;
        if gap.abs() < 0.5 {
            self.displayed = target;
        } else {
            // Close ~90% of the gap in a quarter second, at least 30 pts/s.
            let step = (gap * (1.0 - (-9.0 * dt as f64).exp())).abs().max(30.0 * dt as f64);
            self.displayed += step.min(gap.abs()) * gap.signum();
        }
    }
}
