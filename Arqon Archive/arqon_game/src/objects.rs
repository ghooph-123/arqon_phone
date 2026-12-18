use crate::PropertyValue;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Stable identifier for any game-defined object type.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GameObjectId(pub u64);

/// A reusable component payload. Component names and fields are defined by the game.
pub type ComponentData = BTreeMap<String, PropertyValue>;

/// Genre-neutral object definition.
///
/// This describes data only: it does not prescribe what an object means or
/// execute its behavior. Object categories, fields, and behavior are entirely
/// defined by the game author.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameObjectDefinition {
    pub id: GameObjectId,
    pub name: String,
    pub tags: Vec<String>,
    pub properties: BTreeMap<String, PropertyValue>,
    pub components: BTreeMap<String, ComponentData>,
}

impl GameObjectDefinition {
    pub fn new(id: GameObjectId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            tags: Vec::new(),
            properties: BTreeMap::new(),
            components: BTreeMap::new(),
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|entry| entry.eq_ignore_ascii_case(tag))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.len() > 128 {
            return Err("Game object name must contain 1 to 128 bytes".into());
        }
        if self.tags.len() > 128 || self.properties.len() > 256 || self.components.len() > 128 {
            return Err("Game object metadata exceeds its supported limits".into());
        }
        for tag in &self.tags {
            if tag.trim().is_empty() || tag.len() > 128 {
                return Err("Game object tags must contain 1 to 128 bytes".into());
            }
        }
        validate_properties(&self.properties)?;
        let mut metadata_bytes = self.name.len()
            .saturating_add(self.tags.iter().map(String::len).sum::<usize>())
            .saturating_add(property_map_size(&self.properties));
        for (component_name, fields) in &self.components {
            if component_name.trim().is_empty() || component_name.len() > 128 || fields.len() > 256 {
                return Err("Component name or field count is invalid".into());
            }
            validate_properties(fields)?;
            metadata_bytes = metadata_bytes.saturating_add(component_name.len()).saturating_add(property_map_size(fields));
        }
        if self.metadata_size() > 1_048_576 {
            return Err("Game object definition metadata exceeds 1 MiB".into());
        }
        Ok(())
    }

    fn metadata_size(&self) -> usize {
        let mut total = self.name.len()
            .saturating_add(self.tags.iter().map(String::len).sum::<usize>())
            .saturating_add(property_map_size(&self.properties));
        for (component_name, fields) in &self.components {
            total = total.saturating_add(component_name.len()).saturating_add(property_map_size(fields));
        }
        total
    }
}

fn property_value_size(value: &PropertyValue) -> usize {
    match value {
        PropertyValue::Text(text) => text.len(),
        PropertyValue::Bool(_) => 1,
        PropertyValue::Integer(_) | PropertyValue::Number(_) => 8,
    }
}

fn property_map_size(properties: &ComponentData) -> usize {
    properties.iter().fold(0usize, |total, (key, value)| {
        total.saturating_add(key.len()).saturating_add(property_value_size(value))
    })
}

fn validate_properties(properties: &ComponentData) -> Result<(), String> {
    for (key, value) in properties {
        if key.trim().is_empty() || key.len() > 128 {
            return Err("Property name must contain 1 to 128 bytes".into());
        }
        match value {
            PropertyValue::Number(number) if !number.is_finite() => {
                return Err("Numeric properties must be finite".into());
            }
            PropertyValue::Text(text) if text.len() > 4096 => {
                return Err("Text properties cannot exceed 4096 bytes".into());
            }
            _ => {}
        }
    }
    Ok(())
}

/// Registry for arbitrary game object types. It has no built-in genre taxonomy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameObjectRegistry {
    definitions: BTreeMap<GameObjectId, GameObjectDefinition>,
    names: BTreeMap<String, GameObjectId>,
}

impl Default for GameObjectRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl GameObjectRegistry {
    pub const MAX_DEFINITIONS: usize = 65_536;

    pub fn new() -> Self {
        Self {
            definitions: BTreeMap::new(),
            names: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, definition: GameObjectDefinition) -> Result<(), String> {
        self.validate()?;
        definition.validate()?;
        let current_bytes = self.definitions.values().fold(0usize, |total, item| total.saturating_add(item.metadata_size()));
        if current_bytes.saturating_add(definition.metadata_size()) > 64 * 1024 * 1024 {
            return Err("Game object registry metadata exceeds 64 MiB".into());
        }
        if self.definitions.len() >= Self::MAX_DEFINITIONS {
            return Err("Game object registry exceeds 65,536 definitions".into());
        }
        if self.definitions.contains_key(&definition.id) {
            return Err("A game object with this ID is already registered".into());
        }
        let name = definition.name.to_lowercase();
        if self.names.contains_key(&name) {
            return Err("A game object with this name is already registered".into());
        }
        self.names.insert(name, definition.id);
        self.definitions.insert(definition.id, definition);
        Ok(())
    }

    pub fn get(&self, id: GameObjectId) -> Option<&GameObjectDefinition> {
        self.definitions.get(&id)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&GameObjectDefinition> {
        self.names.get(&name.to_lowercase()).and_then(|id| self.get(*id))
    }

    pub fn iter(&self) -> impl Iterator<Item = &GameObjectDefinition> {
        self.definitions.values()
    }

    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.definitions.len() > Self::MAX_DEFINITIONS || self.names.len() != self.definitions.len() {
            return Err("Game object registry size or name index is inconsistent".into());
        }
        let mut unique_names = HashSet::new();
        let mut total_metadata_bytes = 0usize;
        for (id, definition) in &self.definitions {
            definition.validate()?;
            total_metadata_bytes = total_metadata_bytes.saturating_add(definition.metadata_size());
            if total_metadata_bytes > 64 * 1024 * 1024 {
                return Err("Game object registry metadata exceeds 64 MiB".into());
            }
            if *id != definition.id || !unique_names.insert(definition.name.to_lowercase()) {
                return Err("Game object registry contains inconsistent IDs or duplicate names".into());
            }
        }
        for (name, id) in &self.names {
            if self.definitions.get(id).map(|object| object.name.to_lowercase()).as_deref() != Some(name.as_str()) {
                return Err("Game object registry name index is inconsistent".into());
            }
        }
        Ok(())
    }
}

/// Stable runtime identifier for one spawned object instance.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GameObjectInstanceId(pub u64);

/// World-space transform for a runtime object.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Transform2D {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub scale_x: f32,
    pub scale_y: f32,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, rotation: 0.0, scale_x: 1.0, scale_y: 1.0 }
    }
}

impl Transform2D {
    pub fn validate(&self) -> Result<(), String> {
        if ![self.x, self.y, self.rotation, self.scale_x, self.scale_y].iter().all(|v| v.is_finite())
            || self.scale_x <= 0.0 || self.scale_y <= 0.0 {
            return Err("Object transform must be finite and scales must be positive".into());
        }
        Ok(())
    }
}

/// A live object instance. Its component data is copied from the definition
/// at spawn time and can then evolve independently.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameObjectInstance {
    pub id: GameObjectInstanceId,
    pub definition: GameObjectId,
    pub transform: Transform2D,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub active: bool,
    pub components: BTreeMap<String, ComponentData>,
}

impl GameObjectInstance {
    pub fn validate(&self, registry: &GameObjectRegistry) -> Result<(), String> {
        if registry.get(self.definition).is_none() {
            return Err("Object instance references an unregistered definition".into());
        }
        self.transform.validate()?;
        if !self.velocity_x.is_finite() || !self.velocity_y.is_finite() || self.components.len() > 128 {
            return Err("Object instance contains invalid motion or component data".into());
        }
        let mut metadata_bytes = 0usize;
        for (name, fields) in &self.components {
            if name.trim().is_empty() || name.len() > 128 || fields.len() > 256 {
                return Err("Object instance component metadata is invalid".into());
            }
            validate_properties(fields)?;
            metadata_bytes = metadata_bytes.saturating_add(name.len()).saturating_add(property_map_size(fields));
        }
        if self.metadata_size() > 1_048_576 {
            return Err("Game object instance metadata exceeds 1 MiB".into());
        }
        Ok(())
    }

    fn metadata_size(&self) -> usize {
        self.components.iter().fold(0usize, |total, (name, fields)| {
            total.saturating_add(name.len()).saturating_add(property_map_size(fields))
        })
    }
}

/// Bounded runtime store for spawned objects. Definitions remain in a
/// separate registry; instances own transforms and mutable component state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameObjectStore {
    instances: BTreeMap<GameObjectInstanceId, GameObjectInstance>,
    next_id: u64,
}

impl Default for GameObjectStore {
    fn default() -> Self { Self::new() }
}

impl GameObjectStore {
    pub const MAX_INSTANCES: usize = 100_000;

    pub fn new() -> Self {
        Self { instances: BTreeMap::new(), next_id: 1 }
    }

    pub fn spawn(
        &mut self,
        registry: &GameObjectRegistry,
        definition: GameObjectId,
        transform: Transform2D,
    ) -> Result<GameObjectInstanceId, String> {
        if self.instances.len() >= Self::MAX_INSTANCES {
            return Err("Game object store exceeds 100,000 instances".into());
        }
        transform.validate()?;
        let definition_data = registry.get(definition)
            .ok_or_else(|| "Cannot spawn an unregistered game object definition".to_string())?;
        definition_data.validate()?;
        let id = GameObjectInstanceId(self.next_id);
        if id.0 == 0 || self.instances.keys().next_back().is_some_and(|last| id.0 <= last.0) {
            return Err("Game object store next ID is not ahead of existing instances".into());
        }
        let next_id = self.next_id.checked_add(1)
            .ok_or_else(|| "Game object instance ID space is exhausted".to_string())?;
        let instance = GameObjectInstance {
            id,
            definition,
            transform,
            velocity_x: 0.0,
            velocity_y: 0.0,
            active: true,
            components: definition_data.components.clone(),
        };
        instance.validate(registry)?;
        let current_bytes = self.instances.values().fold(0usize, |total, value| total.saturating_add(value.metadata_size()));
        if current_bytes.saturating_add(instance.metadata_size()) > 64 * 1024 * 1024 {
            return Err("Game object store metadata exceeds 64 MiB".into());
        }
        self.instances.insert(id, instance);
        self.next_id = next_id;
        Ok(id)
    }

    pub fn get(&self, id: GameObjectInstanceId) -> Option<&GameObjectInstance> {
        self.instances.get(&id)
    }

    pub fn get_mut(&mut self, id: GameObjectInstanceId) -> Option<&mut GameObjectInstance> {
        self.instances.get_mut(&id)
    }

    pub fn despawn(&mut self, id: GameObjectInstanceId) -> bool {
        self.instances.remove(&id).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = &GameObjectInstance> {
        self.instances.values()
    }

    pub fn len(&self) -> usize { self.instances.len() }

    pub fn is_empty(&self) -> bool { self.instances.is_empty() }

    pub fn find_by_tag(&self, registry: &GameObjectRegistry, tag: &str) -> Vec<GameObjectInstanceId> {
        self.instances.values()
            .filter(|instance| registry.get(instance.definition).is_some_and(|definition| definition.has_tag(tag)))
            .map(|instance| instance.id)
            .collect()
    }

    /// Advances active objects using their linear velocity. The update is
    /// atomic: invalid resulting positions do not partially move the store.
    pub fn step(&mut self, delta_seconds: f32) -> Result<(), String> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err("Object update delta must be finite and non-negative".into());
        }
        let dt = delta_seconds.min(0.25);
        let mut updates = Vec::new();
        for (id, instance) in &self.instances {
            if id.0 == 0 || *id != instance.id {
                return Err("Game object store contains an inconsistent instance ID".into());
            }
            instance.transform.validate()?;
            if !instance.velocity_x.is_finite() || !instance.velocity_y.is_finite() {
                return Err("Game object instance velocity must be finite".into());
            }
            if !instance.active { continue; }
            let x = instance.transform.x + instance.velocity_x * dt;
            let y = instance.transform.y + instance.velocity_y * dt;
            if !x.is_finite() || !y.is_finite() {
                return Err("Object update produced a non-finite position".into());
            }
            updates.push((instance.id, x, y));
        }
        for (id, x, y) in updates {
            if let Some(instance) = self.instances.get_mut(&id) {
                instance.transform.x = x;
                instance.transform.y = y;
            }
        }
        Ok(())
    }

    pub fn validate(&self, registry: &GameObjectRegistry) -> Result<(), String> {
        if self.instances.len() > Self::MAX_INSTANCES {
            return Err("Game object store exceeds its instance limit".into());
        }
        let mut max_id = 0;
        let mut total_metadata_bytes = 0usize;
        for (id, instance) in &self.instances {
            if *id != instance.id || id.0 == 0 {
                return Err("Game object store contains an inconsistent instance ID".into());
            }
            max_id = max_id.max(id.0);
            instance.validate(registry)?;
            total_metadata_bytes = total_metadata_bytes.saturating_add(instance.metadata_size());
            if total_metadata_bytes > 64 * 1024 * 1024 {
                return Err("Game object store metadata exceeds 64 MiB".into());
            }
        }
        if self.next_id == 0 || self.next_id <= max_id {
            return Err("Game object store next ID is not ahead of existing instances".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawned_instances_copy_components_and_receive_stable_ids() {
        let mut registry = GameObjectRegistry::new();
        let mut object_a = GameObjectDefinition::new(GameObjectId(7), "Object A");
        object_a.tags.push("custom.tag".into());
        object_a.components.insert("custom.component".into(), BTreeMap::from([
            ("field_a".into(), PropertyValue::Number(2.0)),
        ]));
        registry.register(object_a).unwrap();

        let mut store = GameObjectStore::new();
        let first = store.spawn(&registry, GameObjectId(7), Transform2D::default()).unwrap();
        let second = store.spawn(&registry, GameObjectId(7), Transform2D { x: 10.0, ..Transform2D::default() }).unwrap();
        assert_eq!(first, GameObjectInstanceId(1));
        assert_eq!(second, GameObjectInstanceId(2));
        assert!(store.get(first).unwrap().components.contains_key("custom.component"));
        assert_eq!(store.find_by_tag(&registry, "CUSTOM.TAG"), vec![first, second]);
        store.validate(&registry).unwrap();
    }

    #[test]
    fn object_step_moves_active_instances_and_skips_inactive_instances() {
        let mut registry = GameObjectRegistry::new();
        registry.register(GameObjectDefinition::new(GameObjectId(1), "Entity")).unwrap();
        let mut store = GameObjectStore::new();
        let active = store.spawn(&registry, GameObjectId(1), Transform2D::default()).unwrap();
        let inactive = store.spawn(&registry, GameObjectId(1), Transform2D { x: 5.0, ..Transform2D::default() }).unwrap();
        store.get_mut(active).unwrap().velocity_x = 10.0;
        store.get_mut(inactive).unwrap().velocity_x = 10.0;
        store.get_mut(inactive).unwrap().active = false;
        store.step(0.5).unwrap();
        assert_eq!(store.get(active).unwrap().transform.x, 2.5);
        assert_eq!(store.get(inactive).unwrap().transform.x, 5.0);
    }

    #[test]
    fn object_store_despawns_instances_and_round_trips() {
        let mut registry = GameObjectRegistry::new();
        registry.register(GameObjectDefinition::new(GameObjectId(1), "Entity")).unwrap();
        let mut store = GameObjectStore::new();
        let id = store.spawn(&registry, GameObjectId(1), Transform2D::default()).unwrap();
        let encoded = serde_json::to_string(&store).unwrap();
        let decoded: GameObjectStore = serde_json::from_str(&encoded).unwrap();
        decoded.validate(&registry).unwrap();
        assert!(store.despawn(id));
        assert!(!store.despawn(id));
        assert!(store.is_empty());
        store.validate(&registry).unwrap();
    }

    #[test]
    fn object_store_rejects_invalid_transforms_and_missing_definitions() {
        let registry = GameObjectRegistry::new();
        let mut store = GameObjectStore::new();
        assert!(store.spawn(&registry, GameObjectId(99), Transform2D::default()).is_err());
        assert!(store.spawn(&registry, GameObjectId(99), Transform2D { scale_x: 0.0, ..Transform2D::default() }).is_err());
        assert!(store.step(f32::NAN).is_err());
    }

    #[test]
    fn registry_accepts_unrelated_custom_object_types() {
        let mut registry = GameObjectRegistry::new();

        let mut object_a = GameObjectDefinition::new(GameObjectId(10), "Object A");
        object_a.tags = vec!["custom.category.a".into(), "custom.category.b".into()];
        object_a.properties.insert("custom.number".into(), PropertyValue::Number(18.5));
        object_a.components.insert("custom.component.a".into(), BTreeMap::from([
            ("field_a".into(), PropertyValue::Number(720.0)),
            ("field_b".into(), PropertyValue::Bool(false)),
        ]));
        object_a.components.insert("custom.component.b".into(), BTreeMap::from([
            ("field_c".into(), PropertyValue::Text("value".into())),
        ]));

        let mut object_b = GameObjectDefinition::new(GameObjectId(11), "Object B");
        object_b.tags = vec!["custom.category.c".into(), "custom.category.d".into()];
        object_b.components.insert("custom.component.c".into(), BTreeMap::from([
            ("field_d".into(), PropertyValue::Text("value".into())),
        ]));

        registry.register(object_a).unwrap();
        registry.register(object_b).unwrap();

        assert!(registry.get_by_name("object a").unwrap().has_tag("CUSTOM.CATEGORY.A"));
        assert!(registry.get_by_name("object b").unwrap().components.contains_key("custom.component.c"));
        assert!(registry.validate().is_ok());
    }

    #[test]
    fn registry_rejects_duplicate_ids_names_and_invalid_values() {
        let mut registry = GameObjectRegistry::new();
        registry.register(GameObjectDefinition::new(GameObjectId(1), "Definition A")).unwrap();
        assert!(registry.register(GameObjectDefinition::new(GameObjectId(1), "Definition B")).is_err());
        assert!(registry.register(GameObjectDefinition::new(GameObjectId(2), "DEFINITION A")).is_err());

        let mut invalid = GameObjectDefinition::new(GameObjectId(3), "Invalid");
        invalid.properties.insert("custom.number".into(), PropertyValue::Number(f64::NAN));
        assert!(invalid.validate().is_err());
    }
}


#[cfg(test)]
mod audit_integrity_tests {
    use super::*;

    #[test]
    fn object_store_rejects_reused_ids_after_deserialization() {
        let mut registry = GameObjectRegistry::new();
        registry.register(GameObjectDefinition::new(GameObjectId(1), "Entity")).unwrap();
        let mut store = GameObjectStore::new();
        store.spawn(&registry, GameObjectId(1), Transform2D::default()).unwrap();
        let mut encoded = serde_json::to_value(store).unwrap();
        encoded["next_id"] = serde_json::json!(1);
        let mut decoded: GameObjectStore = serde_json::from_value(encoded).unwrap();
        assert!(decoded.validate(&registry).is_err());
        assert!(decoded.spawn(&registry, GameObjectId(1), Transform2D::default()).is_err());
    }
}
