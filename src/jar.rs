//! The physical jar: Rapier world, walls and the pool of ornament bodies.
//!
//! Coordinates are physics units, y-up, origin at the inside bottom-left of
//! the jar. Bodies are never scaled: an ornament's size is its ball shape's
//! radius, which Rapier turns into mass (uniform density, so mass grows with
//! radius squared).

use rapier2d::prelude::*;

use crate::config::{GameConfig, JAR_H, JAR_W};

/// user_data value for jar walls; ornament bodies store `id + 1`.
const WALL_TAG: u128 = 0;
/// Where pooled (disabled) bodies are parked.
const PARK: Vector = Vector::new(-1000.0, -1000.0);

pub struct BodySlot {
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
}

pub struct Jar {
    pub world: PhysicsWorld,
    free: Vec<BodySlot>,
    created: usize,
    restitution: f32,
    friction: f32,
}

impl Jar {
    pub fn new(cfg: &GameConfig) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -cfg.gravity);
        world.integration_parameters.dt = cfg.dt;
        // A couple more iterations than the default keeps tall stacks calm.
        world.integration_parameters.num_solver_iterations = 6;

        let walls = world.insert_body(RigidBodyBuilder::fixed().user_data(WALL_TAG));
        let t = 1.0; // wall half-thickness
        let wall_top = JAR_H + 8.0; // invisible extension so drops stay inside
        let half_h = wall_top / 2.0;
        let shapes = [
            // floor
            (Vector::new(JAR_W / 2.0, -t), JAR_W / 2.0 + 2.0 * t, t),
            // left / right walls
            (Vector::new(-t, half_h), t, half_h + t),
            (Vector::new(JAR_W + t, half_h), t, half_h + t),
        ];
        for (pos, hx, hy) in shapes {
            let c = ColliderBuilder::cuboid(hx, hy)
                .translation(pos)
                .restitution(cfg.restitution)
                .friction(cfg.friction);
            world.insert_collider(c, Some(walls));
        }

        Self {
            world,
            free: Vec::new(),
            created: 0,
            restitution: cfg.restitution,
            friction: cfg.friction,
        }
    }

    /// Takes a body from the pool (or creates one) and places it.
    pub fn acquire(&mut self, id: u32, pos: Vector, vel: Vector, radius: f32) -> BodySlot {
        let slot = match self.free.pop() {
            Some(s) => s,
            None => self.create_body(),
        };
        self.set_radius(slot.collider, radius);
        if let Some(b) = self.world.bodies.get_mut(slot.body) {
            b.user_data = id as u128 + 1;
            b.set_enabled(true);
            b.set_translation(pos, true);
            b.set_rotation(Rotation::IDENTITY, true);
            b.set_linvel(vel, true);
            b.set_angvel(0.0, true);
        }
        slot
    }

    /// Returns a body to the pool.
    pub fn release(&mut self, slot: BodySlot) {
        if let Some(b) = self.world.bodies.get_mut(slot.body) {
            b.user_data = WALL_TAG;
            b.set_linvel(Vector::ZERO, false);
            b.set_angvel(0.0, false);
            b.set_translation(PARK, false);
            b.set_enabled(false);
        }
        self.free.push(slot);
    }

    fn create_body(&mut self) -> BodySlot {
        self.created += 1;
        let rb = RigidBodyBuilder::dynamic()
            .translation(PARK)
            .ccd_enabled(true)
            .linear_damping(0.05)
            .angular_damping(0.6)
            .enabled(false);
        let co = ColliderBuilder::ball(0.5)
            .density(1.0)
            .restitution(self.restitution)
            .friction(self.friction);
        let (body, collider) = self.world.insert(rb, co);
        BodySlot { body, collider }
    }

    /// Resizes an ornament by changing its ball radius (bodies are never
    /// scaled) and updates the body's mass right away rather than at the
    /// next step, so mass always matches the visible size.
    pub fn set_radius(&mut self, collider: ColliderHandle, radius: f32) {
        let Some(c) = self.world.colliders.get_mut(collider) else { return };
        c.set_shape(SharedShape::ball(radius));
        let Some(parent) = c.parent() else { return };
        if let Some(b) = self.world.bodies.get_mut(parent) {
            b.recompute_mass_properties_from_colliders(&self.world.colliders);
        }
    }

    pub fn step(&mut self) {
        self.world.step();
    }

    /// Bodies ever created (pool size); stays flat once the pool is warm.
    pub fn bodies_created(&self) -> usize {
        self.created
    }

    pub fn pooled(&self) -> usize {
        self.free.len()
    }

    /// Ornament id stored on a collider's parent body, if it is an ornament.
    pub fn ornament_of(&self, collider: ColliderHandle) -> Option<u32> {
        let parent = self.world.colliders.get(collider)?.parent()?;
        let data = self.world.bodies.get(parent)?.user_data;
        if data == WALL_TAG { None } else { Some((data - 1) as u32) }
    }

    pub fn body(&self, h: RigidBodyHandle) -> &RigidBody {
        &self.world.bodies[h]
    }

    pub fn body_mut(&mut self, h: RigidBodyHandle) -> &mut RigidBody {
        &mut self.world.bodies[h]
    }
}
