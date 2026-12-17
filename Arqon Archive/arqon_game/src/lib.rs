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
pub mod platformer;
pub mod runtime;
pub mod render;
pub mod scenes;
pub mod session;
pub mod snapshot;
pub mod systems;
pub mod save;
pub mod world;

/// Stable numeric identifier for a tile definition.
/// ID 0 is reserved for empty space; every other ID is user-defined.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileId(pub u32);

impl TileId {
    pub const AIR: Self = Self(0);
}

/// Describes collision behavior independently from the tile's visual identity.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TileCollision {
    None,
    Solid,
    OneWay,
}

/// A reusable, user-defined material/block definition.
/// Developers can add arbitrary materials without changing the engine.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TileDefinition {
    pub id: TileId,
    pub name: String,
    #[serde(default)]
    pub drop_item: Option<ItemId>,
    pub collision: TileCollision,
    pub mineable: bool,
    pub hardness: f32,
    pub texture: Option<String>,
    pub tags: Vec<String>,
    /// Namespaced extension data for game-specific systems (e.g. "temperature", "emits_light").
    pub custom_properties: BTreeMap<String, String>,
}

impl TileDefinition {
    pub fn new(id: TileId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            drop_item: None,
            collision: TileCollision::Solid,
            mineable: true,
            hardness: 1.0,
            texture: None,
            tags: Vec::new(),
            custom_properties: BTreeMap::new(),
        }
    }

    pub fn is_solid(&self) -> bool {
        matches!(self.collision, TileCollision::Solid | TileCollision::OneWay)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id == TileId::AIR {
            return Err("Tile ID 0 is reserved for air".into());
        }
        if self.name.trim().is_empty() || self.name.len() > 128 {
            return Err("Tile name must contain 1 to 128 bytes".into());
        }
        if !self.hardness.is_finite() || self.hardness < 0.0 {
            return Err("Tile hardness must be finite and non-negative".into());
        }
        if self.tags.len() > 128 || self.custom_properties.len() > 256 {
            return Err("Tile metadata exceeds the supported entry limit".into());
        }
        if self.tags.iter().any(|tag| tag.trim().is_empty() || tag.len() > 128) {
            return Err("Tile tags must contain 1 to 128 bytes".into());
        }
        if self.custom_properties.iter().any(|(key, value)| {
            key.trim().is_empty() || key.len() > 128 || value.len() > 4096
        }) {
            return Err("Custom tile properties exceed the supported size".into());
        }
        if self.texture.as_ref().is_some_and(|path| path.len() > 1024) {
            return Err("Tile texture reference is too long".into());
        }
        Ok(())
    }
}

/// Registry of all materials available to a game. The built-in air entry is
/// the only predefined material; every other definition is supplied by a game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TileRegistry {
    definitions: BTreeMap<TileId, TileDefinition>,
    names: BTreeMap<String, TileId>,
}

impl Default for TileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TileRegistry {
    pub const MAX_DEFINITIONS: usize = 65_536;

    pub fn new() -> Self {
        Self {
            definitions: BTreeMap::new(),
            names: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, definition: TileDefinition) -> Result<(), String> {
        definition.validate()?;
        if self.definitions.len() >= Self::MAX_DEFINITIONS {
            return Err("Tile registry exceeds the limit of 65,536 definitions".into());
        }
        if self.definitions.contains_key(&definition.id) {
            return Err("A tile with this ID is already registered".into());
        }
        let normalized_name = definition.name.to_lowercase();
        if self.names.contains_key(&normalized_name) {
            return Err("A tile with this name is already registered".into());
        }
        self.names.insert(normalized_name, definition.id);
        self.definitions.insert(definition.id, definition);
        Ok(())
    }

    pub fn get(&self, id: TileId) -> Option<&TileDefinition> {
        self.definitions.get(&id)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&TileDefinition> {
        self.names.get(&name.to_lowercase()).and_then(|id| self.get(*id))
    }

    pub fn contains(&self, id: TileId) -> bool {
        id == TileId::AIR || self.definitions.contains_key(&id)
    }

    pub fn len(&self) -> usize {
        self.definitions.len() + 1
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &TileDefinition> {
        self.definitions.values()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.definitions.len() > Self::MAX_DEFINITIONS {
            return Err("Tile registry exceeds the definition limit".into());
        }
        let mut names = HashSet::new();
        for (id, definition) in &self.definitions {
            definition.validate()?;
            if *id != definition.id || !names.insert(definition.name.to_lowercase()) {
                return Err("Tile registry contains inconsistent IDs or duplicate names".into());
            }
        }
        if self.names.len() != self.definitions.len() {
            return Err("Tile registry name index is inconsistent".into());
        }
        for (name, id) in &self.names {
            if self.definitions.get(id).map(|d| d.name.to_lowercase()).as_deref() != Some(name.as_str()) {
                return Err("Tile registry name index is inconsistent".into());
            }
        }
        Ok(())
    }
}

/// A bounded, row-major tile grid. The map stores IDs, not a hard-coded
/// enum, so any game-defined material can be used in any cell.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TileMap {
    pub width: u32,
    pub height: u32,
    pub tile_size: u16,
    tiles: Vec<TileId>,
}

impl TileMap {
    pub const MAX_DIMENSION: u32 = 4096;
    pub const MAX_TILES: usize = 1_000_000;
    pub const MAX_TILE_SIZE: u16 = 256;

    pub fn new(width: u32, height: u32, tile_size: u16, fill: TileId, registry: &TileRegistry) -> Result<Self, String> {
        if width == 0 || height == 0 || width > Self::MAX_DIMENSION || height > Self::MAX_DIMENSION {
            return Err("Tile map dimensions must be between 1 and 4096".into());
        }
        if tile_size == 0 || tile_size > Self::MAX_TILE_SIZE {
            return Err("Tile size must be between 1 and 256".into());
        }
        if !registry.contains(fill) {
            return Err("Fill tile is not registered".into());
        }
        let count = (width as usize).checked_mul(height as usize)
            .ok_or_else(|| "Tile map size overflow".to_string())?;
        if count > Self::MAX_TILES {
            return Err("Tile map exceeds the limit of 1,000,000 tiles".into());
        }
        Ok(Self { width, height, tile_size, tiles: vec![fill; count] })
    }

    pub fn get(&self, x: u32, y: u32) -> Option<TileId> {
        self.index(x, y).and_then(|index| self.tiles.get(index).copied())
    }

    pub fn set(&mut self, x: u32, y: u32, tile: TileId, registry: &TileRegistry) -> Result<(), String> {
        if !registry.contains(tile) {
            return Err("Tile ID is not registered".into());
        }
        let index = self.index(x, y).ok_or_else(|| "Tile coordinates are outside the map".to_string())?;
        self.tiles[index] = tile;
        Ok(())
    }

    /// Mine a tile using its registered material properties.
    pub fn mine(&mut self, x: u32, y: u32, registry: &TileRegistry) -> Result<TileId, String> {
        let index = self.index(x, y).ok_or_else(|| "Tile coordinates are outside the map".to_string())?;
        let tile = self.tiles[index];
        if tile == TileId::AIR {
            return Err("Cannot mine an empty tile".into());
        }
        let definition = registry.get(tile).ok_or_else(|| "Tile ID is not registered".to_string())?;
        if !definition.mineable {
            return Err("This tile cannot be mined".into());
        }
        self.tiles[index] = TileId::AIR;
        Ok(tile)
    }

    /// Place any registered non-air material into an empty cell.
    pub fn place(&mut self, x: u32, y: u32, tile: TileId, registry: &TileRegistry) -> Result<(), String> {
        if tile == TileId::AIR || !registry.contains(tile) {
            return Err("Cannot place air or an unregistered tile".into());
        }
        let index = self.index(x, y).ok_or_else(|| "Tile coordinates are outside the map".to_string())?;
        if self.tiles[index] != TileId::AIR {
            return Err("Cannot place a block into an occupied tile".into());
        }
        self.tiles[index] = tile;
        Ok(())
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn validate(&self, registry: &TileRegistry) -> Result<(), String> {
        if self.width == 0 || self.height == 0 || self.width > Self::MAX_DIMENSION || self.height > Self::MAX_DIMENSION {
            return Err("Tile map dimensions must be between 1 and 4096".into());
        }
        if self.tile_size == 0 || self.tile_size > Self::MAX_TILE_SIZE {
            return Err("Tile size must be between 1 and 256".into());
        }
        let expected = (self.width as usize).checked_mul(self.height as usize)
            .ok_or_else(|| "Tile map size overflow".to_string())?;
        if expected > Self::MAX_TILES || self.tiles.len() != expected {
            return Err("Tile data length does not match map dimensions or exceeds the limit".into());
        }
        if self.tiles.iter().any(|id| !registry.contains(*id)) {
            return Err("Tile map contains an unregistered tile ID".into());
        }
        Ok(())
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height { return None; }
        (y as usize).checked_mul(self.width as usize)?.checked_add(x as usize)
    }
}

#[cfg(test)]
mod tile_map_tests {
    use super::*;

    fn registry() -> TileRegistry {
        let mut registry = TileRegistry::new();
        registry.register(TileDefinition::new(TileId(1), "stone")).unwrap();
        registry.register(TileDefinition::new(TileId(2), "grass")).unwrap();
        registry
    }

    #[test]
    fn registry_accepts_arbitrary_game_defined_materials() {
        let mut registry = TileRegistry::new();
        let mut lava = TileDefinition::new(TileId(9001), "Lava");
        lava.collision = TileCollision::None;
        lava.hardness = 0.0;
        lava.tags = vec!["hazard".into(), "liquid".into()];
        lava.custom_properties.insert("damage_per_second".into(), "25".into());
        lava.texture = Some("textures/world/lava.png".into());
        registry.register(lava).unwrap();

        let mut alien = TileDefinition::new(TileId(4_000_000), "AlienFlesh");
        alien.mineable = false;
        alien.collision = TileCollision::OneWay;
        registry.register(alien).unwrap();

        assert_eq!(registry.get_by_name("lava").unwrap().id, TileId(9001));
        assert_eq!(registry.get(TileId(4_000_000)).unwrap().mineable, false);
        assert!(registry.validate().is_ok());
    }

    #[test]
    fn registry_rejects_duplicate_ids_names_and_invalid_definitions() {
        let mut registry = registry();
        assert!(registry.register(TileDefinition::new(TileId(1), "marble")).is_err());
        assert!(registry.register(TileDefinition::new(TileId(3), "STONE")).is_err());
        let mut invalid = TileDefinition::new(TileId(3), "invalid");
        invalid.hardness = f32::NAN;
        assert!(registry.register(invalid).is_err());
        assert!(registry.register(TileDefinition::new(TileId::AIR, "void")).is_err());
    }

    #[test]
    fn map_stores_arbitrary_ids_and_checks_registry() {
        let registry = registry();
        let mut map = TileMap::new(4, 3, 16, TileId::AIR, &registry).unwrap();
        map.set(2, 1, TileId(1), &registry).unwrap();
        assert_eq!(map.get(2, 1), Some(TileId(1)));
        assert!(map.set(0, 0, TileId(777), &registry).is_err());
        assert_eq!(map.tile_count(), 12);
    }

    #[test]
    fn mining_and_placing_work_with_user_defined_materials() {
        let mut registry = registry();
        let mut crystal = TileDefinition::new(TileId(777_777), "moon_crystal");
        crystal.hardness = 8.5;
        registry.register(crystal).unwrap();
        let mut map = TileMap::new(2, 2, 16, TileId::AIR, &registry).unwrap();

        map.place(1, 1, TileId(777_777), &registry).unwrap();
        assert_eq!(map.mine(1, 1, &registry), Ok(TileId(777_777)));
        assert_eq!(map.get(1, 1), Some(TileId::AIR));
    }

    #[test]
    fn unmineable_tiles_and_unregistered_map_ids_are_rejected() {
        let mut registry = registry();
        let mut bedrock = TileDefinition::new(TileId(90), "bedrock");
        bedrock.mineable = false;
        registry.register(bedrock).unwrap();
        let mut map = TileMap::new(2, 2, 16, TileId(90), &registry).unwrap();
        assert!(map.mine(0, 0, &registry).is_err());
        assert!(map.place(1, 1, TileId(999), &registry).is_err());
        assert!(map.validate(&registry).is_ok());
    }

    #[test]
    fn map_rejects_out_of_bounds_and_oversized_dimensions() {
        let registry = registry();
        assert!(TileMap::new(0, 4, 16, TileId::AIR, &registry).is_err());
        assert!(TileMap::new(4097, 1, 16, TileId::AIR, &registry).is_err());
        assert!(TileMap::new(1024, 1024, 16, TileId::AIR, &registry).is_err());
        assert!(TileMap::new(4, 4, 0, TileId::AIR, &registry).is_err());
        assert!(TileMap::new(4, 4, 257, TileId::AIR, &registry).is_err());
    }
}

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

/// Effects that an item action may request from the host game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemEffect {
    RestoreHealth { amount: f32 },
    RestoreStamina { amount: f32 },
    ApplyStatus { status: String, duration_seconds: f32, magnitude: f32 },
    Custom { name: String, parameters: BTreeMap<String, PropertyValue> },
}

/// Declarative actions an item can perform. Custom actions let each game
/// define behavior without requiring a new engine enum variant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ItemAction {
    MeleeAttack { damage: f32, range: f32, knockback: f32, cooldown_seconds: f32 },
    Consume { effects: Vec<ItemEffect>, cooldown_seconds: f32 },
    PlaceTile { tile: TileId, cooldown_seconds: f32 },
    MineTile { power: f32, cooldown_seconds: f32 },
    Throw { speed: f32, damage: f32, cooldown_seconds: f32 },
    Interact { interaction: String, cooldown_seconds: f32 },
    Equip { slot: String },
    Custom { name: String, parameters: BTreeMap<String, PropertyValue> },
}

impl ItemAction {
    fn validate(&self) -> Result<(), String> {
        let finite_non_negative = |v: f32| v.is_finite() && v >= 0.0;
        match self {
            Self::MeleeAttack { damage, range, knockback, cooldown_seconds } => {
                if !finite_non_negative(*damage) || !finite_non_negative(*range)
                    || !finite_non_negative(*knockback) || !finite_non_negative(*cooldown_seconds) {
                    return Err("Melee attack values must be finite and non-negative".into());
                }
            }
            Self::Consume { effects, cooldown_seconds } => {
                if !finite_non_negative(*cooldown_seconds) || effects.len() > 128 {
                    return Err("Consume action exceeds limits or has invalid cooldown".into());
                }
                for effect in effects {
                    match effect {
                        ItemEffect::RestoreHealth { amount } | ItemEffect::RestoreStamina { amount }
                            if !finite_non_negative(*amount) => return Err("Item effect amount must be finite and non-negative".into()),
                        ItemEffect::ApplyStatus { status, duration_seconds, magnitude }
                            if status.trim().is_empty() || status.len() > 128
                                || !finite_non_negative(*duration_seconds) || !magnitude.is_finite() =>
                            return Err("Status effect contains invalid values".into()),
                        ItemEffect::Custom { name, parameters } =>
                            validate_custom_action(name, parameters)?,
                        _ => {}
                    }
                }
            }
            Self::PlaceTile { tile, cooldown_seconds } => {
                if *tile == TileId::AIR || !finite_non_negative(*cooldown_seconds) {
                    return Err("Place-tile action requires a non-air tile and valid cooldown".into());
                }
            }
            Self::MineTile { power, cooldown_seconds } => {
                if !finite_non_negative(*power) || !finite_non_negative(*cooldown_seconds) {
                    return Err("Mine-tile values must be finite and non-negative".into());
                }
            }
            Self::Throw { speed, damage, cooldown_seconds } => {
                if !finite_non_negative(*speed) || !finite_non_negative(*damage)
                    || !finite_non_negative(*cooldown_seconds) {
                    return Err("Throw values must be finite and non-negative".into());
                }
            }
            Self::Interact { interaction, cooldown_seconds } => {
                if interaction.trim().is_empty() || interaction.len() > 128 || !finite_non_negative(*cooldown_seconds) {
                    return Err("Interaction action contains invalid values".into());
                }
            }
            Self::Equip { slot } => {
                if slot.trim().is_empty() || slot.len() > 64 {
                    return Err("Equipment slot must contain 1 to 64 bytes".into());
                }
            }
            Self::Custom { name, parameters } => validate_custom_action(name, parameters)?,
        }
        Ok(())
    }
}

fn validate_custom_action(name: &str, parameters: &BTreeMap<String, PropertyValue>) -> Result<(), String> {
    if name.trim().is_empty() || name.len() > 128 || parameters.len() > 256 {
        return Err("Custom action name or parameter count is invalid".into());
    }
    for (key, value) in parameters {
        if key.trim().is_empty() || key.len() > 128 {
            return Err("Custom action parameter name is invalid".into());
        }
        match value {
            PropertyValue::Number(number) if !number.is_finite() =>
                return Err("Custom numeric properties must be finite".into()),
            PropertyValue::Text(text) if text.len() > 4096 =>
                return Err("Custom text property is too long".into()),
            _ => {}
        }
    }
    Ok(())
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
        Ok(())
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
        definition.validate()?;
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
        for (id, definition) in &self.definitions {
            definition.validate()?;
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
    fn custom_items_support_tags_properties_and_multiple_actions() {
        let mut sword = ItemDefinition::new(ItemId(1001), "Void Sword");
        sword.tags = vec!["item.weapon".into(), "item.melee".into(), "damage.slashing".into()];
        sword.properties.insert("rarity".into(), PropertyValue::Text("legendary".into()));
        sword.properties.insert("weight".into(), PropertyValue::Number(3.5));
        sword.actions.push(ItemAction::MeleeAttack {
            damage: 42.0, range: 48.0, knockback: 8.0, cooldown_seconds: 0.35,
        });
        sword.actions.push(ItemAction::Custom {
            name: "release_void_wave".into(),
            parameters: BTreeMap::new(),
        });

        let mut registry = ItemRegistry::new();
        registry.register(sword).unwrap();
        let item = registry.get_by_name("void sword").unwrap();
        assert!(item.has_tag("ITEM.WEAPON"));
        assert_eq!(item.actions.len(), 2);
        assert!(registry.validate().is_ok());
    }

    #[test]
    fn consumables_can_define_multiple_effects() {
        let mut potion = ItemDefinition::new(ItemId(2001), "Healing Potion");
        potion.tags = vec!["item.consumable".into(), "item.potion".into()];
        potion.stackable = true;
        potion.max_stack = 20;
        potion.actions.push(ItemAction::Consume {
            effects: vec![
                ItemEffect::RestoreHealth { amount: 50.0 },
                ItemEffect::ApplyStatus { status: "regeneration".into(), duration_seconds: 5.0, magnitude: 2.0 },
            ],
            cooldown_seconds: 1.0,
        });
        let mut registry = ItemRegistry::new();
        registry.register(potion).unwrap();
        assert!(registry.get(ItemId(2001)).unwrap().has_tag("item.consumable"));
    }

    #[test]
    fn custom_actions_allow_game_specific_behaviors() {
        let mut item = ItemDefinition::new(ItemId(3001), "Portal Key");
        item.tags.push("item.quest".into());
        item.actions.push(ItemAction::Custom {
            name: "open_dimension_gate".into(),
            parameters: BTreeMap::from([
                ("destination".into(), PropertyValue::Text("moon".into())),
                ("charges".into(), PropertyValue::Integer(3)),
            ]),
        });
        assert!(item.validate().is_ok());
    }

    #[test]
    fn invalid_actions_and_properties_are_rejected() {
        let mut item = ItemDefinition::new(ItemId(4001), "Broken Wand");
        item.actions.push(ItemAction::MeleeAttack {
            damage: f32::NAN, range: 10.0, knockback: 0.0, cooldown_seconds: 1.0,
        });
        assert!(item.validate().is_err());
        item.actions.clear();
        item.properties.insert("bad_number".into(), PropertyValue::Number(f64::INFINITY));
        assert!(item.validate().is_err());
    }

    #[test]
    fn item_registry_rejects_duplicate_ids_and_names() {
        let mut registry = ItemRegistry::new();
        registry.register(ItemDefinition::new(ItemId(1), "Torch")).unwrap();
        assert!(registry.register(ItemDefinition::new(ItemId(1), "Lantern")).is_err());
        assert!(registry.register(ItemDefinition::new(ItemId(2), "TORCH")).is_err());
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub speed: f32,
    pub dash_speed: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Collectible {
    pub x: f32,
    pub y: f32,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameWorld {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub player: Player,
    pub walls: Vec<Rect>,
    pub crystals: Vec<Collectible>,
    pub exit: Point,
    pub collected: usize,
    pub won: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GameInput {
    pub x: f32,
    pub y: f32,
    pub dash: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum GameEvent {
    Collected { index: usize, total: usize },
    Victory,
}

impl GameWorld {
    pub fn validate(&self) -> Result<(), String> {
        let finite = |value: f32| value.is_finite();
        if !finite(self.width) || !finite(self.height) || self.width <= 0.0 || self.height <= 0.0
            || self.width > 1_000_000.0 || self.height > 1_000_000.0
        {
            return Err("World dimensions must be finite, positive, and at most 1,000,000".into());
        }
        if !finite(self.player.x) || !finite(self.player.y) || !finite(self.player.radius)
            || !finite(self.player.speed) || !finite(self.player.dash_speed)
            || self.player.radius < 0.0 || self.player.speed < 0.0 || self.player.dash_speed < 0.0
        {
            return Err("Player position, radius, and speeds must be finite and non-negative".into());
        }
        if !finite(self.exit.x) || !finite(self.exit.y) {
            return Err("Exit coordinates must be finite".into());
        }
        for wall in &self.walls {
            if !finite(wall.x) || !finite(wall.y) || !finite(wall.width) || !finite(wall.height)
                || wall.width < 0.0 || wall.height < 0.0
            {
                return Err("Wall coordinates and dimensions must be finite; dimensions cannot be negative".into());
            }
        }
        for crystal in &self.crystals {
            if !finite(crystal.x) || !finite(crystal.y) {
                return Err("Collectible coordinates must be finite".into());
            }
        }
        if self.collected > self.crystals.len() {
            return Err("Collected count cannot exceed the number of collectibles".into());
        }
        Ok(())
    }

    pub fn step(&mut self, input: GameInput, delta_seconds: f32) -> Vec<GameEvent> {
        if self.won || !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Vec::new();
        }

        let dt = delta_seconds.min(0.05);
        let mut dx = finite_axis(input.x);
        let mut dy = finite_axis(input.y);
        let magnitude = (dx * dx + dy * dy).sqrt();
        if magnitude > 1.0 {
            dx /= magnitude;
            dy /= magnitude;
        }

        let speed = if input.dash { self.player.dash_speed } else { self.player.speed };
        let radius = self.player.radius.max(0.0);
        let next_x = (self.player.x + dx * speed * dt).clamp(radius, (self.width - radius).max(radius));
        let next_y = (self.player.y + dy * speed * dt).clamp(radius, (self.height - radius).max(radius));

        if !self.collides(next_x, self.player.y, radius) {
            self.player.x = next_x;
        }
        if !self.collides(self.player.x, next_y, radius) {
            self.player.y = next_y;
        }

        let mut events = Vec::new();
        for (index, crystal) in self.crystals.iter_mut().enumerate() {
            if crystal.active && distance(self.player.x, self.player.y, crystal.x, crystal.y) < radius + 10.0 {
                crystal.active = false;
                self.collected += 1;
                events.push(GameEvent::Collected { index, total: self.collected });
            }
        }

        if self.collected == self.crystals.len()
            && distance(self.player.x, self.player.y, self.exit.x, self.exit.y) < radius + 19.0
        {
            self.won = true;
            events.push(GameEvent::Victory);
        }

        events
    }

    fn collides(&self, x: f32, y: f32, radius: f32) -> bool {
        self.walls.iter().any(|wall| {
            let closest_x = x.clamp(wall.x, wall.x + wall.width);
            let closest_y = y.clamp(wall.y, wall.y + wall.height);
            let dx = x - closest_x;
            let dy = y - closest_y;
            dx * dx + dy * dy < radius * radius
        })
    }
}

fn finite_axis(value: f32) -> f32 {
    if value.is_finite() { value.clamp(-1.0, 1.0) } else { 0.0 }
}

fn distance(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    ((x1 - x2).powi(2) + (y1 - y2).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> GameWorld {
        GameWorld {
            title: "Test".into(),
            width: 200.0,
            height: 120.0,
            player: Player { x: 20.0, y: 60.0, radius: 8.0, speed: 100.0, dash_speed: 200.0 },
            walls: vec![Rect { x: 50.0, y: 40.0, width: 12.0, height: 40.0 }],
            crystals: vec![Collectible { x: 90.0, y: 60.0, active: true }],
            exit: Point { x: 170.0, y: 60.0 },
            collected: 0,
            won: false,
        }
    }

    #[test]
    fn movement_is_applied_by_runtime() {
        let mut world = world();
        world.step(GameInput { x: 1.0, y: 0.0, dash: false }, 0.1);
        assert!(world.player.x > 20.0);
    }

    #[test]
    fn player_cannot_cross_wall() {
        let mut world = world();
        for _ in 0..30 {
            world.step(GameInput { x: 1.0, y: 0.0, dash: false }, 0.05);
        }
        assert!(world.player.x <= 42.1);
    }

    #[test]
    fn collectible_state_is_owned_by_runtime() {
        let mut world = world();
        world.player.x = 82.0;
        let events = world.step(GameInput::default(), 0.016);
        assert_eq!(world.collected, 1);
        assert!(!world.crystals[0].active);
        assert_eq!(events, vec![GameEvent::Collected { index: 0, total: 1 }]);
    }

    #[test]
    fn victory_is_emitted_after_collecting_everything_and_reaching_exit() {
        let mut world = world();
        world.crystals[0].active = false;
        world.collected = 1;
        world.player.x = 160.0;
        let events = world.step(GameInput::default(), 0.016);
        assert!(world.won);
        assert_eq!(events, vec![GameEvent::Victory]);
    }

    #[test]
    fn invalid_world_geometry_is_rejected() {
        let mut world = world();
        world.walls[0].width = -5.0;
        assert!(world.validate().unwrap_err().contains("Wall"));
        world.walls[0].width = 5.0;
        world.width = f32::INFINITY;
        assert!(world.validate().unwrap_err().contains("World dimensions"));
    }

    #[test]
    fn invalid_delta_and_non_finite_input_are_safe() {
        let mut world = world();
        let initial = world.player.clone();
        world.step(GameInput { x: f32::NAN, y: f32::INFINITY, dash: false }, f32::NAN);
        assert_eq!(world.player, initial);
        world.step(GameInput { x: f32::NAN, y: f32::INFINITY, dash: false }, 0.016);
        assert_eq!(world.player, initial);
    }
}
