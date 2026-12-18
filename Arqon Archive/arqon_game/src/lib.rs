use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Generic game-object definitions are kept separate from genre-specific systems.
pub mod camera;
pub mod collision;
pub mod physics;
pub mod input;
pub mod interactions;
pub mod inventory;
pub mod objects;
pub mod runtime;
pub mod render;
pub mod scenes;
pub mod session;
pub mod snapshot;
pub mod systems;

/// Stable identifier for a registered item definition.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub u64);

/// Typed values for extensible item properties.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum PropertyValue {
    Bool(bool),
    Integer(i64),
    Number(f64),
    Text(String),
}

/// A game-defined item action. Game core stores and validates its data but
/// does not prescribe what the action means or how it behaves.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemAction {
    pub name: String,
    pub parameters: BTreeMap<String, PropertyValue>,
}

fn property_value_size(value: &PropertyValue) -> usize {
    match value {
        PropertyValue::Text(text) => text.len(),
        PropertyValue::Bool(_) => 1,
        PropertyValue::Integer(_) | PropertyValue::Number(_) => 8,
    }
}

fn property_map_size(properties: &BTreeMap<String, PropertyValue>) -> usize {
    properties.iter().fold(0usize, |total, (key, value)| {
        total.saturating_add(key.len()).saturating_add(property_value_size(value))
    })
}

impl ItemAction {
    pub fn new(name: impl Into<String>, parameters: BTreeMap<String, PropertyValue>) -> Self {
        Self { name: name.into(), parameters }
    }

    fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.len() > 128 || self.parameters.len() > 256 {
            return Err("Item action name or parameter count is invalid".into());
        }
        for (key, value) in &self.parameters {
            if key.trim().is_empty() || key.len() > 128 {
                return Err("Item action parameter name is invalid".into());
            }
            match value {
                PropertyValue::Number(number) if !number.is_finite() =>
                    return Err("Item action numeric parameters must be finite".into()),
                PropertyValue::Text(text) if text.len() > 4096 =>
                    return Err("Item action text parameter is too long".into()),
                _ => {}
            }
        }
        let bytes = self.name.len().saturating_add(property_map_size(&self.parameters));
        if bytes > 65_536 {
            return Err("Item action metadata exceeds 64 KiB".into());
        }
        Ok(())
    }
}

/// General-purpose item definition, independent from tile/block definitions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemDefinition {
    pub id: ItemId,
    pub name: String,
    /// Namespaced gameplay tags, e.g. "item.weapon", "item.consumable".
    pub tags: Vec<String>,
    /// Typed, game-specific properties such as damage, weight, rarity or armor.
    pub properties: BTreeMap<String, PropertyValue>,
    /// One item may expose several actions (e.g. alternate fire and primary attack).
    pub actions: Vec<ItemAction>,
    pub stackable: bool,
    pub max_stack: u32,
    pub texture: Option<String>,
}

impl ItemDefinition {
    pub fn new(id: ItemId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            tags: Vec::new(),
            properties: BTreeMap::new(),
            actions: Vec::new(),
            stackable: false,
            max_stack: 1,
            texture: None,
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|entry| entry.eq_ignore_ascii_case(tag))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.len() > 128 {
            return Err("Item name must contain 1 to 128 bytes".into());
        }
        if self.tags.len() > 128 || self.properties.len() > 256 || self.actions.len() > 64 {
            return Err("Item metadata or action count exceeds its limit".into());
        }
        if self.max_stack == 0 || (!self.stackable && self.max_stack != 1) {
            return Err("Non-stackable items must have max_stack 1; stack size cannot be zero".into());
        }
        if self.tags.iter().any(|tag| tag.trim().is_empty() || tag.len() > 128) {
            return Err("Item tags must contain 1 to 128 bytes".into());
        }
        for (key, value) in &self.properties {
            if key.trim().is_empty() || key.len() > 128 {
                return Err("Item property name is invalid".into());
            }
            match value {
                PropertyValue::Number(number) if !number.is_finite() =>
                    return Err("Item numeric properties must be finite".into()),
                PropertyValue::Text(text) if text.len() > 4096 =>
                    return Err("Item text property is too long".into()),
                _ => {}
            }
        }
        if self.texture.as_ref().is_some_and(|path| path.len() > 1024) {
            return Err("Item texture reference is too long".into());
        }
        for action in &self.actions {
            action.validate()?;
        }
        if self.metadata_size() > 1_048_576 {
            return Err("Item definition metadata exceeds 1 MiB".into());
        }
        Ok(())
    }

    fn metadata_size(&self) -> usize {
        self.name.len()
            .saturating_add(self.tags.iter().map(String::len).sum::<usize>())
            .saturating_add(property_map_size(&self.properties))
            .saturating_add(self.actions.iter().fold(0usize, |total, action| {
                total.saturating_add(action.name.len()).saturating_add(property_map_size(&action.parameters))
            }))
            .saturating_add(self.texture.as_ref().map_or(0, String::len))
    }
}

/// Registry of arbitrary game-defined items, with stable IDs and unique names.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemRegistry {
    definitions: BTreeMap<ItemId, ItemDefinition>,
    names: BTreeMap<String, ItemId>,
}

impl Default for ItemRegistry {
    fn default() -> Self { Self::new() }
}

impl ItemRegistry {
    pub const MAX_DEFINITIONS: usize = 65_536;

    pub fn new() -> Self {
        Self { definitions: BTreeMap::new(), names: BTreeMap::new() }
    }

    pub fn register(&mut self, definition: ItemDefinition) -> Result<(), String> {
        self.validate()?;
        definition.validate()?;
        let current_bytes = self.definitions.values().fold(0usize, |total, item| total.saturating_add(item.metadata_size()));
        if current_bytes.saturating_add(definition.metadata_size()) > 64 * 1024 * 1024 {
            return Err("Item registry metadata exceeds 64 MiB".into());
        }
        if self.definitions.len() >= Self::MAX_DEFINITIONS {
            return Err("Item registry exceeds the limit of 65,536 definitions".into());
        }
        if self.definitions.contains_key(&definition.id) {
            return Err("An item with this ID is already registered".into());
        }
        let name = definition.name.to_lowercase();
        if self.names.contains_key(&name) {
            return Err("An item with this name is already registered".into());
        }
        self.names.insert(name, definition.id);
        self.definitions.insert(definition.id, definition);
        Ok(())
    }

    pub fn get(&self, id: ItemId) -> Option<&ItemDefinition> {
        self.definitions.get(&id)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&ItemDefinition> {
        self.names.get(&name.to_lowercase()).and_then(|id| self.get(*id))
    }

    pub fn iter(&self) -> impl Iterator<Item = &ItemDefinition> {
        self.definitions.values()
    }

    pub fn len(&self) -> usize { self.definitions.len() }

    pub fn is_empty(&self) -> bool { self.definitions.is_empty() }

    pub fn validate(&self) -> Result<(), String> {
        if self.definitions.len() > Self::MAX_DEFINITIONS || self.names.len() != self.definitions.len() {
            return Err("Item registry size or name index is inconsistent".into());
        }
        let mut unique_names = HashSet::new();
        let mut total_metadata_bytes = 0usize;
        for (id, definition) in &self.definitions {
            definition.validate()?;
            total_metadata_bytes = total_metadata_bytes.saturating_add(definition.metadata_size());
            if total_metadata_bytes > 64 * 1024 * 1024 {
                return Err("Item registry metadata exceeds 64 MiB".into());
            }
            if *id != definition.id || !unique_names.insert(definition.name.to_lowercase()) {
                return Err("Item registry contains inconsistent IDs or duplicate names".into());
            }
        }
        for (name, id) in &self.names {
            if self.definitions.get(id).map(|item| item.name.to_lowercase()).as_deref() != Some(name.as_str()) {
                return Err("Item registry name index is inconsistent".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod item_system_tests {
    use super::*;

    #[test]
    fn definitions_accept_game_owned_metadata_and_custom_actions() {
        let mut definition = ItemDefinition::new(ItemId(1001), "Definition A");
        definition.tags = vec!["custom.category".into()];
        definition.properties.insert("custom.value".into(), PropertyValue::Number(3.5));
        definition.actions.push(ItemAction::new("custom_action", BTreeMap::from([
            ("custom_parameter".into(), PropertyValue::Integer(42)),
        ])));

        let mut registry = ItemRegistry::new();
        registry.register(definition).unwrap();
        let stored = registry.get_by_name("definition a").unwrap();
        assert!(stored.has_tag("CUSTOM.CATEGORY"));
        assert_eq!(stored.actions[0].name, "custom_action");
        assert!(registry.validate().is_ok());
    }

    #[test]
    fn arbitrary_definitions_can_be_registered_and_stacked() {
        let mut registry = ItemRegistry::new();
        let mut first = ItemDefinition::new(ItemId(10), "Definition A");
        first.stackable = true;
        first.max_stack = 20;
        registry.register(first).unwrap();

        let second = ItemDefinition::new(ItemId(20), "Definition B");
        registry.register(second).unwrap();

        let mut inventory = crate::inventory::Inventory::new(3).unwrap();
        inventory.insert(ItemId(10), 5, &registry).unwrap();
        inventory.insert(ItemId(20), 1, &registry).unwrap();
        assert_eq!(inventory.count(ItemId(10)), 5);
        assert_eq!(inventory.count(ItemId(20)), 1);
        inventory.validate(&registry).unwrap();
    }

    #[test]
    fn arbitrary_action_parameters_are_accepted() {
        let mut definition = ItemDefinition::new(ItemId(3001), "Definition C");
        definition.actions.push(ItemAction::new("custom_operation", BTreeMap::from([
            ("text".into(), PropertyValue::Text("value".into())),
            ("count".into(), PropertyValue::Integer(3)),
            ("enabled".into(), PropertyValue::Bool(true)),
        ])));
        assert!(definition.validate().is_ok());
    }

    #[test]
    fn invalid_actions_and_properties_are_rejected() {
        let mut definition = ItemDefinition::new(ItemId(4001), "Definition D");
        definition.actions.push(ItemAction::new("", BTreeMap::new()));
        assert!(definition.validate().is_err());
        definition.actions.clear();
        definition.actions.push(ItemAction::new("custom_action", BTreeMap::from([
            ("value".into(), PropertyValue::Number(f64::INFINITY)),
        ])));
        assert!(definition.validate().is_err());
        definition.actions.clear();
        definition.properties.insert("invalid".into(), PropertyValue::Number(f64::INFINITY));
        assert!(definition.validate().is_err());
    }

    #[test]
    fn registry_rejects_duplicate_ids_and_names() {
        let mut registry = ItemRegistry::new();
        registry.register(ItemDefinition::new(ItemId(1), "Definition A")).unwrap();
        assert!(registry.register(ItemDefinition::new(ItemId(1), "Definition B")).is_err());
        assert!(registry.register(ItemDefinition::new(ItemId(2), "DEFINITION A")).is_err());
    }
}
