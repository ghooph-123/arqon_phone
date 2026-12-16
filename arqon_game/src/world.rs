use crate::{TileCollision, TileId, TileRegistry};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Side length of a world chunk, measured in tiles.
pub const CHUNK_SIZE: usize = 32;
const CHUNK_TILE_COUNT: usize = CHUNK_SIZE * CHUNK_SIZE;

/// Signed chunk coordinate. Negative coordinates are supported.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkCoord {
    pub x: i64,
    pub y: i64,
}

/// A fixed-size region of a larger world.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TileChunk {
    tiles: Vec<TileId>,
}

impl TileChunk {
    fn filled(fill: TileId) -> Self {
        Self { tiles: vec![fill; CHUNK_TILE_COUNT] }
    }

    pub fn get(&self, local_x: usize, local_y: usize) -> Option<TileId> {
        if local_x >= CHUNK_SIZE || local_y >= CHUNK_SIZE {
            return None;
        }
        self.tiles.get(local_y * CHUNK_SIZE + local_x).copied()
    }

    fn set(&mut self, local_x: usize, local_y: usize, tile: TileId) {
        self.tiles[local_y * CHUNK_SIZE + local_x] = tile;
    }

    fn is_uniform(&self, tile: TileId) -> bool {
        self.tiles.iter().all(|entry| *entry == tile)
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }
}


/// Configuration for deterministic, seed-based side-view terrain generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TerrainProfile {
    pub seed: u64,
    pub base_surface_y: i64,
    pub surface_variation: i64,
    pub surface_tile: TileId,
    pub soil_tile: TileId,
    pub deep_tile: TileId,
    pub soil_depth: i64,
}

impl TerrainProfile {
    pub fn validate(&self, registry: &TileRegistry) -> Result<(), String> {
        if self.surface_variation < 0 || self.surface_variation > 100_000 {
            return Err("Surface variation must be between 0 and 100000".into());
        }
        if self.soil_depth < 1 || self.soil_depth > 100_000 {
            return Err("Soil depth must be between 1 and 100000".into());
        }
        for tile in [self.surface_tile, self.soil_tile, self.deep_tile] {
            if tile == TileId::AIR || !registry.contains(tile) {
                return Err("Terrain layers must use registered non-air tiles".into());
            }
        }
        Ok(())
    }

    pub fn surface_y(&self, world_x: i64) -> i64 {
        const SCALE: i64 = 64;
        let segment = world_x.div_euclid(SCALE);
        let offset = world_x.rem_euclid(SCALE);
        let a = self.noise_value(segment);
        let b = self.noise_value(segment.saturating_add(1));
        let interpolated = a + ((b - a) * offset) / SCALE;
        (self.base_surface_y as i128 + interpolated as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }

    fn noise_value(&self, x: i64) -> i64 {
        let mut value = (x as u64) ^ self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^= value >> 31;
        let span = self.surface_variation.saturating_mul(2).saturating_add(1);
        if span <= 1 { 0 } else { (value % span as u64) as i64 - self.surface_variation }
    }

    fn tile_at(&self, x: i64, y: i64, fill: TileId) -> TileId {
        let surface = self.surface_y(x);
        if y < surface {
            fill
        } else if y == surface {
            self.surface_tile
        } else if (y as i128) <= (surface as i128 + self.soil_depth as i128) {
            self.soil_tile
        } else {
            self.deep_tile
        }
    }
}


/// Configuration for deterministic, seed-based side-view terrain generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TerrainProfile {
    pub seed: u64,
    pub base_surface_y: i64,
    pub surface_variation: i64,
    pub surface_tile: TileId,
    pub soil_tile: TileId,
    pub deep_tile: TileId,
    pub soil_depth: i64,
}

impl TerrainProfile {
    pub fn validate(&self, registry: &TileRegistry) -> Result<(), String> {
        if self.surface_variation < 0 || self.surface_variation > 100_000 {
            return Err("Surface variation must be between 0 and 100000".into());
        }
        if self.soil_depth < 1 || self.soil_depth > 100_000 {
            return Err("Soil depth must be between 1 and 100000".into());
        }
        for tile in [self.surface_tile, self.soil_tile, self.deep_tile] {
            if tile == TileId::AIR || !registry.contains(tile) {
                return Err("Terrain layers must use registered non-air tiles".into());
            }
        }
        Ok(())
    }

    pub fn surface_y(&self, world_x: i64) -> i64 {
        const SCALE: i64 = 64;
        let segment = world_x.div_euclid(SCALE);
        let offset = world_x.rem_euclid(SCALE);
        let a = self.noise_value(segment);
        let b = self.noise_value(segment.saturating_add(1));
        let interpolated = a + ((b - a) * offset) / SCALE;
        (self.base_surface_y as i128 + interpolated as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }

    fn noise_value(&self, x: i64) -> i64 {
        let mut value = (x as u64) ^ self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^= value >> 31;
        let span = self.surface_variation.saturating_mul(2).saturating_add(1);
        if span <= 1 { 0 } else { (value % span as u64) as i64 - self.surface_variation }
    }

    fn tile_at(&self, x: i64, y: i64, fill: TileId) -> TileId {
        let surface = self.surface_y(x);
        if y < surface { fill }
        else if y == surface { self.surface_tile }
        else if (y as i128) <= (surface as i128 + self.soil_depth as i128) { self.soil_tile }
        else { self.deep_tile }
    }
}

/// Sparse, chunked tile world for large and procedurally generated maps.
///
/// Coordinates are signed world-tile coordinates, so the world can extend
/// in every direction. Unallocated chunks read as the configured fill tile.
/// Only chunks containing non-fill data consume memory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChunkedTileWorld {
    pub tile_size: u16,
    pub fill: TileId,
    chunks: BTreeMap<ChunkCoord, TileChunk>,
}

impl ChunkedTileWorld {
    /// Safety limit for allocated chunks in one world instance.
    pub const MAX_CHUNKS: usize = 16_384;

    pub fn new(tile_size: u16, fill: TileId, registry: &TileRegistry) -> Result<Self, String> {
        if tile_size == 0 || tile_size > 256 {
            return Err("Tile size must be between 1 and 256".into());
        }
        if !registry.contains(fill) {
            return Err("World fill tile is not registered".into());
        }
        Ok(Self { tile_size, fill, chunks: BTreeMap::new() })
    }

    /// Generates one chunk on demand. Existing chunks are preserved, so player edits survive.
    pub fn generate_chunk(
        &mut self,
        coord: ChunkCoord,
        profile: &TerrainProfile,
        registry: &TileRegistry,
    ) -> Result<(), String> {
        profile.validate(registry)?;
        if self.fill != TileId::AIR {
            return Err("Procedural terrain currently requires air as the world fill tile".into());
        }
        if self.chunks.contains_key(&coord) {
            return Ok(());
        }
        let base_x = coord.x.checked_mul(CHUNK_SIZE as i64)
            .ok_or_else(|| "Chunk X coordinate is outside the supported range".to_string())?;
        let base_y = coord.y.checked_mul(CHUNK_SIZE as i64)
            .ok_or_else(|| "Chunk Y coordinate is outside the supported range".to_string())?;
        let mut chunk = TileChunk::filled(self.fill);
        let mut has_terrain = false;
        for local_y in 0..CHUNK_SIZE {
            let world_y = base_y.checked_add(local_y as i64)
                .ok_or_else(|| "Chunk Y coordinate is outside the supported range".to_string())?;
            for local_x in 0..CHUNK_SIZE {
                let world_x = base_x.checked_add(local_x as i64)
                    .ok_or_else(|| "Chunk X coordinate is outside the supported range".to_string())?;
                let tile = profile.tile_at(world_x, world_y, self.fill);
                if tile != self.fill {
                    has_terrain = true;
                    chunk.set(local_x, local_y, tile);
                }
            }
        }
        if has_terrain {
            if self.chunks.len() >= Self::MAX_CHUNKS {
                return Err("World exceeds the allocated chunk limit".into());
            }
            self.chunks.insert(coord, chunk);
        }
        Ok(())
    }

    /// Reads a tile, generating its chunk first when necessary.
    pub fn get_generated(
        &mut self,
        world_x: i64,
        world_y: i64,
        profile: &TerrainProfile,
        registry: &TileRegistry,
    ) -> Result<TileId, String> {
        let (coord, _, _) = Self::locate(world_x, world_y);
        self.generate_chunk(coord, profile, registry)?;
        Ok(self.get(world_x, world_y))
    }


    /// Generates a chunk only when requested. Existing chunks (including edits) are preserved.
    pub fn generate_chunk(
        &mut self,
        coord: ChunkCoord,
        profile: &TerrainProfile,
        registry: &TileRegistry,
    ) -> Result<(), String> {
        profile.validate(registry)?;
        if self.fill != TileId::AIR {
            return Err("Procedural terrain currently requires air as the world fill tile".into());
        }
        if self.chunks.contains_key(&coord) { return Ok(()); }
        let base_x = coord.x.checked_mul(CHUNK_SIZE as i64)
            .ok_or_else(|| "Chunk X coordinate is outside the supported range".to_string())?;
        let base_y = coord.y.checked_mul(CHUNK_SIZE as i64)
            .ok_or_else(|| "Chunk Y coordinate is outside the supported range".to_string())?;
        let mut chunk = TileChunk::filled(self.fill);
        let mut has_terrain = false;
        for local_y in 0..CHUNK_SIZE {
            let world_y = base_y.checked_add(local_y as i64)
                .ok_or_else(|| "Chunk Y coordinate is outside the supported range".to_string())?;
            for local_x in 0..CHUNK_SIZE {
                let world_x = base_x.checked_add(local_x as i64)
                    .ok_or_else(|| "Chunk X coordinate is outside the supported range".to_string())?;
                let tile = profile.tile_at(world_x, world_y, self.fill);
                if tile != self.fill {
                    has_terrain = true;
                    chunk.set(local_x, local_y, tile);
                }
            }
        }
        if has_terrain {
            if self.chunks.len() >= Self::MAX_CHUNKS {
                return Err("World exceeds the allocated chunk limit".into());
            }
            self.chunks.insert(coord, chunk);
        }
        Ok(())
    }

    /// Reads a tile and generates its chunk first when necessary.
    pub fn get_generated(
        &mut self,
        world_x: i64,
        world_y: i64,
        profile: &TerrainProfile,
        registry: &TileRegistry,
    ) -> Result<TileId, String> {
        let (coord, _, _) = Self::locate(world_x, world_y);
        self.generate_chunk(coord, profile, registry)?;
        Ok(self.get(world_x, world_y))
    }

    /// Reads a tile at signed world coordinates. Missing chunks return fill.
    pub fn get(&self, world_x: i64, world_y: i64) -> TileId {
        let (coord, local_x, local_y) = Self::locate(world_x, world_y);
        self.chunks.get(&coord)
            .and_then(|chunk| chunk.get(local_x, local_y))
            .unwrap_or(self.fill)
    }

    /// Changes a tile at signed world coordinates, allocating a chunk only
    /// when a non-fill tile is written. Empty chunks are automatically freed.
    pub fn set(
        &mut self,
        world_x: i64,
        world_y: i64,
        tile: TileId,
        registry: &TileRegistry,
    ) -> Result<(), String> {
        if !registry.contains(tile) {
            return Err("Tile ID is not registered".into());
        }
        let (coord, local_x, local_y) = Self::locate(world_x, world_y);
        if !self.chunks.contains_key(&coord) {
            if tile == self.fill {
                return Ok(());
            }
            if self.chunks.len() >= Self::MAX_CHUNKS {
                return Err("World exceeds the allocated chunk limit".into());
            }
            self.chunks.insert(coord, TileChunk::filled(self.fill));
        }
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            chunk.set(local_x, local_y, tile);
            if chunk.is_uniform(self.fill) {
                self.chunks.remove(&coord);
            }
        }
        Ok(())
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn get_chunk(&self, coord: ChunkCoord) -> Option<&TileChunk> {
        self.chunks.get(&coord)
    }

    pub fn allocated_tile_capacity(&self) -> usize {
        self.chunks.len() * CHUNK_TILE_COUNT
    }

    pub fn validate(&self, registry: &TileRegistry) -> Result<(), String> {
        if self.tile_size == 0 || self.tile_size > 256 {
            return Err("Tile size must be between 1 and 256".into());
        }
        if !registry.contains(self.fill) {
            return Err("World fill tile is not registered".into());
        }
        if self.chunks.len() > Self::MAX_CHUNKS {
            return Err("World exceeds the allocated chunk limit".into());
        }
        for chunk in self.chunks.values() {
            if chunk.tiles.len() != CHUNK_TILE_COUNT {
                return Err("Chunk data length is invalid".into());
            }
            if chunk.tiles.iter().any(|tile| !registry.contains(*tile)) {
                return Err("Chunk contains an unregistered tile ID".into());
            }
            if chunk.is_uniform(self.fill) {
                return Err("World contains an unnecessary empty chunk".into());
            }
        }
        Ok(())
    }

    fn locate(world_x: i64, world_y: i64) -> (ChunkCoord, usize, usize) {
        let size = CHUNK_SIZE as i64;
        let coord = ChunkCoord {
            x: world_x.div_euclid(size),
            y: world_y.div_euclid(size),
        };
        let local_x = world_x.rem_euclid(size) as usize;
        let local_y = world_y.rem_euclid(size) as usize;
        (coord, local_x, local_y)
    }
}


/// Horizontal platformer controls. All axes are normalized to -1..=1.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct PlatformerInput {
    pub move_x: f32,
    pub jump: bool,
}

/// Tunable, genre-neutral platform movement parameters (pixel units).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PhysicsConfig {
    pub run_speed: f32,
    pub ground_acceleration: f32,
    pub air_acceleration: f32,
    pub friction: f32,
    pub gravity: f32,
    pub max_fall_speed: f32,
    pub jump_velocity: f32,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            run_speed: 180.0,
            ground_acceleration: 1400.0,
            air_acceleration: 800.0,
            friction: 1600.0,
            gravity: 1100.0,
            max_fall_speed: 700.0,
            jump_velocity: 390.0,
        }
    }
}

impl PhysicsConfig {
    pub fn validate(&self) -> Result<(), String> {
        let values = [
            self.run_speed, self.ground_acceleration, self.air_acceleration,
            self.friction, self.gravity, self.max_fall_speed, self.jump_velocity,
        ];
        if values.iter().any(|v| !v.is_finite() || *v < 0.0)
            || self.run_speed == 0.0 || self.max_fall_speed == 0.0
        {
            return Err("Physics values must be finite and non-negative; run speed and fall speed must be positive".into());
        }
        Ok(())
    }
}

/// Character body state. Position is the center of the collision box in world pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PlatformerBody {
    pub x: f32,
    pub y: f32,
    pub half_width: f32,
    pub half_height: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub grounded: bool,
}

impl PlatformerBody {
    pub fn new(x: f32, y: f32, half_width: f32, half_height: f32) -> Result<Self, String> {
        let body = Self {
            x, y, half_width, half_height,
            velocity_x: 0.0, velocity_y: 0.0, grounded: false,
        };
        if [x, y, half_width, half_height].iter().any(|v| !v.is_finite())
            || half_width <= 0.0 || half_height <= 0.0
        {
            return Err("Player body coordinates must be finite and its size must be positive".into());
        }
        Ok(body)
    }

    /// Advances the body using swept, sub-stepped tile collision.
    /// The caller generates nearby chunks before stepping the body.
    pub fn step(
        &mut self,
        world: &ChunkedTileWorld,
        registry: &TileRegistry,
        input: PlatformerInput,
        config: PhysicsConfig,
        delta_seconds: f32,
    ) -> Result<(), String> {
        config.validate()?;
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Ok(());
        }
        let dt = delta_seconds.min(0.05);
        let axis = if input.move_x.is_finite() { input.move_x.clamp(-1.0, 1.0) } else { 0.0 };

        if axis.abs() > 0.001 {
            let acceleration = if self.grounded { config.ground_acceleration } else { config.air_acceleration };
            self.velocity_x = approach(self.velocity_x, axis * config.run_speed, acceleration * dt);
        } else {
            let drag = if self.grounded { config.friction } else { config.friction * 0.18 };
            self.velocity_x = approach(self.velocity_x, 0.0, drag * dt);
        }

        if input.jump && self.grounded {
            self.velocity_y = -config.jump_velocity;
            self.grounded = false;
        }
        self.velocity_y = (self.velocity_y + config.gravity * dt).min(config.max_fall_speed);

        let tile_size = world.tile_size as f32;
        let max_step = (tile_size * 0.45).max(1.0);
        let dx = self.velocity_x * dt;
        let x_steps = (dx.abs() / max_step).ceil().max(1.0) as usize;
        let step_x = dx / x_steps as f32;
        for _ in 0..x_steps {
            let next_x = self.x + step_x;
            if body_collides(world, registry, next_x, self.y, self.half_width, self.half_height, 0.0, 0.0)? {
                self.velocity_x = 0.0;
                break;
            }
            self.x = next_x;
        }

        let dy = self.velocity_y * dt;
        let y_steps = (dy.abs() / max_step).ceil().max(1.0) as usize;
        let step_y = dy / y_steps as f32;
        self.grounded = false;
        for _ in 0..y_steps {
            let previous_bottom = self.y + self.half_height;
            let next_y = self.y + step_y;
            if body_collides(world, registry, self.x, next_y, self.half_width, self.half_height, previous_bottom, step_y)? {
                if step_y > 0.0 {
                    self.grounded = true;
                }
                self.velocity_y = 0.0;
                break;
            }
            self.y = next_y;
        }

        // A tiny downward probe keeps grounded state stable when standing still.
        if !self.grounded && self.velocity_y >= 0.0 {
            self.grounded = body_collides(
                world, registry, self.x, self.y + 0.5,
                self.half_width, self.half_height, self.y + self.half_height, 0.5,
            )?;
        }
        Ok(())
    }
}

fn approach(current: f32, target: f32, amount: f32) -> f32 {
    if current < target { (current + amount).min(target) }
    else { (current - amount).max(target) }
}

fn body_collides(
    world: &ChunkedTileWorld,
    registry: &TileRegistry,
    center_x: f32,
    center_y: f32,
    half_width: f32,
    half_height: f32,
    previous_bottom: f32,
    delta_y: f32,
) -> Result<bool, String> {
    let size = world.tile_size as f32;
    let left = ((center_x - half_width) / size).floor() as i64;
    let right = ((center_x + half_width - 0.001) / size).floor() as i64;
    let top = ((center_y - half_height) / size).floor() as i64;
    let bottom = ((center_y + half_height - 0.001) / size).floor() as i64;
    for tile_y in top..=bottom {
        for tile_x in left..=right {
            let id = world.get(tile_x, tile_y);
            if id == TileId::AIR { continue; }
            let definition = registry.get(id)
                .ok_or_else(|| format!("World references unregistered tile ID {}", id.0))?;
            match definition.collision {
                TileCollision::None => {}
                TileCollision::Solid => return Ok(true),
                TileCollision::OneWay if delta_y > 0.0 => {
                    let tile_top = tile_y as f32 * size;
                    let current_bottom = center_y + half_height;
                    if previous_bottom <= tile_top + 0.01 && current_bottom >= tile_top {
                        return Ok(true);
                    }
                }
                TileCollision::OneWay => {}
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TileDefinition;

    fn registry() -> TileRegistry {
        let mut registry = TileRegistry::new();
        registry.register(TileDefinition::new(TileId(1), "stone")).unwrap();
        registry.register(TileDefinition::new(TileId(2), "grass")).unwrap();
        registry
    }

    fn terrain_profile(seed: u64) -> TerrainProfile {
        TerrainProfile {
            seed,
            base_surface_y: 20,
            surface_variation: 8,
            surface_tile: TileId(2),
            soil_tile: TileId(1),
            deep_tile: TileId(1),
            soil_depth: 5,
        }
    }

    #[test]
    fn procedural_chunks_generate_deterministically_on_demand() {
        let registry = registry();
        let profile = terrain_profile(42);
        let mut first = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let mut second = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        for x in -40..40 {
            for y in 10..40 {
                assert_eq!(
                    first.get_generated(x, y, &profile, &registry).unwrap(),
                    second.get_generated(x, y, &profile, &registry).unwrap()
                );
            }
        }
        assert!(first.chunk_count() > 0);
        assert!(first.validate(&registry).is_ok());
    }

    #[test]
    fn generated_surface_supports_negative_coordinates_and_seed_variation() {
        let registry = registry();
        let a = terrain_profile(1);
        let b = terrain_profile(2);
        assert_ne!(a.surface_y(-100), b.surface_y(-100));
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let surface = a.surface_y(-100);
        assert_eq!(world.get_generated(-100, surface, &a, &registry), Ok(TileId(2)));
        assert_eq!(world.get_generated(-100, surface + 1, &a, &registry), Ok(TileId(1)));
        assert_eq!(world.get_generated(-100, surface - 1, &a, &registry), Ok(TileId::AIR));
    }

    #[test]
    fn generated_chunks_preserve_player_edits() {
        let registry = registry();
        let profile = terrain_profile(7);
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let x = 5;
        let y = profile.surface_y(x);
        world.get_generated(x, y, &profile, &registry).unwrap();
        world.set(x, y, TileId(1), &registry).unwrap();
        assert_eq!(world.get_generated(x, y, &profile, &registry), Ok(TileId(1)));
    }


    fn terrain_profile(seed: u64) -> TerrainProfile {
        TerrainProfile {
            seed, base_surface_y: 20, surface_variation: 8,
            surface_tile: TileId(2), soil_tile: TileId(1),
            deep_tile: TileId(1), soil_depth: 5,
        }
    }

    #[test]
    fn procedural_chunks_generate_deterministically_on_demand() {
        let registry = registry();
        let profile = terrain_profile(42);
        let mut first = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let mut second = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        for x in -40..40 {
            for y in 10..40 {
                assert_eq!(
                    first.get_generated(x, y, &profile, &registry).unwrap(),
                    second.get_generated(x, y, &profile, &registry).unwrap()
                );
            }
        }
        assert!(first.chunk_count() > 0);
        assert!(first.validate(&registry).is_ok());
    }

    #[test]
    fn generated_surface_supports_negative_coordinates_and_seed_variation() {
        let registry = registry();
        let profile = terrain_profile(42);
        let other = terrain_profile(99);
        assert_ne!(profile.surface_y(-100), other.surface_y(-100));
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let surface = profile.surface_y(-100);
        assert_eq!(world.get_generated(-100, surface, &profile, &registry), Ok(TileId(2)));
        assert_eq!(world.get_generated(-100, surface + 1, &profile, &registry), Ok(TileId(1)));
        assert_eq!(world.get_generated(-100, surface - 1, &profile, &registry), Ok(TileId::AIR));
    }

    #[test]
    fn generated_chunks_preserve_player_edits() {
        let registry = registry();
        let profile = terrain_profile(7);
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let x = 5;
        let y = profile.surface_y(x);
        world.get_generated(x, y, &profile, &registry).unwrap();
        world.set(x, y, TileId(1), &registry).unwrap();
        assert_eq!(world.get_generated(x, y, &profile, &registry), Ok(TileId(1)));
    }


    fn physics_world() -> (TileRegistry, ChunkedTileWorld) {
        let mut registry = TileRegistry::new();
        registry.register(TileDefinition::new(TileId(1), "stone")).unwrap();
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        for x in -8..=8 {
            world.set(x, 10, TileId(1), &registry).unwrap();
        }
        (registry, world)
    }

    #[test]
    fn platformer_body_falls_and_lands_on_solid_tiles() {
        let (registry, world) = physics_world();
        let mut body = PlatformerBody::new(40.0, 80.0, 6.0, 8.0).unwrap();
        for _ in 0..60 {
            body.step(&world, &registry, PlatformerInput::default(), PhysicsConfig::default(), 1.0 / 60.0).unwrap();
        }
        assert!(body.grounded);
        assert!((body.y + body.half_height - 160.0).abs() < 0.1);
        assert_eq!(body.velocity_y, 0.0);
    }

    #[test]
    fn platformer_body_moves_and_jumps() {
        let (registry, world) = physics_world();
        let mut body = PlatformerBody::new(40.0, 152.0, 6.0, 8.0).unwrap();
        body.grounded = true;
        body.step(&world, &registry, PlatformerInput { move_x: 1.0, jump: true }, PhysicsConfig::default(), 1.0 / 60.0).unwrap();
        assert!(body.x > 40.0);
        assert!(body.velocity_y < 0.0);
        assert!(!body.grounded);
    }

    #[test]
    fn platformer_body_cannot_pass_through_solid_wall() {
        let (mut registry, mut world) = physics_world();
        let mut wall = TileDefinition::new(TileId(2), "wall");
        wall.collision = TileCollision::Solid;
        registry.register(wall).unwrap();
        for y in 0..10 { world.set(4, y, TileId(2), &registry).unwrap(); }
        let mut body = PlatformerBody::new(40.0, 120.0, 6.0, 8.0).unwrap();
        for _ in 0..30 {
            body.step(&world, &registry, PlatformerInput { move_x: 1.0, jump: false }, PhysicsConfig::default(), 1.0 / 60.0).unwrap();
        }
        assert!(body.x + body.half_width <= 64.1);
        assert_eq!(body.velocity_x, 0.0);
    }

    #[test]
    fn one_way_platform_only_blocks_downward_motion() {
        let mut registry = TileRegistry::new();
        let mut platform = TileDefinition::new(TileId(3), "platform");
        platform.collision = TileCollision::OneWay;
        registry.register(platform).unwrap();
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        for x in 0..8 { world.set(x, 5, TileId(3), &registry).unwrap(); }

        let mut falling = PlatformerBody::new(40.0, 60.0, 5.0, 6.0).unwrap();
        for _ in 0..60 {
            falling.step(&world, &registry, PlatformerInput::default(), PhysicsConfig::default(), 1.0 / 60.0).unwrap();
        }
        assert!(falling.grounded);
        assert!((falling.y + falling.half_height - 80.0).abs() < 0.1);

        let mut rising = PlatformerBody::new(40.0, 90.0, 5.0, 6.0).unwrap();
        rising.velocity_y = -300.0;
        rising.step(&world, &registry, PlatformerInput::default(), PhysicsConfig::default(), 0.05).unwrap();
        assert!(rising.y < 90.0);
    }

    #[test]
    fn physics_rejects_invalid_configuration_and_body_size() {
        assert!(PlatformerBody::new(0.0, 0.0, 0.0, 5.0).is_err());
        let (registry, world) = physics_world();
        let mut body = PlatformerBody::new(40.0, 80.0, 6.0, 8.0).unwrap();
        let mut config = PhysicsConfig::default();
        config.gravity = f32::NAN;
        assert!(body.step(&world, &registry, PlatformerInput::default(), config, 0.016).is_err());
    }

    #[test]
    fn world_reads_unallocated_chunks_as_fill() {
        let registry = registry();
        let world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        assert_eq!(world.get(0, 0), TileId::AIR);
        assert_eq!(world.get(50_000, -80_000), TileId::AIR);
        assert_eq!(world.chunk_count(), 0);
    }

    #[test]
    fn world_allocates_chunks_on_demand_and_supports_negative_coordinates() {
        let registry = registry();
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();

        world.set(0, 0, TileId(1), &registry).unwrap();
        world.set(31, 31, TileId(2), &registry).unwrap();
        world.set(32, 0, TileId(2), &registry).unwrap();
        world.set(-1, -1, TileId(1), &registry).unwrap();
        world.set(-33, 17, TileId(2), &registry).unwrap();

        assert_eq!(world.get(0, 0), TileId(1));
        assert_eq!(world.get(31, 31), TileId(2));
        assert_eq!(world.get(32, 0), TileId(2));
        assert_eq!(world.get(-1, -1), TileId(1));
        assert_eq!(world.get(-33, 17), TileId(2));
        assert_eq!(world.chunk_count(), 4);
        assert!(world.validate(&registry).is_ok());
    }

    #[test]
    fn restoring_a_chunk_to_fill_releases_its_memory() {
        let registry = registry();
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        world.set(-4, 9, TileId(1), &registry).unwrap();
        assert_eq!(world.chunk_count(), 1);
        world.set(-4, 9, TileId::AIR, &registry).unwrap();
        assert_eq!(world.chunk_count(), 0);
        assert_eq!(world.get(-4, 9), TileId::AIR);
    }

    #[test]
    fn world_rejects_unknown_tiles_and_invalid_sizes() {
        let registry = registry();
        assert!(ChunkedTileWorld::new(0, TileId::AIR, &registry).is_err());
        assert!(ChunkedTileWorld::new(257, TileId::AIR, &registry).is_err());
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        assert!(world.set(0, 0, TileId(999), &registry).is_err());
    }

    #[test]
    fn world_can_span_coordinates_far_beyond_a_single_screen() {
        let registry = registry();
        let mut world = ChunkedTileWorld::new(16, TileId::AIR, &registry).unwrap();
        let far = 1_000_000_000_i64;
        world.set(far, -far, TileId(2), &registry).unwrap();
        assert_eq!(world.get(far, -far), TileId(2));
        assert_eq!(world.get(far + 1, -far), TileId::AIR);
    }
}
