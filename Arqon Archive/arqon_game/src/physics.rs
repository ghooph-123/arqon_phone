//! Transform-aware collider components, overlap events, and an optional 2D
//! rigid-body solver. The solver is discrete and does not model angular motion.

use crate::collision::{Aabb2, Aabb3, Circle2, CollisionShape, Sphere3};
use crate::runtime::{Entity, EntityId, RuntimeWorld, Transform3D};
use crate::systems::{EventQueue, FrameContext, GameSystem, RuntimeEvent, SystemPhase};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

/// Stable component key used by the built-in collision detection system.
pub const COLLIDER_COMPONENT: &str = "arqon.collider";

/// Local-space collider geometry. Box colliders are axis-aligned; rotation
/// support and oriented boxes are intentionally left to a future physics step.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum ColliderGeometry {
    Aabb2 { half_extents: [f64; 2] },
    Circle2 { radius: f64 },
    Aabb3 { half_extents: [f64; 3] },
    Sphere3 { radius: f64 },
}

/// Generic collider data stored as an ordinary entity component.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Collider {
    pub geometry: ColliderGeometry,
    pub offset: [f64; 3],
    pub sensor: bool,
}

impl Collider {
    pub fn new(geometry: ColliderGeometry) -> Self {
        Self { geometry, offset: [0.0; 3], sensor: false }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.offset.iter().all(|v| v.is_finite()) {
            return Err("Collider offset must contain only finite values".into());
        }
        match self.geometry {
            ColliderGeometry::Aabb2 { half_extents } => {
                if !half_extents.iter().all(|v| v.is_finite() && *v >= 0.0) {
                    return Err("2D collider half-extents must be finite and non-negative".into());
                }
            }
            ColliderGeometry::Circle2 { radius } | ColliderGeometry::Sphere3 { radius } => {
                if !radius.is_finite() || radius < 0.0 {
                    return Err("Collider radius must be finite and non-negative".into());
                }
            }
            ColliderGeometry::Aabb3 { half_extents } => {
                if !half_extents.iter().all(|v| v.is_finite() && *v >= 0.0) {
                    return Err("3D collider half-extents must be finite and non-negative".into());
                }
            }
        }
        Ok(())
    }

    /// Builds a world-space shape from entity translation and scale.
    /// Rotation is not applied: AABB colliders reject non-identity rotations;
    /// circle/sphere geometry is rotationally invariant.
    pub fn world_shape(&self, transform: &crate::runtime::Transform3D) -> Result<CollisionShape, String> {
        self.validate()?;
        transform.validate()?;
        let rotated_box = matches!(self.geometry, ColliderGeometry::Aabb2 { .. } | ColliderGeometry::Aabb3 { .. })
            && !(transform.rotation[0].abs() <= 1e-9
                && transform.rotation[1].abs() <= 1e-9
                && transform.rotation[2].abs() <= 1e-9
                && (transform.rotation[3].abs() - 1.0).abs() <= 1e-9);
        if rotated_box {
            return Err("Rotated box colliders are not supported; use an unrotated AABB".into());
        }
        let center = [
            transform.position[0] + self.offset[0] * transform.scale[0],
            transform.position[1] + self.offset[1] * transform.scale[1],
            transform.position[2] + self.offset[2] * transform.scale[2],
        ];
        let scale = transform.scale.map(f64::abs);
        let shape = match self.geometry {
            ColliderGeometry::Aabb2 { half_extents } => CollisionShape::Aabb2(Aabb2 {
                center: [center[0], center[1]],
                half_extents: [half_extents[0] * scale[0], half_extents[1] * scale[1]],
            }),
            ColliderGeometry::Circle2 { radius } => {
                if (scale[0] - scale[1]).abs() > 1e-9 {
                    return Err("Circle collider requires uniform X/Y scale".into());
                }
                CollisionShape::Circle2(Circle2 { center: [center[0], center[1]], radius: radius * scale[0] })
            }
            ColliderGeometry::Aabb3 { half_extents } => CollisionShape::Aabb3(Aabb3 {
                center,
                half_extents: [half_extents[0] * scale[0], half_extents[1] * scale[1], half_extents[2] * scale[2]],
            }),
            ColliderGeometry::Sphere3 { radius } => {
                if (scale[0] - scale[1]).abs() > 1e-9 || (scale[1] - scale[2]).abs() > 1e-9 {
                    return Err("Sphere collider requires uniform XYZ scale".into());
                }
                CollisionShape::Sphere3(Sphere3 { center, radius: radius * scale[0] })
            }
        };
        shape.validate()?;
        Ok(shape)
    }
}

/// Emits one overlap event for each colliding pair during each simulation tick.
/// Event kind: `game.collision.overlap`; payload contains ordered entity IDs
/// and whether either collider is a sensor. This system does not resolve motion.
pub struct CollisionDetectionSystem {
    pub component_key: String,
    pub max_pairs_per_frame: usize,
}

impl CollisionDetectionSystem {
    /// Maximum candidate pairs examined in one frame, including non-overlapping pairs.
    pub const MAX_PAIR_CHECKS_PER_FRAME: usize = 1_000_000;
    pub const MAX_COLLIDERS_PER_FRAME: usize = 1414;
}

impl Default for CollisionDetectionSystem {
    fn default() -> Self {
        Self { component_key: COLLIDER_COMPONENT.into(), max_pairs_per_frame: 65_536 }
    }
}

impl GameSystem for CollisionDetectionSystem {
    fn name(&self) -> &str { "arqon.collision-detection" }
    fn phase(&self) -> SystemPhase { SystemPhase::PostUpdate }
    fn update(&mut self, world: &mut RuntimeWorld, frame: &FrameContext<'_>, events: &mut EventQueue) -> Result<(), String> {
        if self.component_key.trim().is_empty() || self.component_key.len() > 1024 {
            return Err("Collider component key must contain 1 to 1024 bytes".into());
        }
        if self.max_pairs_per_frame == 0 || self.max_pairs_per_frame > 1_000_000 {
            return Err("Collision pair limit must be between 1 and 1,000,000".into());
        }

        let mut colliders = Vec::new();
        for entity in world.entities().filter(|entity| entity.active && entity.has_component(&self.component_key)) {
            let collider: Collider = entity.component(&self.component_key)?
                .ok_or_else(|| "Collider component disappeared during query".to_string())?;
            if colliders.len() >= Self::MAX_COLLIDERS_PER_FRAME {
                return Err(format!("Collision system exceeds {} colliders per frame", Self::MAX_COLLIDERS_PER_FRAME));
            }
            colliders.push((entity.id, collider, collider.world_shape(&entity.transform)?));
        }

        let candidate_pairs = colliders.len().saturating_mul(colliders.len().saturating_sub(1)) / 2;
        if colliders.len() < 2 { return Ok(()); }
        if candidate_pairs > Self::MAX_PAIR_CHECKS_PER_FRAME {
            return Err(format!(
                "Collision broad-phase requires {} pair checks; per-frame limit is {}",
                candidate_pairs, Self::MAX_PAIR_CHECKS_PER_FRAME
            ));
        }

        let mut pending_events: Option<EventQueue> = None;
        let mut emitted = 0usize;
        for left in 0..colliders.len() {
            for right in (left + 1)..colliders.len() {
                let (left_id, left_collider, left_shape) = colliders[left];
                let (right_id, right_collider, right_shape) = colliders[right];
                if left_shape.overlaps(&right_shape)? {
                    emitted += 1;
                    if emitted > self.max_pairs_per_frame {
                        return Err("Collision pair limit exceeded for this frame".into());
                    }
                    pending_events.get_or_insert_with(|| events.clone()).publish(RuntimeEvent::new(
                        "game.collision.overlap",
                        json!({
                            "a": left_id.0,
                            "b": right_id.0,
                            "sensor": left_collider.sensor || right_collider.sensor
                        }),
                        frame.frame,
                    )?)?;
                }
            }
        }
        if let Some(pending_events) = pending_events { *events = pending_events; }
        Ok(())
    }
}


/// Stable component key for optional 2D rigid-body state.
pub const RIGID_BODY_2D_COMPONENT: &str = "arqon.rigidbody2d";

/// Game-owned 2D body properties. Acceleration is persistent and is applied
/// every frame; forces and angular motion are intentionally outside this API.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct RigidBody2D {
    pub velocity: [f64; 2],
    pub acceleration: [f64; 2],
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    pub gravity_scale: f64,
    pub is_static: bool,
}

impl RigidBody2D {
    pub fn new(mass: f64) -> Result<Self, String> {
        let body = Self {
            velocity: [0.0; 2],
            acceleration: [0.0; 2],
            mass,
            restitution: 0.0,
            friction: 0.5,
            gravity_scale: 1.0,
            is_static: false,
        };
        body.validate()?;
        Ok(body)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.velocity.iter().chain(self.acceleration.iter())
            .all(|value| value.is_finite() && value.abs() <= 1_000_000_000_000.0) {
            return Err("Rigid body velocity and acceleration must be finite and bounded".into());
        }
        if !self.mass.is_finite() || self.mass <= 0.0 || self.mass > 1_000_000_000_000.0 {
            return Err("Rigid body mass must be finite and between 0 and 1e12".into());
        }
        if !self.restitution.is_finite() || !(0.0..=1.0).contains(&self.restitution) {
            return Err("Rigid body restitution must be between 0 and 1".into());
        }
        if !self.friction.is_finite() || !(0.0..=1.0).contains(&self.friction) {
            return Err("Rigid body friction must be between 0 and 1".into());
        }
        if !self.gravity_scale.is_finite() || self.gravity_scale.abs() > 100.0 {
            return Err("Rigid body gravity scale must be finite and within +/- 100".into());
        }
        Ok(())
    }

    fn inverse_mass(&self) -> f64 {
        if self.is_static { 0.0 } else { 1.0 / self.mass }
    }
}

#[derive(Debug, Clone, Copy)]
struct BodyState2D {
    id: EntityId,
    transform: Transform3D,
    body: RigidBody2D,
}

#[derive(Debug, Clone, Copy)]
struct PhysicsCollider2D {
    body_index: Option<usize>,
    collider: Collider,
    shape: CollisionShape,
}

/// Optional semi-implicit Euler 2D rigid-body solver for AABB and circle
/// colliders. Register it after gameplay Update systems and before the
/// CollisionDetectionSystem in PostUpdate registration order.
pub struct PhysicsSystem2D {
    pub gravity: [f64; 2],
    pub position_correction: f64,
    pub penetration_slop: f64,
}

impl PhysicsSystem2D {
    pub fn new(gravity: [f64; 2]) -> Result<Self, String> {
        let system = Self {
            gravity,
            position_correction: 0.8,
            penetration_slop: 0.01,
        };
        system.validate()?;
        Ok(system)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.gravity.iter().all(|value| value.is_finite() && value.abs() <= 1_000_000.0) {
            return Err("Physics gravity must be finite and within +/- 1,000,000".into());
        }
        if !self.position_correction.is_finite() || !(0.0..=1.0).contains(&self.position_correction) {
            return Err("Physics position correction must be between 0 and 1".into());
        }
        if !self.penetration_slop.is_finite() || !(0.0..=100.0).contains(&self.penetration_slop) {
            return Err("Physics penetration slop must be between 0 and 100".into());
        }
        Ok(())
    }
}

impl Default for PhysicsSystem2D {
    fn default() -> Self {
        Self::new([0.0, 980.0]).expect("default gravity is valid")
    }
}

impl GameSystem for PhysicsSystem2D {
    fn name(&self) -> &str { "arqon.physics-2d" }
    fn phase(&self) -> SystemPhase { SystemPhase::PostUpdate }

    fn update(
        &mut self,
        world: &mut RuntimeWorld,
        frame: &FrameContext<'_>,
        _events: &mut EventQueue,
    ) -> Result<(), String> {
        self.validate()?;
        let delta = frame.delta_seconds.min(0.25);
        if delta == 0.0 { return Ok(()); }

        let mut bodies = Vec::<BodyState2D>::new();
        let mut body_indices = HashMap::<EntityId, usize>::new();
        for entity in world.entities().filter(|entity| entity.active && entity.has_component(RIGID_BODY_2D_COMPONENT)) {
            let body: RigidBody2D = entity.component(RIGID_BODY_2D_COMPONENT)?
                .ok_or_else(|| "Rigid body component disappeared during query".to_string())?;
            body.validate().map_err(|error| format!("Entity {}: {error}", entity.id.0))?;
            let mut state = BodyState2D { id: entity.id, transform: entity.transform, body };
            if body.is_static {
                state.body.velocity = [0.0; 2];
            } else {
                state.body.velocity[0] += (body.acceleration[0] + self.gravity[0] * body.gravity_scale) * delta;
                state.body.velocity[1] += (body.acceleration[1] + self.gravity[1] * body.gravity_scale) * delta;
                state.transform.position[0] += state.body.velocity[0] * delta;
                state.transform.position[1] += state.body.velocity[1] * delta;
            }
            state.transform.validate()?;
            if state.transform.position[0].abs() > 1_000_000_000_000.0
                || state.transform.position[1].abs() > 1_000_000_000_000.0
                || !state.body.velocity.iter().all(|value| value.is_finite() && value.abs() <= 1_000_000_000_000.0) {
                return Err(format!("Physics integration exceeded safe bounds for entity {}", entity.id.0));
            }
            body_indices.insert(entity.id, bodies.len());
            bodies.push(state);
        }

        let mut colliders = Vec::<PhysicsCollider2D>::new();
        for entity in world.entities().filter(|entity| entity.active && entity.has_component(COLLIDER_COMPONENT)) {
            let collider: Collider = entity.component(COLLIDER_COMPONENT)?
                .ok_or_else(|| "Collider component disappeared during physics query".to_string())?;
            if !matches!(collider.geometry, ColliderGeometry::Aabb2 { .. } | ColliderGeometry::Circle2 { .. }) {
                continue;
            }
            if colliders.len() >= CollisionDetectionSystem::MAX_COLLIDERS_PER_FRAME {
                return Err(format!("2D physics exceeds {} colliders per frame", CollisionDetectionSystem::MAX_COLLIDERS_PER_FRAME));
            }
            let body_index = body_indices.get(&entity.id).copied();
            let transform = body_index.map(|index| bodies[index].transform).unwrap_or(entity.transform);
            let shape = collider.world_shape(&transform)?;
            colliders.push(PhysicsCollider2D { body_index, collider, shape });
        }

        let candidate_pairs = colliders.len().saturating_mul(colliders.len().saturating_sub(1)) / 2;
        if candidate_pairs > CollisionDetectionSystem::MAX_PAIR_CHECKS_PER_FRAME {
            return Err(format!(
                "2D physics broad-phase requires {} pair checks; per-frame limit is {}",
                candidate_pairs, CollisionDetectionSystem::MAX_PAIR_CHECKS_PER_FRAME
            ));
        }

        for left in 0..colliders.len() {
            for right in (left + 1)..colliders.len() {
                let a = colliders[left];
                let b = colliders[right];
                if a.collider.sensor || b.collider.sensor { continue; }
                let Some(contact) = a.shape.contact_2d(&b.shape)? else { continue; };
                let inverse_a = a.body_index.map(|index| bodies[index].body.inverse_mass()).unwrap_or(0.0);
                let inverse_b = b.body_index.map(|index| bodies[index].body.inverse_mass()).unwrap_or(0.0);
                let inverse_sum = inverse_a + inverse_b;
                if inverse_sum <= 0.0 { continue; }

                let correction = ((contact.penetration - self.penetration_slop).max(0.0)
                    * self.position_correction) / inverse_sum;
                if correction > 0.0 {
                    if let Some(index) = a.body_index {
                        bodies[index].transform.position[0] -= contact.normal[0] * correction * inverse_a;
                        bodies[index].transform.position[1] -= contact.normal[1] * correction * inverse_a;
                    }
                    if let Some(index) = b.body_index {
                        bodies[index].transform.position[0] += contact.normal[0] * correction * inverse_b;
                        bodies[index].transform.position[1] += contact.normal[1] * correction * inverse_b;
                    }
                }

                let velocity_a = a.body_index.map(|index| bodies[index].body.velocity).unwrap_or([0.0; 2]);
                let velocity_b = b.body_index.map(|index| bodies[index].body.velocity).unwrap_or([0.0; 2]);
                let relative = [velocity_b[0] - velocity_a[0], velocity_b[1] - velocity_a[1]];
                let along_normal = relative[0] * contact.normal[0] + relative[1] * contact.normal[1];
                if along_normal >= 0.0 { continue; }

                let restitution_a = a.body_index.map(|index| bodies[index].body.restitution).unwrap_or(0.0);
                let restitution_b = b.body_index.map(|index| bodies[index].body.restitution).unwrap_or(0.0);
                let restitution = restitution_a.min(restitution_b);
                let impulse_magnitude = -(1.0 + restitution) * along_normal / inverse_sum;
                let impulse = [contact.normal[0] * impulse_magnitude, contact.normal[1] * impulse_magnitude];
                if let Some(index) = a.body_index {
                    bodies[index].body.velocity[0] -= impulse[0] * inverse_a;
                    bodies[index].body.velocity[1] -= impulse[1] * inverse_a;
                }
                if let Some(index) = b.body_index {
                    bodies[index].body.velocity[0] += impulse[0] * inverse_b;
                    bodies[index].body.velocity[1] += impulse[1] * inverse_b;
                }

                let after_a = a.body_index.map(|index| bodies[index].body.velocity).unwrap_or([0.0; 2]);
                let after_b = b.body_index.map(|index| bodies[index].body.velocity).unwrap_or([0.0; 2]);
                let after_relative = [after_b[0] - after_a[0], after_b[1] - after_a[1]];
                let normal_speed = after_relative[0] * contact.normal[0] + after_relative[1] * contact.normal[1];
                let tangent_raw = [
                    after_relative[0] - normal_speed * contact.normal[0],
                    after_relative[1] - normal_speed * contact.normal[1],
                ];
                let tangent_length = (tangent_raw[0] * tangent_raw[0] + tangent_raw[1] * tangent_raw[1]).sqrt();
                if tangent_length > 1e-12 {
                    let tangent = [tangent_raw[0] / tangent_length, tangent_raw[1] / tangent_length];
                    let friction_speed = after_relative[0] * tangent[0] + after_relative[1] * tangent[1];
                    let friction_impulse = -friction_speed / inverse_sum;
                    let friction_a = a.body_index.map(|index| bodies[index].body.friction).unwrap_or(0.5);
                    let friction_b = b.body_index.map(|index| bodies[index].body.friction).unwrap_or(0.5);
                    let coefficient = (friction_a * friction_b).sqrt();
                    let maximum = impulse_magnitude * coefficient;
                    let magnitude = friction_impulse.clamp(-maximum, maximum);
                    let friction = [tangent[0] * magnitude, tangent[1] * magnitude];
                    if let Some(index) = a.body_index {
                        bodies[index].body.velocity[0] -= friction[0] * inverse_a;
                        bodies[index].body.velocity[1] -= friction[1] * inverse_a;
                    }
                    if let Some(index) = b.body_index {
                        bodies[index].body.velocity[0] += friction[0] * inverse_b;
                        bodies[index].body.velocity[1] += friction[1] * inverse_b;
                    }
                }
            }
        }

        // Prepare complete replacement entities first. No world mutation is
        // committed unless every body and transform passes validation.
        let mut replacements = Vec::<(EntityId, Entity)>::with_capacity(bodies.len());
        for state in bodies {
            state.transform.validate()?;
            state.body.validate()?;
            let mut entity = world.entity(state.id)
                .ok_or_else(|| format!("Rigid body entity {} disappeared during physics update", state.id.0))?
                .clone();
            entity.transform = state.transform;
            entity.set_component(RIGID_BODY_2D_COMPONENT, &state.body)?;
            entity.validate()?;
            replacements.push((state.id, entity));
        }
        for (id, replacement) in replacements {
            *world.entity_mut(id).ok_or_else(|| format!("Rigid body entity {} disappeared during commit", id.0))? = replacement;
        }
        Ok(())
    }
}

/// Fixed-step wrapper that bounds work per host frame while preserving
/// accumulated simulation time. World updates are staged across all substeps.
pub struct FixedStepPhysicsSystem2D {
    solver: PhysicsSystem2D,
    pub fixed_delta_seconds: f64,
    pub max_substeps: usize,
    accumulator: f64,
}

impl FixedStepPhysicsSystem2D {
    pub const DEFAULT_FIXED_DELTA_SECONDS: f64 = 1.0 / 60.0;
    pub const MAX_ACCUMULATED_SECONDS: f64 = 2.0;
    pub const MAX_SUBSTEPS: usize = 64;

    pub fn new(gravity: [f64; 2]) -> Result<Self, String> {
        Self::with_timing(gravity, Self::DEFAULT_FIXED_DELTA_SECONDS, 8)
    }

    pub fn with_timing(
        gravity: [f64; 2],
        fixed_delta_seconds: f64,
        max_substeps: usize,
    ) -> Result<Self, String> {
        let system = Self {
            solver: PhysicsSystem2D::new(gravity)?,
            fixed_delta_seconds,
            max_substeps,
            accumulator: 0.0,
        };
        system.validate()?;
        Ok(system)
    }

    pub fn pending_time(&self) -> f64 { self.accumulator }

    fn validate(&self) -> Result<(), String> {
        if !self.fixed_delta_seconds.is_finite()
            || !(1.0 / 240.0..=1.0 / 30.0).contains(&self.fixed_delta_seconds) {
            return Err("Physics fixed delta must be between 1/240 and 1/30 second".into());
        }
        if self.max_substeps == 0 || self.max_substeps > Self::MAX_SUBSTEPS {
            return Err(format!("Physics max substeps must be between 1 and {}", Self::MAX_SUBSTEPS));
        }
        if !self.accumulator.is_finite()
            || !(0.0..=Self::MAX_ACCUMULATED_SECONDS).contains(&self.accumulator) {
            return Err("Physics accumulated time exceeded its safety limit".into());
        }
        Ok(())
    }
}

impl GameSystem for FixedStepPhysicsSystem2D {
    fn name(&self) -> &str { "arqon.physics-2d" }
    fn phase(&self) -> SystemPhase { SystemPhase::PostUpdate }

    fn on_reset(&mut self) {
        self.accumulator = 0.0;
    }

    fn on_restore(&mut self, _restored_frame: u64) {
        self.accumulator = 0.0;
    }

    fn update(
        &mut self,
        world: &mut RuntimeWorld,
        frame: &FrameContext<'_>,
        events: &mut EventQueue,
    ) -> Result<(), String> {
        self.validate()?;
        if !frame.delta_seconds.is_finite() || frame.delta_seconds < 0.0 || frame.delta_seconds > 1.0 {
            return Err("Fixed-step physics frame delta must be between 0 and 1 second".into());
        }
        let accumulated = self.accumulator + frame.delta_seconds;
        if !accumulated.is_finite() || accumulated > Self::MAX_ACCUMULATED_SECONDS {
            return Err("Fixed-step physics backlog exceeded 2 seconds".into());
        }

        let available_steps = ((accumulated + 1e-12) / self.fixed_delta_seconds).floor() as usize;
        let steps_to_run = available_steps.min(self.max_substeps);
        if steps_to_run == 0 {
            self.accumulator = accumulated;
            return Ok(());
        }

        let mut remaining = accumulated;
        let mut staged_world = world.clone();
        let mut staged_events = events.clone();
        for _ in 0..steps_to_run {
            let subframe = FrameContext {
                frame: frame.frame,
                delta_seconds: self.fixed_delta_seconds,
                elapsed_seconds: frame.elapsed_seconds,
                input: frame.input,
                actions: frame.actions,
            };
            self.solver.update(&mut staged_world, &subframe, &mut staged_events)?;
            remaining = (remaining - self.fixed_delta_seconds).max(0.0);
        }

        *world = staged_world;
        *events = staged_events;
        self.accumulator = remaining;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ActionFrame;
    use crate::runtime::{Entity, EntityId, InputFrame, Transform3D};
    use crate::systems::EventQueue;

    #[test]
    fn fixed_step_physics_accumulates_fractional_frames_without_losing_time() {
        let mut world = RuntimeWorld::new("fixed-step").unwrap();
        let mut entity = Entity::new(EntityId(0), "body");
        let mut body = RigidBody2D::new(1.0).unwrap();
        body.velocity = [1.0, 0.0];
        entity.set_component(RIGID_BODY_2D_COMPONENT, &body).unwrap();
        let id = world.spawn(entity).unwrap();

        let mut system = FixedStepPhysicsSystem2D::with_timing([0.0, 0.0], 1.0 / 30.0, 4).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let mut events = EventQueue::default();
        let first = FrameContext {
            frame: 1, delta_seconds: 1.0 / 60.0, elapsed_seconds: 1.0 / 60.0,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &first, &mut events).unwrap();
        assert_eq!(world.entity(id).unwrap().transform.position[0], 0.0);
        assert!((system.pending_time() - (1.0 / 60.0)).abs() < 1e-10);

        let second = FrameContext {
            frame: 2, delta_seconds: 1.0 / 60.0, elapsed_seconds: 1.0 / 30.0,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &second, &mut events).unwrap();
        assert!((world.entity(id).unwrap().transform.position[0] - (1.0 / 30.0)).abs() < 1e-10);
        assert!(system.pending_time().abs() < 1e-10);
    }

    #[test]
    fn fixed_step_physics_bounds_substeps_and_retains_backlog() {
        let mut world = RuntimeWorld::new("fixed-step-budget").unwrap();
        let mut entity = Entity::new(EntityId(0), "body");
        let mut body = RigidBody2D::new(1.0).unwrap();
        body.velocity = [1.0, 0.0];
        entity.set_component(RIGID_BODY_2D_COMPONENT, &body).unwrap();
        let id = world.spawn(entity).unwrap();

        let mut system = FixedStepPhysicsSystem2D::with_timing([0.0, 0.0], 1.0 / 30.0, 2).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let mut events = EventQueue::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 0.5, elapsed_seconds: 0.5,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &frame, &mut events).unwrap();
        assert!((world.entity(id).unwrap().transform.position[0] - (2.0 / 30.0)).abs() < 1e-10);
        assert!((system.pending_time() - (0.5 - 2.0 / 30.0)).abs() < 1e-10);

        let catch_up = FrameContext {
            frame: 2, delta_seconds: 0.0, elapsed_seconds: 0.5,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &catch_up, &mut events).unwrap();
        assert!((world.entity(id).unwrap().transform.position[0] - (4.0 / 30.0)).abs() < 1e-10);
        assert!((system.pending_time() - (0.5 - 4.0 / 30.0)).abs() < 1e-10);
    }

    #[test]
    fn fixed_step_physics_reset_and_restore_clear_accumulated_time() {
        let mut system = FixedStepPhysicsSystem2D::with_timing([0.0, 0.0], 1.0 / 30.0, 4).unwrap();
        let world = RuntimeWorld::new("accumulator-reset").unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 1.0 / 60.0, elapsed_seconds: 1.0 / 60.0,
            input: &input, actions: &actions,
        };
        system.update(&mut world.clone(), &frame, &mut EventQueue::default()).unwrap();
        assert!((system.pending_time() - (1.0 / 60.0)).abs() < 1e-10);
        system.on_reset();
        assert_eq!(system.pending_time(), 0.0);
        system.update(&mut world.clone(), &frame, &mut EventQueue::default()).unwrap();
        system.on_restore(10);
        assert_eq!(system.pending_time(), 0.0);
    }

    #[test]
    fn rigid_body_integrates_gravity_and_velocity_semi_implicitly() {
        let mut world = RuntimeWorld::new("gravity").unwrap();
        let mut entity = Entity::new(EntityId(0), "body");
        entity.set_component(RIGID_BODY_2D_COMPONENT, &RigidBody2D::new(2.0).unwrap()).unwrap();
        let id = world.spawn(entity).unwrap();

        let mut system = PhysicsSystem2D::new([0.0, 10.0]).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 0.5, elapsed_seconds: 0.5,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &frame, &mut EventQueue::default()).unwrap();

        let entity = world.entity(id).unwrap();
        let body: RigidBody2D = entity.component(RIGID_BODY_2D_COMPONENT).unwrap().unwrap();
        assert_eq!(body.velocity, [0.0, 2.5]);
        assert_eq!(entity.transform.position[1], 0.625);
    }

    #[test]
    fn rigid_body_resolves_velocity_and_penetration_against_static_floor() {
        let mut world = RuntimeWorld::new("floor-contact").unwrap();
        let mut dynamic = Entity::new(EntityId(0), "dynamic");
        dynamic.set_component(COLLIDER_COMPONENT, &Collider::new(
            ColliderGeometry::Aabb2 { half_extents: [1.0, 1.0] },
        )).unwrap();
        let mut body = RigidBody2D::new(1.0).unwrap();
        body.velocity = [0.0, 10.0];
        dynamic.set_component(RIGID_BODY_2D_COMPONENT, &body).unwrap();
        let dynamic_id = world.spawn(dynamic).unwrap();

        let mut floor = Entity::new(EntityId(0), "floor");
        floor.transform.position = [0.0, 1.5, 0.0];
        floor.set_component(COLLIDER_COMPONENT, &Collider::new(
            ColliderGeometry::Aabb2 { half_extents: [5.0, 1.0] },
        )).unwrap();
        world.spawn(floor).unwrap();

        let mut system = PhysicsSystem2D::new([0.0, 0.0]).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 0.1, elapsed_seconds: 0.1,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &frame, &mut EventQueue::default()).unwrap();

        let dynamic = world.entity(dynamic_id).unwrap();
        let body: RigidBody2D = dynamic.component(RIGID_BODY_2D_COMPONENT).unwrap().unwrap();
        assert!(dynamic.transform.position[1] < 0.0);
        assert!(body.velocity[1].abs() < 1e-10);
    }

    #[test]
    fn rigid_body_applies_restitution_and_friction_impulses() {
        let mut world = RuntimeWorld::new("material-response").unwrap();
        let mut floor = Entity::new(EntityId(0), "floor");
        floor.transform.position = [0.0, 2.0, 0.0];
        floor.set_component(COLLIDER_COMPONENT, &Collider::new(
            ColliderGeometry::Aabb2 { half_extents: [5.0, 1.0] },
        )).unwrap();
        let mut floor_body = RigidBody2D::new(1.0).unwrap();
        floor_body.is_static = true;
        floor_body.restitution = 1.0;
        floor_body.friction = 1.0;
        floor.set_component(RIGID_BODY_2D_COMPONENT, &floor_body).unwrap();
        world.spawn(floor).unwrap();

        let mut dynamic = Entity::new(EntityId(0), "dynamic");
        dynamic.set_component(COLLIDER_COMPONENT, &Collider::new(
            ColliderGeometry::Circle2 { radius: 1.0 },
        )).unwrap();
        let mut body = RigidBody2D::new(1.0).unwrap();
        body.velocity = [5.0, 10.0];
        body.restitution = 1.0;
        body.friction = 1.0;
        dynamic.set_component(RIGID_BODY_2D_COMPONENT, &body).unwrap();
        let dynamic_id = world.spawn(dynamic).unwrap();

        let mut system = PhysicsSystem2D::new([0.0, 0.0]).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 0.1, elapsed_seconds: 0.1,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &frame, &mut EventQueue::default()).unwrap();

        let dynamic = world.entity(dynamic_id).unwrap();
        let body: RigidBody2D = dynamic.component(RIGID_BODY_2D_COMPONENT).unwrap().unwrap();
        assert!(body.velocity[0].abs() < 1e-10, "friction should remove tangential velocity");
        assert!((body.velocity[1] + 10.0).abs() < 1e-10, "restitution should reverse normal velocity");
    }

    #[test]
    fn sensor_colliders_report_no_physical_response() {
        let mut world = RuntimeWorld::new("sensor-contact").unwrap();
        let mut dynamic = Entity::new(EntityId(0), "dynamic");
        dynamic.set_component(COLLIDER_COMPONENT, &Collider {
            geometry: ColliderGeometry::Circle2 { radius: 1.0 },
            offset: [0.0; 3],
            sensor: true,
        }).unwrap();
        let mut body = RigidBody2D::new(1.0).unwrap();
        body.velocity = [0.0, 5.0];
        dynamic.set_component(RIGID_BODY_2D_COMPONENT, &body).unwrap();
        let id = world.spawn(dynamic).unwrap();

        let mut obstacle = Entity::new(EntityId(0), "obstacle");
        obstacle.transform.position = [0.0, 0.5, 0.0];
        obstacle.set_component(COLLIDER_COMPONENT, &Collider::new(
            ColliderGeometry::Circle2 { radius: 1.0 },
        )).unwrap();
        world.spawn(obstacle).unwrap();

        let mut system = PhysicsSystem2D::new([0.0, 0.0]).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 0.1, elapsed_seconds: 0.1,
            input: &input, actions: &actions,
        };
        system.update(&mut world, &frame, &mut EventQueue::default()).unwrap();
        let dynamic = world.entity(id).unwrap();
        let body: RigidBody2D = dynamic.component(RIGID_BODY_2D_COMPONENT).unwrap().unwrap();
        assert_eq!(dynamic.transform.position[1], 0.5);
        assert_eq!(body.velocity[1], 5.0);
    }

    #[test]
    fn invalid_body_aborts_frame_without_partially_integrating_other_entities() {
        let mut world = RuntimeWorld::new("atomic-physics").unwrap();
        let mut valid = Entity::new(EntityId(0), "valid");
        valid.set_component(RIGID_BODY_2D_COMPONENT, &RigidBody2D::new(1.0).unwrap()).unwrap();
        let valid_id = world.spawn(valid).unwrap();

        let mut invalid = Entity::new(EntityId(0), "invalid");
        invalid.components.insert(RIGID_BODY_2D_COMPONENT.into(), serde_json::json!({
            "velocity": [0.0, 0.0], "acceleration": [0.0, 0.0],
            "mass": -1.0, "restitution": 0.0, "friction": 0.5,
            "gravity_scale": 1.0, "is_static": false
        }));
        world.spawn(invalid).unwrap();

        let mut system = PhysicsSystem2D::new([0.0, 10.0]).unwrap();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext {
            frame: 1, delta_seconds: 0.1, elapsed_seconds: 0.1,
            input: &input, actions: &actions,
        };
        assert!(system.update(&mut world, &frame, &mut EventQueue::default()).is_err());
        assert_eq!(world.entity(valid_id).unwrap().transform.position, [0.0; 3]);
    }

    #[test]
    fn collision_detection_bounds_non_overlapping_pair_checks() {
        let mut world = RuntimeWorld::new("pair-budget").unwrap();
        for index in 0..1415 {
            let mut entity = Entity::new(EntityId(0), format!("entity-{index}"));
            entity.transform.position = [index as f64 * 10.0, 0.0, 0.0];
            entity.set_component(COLLIDER_COMPONENT, &Collider::new(ColliderGeometry::Circle2 { radius: 1.0 })).unwrap();
            world.spawn(entity).unwrap();
        }
        let mut system = CollisionDetectionSystem::default();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext { frame: 1, delta_seconds: 0.016, elapsed_seconds: 0.016, input: &input, actions: &actions };
        let mut events = EventQueue::default();
        assert!(system.update(&mut world, &frame, &mut events).is_err());
        assert!(events.is_empty());
    }

    #[test]
    fn collider_uses_entity_translation_and_scale() {
        let collider = Collider::new(ColliderGeometry::Aabb2 { half_extents: [2.0, 3.0] });
        let transform = Transform3D { position: [10.0, 20.0, 0.0], scale: [2.0, 3.0, 1.0], ..Transform3D::default() };
        let shape = collider.world_shape(&transform).unwrap();
        assert_eq!(shape, CollisionShape::Aabb2(Aabb2 { center: [10.0, 20.0], half_extents: [4.0, 9.0] }));
    }

    #[test]
    fn circle_and_sphere_reject_non_uniform_scale() {
        let circle = Collider::new(ColliderGeometry::Circle2 { radius: 2.0 });
        let transform = Transform3D { scale: [2.0, 1.0, 1.0], ..Transform3D::default() };
        assert!(circle.world_shape(&transform).is_err());
        let sphere = Collider::new(ColliderGeometry::Sphere3 { radius: 2.0 });
        assert!(sphere.world_shape(&transform).is_err());
    }

    #[test]
    fn collision_system_emits_deterministic_overlap_events() {
        let mut world = RuntimeWorld::new("collision-test").unwrap();
        let mut first = Entity::new(EntityId(0), "first");
        first.set_component(COLLIDER_COMPONENT, &Collider::new(ColliderGeometry::Circle2 { radius: 5.0 })).unwrap();
        world.spawn(first).unwrap();
        let mut second = Entity::new(EntityId(0), "second");
        second.transform.position = [8.0, 0.0, 0.0];
        second.set_component(COLLIDER_COMPONENT, &Collider { geometry: ColliderGeometry::Circle2 { radius: 5.0 }, offset: [0.0; 3], sensor: true }).unwrap();
        world.spawn(second).unwrap();

        let mut system = CollisionDetectionSystem::default();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext { frame: 7, delta_seconds: 1.0 / 60.0, elapsed_seconds: 0.1, input: &input, actions: &actions };
        let mut events = EventQueue::default();
        system.update(&mut world, &frame, &mut events).unwrap();

        assert_eq!(events.len(), 1);
        let event = events.iter().next().unwrap();
        assert_eq!(event.kind, "game.collision.overlap");
        assert_eq!(event.payload["a"], 1);
        assert_eq!(event.payload["b"], 2);
        assert_eq!(event.payload["sensor"], true);
    }

    #[test]
    fn inactive_entities_do_not_participate_in_collision_queries() {
        let mut world = RuntimeWorld::new("inactive-collision").unwrap();
        let mut entity = Entity::new(EntityId(0), "inactive");
        entity.active = false;
        entity.set_component(COLLIDER_COMPONENT, &Collider::new(ColliderGeometry::Circle2 { radius: 1.0 })).unwrap();
        world.spawn(entity).unwrap();
        let mut system = CollisionDetectionSystem::default();
        let input = InputFrame::default();
        let actions = ActionFrame::default();
        let frame = FrameContext { frame: 1, delta_seconds: 0.016, elapsed_seconds: 0.016, input: &input, actions: &actions };
        let mut events = EventQueue::default();
        system.update(&mut world, &frame, &mut events).unwrap();
        assert!(events.is_empty());
    }
}
