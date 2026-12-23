//! Game feel that does not touch physics: pooled particles and the squash an
//! ornament shows when it lands. Headless so the pooling is testable.

use std::collections::HashMap;

use crate::merge::OrnamentId;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Dot,
    Star,
    Ring,
}

#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: [f32; 3],
    pub shape: Shape,
    pub spin: f32,
}

impl Particle {
    /// 1 at birth, 0 at death.
    pub fn alpha(&self) -> f32 {
        (self.life / self.max_life).clamp(0.0, 1.0)
    }
}

/// A fixed pool: allocated once, never grows. When full, new particles
/// replace the oldest ones.
pub struct Particles {
    items: Vec<Particle>,
    cap: usize,
    next: usize,
}

impl Particles {
    pub fn new(cap: usize) -> Self {
        Self { items: Vec::with_capacity(cap), cap, next: 0 }
    }

    pub fn spawn(&mut self, p: Particle) {
        if self.items.len() < self.cap {
            self.items.push(p);
        } else {
            self.items[self.next] = p;
            self.next = (self.next + 1) % self.cap;
        }
    }

    /// A ring of particles flying out from (x, y), in physics units.
    #[allow(clippy::too_many_arguments)]
    pub fn burst(
        &mut self,
        rng: &mut fastrand::Rng,
        x: f32,
        y: f32,
        count: usize,
        speed: f32,
        size: f32,
        color: [f32; 3],
        shape: Shape,
    ) {
        for i in 0..count {
            let a = (i as f32 + rng.f32() * 0.8) / count as f32 * std::f32::consts::TAU;
            let s = speed * (0.55 + 0.45 * rng.f32());
            let life = 0.45 + 0.35 * rng.f32();
            self.spawn(Particle {
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s + speed * 0.25,
                life,
                max_life: life,
                size: size * (0.6 + 0.6 * rng.f32()),
                color,
                shape,
                spin: (rng.f32() - 0.5) * 12.0,
            });
        }
    }

    pub fn update(&mut self, dt: f32, gravity: f32) {
        let drag = (-2.2 * dt).exp();
        let mut i = 0;
        while i < self.items.len() {
            let p = &mut self.items[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.items.swap_remove(i);
                if self.next > self.items.len() {
                    self.next = 0;
                }
                continue;
            }
            p.vx *= drag;
            p.vy = p.vy * drag - gravity * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            i += 1;
        }
        if self.items.len() < self.cap {
            self.next = 0;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Particle> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.items.capacity()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.next = 0;
    }
}

/// Squash-and-stretch after a landing: a damped wobble lasting `DURATION`.
#[derive(Default)]
pub struct Squash {
    active: HashMap<OrnamentId, (f32, f32)>, // (age, strength)
}

impl Squash {
    pub const DURATION: f32 = 0.32;

    pub fn hit(&mut self, id: OrnamentId, strength: f32) {
        self.active.insert(id, (0.0, strength.clamp(0.0, 1.0)));
    }

    pub fn update(&mut self, dt: f32) {
        self.active.retain(|_, (age, _)| {
            *age += dt;
            *age < Self::DURATION
        });
    }

    /// (horizontal, vertical) scale; (1, 1) when not squashing.
    pub fn scale(&self, id: OrnamentId) -> (f32, f32) {
        match self.active.get(&id) {
            None => (1.0, 1.0),
            Some((age, strength)) => {
                let t = age / Self::DURATION;
                let k = 0.22 * (0.35 + 0.65 * strength) * (1.0 - t) * (t * std::f32::consts::TAU * 1.5).cos();
                (1.0 + k, 1.0 - k)
            }
        }
    }

    pub fn clear(&mut self) {
        self.active.clear();
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }
}
