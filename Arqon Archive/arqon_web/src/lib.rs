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


/// Executes an Arqon program with the game library's native platformer
/// function connected to the Rust Game Runtime. No text protocol is involved.
#[wasm_bindgen]
pub fn run_platformer_program(
    source: &str,
    viewport_width: f32,
    viewport_height: f32,
) -> Result<String, JsValue> {
    use arqon_engine::Value;

    let mut launch: Option<(String, u32)> = None;
    let output = arqon_engine::run_with_libraries_and_native_functions(
        source,
        &browser_libraries(),
        |_| Err("inp() is not available during platformer startup".to_string()),
        |_| {},
        |name, args| {
            if name != "g_platformer_start_native" {
                return None;
            }
            if launch.is_some() {
                return Some(Err("g_platformer_start() may only be called once".to_string()));
            }
            if args.len() != 2 {
                return Some(Err("g_platformer_start() expects title and seed".to_string()));
            }
            let title = match &args[0] {
                Value::Text(value) if !value.trim().is_empty() && value.len() <= 128 => value.clone(),
                Value::Text(_) => return Some(Err("Game title must contain 1 to 128 bytes".to_string())),
                _ => return Some(Err("Game title must be text".to_string())),
            };
            let seed_value = match &args[1] {
                Value::Number(value) | Value::FixedNumber(value, _) => *value,
                _ => return Some(Err("Game seed must be a non-negative 32-bit integer".to_string())),
            };
            if !seed_value.is_finite() || seed_value < 0.0 || seed_value > u32::MAX as f64 || seed_value.fract() != 0.0 {
                return Some(Err("Game seed must be a non-negative 32-bit integer".to_string()));
            }
            launch = Some((title, seed_value as u32));
            Some(Ok(Value::Bool(true)))
        },
    ).map_err(|error| JsValue::from_str(&error.to_string()))?;

    let (title, seed) = launch.ok_or_else(|| JsValue::from_str(
        "The Arqon program did not call g_platformer_start()"
    ))?;
    let session = arqon_game::platformer::PlatformerSession::new(
        seed as u64,
        viewport_width,
        viewport_height,
    ).map_err(|error| JsValue::from_str(&error))?;
    let result = serde_json::json!({
        "title": title,
        "seed": seed,
        "output": output,
        "session": session,
    });
    serde_json::to_string(&result)
        .map_err(|error| JsValue::from_str(&format!("Could not encode platformer launch: {error}")))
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

/// Pauses or resumes a serialized platformer session without discarding its state.
#[wasm_bindgen]
pub fn set_platformer_paused(session_json: &str, paused: bool) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    if paused {
        session.pause();
    } else {
        session.resume();
    }
    serde_json::to_string(&session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode platformer session: {error}")))
}

/// Resets a serialized platformer session to its seeded starting state.
#[wasm_bindgen]
pub fn reset_platformer_session(session_json: &str) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    session.reset().map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode reset platformer session: {error}")))
}

/// Mines a reachable platformer tile and returns the updated authoritative session.
#[wasm_bindgen]
pub fn mine_platformer_tile(session_json: &str, tile_x: i64, tile_y: i64) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    session.mine_tile(tile_x, tile_y).map_err(|error| JsValue::from_str(&error))?;
    let tiles = session.visible_tiles().map_err(|error| JsValue::from_str(&error))?;
    let camera = session.camera;
    let player = session.player;
    let result = serde_json::json!({
        "session": session,
        "tiles": tiles,
        "camera": camera,
        "player": player,
    });
    serde_json::to_string(&result)
        .map_err(|error| JsValue::from_str(&format!("Could not encode mining result: {error}")))
}

/// Places a tile using an inventory item and returns the updated session.
#[wasm_bindgen]
pub fn place_platformer_tile(
    session_json: &str,
    tile_x: i64,
    tile_y: i64,
    item_id: u32,
) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    session.place_tile(tile_x, tile_y, arqon_game::ItemId(item_id as u64))
        .map_err(|error| JsValue::from_str(&error))?;
    let tiles = session.visible_tiles().map_err(|error| JsValue::from_str(&error))?;
    let camera = session.camera;
    let player = session.player;
    let result = serde_json::json!({
        "session": session,
        "tiles": tiles,
        "camera": camera,
        "player": player,
    });
    serde_json::to_string(&result)
        .map_err(|error| JsValue::from_str(&format!("Could not encode placement result: {error}")))
}

/// Registers a reusable game-object definition in the session.
#[wasm_bindgen]
pub fn register_platformer_object(session_json: &str, definition_json: &str) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    let definition: arqon_game::objects::GameObjectDefinition = serde_json::from_str(definition_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid game object definition: {error}")))?;
    session.object_registry.register(definition).map_err(|error| JsValue::from_str(&error))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode registered object session: {error}")))
}

/// Spawns an instance from a registered definition.
#[wasm_bindgen]
pub fn spawn_platformer_object(
    session_json: &str,
    definition_id: u32,
    x: f32,
    y: f32,
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    let id = session.objects.spawn(
        &session.object_registry,
        arqon_game::objects::GameObjectId(definition_id as u64),
        arqon_game::objects::Transform2D { x, y, rotation, scale_x, scale_y },
    ).map_err(|error| JsValue::from_str(&error))?;
    let result = serde_json::json!({ "session": session, "instance_id": id.0 });
    serde_json::to_string(&result)
        .map_err(|error| JsValue::from_str(&format!("Could not encode spawned object: {error}")))
}

/// Sets an instance's linear velocity; the Rust runtime advances it each frame.
#[wasm_bindgen]
pub fn set_platformer_object_velocity(
    session_json: &str,
    instance_id: u32,
    velocity_x: f32,
    velocity_y: f32,
) -> Result<String, JsValue> {
    if !velocity_x.is_finite() || !velocity_y.is_finite() {
        return Err(JsValue::from_str("Object velocity must be finite"));
    }
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    let instance = session.objects.get_mut(arqon_game::objects::GameObjectInstanceId(instance_id as u64))
        .ok_or_else(|| JsValue::from_str("Game object instance was not found"))?;
    instance.velocity_x = velocity_x;
    instance.velocity_y = velocity_y;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode object velocity update: {error}")))
}

/// Removes a spawned object instance.
#[wasm_bindgen]
pub fn despawn_platformer_object(session_json: &str, instance_id: u32) -> Result<String, JsValue> {
    let mut session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    session.validate().map_err(|error| JsValue::from_str(&error))?;
    if !session.objects.despawn(arqon_game::objects::GameObjectInstanceId(instance_id as u64)) {
        return Err(JsValue::from_str("Game object instance was not found"));
    }
    serde_json::to_string(&session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode despawned object session: {error}")))
}

/// Encodes a validated platformer session into a versioned save container.
#[wasm_bindgen]
pub fn save_platformer_session(session_json: &str) -> Result<String, JsValue> {
    let session: arqon_game::platformer::PlatformerSession = serde_json::from_str(session_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid platformer session: {error}")))?;
    let save = arqon_game::save::PlatformerSave::from_session(&session)
        .map_err(|error| JsValue::from_str(&error))?;
    save.encode().map_err(|error| JsValue::from_str(&error))
}

/// Loads a versioned platformer save and returns its validated session JSON.
#[wasm_bindgen]
pub fn load_platformer_session(save_json: &str) -> Result<String, JsValue> {
    let save = arqon_game::save::PlatformerSave::decode(save_json)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&save.session)
        .map_err(|error| JsValue::from_str(&format!("Could not encode loaded platformer session: {error}")))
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
