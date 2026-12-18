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
    pub const MAX_SCENES: usize = 4096;
    pub const MAX_TOTAL_ENTITIES: usize = 1_000_000;

    pub fn new() -> Self { Self::default() }

    pub fn create_scene(&mut self, name: impl Into<String>) -> Result<SceneId, String> {
        let world = RuntimeWorld::new(name)?;
        self.insert_scene(world)
    }

    pub fn insert_scene(&mut self, world: RuntimeWorld) -> Result<SceneId, String> {
        if self.scenes.len() >= Self::MAX_SCENES {
            return Err("Scene manager exceeds 4096 scenes".into());
        }
        let existing_entities = self.scenes.values().map(|scene| scene.world.len()).sum::<usize>();
        if existing_entities.saturating_add(world.len()) > Self::MAX_TOTAL_ENTITIES {
            return Err("Scene manager exceeds 1,000,000 total entities".into());
        }
        world.validate()?;
        let id = SceneId(self.next_scene_id);
        if id.0 == 0 || self.scenes.contains_key(&id)
            || self.scenes.keys().next_back().is_some_and(|last| last.0 >= id.0) {
            return Err("Scene ID allocator would reuse an existing or reserved ID".into());
        }
        let next_id = self.next_scene_id.checked_add(1)
            .ok_or_else(|| "Scene ID space exhausted".to_string())?;
        self.next_scene_id = next_id;
        self.scenes.insert(id, Scene { id, world });
        if self.active_scene.is_none() {
            self.active_scene = Some(id);
        }
        Ok(id)
    }

    pub fn activate(&mut self, id: SceneId) -> Result<Option<SceneId>, String> {
        if !self.scenes.contains_key(&id) {
            return Err("Scene does not exist".into());
        }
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

    pub fn validate_limits(&self) -> Result<(), String> {
        if self.scenes.len() > Self::MAX_SCENES {
            return Err("Scene manager exceeds 4096 scenes".into());
        }
        let total_entities = self.scenes.values().map(|scene| scene.world.len()).sum::<usize>();
        if total_entities > Self::MAX_TOTAL_ENTITIES {
            return Err("Scene manager exceeds 1,000,000 total entities".into());
        }
        if self.next_scene_id == 0 || self.scenes.keys().next_back().is_some_and(|last| last.0 >= self.next_scene_id) {
            return Err("Scene ID allocator is not ahead of existing scenes".into());
        }
        if self.active_scene.is_some_and(|id| !self.scenes.contains_key(&id)) {
            return Err("Active scene reference is invalid".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_limits()?;
        if self.scenes.len() > Self::MAX_SCENES {
            return Err("Scene manager exceeds 4096 scenes".into());
        }
        let max_id = self.scenes.keys().map(|id| id.0).max().unwrap_or(0);
        if self.next_scene_id == 0 || self.next_scene_id <= max_id {
            return Err("Scene ID allocator is not ahead of existing scenes".into());
        }
        if self.active_scene.is_some_and(|id| !self.scenes.contains_key(&id)) {
            return Err("Active scene reference is invalid".into());
        }
        for (id, scene) in &self.scenes {
            if *id != scene.id {
                return Err("Scene map key does not match scene ID".into());
            }
            scene.world.validate()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_scene_count_over_limit() {
        let mut manager = SceneManager::new();
        for index in 0..SceneManager::MAX_SCENES {
            manager.create_scene(format!("scene-{index}")).unwrap();
        }
        assert!(manager.create_scene("overflow").is_err());
    }

    #[test]
    fn rejects_corrupted_scene_allocator_without_replacing_existing_scene() {
        let mut manager = SceneManager::new();
        let first = manager.create_scene("first").unwrap();
        let mut encoded = serde_json::to_value(&manager).unwrap();
        encoded["next_scene_id"] = serde_json::json!(1);
        let mut corrupted: SceneManager = serde_json::from_value(encoded).unwrap();
        assert!(corrupted.validate().is_err());
        assert!(corrupted.create_scene("second").is_err());
        assert_eq!(corrupted.scene(first).unwrap().name(), "first");
    }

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
