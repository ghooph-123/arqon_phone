use crate::camera::Camera2D;
use crate::world::{ChunkCoord, ChunkedTileWorld, PhysicsConfig, PlatformerBody, PlatformerInput, TerrainProfile, CHUNK_SIZE};
use crate::inventory::Inventory;
use crate::objects::{GameObjectRegistry, GameObjectStore};
use crate::{ItemAction, ItemDefinition, ItemId, ItemRegistry, PropertyValue, TileCollision, TileDefinition, TileId, TileRegistry};
use std::collections::BTreeMap;

fn placement_tile(action: &ItemAction) -> Option<TileId> {
    if action.name != "place_tile" { return None; }
    match action.parameters.get("tile_id") {
        Some(PropertyValue::Integer(id)) if *id > 0 && *id <= u32::MAX as i64 => Some(TileId(*id as u32)),
        _ => None,
    }
}
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct VisibleTile {
    pub x: i64,
    pub y: i64,
    pub id: TileId,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlatformerSession {
    pub registry: TileRegistry,
    #[serde(default)]
    pub item_registry: ItemRegistry,
    #[serde(default)]
    pub inventory: Inventory,
    #[serde(default)]
    pub object_registry: GameObjectRegistry,
    #[serde(default)]
    pub objects: GameObjectStore,
    pub terrain: TerrainProfile,
    pub world: ChunkedTileWorld,
    pub player: PlatformerBody,
    pub camera: Camera2D,
    pub physics: PhysicsConfig,
    #[serde(default)]
    pub paused: bool,
}

impl PlatformerSession {
    pub fn new(seed: u64, viewport_width: f32, viewport_height: f32) -> Result<Self, String> {
        let mut registry = TileRegistry::new();
        let mut item_registry = ItemRegistry::new();
        for (id, name, tile) in [
            (ItemId(1), "grass", TileId(1)),
            (ItemId(2), "dirt", TileId(2)),
            (ItemId(3), "stone", TileId(3)),
        ] {
            let mut item = ItemDefinition::new(id, name);
            item.stackable = true;
            item.max_stack = 999;
            item.actions.push(ItemAction::new("place_tile", BTreeMap::from([
                ("tile_id".into(), PropertyValue::Integer(tile.0 as i64)),
            ])));
            item_registry.register(item)?;
        }
        let mut grass = TileDefinition::new(TileId(1), "grass");
        grass.drop_item = Some(ItemId(1));
        grass.tags = vec!["terrain".into(), "surface".into()];
        grass.texture = Some("grass".into());
        registry.register(grass)?;
        let mut dirt = TileDefinition::new(TileId(2), "dirt");
        dirt.drop_item = Some(ItemId(2));
        dirt.tags = vec!["terrain".into(), "soil".into()];
        dirt.texture = Some("dirt".into());
        registry.register(dirt)?;
        let mut stone = TileDefinition::new(TileId(3), "stone");
        stone.drop_item = Some(ItemId(3));
        stone.tags = vec!["terrain".into(), "rock".into()];
        stone.texture = Some("stone".into());
        registry.register(stone)?;

        let terrain = TerrainProfile {
            seed,
            base_surface_y: 18,
            surface_variation: 3,
            surface_tile: TileId(1),
            soil_tile: TileId(2),
            deep_tile: TileId(3),
            soil_depth: 7,
        };
        terrain.validate(&registry)?;
        let world = ChunkedTileWorld::new(32, TileId::AIR, &registry)?;
        let spawn_surface = terrain.surface_y(5);
        let spawn_y = (spawn_surface as f32 - 3.0) * 32.0;
        let player = PlatformerBody::new(160.0, spawn_y, 10.0, 14.0)?;
        let mut camera = Camera2D::new(viewport_width, viewport_height, 8.0)?;
        camera.x = player.x - viewport_width * 0.5;
        camera.y = player.y - viewport_height * 0.5;
        let mut session = Self { registry, item_registry, inventory: Inventory::default(), object_registry: GameObjectRegistry::default(), objects: GameObjectStore::default(), terrain, world, player, camera, physics: PhysicsConfig::default(), paused: false };
        session.prepare_visible_world()?;
        Ok(session)
    }

    pub fn step(&mut self, input: PlatformerInput, delta_seconds: f32, viewport_width: f32, viewport_height: f32) -> Result<Vec<VisibleTile>, String> {
        if viewport_width.is_finite() && viewport_height.is_finite() && viewport_width > 0.0 && viewport_height > 0.0 {
            self.camera.viewport_width = viewport_width;
            self.camera.viewport_height = viewport_height;
        }
        if self.paused {
            return self.visible_tiles();
        }
        self.prepare_player_chunks()?;
        self.player.step(&self.world, &self.registry, input, self.physics, delta_seconds)?;
        if delta_seconds.is_finite() && delta_seconds > 0.0 {
            self.objects.step(delta_seconds)?;
        }
        self.camera.follow(self.player.x, self.player.y, delta_seconds)?;
        self.prepare_visible_world()?;
        self.visible_tiles()
    }

    /// Stops simulation updates while keeping the session and rendered world intact.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resumes simulation updates for this session.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Returns whether the session is currently paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Restores the session to its initial state using the same seed and viewport.
    pub fn reset(&mut self) -> Result<(), String> {
        let seed = self.terrain.seed;
        let width = self.camera.viewport_width;
        let height = self.camera.viewport_height;
        *self = Self::new(seed, width, height)?;
        Ok(())
    }

    /// Mines a reachable tile and transfers its configured drop into inventory.
    /// The world is changed only after the complete drop has been accepted.
    pub fn mine_tile(&mut self, x: i64, y: i64) -> Result<TileId, String> {
        if self.paused { return Err("Cannot mine while the game is paused".into()); }
        self.ensure_reachable_tile(x, y)?;
        let tile = self.world.get_generated(x, y, &self.terrain, &self.registry)?;
        if tile == TileId::AIR {
            return Err("Cannot mine empty space".into());
        }
        let definition = self.registry.get(tile)
            .ok_or_else(|| "Target tile is not registered".to_string())?;
        if !definition.mineable {
            return Err("This tile cannot be mined".into());
        }
        let drop = definition.drop_item
            .ok_or_else(|| "This tile has no configured item drop".to_string())?;
        self.inventory.insert(drop, 1, &self.item_registry)?;
        if let Err(error) = self.world.set(x, y, TileId::AIR, &self.registry) {
            let _ = self.inventory.remove(drop, 1, &self.item_registry);
            return Err(error);
        }
        Ok(tile)
    }

    /// Places the tile action associated with an item in inventory.
    /// The item is consumed only after the world accepts the placement.
    pub fn place_tile(&mut self, x: i64, y: i64, item: ItemId) -> Result<TileId, String> {
        if self.paused { return Err("Cannot place tiles while the game is paused".into()); }
        self.ensure_reachable_tile(x, y)?;
        let definition = self.item_registry.get(item)
            .ok_or_else(|| "Placement item is not registered".to_string())?;
        let tile = definition.actions.iter().find_map(placement_tile)
            .ok_or_else(|| "This item cannot place a tile".to_string())?;
        if tile == TileId::AIR || !self.registry.contains(tile) {
            return Err("Placement item refers to an invalid tile".into());
        }
        if self.world.get_generated(x, y, &self.terrain, &self.registry)? != TileId::AIR {
            return Err("Target cell is occupied".into());
        }
        let size = self.world.tile_size as f32;
        let left = x as f32 * size;
        let top = y as f32 * size;
        let overlaps_player = self.player.x + self.player.half_width > left
            && self.player.x - self.player.half_width < left + size
            && self.player.y + self.player.half_height > top
            && self.player.y - self.player.half_height < top + size;
        if overlaps_player {
            return Err("Cannot place a tile inside the player".into());
        }
        self.inventory.remove(item, 1, &self.item_registry)?;
        if let Err(error) = self.world.set(x, y, tile, &self.registry) {
            let _ = self.inventory.insert(item, 1, &self.item_registry);
            return Err(error);
        }
        Ok(tile)
    }

    fn ensure_reachable_tile(&self, x: i64, y: i64) -> Result<(), String> {
        let size = self.world.tile_size as f32;
        let center_x = (x as f32 + 0.5) * size;
        let center_y = (y as f32 + 0.5) * size;
        let reach = size * 5.0;
        let dx = center_x - self.player.x;
        let dy = center_y - self.player.y;
        if dx * dx + dy * dy > reach * reach {
            return Err("Target tile is out of interaction range".into());
        }
        Ok(())
    }

    pub fn visible_tiles(&self) -> Result<Vec<VisibleTile>, String> {
        let (left, top, right, bottom) = self.camera.visible_tile_bounds(self.world.tile_size, 1)?;
        let count = (right - left + 1).saturating_mul(bottom - top + 1);
        if count > 20_000 {
            return Err("Viewport requests too many tiles to render".into());
        }
        let mut tiles = Vec::with_capacity(count as usize);
        for y in top..=bottom {
            for x in left..=right {
                let id = self.world.get(x, y);
                if id != TileId::AIR {
                    tiles.push(VisibleTile { x, y, id });
                }
            }
        }
        Ok(tiles)
    }

    fn prepare_player_chunks(&mut self) -> Result<(), String> {
        let size = self.world.tile_size as f32;
        let min_x = ((self.player.x - self.player.half_width - size * 2.0) / size).floor() as i64;
        let max_x = ((self.player.x + self.player.half_width + size * 2.0) / size).floor() as i64;
        let min_y = ((self.player.y - self.player.half_height - size * 2.0) / size).floor() as i64;
        let max_y = ((self.player.y + self.player.half_height + size * 2.0) / size).floor() as i64;
        self.generate_chunk_range(min_x, min_y, max_x, max_y)
    }

    fn prepare_visible_world(&mut self) -> Result<(), String> {
        let (left, top, right, bottom) = self.camera.visible_tile_bounds(self.world.tile_size, 2)?;
        self.generate_chunk_range(left, top, right, bottom)
    }

    fn generate_chunk_range(&mut self, left: i64, top: i64, right: i64, bottom: i64) -> Result<(), String> {
        let first = ChunkCoord { x: left.div_euclid(CHUNK_SIZE as i64), y: top.div_euclid(CHUNK_SIZE as i64) };
        let last = ChunkCoord { x: right.div_euclid(CHUNK_SIZE as i64), y: bottom.div_euclid(CHUNK_SIZE as i64) };
        for cy in first.y..=last.y {
            for cx in first.x..=last.x {
                self.world.generate_chunk(ChunkCoord { x: cx, y: cy }, &self.terrain, &self.registry)?;
            }
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.registry.validate()?;
        self.item_registry.validate()?;
        self.inventory.validate(&self.item_registry)?;
        self.object_registry.validate()?;
        self.objects.validate(&self.object_registry)?;
        for tile in self.registry.iter() {
            if tile.drop_item.is_some_and(|item| self.item_registry.get(item).is_none()) {
                return Err(format!("Tile '{}' references an unregistered drop item", tile.name));
            }
        }
        for item in self.item_registry.iter() {
            for action in &item.actions {
                if action.name == "place_tile" {
                    let tile = placement_tile(action)
                        .ok_or_else(|| format!("Item '{}' has invalid placement action data", item.name))?;
                    if tile == TileId::AIR || !self.registry.contains(tile) {
                        return Err(format!("Item '{}' references an unregistered placement tile", item.name));
                    }
                }
            }
        }
        self.terrain.validate(&self.registry)?;
        self.world.validate(&self.registry)?;
        self.camera.validate()?;
        self.physics.validate()?;
        if !self.player.x.is_finite() || !self.player.y.is_finite()
            || !self.player.velocity_x.is_finite() || !self.player.velocity_y.is_finite()
            || self.player.half_width <= 0.0 || self.player.half_height <= 0.0
        {
            return Err("Platformer player state is invalid".into());
        }
        Ok(())
    }

    pub fn block_collision(&self, id: TileId) -> Option<TileCollision> {
        self.registry.get(id).map(|definition| definition.collision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_adds_the_configured_drop_and_removes_the_tile() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        let x = 5;
        let y = session.terrain.surface_y(x);
        let original = session.world.get_generated(x, y, &session.terrain, &session.registry).unwrap();
        assert_ne!(original, TileId::AIR);
        assert_eq!(session.mine_tile(x, y), Ok(original));
        assert_eq!(session.world.get(x, y), TileId::AIR);
        assert_eq!(session.inventory.count(ItemId(original.0 as u64)), 1);
        session.validate().unwrap();
    }

    #[test]
    fn placement_consumes_inventory_only_after_success() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        let x = 5;
        let y = session.terrain.surface_y(x);
        let original = session.world.get_generated(x, y, &session.terrain, &session.registry).unwrap();
        let drop = session.registry.get(original).unwrap().drop_item.unwrap();
        session.mine_tile(x, y).unwrap();
        assert_eq!(session.inventory.count(drop), 1);
        assert_eq!(session.place_tile(x, y, drop), Ok(original));
        assert_eq!(session.world.get(x, y), original);
        assert_eq!(session.inventory.count(drop), 0);
        session.validate().unwrap();
    }

    #[test]
    fn interaction_rejects_out_of_range_and_player_overlap() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        assert!(session.mine_tile(1000, 1000).is_err());
        let drop = ItemId(1);
        session.inventory.insert(drop, 1, &session.item_registry).unwrap();
        let player_tile_x = (session.player.x / session.world.tile_size as f32).floor() as i64;
        let player_tile_y = (session.player.y / session.world.tile_size as f32).floor() as i64;
        assert!(session.place_tile(player_tile_x, player_tile_y, drop).is_err());
        assert_eq!(session.inventory.count(drop), 1);
    }

    #[test]
    fn platformer_session_round_trips_through_json() {
        let session = PlatformerSession::new(99, 640.0, 360.0).unwrap();
        let encoded = serde_json::to_string(&session).expect("session must serialize for WASM");
        let decoded: PlatformerSession = serde_json::from_str(&encoded).expect("session must deserialize for WASM");
        assert_eq!(decoded, session);
    }

    #[test]
    fn older_serialized_sessions_default_to_unpaused() {
        let session = PlatformerSession::new(99, 640.0, 360.0).unwrap();
        let mut encoded = serde_json::to_value(&session).unwrap();
        encoded.as_object_mut().unwrap().remove("paused");
        let decoded: PlatformerSession = serde_json::from_value(encoded).unwrap();
        assert!(!decoded.is_paused());
    }

    #[test]
    fn session_generates_a_world_and_visible_tiles() {
        let session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        assert!(!session.visible_tiles().unwrap().is_empty());
        assert!(session.world.chunk_count() > 0);
        session.validate().unwrap();
    }

    #[test]
    fn session_step_moves_player_and_updates_camera() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        let start_x = session.player.x;
        let start_camera_x = session.camera.x;
        for _ in 0..30 {
            session.step(PlatformerInput { move_x: 1.0, jump: false }, 1.0 / 60.0, 640.0, 360.0).unwrap();
        }
        assert!(session.player.x > start_x);
        assert!(session.camera.x > start_camera_x);
    }

    #[test]
    fn paused_session_does_not_advance_player_or_camera() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        session.pause();
        let player = session.player;
        let camera = session.camera;
        for _ in 0..30 {
            session.step(PlatformerInput { move_x: 1.0, jump: true }, 1.0 / 60.0, 640.0, 360.0).unwrap();
        }
        assert_eq!(session.player, player);
        assert_eq!(session.camera, camera);
        assert!(session.is_paused());
    }

    #[test]
    fn resumed_session_advances_again() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        session.pause();
        session.resume();
        let start_x = session.player.x;
        session.step(PlatformerInput { move_x: 1.0, jump: false }, 1.0 / 60.0, 640.0, 360.0).unwrap();
        assert!(session.player.x > start_x);
        assert!(!session.is_paused());
    }

    #[test]
    fn reset_restores_seeded_initial_session_and_unpauses() {
        let mut session = PlatformerSession::new(42, 640.0, 360.0).unwrap();
        let initial = session.clone();
        for _ in 0..30 {
            session.step(PlatformerInput { move_x: 1.0, jump: true }, 1.0 / 60.0, 640.0, 360.0).unwrap();
        }
        session.pause();
        session.reset().unwrap();
        assert_eq!(session, initial);
        assert!(!session.is_paused());
    }

    #[test]
    fn session_world_extends_beyond_initial_viewport() {
        let mut session = PlatformerSession::new(7, 320.0, 180.0).unwrap();
        for _ in 0..300 {
            session.step(PlatformerInput { move_x: 1.0, jump: false }, 1.0 / 60.0, 320.0, 180.0).unwrap();
        }
        assert!(session.player.x > 320.0);
        assert!(session.camera.x > 0.0);
        assert!(session.world.chunk_count() >= 2);
    }
}
