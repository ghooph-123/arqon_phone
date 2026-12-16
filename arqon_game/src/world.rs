use crate::{TileId, TileRegistry};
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
