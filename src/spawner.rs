//! Chooses which ornament comes next and enforces the drop cooldown.

pub struct Spawner {
    weights: Vec<u32>,
    total: u32,
    rng: fastrand::Rng,
    current: u8,
    next: u8,
    cooldown_left: f32,
    cooldown: f32,
}

impl Spawner {
    pub fn new(weights: &[u32], cooldown: f32, seed: u64) -> Self {
        let total = weights.iter().sum::<u32>().max(1);
        let mut s = Self {
            weights: weights.to_vec(),
            total,
            rng: fastrand::Rng::with_seed(seed),
            current: 0,
            next: 0,
            cooldown_left: 0.0,
            cooldown,
        };
        s.current = s.roll();
        s.next = s.roll();
        s
    }

    fn roll(&mut self) -> u8 {
        let mut pick = self.rng.u32(0..self.total);
        for (level, w) in self.weights.iter().enumerate() {
            if pick < *w {
                return level as u8;
            }
            pick -= *w;
        }
        0
    }

    /// The ornament waiting to be dropped.
    pub fn current(&self) -> u8 {
        self.current
    }

    /// The ornament shown in the "Next" preview.
    pub fn next(&self) -> u8 {
        self.next
    }

    pub fn ready(&self) -> bool {
        self.cooldown_left <= 0.0
    }

    pub fn cooldown_left(&self) -> f32 {
        self.cooldown_left.max(0.0)
    }

    pub fn tick(&mut self, dt: f32) {
        self.cooldown_left -= dt;
    }

    /// Takes the current ornament if the cooldown allows, advancing the queue.
    pub fn take(&mut self) -> Option<u8> {
        if !self.ready() {
            return None;
        }
        let level = self.current;
        self.current = self.next;
        self.next = self.roll();
        self.cooldown_left = self.cooldown;
        Some(level)
    }

    /// Used by the odds test.
    /// RNG state, for saving a run.
    pub fn rng_state(&self) -> u64 {
        self.rng.get_seed()
    }

    /// Puts back a saved spawner (levels are validated by the caller).
    pub fn restore(&mut self, current: u8, next: u8, cooldown_left: f32, rng_state: u64) {
        self.current = current;
        self.next = next;
        self.cooldown_left = cooldown_left;
        self.rng = fastrand::Rng::with_seed(rng_state);
    }

    pub fn sample(&mut self) -> u8 {
        self.roll()
    }
}
