use js_sys::Object;
use std::collections::HashMap;

const GRAPHICS_LIBRARY: &str = include_str!("../../libraries/graphics.arq");
const GAME_LIBRARY: &str = include_str!("../../libraries/game.arq");
const LIBRARY_MANIFEST: &str = include_str!("../../libraries/manifest.json");

fn browser_libraries() -> HashMap<String, String> {
    HashMap::from([
        (String::from("graphics"), GRAPHICS_LIBRARY.to_string()),
        (String::from("game"), GAME_LIBRARY.to_string()),
    ])
}
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn run_arqon(source: &str) -> Result<String, JsValue> {
    let result = arqon_engine::run_with_libraries(source, &browser_libraries(), |message| {
        let window = web_sys::window()
            .ok_or_else(|| "Browser window is unavailable".to_string())?;
        let entered = window
            .prompt_with_message(message)
            .map_err(|_| "Could not open the input dialog".to_string())?;
        Ok(entered.unwrap_or_default())
    }, |_| {});

    result.map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Executes until the next inp() call or program completion.
/// The browser calls this again with the accumulated input values to resume.
#[wasm_bindgen]
pub fn run_arqon_step(
    source: &str,
    inputs: Vec<String>,
    seed: u32,
) -> Result<JsValue, JsValue> {
    let outcome = arqon_engine::run_with_replay_and_libraries(source, &browser_libraries(), &inputs, seed as u64)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;

    let done = outcome.prompt.is_none();
    let prompt = outcome.prompt
        .map(|value| JsValue::from_str(&value))
        .unwrap_or(JsValue::NULL);

    let result = Object::new();
    js_sys::Reflect::set(
        &result,
        &JsValue::from_str("output"),
        &JsValue::from_str(&outcome.output),
    )?;
    js_sys::Reflect::set(
        &result,
        &JsValue::from_str("prompt"),
        &prompt,
    )?;
    js_sys::Reflect::set(
        &result,
        &JsValue::from_str("done"),
        &JsValue::from_bool(done),
    )?;

    Ok(result.into())
}


/// Advances a serializable game world in the Rust runtime and returns its updated state.
#[wasm_bindgen]
pub fn step_game_world(
    world_json: &str,
    input_x: f32,
    input_y: f32,
    dash: bool,
    delta_seconds: f32,
) -> Result<String, JsValue> {
    let mut world: arqon_game::GameWorld = serde_json::from_str(world_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid game world: {error}")))?;
    world.validate()
        .map_err(|error| JsValue::from_str(&format!("Invalid game world: {error}")))?;
    let events = world.step(
        arqon_game::GameInput { x: input_x, y: input_y, dash },
        delta_seconds,
    );
    let result = serde_json::json!({ "world": world, "events": events });
    serde_json::to_string(&result)
        .map_err(|error| JsValue::from_str(&format!("Could not encode game step: {error}")))
}


/// Creates a serializable chunked platformer session for the browser host.
#[wasm_bindgen]
pub fn create_platformer_session(seed: u32, viewport_width: f32, viewport_height: f32) -> Result<String, JsValue> {
    let session = arqon_game::platformer::PlatformerSession::new(seed as u64, viewport_width, viewport_height)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode platformer session: {error}")))
}

/// Advances the authoritative Rust platformer state and returns visible tiles.
#[wasm_bindgen]
pub fn step_platformer_session(
    session_json: &str,
    move_x: f32,
    jump: bool,
    delta_seconds: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    let tiles = session.step(
        arqon_game::world::PlatformerInput { move_x, jump },
        delta_seconds,
        viewport_width,
        viewport_height,
    ).map_err(|error| JsValue::from_str(&error))?;
    let camera = session.camera;
    let player = session.player;
    let frame = serde_json::json!({
        "session": session,
        "tiles": tiles,
        "camera": camera,
        "player": player,
    });
    serde_json::to_string(&frame)
        .map_err(|error| JsValue::from_str(&format!("Could not encode platformer frame: {error}")))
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
