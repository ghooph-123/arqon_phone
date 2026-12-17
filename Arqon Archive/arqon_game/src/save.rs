use crate::platformer::PlatformerSession;
use serde::{Deserialize, Serialize};

pub const PLATFORMER_SAVE_FORMAT: &str = "arqon.platformer";
pub const PLATFORMER_SAVE_VERSION: u32 = 1;
pub const MAX_SAVE_BYTES: usize = 64 * 1024 * 1024;

/// Versioned, validated container for a complete platformer session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlatformerSave {
    pub format: String,
    pub version: u32,
    pub session: PlatformerSession,
}

impl PlatformerSave {
    pub fn from_session(session: &PlatformerSession) -> Result<Self, String> {
        session.validate()?;
        Ok(Self {
            format: PLATFORMER_SAVE_FORMAT.into(),
            version: PLATFORMER_SAVE_VERSION,
            session: session.clone(),
        })
    }

    pub fn encode(&self) -> Result<String, String> {
        self.validate()?;
        let encoded = serde_json::to_string(self)
            .map_err(|error| format!("Could not encode platformer save: {error}"))?;
        if encoded.len() > MAX_SAVE_BYTES {
            return Err("Platformer save exceeds the 64 MiB size limit".into());
        }
        Ok(encoded)
    }

    pub fn decode(encoded: &str) -> Result<Self, String> {
        if encoded.len() > MAX_SAVE_BYTES {
            return Err("Platformer save exceeds the 64 MiB size limit".into());
        }
        let save: Self = serde_json::from_str(encoded)
            .map_err(|error| format!("Invalid platformer save: {error}"))?;
        save.validate()?;
        Ok(save)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.format != PLATFORMER_SAVE_FORMAT {
            return Err("Save file format is not an Arqon platformer save".into());
        }
        if self.version != PLATFORMER_SAVE_VERSION {
            return Err(format!("Unsupported platformer save version: {}", self.version));
        }
        self.session.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::{GameObjectDefinition, GameObjectId, Transform2D};
    use crate::ItemId;

    #[test]
    fn save_round_trip_preserves_world_inventory_and_runtime_objects() {
        let mut session = PlatformerSession::new(2026, 640.0, 360.0).unwrap();
        let x = 5;
        let y = session.terrain.surface_y(x);
        let block = session.world.get_generated(x, y, &session.terrain, &session.registry).unwrap();
        let drop = session.registry.get(block).unwrap().drop_item.unwrap();
        session.mine_tile(x, y).unwrap();

        session.object_registry.register(GameObjectDefinition::new(GameObjectId(77), "Saved Entity")).unwrap();
        session.objects.spawn(&session.object_registry, GameObjectId(77), Transform2D { x: 25.0, y: 40.0, ..Transform2D::default() }).unwrap();
        session.pause();

        let save = PlatformerSave::from_session(&session).unwrap();
        let encoded = save.encode().unwrap();
        let decoded = PlatformerSave::decode(&encoded).unwrap();
        assert_eq!(decoded.session, session);
        assert_eq!(decoded.session.inventory.count(drop), 1);
        assert_eq!(decoded.session.objects.len(), 1);
        assert!(decoded.session.is_paused());
    }

    #[test]
    fn save_rejects_unknown_format_and_version() {
        let session = PlatformerSession::new(1, 320.0, 180.0).unwrap();
        let mut save = PlatformerSave::from_session(&session).unwrap();
        save.format = "other.game".into();
        assert!(save.encode().is_err());
        save.format = PLATFORMER_SAVE_FORMAT.into();
        save.version = PLATFORMER_SAVE_VERSION + 1;
        assert!(save.encode().is_err());
    }

    #[test]
    fn save_rejects_oversized_and_malformed_data() {
        assert!(PlatformerSave::decode("{").is_err());
        assert!(PlatformerSave::decode(&" ".repeat(MAX_SAVE_BYTES + 1)).is_err());
    }

    #[test]
    fn save_round_trip_keeps_registered_item_counts() {
        let mut session = PlatformerSession::new(2, 320.0, 180.0).unwrap();
        session.inventory.insert(ItemId(1), 12, &session.item_registry).unwrap();
        let decoded = PlatformerSave::decode(&PlatformerSave::from_session(&session).unwrap().encode().unwrap()).unwrap();
        assert_eq!(decoded.session.inventory.count(ItemId(1)), 12);
    }
}
