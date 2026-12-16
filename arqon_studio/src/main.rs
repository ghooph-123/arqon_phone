use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

static NEXT_RUN_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
struct StudioState {
    pending_inputs: Arc<Mutex<HashMap<String, mpsc::Sender<String>>>>,
}

#[derive(Clone, Serialize)]
struct InputRequest {
    run_id: String,
    prompt: String,
}

#[derive(Clone, Serialize)]
struct OutputChunk {
    run_id: String,
    text: String,
}

fn load_libraries(app: &AppHandle, source: &str) -> Result<HashMap<String, String>, String> {
    let mut libraries = HashMap::new();
    let mut roots = Vec::new();
    if let Ok(current) = std::env::current_dir() {
        roots.push(current.join("libraries"));
    }
    if let Ok(resources) = app.path().resource_dir() {
        roots.push(resources.join("libraries"));
    }

    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let Some(name) = trimmed.strip_prefix("lib ") else {
            break;
        };
        let name = name.trim();
        if name.is_empty()
            || !name.chars().all(|character| character.is_alphanumeric() || character == '_')
            || name.starts_with('_')
            || name.ends_with('_')
        {
            return Err("Invalid library name in 'lib' directive".to_string());
        }
        let mut content = None;
        for root in &roots {
            let path = root.join(format!("{name}.arq"));
            if let Ok(source) = std::fs::read_to_string(path) {
                content = Some(source);
                break;
            }
        }
        let content = content.ok_or_else(|| format!("Library '{name}' was not found in the libraries folder"))?;
        libraries.insert(name.to_string(), content);
    }
    Ok(libraries)
}

#[tauri::command]
async fn run_arqon(
    app: AppHandle,
    state: State<'_, StudioState>,
    source: String,
) -> Result<String, String> {
    let libraries = load_libraries(&app, &source)?;
    let pending_inputs = Arc::clone(&state.pending_inputs);
    let run_id = NEXT_RUN_ID.fetch_add(1, Ordering::Relaxed).to_string();

    tauri::async_runtime::spawn_blocking(move || {
        arqon_engine::run_with_libraries(
            &source,
            &libraries,
            |prompt| {
            let (reply_tx, reply_rx) = mpsc::channel::<String>();

            pending_inputs
                .lock()
                .map_err(|_| "Input state is unavailable".to_string())?
                .insert(run_id.clone(), reply_tx);

            app.emit(
                "arqon-input-request",
                InputRequest {
                    run_id: run_id.clone(),
                    prompt: prompt.to_string(),
                },
            )
            .map_err(|error| error.to_string())?;

            reply_rx
                .recv()
                .map_err(|_| "Input request was interrupted".to_string())
            },
            |text| {
                let _ = app.emit(
                    "arqon-output",
                    OutputChunk {
                        run_id: run_id.clone(),
                        text: text.to_string(),
                    },
                );
            },
        )
        .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn submit_input(
    state: State<'_, StudioState>,
    run_id: String,
    value: String,
) -> Result<(), String> {
    let sender = state
        .pending_inputs
        .lock()
        .map_err(|_| "Input state is unavailable".to_string())?
        .remove(&run_id)
        .ok_or_else(|| "Input request is no longer active".to_string())?;

    sender
        .send(value)
        .map_err(|_| "Program is no longer waiting for input".to_string())
}

#[tauri::command]
fn open_file() -> Result<Option<String>, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Arqon files", &["arq"])
        .add_filter("Text files", &["txt"])
        .pick_file()
    else {
        return Ok(None);
    };

    std::fs::read_to_string(path)
        .map(Some)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn save_file(content: String) -> Result<bool, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Arqon files", &["arq"])
        .add_filter("Text files", &["txt"])
        .set_file_name("program.arq")
        .save_file()
    else {
        return Ok(false);
    };

    std::fs::write(path, content).map_err(|error| error.to_string())?;
    Ok(true)
}

fn main() {
    tauri::Builder::default()
        .manage(StudioState::default())
        .invoke_handler(tauri::generate_handler![
            run_arqon,
            submit_input,
            open_file,
            save_file
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Arqon Studio");
}
