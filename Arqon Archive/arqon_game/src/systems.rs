use crate::input::ActionFrame;
use crate::runtime::{InputFrame, RuntimeWorld};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Explicit update phases let games control ordering without prescribing mechanics.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum SystemPhase {
    PreUpdate,
    Update,
    PostUpdate,
    LateUpdate,
}

/// Immutable input and timing snapshot shared by every system in one scheduler tick.
#[derive(Debug, Clone, Copy)]
pub struct FrameContext<'a> {
    pub frame: u64,
    pub delta_seconds: f64,
    pub elapsed_seconds: f64,
    pub input: &'a InputFrame,
    pub actions: &'a ActionFrame,
}

/// A namespaced event envelope. The event kind identifies its schema; payload
/// is validated structured data owned by the publishing game or extension.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RuntimeEvent {
    pub kind: String,
    pub payload: Value,
    pub frame: u64,
}

impl RuntimeEvent {
    pub fn new(kind: impl Into<String>, payload: Value, frame: u64) -> Result<Self, String> {
        let kind = kind.into();
        if kind.trim().is_empty() || kind.len() > 256 {
            return Err("Event kind must contain 1 to 256 bytes".into());
        }
        if payload.to_string().len() > 1_048_576 {
            return Err("Event payload exceeds 1 MiB".into());
        }
        let event = Self { kind, payload, frame };
        event.validate()?;
        Ok(event)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.kind.trim().is_empty() || self.kind.len() > 256 {
            return Err("Event kind must contain 1 to 256 bytes".into());
        }
        if self.payload.to_string().len() > 1_048_576 {
            return Err("Event payload exceeds 1 MiB".into());
        }
        Ok(())
    }
}

/// Deterministic FIFO event buffer. Consumers may inspect or drain events;
/// Game does not assign gameplay meaning to event names or payload schemas.
#[derive(Debug, Clone, Default)]
pub struct EventQueue {
    events: Vec<RuntimeEvent>,
    total_bytes: usize,
}

impl EventQueue {
    pub const MAX_EVENTS: usize = 65_536;
    pub const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;

    fn event_size(event: &RuntimeEvent) -> usize {
        event.kind.len().saturating_add(event.payload.to_string().len()).saturating_add(24)
    }

    pub fn publish(&mut self, event: RuntimeEvent) -> Result<(), String> {
        event.validate()?;
        if self.events.len() >= Self::MAX_EVENTS {
            return Err("Runtime event queue safety limit reached".into());
        }
        let event_bytes = Self::event_size(&event);
        if self.total_bytes.saturating_add(event_bytes) > Self::MAX_TOTAL_BYTES {
            return Err("Runtime event queue exceeds the 16 MiB total payload limit".into());
        }
        self.total_bytes += event_bytes;
        self.events.push(event);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &RuntimeEvent> { self.events.iter() }
    pub fn len(&self) -> usize { self.events.len() }
    pub fn is_empty(&self) -> bool { self.events.is_empty() }

    pub fn drain_kind(&mut self, kind: &str) -> Vec<RuntimeEvent> {
        let mut matched = Vec::new();
        let mut remaining = Vec::with_capacity(self.events.len());
        let mut remaining_bytes = 0usize;
        for event in self.events.drain(..) {
            if event.kind == kind { matched.push(event); }
            else {
                remaining_bytes = remaining_bytes.saturating_add(Self::event_size(&event));
                remaining.push(event);
            }
        }
        self.events = remaining;
        self.total_bytes = remaining_bytes;
        matched
    }

    pub fn drain_all(&mut self) -> Vec<RuntimeEvent> {
        self.total_bytes = 0;
        std::mem::take(&mut self.events)
    }
}

/// A game-authored system. Systems receive the generic world and may define
/// any behavior; the scheduler contains no genre-specific logic.
pub trait GameSystem {
    fn name(&self) -> &str;
    fn phase(&self) -> SystemPhase { SystemPhase::Update }
    fn priority(&self) -> i32 { 0 }
    /// Clears system-owned transient state when the session is reset.
    fn on_reset(&mut self) {}
    /// Reconciles system-owned state after a world snapshot is restored.
    fn on_restore(&mut self, _restored_frame: u64) {}
    fn update(
        &mut self,
        world: &mut RuntimeWorld,
        frame: &FrameContext<'_>,
        events: &mut EventQueue,
    ) -> Result<(), String>;
}

struct RegisteredSystem {
    registration_order: u64,
    system: Box<dyn GameSystem>,
}

/// Runs systems in stable phase/priority/registration order.
#[derive(Default)]
pub struct RuntimeScheduler {
    systems: Vec<RegisteredSystem>,
    next_registration_order: u64,
    tick: u64,
}

impl RuntimeScheduler {
    pub fn new() -> Self { Self::default() }

    pub const MAX_SYSTEMS: usize = 4096;

    pub fn register<S: GameSystem + 'static>(&mut self, system: S) -> Result<(), String> {
        if self.systems.len() >= Self::MAX_SYSTEMS {
            return Err("Runtime scheduler exceeds 4096 systems".into());
        }
        let name = system.name();
        if name.trim().is_empty() || name.len() > 256 {
            return Err("System name must contain 1 to 256 bytes".into());
        }
        if self.systems.iter().any(|entry| entry.system.name() == name) {
            return Err(format!("System '{}' is already registered", name));
        }
        let order = self.next_registration_order;
        self.next_registration_order = self.next_registration_order.checked_add(1)
            .ok_or_else(|| "System registration order exhausted".to_string())?;
        self.systems.push(RegisteredSystem { registration_order: order, system: Box::new(system) });
        Ok(())
    }

    pub fn system_names(&self) -> Vec<&str> {
        let mut systems: Vec<_> = self.systems.iter().collect();
        systems.sort_by_key(|entry| (entry.system.phase(), entry.system.priority(), entry.registration_order));
        systems.into_iter().map(|entry| entry.system.name()).collect()
    }

    pub fn run_frame(
        &mut self,
        world: &mut RuntimeWorld,
        delta_seconds: f64,
        elapsed_seconds: f64,
        input: &InputFrame,
        actions: &ActionFrame,
        events: &mut EventQueue,
    ) -> Result<u64, String> {
        input.validate()?;
        actions.validate()?;
        if !delta_seconds.is_finite() || delta_seconds < 0.0 || delta_seconds > 1.0
            || !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
            return Err("Scheduler timing values must be finite and delta must be between 0 and 1 second".into());
        }
        world.validate()?;
        let frame_number = self.tick.checked_add(1)
            .ok_or_else(|| "Scheduler frame counter exhausted".to_string())?;
        let mut pending_events = events.clone();
        let frame = FrameContext {
            frame: frame_number,
            delta_seconds,
            elapsed_seconds,
            input,
            actions,
        };

        let mut order: Vec<usize> = (0..self.systems.len()).collect();
        order.sort_by_key(|index| {
            let entry = &self.systems[*index];
            (entry.system.phase(), entry.system.priority(), entry.registration_order)
        });

        for index in order {
            let system_name = self.systems[index].system.name().to_string();
            self.systems[index].system.update(world, &frame, &mut pending_events)
                .map_err(|error| format!("System '{}': {}", system_name, error))?;
        }
        world.validate().map_err(|error| format!("Scheduler produced invalid world state: {}", error))?;
        *events = pending_events;
        self.tick = frame_number;
        Ok(frame_number)
    }

    pub fn tick(&self) -> u64 { self.tick }

    pub fn reset(&mut self) {
        self.tick = 0;
        for entry in &mut self.systems { entry.system.on_reset(); }
    }

    pub fn restore_tick(&mut self, tick: u64) {
        self.tick = tick;
        for entry in &mut self.systems { entry.system.on_restore(tick); }
    }

    /// Number of registered systems currently owned by this scheduler.
    pub fn system_count(&self) -> usize { self.systems.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Recorder {
        name: &'static str,
        phase: SystemPhase,
        priority: i32,
        output: std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>,
    }

    impl GameSystem for Recorder {
        fn name(&self) -> &str { self.name }
        fn phase(&self) -> SystemPhase { self.phase }
        fn priority(&self) -> i32 { self.priority }
        fn update(&mut self, _world: &mut RuntimeWorld, frame: &FrameContext<'_>, events: &mut EventQueue) -> Result<(), String> {
            self.output.lock().unwrap().push(self.name);
            events.publish(RuntimeEvent::new("test.tick", json!({"frame": frame.frame}), frame.frame)?)
        }
    }

    #[test]
    fn systems_run_in_stable_phase_priority_and_registration_order() {
        let output = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut scheduler = RuntimeScheduler::new();
        for (name, phase, priority) in [
            ("late", SystemPhase::LateUpdate, 0),
            ("update-b", SystemPhase::Update, 2),
            ("pre", SystemPhase::PreUpdate, 0),
            ("update-a", SystemPhase::Update, 1),
        ] {
            scheduler.register(Recorder { name, phase, priority, output: output.clone() }).unwrap();
        }
        let mut world = RuntimeWorld::new("test").unwrap();
        let mut events = EventQueue::default();
        scheduler.run_frame(&mut world, 0.016, 0.016, &InputFrame::default(), &ActionFrame::default(), &mut events).unwrap();
        assert_eq!(*output.lock().unwrap(), vec!["pre", "update-a", "update-b", "late"]);
        assert_eq!(events.len(), 4);
        assert_eq!(scheduler.tick(), 1);
    }

    #[test]
    fn event_queue_enforces_aggregate_payload_budget() {
        let mut events = EventQueue::default();
        let payload = serde_json::json!({"data": "x".repeat(900_000)});
        for index in 0..19 {
            let event = RuntimeEvent::new(format!("event.{index}"), payload.clone(), index).unwrap();
            let result = events.publish(event);
            if index < 18 { assert!(result.is_ok()); }
            else { assert!(result.is_err()); }
        }
        assert_eq!(events.len(), 18);
        assert_eq!(events.drain_all().len(), 18);
        assert!(events.publish(RuntimeEvent::new("after-drain", serde_json::json!({}), 1).unwrap()).is_ok());
    }

    #[test]
    fn event_queue_revalidates_events_created_without_constructor() {
        let mut events = EventQueue::default();
        let invalid = RuntimeEvent { kind: String::new(), payload: json!({}), frame: 1 };
        assert!(events.publish(invalid).is_err());
        assert!(events.is_empty());
    }

    #[test]
    fn events_can_be_consumed_by_kind_without_losing_other_events() {
        let mut events = EventQueue::default();
        events.publish(RuntimeEvent::new("game.score", json!({"value": 10}), 1).unwrap()).unwrap();
        events.publish(RuntimeEvent::new("game.pause", json!({}), 1).unwrap()).unwrap();
        assert_eq!(events.drain_kind("game.score").len(), 1);
        assert_eq!(events.len(), 1);
        assert_eq!(events.drain_all()[0].kind, "game.pause");
        assert!(events.is_empty());
    }

    #[test]
    fn scheduler_does_not_commit_events_when_a_later_system_fails() {
        struct PublishThenFail { fail: bool }
        impl GameSystem for PublishThenFail {
            fn name(&self) -> &str { if self.fail { "fail" } else { "publish" } }
            fn priority(&self) -> i32 { if self.fail { 1 } else { 0 } }
            fn update(&mut self, _world: &mut RuntimeWorld, frame: &FrameContext<'_>, events: &mut EventQueue) -> Result<(), String> {
                if self.fail { return Err("expected test failure".into()); }
                events.publish(RuntimeEvent::new("test.pending", json!({}), frame.frame)?)
            }
        }
        let mut scheduler = RuntimeScheduler::new();
        scheduler.register(PublishThenFail { fail: false }).unwrap();
        scheduler.register(PublishThenFail { fail: true }).unwrap();
        let mut world = RuntimeWorld::new("test").unwrap();
        let mut events = EventQueue::default();
        assert!(scheduler.run_frame(&mut world, 0.016, 0.016, &InputFrame::default(), &ActionFrame::default(), &mut events).is_err());
        assert!(events.is_empty());
        assert_eq!(scheduler.tick(), 0);
    }

    #[test]
    fn scheduler_rejects_invalid_world_mutations_before_advancing_tick() {
        struct InvalidSystem;
        impl GameSystem for InvalidSystem {
            fn name(&self) -> &str { "invalid-world" }
            fn update(&mut self, world: &mut RuntimeWorld, _frame: &FrameContext<'_>, _events: &mut EventQueue) -> Result<(), String> {
                let id = world.spawn(crate::runtime::Entity::new(crate::runtime::EntityId(0), "invalid"))?;
                world.entity_mut(id).unwrap().transform.position[0] = f64::NAN;
                Ok(())
            }
        }
        let mut scheduler = RuntimeScheduler::new();
        scheduler.register(InvalidSystem).unwrap();
        let mut world = RuntimeWorld::new("test").unwrap();
        let result = scheduler.run_frame(&mut world, 0.016, 0.016, &InputFrame::default(), &ActionFrame::default(), &mut EventQueue::default());
        assert!(result.is_err());
        assert_eq!(scheduler.tick(), 0);
    }

    #[test]
    fn duplicate_system_names_and_invalid_frames_are_rejected() {
        let output = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let make = || Recorder { name: "same", phase: SystemPhase::Update, priority: 0, output: output.clone() };
        let mut scheduler = RuntimeScheduler::new();
        scheduler.register(make()).unwrap();
        assert!(scheduler.register(make()).is_err());
        let mut world = RuntimeWorld::new("test").unwrap();
        assert!(scheduler.run_frame(&mut world, f64::NAN, 0.0, &InputFrame::default(), &ActionFrame::default(), &mut EventQueue::default()).is_err());
        assert_eq!(scheduler.tick(), 0);
    }

    #[test]
    fn systems_can_mutate_generic_world_and_publish_custom_events() {
        struct SpawnSystem;
        impl GameSystem for SpawnSystem {
            fn name(&self) -> &str { "spawn" }
            fn update(&mut self, world: &mut RuntimeWorld, frame: &FrameContext<'_>, events: &mut EventQueue) -> Result<(), String> {
                let id = world.spawn(crate::runtime::Entity::new(crate::runtime::EntityId(0), "custom entity"))?;
                events.publish(RuntimeEvent::new("custom.entity_spawned", json!({"id": id.0}), frame.frame)?)
            }
        }
        let mut scheduler = RuntimeScheduler::new();
        scheduler.register(SpawnSystem).unwrap();
        let mut world = RuntimeWorld::new("test").unwrap();
        let mut events = EventQueue::default();
        scheduler.run_frame(&mut world, 0.016, 0.016, &InputFrame::default(), &ActionFrame::default(), &mut events).unwrap();
        assert_eq!(world.len(), 1);
        assert_eq!(events.iter().next().unwrap().kind, "custom.entity_spawned");
    }
}
