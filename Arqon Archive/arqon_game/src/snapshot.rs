use crate::scenes::SceneManager;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

pub const GAME_SNAPSHOT_FORMAT: &str = "arqon.game";
pub const GAME_SNAPSHOT_VERSION: u32 = 1;
pub const MAX_GAME_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;

/// Serializable generic world/scene state. Systems and host input devices are
/// runtime extensions and are deliberately not serialized into this snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameSnapshot {
    pub format: String,
    pub version: u32,
    pub scenes: SceneManager,
    pub elapsed_seconds: f64,
    pub frame: u64,
}

struct SnapshotWriter { bytes: Vec<u8> }

impl Write for SnapshotWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let next_len = self.bytes.len().checked_add(buffer.len())
            .ok_or_else(|| io::Error::new(io::ErrorKind::Other, "snapshot size overflow"))?;
        if next_len > MAX_GAME_SNAPSHOT_BYTES {
            return Err(io::Error::new(io::ErrorKind::Other, "snapshot size limit exceeded"));
        }
        self.bytes.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

impl GameSnapshot {
    pub fn new(scenes: &SceneManager, elapsed_seconds: f64, frame: u64) -> Result<Self, String> {
        let snapshot = Self {
            format: GAME_SNAPSHOT_FORMAT.into(),
            version: GAME_SNAPSHOT_VERSION,
            scenes: scenes.clone(),
            elapsed_seconds,
            frame,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn encode(&self) -> Result<String, String> {
        self.validate()?;
        let mut writer = SnapshotWriter { bytes: Vec::new() };
        serde_json::to_writer(&mut writer, self)
            .map_err(|error| format!("Could not encode game snapshot within the 16 MiB limit: {error}"))?;
        String::from_utf8(writer.bytes)
            .map_err(|error| format!("Encoded game snapshot was not valid UTF-8: {error}"))
    }

    pub fn decode(encoded: &str) -> Result<Self, String> {
        if encoded.len() > MAX_GAME_SNAPSHOT_BYTES {
            return Err("Game snapshot exceeds the 16 MiB size limit".into());
        }
        let snapshot: Self = serde_json::from_str(encoded)
            .map_err(|error| format!("Invalid game snapshot: {error}"))?;
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.format != GAME_SNAPSHOT_FORMAT {
            return Err("Snapshot format is not an Arqon game snapshot".into());
        }
        if self.version != GAME_SNAPSHOT_VERSION {
            return Err(format!("Unsupported game snapshot version: {}", self.version));
        }
        if !self.elapsed_seconds.is_finite() || self.elapsed_seconds < 0.0 {
            return Err("Snapshot elapsed time must be finite and non-negative".into());
        }
        self.scenes.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{Entity, EntityId};

    #[test]
    fn generic_snapshot_round_trip_preserves_multiple_scenes_and_entities() {
        let mut scenes = SceneManager::new();
        let first = scenes.create_scene("scene-a").unwrap();
        let second = scenes.create_scene("scene-c").unwrap();
        scenes.activate(second).unwrap();
        scenes.active_world_mut().unwrap().spawn(Entity::new(EntityId(0), "entity-a")).unwrap();

        let snapshot = GameSnapshot::new(&scenes, 42.5, 120).unwrap();
        let decoded = GameSnapshot::decode(&snapshot.encode().unwrap()).unwrap();
        assert_eq!(decoded, snapshot);
        assert_eq!(decoded.scenes.active_scene_id(), Some(second));
        assert_eq!(decoded.scenes.scene(first).unwrap().world.len(), 0);
        assert_eq!(decoded.scenes.active_world().unwrap().len(), 1);
    }

    #[test]
    fn snapshots_reject_unknown_formats_versions_and_invalid_time() {
        let scenes = SceneManager::new();
        let mut snapshot = GameSnapshot::new(&scenes, 0.0, 0).unwrap();
        snapshot.format = "other".into();
        assert!(snapshot.encode().is_err());
        snapshot.format = GAME_SNAPSHOT_FORMAT.into();
        snapshot.version += 1;
        assert!(snapshot.encode().is_err());
        snapshot.version = GAME_SNAPSHOT_VERSION;
        snapshot.elapsed_seconds = f64::NAN;
        assert!(snapshot.encode().is_err());
    }

    #[test]
    fn snapshots_reject_malformed_and_oversized_data() {
        assert!(GameSnapshot::decode("{").is_err());
        assert!(GameSnapshot::decode(&"x".repeat(MAX_GAME_SNAPSHOT_BYTES + 1)).is_err());
    }
}
