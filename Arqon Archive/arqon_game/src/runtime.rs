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
        let q = self.rotation.iter().map(|v| v * v).sum::<f64>();
        if !q.is_finite() || (q - 1.0).abs() > 1e-6 {
            return Err("Transform rotation quaternion must be normalized".into());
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
    pub const MAX_COMPONENT_BYTES: usize = 4 * 1024 * 1024;
    pub const MAX_TAG_BYTES: usize = 1024 * 1024;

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

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.len() > 1024 || self.tags.len() > 4096 || self.components.len() > 4096 {
            return Err("Entity metadata exceeds safety limits".into());
        }
        self.transform.validate()?;
        if self.tags.iter().any(|tag| tag.trim().is_empty() || tag.len() > 1024)
            || self.tags.iter().map(String::len).sum::<usize>() > Self::MAX_TAG_BYTES {
            return Err("Entity tags exceed their size limits".into());
        }
        let mut component_bytes = 0usize;
        for (name, value) in &self.components {
            if name.trim().is_empty() || name.len() > 1024 {
                return Err("Component names must contain 1 to 1024 bytes".into());
            }
            let value_bytes = value.to_string().len();
            if value_bytes > 1_048_576 {
                return Err("A component payload exceeds 1 MiB".into());
            }
            component_bytes = component_bytes.saturating_add(value_bytes);
            if component_bytes > Self::MAX_COMPONENT_BYTES {
                return Err("Entity component data exceeds 4 MiB in total".into());
            }
        }
        Ok(())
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
        let value_bytes = value.to_string().len();
        if value_bytes > 1_048_576 {
            return Err("A component payload exceeds 1 MiB".into());
        }
        let existing_bytes = self.components.iter()
            .filter(|(name, _)| *name != &key)
            .map(|(_, value)| value.to_string().len())
            .sum::<usize>();
        if existing_bytes.saturating_add(value_bytes) > Self::MAX_COMPONENT_BYTES {
            return Err("Entity component data exceeds 4 MiB in total".into());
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
    pub const MAX_ENTITIES: usize = 1_000_000;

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
        if id.0 == 0 || self.entities.contains_key(&id)
            || self.entities.keys().next_back().is_some_and(|last| last.0 >= id.0) {
            return Err("Entity ID allocator would reuse an existing or reserved ID".into());
        }
        let next_id = self.next_entity_id.checked_add(1)
            .ok_or_else(|| "Entity ID space exhausted".to_string())?;
        entity.id = id;
        entity.validate()?;
        self.next_entity_id = next_id;
        self.entities.insert(id, entity);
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

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.len() > 1024 || self.entities.len() > Self::MAX_ENTITIES {
            return Err("World metadata or entity count is invalid".into());
        }
        let max_id = self.entities.keys().map(|id| id.0).max().unwrap_or(0);
        if self.next_entity_id == 0 || self.next_entity_id <= max_id {
            return Err("Entity ID allocator is not ahead of existing entities".into());
        }
        for (id, entity) in &self.entities {
            if id.0 == 0 { return Err("Entity ID zero is reserved".into()); }
            if *id != entity.id { return Err("Entity map key does not match entity ID".into()); }
            entity.validate()?;
        }
        Ok(())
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
    pub fn validate(&self) -> Result<(), String> {
        if self.axes.len() > 4096 || self.buttons_down.len() > 4096
            || self.buttons_pressed.len() > 4096 || self.buttons_released.len() > 4096 {
            return Err("Input frame exceeds the 4096-entry safety limit".into());
        }
        if self.axes.iter().any(|(name, value)| name.trim().is_empty() || name.len() > 128 || !value.is_finite())
            || self.buttons_down.iter().chain(self.buttons_pressed.iter()).chain(self.buttons_released.iter())
                .any(|name| name.trim().is_empty() || name.len() > 128) {
            return Err("Input axes must have names and finite values".into());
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
        if !delta_seconds.is_finite() || delta_seconds < 0.0 || delta_seconds > 1.0 {
            return Err("Frame delta must be finite and between 0 and 1 second".into());
        }
        if self.state != RuntimeState::Running { return Ok(false); }
        self.elapsed_seconds += delta_seconds;
        self.frame = self.frame.checked_add(1).ok_or_else(|| "Frame counter exhausted".to_string())?;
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
    fn rejects_corrupted_entity_id_allocator_without_overwriting_entities() {
        let mut world = RuntimeWorld::new("allocator").unwrap();
        let first = world.spawn(Entity::new(EntityId(0), "first")).unwrap();
        let mut encoded = serde_json::to_value(&world).unwrap();
        encoded["next_entity_id"] = serde_json::json!(1);
        let mut corrupted: RuntimeWorld = serde_json::from_value(encoded).unwrap();
        assert!(corrupted.validate().is_err());
        assert!(corrupted.spawn(Entity::new(EntityId(0), "second")).is_err());
        assert_eq!(corrupted.entity(first).unwrap().name, "first");
    }

    #[test]
    fn set_component_enforces_aggregate_payload_budget_atomically() {
        let mut entity = Entity::new(EntityId(1), "bounded");
        let payload = "x".repeat(1_000_000);
        for index in 0..4 {
            entity.set_component(format!("payload.{index}"), &payload).unwrap();
        }
        let before = entity.components.len();
        assert!(entity.set_component("payload.overflow", &payload).is_err());
        assert_eq!(entity.components.len(), before);
        assert!(entity.validate().is_ok());
    }

    #[test]
    fn rejects_empty_entity_metadata_and_non_normalized_quaternions() {
        assert!(Entity::new(EntityId(0), "").validate().is_err());
        let mut entity = Entity::new(EntityId(0), "valid");
        entity.tags.push(String::new());
        assert!(entity.validate().is_err());
        entity.tags.clear();
        entity.transform.rotation = [0.0, 0.0, 0.0, 2.0];
        assert!(entity.validate().is_err());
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
