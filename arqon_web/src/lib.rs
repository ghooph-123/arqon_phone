use js_sys::Object;
use std::collections::HashMap;

const GRAPHICS_LIBRARY: &str = include_str!("../../arqon_graphics/graphics.arq");

fn browser_libraries() -> HashMap<String, String> {
    HashMap::from([(String::from("graphics"), GRAPHICS_LIBRARY.to_string())])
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
