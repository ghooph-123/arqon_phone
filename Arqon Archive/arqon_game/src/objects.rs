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
/// execute its behavior. Games can define characters, UI elements, vehicles,
/// planets, particles, devices, or entirely custom object types.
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
        for (component_name, fields) in &self.components {
            if component_name.trim().is_empty() || component_name.len() > 128 || fields.len() > 256 {
                return Err("Component name or field count is invalid".into());
            }
            validate_properties(fields)?;
        }
        Ok(())
    }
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
        definition.validate()?;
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
        for (id, definition) in &self.definitions {
            definition.validate()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_accepts_unrelated_custom_object_types() {
        let mut registry = GameObjectRegistry::new();

        let mut hover_vehicle = GameObjectDefinition::new(GameObjectId(10), "Hover Vehicle");
        hover_vehicle.tags = vec!["vehicle".into(), "controllable".into()];
        hover_vehicle.properties.insert("thrust".into(), PropertyValue::Number(18.5));
        hover_vehicle.components.insert("physics.rigid_body".into(), BTreeMap::from([
            ("mass".into(), PropertyValue::Number(720.0)),
            ("gravity_enabled".into(), PropertyValue::Bool(false)),
        ]));
        hover_vehicle.components.insert("game.custom_hover_drive".into(), BTreeMap::from([
            ("lift_mode".into(), PropertyValue::Text("antigravity".into())),
        ]));

        let mut dialogue_panel = GameObjectDefinition::new(GameObjectId(11), "Dialogue Panel");
        dialogue_panel.tags = vec!["ui".into(), "interactive".into()];
        dialogue_panel.components.insert("ui.layout".into(), BTreeMap::from([
            ("anchor".into(), PropertyValue::Text("bottom_center".into())),
        ]));

        registry.register(hover_vehicle).unwrap();
        registry.register(dialogue_panel).unwrap();

        assert!(registry.get_by_name("hover vehicle").unwrap().has_tag("VEHICLE"));
        assert!(registry.get_by_name("Dialogue Panel").unwrap().components.contains_key("ui.layout"));
        assert!(registry.validate().is_ok());
    }

    #[test]
    fn registry_rejects_duplicate_ids_names_and_invalid_values() {
        let mut registry = GameObjectRegistry::new();
        registry.register(GameObjectDefinition::new(GameObjectId(1), "Planet")).unwrap();
        assert!(registry.register(GameObjectDefinition::new(GameObjectId(1), "Moon")).is_err());
        assert!(registry.register(GameObjectDefinition::new(GameObjectId(2), "PLANET")).is_err());

        let mut invalid = GameObjectDefinition::new(GameObjectId(3), "Invalid");
        invalid.properties.insert("temperature".into(), PropertyValue::Number(f64::NAN));
        assert!(invalid.validate().is_err());
    }
}
