//! One run of the game: ties the jar, spawner, merge resolver, score and
//! overflow monitor together. Headless: the renderer only reads from it and
//! feeds it input, so everything here is covered by `cargo test`.

use std::collections::{BTreeMap, HashSet};

use rapier2d::prelude::*;

use crate::config::{GameConfig, JAR_H, JAR_W};
use crate::jar::{BodySlot, Jar};
use crate::merge::{Candidate, MergePlan, MergeResolver, OrnamentId};
use crate::ornaments::OrnamentTable;
use crate::overflow::{OrnamentSnapshot, OverflowMonitor};
use crate::save::{RunSave, SaveError, SavedOrnament, table_id};
use crate::score::Score;
use crate::spawner::Spawner;
use crate::state::{GameState, StateEvent};

#[derive(Debug, Clone, PartialEq)]
pub enum GameEvent {
    Dropped { level: u8, x: f32 },
    /// Two ornaments of `level - 1` became one of `level`.
    Merged { level: u8, x: f32, y: f32, points: u32 },
    /// Two top-level ornaments merged and vanished.
    TopMerge { x: f32, y: f32, points: u32 },
    GameOver { score: u64, max_level: u8, duration: f32 },
    /// An ornament hit something hard enough to squash; `strength` is 0..1.
    Landed { id: OrnamentId, x: f32, y: f32, strength: f32 },
    /// The revive took this ornament out of the jar (no points).
    Cleared { level: u8, x: f32, y: f32 },
    /// The run carries on after a rewarded revive.
    Revived { removed: usize },
}

struct Ornament {
    level: u8,
    slot: BodySlot,
    born: f32,
    radius: f32,
    target_radius: f32,
    grow_rate: f32,
    locked: bool,
    prev_vel: Vector,
    last_impact: f32,
}

/// What the renderer needs to draw one ornament.
#[derive(Debug, Clone, Copy)]
pub struct OrnamentView {
    pub id: OrnamentId,
    pub level: u8,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub radius: f32,
}

pub struct Game {
    pub cfg: GameConfig,
    pub table: OrnamentTable,
    jar: Jar,
    spawner: Spawner,
    resolver: MergeResolver,
    pub score: Score,
    overflow: OverflowMonitor,
    state: GameState,
    ornaments: BTreeMap<OrnamentId, Ornament>,
    next_id: OrnamentId,
    time: f32,
    accumulator: f32,
    aim_x: f32,
    events: Vec<GameEvent>,
    merges_total: u32,
    /// The one rewarded revive of this run has been used.
    revive_used: bool,
    // scratch buffers reused every step
    plans: Vec<MergePlan>,
    locked: HashSet<OrnamentId>,
    candidates: Vec<Candidate>,
}

impl Game {
    pub fn new(table: OrnamentTable, cfg: GameConfig, seed: u64) -> Self {
        let spawner = Spawner::new(&table.spawn_weights, cfg.drop_cooldown, seed);
        Self {
            jar: Jar::new(&cfg),
            overflow: OverflowMonitor::new(&cfg),
            spawner,
            resolver: MergeResolver::new(),
            score: Score::new(),
            state: GameState::Playing,
            ornaments: BTreeMap::new(),
            next_id: 0,
            time: 0.0,
            accumulator: 0.0,
            aim_x: JAR_W / 2.0,
            events: Vec::new(),
            merges_total: 0,
            revive_used: false,
            plans: Vec::new(),
            locked: HashSet::new(),
            candidates: Vec::new(),
            table,
            cfg,
        }
    }

    // ---- input -----------------------------------------------------------

    /// Aims the next drop. `x` is in physics units and is clamped so the
    /// current ornament fits inside the jar.
    pub fn aim(&mut self, x: f32) {
        let r = self.radius_of(self.spawner.current());
        self.aim_x = x.clamp(r, JAR_W - r);
    }

    pub fn aim_x(&self) -> f32 {
        self.aim_x
    }

    /// Drops the current ornament at the aim position, if allowed.
    pub fn drop_current(&mut self) -> bool {
        if !self.state.accepts_input() {
            return false;
        }
        let Some(level) = self.spawner.take() else {
            return false;
        };
        let x = self.aim_x.clamp(self.radius_of(level), JAR_W - self.radius_of(level));
        let y = self.spawn_y(level);
        self.spawn(level, x, y, 0.0, 0.0);
        self.events.push(GameEvent::Dropped { level, x });
        // Re-clamp the aim for the new current ornament.
        self.aim(self.aim_x);
        true
    }

    pub fn restart(&mut self) {
        if let Some(s) = self.state.on(StateEvent::Restart) {
            let ids: Vec<_> = self.ornaments.keys().copied().collect();
            for id in ids {
                self.remove(id);
            }
            self.score = Score::new();
            self.overflow.reset();
            self.time = 0.0;
            self.accumulator = 0.0;
            self.merges_total = 0;
            self.spawner = Spawner::new(
                &self.table.spawn_weights,
                self.cfg.drop_cooldown,
                fastrand::u64(..),
            );
            self.state = s;
        }
    }

    // ---- simulation ------------------------------------------------------

    /// Advances by a frame's worth of real time using fixed physics steps.
    /// Returns the number of steps taken.
    pub fn update(&mut self, frame_dt: f32) -> u32 {
        self.score.tick_display(frame_dt);
        if self.state != GameState::Playing {
            return 0;
        }
        self.accumulator += frame_dt.min(0.25);
        let mut steps = 0;
        while self.accumulator >= self.cfg.dt && steps < 4 {
            self.accumulator -= self.cfg.dt;
            self.step();
            steps += 1;
            if self.state != GameState::Playing {
                break;
            }
        }
        if steps == 4 {
            // Too slow to keep up: drop the backlog rather than spiral.
            self.accumulator = 0.0;
        }
        steps
    }

    /// One fixed physics step, then deferred merges, then overflow.
    pub fn step(&mut self) {
        let dt = self.cfg.dt;
        self.time += dt;
        self.spawner.tick(dt);
        self.grow_merged(dt);

        self.jar.step();
        self.detect_impacts();

        // Merges are planned from the finished step and applied here,
        // outside Rapier's pipeline.
        if self.cfg.merging_enabled {
            self.collect_candidates();
            self.locked.clear();
            self.locked
                .extend(self.ornaments.iter().filter(|(_, o)| o.locked).map(|(id, _)| *id));
            self.plans.clear();
            let candidates = std::mem::take(&mut self.candidates);
            self.resolver.plan(candidates.iter().copied(), &mut self.locked, &mut self.plans);
            self.candidates = candidates;
            let plans = std::mem::take(&mut self.plans);
            for p in &plans {
                self.apply_merge(*p);
            }
            self.plans = plans;
        }

        let now = self.time;
        let jar = &self.jar;
        let snaps = self.ornaments.values().map(|o| {
            let b = jar.body(o.slot.body);
            OrnamentSnapshot {
                age: now - o.born,
                top_y: b.translation().y + o.radius,
                speed: b.linvel().length(),
            }
        });
        if self.overflow.update(dt, snaps) {
            if let Some(s) = self.state.on(StateEvent::Overflowed) {
                self.state = s;
                self.events.push(GameEvent::GameOver {
                    score: self.score.total(),
                    max_level: self.score.max_level(),
                    duration: self.time,
                });
            }
        }
    }

    /// A landing is a sudden change in velocity, beyond what gravity does in
    /// one step. At most one per ornament every 0.25 s.
    fn detect_impacts(&mut self) {
        let g = self.jar.world.gravity * self.cfg.dt;
        for (id, o) in self.ornaments.iter_mut() {
            let b = self.jar.body(o.slot.body);
            let v = b.linvel();
            let dv = (v - o.prev_vel - g).length();
            o.prev_vel = v;
            if dv >= self.cfg.impact_min && self.time - o.last_impact > 0.25 && !o.locked {
                o.last_impact = self.time;
                let t = b.translation();
                let strength = ((dv - self.cfg.impact_min) / 20.0).clamp(0.0, 1.0);
                self.events.push(GameEvent::Landed { id: *id, x: t.x, y: t.y, strength });
            }
        }
    }

    fn collect_candidates(&mut self) {
        self.candidates.clear();
        for pair in self.jar.world.narrow_phase.contact_pairs() {
            let (Some(a), Some(b)) = (
                self.jar.ornament_of(pair.collider1),
                self.jar.ornament_of(pair.collider2),
            ) else {
                continue;
            };
            let (Some(oa), Some(ob)) = (self.ornaments.get(&a), self.ornaments.get(&b)) else {
                continue;
            };
            if oa.level != ob.level || oa.locked || ob.locked {
                continue;
            }
            let pa = self.jar.body(oa.slot.body).translation();
            let pb = self.jar.body(ob.slot.body).translation();
            let gap = pa.distance(pb) - oa.radius - ob.radius;
            if gap <= self.cfg.merge_touch_slop {
                self.candidates.push(Candidate { a, b, level: oa.level, gap });
            }
        }
    }

    fn apply_merge(&mut self, p: MergePlan) {
        // Lock both first; a locked ornament is never merged twice.
        for id in [p.a, p.b] {
            match self.ornaments.get_mut(&id) {
                Some(o) if !o.locked => o.locked = true,
                _ => return,
            }
        }
        let (pa, va) = self.pos_vel(p.a);
        let (pb, vb) = self.pos_vel(p.b);
        let mid = (pa + pb) * 0.5;
        let vel = (va + vb) * 0.5;
        let parent_r = self.ornaments[&p.a].radius.max(self.ornaments[&p.b].radius);
        self.remove(p.a);
        self.remove(p.b);
        self.merges_total += 1;

        let points = self.score.on_merge(&self.table, p.level);
        if p.level >= self.table.max_level() {
            self.events.push(GameEvent::TopMerge { x: mid.x, y: mid.y, points });
            return;
        }
        let level = p.level + 1;
        let id = self.spawn(level, mid.x, mid.y, vel.x, vel.y + self.cfg.merge_pop);
        if let Some(o) = self.ornaments.get_mut(&id) {
            // Start at the parents' size and grow, never popping in at full
            // size inside its neighbours.
            o.radius = parent_r.min(o.target_radius);
            o.grow_rate = (o.target_radius - o.radius) / self.cfg.merge_grow_time.max(1e-3);
            let c = o.slot.collider;
            let r = o.radius;
            self.jar.set_radius(c, r);
        }
        self.events.push(GameEvent::Merged { level, x: mid.x, y: mid.y, points });
    }

    fn grow_merged(&mut self, dt: f32) {
        for o in self.ornaments.values_mut() {
            if o.radius < o.target_radius {
                o.radius = (o.radius + o.grow_rate * dt).min(o.target_radius);
                self.jar.set_radius(o.slot.collider, o.radius);
            }
        }
    }

    fn pos_vel(&self, id: OrnamentId) -> (Vector, Vector) {
        let b = self.jar.body(self.ornaments[&id].slot.body);
        (b.translation(), b.linvel())
    }

    // ---- ornaments -------------------------------------------------------

    /// Puts an ornament in the jar. Public for tests and tools.
    pub fn spawn(&mut self, level: u8, x: f32, y: f32, vx: f32, vy: f32) -> OrnamentId {
        let level = level.min(self.table.max_level());
        let id = self.next_id;
        self.next_id += 1;
        let r = self.radius_of(level);
        let slot = self.jar.acquire(id, Vector::new(x, y), Vector::new(vx, vy), r);
        self.ornaments.insert(
            id,
            Ornament {
                level,
                slot,
                born: self.time,
                radius: r,
                target_radius: r,
                grow_rate: 0.0,
                locked: false,
                prev_vel: Vector::new(vx, vy),
                last_impact: f32::NEG_INFINITY,
            },
        );
        self.score.note_level(level);
        id
    }

    fn remove(&mut self, id: OrnamentId) {
        if let Some(o) = self.ornaments.remove(&id) {
            self.jar.release(o.slot);
        }
    }

    pub fn radius_of(&self, level: u8) -> f32 {
        self.table.def(level).radius * JAR_W
    }

    fn spawn_y(&self, level: u8) -> f32 {
        JAR_H + self.cfg.spawn_above_top.max(self.radius_of(level))
    }

    pub fn ornaments(&self) -> impl Iterator<Item = OrnamentView> + '_ {
        self.ornaments.iter().map(|(id, o)| {
            let b = self.jar.body(o.slot.body);
            let t = b.translation();
            OrnamentView {
                id: *id,
                level: o.level,
                x: t.x,
                y: t.y,
                angle: b.rotation().angle(),
                radius: o.radius,
            }
        })
    }

    pub fn ornament(&self, id: OrnamentId) -> Option<OrnamentView> {
        self.ornaments().find(|o| o.id == id)
    }

    pub fn ornament_count(&self) -> usize {
        self.ornaments.len()
    }

    /// Mass of an ornament's body (for the mass ~ radius^2 check).
    pub fn mass_of(&self, id: OrnamentId) -> Option<f32> {
        self.ornaments.get(&id).map(|o| self.jar.body(o.slot.body).mass())
    }

    // ---- revive -----------------------------------------------------------

    /// After a game over: clears the top of the jar and carries on. Allowed
    /// once per run (the caller has already shown the rewarded ad). Returns
    /// the number of ornaments removed, or `None` if a revive is not allowed.
    pub fn revive(&mut self) -> Option<usize> {
        if self.revive_used {
            return None;
        }
        let s = self.state.on(StateEvent::Revive)?;
        let line = JAR_H * self.cfg.revive_clear_from;
        let doomed: Vec<(OrnamentId, u8, f32, f32)> = self
            .ornaments()
            .filter(|o| o.y + o.radius > line)
            .map(|o| (o.id, o.level, o.x, o.y))
            .collect();
        for &(id, level, x, y) in &doomed {
            self.remove(id);
            self.events.push(GameEvent::Cleared { level, x, y });
        }
        self.overflow.reset();
        self.accumulator = 0.0;
        self.revive_used = true;
        self.state = s;
        self.events.push(GameEvent::Revived { removed: doomed.len() });
        Some(doomed.len())
    }

    pub fn revive_used(&self) -> bool {
        self.revive_used
    }

    // ---- save / restore --------------------------------------------------

    /// Everything needed to carry on this run later.
    pub fn snapshot(&self) -> RunSave {
        let ornaments = self
            .ornaments
            .values()
            .filter(|o| !o.locked)
            .map(|o| {
                let b = self.jar.body(o.slot.body);
                let t = b.translation();
                let v = b.linvel();
                SavedOrnament {
                    level: o.level,
                    x: t.x,
                    y: t.y,
                    angle: b.rotation().angle(),
                    vx: v.x,
                    vy: v.y,
                    spin: b.angvel(),
                    age: (self.time - o.born).max(0.0),
                }
            })
            .collect();
        RunSave {
            table_id: table_id(&self.table),
            score: self.score.total(),
            max_level: self.score.max_level(),
            time: self.time,
            merges: self.merges_total,
            overflow_timer: self.overflow.timer(),
            current: self.spawner.current(),
            next: self.spawner.next(),
            cooldown_left: self.spawner.cooldown_left(),
            rng: format!("{:016x}", self.spawner.rng_state()),
            aim_x: self.aim_x,
            revive_used: self.revive_used,
            ornaments,
        }
    }

    /// Replaces this run with a saved one. The save is validated first;
    /// on error the game is left as it was.
    pub fn restore(&mut self, save: &RunSave) -> Result<(), SaveError> {
        save.validate(&self.table)?;
        let rng = save.rng_state()?;
        let ids: Vec<_> = self.ornaments.keys().copied().collect();
        for id in ids {
            self.remove(id);
        }
        self.events.clear();
        self.state = GameState::Playing;
        self.time = save.time;
        self.accumulator = 0.0;
        self.merges_total = save.merges;
        self.revive_used = save.revive_used;
        self.score = Score::restored(save.score, save.max_level);
        self.overflow.reset();
        self.overflow.set_timer(save.overflow_timer);
        self.spawner.restore(save.current, save.next, save.cooldown_left, rng);
        for o in &save.ornaments {
            let id = self.spawn(o.level, o.x, o.y, o.vx, o.vy);
            let orn = self.ornaments.get_mut(&id).expect("just spawned");
            orn.born = save.time - o.age;
            let body = orn.slot.body;
            let b = self.jar.body_mut(body);
            b.set_rotation(Rotation::new(o.angle), true);
            b.set_angvel(o.spin, true);
        }
        self.aim(save.aim_x);
        Ok(())
    }

    // ---- read-only state -------------------------------------------------

    pub fn state(&self) -> GameState {
        self.state
    }

    pub fn current_level(&self) -> u8 {
        self.spawner.current()
    }

    pub fn next_level(&self) -> u8 {
        self.spawner.next()
    }

    pub fn can_drop(&self) -> bool {
        self.state.accepts_input() && self.spawner.ready()
    }

    pub fn current_spawn_y(&self) -> f32 {
        self.spawn_y(self.spawner.current())
    }

    pub fn overflow(&self) -> &OverflowMonitor {
        &self.overflow
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn merges_total(&self) -> u32 {
        self.merges_total
    }

    pub fn drain_events(&mut self) -> std::vec::Drain<'_, GameEvent> {
        self.events.drain(..)
    }

    pub fn bodies_created(&self) -> usize {
        self.jar.bodies_created()
    }

    /// Test hook: change gravity (e.g. zero it to hold an ornament in place).
    pub fn set_gravity(&mut self, g: f32) {
        self.jar.world.gravity = Vector::new(0.0, -g);
    }
}
