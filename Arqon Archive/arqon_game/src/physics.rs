//! Transform-aware collider components and a generic overlap detection system.
//! This module reports overlaps; it does not resolve penetration or apply forces.

use crate::collision::{Aabb2, Aabb3, Circle2, CollisionShape, Sphere3};
use crate::runtime::RuntimeWorld;
use crate::systems::{EventQueue, FrameContext, GameSystem, RuntimeEvent, SystemPhase};
use serde::{Deserialize, Serialize};
use serde_json::json;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ActionFrame;
    use crate::runtime::{Entity, EntityId, InputFrame, Transform3D};
    use crate::systems::EventQueue;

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
