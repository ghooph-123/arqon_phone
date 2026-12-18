use crate::runtime::RuntimeWorld;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Stable identity for a scene. IDs are never reused by one SceneManager.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(pub u64);

/// A named world container. A scene has no built-in genre or gameplay rules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub id: SceneId,
    pub world: RuntimeWorld,
}

impl Scene {
    pub fn name(&self) -> &str { &self.world.name }
}

/// Owns multiple scenes and tracks which one is currently active.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneManager {
    scenes: BTreeMap<SceneId, Scene>,
    active_scene: Option<SceneId>,
    next_scene_id: u64,
}

impl Default for SceneManager {
    fn default() -> Self {
        Self { scenes: BTreeMap::new(), active_scene: None, next_scene_id: 1 }
    }
}

impl SceneManager {
    pub const MAX_SCENES: usize = 4_096;
    pub const MAX_TOTAL_WORLD_METADATA_BYTES: usize = 128 * 1024 * 1024;

    pub fn new() -> Self { Self::default() }

    pub fn create_scene(&mut self, name: impl Into<String>) -> Result<SceneId, String> {
        let world = RuntimeWorld::new(name)?;
        self.insert_scene(world)
    }

    pub fn insert_scene(&mut self, world: RuntimeWorld) -> Result<SceneId, String> {
        let current_metadata_bytes = self.validate_and_measure()?;
        let new_metadata_bytes = world.validate_and_measure()?;
        if current_metadata_bytes.saturating_add(new_metadata_bytes) > Self::MAX_TOTAL_WORLD_METADATA_BYTES {
            return Err("Scene manager total world metadata exceeds 128 MiB".into());
        }
        if self.scenes.len() >= Self::MAX_SCENES {
            return Err("Scene manager exceeds its 65,536 scene limit".into());
        }
        let id = SceneId(self.next_scene_id);
        let next_scene_id = self.next_scene_id.checked_add(1)
            .ok_or_else(|| "Scene ID space exhausted".to_string())?;
        if id.0 == 0 || self.scenes.keys().next_back().is_some_and(|last| id.0 <= last.0) {
            return Err("Scene manager next scene ID is not ahead of existing scenes".into());
        }
        self.scenes.insert(id, Scene { id, world });
        self.next_scene_id = next_scene_id;
        if self.active_scene.is_none() {
            self.active_scene = Some(id);
        }
        Ok(id)
    }

    pub fn activate(&mut self, id: SceneId) -> Result<Option<SceneId>, String> {
        self.validate_structure()?;
        let scene = self.scenes.get(&id).ok_or_else(|| "Scene does not exist".to_string())?;
        scene.world.validate()?;
        let previous = self.active_scene;
        self.active_scene = Some(id);
        Ok(previous)
    }

    pub fn remove_scene(&mut self, id: SceneId) -> Result<Scene, String> {
        let scene = self.scenes.remove(&id).ok_or_else(|| "Scene does not exist".to_string())?;
        if self.active_scene == Some(id) {
            self.active_scene = None;
        }
        Ok(scene)
    }

    pub fn scene(&self, id: SceneId) -> Option<&Scene> { self.scenes.get(&id) }
    pub fn scene_mut(&mut self, id: SceneId) -> Option<&mut Scene> { self.scenes.get_mut(&id) }

    pub fn active_scene_id(&self) -> Option<SceneId> { self.active_scene }
    pub fn active_scene(&self) -> Option<&Scene> {
        self.active_scene.and_then(|id| self.scenes.get(&id))
    }
    pub fn active_scene_mut(&mut self) -> Option<&mut Scene> {
        let id = self.active_scene?;
        self.scenes.get_mut(&id)
    }
    pub fn active_world(&self) -> Option<&RuntimeWorld> {
        self.active_scene().map(|scene| &scene.world)
    }
    pub fn active_world_mut(&mut self) -> Option<&mut RuntimeWorld> {
        self.active_scene_mut().map(|scene| &mut scene.world)
    }

    pub fn scenes(&self) -> impl Iterator<Item = &Scene> { self.scenes.values() }
    pub fn len(&self) -> usize { self.scenes.len() }
    pub fn is_empty(&self) -> bool { self.scenes.is_empty() }

    fn validate_structure(&self) -> Result<(), String> {
        if self.scenes.len() > Self::MAX_SCENES {
            return Err("Scene manager exceeds its 65,536 scene limit".into());
        }
        let highest_id = self.scenes.keys().next_back().map(|id| id.0).unwrap_or(0);
        if self.next_scene_id == 0 || self.next_scene_id <= highest_id {
            return Err("Scene manager next scene ID is not ahead of existing scenes".into());
        }
        if self.active_scene.is_some_and(|id| !self.scenes.contains_key(&id)) {
            return Err("Active scene reference is invalid".into());
        }
        for (id, scene) in &self.scenes {
            if id.0 == 0 || *id != scene.id {
                return Err("Scene map key does not match a valid scene ID".into());
            }
        }
        Ok(())
    }

    fn validate_and_measure(&self) -> Result<usize, String> {
        self.validate_structure()?;
        let mut total_metadata_bytes = 0usize;
        for scene in self.scenes.values() {
            total_metadata_bytes = total_metadata_bytes.saturating_add(scene.world.validate_and_measure()?);
            if total_metadata_bytes > Self::MAX_TOTAL_WORLD_METADATA_BYTES {
                return Err("Scene manager total world metadata exceeds 128 MiB".into());
            }
        }
        Ok(total_metadata_bytes)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_and_measure().map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_scenes_and_activates_first_scene_by_default() {
        let mut manager = SceneManager::new();
        let first = manager.create_scene("scene-a").unwrap();
        let second = manager.create_scene("scene-c").unwrap();
        assert_eq!(manager.active_scene_id(), Some(first));
        assert_eq!(manager.activate(second).unwrap(), Some(first));
        assert_eq!(manager.active_world().unwrap().name, "scene-c");
    }

    #[test]
    fn scene_worlds_keep_independent_entities_and_state() {
        let mut manager = SceneManager::new();
        let menu = manager.create_scene("scene-a").unwrap();
        let game = manager.create_scene("scene-b").unwrap();
        manager.scene_mut(game).unwrap().world.spawn(
            crate::runtime::Entity::new(crate::runtime::EntityId(0), "entity-a")
        ).unwrap();
        assert_eq!(manager.scene(menu).unwrap().world.len(), 0);
        assert_eq!(manager.scene(game).unwrap().world.len(), 1);
    }

    #[test]
    fn removing_active_scene_clears_active_reference() {
        let mut manager = SceneManager::new();
        let scene = manager.create_scene("temporary").unwrap();
        manager.remove_scene(scene).unwrap();
        assert_eq!(manager.active_scene_id(), None);
        assert!(manager.validate().is_ok());
    }

    #[test]
    fn unknown_scenes_cannot_be_activated_or_removed() {
        let mut manager = SceneManager::new();
        assert!(manager.activate(SceneId(99)).is_err());
        assert!(manager.remove_scene(SceneId(99)).is_err());
    }
}


#[cfg(test)]
mod audit_regression_tests {
    use super::*;

    #[test]
    fn rejects_deserialized_manager_with_reused_next_scene_id() {
        let mut manager = SceneManager::new();
        manager.create_scene("existing").unwrap();
        let mut encoded = serde_json::to_value(manager).unwrap();
        encoded["next_scene_id"] = serde_json::json!(1);
        let mut decoded: SceneManager = serde_json::from_value(encoded).unwrap();
        assert!(decoded.validate().is_err());
        assert!(decoded.create_scene("replacement").is_err());
    }
}
