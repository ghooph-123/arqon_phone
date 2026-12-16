use serde::{Deserialize, Serialize};

/// Tile types used by the tile-based world. Air is non-solid; all other
/// current terrain types are solid and can later participate in mining.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TileKind {
    Air,
    Grass,
    Dirt,
    Stone,
    Sand,
    Wood,
    Leaves,
    CopperOre,
    IronOre,
}

impl TileKind {
    pub fn is_solid(self) -> bool {
        !matches!(self, Self::Air)
    }

    pub fn is_mineable(self) -> bool {
        !matches!(self, Self::Air)
    }
}

/// A bounded, row-major tile grid owned by the Rust game runtime.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TileMap {
    pub width: u32,
    pub height: u32,
    pub tile_size: u16,
    tiles: Vec<TileKind>,
}

impl TileMap {
    pub const MAX_DIMENSION: u32 = 4096;
    pub const MAX_TILES: usize = 1_000_000;
    pub const MAX_TILE_SIZE: u16 = 256;

    pub fn new(width: u32, height: u32, tile_size: u16, fill: TileKind) -> Result<Self, String> {
        if width == 0 || height == 0
            || width > Self::MAX_DIMENSION || height > Self::MAX_DIMENSION
        {
            return Err("Tile map dimensions must be between 1 and 4096".into());
        }
        if tile_size == 0 || tile_size > Self::MAX_TILE_SIZE {
            return Err("Tile size must be between 1 and 256".into());
        }
        let count = (width as usize).checked_mul(height as usize)
            .ok_or_else(|| "Tile map size overflow".to_string())?;
        if count > Self::MAX_TILES {
            return Err("Tile map exceeds the limit of 1,000,000 tiles".into());
        }

        Ok(Self {
            width,
            height,
            tile_size,
            tiles: vec![fill; count],
        })
    }

    pub fn get(&self, x: u32, y: u32) -> Option<TileKind> {
        self.index(x, y).and_then(|index| self.tiles.get(index).copied())
    }

    pub fn set(&mut self, x: u32, y: u32, tile: TileKind) -> Result<(), String> {
        let index = self.index(x, y)
            .ok_or_else(|| "Tile coordinates are outside the map".to_string())?;
        self.tiles[index] = tile;
        Ok(())
    }

    /// Mine a tile, replacing it with air and returning the removed material.
    /// Mining air is rejected and leaves the map unchanged.
    pub fn mine(&mut self, x: u32, y: u32) -> Result<TileKind, String> {
        let index = self.index(x, y)
            .ok_or_else(|| "Tile coordinates are outside the map".to_string())?;
        let tile = self.tiles[index];
        if !tile.is_mineable() {
            return Err("Cannot mine an empty tile".into());
        }
        self.tiles[index] = TileKind::Air;
        Ok(tile)
    }

    /// Place a block into an empty tile. Air cannot be placed as a block.
    pub fn place(&mut self, x: u32, y: u32, tile: TileKind) -> Result<(), String> {
        let index = self.index(x, y)
            .ok_or_else(|| "Tile coordinates are outside the map".to_string())?;
        if tile == TileKind::Air {
            return Err("Cannot place an air tile".into());
        }
        if self.tiles[index] != TileKind::Air {
            return Err("Cannot place a block into an occupied tile".into());
        }
        self.tiles[index] = tile;
        Ok(())
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0
            || self.width > Self::MAX_DIMENSION || self.height > Self::MAX_DIMENSION
        {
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
        Ok(())
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        (y as usize).checked_mul(self.width as usize)?.checked_add(x as usize)
    }
}

#[cfg(test)]
mod tile_map_tests {
    use super::*;

    #[test]
    fn tile_map_stores_and_reads_tiles_in_row_major_order() {
        let mut map = TileMap::new(4, 3, 16, TileKind::Air).unwrap();
        map.set(2, 1, TileKind::CopperOre).unwrap();
        map.set(3, 2, TileKind::Grass).unwrap();

        assert_eq!(map.get(2, 1), Some(TileKind::CopperOre));
        assert_eq!(map.get(3, 2), Some(TileKind::Grass));
        assert_eq!(map.get(0, 0), Some(TileKind::Air));
        assert_eq!(map.tile_count(), 12);
    }

    #[test]
    fn tile_map_rejects_out_of_bounds_access() {
        let mut map = TileMap::new(2, 2, 16, TileKind::Dirt).unwrap();
        assert_eq!(map.get(2, 0), None);
        assert_eq!(map.get(0, 2), None);
        assert!(map.set(2, 0, TileKind::Stone).is_err());
    }

    #[test]
    fn tile_map_rejects_invalid_or_oversized_dimensions() {
        assert!(TileMap::new(0, 4, 16, TileKind::Air).is_err());
        assert!(TileMap::new(4097, 1, 16, TileKind::Air).is_err());
        assert!(TileMap::new(1024, 1024, 16, TileKind::Air).is_err());
        assert!(TileMap::new(4, 4, 0, TileKind::Air).is_err());
        assert!(TileMap::new(4, 4, 257, TileKind::Air).is_err());
    }

    #[test]
    fn tile_solid_properties_are_consistent() {
        assert!(!TileKind::Air.is_solid());
        assert!(!TileKind::Air.is_mineable());
        assert!(TileKind::Stone.is_solid());
        assert!(TileKind::CopperOre.is_mineable());
    }

    #[test]
    fn mining_removes_a_block_and_returns_its_material() {
        let mut map = TileMap::new(3, 2, 16, TileKind::Dirt).unwrap();
        map.set(1, 1, TileKind::CopperOre).unwrap();

        assert_eq!(map.mine(1, 1), Ok(TileKind::CopperOre));
        assert_eq!(map.get(1, 1), Some(TileKind::Air));
    }

    #[test]
    fn mining_air_or_out_of_bounds_fails_without_changing_map() {
        let mut map = TileMap::new(2, 2, 16, TileKind::Air).unwrap();
        assert!(map.mine(0, 0).is_err());
        assert!(map.mine(2, 0).is_err());
        assert_eq!(map.get(0, 0), Some(TileKind::Air));
    }

    #[test]
    fn placing_block_requires_an_empty_tile() {
        let mut map = TileMap::new(2, 2, 16, TileKind::Air).unwrap();

        assert!(map.place(1, 1, TileKind::Stone).is_ok());
        assert_eq!(map.get(1, 1), Some(TileKind::Stone));
        assert!(map.place(1, 1, TileKind::Dirt).is_err());
        assert!(map.place(0, 0, TileKind::Air).is_err());
        assert!(map.place(2, 0, TileKind::Wood).is_err());
        assert_eq!(map.get(1, 1), Some(TileKind::Stone));
    }

    #[test]
    fn tile_map_validation_detects_corrupt_dimensions() {
        let mut map = TileMap::new(3, 3, 16, TileKind::Dirt).unwrap();
        assert!(map.validate().is_ok());
        map.width = 4;
        assert!(map.validate().is_err());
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
