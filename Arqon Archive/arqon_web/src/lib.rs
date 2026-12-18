use js_sys::Object;
use wasm_bindgen::prelude::*;
use std::collections::{BTreeMap, HashMap};

use arqon_engine::Value;
use arqon_game::{
    runtime::{Entity, EntityId, InputFrame, Transform3D},
    scenes::SceneId,
    input::InputContext,
    snapshot::GameSnapshot,
    render::{Renderable2D, RenderPrimitive2D, RENDERABLE_2D_COMPONENT},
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

    const MAX_RENDER_COMMAND_BYTES: usize = 16 * 1024 * 1024;

    fn render_commands(frame: &arqon_game::render::RenderFrame2D) -> Result<String, String> {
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
        assert!(output.contains("@ARQON_GFX|rect|12|24|32|48|#ffffff"));
        assert!(output.contains("@ARQON_GFX|text|20|90|18|#ffeeaa|Hello"));
        assert!(output.contains("@ARQON_GFX|present"));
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
