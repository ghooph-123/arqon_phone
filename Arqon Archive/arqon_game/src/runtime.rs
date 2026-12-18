use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Stable identity for an entity. IDs are never reused by one RuntimeWorld.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

/// A dimension-agnostic transform with full 3D position, rotation and scale.
/// Rotation is stored as a quaternion (x, y, z, w).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Transform3D {
    pub position: [f64; 3],
    pub rotation: [f64; 4],
    pub scale: [f64; 3],
}

impl Default for Transform3D {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        }
    }
}

impl Transform3D {
    pub fn validate(&self) -> Result<(), String> {
        if !self.position.iter().chain(self.rotation.iter()).chain(self.scale.iter()).all(|v| v.is_finite()) {
            return Err("Transform values must be finite".into());
        }
        if self.scale.iter().any(|v| *v == 0.0) {
            return Err("Transform scale components cannot be zero".into());
        }
        let rotation_norm = self.rotation.iter().fold(0.0_f64, |norm, value| norm.hypot(*value));
        if !rotation_norm.is_finite() || rotation_norm <= f64::EPSILON {
            return Err("Transform rotation quaternion must have a finite, non-zero length".into());
        }
        Ok(())
    }
}

/// User-defined entity data. Component names and their JSON schemas belong to
/// the game or to optional libraries, never to the Game core.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entity {
    pub id: EntityId,
    pub name: String,
    pub active: bool,
    pub transform: Transform3D,
    pub tags: Vec<String>,
    pub components: BTreeMap<String, Value>,
}

impl Entity {
    pub const MAX_METADATA_BYTES: usize = 4 * 1024 * 1024;
    pub const MAX_COMPONENT_BYTES: usize = 1_048_576;

    pub fn new(id: EntityId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            active: true,
            transform: Transform3D::default(),
            tags: Vec::new(),
            components: BTreeMap::new(),
        }
    }

    fn metadata_bytes(&self) -> Result<usize, String> {
        if self.name.len() > 1024 || self.tags.len() > 4096 || self.components.len() > 4096 {
            return Err("Entity metadata exceeds safety limits".into());
        }
        self.transform.validate()?;
        let mut total = self.name.len();
        for tag in &self.tags {
            if tag.trim().is_empty() || tag.len() > 1024 {
                return Err("Entity tags must contain 1 to 1024 bytes".into());
            }
            total = total.saturating_add(tag.len());
        }
        for (name, value) in &self.components {
            if name.trim().is_empty() || name.len() > 1024 {
                return Err("Component names must contain 1 to 1024 bytes".into());
            }
            let size = value.to_string().len();
            if size > Self::MAX_COMPONENT_BYTES {
                return Err("A component payload exceeds 1 MiB".into());
            }
            total = total.saturating_add(name.len()).saturating_add(size);
        }
        if total > Self::MAX_METADATA_BYTES {
            return Err("Entity total metadata exceeds 4 MiB".into());
        }
        Ok(total)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.metadata_bytes().map(|_| ())
    }
}

impl Entity {
    /// Stores a typed, serializable component under a stable caller-defined key.
    pub fn set_component<T: Serialize>(&mut self, key: impl Into<String>, component: &T) -> Result<(), String> {
        let key = key.into();
        if key.trim().is_empty() || key.len() > 1024 {
            return Err("Component names must contain 1 to 1024 bytes".into());
        }
        let value = serde_json::to_value(component)
            .map_err(|error| format!("Could not serialize component '{}': {error}", key))?;
        if !self.components.contains_key(&key) && self.components.len() >= 4096 {
            return Err("Entity component limit reached".into());
        }
        let value_size = value.to_string().len();
        if value_size > Self::MAX_COMPONENT_BYTES {
            return Err("A component payload exceeds 1 MiB".into());
        }
        let current_size = self.metadata_bytes()?;
        let previous_size = self.components.get(&key)
            .map(|previous| key.len().saturating_add(previous.to_string().len()))
            .unwrap_or(0);
        let updated_size = current_size.saturating_sub(previous_size)
            .saturating_add(key.len()).saturating_add(value_size);
        if updated_size > Self::MAX_METADATA_BYTES {
            return Err("Entity total metadata exceeds 4 MiB".into());
        }
        self.components.insert(key, value);
        Ok(())
    }

    /// Reads a component into its requested Rust type.
    pub fn component<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        self.components.get(key).map(|value| {
            serde_json::from_value(value.clone())
                .map_err(|error| format!("Could not deserialize component '{}': {error}", key))
        }).transpose()
    }

    pub fn has_component(&self, key: &str) -> bool {
        self.components.contains_key(key)
    }

    pub fn remove_component(&mut self, key: &str) -> Option<Value> {
        self.components.remove(key)
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|value| value == tag)
    }
}

/// General-purpose scene/world storage. It does not assume genre-specific
/// entities, gameplay systems, content categories, or a particular physics model.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RuntimeWorld {
    pub name: String,
    entities: BTreeMap<EntityId, Entity>,
    next_entity_id: u64,
}

impl RuntimeWorld {
    pub const MAX_ENTITIES: usize = 100_000;
    pub const MAX_TOTAL_METADATA_BYTES: usize = 64 * 1024 * 1024;

    pub fn new(name: impl Into<String>) -> Result<Self, String> {
        let name = name.into();
        if name.trim().is_empty() || name.len() > 1024 {
            return Err("World name must contain 1 to 1024 bytes".into());
        }
        Ok(Self { name, entities: BTreeMap::new(), next_entity_id: 1 })
    }

    pub fn spawn(&mut self, mut entity: Entity) -> Result<EntityId, String> {
        if self.entities.len() >= Self::MAX_ENTITIES {
            return Err("World entity safety limit reached".into());
        }
        let id = EntityId(self.next_entity_id);
        let next_entity_id = self.next_entity_id.checked_add(1)
            .ok_or_else(|| "Entity ID space exhausted".to_string())?;
        if id.0 == 0 || self.entities.keys().next_back().is_some_and(|last| id.0 <= last.0) {
            return Err("World next entity ID is not ahead of existing entities".into());
        }
        entity.id = id;
        entity.validate()?;
        self.entities.insert(id, entity);
        self.next_entity_id = next_entity_id;
        Ok(id)
    }

    pub fn despawn(&mut self, id: EntityId) -> Result<Entity, String> {
        self.entities.remove(&id).ok_or_else(|| "Entity does not exist".into())
    }

    pub fn entity(&self, id: EntityId) -> Option<&Entity> { self.entities.get(&id) }
    pub fn entity_mut(&mut self, id: EntityId) -> Option<&mut Entity> { self.entities.get_mut(&id) }
    pub fn entities(&self) -> impl Iterator<Item = &Entity> { self.entities.values() }
    /// Iterates entities containing a named component.
    pub fn entities_with_component(&self, key: &str) -> impl Iterator<Item = &Entity> {
        self.entities.values().filter(move |entity| entity.has_component(key))
    }

    /// Iterates entities carrying an exact tag.
    pub fn entities_with_tag(&self, tag: &str) -> impl Iterator<Item = &Entity> {
        self.entities.values().filter(move |entity| entity.has_tag(tag))
    }

    pub fn len(&self) -> usize { self.entities.len() }
    pub fn is_empty(&self) -> bool { self.entities.is_empty() }

    pub(crate) fn validate_and_measure(&self) -> Result<usize, String> {
        if self.name.trim().is_empty() || self.name.len() > 1024 || self.entities.len() > Self::MAX_ENTITIES {
            return Err("World metadata or entity count is invalid".into());
        }
        let highest_id = self.entities.keys().next_back().map(|id| id.0).unwrap_or(0);
        if self.next_entity_id == 0 || self.next_entity_id <= highest_id {
            return Err("World next entity ID is not ahead of existing entities".into());
        }
        let mut total_metadata_bytes = self.name.len();
        for (id, entity) in &self.entities {
            if id.0 == 0 || *id != entity.id { return Err("Entity map key does not match a valid entity ID".into()); }
            total_metadata_bytes = total_metadata_bytes.saturating_add(entity.metadata_bytes()?);
            if total_metadata_bytes > Self::MAX_TOTAL_METADATA_BYTES {
                return Err("World total entity metadata exceeds 64 MiB".into());
            }
        }
        Ok(total_metadata_bytes)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_and_measure().map(|_| ())
    }
}

/// Normalized input snapshot supplied by a host. Game does not own windowing,
/// devices, operating-system events, or network transport.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct InputFrame {
    pub axes: BTreeMap<String, f32>,
    pub buttons_down: Vec<String>,
    pub buttons_pressed: Vec<String>,
    pub buttons_released: Vec<String>,
    pub pointer_position: Option<[f32; 2]>,
    pub pointer_delta: Option<[f32; 2]>,
}

impl InputFrame {
    pub const MAX_AXES: usize = 512;
    pub const MAX_BUTTONS_PER_STATE: usize = 1_024;

    pub fn validate(&self) -> Result<(), String> {
        if self.axes.len() > Self::MAX_AXES
            || self.buttons_down.len() > Self::MAX_BUTTONS_PER_STATE
            || self.buttons_pressed.len() > Self::MAX_BUTTONS_PER_STATE
            || self.buttons_released.len() > Self::MAX_BUTTONS_PER_STATE {
            return Err("Input frame exceeds its axis or button count limit".into());
        }
        if self.axes.iter().any(|(name, value)| name.trim().is_empty() || name.len() > 128 || !value.is_finite()) {
            return Err("Input axes must have names of at most 128 bytes and finite values".into());
        }
        if self.buttons_down.iter().chain(&self.buttons_pressed).chain(&self.buttons_released)
            .any(|name| name.trim().is_empty() || name.len() > 128) {
            return Err("Input button names must contain 1 to 128 bytes".into());
        }
        if self.pointer_position.is_some_and(|p| !p.iter().all(|v| v.is_finite()))
            || self.pointer_delta.is_some_and(|p| !p.iter().all(|v| v.is_finite())) {
            return Err("Pointer input must contain finite coordinates".into());
        }
        Ok(())
    }

    pub fn axis(&self, name: &str) -> f32 { self.axes.get(name).copied().unwrap_or(0.0) }
    pub fn is_down(&self, name: &str) -> bool { self.buttons_down.iter().any(|v| v == name) }
    pub fn was_pressed(&self, name: &str) -> bool { self.buttons_pressed.iter().any(|v| v == name) }
    pub fn was_released(&self, name: &str) -> bool { self.buttons_released.iter().any(|v| v == name) }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuntimeState { Ready, Running, Paused, Stopped }

/// Generic simulation clock and lifecycle. Actual game rules are supplied by
/// game-authored systems; this type deliberately does not prescribe them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameRuntime {
    pub world: RuntimeWorld,
    pub state: RuntimeState,
    pub elapsed_seconds: f64,
    pub frame: u64,
}

impl GameRuntime {
    pub fn new(world: RuntimeWorld) -> Self {
        Self { world, state: RuntimeState::Ready, elapsed_seconds: 0.0, frame: 0 }
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.state == RuntimeState::Stopped { return Err("Stopped runtime must be reset before starting".into()); }
        self.state = RuntimeState::Running;
        Ok(())
    }

    pub fn pause(&mut self) { if self.state == RuntimeState::Running { self.state = RuntimeState::Paused; } }
    pub fn resume(&mut self) { if self.state == RuntimeState::Paused { self.state = RuntimeState::Running; } }
    pub fn stop(&mut self) { self.state = RuntimeState::Stopped; }

    /// Advances the generic clock. A host or game scheduler invokes its own
    /// systems using this validated frame context.
    pub fn advance(&mut self, delta_seconds: f64, input: &InputFrame) -> Result<bool, String> {
        input.validate()?;
        self.world.validate()?;
        if !delta_seconds.is_finite() || delta_seconds < 0.0 || delta_seconds > 1.0 {
            return Err("Frame delta must be finite and between 0 and 1 second".into());
        }
        if self.state != RuntimeState::Running { return Ok(false); }
        if !self.elapsed_seconds.is_finite() || self.elapsed_seconds < 0.0 {
            return Err("Runtime elapsed time must be finite and non-negative".into());
        }
        let next_elapsed = self.elapsed_seconds + delta_seconds;
        if !next_elapsed.is_finite() {
            return Err("Runtime elapsed time overflowed".into());
        }
        let next_frame = self.frame.checked_add(1).ok_or_else(|| "Frame counter exhausted".to_string())?;
        self.elapsed_seconds = next_elapsed;
        self.frame = next_frame;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_supports_arbitrary_entities_and_3d_transforms() {
        let mut world = RuntimeWorld::new("custom").unwrap();
        let mut entity = Entity::new(EntityId(0), "entity-a");
        entity.transform.position = [10.0, -2.0, 900.0];
        entity.components.insert("custom.data".into(), serde_json::json!({"flag": true, "value": 42}));
        let id = world.spawn(entity).unwrap();
        assert_eq!(world.entity(id).unwrap().transform.position, [10.0, -2.0, 900.0]);
        assert_eq!(world.entity(id).unwrap().components["custom.data"]["flag"], true);
    }

    #[test]
    fn typed_components_can_be_added_read_queried_and_removed() {
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
        struct ComponentData { primary: u32, secondary: u32 }

        let mut world = RuntimeWorld::new("typed-components").unwrap();
        let mut entity = Entity::new(EntityId(0), "entity-a");
        entity.tags.push("custom.tag".into());
        entity.set_component("custom.data", &ComponentData { primary: 75, secondary: 100 }).unwrap();
        let id = world.spawn(entity).unwrap();

        let stored: ComponentData = world.entity(id).unwrap().component("custom.data").unwrap().unwrap();
        assert_eq!(stored, ComponentData { primary: 75, secondary: 100 });
        assert_eq!(world.entities_with_component("custom.data").count(), 1);
        assert_eq!(world.entities_with_tag("custom.tag").count(), 1);
        assert!(world.entity_mut(id).unwrap().remove_component("custom.data").is_some());
        assert_eq!(world.entities_with_component("custom.data").count(), 0);
    }

    #[test]
    fn input_is_generic_and_does_not_assume_a_game_genre() {
        let input = InputFrame {
            axes: BTreeMap::from([("axis-a".into(), 1.0), ("axis-b".into(), -0.5)]),
            buttons_down: vec!["action-a".into()],
            ..InputFrame::default()
        };
        input.validate().unwrap();
        assert_eq!(input.axis("axis-a"), 1.0);
        assert!(input.is_down("action-a"));
    }

    #[test]
    fn runtime_lifecycle_and_clock_are_separate_from_game_rules() {
        let mut runtime = GameRuntime::new(RuntimeWorld::new("sandbox").unwrap());
        assert!(!runtime.advance(0.016, &InputFrame::default()).unwrap());
        runtime.start().unwrap();
        assert!(runtime.advance(0.016, &InputFrame::default()).unwrap());
        runtime.pause();
        assert!(!runtime.advance(0.016, &InputFrame::default()).unwrap());
        runtime.resume();
        assert!(runtime.advance(0.016, &InputFrame::default()).unwrap());
        assert_eq!(runtime.frame, 2);
    }

    #[test]
    fn rejects_invalid_3d_transform_and_input() {
        let mut entity = Entity::new(EntityId(0), "invalid");
        entity.transform.rotation = [0.0; 4];
        assert!(entity.validate().is_err());
        let input = InputFrame { axes: BTreeMap::from([("move".into(), f32::NAN)]), ..InputFrame::default() };
        assert!(input.validate().is_err());
    }
}


#[cfg(test)]
mod audit_regression_tests {
    use super::*;

    #[test]
    fn rejects_deserialized_world_with_reused_next_entity_id() {
        let mut world = RuntimeWorld::new("integrity").unwrap();
        world.spawn(Entity::new(EntityId(0), "existing")).unwrap();
        let mut encoded = serde_json::to_value(world).unwrap();
        encoded["next_entity_id"] = serde_json::json!(1);
        let mut decoded: RuntimeWorld = serde_json::from_value(encoded).unwrap();
        assert!(decoded.validate().is_err());
        assert!(decoded.spawn(Entity::new(EntityId(0), "replacement")).is_err());
    }

    #[test]
    fn failed_spawn_does_not_consume_an_entity_id() {
        let mut world = RuntimeWorld::new("integrity").unwrap();
        let mut invalid = Entity::new(EntityId(0), "invalid");
        invalid.transform.position[0] = f64::NAN;
        assert!(world.spawn(invalid).is_err());
        assert_eq!(world.next_entity_id, 1);
        let id = world.spawn(Entity::new(EntityId(0), "valid")).unwrap();
        assert_eq!(id, EntityId(1));
    }

    #[test]
    fn runtime_clock_rejects_elapsed_time_overflow_without_partial_update() {
        let mut runtime = GameRuntime::new(RuntimeWorld::new("clock").unwrap());
        runtime.state = RuntimeState::Running;
        runtime.elapsed_seconds = f64::INFINITY;
        assert!(runtime.advance(1.0, &InputFrame::default()).is_err());
        assert_eq!(runtime.elapsed_seconds, f64::INFINITY);
        assert_eq!(runtime.frame, 0);
    }
}
