use crate::camera::Camera2D;
use crate::input::{ActionFrame, InputActionMap};
use crate::runtime::{InputFrame, RuntimeState, RuntimeWorld};
use crate::scenes::{SceneId, SceneManager};
use crate::systems::{EventQueue, GameSystem, RuntimeEvent, RuntimeScheduler};

/// Coordinates the generic runtime, scenes, input mapping and game systems.
/// Hosts provide normalized input; game-specific behavior remains in systems.
pub struct GameSession {
    pub scenes: SceneManager,
    pub input_map: InputActionMap,
    pub events: EventQueue,
    scheduler: RuntimeScheduler,
    state: RuntimeState,
    elapsed_seconds: f64,
    frame: u64,
    last_actions: ActionFrame,
}

impl Default for GameSession {
    fn default() -> Self {
        Self::new()
    }
}

impl GameSession {
    pub fn new() -> Self {
        Self {
            scenes: SceneManager::new(),
            input_map: InputActionMap::new(),
            events: EventQueue::default(),
            scheduler: RuntimeScheduler::new(),
            state: RuntimeState::Ready,
            elapsed_seconds: 0.0,
            frame: 0,
            last_actions: ActionFrame::default(),
        }
    }

    pub fn create_scene(&mut self, name: impl Into<String>) -> Result<SceneId, String> {
        self.scenes.create_scene(name)
    }

    pub fn insert_world(&mut self, world: RuntimeWorld) -> Result<SceneId, String> {
        self.scenes.insert_scene(world)
    }

    pub fn register_system<S: GameSystem + 'static>(&mut self, system: S) -> Result<(), String> {
        self.scheduler.register(system)
    }

    pub fn state(&self) -> RuntimeState { self.state }
    pub fn frame(&self) -> u64 { self.frame }
    pub fn elapsed_seconds(&self) -> f64 { self.elapsed_seconds }
    pub fn scheduler(&self) -> &RuntimeScheduler { &self.scheduler }
    pub fn actions(&self) -> &ActionFrame { &self.last_actions }

    pub fn start(&mut self) -> Result<(), String> {
        if self.state == RuntimeState::Stopped {
            return Err("Stopped game session must be reset before starting".into());
        }
        if self.scenes.active_scene_id().is_none() {
            return Err("Game session needs an active scene before starting".into());
        }
        self.scenes.validate()?;
        self.state = RuntimeState::Running;
        Ok(())
    }

    pub fn pause(&mut self) {
        if self.state == RuntimeState::Running { self.state = RuntimeState::Paused; }
    }

    pub fn resume(&mut self) {
        if self.state == RuntimeState::Paused { self.state = RuntimeState::Running; }
    }

    pub fn stop(&mut self) {
        self.state = RuntimeState::Stopped;
    }

    /// Resets session timing and queued events but preserves scenes, systems
    /// and input configuration. Every registered system receives `on_reset`.
    pub fn reset(&mut self) {
        self.state = RuntimeState::Ready;
        self.elapsed_seconds = 0.0;
        self.frame = 0;
        self.last_actions = ActionFrame::default();
        self.scheduler.reset();
        self.events.drain_all();
    }

    /// Executes one simulation frame on the active scene.
    pub fn advance(&mut self, delta_seconds: f64, input: &InputFrame) -> Result<bool, String> {
        input.validate()?;
        if !delta_seconds.is_finite() || delta_seconds < 0.0 || delta_seconds > 1.0 {
            return Err("Frame delta must be finite and between 0 and 1 second".into());
        }
        if self.state != RuntimeState::Running { return Ok(false); }
        self.scenes.validate_limits()?;
        let next_elapsed = self.elapsed_seconds + delta_seconds;
        if !next_elapsed.is_finite() {
            return Err("Game session elapsed time overflowed".into());
        }
        let actions: ActionFrame = self.input_map.evaluate(input)?;
        let world = self.scenes.active_world_mut()
            .ok_or_else(|| "Game session has no active scene".to_string())?;
        let next_frame = self.scheduler.run_frame(
            world,
            delta_seconds,
            next_elapsed,
            input,
            &actions,
            &mut self.events,
        )?;
        self.elapsed_seconds = next_elapsed;
        self.frame = next_frame;
        self.last_actions = actions;
        Ok(true)
    }

    /// Extracts the active scene's renderer-neutral 2D draw list. The host is
    /// responsible for translating this frame into Graphics commands.
    pub fn render_frame_2d(&self) -> Result<crate::render::RenderFrame2D, String> {
        let scene = self.scenes.active_scene()
            .ok_or_else(|| "Game session has no active scene".to_string())?;
        crate::render::RenderFrame2D::from_scene(scene)
    }

    /// Extracts the active scene and applies a validated camera before the
    /// host converts render items into backend drawing commands.
    pub fn render_frame_2d_with_camera(
        &self,
        camera: Camera2D,
    ) -> Result<crate::render::RenderFrame2D, String> {
        let scene = self.scenes.active_scene()
            .ok_or_else(|| "Game session has no active scene".to_string())?;
        crate::render::RenderFrame2D::from_scene_with_camera(scene, camera)
    }

    /// Captures generic scene/world state and simulation timing.
    pub fn snapshot(&self) -> Result<crate::snapshot::GameSnapshot, String> {
        crate::snapshot::GameSnapshot::new(&self.scenes, self.elapsed_seconds, self.frame)
    }

    /// Restores scene/world state and timing while retaining registered systems
    /// and input mappings. Every registered system receives `on_restore`.
    pub fn restore_snapshot(&mut self, snapshot: crate::snapshot::GameSnapshot) -> Result<(), String> {
        snapshot.validate()?;
        self.scenes = snapshot.scenes;
        self.elapsed_seconds = snapshot.elapsed_seconds;
        self.frame = snapshot.frame;
        self.last_actions = ActionFrame::default();
        self.scheduler.restore_tick(snapshot.frame);
        self.state = RuntimeState::Ready;
        self.events.drain_all();
        Ok(())
    }

    pub fn publish_event(&mut self, event: RuntimeEvent) -> Result<(), String> {
        self.events.publish(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::InputContext;
    use crate::runtime::{Entity, EntityId};
    use crate::systems::{FrameContext, SystemPhase};
    use serde_json::json;

    struct CounterSystem;

    impl GameSystem for CounterSystem {
        fn name(&self) -> &str { "counter" }
        fn phase(&self) -> SystemPhase { SystemPhase::Update }
        fn update(
            &mut self,
            world: &mut RuntimeWorld,
            frame: &FrameContext<'_>,
            events: &mut EventQueue,
        ) -> Result<(), String> {
            let entity = world.entities().next().map(|entity| entity.id);
            if let Some(id) = entity {
                let entity = world.entity_mut(id).unwrap();
                let count = entity.components.get("test.count").and_then(|value| value.as_u64()).unwrap_or(0);
                entity.components.insert("test.count".into(), json!(count + 1));
            }
            events.publish(RuntimeEvent::new("test.frame", json!({"frame": frame.frame}), frame.frame)?)
        }
    }

    #[test]
    fn session_connects_scene_scheduler_events_and_clock() {
        let mut session = GameSession::new();
        session.create_scene("main").unwrap();
        session.scenes.active_world_mut().unwrap().spawn(Entity::new(EntityId(0), "counter")).unwrap();
        session.register_system(CounterSystem).unwrap();
        session.start().unwrap();
        assert!(session.advance(0.016, &InputFrame::default()).unwrap());
        assert_eq!(session.frame(), 1);
        assert_eq!(session.scenes.active_world().unwrap().entities().next().unwrap().components["test.count"], 1);
        assert_eq!(session.events.len(), 1);
    }

    #[test]
    fn pause_resume_and_reset_control_the_integrated_loop() {
        let mut session = GameSession::new();
        session.create_scene("main").unwrap();
        session.start().unwrap();
        assert!(session.advance(0.02, &InputFrame::default()).unwrap());
        session.pause();
        assert!(!session.advance(0.02, &InputFrame::default()).unwrap());
        session.resume();
        assert!(session.advance(0.02, &InputFrame::default()).unwrap());
        assert_eq!(session.frame(), 2);
        session.publish_event(RuntimeEvent::new("test.pending", json!({}), 2).unwrap()).unwrap();
        session.reset();
        assert_eq!(session.state(), RuntimeState::Ready);
        assert_eq!(session.frame(), 0);
        assert_eq!(session.elapsed_seconds(), 0.0);
        assert!(session.events.is_empty());
        session.start().unwrap();
        assert!(session.advance(0.02, &InputFrame::default()).unwrap());
        assert_eq!(session.frame(), 1);
    }

    #[test]
    fn generic_snapshot_restores_scenes_and_clock_without_dropping_systems() {
        let mut session = GameSession::new();
        session.create_scene("first").unwrap();
        session.register_system(CounterSystem).unwrap();
        session.start().unwrap();
        session.advance(0.05, &InputFrame::default()).unwrap();
        let snapshot = session.snapshot().unwrap();
        session.create_scene("temporary").unwrap();
        session.restore_snapshot(snapshot).unwrap();
        assert_eq!(session.scenes.len(), 1);
        assert_eq!(session.frame(), 1);
        assert_eq!(session.elapsed_seconds(), 0.05);
        assert_eq!(session.state(), RuntimeState::Ready);
        session.start().unwrap();
        session.advance(0.05, &InputFrame::default()).unwrap();
        assert_eq!(session.frame(), 2);
    }

    #[test]
    fn system_owned_state_is_reconciled_on_reset_and_snapshot_restore() {
        struct StatefulSystem { ticks: u64 }
        impl GameSystem for StatefulSystem {
            fn name(&self) -> &str { "stateful" }
            fn on_reset(&mut self) { self.ticks = 0; }
            fn on_restore(&mut self, restored_frame: u64) { self.ticks = restored_frame; }
            fn update(
                &mut self,
                world: &mut RuntimeWorld,
                _frame: &FrameContext<'_>,
                _events: &mut EventQueue,
            ) -> Result<(), String> {
                self.ticks += 1;
                let entity_id = world.entities().next().map(|entity| entity.id);
                if let Some(entity_id) = entity_id {
                    world.entity_mut(entity_id).unwrap().components.insert("system.ticks".into(), json!(self.ticks));
                }
                Ok(())
            }
        }

        let mut session = GameSession::new();
        session.create_scene("main").unwrap();
        session.scenes.active_world_mut().unwrap().spawn(Entity::new(EntityId(0), "state")).unwrap();
        session.register_system(StatefulSystem { ticks: 0 }).unwrap();
        session.start().unwrap();
        session.advance(0.01, &InputFrame::default()).unwrap();
        let snapshot = session.snapshot().unwrap();
        session.advance(0.01, &InputFrame::default()).unwrap();
        assert_eq!(session.scenes.active_world().unwrap().entities().next().unwrap().components["system.ticks"], 2);

        session.restore_snapshot(snapshot).unwrap();
        session.start().unwrap();
        session.advance(0.01, &InputFrame::default()).unwrap();
        assert_eq!(session.scenes.active_world().unwrap().entities().next().unwrap().components["system.ticks"], 2);

        session.reset();
        session.start().unwrap();
        session.advance(0.01, &InputFrame::default()).unwrap();
        assert_eq!(session.scenes.active_world().unwrap().entities().next().unwrap().components["system.ticks"], 1);
    }

    #[test]
    fn session_requires_a_scene_and_rejects_invalid_time() {
        let mut session = GameSession::new();
        assert!(session.start().is_err());
        session.create_scene("main").unwrap();
        session.start().unwrap();
        assert!(session.advance(f64::NAN, &InputFrame::default()).is_err());
        assert_eq!(session.frame(), 0);
    }

    #[test]
    fn action_contexts_are_evaluated_before_system_execution() {
        struct ActionCheck;
        impl GameSystem for ActionCheck {
            fn name(&self) -> &str { "action-check" }
            fn update(
                &mut self,
                _world: &mut RuntimeWorld,
                frame: &FrameContext<'_>,
                _events: &mut EventQueue,
            ) -> Result<(), String> {
                if !frame.actions.was_pressed("custom.confirm") {
                    return Err("Mapped action was not visible to the system".into());
                }
                Ok(())
            }
        }

        let mut session = GameSession::new();
        session.create_scene("menu").unwrap();
        let mut context = InputContext::new("menu", 0).unwrap();
        context.bind_button("host.enter", "custom.confirm").unwrap();
        session.input_map.register_context(context).unwrap();
        session.input_map.set_enabled("menu", true).unwrap();
        session.register_system(ActionCheck).unwrap();
        session.start().unwrap();
        let input = InputFrame { buttons_pressed: vec!["host.enter".into()], ..InputFrame::default() };
        assert!(session.advance(0.016, &input).unwrap());
    }
}
