use js_sys::Object;
use wasm_bindgen::prelude::*;
use std::collections::{BTreeMap, HashMap};

use arqon_engine::Value;
use arqon_game::{
    ItemDefinition, ItemId, ItemRegistry,
    camera::Camera2D,
    inventory::{Inventory, INVENTORY_COMPONENT},
    interactions::{Interactable, InteractionRequest, InteractionSystem, INTERACTABLE_COMPONENT},
    runtime::{Entity, EntityId, InputFrame, Transform3D},
    scenes::SceneId,
    input::InputContext,
    snapshot::GameSnapshot,
    render::{Renderable2D, RenderPrimitive2D, RENDERABLE_2D_COMPONENT},
    physics::{Collider, ColliderGeometry, CollisionDetectionSystem, FixedStepPhysicsSystem2D, RIGID_BODY_2D_COMPONENT, COLLIDER_COMPONENT},
    session::GameSession,
};

const GRAPHICS_LIBRARY: &str = include_str!("../../libraries/graphics.arq");
const GAME_LIBRARY: &str = include_str!("../../libraries/game.arq");
const AUDIO_LIBRARY: &str = include_str!("../../libraries/audio.arq");
const LIBRARY_MANIFEST: &str = include_str!("../../libraries/manifest.json");

fn browser_libraries() -> HashMap<String, String> {
    HashMap::from([
        (String::from("graphics"), GRAPHICS_LIBRARY.to_string()),
        (String::from("game"), GAME_LIBRARY.to_string()),
        (String::from("audio"), AUDIO_LIBRARY.to_string()),
    ])
}

struct BrowserGameHost {
    session: GameSession,
    item_registry: ItemRegistry,
}

impl BrowserGameHost {
    fn new() -> Self {
        Self { session: GameSession::new(), item_registry: ItemRegistry::new() }
    }

    fn number(args: &[Value], index: usize) -> Result<f64, String> {
        match args.get(index) {
            Some(Value::Number(value)) | Some(Value::FixedNumber(value, _)) if value.is_finite() =>
                Ok(*value),
            Some(_) => Err(format!("Argument {} must be a finite number", index + 1)),
            None => Err(format!("Missing argument {}", index + 1)),
        }
    }

    fn text(args: &[Value], index: usize) -> Result<String, String> {
        match args.get(index) {
            Some(Value::Text(value)) => Ok(value.clone()),
            Some(_) => Err(format!("Argument {} must be text", index + 1)),
            None => Err(format!("Missing argument {}", index + 1)),
        }
    }

    fn entity_id(args: &[Value], index: usize) -> Result<EntityId, String> {
        let value = Self::number(args, index)?;
        if value < 1.0 || value.fract() != 0.0 || value > 9_007_199_254_740_991.0 {
            return Err("Entity ID must be a positive safe integer".into());
        }
        Ok(EntityId(value as u64))
    }


    fn string_list(value: &Value, label: &str) -> Result<Vec<String>, String> {
        match value {
            Value::List(values) => values.iter().map(|item| match item {
                Value::Text(text) => Ok(text.clone()),
                _ => Err(format!("{label} must contain only text values")),
            }).collect(),
            _ => Err(format!("{label} must be a list")),
        }
    }

    fn input_frame(args: &[Value]) -> Result<InputFrame, String> {
        if args.len() != 5 {
            return Err("game_runtime_step expects delta, down, pressed, released, and axes lists".into());
        }
        let mut axes = BTreeMap::new();
        match &args[4] {
            Value::List(entries) => for entry in entries {
                let pair = match entry {
                    Value::List(pair) if pair.len() == 2 => pair,
                    _ => return Err("Each input axis must be a [name, value] pair".into()),
                };
                let name = match &pair[0] {
                    Value::Text(value) => value.clone(),
                    _ => return Err("Input axis names must be text".into()),
                };
                let number = Self::number(pair, 1)?;
                let value = number as f32;
                if !value.is_finite() { return Err("Input axis values must be finite f32 numbers".into()); }
                if axes.insert(name, value).is_some() { return Err("Input axis names must be unique".into()); }
            },
            _ => return Err("Input axes must be a list of [name, value] pairs".into()),
        }
        let input = InputFrame {
            axes,
            buttons_down: Self::string_list(&args[1], "Down buttons")?,
            buttons_pressed: Self::string_list(&args[2], "Pressed buttons")?,
            buttons_released: Self::string_list(&args[3], "Released buttons")?,
            ..InputFrame::default()
        };
        input.validate()?;
        Ok(input)
    }

    fn to_json(value: &Value) -> Result<serde_json::Value, String> {
        Ok(match value {
            Value::Number(number) | Value::FixedNumber(number, _) if number.is_finite() =>
                serde_json::Number::from_f64(*number).map(serde_json::Value::Number)
                    .ok_or_else(|| "Component numbers must be finite".to_string())?,
            Value::Number(_) | Value::FixedNumber(_, _) =>
                return Err("Component numbers must be finite".into()),
            Value::Text(text) => serde_json::Value::String(text.clone()),
            Value::Bool(value) => serde_json::Value::Bool(*value),
            Value::List(values) => serde_json::Value::Array(
                values.iter().map(Self::to_json).collect::<Result<Vec<_>, _>>()?
            ),
        })
    }

    fn from_json(value: &serde_json::Value) -> Value {
        match value {
            serde_json::Value::Null => Value::Text("null".into()),
            serde_json::Value::Bool(value) => Value::Bool(*value),
            serde_json::Value::Number(value) => Value::Number(value.as_f64().unwrap_or(0.0)),
            serde_json::Value::String(value) => Value::Text(value.clone()),
            serde_json::Value::Array(values) => Value::List(values.iter().map(Self::from_json).collect()),
            serde_json::Value::Object(_) => Value::Text(value.to_string()),
        }
    }

    fn boolean(args: &[Value], index: usize) -> Result<bool, String> {
        match args.get(index) {
            Some(Value::Bool(value)) => Ok(*value),
            Some(_) => Err(format!("Argument {} must be Boolean", index + 1)),
            None => Err(format!("Missing argument {}", index + 1)),
        }
    }

    fn call(&mut self, name: &str, args: Vec<Value>) -> Option<Result<Value, String>> {
        let result = match name {
            "native_game_runtime_scene" => (|| {
                if args.len() != 1 { return Err("game_runtime_scene expects 1 argument".into()); }
                let id = self.session.create_scene(Self::text(&args, 0)?)?;
                Ok(Value::Number(id.0 as f64))
            })(),
            "native_game_runtime_scene_activate" => (|| {
                if args.len() != 1 { return Err("game_runtime_scene_activate expects a scene ID".into()); }
                let id = Self::entity_id(&args, 0)?;
                self.session.scenes.activate(SceneId(id.0))?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_scene_remove" => (|| {
                if args.len() != 1 { return Err("game_runtime_scene_remove expects a scene ID".into()); }
                let id = Self::entity_id(&args, 0)?;
                self.session.scenes.remove_scene(SceneId(id.0))?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_scene_count" => {
                if !args.is_empty() { Err("game_runtime_scene_count expects no arguments".into()) }
                else { Ok(Value::Number(self.session.scenes.len() as f64)) }
            },
            "native_game_runtime_scene_active" => {
                if !args.is_empty() { Err("game_runtime_scene_active expects no arguments".into()) }
                else {
                    Ok(self.session.scenes.active_scene_id()
                        .map(|id| Value::Number(id.0 as f64))
                        .unwrap_or(Value::List(Vec::new())))
                }
            },
            "native_game_runtime_start" => (|| {
                if !args.is_empty() { return Err("game_runtime_start expects no arguments".into()); }
                self.session.start()?;
                Ok(Value::Bool(true))
            })(),
            "native_game_physics_enable" => (|| {
                if args.len() != 2 { return Err("game_physics_enable expects gravity X and Y".into()); }
                let gravity = [Self::number(&args, 0)?, Self::number(&args, 1)?];
                self.session.register_system(FixedStepPhysicsSystem2D::new(gravity)?)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_collision_enable" => (|| {
                if !args.is_empty() { return Err("game_collision_enable expects no arguments".into()); }
                self.session.register_system(CollisionDetectionSystem::default())?;
                Ok(Value::Bool(true))
            })(),
            "native_game_interactions_enable" => (|| {
                if !args.is_empty() { return Err("game_interactions_enable expects no arguments".into()); }
                self.session.register_system(InteractionSystem)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_item_register" => (|| {
                if args.len() != 4 { return Err("game_item_register expects ID, name, stackable, and max stack".into()); }
                let id = ItemId(Self::entity_id(&args, 0)?.0);
                let name = Self::text(&args, 1)?;
                let stackable = Self::boolean(&args, 2)?;
                let max_stack_value = Self::number(&args, 3)?;
                if max_stack_value < 1.0 || max_stack_value.fract() != 0.0 || max_stack_value > u32::MAX as f64 {
                    return Err("Item max stack must be a positive 32-bit integer".into());
                }
                let mut definition = ItemDefinition::new(id, name);
                definition.stackable = stackable;
                definition.max_stack = max_stack_value as u32;
                self.item_registry.register(definition)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_interact" => (|| {
                if args.len() != 5 { return Err("game_runtime_interact expects request ID, source ID, target ID, action, and JSON payload".into()); }
                let request_id = Self::text(&args, 0)?;
                let source = Self::entity_id(&args, 1)?;
                let target = Self::entity_id(&args, 2)?;
                let action = Self::text(&args, 3)?;
                let payload_text = Self::text(&args, 4)?;
                if payload_text.len() > 65_536 { return Err("Interaction payload exceeds 64 KiB".into()); }
                let data = serde_json::from_str(&payload_text)
                    .map_err(|error| format!("Interaction payload must be valid JSON: {error}"))?;
                let request = InteractionRequest { request_id, source, target, action, data };
                let frame = self.session.frame();
                let event = request.into_event(frame)?;
                self.session.publish_event(event)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_events" => {
                if !args.is_empty() { Err("game_runtime_events expects no arguments".into()) }
                else {
                    let events = self.session.events.drain_all().into_iter().map(|event| {
                        Value::List(vec![
                            Value::Text(event.kind),
                            Value::Text(event.payload.to_string()),
                            Value::Number(event.frame as f64),
                        ])
                    }).collect();
                    Ok(Value::List(events))
                }
            },
            "native_game_runtime_pause" => {
                if !args.is_empty() { Err("game_runtime_pause expects no arguments".into()) }
                else { self.session.pause(); Ok(Value::Bool(true)) }
            },
            "native_game_runtime_resume" => {
                if !args.is_empty() { Err("game_runtime_resume expects no arguments".into()) }
                else { self.session.resume(); Ok(Value::Bool(true)) }
            },
            "native_game_runtime_stop" => {
                if !args.is_empty() { Err("game_runtime_stop expects no arguments".into()) }
                else { self.session.stop(); Ok(Value::Bool(true)) }
            },
            "native_game_runtime_step" => (|| {
                let delta = Self::number(&args, 0)?;
                let input = Self::input_frame(&args)?;
                self.session.advance(delta, &input).map(Value::Bool)
            })(),
            "native_game_runtime_frame" => {
                if !args.is_empty() { Err("game_runtime_frame expects no arguments".into()) }
                else { Ok(Value::Number(self.session.frame() as f64)) }
            },
            "native_game_runtime_time" => {
                if !args.is_empty() { Err("game_runtime_time expects no arguments".into()) }
                else { Ok(Value::Number(self.session.elapsed_seconds())) }
            },
            "native_game_runtime_entity" => (|| {
                if args.len() != 1 { return Err("game_runtime_entity expects 1 argument".into()); }
                let name = Self::text(&args, 0)?;
                let world = self.session.scenes.active_world_mut()
                    .ok_or_else(|| "Create a game scene before creating entities".to_string())?;
                let id = world.spawn(Entity::new(EntityId(0), name))?;
                Ok(Value::Number(id.0 as f64))
            })(),
            "native_game_runtime_entity_remove" => (|| {
                if args.len() != 1 { return Err("game_runtime_entity_remove expects 1 argument".into()); }
                let id = Self::entity_id(&args, 0)?;
                let world = self.session.scenes.active_world_mut()
                    .ok_or_else(|| "Game session has no active scene".to_string())?;
                world.despawn(id)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_inventory_create" => (|| {
                if args.len() != 2 { return Err("entity_inventory_create expects entity ID and capacity".into()); }
                let id = Self::entity_id(&args, 0)?;
                let capacity_value = Self::number(&args, 1)?;
                if capacity_value < 1.0 || capacity_value.fract() != 0.0 || capacity_value > Inventory::MAX_SLOTS as f64 {
                    return Err("Inventory capacity must be an integer between 1 and 256".into());
                }
                let inventory = Inventory::new(capacity_value as usize)?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let mut entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?.clone();
                entity.set_component(INVENTORY_COMPONENT, &inventory)?;
                *world.entity_mut(id).ok_or_else(|| "Entity disappeared during inventory commit".to_string())? = entity;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_inventory_insert" => (|| {
                if args.len() != 3 { return Err("entity_inventory_insert expects entity ID, item ID, and amount".into()); }
                let id = Self::entity_id(&args, 0)?;
                let item = ItemId(Self::entity_id(&args, 1)?.0);
                let amount_value = Self::number(&args, 2)?;
                if amount_value < 1.0 || amount_value.fract() != 0.0 || amount_value > u32::MAX as f64 {
                    return Err("Inventory amount must be a positive 32-bit integer".into());
                }
                let registry = self.item_registry.clone();
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let mut entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?.clone();
                let mut inventory: Inventory = entity.component(INVENTORY_COMPONENT)?
                    .ok_or_else(|| "Entity has no inventory component".to_string())?;
                inventory.insert(item, amount_value as u32, &registry)?;
                entity.set_component(INVENTORY_COMPONENT, &inventory)?;
                *world.entity_mut(id).ok_or_else(|| "Entity disappeared during inventory commit".to_string())? = entity;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_inventory_remove" => (|| {
                if args.len() != 3 { return Err("entity_inventory_remove expects entity ID, item ID, and amount".into()); }
                let id = Self::entity_id(&args, 0)?;
                let item = ItemId(Self::entity_id(&args, 1)?.0);
                let amount_value = Self::number(&args, 2)?;
                if amount_value < 1.0 || amount_value.fract() != 0.0 || amount_value > u32::MAX as f64 {
                    return Err("Inventory amount must be a positive 32-bit integer".into());
                }
                let registry = self.item_registry.clone();
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let mut entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?.clone();
                let mut inventory: Inventory = entity.component(INVENTORY_COMPONENT)?
                    .ok_or_else(|| "Entity has no inventory component".to_string())?;
                inventory.remove(item, amount_value as u32, &registry)?;
                entity.set_component(INVENTORY_COMPONENT, &inventory)?;
                *world.entity_mut(id).ok_or_else(|| "Entity disappeared during inventory commit".to_string())? = entity;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_inventory_count" => (|| {
                if args.len() != 2 { return Err("entity_inventory_count expects entity ID and item ID".into()); }
                let id = Self::entity_id(&args, 0)?;
                let item = ItemId(Self::entity_id(&args, 1)?.0);
                let world = self.session.scenes.active_world().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                let inventory: Inventory = entity.component(INVENTORY_COMPONENT)?
                    .ok_or_else(|| "Entity has no inventory component".to_string())?;
                inventory.validate(&self.item_registry)?;
                Ok(Value::Number(inventory.count(item) as f64))
            })(),
            "native_game_runtime_entity_inventory_slots" => (|| {
                if args.len() != 1 { return Err("entity_inventory_slots expects entity ID".into()); }
                let id = Self::entity_id(&args, 0)?;
                let world = self.session.scenes.active_world().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                let inventory: Inventory = entity.component(INVENTORY_COMPONENT)?
                    .ok_or_else(|| "Entity has no inventory component".to_string())?;
                inventory.validate(&self.item_registry)?;
                let slots = inventory.slots.iter().map(|slot| match slot {
                    Some(stack) => Value::List(vec![
                        Value::Number(stack.item.0 as f64),
                        Value::Number(stack.count as f64),
                    ]),
                    None => Value::List(Vec::new()),
                }).collect();
                Ok(Value::List(slots))
            })(),
            "native_game_runtime_entity_interactable" => (|| {
                if args.len() != 2 { return Err("entity_interactable expects entity ID and action list".into()); }
                let id = Self::entity_id(&args, 0)?;
                let actions = Self::string_list(&args[1], "Interaction actions")?;
                let interactable = Interactable::new(actions)?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let mut entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?.clone();
                entity.set_component(INTERACTABLE_COMPONENT, &interactable)?;
                *world.entity_mut(id).ok_or_else(|| "Entity disappeared during interaction commit".to_string())? = entity;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_collider_aabb" => (|| {
                if args.len() != 4 { return Err("entity_collider_aabb expects ID, half-width, half-height, and sensor".into()); }
                let id = Self::entity_id(&args, 0)?;
                let collider = Collider {
                    geometry: ColliderGeometry::Aabb2 {
                        half_extents: [Self::number(&args, 1)?, Self::number(&args, 2)?],
                    },
                    offset: [0.0; 3],
                    sensor: Self::boolean(&args, 3)?,
                };
                collider.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(COLLIDER_COMPONENT, &collider)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_collider_circle" => (|| {
                if args.len() != 3 { return Err("entity_collider_circle expects ID, radius, and sensor".into()); }
                let id = Self::entity_id(&args, 0)?;
                let collider = Collider {
                    geometry: ColliderGeometry::Circle2 { radius: Self::number(&args, 1)? },
                    offset: [0.0; 3],
                    sensor: Self::boolean(&args, 2)?,
                };
                collider.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(COLLIDER_COMPONENT, &collider)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_rigidbody2d" => (|| {
                if args.len() != 8 { return Err("entity_rigidbody2d expects ID, mass, velocity X/Y, restitution, friction, gravity scale, and static flag".into()); }
                let id = Self::entity_id(&args, 0)?;
                let mut body = arqon_game::physics::RigidBody2D::new(Self::number(&args, 1)?)?;
                body.velocity = [Self::number(&args, 2)?, Self::number(&args, 3)?];
                body.restitution = Self::number(&args, 4)?;
                body.friction = Self::number(&args, 5)?;
                body.gravity_scale = Self::number(&args, 6)?;
                body.is_static = Self::boolean(&args, 7)?;
                body.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RIGID_BODY_2D_COMPONENT, &body)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_body_acceleration" => (|| {
                if args.len() != 3 { return Err("entity_body_acceleration expects ID and acceleration X/Y".into()); }
                let id = Self::entity_id(&args, 0)?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                let mut body: arqon_game::physics::RigidBody2D = entity.component(RIGID_BODY_2D_COMPONENT)?
                    .ok_or_else(|| "Entity has no 2D rigid body".to_string())?;
                body.acceleration = [Self::number(&args, 1)?, Self::number(&args, 2)?];
                body.validate()?;
                entity.set_component(RIGID_BODY_2D_COMPONENT, &body)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_set_position" => (|| {
                if args.len() != 4 { return Err("game_runtime_entity_set_position expects 4 arguments".into()); }
                let id = Self::entity_id(&args, 0)?;
                let position = [Self::number(&args, 1)?, Self::number(&args, 2)?, Self::number(&args, 3)?];
                let world = self.session.scenes.active_world_mut()
                    .ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.transform.position = position;
                entity.transform.validate()?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_set_transform" => (|| {
                if args.len() != 11 { return Err("entity_set_transform expects ID, position XYZ, rotation XYZW, and scale XYZ".into()); }
                let id = Self::entity_id(&args, 0)?;
                let transform = Transform3D {
                    position: [Self::number(&args, 1)?, Self::number(&args, 2)?, Self::number(&args, 3)?],
                    rotation: [Self::number(&args, 4)?, Self::number(&args, 5)?, Self::number(&args, 6)?, Self::number(&args, 7)?],
                    scale: [Self::number(&args, 8)?, Self::number(&args, 9)?, Self::number(&args, 10)?],
                };
                transform.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.transform = transform;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_transform" => (|| {
                if args.len() != 1 { return Err("entity_transform expects an entity ID".into()); }
                let id = Self::entity_id(&args, 0)?;
                let world = self.session.scenes.active_world().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                let t = entity.transform;
                Ok(Value::List(vec![
                    Value::Number(t.position[0]), Value::Number(t.position[1]), Value::Number(t.position[2]),
                    Value::Number(t.rotation[0]), Value::Number(t.rotation[1]), Value::Number(t.rotation[2]), Value::Number(t.rotation[3]),
                    Value::Number(t.scale[0]), Value::Number(t.scale[1]), Value::Number(t.scale[2]),
                ]))
            })(),
            "native_game_runtime_entity_position" => (|| {
                if args.len() != 1 { return Err("game_runtime_entity_position expects 1 argument".into()); }
                let id = Self::entity_id(&args, 0)?;
                let world = self.session.scenes.active_world()
                    .ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                Ok(Value::List(entity.transform.position.into_iter().map(Value::Number).collect()))
            })(),

            "native_game_runtime_entity_set_active" => (|| {
                if args.len() != 2 { return Err("game_runtime_entity_set_active expects entity ID and Boolean".into()); }
                let id = Self::entity_id(&args, 0)?;
                let active = match args[1] { Value::Bool(value) => value, _ => return Err("Entity active state must be Boolean".into()) };
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.active = active;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_tag_add" => (|| {
                if args.len() != 2 { return Err("game_runtime_entity_tag_add expects entity ID and tag".into()); }
                let id = Self::entity_id(&args, 0)?;
                let tag = Self::text(&args, 1)?;
                if tag.trim().is_empty() || tag.len() > 1024 { return Err("Entity tag must contain 1 to 1024 bytes".into()); }
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.validate()?;
                if !entity.tags.iter().any(|value| value == &tag) {
                    if entity.tags.len() >= 4096 || entity.tags.iter().map(String::len).sum::<usize>().saturating_add(tag.len()) > Entity::MAX_TAG_BYTES {
                        return Err("Entity tag storage limit reached".into());
                    }
                    entity.tags.push(tag);
                }
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_has_tag" => (|| {
                if args.len() != 2 { return Err("game_runtime_entity_has_tag expects entity ID and tag".into()); }
                let id = Self::entity_id(&args, 0)?;
                let tag = Self::text(&args, 1)?;
                let world = self.session.scenes.active_world().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                Ok(Value::Bool(entity.has_tag(&tag)))
            })(),
            "native_game_runtime_entity_draw_rect" => (|| {
                if args.len() != 5 { return Err("game_runtime_entity_draw_rect expects ID, width, height, color, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let width = Self::number(&args, 1)?;
                let height = Self::number(&args, 2)?;
                let color = Self::text(&args, 3)?;
                let layer = Self::number(&args, 4)?;
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 { return Err("Render layer must be a 32-bit integer".into()); }
                let renderable = Renderable2D { visible: true, layer: layer as i32, primitive: RenderPrimitive2D::Rect { width, height, color } };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_circle" => (|| {
                if args.len() != 4 { return Err("game_runtime_entity_draw_circle expects ID, radius, color, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let radius = Self::number(&args, 1)?;
                let color = Self::text(&args, 2)?;
                let layer = Self::number(&args, 3)?;
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 { return Err("Render layer must be a 32-bit integer".into()); }
                let renderable = Renderable2D { visible: true, layer: layer as i32, primitive: RenderPrimitive2D::Circle { radius, color } };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_input_context" => (|| {
                if args.len() != 2 { return Err("game_input_context expects name and priority".into()); }
                let name = Self::text(&args, 0)?;
                let priority = Self::number(&args, 1)?;
                if priority.fract() != 0.0 || priority < i32::MIN as f64 || priority > i32::MAX as f64 {
                    return Err("Input context priority must be a 32-bit integer".into());
                }
                self.session.input_map.register_context(InputContext::new(name, priority as i32)?)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_input_bind_button" => (|| {
                if args.len() != 3 { return Err("game_input_bind_button expects context, source, and action".into()); }
                let context = Self::text(&args, 0)?;
                let source = Self::text(&args, 1)?;
                let action = Self::text(&args, 2)?;
                self.session.input_map.context_mut(&context)
                    .ok_or_else(|| format!("Input context '{}' does not exist", context))?
                    .bind_button(source, action)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_input_bind_axis" => (|| {
                if args.len() != 5 { return Err("game_input_bind_axis expects context, source, action, scale, and deadzone".into()); }
                let context = Self::text(&args, 0)?;
                let source = Self::text(&args, 1)?;
                let action = Self::text(&args, 2)?;
                let scale = Self::number(&args, 3)? as f32;
                let deadzone = Self::number(&args, 4)? as f32;
                if !scale.is_finite() || !deadzone.is_finite() { return Err("Input mapping values must fit finite f32 numbers".into()); }
                self.session.input_map.context_mut(&context)
                    .ok_or_else(|| format!("Input context '{}' does not exist", context))?
                    .bind_axis(source, action, scale, deadzone)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_input_context_enable" => (|| {
                if args.len() != 2 { return Err("game_input_context_enable expects context and Boolean".into()); }
                let context = Self::text(&args, 0)?;
                let enabled = Self::boolean(&args, 1)?;
                self.session.input_map.set_enabled(&context, enabled)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_input_down" | "native_game_input_pressed" | "native_game_input_released" => (|| {
                if args.len() != 1 { return Err("Input action query expects one action name".into()); }
                let action = Self::text(&args, 0)?;
                let actions = self.session.actions();
                let active = match name {
                    "native_game_input_down" => actions.is_down(&action),
                    "native_game_input_pressed" => actions.was_pressed(&action),
                    _ => actions.was_released(&action),
                };
                Ok(Value::Bool(active))
            })(),
            "native_game_input_axis" => (|| {
                if args.len() != 1 { return Err("game_input_axis expects one action name".into()); }
                let action = Self::text(&args, 0)?;
                Ok(Value::Number(self.session.actions().axis(&action) as f64))
            })(),
            "native_game_runtime_entity_component_set" => (|| {
                if args.len() != 3 { return Err("entity_component_set expects entity ID, key, and value".into()); }
                let id = Self::entity_id(&args, 0)?;
                let key = Self::text(&args, 1)?;
                let value = Self::to_json(&args[2])?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(key, &value)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_component_get" => (|| {
                if args.len() != 2 { return Err("entity_component_get expects entity ID and key".into()); }
                let id = Self::entity_id(&args, 0)?;
                let key = Self::text(&args, 1)?;
                let world = self.session.scenes.active_world().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                Ok(entity.components.get(&key).map(Self::from_json).unwrap_or(Value::List(Vec::new())))
            })(),
            "native_game_runtime_entity_component_remove" => (|| {
                if args.len() != 2 { return Err("entity_component_remove expects entity ID and key".into()); }
                let id = Self::entity_id(&args, 0)?;
                let key = Self::text(&args, 1)?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                Ok(Value::Bool(entity.remove_component(&key).is_some()))
            })(),
            "native_game_runtime_snapshot" => (|| {
                if !args.is_empty() { return Err("game_runtime_snapshot expects no arguments".into()); }
                self.session.snapshot()?.encode().map(Value::Text)
            })(),
            "native_game_runtime_restore" => (|| {
                if args.len() != 1 { return Err("game_runtime_restore expects encoded snapshot text".into()); }
                let encoded = Self::text(&args, 0)?;
                self.session.restore_snapshot(GameSnapshot::decode(&encoded)?)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_line" => (|| {
                if args.len() != 6 { return Err("entity_draw_line expects ID, endpoint X/Y, width, color, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let to = [Self::number(&args, 1)?, Self::number(&args, 2)?];
                let width = Self::number(&args, 3)?;
                let color = Self::text(&args, 4)?;
                let layer = Self::number(&args, 5)?;
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 { return Err("Render layer must be a 32-bit integer".into()); }
                let renderable = Renderable2D { visible: true, layer: layer as i32, primitive: RenderPrimitive2D::Line { to, width, color } };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_text" => (|| {
                if args.len() != 5 { return Err("entity_draw_text expects ID, text, size, color, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let value = Self::text(&args, 1)?;
                let size = Self::number(&args, 2)?;
                let color = Self::text(&args, 3)?;
                let layer = Self::number(&args, 4)?;
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 { return Err("Render layer must be a 32-bit integer".into()); }
                let renderable = Renderable2D { visible: true, layer: layer as i32, primitive: RenderPrimitive2D::Text { value, size, color } };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_image" => (|| {
                if args.len() != 5 { return Err("entity_draw_image expects ID, width, height, URL, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let width = Self::number(&args, 1)?;
                let height = Self::number(&args, 2)?;
                let url = Self::text(&args, 3)?;
                let layer = Self::number(&args, 4)?;
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 { return Err("Render layer must be a 32-bit integer".into()); }
                let renderable = Renderable2D::new(RenderPrimitive2D::Image { url, width, height });
                let renderable = Renderable2D { layer: layer as i32, ..renderable };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_sprite" => (|| {
                if args.len() != 9 { return Err("entity_draw_sprite expects ID, source rectangle, destination size, URL, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let source_x = Self::number(&args, 1)?;
                let source_y = Self::number(&args, 2)?;
                let source_width = Self::number(&args, 3)?;
                let source_height = Self::number(&args, 4)?;
                let width = Self::number(&args, 5)?;
                let height = Self::number(&args, 6)?;
                let url = Self::text(&args, 7)?;
                let layer = Self::number(&args, 8)?;
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 { return Err("Render layer must be a 32-bit integer".into()); }
                let renderable = Renderable2D::new(RenderPrimitive2D::Sprite {
                    url, source_x, source_y, source_width, source_height, width, height,
                });
                let renderable = Renderable2D { layer: layer as i32, ..renderable };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_animated_sprite" => (|| {
                if args.len() != 9 { return Err("entity_draw_animated_sprite expects ID, frame size, frame count, FPS, destination size, URL, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let frame_width = Self::number(&args, 1)?;
                let frame_height = Self::number(&args, 2)?;
                let frame_count = Self::number(&args, 3)?;
                let fps = Self::number(&args, 4)?;
                let width = Self::number(&args, 5)?;
                let height = Self::number(&args, 6)?;
                let url = Self::text(&args, 7)?;
                let layer = Self::number(&args, 8)?;
                if frame_count.fract() != 0.0 || frame_count < 1.0 || frame_count > 65_536.0 {
                    return Err("Animation frame count must be an integer between 1 and 65,536".into());
                }
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 {
                    return Err("Render layer must be a 32-bit integer".into());
                }
                let renderable = Renderable2D::new(RenderPrimitive2D::AnimatedSprite {
                    url, frame_width, frame_height, frame_count: frame_count as u32, fps, width, height,
                });
                let renderable = Renderable2D { layer: layer as i32, ..renderable };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_entity_draw_tilemap" => (|| {
                if args.len() != 9 { return Err("entity_draw_tilemap expects ID, grid size, tile size, atlas tile size/columns, tile data, URL, and layer".into()); }
                let id = Self::entity_id(&args, 0)?;
                let columns = Self::number(&args, 1)?;
                let rows = Self::number(&args, 2)?;
                let tile_size = Self::number(&args, 3)?;
                let atlas_tile_size = Self::number(&args, 4)?;
                let atlas_columns = Self::number(&args, 5)?;
                let tiles = match &args[6] {
                    Value::List(values) => values.iter().map(|value| match value {
                        Value::Number(number) | Value::FixedNumber(number, _)
                            if number.is_finite() && *number >= 0.0 && number.fract() == 0.0 && *number <= u32::MAX as f64 =>
                                Ok(*number as u32),
                        _ => Err("Tilemap data must contain only non-negative 32-bit integer tile IDs".to_string()),
                    }).collect::<Result<Vec<_>, _>>()?,
                    _ => return Err("Tilemap data must be a flat list of tile IDs".into()),
                };
                let url = Self::text(&args, 7)?;
                let layer = Self::number(&args, 8)?;
                for (value, label, maximum) in [
                    (columns, "Tilemap columns", 256.0),
                    (rows, "Tilemap rows", 256.0),
                    (atlas_tile_size, "Atlas tile size", 65_536.0),
                    (atlas_columns, "Atlas columns", 4096.0),
                ] {
                    if value.fract() != 0.0 || value < 1.0 || value > maximum {
                        return Err(format!("{label} must be a supported positive integer"));
                    }
                }
                if columns * rows > 10_000.0 {
                    return Err("Tilemap cannot exceed 10,000 cells".into());
                }
                if layer.fract() != 0.0 || layer < i32::MIN as f64 || layer > i32::MAX as f64 {
                    return Err("Render layer must be a 32-bit integer".into());
                }
                let renderable = Renderable2D::new(RenderPrimitive2D::Tilemap {
                    url, columns: columns as u32, rows: rows as u32, tile_size,
                    atlas_tile_size: atlas_tile_size as u32, atlas_columns: atlas_columns as u32, tiles,
                });
                let renderable = Renderable2D { layer: layer as i32, ..renderable };
                renderable.validate()?;
                let world = self.session.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity_mut(id).ok_or_else(|| "Entity does not exist".to_string())?;
                entity.set_component(RENDERABLE_2D_COMPONENT, &renderable)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_render_frame" => (|| {
                if !args.is_empty() { return Err("game_runtime_render_frame expects no arguments".into()); }
                let frame = self.session.render_frame_2d()?;
                serde_json::to_string(&frame).map(Value::Text).map_err(|error| format!("Could not encode render frame: {error}"))
            })(),
            "native_game_runtime_render_commands" => (|| {
                if !args.is_empty() { return Err("game_runtime_render_commands expects no arguments".into()); }
                let frame = self.session.render_frame_2d()?;
                Self::render_commands(&frame, None).map(Value::Text)
            })(),
            "native_game_runtime_render_commands_camera" => (|| {
                if args.len() != 5 {
                    return Err("game_runtime_render_commands_camera expects camera x, y, viewport width, viewport height, and smoothing".into());
                }
                let camera = Camera2D {
                    x: Self::number(&args, 0)? as f32,
                    y: Self::number(&args, 1)? as f32,
                    viewport_width: Self::number(&args, 2)? as f32,
                    viewport_height: Self::number(&args, 3)? as f32,
                    smoothing: Self::number(&args, 4)? as f32,
                };
                let frame = self.session.render_frame_2d_with_camera(camera)?;
                Self::render_commands(&frame, Some(camera)).map(Value::Text)
            })(),
            "native_game_runtime_entity_count" => {
                if !args.is_empty() { Err("game_runtime_entity_count expects no arguments".into()) }
                else {
                    let count = self.session.scenes.active_world().map(|world| world.len()).unwrap_or(0);
                    Ok(Value::Number(count as f64))
                }
            },
            _ => return None,
        };
        Some(result)
    }

    const MAX_RENDER_COMMAND_BYTES: usize = 16 * 1024 * 1024;

    fn render_commands(
        frame: &arqon_game::render::RenderFrame2D,
        camera: Option<Camera2D>,
    ) -> Result<String, String> {
        use arqon_game::render::RenderPrimitive2D;

        let mut commands = String::new();
        for item in &frame.items {
            let transform = &item.transform;
            let rotation_degrees = transform.rotation_radians.to_degrees();
            let [sx, sy] = transform.scale;
            let [x, y] = transform.position;
            if !rotation_degrees.is_finite() {
                return Err("Rendered rotation is not finite".into());
            }

            commands.push_str(&format!("@ARQON_GFX|push_state\n"));
            commands.push_str(&format!("@ARQON_GFX|translate|{x}|{y}\n"));
            commands.push_str(&format!("@ARQON_GFX|rotate|{rotation_degrees}\n"));
            commands.push_str(&format!("@ARQON_GFX|scale|{sx}|{sy}\n"));

            match &item.primitive {
                RenderPrimitive2D::Rect { width, height, color } => {
                    commands.push_str(&format!("@ARQON_GFX|rect|0|0|{width}|{height}|{color}\n"));
                }
                RenderPrimitive2D::Circle { radius, color } => {
                    commands.push_str(&format!("@ARQON_GFX|circle|0|0|{radius}|{color}\n"));
                }
                RenderPrimitive2D::Line { to, width, color } => {
                    commands.push_str(&format!("@ARQON_GFX|line|0|0|{}|{}|{width}|{color}\n", to[0], to[1]));
                }
                RenderPrimitive2D::Text { value, size, color } => {
                    let safe_text = value.replace('\n', " ").replace('\r', " ");
                    commands.push_str(&format!("@ARQON_GFX|text|0|0|{size}|{color}|{safe_text}\n"));
                }
                RenderPrimitive2D::Image { url, width, height } => {
                    commands.push_str(&format!("@ARQON_GFX|image|0|0|{width}|{height}|{url}\n"));
                }
                RenderPrimitive2D::Sprite {
                    url, source_x, source_y, source_width, source_height, width, height,
                } => {
                    commands.push_str(&format!("@ARQON_GFX|sprite|{source_x}|{source_y}|{source_width}|{source_height}|0|0|{width}|{height}|{url}\n"));
                }
                RenderPrimitive2D::AnimatedSprite {
                    url, frame_width, frame_height, frame_count, fps, width, height,
                } => {
                    commands.push_str(&format!("@ARQON_GFX|animated_sprite|{frame_width}|{frame_height}|{frame_count}|{fps}|0|0|{width}|{height}|{url}\n"));
                }
                RenderPrimitive2D::Tilemap {
                    url, columns, rows: _, tile_size, atlas_tile_size, atlas_columns, tiles,
                } => {
                    let (sin, cos) = transform.rotation_radians.sin_cos();
                    for (index, tile) in tiles.iter().copied().enumerate() {
                        if tile == 0 { continue; }
                        let column = index as u64 % *columns as u64;
                        let row = index as u64 / *columns as u64;
                        let tile_x = column as f64 * *tile_size;
                        let tile_y = row as f64 * *tile_size;

                        if let Some(camera) = camera {
                            let camera_x = camera.x as f64;
                            let camera_y = camera.y as f64;
                            let center_local_x = (column as f64 + 0.5) * *tile_size * sx;
                            let center_local_y = (row as f64 + 0.5) * *tile_size * sy;
                            let center_world_x = x + camera_x + center_local_x * cos - center_local_y * sin;
                            let center_world_y = y + camera_y + center_local_x * sin + center_local_y * cos;
                            let half_width = (*tile_size * sx.abs()) * 0.5;
                            let half_height = (*tile_size * sy.abs()) * 0.5;
                            let extent_x = cos.abs() * half_width + sin.abs() * half_height;
                            let extent_y = sin.abs() * half_width + cos.abs() * half_height;
                            let camera_right = camera_x + camera.viewport_width as f64;
                            let camera_bottom = camera_y + camera.viewport_height as f64;
                            let visible = center_world_x + extent_x >= camera_x
                                && center_world_x - extent_x <= camera_right
                                && center_world_y + extent_y >= camera_y
                                && center_world_y - extent_y <= camera_bottom;
                            if !visible { continue; }
                        }

                        let atlas_index = (tile - 1) as u64;
                        let source_x = (atlas_index % *atlas_columns as u64) * *atlas_tile_size as u64;
                        let source_y = (atlas_index / *atlas_columns as u64) * *atlas_tile_size as u64;
                        commands.push_str(&format!(
                            "@ARQON_GFX|sprite|{source_x}|{source_y}|{atlas_tile_size}|{atlas_tile_size}|{tile_x}|{tile_y}|{tile_size}|{tile_size}|{url}\n"
                        ));
                        if commands.len() > Self::MAX_RENDER_COMMAND_BYTES {
                            return Err("Rendered command stream exceeds the 16 MiB safety limit".into());
                        }
                    }
                }
            }
            commands.push_str("@ARQON_GFX|pop_state\n");
            if commands.len() > Self::MAX_RENDER_COMMAND_BYTES {
                return Err("Rendered command stream exceeds the 16 MiB safety limit".into());
            }
        }
        commands.push_str("@ARQON_GFX|present\n");
        if commands.len() > Self::MAX_RENDER_COMMAND_BYTES {
            return Err("Rendered command stream exceeds the 16 MiB safety limit".into());
        }
        Ok(commands)
    }
}

#[wasm_bindgen]
pub fn run_arqon(source: &str) -> Result<String, JsValue> {
    let mut game_host = BrowserGameHost::new();
    let result = arqon_engine::run_with_libraries_and_native_functions(
        source,
        &browser_libraries(),
        |message| {
            let window = web_sys::window()
                .ok_or_else(|| "Browser window is unavailable".to_string())?;
            let entered = window
                .prompt_with_message(message)
                .map_err(|_| "Could not open the input dialog".to_string())?;
            Ok(entered.unwrap_or_default())
        },
        |_| {},
        |name, args| game_host.call(name, args),
    );

    result.map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Executes until the next inp() call or program completion.
/// Native Game state is replayed from the beginning when the browser resumes.
#[wasm_bindgen]
pub fn run_arqon_step(
    source: &str,
    inputs: Vec<String>,
    seed: u32,
) -> Result<JsValue, JsValue> {
    let mut game_host = BrowserGameHost::new();
    let outcome = arqon_engine::run_with_replay_and_libraries_and_native_functions(
        source,
        &browser_libraries(),
        &inputs,
        seed as u64,
        |name, args| game_host.call(name, args),
    ).map_err(|error| JsValue::from_str(&error.to_string()))?;

    let done = outcome.prompt.is_none();
    let prompt = outcome.prompt
        .map(|value| JsValue::from_str(&value))
        .unwrap_or(JsValue::NULL);

    let result = Object::new();
    js_sys::Reflect::set(&result, &JsValue::from_str("output"), &JsValue::from_str(&outcome.output))?;
    js_sys::Reflect::set(&result, &JsValue::from_str("prompt"), &prompt)?;
    js_sys::Reflect::set(&result, &JsValue::from_str("done"), &JsValue::from_bool(done))?;

    Ok(result.into())
}

/// Returns the metadata catalogue embedded into this browser build.
#[wasm_bindgen]
pub fn list_arqon_libraries() -> Result<String, JsValue> {
    let manifest: serde_json::Value = serde_json::from_str(LIBRARY_MANIFEST)
        .map_err(|error| JsValue::from_str(&format!("Invalid embedded library manifest: {error}")))?;
    let registry = browser_libraries();
    let entries = manifest.get("libraries").and_then(serde_json::Value::as_array)
        .ok_or_else(|| JsValue::from_str("Embedded library manifest has no libraries array"))?;
    for entry in entries {
        let name = entry.get("name").and_then(serde_json::Value::as_str)
            .ok_or_else(|| JsValue::from_str("Embedded library entry has no name"))?;
        if !registry.contains_key(name) {
            return Err(JsValue::from_str(&format!("Library '{name}' is listed but not registered in the browser host")));
        }
    }
    Ok(LIBRARY_MANIFEST.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arqon_game_library_controls_the_generic_runtime() {
        let source = r#"
lib game
call game_runtime_scene("main")
call game_runtime_start()
let player = call game_runtime_entity("player")
call game_runtime_entity_set_position(player, 10, 20, 0)
let position = call game_runtime_entity_position(player)
say(position)
call game_runtime_step(0.016, [], [], [], [])
let frame = call game_runtime_frame()
say(frame)
"#;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source,
            &browser_libraries(),
            |_| Err("Unexpected input request".into()),
            |_| {},
            |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output, "10, 20, 0\n1\n");
    }


    #[test]
    fn arqon_game_input_reaches_the_runtime_and_render_frame() {
        let source = r##"
lib game
call game_runtime_scene("main")
call game_runtime_start()
let player = call game_runtime_entity("player")
call game_runtime_entity_tag_add(player, "player")
call game_runtime_entity_set_active(player, True)
call game_runtime_entity_draw_rect(player, 32, 48, "#ffffff", 2)
call game_runtime_step(0.016, ["right"], ["right"], [], [["horizontal", 1]])
let has_tag = call game_runtime_entity_has_tag(player, "player")
say(has_tag)
let frame_number = call game_runtime_frame()
say(frame_number)
"##;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source,
            &browser_libraries(),
            |_| Err("Unexpected input request".into()),
            |_| {},
            |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output, "True\n1\n");
        let frame = host.call("native_game_runtime_render_frame", vec![]).unwrap().unwrap();
        match frame {
            Value::Text(json) => {
                assert!(json.contains("player"));
                assert!(json.contains("rect"));
            }
            _ => panic!("Render frame must be returned as JSON text"),
        }
    }

    #[test]
    fn game_host_manages_scene_entities_and_session_clock() {
        let mut host = BrowserGameHost::new();
        assert_eq!(host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap(), Value::Number(1.0));
        assert_eq!(host.call("native_game_runtime_start", vec![]).unwrap().unwrap(), Value::Bool(true));
        let id = host.call("native_game_runtime_entity", vec![Value::Text("player".into())]).unwrap().unwrap();
        assert_eq!(id, Value::Number(1.0));
        host.call("native_game_runtime_entity_set_position", vec![
            id.clone(), Value::Number(12.0), Value::Number(24.0), Value::Number(0.0),
        ]).unwrap().unwrap();
        assert_eq!(
            host.call("native_game_runtime_entity_position", vec![id]).unwrap().unwrap(),
            Value::List(vec![Value::Number(12.0), Value::Number(24.0), Value::Number(0.0)])
        );
        host.call("native_game_runtime_step", vec![Value::Number(0.016), Value::List(vec![]), Value::List(vec![]), Value::List(vec![]), Value::List(vec![])]).unwrap().unwrap();
        assert_eq!(host.call("native_game_runtime_frame", vec![]).unwrap().unwrap(), Value::Number(1.0));
        assert_eq!(host.call("native_game_runtime_entity_count", vec![]).unwrap().unwrap(), Value::Number(1.0));
    }

    #[test]
    fn game_host_rejects_invalid_entity_positions_and_missing_scenes() {
        let mut host = BrowserGameHost::new();
        assert!(host.call("native_game_runtime_entity", vec![Value::Text("player".into())]).unwrap().is_err());
        host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity", vec![Value::Text("player".into())]).unwrap().unwrap();
        assert!(host.call("native_game_runtime_entity_set_position", vec![
            Value::Number(1.0), Value::Number(f64::NAN), Value::Number(0.0), Value::Number(0.0),
        ]).unwrap().is_err());
    }

    #[test]
    fn arqon_game_input_contexts_resolve_actions_for_gameplay_code() {
        let source = r#"
lib game
call game_runtime_scene("main")
call game_input_context("gameplay", 10)
call game_input_bind_button("gameplay", "Space", "jump")
call game_input_bind_axis("gameplay", "move_x", "move", 1, 0)
call game_input_context_enable("gameplay", True)
call game_runtime_start()
call game_runtime_step(0.016, ["Space"], ["Space"], [], [["move_x", 0.75]])
let down = call game_input_down("jump")
let pressed = call game_input_pressed("jump")
let movement = call game_input_axis("move")
say(down)
say(pressed)
say(movement)
"#;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output, "True\nTrue\n0.75\n");
    }

    #[test]
    fn arqon_game_components_and_snapshots_round_trip_through_the_host() {
        let source = r#"
lib game
call game_runtime_scene("main")
let entity = call game_runtime_entity("player")
call game_runtime_entity_component_set(entity, "custom.stats", [4, "ready", True])
let before = call game_runtime_entity_component_get(entity, "custom.stats")
let saved = call game_runtime_snapshot()
call game_runtime_entity_component_set(entity, "custom.stats", [99])
call game_runtime_restore(saved)
let after = call game_runtime_entity_component_get(entity, "custom.stats")
let removed = call game_runtime_entity_component_remove(entity, "custom.stats")
say(before)
say(after)
say(removed)
"#;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output, "4, ready, True\n4, ready, True\nTrue\n");
    }

    #[test]
    fn game_render_bridge_supports_line_and_text_primitives() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap();
        let line_id = host.call("native_game_runtime_entity", vec![Value::Text("line".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_draw_line", vec![
            line_id, Value::Number(30.0), Value::Number(40.0), Value::Number(2.0),
            Value::Text("#ffffff".into()), Value::Number(1.0),
        ]).unwrap().unwrap();
        let text_id = host.call("native_game_runtime_entity", vec![Value::Text("label".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_draw_text", vec![
            text_id, Value::Text("Hello".into()), Value::Number(24.0),
            Value::Text("#ffffff".into()), Value::Number(2.0),
        ]).unwrap().unwrap();
        let frame = host.call("native_game_runtime_render_frame", vec![]).unwrap().unwrap();
        let json = match frame { Value::Text(value) => value, _ => panic!("Expected render JSON") };
                assert!(json.contains("line"));
                assert!(json.contains("text"));
    }

    #[test]
    fn game_render_commands_translate_scene_entities_into_graphics_output() {
        let source = r##"
lib game
call game_runtime_scene("main")
let player = call game_runtime_entity("player")
call game_runtime_entity_set_position(player, 12, 24, 0)
call game_runtime_entity_draw_rect(player, 32, 48, "#ffffff", 2)
let label = call game_runtime_entity("label")
call game_runtime_entity_set_position(label, 20, 90, 0)
call game_runtime_entity_draw_text(label, "Hello", 18, "#ffeeaa", 3)
call game_runtime_render()
"##;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_GFX|translate|12|24"));
        assert!(output.contains("@ARQON_GFX|rect|0|0|32|48|#ffffff"));
        assert!(output.contains("@ARQON_GFX|translate|20|90"));
        assert!(output.contains("@ARQON_GFX|text|0|0|18|#ffeeaa|Hello"));
        assert!(output.contains("@ARQON_GFX|push_state"));
        assert!(output.contains("@ARQON_GFX|pop_state"));
        assert!(output.contains("@ARQON_GFX|present"));
    }

    #[test]
    fn camera_rendering_culls_tilemap_cells_outside_viewport() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_runtime_scene", vec![Value::Text("camera-culling".into())]).unwrap().unwrap();
        let entity = host.call("native_game_runtime_entity", vec![Value::Text("map".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_draw_tilemap", vec![
            entity,
            Value::Number(8.0), Value::Number(1.0), Value::Number(16.0),
            Value::Number(16.0), Value::Number(4.0),
            Value::List(vec![Value::Number(1.0); 8]),
            Value::Text("./assets/tiles.png".into()), Value::Number(0.0),
        ]).unwrap().unwrap();

        let commands = host.call("native_game_runtime_render_commands_camera", vec![
            Value::Number(0.0), Value::Number(0.0), Value::Number(47.99),
            Value::Number(16.0), Value::Number(0.0),
        ]).unwrap().unwrap();
        let Value::Text(commands) = commands else { panic!("Expected Graphics command text"); };
        assert_eq!(commands.matches("@ARQON_GFX|sprite|").count(), 3);
        assert!(commands.contains("|0|0|16|16|./assets/tiles.png"));
    }

    #[test]
    fn documented_game_tilemap_example_executes_through_browser_host() {
        let source = include_str!("../../libraries/game_tilemap_example.arq");
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output.matches("@ARQON_GFX|sprite|").count(), 25);
        assert!(output.contains("@ARQON_GFX|sprite|0|0|16|16|0|64|32|32|./assets/game_sprite_sheet.svg"));
        assert!(output.contains("@ARQON_GFX|sprite|16|0|16|16|32|96|32|32|./assets/game_sprite_sheet.svg"));
        assert!(output.contains("@ARQON_GFX|present"));
    }

    #[test]
    fn audio_library_exposes_voice_music_volume_and_cleanup_commands() {
        let source = r#"
lib audio
call audio_play("hit", "./assets/hit.wav", 0.5)
call audio_play_loop("alarm", "./assets/alarm.wav", 0.25)
call audio_music("./assets/theme.ogg", 0.4)
call audio_set_volume("hit", 0.2)
call audio_set_music_volume(0.3)
call audio_stop("hit")
call audio_stop_music()
call audio_stop_all()
call audio_clear_cache()
"#;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_AUDIO|play|hit|./assets/hit.wav|0.5|False"));
        assert!(output.contains("@ARQON_AUDIO|play|alarm|./assets/alarm.wav|0.25|True"));
        assert!(output.contains("@ARQON_AUDIO|music|./assets/theme.ogg|0.4"));
        assert!(output.contains("@ARQON_AUDIO|volume|hit|0.2"));
        assert!(output.contains("@ARQON_AUDIO|music_volume|0.3"));
        assert!(output.contains("@ARQON_AUDIO|stop|hit"));
        assert!(output.contains("@ARQON_AUDIO|stop_music"));
        assert!(output.contains("@ARQON_AUDIO|stop_all"));
        assert!(output.contains("@ARQON_AUDIO|clear_cache"));
    }

    #[test]
    fn documented_audio_example_emits_preload_unlock_and_play_commands() {
        let source = include_str!("../../libraries/audio_example.arq");
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_AUDIO|unlock"));
        assert!(output.contains("@ARQON_AUDIO|preload|data:audio/wav;base64,"));
        assert!(output.contains("@ARQON_AUDIO|play|confirm|data:audio/wav;base64,"));
    }

    #[test]
    fn documented_graphics_asset_lifecycle_example_emits_preload_retry_and_release_commands() {
        let source = include_str!("../../libraries/graphics_asset_lifecycle_example.arq");
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |_, _| Some(Err("Graphics example must not call Game host functions".into())),
        ).unwrap();
        let preload = output.find("@ARQON_GFX|preload_image|./assets/game_sprite_sheet.svg").unwrap();
        let first_draw = output.find("@ARQON_GFX|image|32|32|256|64|./assets/game_sprite_sheet.svg").unwrap();
        let retry = output.find("@ARQON_GFX|retry_image|./assets/game_sprite_sheet.svg").unwrap();
        let second_draw = output.find("@ARQON_GFX|sprite|0|0|16|16|320|32|64|64|./assets/game_sprite_sheet.svg").unwrap();
        let release = output.find("@ARQON_GFX|clear_image_cache").unwrap();
        assert!(preload < first_draw && first_draw < retry && retry < second_draw && second_draw < release);
        assert_eq!(output.matches("@ARQON_GFX|present").count(), 2);
    }

    #[test]
    fn documented_game_animated_sprite_example_executes_through_browser_host() {
        let source = include_str!("../../libraries/game_animated_sprite_example.arq");
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_GFX|animated_sprite|16|16|4|8|0|0|96|96|./assets/game_walk_cycle.svg"));
        assert!(output.contains("@ARQON_GFX|present"));
    }

    #[test]
    fn documented_game_sprite_example_executes_through_browser_host() {
        let source = include_str!("../../libraries/game_sprite_example.arq");
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_GFX|image|0|0|256|64|./assets/game_sprite_sheet.svg"));
        assert!(output.contains("@ARQON_GFX|sprite|0|0|16|16|0|0|64|64|./assets/game_sprite_sheet.svg"));
        assert!(output.contains("@ARQON_GFX|sprite|32|0|16|16|0|0|48|48|./assets/game_sprite_sheet.svg"));
        assert!(output.contains("@ARQON_GFX|present"));
    }

    #[test]
    fn documented_game_physics_example_executes_through_browser_host() {
        let source = include_str!("../../libraries/game_physics_example.arq");
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_GFX|circle|0|0|20|#58a6ff"));
        assert!(output.contains("@ARQON_GFX|line|0|0|800|0|4|#a8b8c8"));
        assert!(output.contains("game.collision.overlap"));
        assert!(output.contains("@ARQON_GFX|present"));
    }

    #[test]
    fn documented_inventory_interaction_example_executes_through_browser_host() {
        let source = include_str!("../../libraries/game_inventory_interaction_example.arq");
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("game.interaction.accepted"));
        assert!(output.contains("door-unlock-1"));
    }

    #[test]
    fn arqon_inventory_api_manages_items_and_survives_snapshot_restore() {
        let source = r##"
lib game
call game_item_register(1, "wood", True, 64)
call game_runtime_scene("inventory")
let player = call game_runtime_entity("player")
call game_runtime_entity_inventory_create(player, 2)
call game_runtime_entity_inventory_insert(player, 1, 70)
let before = call game_runtime_entity_inventory_count(player, 1)
let saved = call game_runtime_snapshot()
call game_runtime_entity_inventory_remove(player, 1, 65)
let after_remove = call game_runtime_entity_inventory_count(player, 1)
call game_runtime_restore(saved)
let after_restore = call game_runtime_entity_inventory_count(player, 1)
say(before)
say(after_remove)
say(after_restore)
"##;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output, "70\n5\n70\n");
    }

    #[test]
    fn runtime_inventory_insert_is_atomic_and_exposes_slot_layout() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_item_register", vec![
            Value::Number(1.0), Value::Text("wood".into()), Value::Bool(true), Value::Number(64.0),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_scene", vec![Value::Text("inventory".into())]).unwrap().unwrap();
        let entity = host.call("native_game_runtime_entity", vec![Value::Text("player".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_inventory_create", vec![
            entity.clone(), Value::Number(2.0),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_inventory_insert", vec![
            entity.clone(), Value::Number(1.0), Value::Number(70.0),
        ]).unwrap().unwrap();
        assert!(host.call("native_game_runtime_entity_inventory_insert", vec![
            entity.clone(), Value::Number(1.0), Value::Number(100.0),
        ]).unwrap().is_err());
        let count = host.call("native_game_runtime_entity_inventory_count", vec![
            entity.clone(), Value::Number(1.0),
        ]).unwrap().unwrap();
        assert_eq!(count, Value::Number(70.0));
        let slots = host.call("native_game_runtime_entity_inventory_slots", vec![entity]).unwrap().unwrap();
        assert_eq!(slots, Value::List(vec![
            Value::List(vec![Value::Number(1.0), Value::Number(64.0)]),
            Value::List(vec![Value::Number(1.0), Value::Number(6.0)]),
        ]));
    }

    #[test]
    fn arqon_interaction_api_emits_accepted_and_rejected_events() {
        let source = r##"
lib game
call game_runtime_scene("interactions")
let actor = call game_runtime_entity("actor")
let door = call game_runtime_entity("door")
call game_runtime_entity_interactable(door, ["open"])
call game_interactions_enable()
call game_runtime_interact("request-1", actor, door, "open", "{\"key\":\"brass\"}")
call game_runtime_interact("request-2", actor, door, "hack", "null")
call game_runtime_start()
call game_runtime_step(0.016, [], [], [], [])
let events = call game_runtime_events()
say(events)
"##;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("game.interaction.accepted"));
        assert!(output.contains("game.interaction.rejected"));
        assert!(output.contains("brass"));
        assert!(output.contains("does not allow"));
    }

    #[test]
    fn arqon_collision_event_wrappers_execute_in_user_program() {
        let source = r##"
lib game
call game_runtime_scene("events")
let first = call game_runtime_entity("first")
let second = call game_runtime_entity("second")
call game_runtime_entity_collider_circle(first, 10, False)
call game_runtime_entity_collider_circle(second, 10, True)
call game_runtime_entity_set_position(second, 15, 0, 0)
call game_collision_enable()
call game_runtime_start()
call game_runtime_step(0.016, [], [], [], [])
let events = call game_runtime_events()
say(events)
"##;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("game.collision.overlap"));
        assert!(output.contains("\"sensor\":true"));
    }

    #[test]
    fn arqon_collision_api_exposes_and_drains_overlap_events() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_runtime_scene", vec![Value::Text("collisions".into())]).unwrap().unwrap();
        host.call("native_game_collision_enable", vec![]).unwrap().unwrap();

        let first = host.call("native_game_runtime_entity", vec![Value::Text("first".into())]).unwrap().unwrap();
        let second = host.call("native_game_runtime_entity", vec![Value::Text("second".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_collider_circle", vec![
            first, Value::Number(10.0), Value::Bool(false),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_collider_circle", vec![
            second.clone(), Value::Number(10.0), Value::Bool(true),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_set_position", vec![
            second, Value::Number(15.0), Value::Number(0.0), Value::Number(0.0),
        ]).unwrap().unwrap();

        host.call("native_game_runtime_start", vec![]).unwrap().unwrap();
        host.call("native_game_runtime_step", vec![
            Value::Number(0.016), Value::List(vec![]), Value::List(vec![]),
            Value::List(vec![]), Value::List(vec![]),
        ]).unwrap().unwrap();

        let events = host.call("native_game_runtime_events", vec![]).unwrap().unwrap();
        let Value::List(events) = events else { panic!("expected event list") };
        assert_eq!(events.len(), 1);
        let Value::List(event) = &events[0] else { panic!("expected event tuple") };
        assert_eq!(event[0], Value::Text("game.collision.overlap".into()));
        let Value::Text(payload) = &event[1] else { panic!("expected JSON payload text") };
        let payload: serde_json::Value = serde_json::from_str(payload).unwrap();
        assert_eq!(payload["a"], 1);
        assert_eq!(payload["b"], 2);
        assert_eq!(payload["sensor"], true);
        assert_eq!(event[2], Value::Number(1.0));

        assert_eq!(
            host.call("native_game_runtime_events", vec![]).unwrap().unwrap(),
            Value::List(vec![]),
        );
    }

    #[test]
    fn arqon_physics_api_integrates_and_resolves_aabb_body_against_static_floor() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_physics_enable", vec![
            Value::Number(0.0), Value::Number(100.0),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_scene", vec![Value::Text("physics".into())]).unwrap().unwrap();

        let floor = host.call("native_game_runtime_entity", vec![Value::Text("floor".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_set_position", vec![
            floor.clone(), Value::Number(0.0), Value::Number(2.0), Value::Number(0.0),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_collider_aabb", vec![
            floor, Value::Number(100.0), Value::Number(1.0), Value::Bool(false),
        ]).unwrap().unwrap();

        let body = host.call("native_game_runtime_entity", vec![Value::Text("body".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_collider_aabb", vec![
            body.clone(), Value::Number(1.0), Value::Number(1.0), Value::Bool(false),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_rigidbody2d", vec![
            body.clone(), Value::Number(1.0), Value::Number(0.0), Value::Number(0.0),
            Value::Number(0.0), Value::Number(0.5), Value::Number(1.0), Value::Bool(false),
        ]).unwrap().unwrap();

        host.call("native_game_runtime_start", vec![]).unwrap().unwrap();
        host.call("native_game_runtime_step", vec![
            Value::Number(0.1), Value::List(vec![]), Value::List(vec![]),
            Value::List(vec![]), Value::List(vec![]),
        ]).unwrap().unwrap();

        let position = host.call("native_game_runtime_entity_position", vec![body]).unwrap().unwrap();
        let Value::List(position) = position else { panic!("expected entity position list") };
        let Value::Number(y) = position[1] else { panic!("expected numeric Y position") };
        assert!(y > 0.0 && y < 0.3, "expected resolved body near floor, got y={y}");
    }

    #[test]
    fn camera_render_bridge_projects_world_positions_into_viewport_space() {
        let source = r##"
lib game
call game_runtime_scene("main")
let entity = call game_runtime_entity("camera-target")
call game_runtime_entity_set_position(entity, 250, 180, 0)
call game_runtime_entity_draw_rect(entity, 20, 30, "#ffffff", 0)
let camera = call game_camera_new(800, 600, 0)
ch camera = call game_camera_follow(camera, 200, 100, 1)
call game_runtime_render_camera(camera)
"##;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert!(output.contains("@ARQON_GFX|translate|450|380"));
        assert!(output.contains("@ARQON_GFX|rect|0|0|20|30|#ffffff"));
    }

    #[test]
    fn render_bridge_rejects_invalid_camera_arguments() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap();
        let result = host.call("native_game_runtime_render_commands_camera", vec![
            Value::Number(0.0), Value::Number(0.0), Value::Number(0.0),
            Value::Number(600.0), Value::Number(0.0),
        ]).unwrap();
        assert!(result.is_err());
    }

    #[test]
    fn render_bridge_preserves_entity_position_rotation_and_scale() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap();
        let id = host.call("native_game_runtime_entity", vec![Value::Text("rotated".into())]).unwrap().unwrap();
        let half = std::f64::consts::FRAC_1_SQRT_2;
        host.call("native_game_runtime_entity_set_transform", vec![
            id.clone(), Value::Number(100.0), Value::Number(50.0), Value::Number(0.0),
            Value::Number(0.0), Value::Number(0.0), Value::Number(half), Value::Number(half),
            Value::Number(2.0), Value::Number(3.0), Value::Number(1.0),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_draw_rect", vec![
            id, Value::Number(10.0), Value::Number(20.0), Value::Text("#ffffff".into()), Value::Number(0.0),
        ]).unwrap().unwrap();
        let commands = host.call("native_game_runtime_render_commands", vec![]).unwrap().unwrap();
        let Value::Text(commands) = commands else { panic!("expected render command text") };
        assert!(commands.contains("@ARQON_GFX|translate|100|50"));
        assert!(commands.contains("@ARQON_GFX|rotate|90"));
        assert!(commands.contains("@ARQON_GFX|scale|2|3"));
        assert!(commands.contains("@ARQON_GFX|rect|0|0|10|20|#ffffff"));
        assert!(commands.contains("@ARQON_GFX|pop_state"));
    }

    #[test]
    fn render_bridge_rejects_non_finite_scaled_geometry() {
        let mut host = BrowserGameHost::new();
        host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap();
        let id = host.call("native_game_runtime_entity", vec![Value::Text("large".into())]).unwrap().unwrap();
        host.call("native_game_runtime_entity_set_transform", vec![
            id.clone(), Value::Number(0.0), Value::Number(0.0), Value::Number(0.0),
            Value::Number(0.0), Value::Number(0.0), Value::Number(0.0), Value::Number(1.0),
            Value::Number(f64::MAX), Value::Number(1.0), Value::Number(1.0),
        ]).unwrap().unwrap();
        host.call("native_game_runtime_entity_draw_rect", vec![
            id, Value::Number(2.0), Value::Number(2.0), Value::Text("#ffffff".into()), Value::Number(0.0),
        ]).unwrap().unwrap();
        assert!(host.call("native_game_runtime_render_commands", vec![]).unwrap().is_err());
    }

    #[test]
    fn scene_switching_and_full_entity_transforms_are_exposed_to_arqon() {
        let source = r#"
lib game
let first = call game_runtime_scene("menu")
let second = call game_runtime_scene("level")
call game_runtime_scene_activate(second)
let entity = call game_runtime_entity("avatar")
call game_runtime_entity_set_transform(entity, 10, 20, 3, 0, 0, 0, 1, 2, 3, 1)
let transform = call game_runtime_entity_transform(entity)
let active = call game_runtime_scene_active()
let count = call game_runtime_scene_count()
say(active)
say(count)
say(transform)
call game_runtime_scene_activate(first)
call game_runtime_scene_remove(second)
let remaining = call game_runtime_scene_count()
say(remaining)
"#;
        let mut host = BrowserGameHost::new();
        let output = arqon_engine::run_with_libraries_and_native_functions(
            source, &browser_libraries(), |_| Err("Unexpected input request".into()),
            |_| {}, |name, args| host.call(name, args),
        ).unwrap();
        assert_eq!(output, "2\n2\n10, 20, 3, 0, 0, 0, 1, 2, 3, 1\n1\n");
    }

}
