use js_sys::Object;
use std::collections::HashMap;

use arqon_engine::Value;
use arqon_game::{
    runtime::{Entity, EntityId, InputFrame},
    session::GameSession,
};

const GRAPHICS_LIBRARY: &str = include_str!("../../libraries/graphics.arq");
const GAME_LIBRARY: &str = include_str!("../../libraries/game.arq");
const LIBRARY_MANIFEST: &str = include_str!("../../libraries/manifest.json");

fn browser_libraries() -> HashMap<String, String> {
    HashMap::from([
        (String::from("graphics"), GRAPHICS_LIBRARY.to_string()),
        (String::from("game"), GAME_LIBRARY.to_string()),
    ])
}

struct BrowserGameHost {
    session: GameSession,
}

impl BrowserGameHost {
    fn new() -> Self {
        Self { session: GameSession::new() }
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

    fn call(&mut self, name: &str, args: Vec<Value>) -> Option<Result<Value, String>> {
        let result = match name {
            "native_game_runtime_scene" => (|| {
                if args.len() != 1 { return Err("game_runtime_scene expects 1 argument".into()); }
                self.session.create_scene(Self::text(&args, 0)?)?;
                Ok(Value::Bool(true))
            })(),
            "native_game_runtime_start" => (|| {
                if !args.is_empty() { return Err("game_runtime_start expects no arguments".into()); }
                self.session.start()?;
                Ok(Value::Bool(true))
            })(),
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
                if args.len() != 1 { return Err("game_runtime_step expects 1 argument".into()); }
                let delta = Self::number(&args, 0)?;
                self.session.advance(delta, &InputFrame::default()).map(Value::Bool)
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
            "native_game_runtime_entity_position" => (|| {
                if args.len() != 1 { return Err("game_runtime_entity_position expects 1 argument".into()); }
                let id = Self::entity_id(&args, 0)?;
                let world = self.session.scenes.active_world()
                    .ok_or_else(|| "Game session has no active scene".to_string())?;
                let entity = world.entity(id).ok_or_else(|| "Entity does not exist".to_string())?;
                Ok(Value::List(entity.transform.position.into_iter().map(Value::Number).collect()))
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
call game_runtime_step(0.016)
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
        assert_eq!(output, "[10, 20, 0]\\n1\\n");
    }

    #[test]
    fn game_host_manages_scene_entities_and_session_clock() {
        let mut host = BrowserGameHost::new();
        assert_eq!(host.call("native_game_runtime_scene", vec![Value::Text("main".into())]).unwrap().unwrap(), Value::Bool(true));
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
        host.call("native_game_runtime_step", vec![Value::Number(0.016)]).unwrap().unwrap();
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
}
