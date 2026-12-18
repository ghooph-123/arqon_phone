use crate::runtime::InputFrame;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A host-independent mapping from normalized input names to game actions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum InputBinding {
    Button { source: String, action: String },
    Axis { source: String, action: String, scale: f32, deadzone: f32 },
}

impl InputBinding {
    fn validate(&self) -> Result<(), String> {
        match self {
            Self::Button { source, action } => {
                validate_name(source, "input source")?;
                validate_name(action, "action")?;
            }
            Self::Axis { source, action, scale, deadzone } => {
                validate_name(source, "input source")?;
                validate_name(action, "axis action")?;
                if !scale.is_finite() || !deadzone.is_finite() || !(0.0..1.0).contains(deadzone) {
                    return Err("Axis scale must be finite and deadzone must be in [0, 1)".into());
                }
            }
        }
        Ok(())
    }
}

fn validate_name(value: &str, label: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > 128 {
        Err(format!("{} name must contain 1 to 128 bytes", label))
    } else {
        Ok(())
    }
}

/// Named set of mappings that can be enabled or disabled independently.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InputContext {
    pub name: String,
    pub priority: i32,
    pub bindings: Vec<InputBinding>,
}

impl InputContext {
    pub fn new(name: impl Into<String>, priority: i32) -> Result<Self, String> {
        let name = name.into();
        validate_name(&name, "input context")?;
        Ok(Self { name, priority, bindings: Vec::new() })
    }

    pub fn bind_button(&mut self, source: impl Into<String>, action: impl Into<String>) -> Result<(), String> {
        if self.bindings.len() >= 4096 { return Err("Input context exceeds 4096 bindings".into()); }
        let binding = InputBinding::Button { source: source.into(), action: action.into() };
        binding.validate()?;
        self.bindings.push(binding);
        Ok(())
    }

    pub fn bind_axis(
        &mut self,
        source: impl Into<String>,
        action: impl Into<String>,
        scale: f32,
        deadzone: f32,
    ) -> Result<(), String> {
        if self.bindings.len() >= 4096 { return Err("Input context exceeds 4096 bindings".into()); }
        let binding = InputBinding::Axis { source: source.into(), action: action.into(), scale, deadzone };
        binding.validate()?;
        self.bindings.push(binding);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_name(&self.name, "input context")?;
        if self.bindings.len() > 4096 {
            return Err("Input context exceeds 4096 bindings".into());
        }
        for binding in &self.bindings { binding.validate()?; }
        Ok(())
    }
}

/// Resolved actions for one simulation frame.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ActionFrame {
    pub down: BTreeSet<String>,
    pub pressed: BTreeSet<String>,
    pub released: BTreeSet<String>,
    pub axes: BTreeMap<String, f32>,
}

impl ActionFrame {
    pub fn validate(&self) -> Result<(), String> {
        if self.down.len() > 65_536 || self.pressed.len() > 65_536
            || self.released.len() > 65_536 || self.axes.len() > 65_536 {
            return Err("Resolved action frame exceeds 65,536 entries per collection".into());
        }
        if self.down.iter().chain(self.pressed.iter()).chain(self.released.iter())
            .chain(self.axes.keys()).any(|name| name.trim().is_empty() || name.len() > 128) {
            return Err("Resolved action names must contain 1 to 128 bytes".into());
        }
        if self.axes.values().any(|value| !value.is_finite() || value.abs() > 1.0) {
            return Err("Resolved action axes must be finite and between -1 and 1".into());
        }
        Ok(())
    }

    pub fn is_down(&self, action: &str) -> bool { self.down.contains(action) }
    pub fn was_pressed(&self, action: &str) -> bool { self.pressed.contains(action) }
    pub fn was_released(&self, action: &str) -> bool { self.released.contains(action) }
    pub fn axis(&self, action: &str) -> f32 { self.axes.get(action).copied().unwrap_or(0.0) }
}

/// Evaluates enabled input contexts. It knows only normalized source names,
/// never keyboards, controllers, windows, operating systems or network input.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InputActionMap {
    contexts: BTreeMap<String, InputContext>,
    enabled: BTreeSet<String>,
}

impl InputActionMap {
    pub const MAX_CONTEXTS: usize = 4096;
    pub const MAX_TOTAL_BINDINGS: usize = 65_536;

    pub fn new() -> Self { Self::default() }

    pub fn register_context(&mut self, context: InputContext) -> Result<(), String> {
        if self.contexts.len() >= Self::MAX_CONTEXTS {
            return Err("Input action map exceeds 4096 contexts".into());
        }
        let existing_bindings = self.contexts.values().map(|entry| entry.bindings.len()).sum::<usize>();
        if existing_bindings.saturating_add(context.bindings.len()) > Self::MAX_TOTAL_BINDINGS {
            return Err("Input action map exceeds 65,536 total bindings".into());
        }
        context.validate()?;
        if self.contexts.contains_key(&context.name) {
            return Err(format!("Input context '{}' is already registered", context.name));
        }
        self.contexts.insert(context.name.clone(), context);
        Ok(())
    }

    pub fn set_enabled(&mut self, name: &str, enabled: bool) -> Result<(), String> {
        if !self.contexts.contains_key(name) {
            return Err(format!("Input context '{}' does not exist", name));
        }
        if enabled { self.enabled.insert(name.to_string()); }
        else { self.enabled.remove(name); }
        Ok(())
    }

    pub fn is_enabled(&self, name: &str) -> bool { self.enabled.contains(name) }
    pub fn context(&self, name: &str) -> Option<&InputContext> { self.contexts.get(name) }

    pub fn context_mut(&mut self, name: &str) -> Option<&mut InputContext> { self.contexts.get_mut(name) }

    pub fn evaluate(&self, input: &InputFrame) -> Result<ActionFrame, String> {
        self.validate()?;
        input.validate()?;
        let mut contexts: Vec<_> = self.contexts.values()
            .filter(|context| self.enabled.contains(&context.name))
            .collect();
        contexts.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.name.cmp(&b.name)));

        let mut result = ActionFrame::default();
        let mut claimed_actions = BTreeSet::new();
        let mut index = 0;

        while index < contexts.len() {
            let priority = contexts[index].priority;
            let mut layer = ActionFrame::default();
            let mut layer_actions = BTreeSet::new();

            while index < contexts.len() && contexts[index].priority == priority {
                for binding in &contexts[index].bindings {
                    match binding {
                        InputBinding::Button { source, action } => {
                            layer_actions.insert(action.clone());
                            if input.is_down(source) { layer.down.insert(action.clone()); }
                            if input.was_pressed(source) { layer.pressed.insert(action.clone()); }
                            if input.was_released(source) { layer.released.insert(action.clone()); }
                        }
                        InputBinding::Axis { source, action, scale, deadzone } => {
                            layer_actions.insert(action.clone());
                            let raw = input.axis(source).clamp(-1.0, 1.0);
                            let magnitude = raw.abs();
                            let adjusted = if magnitude <= *deadzone {
                                0.0
                            } else {
                                raw.signum() * ((magnitude - *deadzone) / (1.0 - *deadzone)) * scale
                            };
                            let value = layer.axes.entry(action.clone()).or_insert(0.0);
                            *value = (*value + adjusted).clamp(-1.0, 1.0);
                        }
                    }
                }
                index += 1;
            }

            for action in &layer.down {
                if !claimed_actions.contains(action) { result.down.insert(action.clone()); }
            }
            for action in &layer.pressed {
                if !claimed_actions.contains(action) { result.pressed.insert(action.clone()); }
            }
            for action in &layer.released {
                if !claimed_actions.contains(action) { result.released.insert(action.clone()); }
            }
            for (action, value) in layer.axes {
                if !claimed_actions.contains(&action) { result.axes.insert(action, value); }
            }
            claimed_actions.extend(layer_actions);
        }

        Ok(result)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.contexts.len() > Self::MAX_CONTEXTS {
            return Err("Input action map exceeds 4096 contexts".into());
        }
        if self.contexts.values().map(|context| context.bindings.len()).sum::<usize>() > Self::MAX_TOTAL_BINDINGS {
            return Err("Input action map exceeds 65,536 total bindings".into());
        }
        for (name, context) in &self.contexts {
            if name != &context.name { return Err("Input context map key does not match its name".into()); }
            context.validate()?;
        }
        if self.enabled.iter().any(|name| !self.contexts.contains_key(name)) {
            return Err("Enabled input context does not exist".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contexts_map_host_neutral_buttons_and_axes_to_custom_actions() {
        let mut gameplay = InputContext::new("gameplay", 10).unwrap();
        gameplay.bind_button("host.jump", "character.jump").unwrap();
        gameplay.bind_axis("host.move_x", "character.move", 1.0, 0.1).unwrap();
        let mut map = InputActionMap::new();
        map.register_context(gameplay).unwrap();
        map.set_enabled("gameplay", true).unwrap();

        let input = InputFrame {
            axes: BTreeMap::from([("host.move_x".into(), 0.6)]),
            buttons_down: vec!["host.jump".into()],
            buttons_pressed: vec!["host.jump".into()],
            ..InputFrame::default()
        };
        let actions = map.evaluate(&input).unwrap();
        assert!(actions.is_down("character.jump"));
        assert!(actions.was_pressed("character.jump"));
        assert!((actions.axis("character.move") - (0.6 - 0.1) / 0.9).abs() < 0.0001);
    }

    #[test]
    fn disabled_contexts_do_not_contribute_actions() {
        let mut context = InputContext::new("menu", 0).unwrap();
        context.bind_button("host.confirm", "ui.confirm").unwrap();
        let mut map = InputActionMap::new();
        map.register_context(context).unwrap();
        let input = InputFrame { buttons_down: vec!["host.confirm".into()], ..InputFrame::default() };
        assert!(!map.evaluate(&input).unwrap().is_down("ui.confirm"));
        map.set_enabled("menu", true).unwrap();
        assert!(map.evaluate(&input).unwrap().is_down("ui.confirm"));
    }

    #[test]
    fn multiple_contexts_combine_button_actions_and_clamp_axis_values() {
        let mut first = InputContext::new("first", 10).unwrap();
        first.bind_button("source-a", "action-a").unwrap();
        first.bind_axis("source-x", "move", 1.0, 0.0).unwrap();
        let mut second = InputContext::new("second", 10).unwrap();
        second.bind_axis("source-x", "move", 1.0, 0.0).unwrap();
        let mut map = InputActionMap::new();
        map.register_context(first).unwrap();
        map.register_context(second).unwrap();
        map.set_enabled("first", true).unwrap();
        map.set_enabled("second", true).unwrap();
        let input = InputFrame {
            axes: BTreeMap::from([("source-x".into(), 0.8)]),
            buttons_down: vec!["source-a".into()],
            ..InputFrame::default()
        };
        let actions = map.evaluate(&input).unwrap();
        assert_eq!(actions.axis("move"), 1.0);
        assert!(actions.is_down("action-a"));
    }

    #[test]
    fn higher_priority_context_overrides_lower_priority_mapping_for_same_action() {
        let mut gameplay = InputContext::new("gameplay", 0).unwrap();
        gameplay.bind_button("host.space", "confirm").unwrap();
        let mut dialog = InputContext::new("dialog", 100).unwrap();
        dialog.bind_button("host.enter", "confirm").unwrap();
        let mut map = InputActionMap::new();
        map.register_context(gameplay).unwrap();
        map.register_context(dialog).unwrap();
        map.set_enabled("gameplay", true).unwrap();
        map.set_enabled("dialog", true).unwrap();

        let input = InputFrame { buttons_down: vec!["host.space".into()], ..InputFrame::default() };
        assert!(!map.evaluate(&input).unwrap().is_down("confirm"));
    }

    #[test]
    fn action_frame_rejects_non_finite_and_out_of_range_axes() {
        let mut actions = ActionFrame::default();
        actions.axes.insert("move".into(), f32::NAN);
        assert!(actions.validate().is_err());
        actions.axes.insert("move".into(), 1.5);
        assert!(actions.validate().is_err());
        actions.axes.insert("move".into(), 1.0);
        assert!(actions.validate().is_ok());
    }

    #[test]
    fn evaluation_rejects_contexts_corrupted_through_mutable_access() {
        let mut context = InputContext::new("gameplay", 0).unwrap();
        context.bind_axis("move", "move", 1.0, 0.1).unwrap();
        let mut map = InputActionMap::new();
        map.register_context(context).unwrap();
        map.set_enabled("gameplay", true).unwrap();
        if let Some(InputBinding::Axis { deadzone, .. }) = map.context_mut("gameplay").unwrap().bindings.first_mut() {
            *deadzone = 1.0;
        }
        assert!(map.evaluate(&InputFrame::default()).is_err());
    }

    #[test]
    fn invalid_bindings_and_unknown_contexts_are_rejected() {
        assert!(InputContext::new("", 0).is_err());
        let mut context = InputContext::new("bad", 0).unwrap();
        assert!(context.bind_axis("x", "move", f32::NAN, 0.0).is_err());
        let mut map = InputActionMap::new();
        assert!(map.set_enabled("missing", true).is_err());
    }
}
