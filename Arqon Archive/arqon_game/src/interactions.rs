use crate::runtime::{EntityId, RuntimeWorld};
use crate::systems::{EventQueue, FrameContext, GameSystem, RuntimeEvent, SystemPhase};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Component key used to opt an entity into the generic interaction pipeline.
pub const INTERACTABLE_COMPONENT: &str = "arqon.interactable";
/// Event consumed by InteractionSystem.
pub const INTERACTION_REQUEST_EVENT: &str = "game.interaction.request";
/// Event emitted after a request passes generic validation.
pub const INTERACTION_ACCEPTED_EVENT: &str = "game.interaction.accepted";
/// Event emitted when a request cannot be accepted.
pub const INTERACTION_REJECTED_EVENT: &str = "game.interaction.rejected";

/// Marks an entity as a possible interaction target.
///
/// The Game core does not define what an action does. A game may use action
/// names such as "open", "talk", "use", "inspect", or any custom name.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Interactable {
    pub enabled: bool,
    /// Empty means no actions are accepted. "*" accepts every non-empty action.
    pub actions: Vec<String>,
}

impl Interactable {
    pub fn new(actions: Vec<String>) -> Result<Self, String> {
        let value = Self { enabled: true, actions };
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.actions.len() > 256 {
            return Err("Interactable cannot declare more than 256 actions".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for action in &self.actions {
            if action.trim().is_empty() || action.len() > 128 {
                return Err("Interaction action names must contain 1 to 128 bytes".into());
            }
            if !seen.insert(action) {
                return Err("Interactable action names must be unique".into());
            }
        }
        Ok(())
    }

    pub fn allows(&self, action: &str) -> bool {
        self.enabled && !action.trim().is_empty()
            && (self.actions.iter().any(|allowed| allowed == "*")
                || self.actions.iter().any(|allowed| allowed == action))
    }
}

/// A request to invoke a game-defined action on one entity from another.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InteractionRequest {
    pub request_id: String,
    pub source: EntityId,
    pub target: EntityId,
    pub action: String,
    #[serde(default)]
    pub data: Value,
}

impl InteractionRequest {
    pub fn validate(&self) -> Result<(), String> {
        if self.request_id.trim().is_empty() || self.request_id.len() > 128 {
            return Err("Interaction request ID must contain 1 to 128 bytes".into());
        }
        if self.action.trim().is_empty() || self.action.len() > 128 {
            return Err("Interaction action must contain 1 to 128 bytes".into());
        }
        if self.data.to_string().len() > 65_536 {
            return Err("Interaction request data exceeds 64 KiB".into());
        }
        Ok(())
    }

    pub fn into_event(self, frame: u64) -> Result<RuntimeEvent, String> {
        self.validate()?;
        RuntimeEvent::new(INTERACTION_REQUEST_EVENT, serde_json::to_value(self)
            .map_err(|error| format!("Could not encode interaction request: {error}"))?, frame)
    }
}

/// Validates interaction requests without imposing gameplay semantics.
///
/// This system only checks entity availability and the target's opt-in action
/// list. It emits an accepted event for game-authored systems to handle. It
/// does not choose targets, calculate range, show UI, or execute game rules.
#[derive(Debug, Default, Clone, Copy)]
pub struct InteractionSystem;

impl GameSystem for InteractionSystem {
    fn name(&self) -> &str { "arqon.interactions" }
    fn phase(&self) -> SystemPhase { SystemPhase::PreUpdate }

    fn update(
        &mut self,
        world: &mut RuntimeWorld,
        frame: &FrameContext<'_>,
        events: &mut EventQueue,
    ) -> Result<(), String> {
        if !events.iter().any(|event| event.kind == INTERACTION_REQUEST_EVENT) {
            return Ok(());
        }
        let mut pending_events = events.clone();
        let requests = pending_events.drain_kind(INTERACTION_REQUEST_EVENT);
        for event in requests {
            let parsed = serde_json::from_value::<InteractionRequest>(event.payload);
            match parsed {
                Ok(request) => {
                    let rejection = validate_request(world, &request);
                    match rejection {
                        None => {
                            pending_events.publish(RuntimeEvent::new(
                                INTERACTION_ACCEPTED_EVENT,
                                json!({
                                    "request_id": request.request_id,
                                    "source": request.source.0,
                                    "target": request.target.0,
                                    "action": request.action,
                                    "data": request.data
                                }),
                                frame.frame,
                            )?)?;
                        }
                        Some(reason) => publish_rejection(&mut pending_events, &request.request_id, reason, frame.frame)?,
                    }
                }
                Err(error) => {
                    publish_rejection(&mut pending_events, "", format!("Malformed interaction request: {error}"), frame.frame)?;
                }
            }
        }
        *events = pending_events;
        Ok(())
    }
}

fn validate_request(world: &RuntimeWorld, request: &InteractionRequest) -> Option<String> {
    if let Err(error) = request.validate() { return Some(error); }

    match world.entity(request.source) {
        Some(entity) if entity.active => {},
        Some(_) => return Some("Interaction source entity is inactive".into()),
        None => return Some("Interaction source entity does not exist".into()),
    }

    let target = match world.entity(request.target) {
        Some(entity) if entity.active => entity,
        Some(_) => return Some("Interaction target entity is inactive".into()),
        None => return Some("Interaction target entity does not exist".into()),
    };
    let interactable = match target.component::<Interactable>(INTERACTABLE_COMPONENT) {
        Ok(Some(value)) => value,
        Ok(None) => return Some("Target entity is not marked as interactable".into()),
        Err(error) => return Some(format!("Target interactable component is invalid: {error}")),
    };
    if let Err(error) = interactable.validate() { return Some(error); }
    if !interactable.allows(&request.action) {
        return Some(format!("Target does not allow interaction action '{}'", request.action));
    }
    None
}

fn publish_rejection(
    events: &mut EventQueue,
    request_id: &str,
    reason: String,
    frame: u64,
) -> Result<(), String> {
    events.publish(RuntimeEvent::new(
        INTERACTION_REJECTED_EVENT,
        json!({ "request_id": request_id, "reason": reason }),
        frame,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{Entity, EntityId, InputFrame};
    use crate::systems::{EventQueue, FrameContext, RuntimeEvent};
    use serde_json::json;

    fn setup() -> (RuntimeWorld, EntityId, EntityId) {
        let mut world = RuntimeWorld::new("interaction-test").unwrap();
        let source = world.spawn(Entity::new(EntityId(0), "actor")).unwrap();
        let mut target_entity = Entity::new(EntityId(0), "door");
        target_entity.set_component(
            INTERACTABLE_COMPONENT,
            &Interactable::new(vec!["open".into(), "inspect".into()]).unwrap(),
        ).unwrap();
        let target = world.spawn(target_entity).unwrap();
        (world, source, target)
    }

    fn run(world: &mut RuntimeWorld, events: &mut EventQueue) {
        let input = InputFrame::default();
        let actions = crate::input::ActionFrame::default();
        let frame = FrameContext {
            frame: 7,
            delta_seconds: 0.016,
            elapsed_seconds: 0.016,
            input: &input,
            actions: &actions,
        };
        InteractionSystem.update(world, &frame, events).unwrap();
    }

    #[test]
    fn accepts_game_defined_action_and_preserves_custom_payload() {
        let (mut world, source, target) = setup();
        let mut events = EventQueue::default();
        events.publish(InteractionRequest {
            request_id: "req-1".into(),
            source,
            target,
            action: "open".into(),
            data: json!({ "key": "brass", "silent": true }),
        }.into_event(6).unwrap()).unwrap();

        run(&mut world, &mut events);
        let accepted = events.drain_kind(INTERACTION_ACCEPTED_EVENT);
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].payload["action"], "open");
        assert_eq!(accepted[0].payload["data"]["key"], "brass");
        assert_eq!(accepted[0].frame, 7);
    }

    #[test]
    fn rejects_actions_not_declared_by_target() {
        let (mut world, source, target) = setup();
        let mut events = EventQueue::default();
        events.publish(InteractionRequest {
            request_id: "req-2".into(),
            source,
            target,
            action: "hack".into(),
            data: Value::Null,
        }.into_event(6).unwrap()).unwrap();

        run(&mut world, &mut events);
        let rejected = events.drain_kind(INTERACTION_REJECTED_EVENT);
        assert_eq!(rejected.len(), 1);
        assert!(rejected[0].payload["reason"].as_str().unwrap().contains("does not allow"));
        assert!(events.drain_kind(INTERACTION_ACCEPTED_EVENT).is_empty());
    }

    #[test]
    fn rejects_inactive_or_missing_entities_and_disabled_targets() {
        let (mut world, source, target) = setup();
        world.entity_mut(target).unwrap().active = false;
        let mut events = EventQueue::default();
        events.publish(InteractionRequest {
            request_id: "req-3".into(),
            source,
            target,
            action: "open".into(),
            data: Value::Null,
        }.into_event(6).unwrap()).unwrap();

        run(&mut world, &mut events);
        assert_eq!(events.drain_kind(INTERACTION_REJECTED_EVENT).len(), 1);
    }

    #[test]
    fn malformed_requests_are_rejected_without_consuming_unrelated_events() {
        let (mut world, _, _) = setup();
        let mut events = EventQueue::default();
        events.publish(RuntimeEvent::new("game.other", json!({"keep": true}), 6).unwrap()).unwrap();
        events.publish(RuntimeEvent::new(INTERACTION_REQUEST_EVENT, json!({"bad": true}), 6).unwrap()).unwrap();

        run(&mut world, &mut events);
        assert_eq!(events.drain_kind("game.other").len(), 1);
        assert_eq!(events.drain_kind(INTERACTION_REJECTED_EVENT).len(), 1);
    }

    #[test]
    fn wildcard_target_accepts_custom_action_names() {
        let mut world = RuntimeWorld::new("wildcard").unwrap();
        let source = world.spawn(Entity::new(EntityId(0), "source")).unwrap();
        let mut target_entity = Entity::new(EntityId(0), "custom-target");
        target_entity.set_component(
            INTERACTABLE_COMPONENT,
            &Interactable::new(vec!["*".into()]).unwrap(),
        ).unwrap();
        let target = world.spawn(target_entity).unwrap();
        let mut events = EventQueue::default();
        events.publish(InteractionRequest {
            request_id: "req-5".into(),
            source,
            target,
            action: "activate_reactor".into(),
            data: Value::Null,
        }.into_event(6).unwrap()).unwrap();

        run(&mut world, &mut events);
        assert_eq!(events.drain_kind(INTERACTION_ACCEPTED_EVENT).len(), 1);
    }
}
