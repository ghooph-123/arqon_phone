use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

static NEXT_RUN_ID: AtomicU64 = AtomicU64::new(1);

type PendingInputs = Arc<Mutex<HashMap<String, mpsc::Sender<String>>>>;
type ActiveRuns = Arc<Mutex<HashSet<String>>>;
type GraphicsRuns = Arc<Mutex<HashMap<String, GraphicsRun>>>;

const MAX_PROGRAM_BYTES: usize = 1_000_000;
const MAX_LIBRARY_MANIFEST_BYTES: u64 = 1_000_000;
const MAX_LIBRARY_SOURCE_BYTES: usize = 1_000_000;
const MAX_TOTAL_LIBRARY_BYTES: usize = 16 * 1_000_000;
const MAX_LIBRARIES: usize = 128;
const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_ACTIVE_RUNS: usize = 8;
const MAX_GRAPHICS_RUNS: usize = 8;
const MAX_GRAPHICS_COMMANDS_PER_RUN: usize = 10_000;
const INPUT_WAIT_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
struct StudioState {
    pending_inputs: PendingInputs,
    active_runs: ActiveRuns,
}

#[derive(Clone, Default)]
struct GraphicsState {
    runs: GraphicsRuns,
}

#[derive(Clone, Serialize)]
struct GraphicsCommand {
    sequence: usize,
    kind: String,
    args: Vec<String>,
}

#[derive(Clone, Serialize)]
struct GraphicsFrame {
    title: String,
    width: u32,
    height: u32,
    commands: Vec<GraphicsCommand>,
}

#[derive(Clone, Serialize)]
struct GraphicsEvent {
    run_id: String,
    command: GraphicsCommand,
}

#[derive(Default)]
struct GraphicsRun {
    label: String,
    title: String,
    width: u32,
    height: u32,
    commands: Vec<GraphicsCommand>,
    completed: bool,
}

struct RunGuard {
    run_id: String,
    active_runs: Arc<Mutex<HashSet<String>>>,
    pending_inputs: Arc<Mutex<HashMap<String, mpsc::Sender<String>>>>,
    graphics_state: GraphicsState,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active_runs.lock() { active.remove(&self.run_id); }
        if let Ok(mut pending) = self.pending_inputs.lock() { pending.remove(&self.run_id); }
        if let Ok(mut runs) = self.graphics_state.runs.lock() {
            if let Some(run) = runs.get_mut(&self.run_id) { run.completed = true; }
        }
    }
}

fn parse_graphics_command(text: &str) -> Option<(String, Vec<String>)> {
    let line = text.trim_end_matches(|character| character == '\r' || character == '\n');
    let payload = line.strip_prefix("@ARQON_GFX|")?;
    let kind = payload.split('|').next()?.to_string();
    if kind == "window" {
        // Parse dimensions from the right so a title may safely contain '|'.
        let mut parts = payload.rsplitn(3, '|');
        let height = parts.next()?.to_string();
        let width = parts.next()?.to_string();
        let title = parts.next()?.strip_prefix("window|")?.to_string();
        return Some((kind, vec![title, width, height]));
    }

    let count = match kind.as_str() {
        "clear" | "alpha" | "rotate" | "reset_transform" | "push_state" | "pop_state" | "present" => {
            if kind == "reset_transform" || kind == "push_state" || kind == "pop_state" || kind == "present" { 1 } else { 2 }
        }
        "rect" | "circle" | "ellipse" | "translate" | "scale" | "camera" | "clip_rect" | "text_align" => {
            match kind.as_str() {
                "rect" => 6,
                "circle" => 5,
                "ellipse" => 6,
                "translate" | "scale" => 3,
                "text_align" => 2,
                "camera" => 4,
                "clip_rect" => 5,
                _ => return None,
            }
        }
        "rect_outline" | "round_rect" | "round_rect_outline" | "circle_outline" | "ellipse_outline" | "font" | "shadow" => {
            match kind.as_str() {
                "rect_outline" | "round_rect" | "ellipse_outline" => 7,
                "round_rect_outline" => 8,
                "circle_outline" => 6,
                "font" => 3,
                "shadow" => 5,
                _ => return None,
            }
        }
        "clip_round_rect" => 6,
        "backdrop_blur" => 7,
        "glass_panel" => 11,
        "triangle" => 8,
        "arc" => 8,
        "line" => 7,
        "text" => 6,
        "image" => 6,
        "sprite" | "animated_sprite" => 10,
        "gradient_rect" => 7,
        "quadratic" => 9,
        "bezier" => 11,
        _ => return None,
    };
    let mut parts = payload.splitn(count, '|');
    let parsed_kind = parts.next()?.to_string();
    let args = parts.map(str::to_string).collect::<Vec<_>>();
    if args.len() + 1 != count {
        return None;
    }
    Some((parsed_kind, args))
}

fn ensure_graphics_window(
    app: &AppHandle,
    run_id: &str,
    title: &str,
    width: u32,
    height: u32,
) -> Result<String, String> {
    let label = format!("arqon-graphics-{run_id}");
    if app.get_webview_window(&label).is_some() {
        return Ok(label);
    }

    let url = WebviewUrl::App("graphics.html".into());
    let mut builder = WebviewWindowBuilder::new(app, &label, url)
        .title(title)
        .inner_size(width as f64, height as f64)
        .min_inner_size(320.0, 240.0)
        .resizable(true);

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).map_err(|error| error.to_string())?;
    }

    builder.build().map_err(|error| format!("Could not open Graphics window: {error}"))?;
    Ok(label)
}

fn route_graphics_output(
    app: &AppHandle,
    state: &GraphicsState,
    run_id: &str,
    text: &str,
) -> bool {
    let Some((kind, args)) = parse_graphics_command(text) else {
        return false;
    };

    let (title, width, height) = if kind == "window" {
        let title = args.first().cloned().unwrap_or_else(|| "Arqon Graphics".to_string());
        if title.len() > 256 {
            let _ = app.emit("arqon-output", OutputChunk {
                run_id: run_id.to_string(),
                text: "Graphics window title exceeds 256 bytes\n".to_string(),
            });
            return true;
        }
        let width = args.get(1).and_then(|value| value.parse::<u32>().ok()).unwrap_or(800).clamp(320, 3840);
        let height = args.get(2).and_then(|value| value.parse::<u32>().ok()).unwrap_or(600).clamp(240, 2160);
        (title, width, height)
    } else {
        ("Arqon Graphics".to_string(), 800, 600)
    };

    let label = match ensure_graphics_window(app, run_id, &title, width, height) {
        Ok(label) => label,
        Err(error) => {
            let _ = app.emit("arqon-output", OutputChunk {
                run_id: run_id.to_string(),
                text: format!("{error}\n"),
            });
            return true;
        }
    };

    let mut evicted_label = None;
    let event = {
        let Ok(mut runs) = state.runs.lock() else {
            return true;
        };
        if !runs.contains_key(run_id) && runs.len() >= MAX_GRAPHICS_RUNS {
            let oldest_completed = runs.iter()
                .filter(|(_, run)| run.completed)
                .min_by_key(|(id, _)| id.parse::<u64>().unwrap_or(u64::MAX))
                .map(|(id, _)| id.clone());
            if let Some(old_id) = oldest_completed {
                if let Some(old_run) = runs.remove(&old_id) {
                    evicted_label = Some(old_run.label);
                }
            } else {
                if let Some(window) = app.get_webview_window(&label) { let _ = window.close(); }
                let _ = app.emit("arqon-output", OutputChunk {
                    run_id: run_id.to_string(),
                    text: "Graphics window limit reached (8 active or retained runs).\n".to_string(),
                });
                return true;
            }
        }
        let run = runs.entry(run_id.to_string()).or_insert_with(|| GraphicsRun {
            label: label.clone(),
            title: title.clone(),
            width,
            height,
            commands: Vec::new(),
            completed: false,
        });
        if run.commands.len() >= MAX_GRAPHICS_COMMANDS_PER_RUN {
            let _ = app.emit("arqon-output", OutputChunk {
                run_id: run_id.to_string(),
                text: "Graphics command limit reached (10,000 commands per run).\n".to_string(),
            });
            return true;
        }
        run.label = label.clone();
        if kind == "window" {
            run.title = title.clone();
            run.width = width;
            run.height = height;
        }
        let command = GraphicsCommand {
            sequence: run.commands.len(),
            kind,
            args,
        };
        run.commands.push(command.clone());
        GraphicsEvent {
            run_id: run_id.to_string(),
            command,
        }
    };

    if let Some(old_label) = evicted_label {
        if let Some(window) = app.get_webview_window(&old_label) { let _ = window.close(); }
    }
    let _ = app.emit_to(label.as_str(), "arqon-graphics-command", event);
    true
}

#[tauri::command]
fn graphics_get_frame(state: State<'_, GraphicsState>, run_id: String) -> Option<GraphicsFrame> {
    let runs = state.runs.lock().ok()?;
    let run = runs.get(&run_id)?;
    Some(GraphicsFrame {
        title: run.title.clone(),
        width: run.width,
        height: run.height,
        commands: run.commands.clone(),
    })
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

#[derive(Clone, Deserialize, Serialize)]
struct LibraryMetadata {
    name: String,
    version: String,
    api_version: String,
    entry: String,
    description: String,
    dependencies: Vec<String>,
    targets: Vec<String>,
    status: String,
    capabilities: Vec<String>,
}

#[derive(Deserialize)]
struct LibraryManifest {
    schema_version: u32,
    libraries: Vec<LibraryMetadata>,
}

fn library_roots(app: &AppHandle) -> Vec<std::path::PathBuf> {
    let mut roots = Vec::new();

    // In packaged builds, bundled resources are authoritative. The process
    // working directory may contain an unrelated or outdated "libraries"
    // folder, which must never shadow the version shipped with the app.
    if let Ok(resources) = app.path().resource_dir() {
        roots.push(resources.join("libraries"));
    }

    // Development fallbacks: cargo/tauri may be launched from the project
    // root or from its Studio subdirectory.
    if let Ok(current) = std::env::current_dir() {
        roots.push(current.join("libraries"));
        if let Some(parent) = current.parent() {
            roots.push(parent.join("libraries"));
        }
    }

    roots
}

fn read_library_manifest(app: &AppHandle) -> Result<(Vec<LibraryMetadata>, std::path::PathBuf), String> {
    for root in library_roots(app) {
        let path = root.join("manifest.json");
        if !path.is_file() {
            continue;
        }
        let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        if metadata.len() > MAX_LIBRARY_MANIFEST_BYTES {
            return Err("Library manifest exceeds the 1 MB limit".into());
        }
        let raw = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let manifest: LibraryManifest = serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid libraries/manifest.json: {error}"))?;
        if manifest.schema_version != 1 {
            return Err(format!("Unsupported library manifest schema: {}", manifest.schema_version));
        }
        return Ok((manifest.libraries, root));
    }
    Err("Library manifest was not found. Expected libraries/manifest.json.".to_string())
}

fn validate_library_metadata(libraries: &[LibraryMetadata]) -> Result<(), String> {
    if libraries.len() > MAX_LIBRARIES {
        return Err(format!("Library manifest exceeds the {MAX_LIBRARIES} library limit"));
    }
    let mut names = std::collections::HashSet::new();
    for library in libraries {
        if library.name.is_empty()
            || library.name.len() > 64
            || !library.name.chars().all(|character| character.is_alphanumeric() || character == '_')
            || library.name.starts_with('_')
            || library.name.ends_with('_')
        {
            return Err(format!("Invalid library name in manifest: '{}'", library.name));
        }
        if !names.insert(library.name.as_str()) {
            return Err(format!("Duplicate library '{}' in manifest", library.name));
        }
        if library.version.is_empty() || library.version.len() > 32
            || library.api_version.is_empty() || library.api_version.len() > 32
            || library.description.len() > 1_024
            || library.dependencies.len() > 32
            || library.capabilities.len() > 64
            || library.capabilities.iter().any(|value| value.is_empty() || value.len() > 128)
            || !matches!(library.status.as_str(), "stable" | "experimental" | "deprecated")
        {
            return Err(format!("Library '{}' has invalid metadata or exceeds its metadata limits", library.name));
        }
        if library.targets.is_empty() || library.targets.len() > 2 {
            return Err(format!("Library '{}' must declare one or two supported targets", library.name));
        }
        let mut targets = std::collections::HashSet::new();
        if library.targets.iter().any(|target| {
            !matches!(target.as_str(), "web" | "desktop") || !targets.insert(target.as_str())
        }) {
            return Err(format!("Library '{}' declares an invalid or duplicate target", library.name));
        }
        let mut dependencies = std::collections::HashSet::new();
        if library.dependencies.iter().any(|dependency| !dependencies.insert(dependency.as_str())) {
            return Err(format!("Library '{}' declares a dependency more than once", library.name));
        }
        let entry = std::path::Path::new(&library.entry);
        if library.entry.len() > 128
            || entry.components().count() != 1
            || entry.extension().and_then(|ext| ext.to_str()) != Some("arq")
        {
            return Err(format!("Invalid entry path for library '{}'", library.name));
        }
    }
    for library in libraries {
        for dependency in &library.dependencies {
            let Some(dependency_library) = libraries.iter().find(|item| item.name == *dependency) else {
                return Err(format!("Library '{}' declares missing dependency '{}'", library.name, dependency));
            };
            if library.targets.iter().any(|target| target == "desktop")
                && !dependency_library.targets.iter().any(|target| target == "desktop")
            {
                return Err(format!(
                    "Desktop library '{}' depends on web-only library '{}'",
                    library.name, dependency
                ));
            }
        }
    }
    Ok(())
}

fn declared_library_dependencies(source: &str) -> Vec<String> {
    let mut dependencies = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("lib ") else {
            break;
        };
        dependencies.push(rest.trim().to_string());
    }
    dependencies
}

fn load_libraries(app: &AppHandle, source: &str) -> Result<HashMap<String, String>, String> {
    let requested = declared_library_dependencies(source);
    if requested.is_empty() {
        return Ok(HashMap::new());
    }
    let (metadata, root) = read_library_manifest(app)?;
    validate_library_metadata(&metadata)?;
    let by_name: HashMap<&str, &LibraryMetadata> = metadata.iter()
        .map(|library| (library.name.as_str(), library))
        .collect();
    for name in &requested {
        let library = by_name.get(name.as_str())
            .ok_or_else(|| format!("Library '{}' is not present in the manifest", name))?;
        if !library.targets.iter().any(|target| target == "desktop") {
            return Err(format!("Library '{}' is not available in Arqon Studio (desktop target)", name));
        }
    }

    let canonical_root = root.canonicalize().map_err(|error| error.to_string())?;
    let mut total_source_bytes = 0usize;
    let mut libraries = HashMap::new();
    for library in metadata.iter().filter(|library| library.targets.iter().any(|target| target == "desktop")) {
        let path = root.join(&library.entry);
        let canonical_path = path.canonicalize()
            .map_err(|error| format!("Could not resolve library '{}': {error}", library.name))?;
        if !canonical_path.starts_with(&canonical_root) {
            return Err(format!("Library '{}' entry resolves outside the library directory", library.name));
        }
        let file_metadata = std::fs::metadata(&canonical_path).map_err(|error| error.to_string())?;
        if file_metadata.len() > MAX_LIBRARY_SOURCE_BYTES as u64 {
            return Err(format!("Library '{}' source exceeds the 1 MB limit", library.name));
        }
        let library_source = std::fs::read_to_string(&canonical_path)
            .map_err(|error| format!("Could not read library '{}': {error}", library.name))?;
        total_source_bytes = total_source_bytes.saturating_add(library_source.len());
        if total_source_bytes > MAX_TOTAL_LIBRARY_BYTES {
            return Err("Loaded desktop libraries exceed the 16 MB total limit".into());
        }
        let mut declared = declared_library_dependencies(&library_source);
        let mut documented = library.dependencies.clone();
        declared.sort();
        documented.sort();
        if declared != documented {
            return Err(format!(
                "Dependency mismatch for library '{}': manifest declares {:?}, source declares {:?}",
                library.name, documented, declared
            ));
        }
        libraries.insert(library.name.clone(), library_source);
    }
    Ok(libraries)
}

#[tauri::command]
fn list_libraries(app: AppHandle) -> Result<Vec<LibraryMetadata>, String> {
    let (metadata, _) = read_library_manifest(&app)?;
    validate_library_metadata(&metadata)?;
    Ok(metadata)
}

#[tauri::command]
async fn run_arqon(
    app: AppHandle,
    state: State<'_, StudioState>,
    source: String,
) -> Result<String, String> {
    if source.len() > MAX_PROGRAM_BYTES {
        return Err("Arqon program exceeds the 1 MiB source limit".into());
    }
    let libraries = load_libraries(&app, &source)?;
    let pending_inputs = Arc::clone(&state.pending_inputs);
    let cleanup_pending_inputs = Arc::clone(&pending_inputs);
    let graphics_state = app.state::<GraphicsState>().inner().clone();
    let output_app = app.clone();
    let run_id = NEXT_RUN_ID.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1))
        .map_err(|_| "Arqon Studio run ID space is exhausted".to_string())?
        .to_string();
    {
        let mut active = state.active_runs.lock().map_err(|_| "Run state is unavailable".to_string())?;
        if active.len() >= MAX_ACTIVE_RUNS {
            return Err("At most 8 Arqon programs may run at once".into());
        }
        active.insert(run_id.clone());
    }
    let active_runs_for_task = Arc::clone(&state.active_runs);
    let active_runs_cleanup = Arc::clone(&state.active_runs);
    let cleanup_run_id = run_id.clone();

    let task_result = tauri::async_runtime::spawn_blocking(move || {
        let _run_guard = RunGuard {
            run_id: run_id.clone(),
            active_runs: active_runs_for_task,
            pending_inputs: Arc::clone(&pending_inputs),
            graphics_state: graphics_state.clone(),
        };
        let result = arqon_engine::run_with_libraries(
            &source,
            &libraries,
            |prompt| {
            let (reply_tx, reply_rx) = mpsc::channel::<String>();

            pending_inputs
                .lock()
                .map_err(|_| "Input state is unavailable".to_string())?
                .insert(run_id.clone(), reply_tx);

            if let Err(error) = app.emit(
                "arqon-input-request",
                InputRequest {
                    run_id: run_id.clone(),
                    prompt: prompt.to_string(),
                },
            ) {
                if let Ok(mut pending) = pending_inputs.lock() { pending.remove(&run_id); }
                return Err(error.to_string());
            }

            match reply_rx.recv_timeout(INPUT_WAIT_TIMEOUT) {
                Ok(value) if value.len() <= MAX_INPUT_BYTES => Ok(value),
                Ok(_) => Err("Program input exceeds the 16 MiB limit".into()),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Ok(mut pending) = pending_inputs.lock() { pending.remove(&run_id); }
                    Err("Program input request timed out after 30 minutes".to_string())
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if let Ok(mut pending) = pending_inputs.lock() { pending.remove(&run_id); }
                    Err("Input request was interrupted".to_string())
                }
            }
            },
            |text| {
                if route_graphics_output(&output_app, &graphics_state, &run_id, text) {
                    return;
                }
                let _ = output_app.emit(
                    "arqon-output",
                    OutputChunk {
                        run_id: run_id.clone(),
                        text: text.to_string(),
                    },
                );
            },
        );
        result.map_err(|error| error.to_string())
    })
    .await;
    if let Ok(mut active) = active_runs_cleanup.lock() { active.remove(&cleanup_run_id); }
    if let Ok(mut pending) = cleanup_pending_inputs.lock() { pending.remove(&cleanup_run_id); }
    task_result.map_err(|error| error.to_string())?
}

#[tauri::command]
fn submit_input(
    state: State<'_, StudioState>,
    run_id: String,
    value: String,
) -> Result<(), String> {
    if value.len() > MAX_INPUT_BYTES {
        return Err("Program input exceeds the 16 MiB limit".into());
    }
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

    let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_INPUT_BYTES as u64 {
        return Err("Opened text file exceeds the 16 MiB limit".into());
    }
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

    if content.len() > MAX_INPUT_BYTES {
        return Err("Saved text exceeds the 16 MiB limit".into());
    }
    std::fs::write(path, content).map_err(|error| error.to_string())?;
    Ok(true)
}

fn main() {
    tauri::Builder::default()
        .manage(StudioState::default())
        .manage(GraphicsState::default())
        .invoke_handler(tauri::generate_handler![
            run_arqon,
            graphics_get_frame,
            list_libraries,
            submit_input,
            open_file,
            save_file
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Arqon Studio");
}


#[cfg(test)]
mod graphics_protocol_tests {
    use super::*;

    #[test]
    fn graphics_parser_preserves_delimiters_in_window_titles_and_text() {
        let window = parse_graphics_command("@ARQON_GFX|window|Level | Chapter 1|960|540").unwrap();
        assert_eq!(window.0, "window");
        assert_eq!(window.1, vec!["Level | Chapter 1", "960", "540"]);

        let text = parse_graphics_command("@ARQON_GFX|text|10|20|18|#ffffff|A | B").unwrap();
        assert_eq!(text.0, "text");
        assert_eq!(text.1, vec!["10", "20", "18", "#ffffff", "A | B"]);

        let gradient = parse_graphics_command("@ARQON_GFX|gradient_rect|0|0|800|600|#101820|#304050").unwrap();
        assert_eq!(gradient.1.len(), 6);
        assert_eq!(gradient.1[5], "#304050");
        let quadratic = parse_graphics_command("@ARQON_GFX|quadratic|10|20|80|100|160|20|3|#ffffff").unwrap();
        assert_eq!(quadratic.1.len(), 8);
        let bezier = parse_graphics_command("@ARQON_GFX|bezier|10|100|80|0|160|200|240|100|4|#ffaa55").unwrap();
        assert_eq!(bezier.1.len(), 10);
        let animated = parse_graphics_command("@ARQON_GFX|animated_sprite|32|32|6|12|100|100|128|128|https://example.test/sheet.png").unwrap();
        assert_eq!(animated.1.len(), 9);
        assert_eq!(animated.1[8], "https://example.test/sheet.png");

        let align = parse_graphics_command("@ARQON_GFX|text_align|center").unwrap();
        assert_eq!(align.1, vec!["center"]);
        let sprite = parse_graphics_command("@ARQON_GFX|sprite|0|0|32|32|100|100|64|64|https://example.test/a|b.png").unwrap();
        assert_eq!(sprite.1.len(), 9);
        assert_eq!(sprite.1[8], "https://example.test/a|b.png");

        for command in [
            "@ARQON_GFX|rect_outline|1|2|3|4|2|white",
            "@ARQON_GFX|round_rect|1|2|3|4|5|white",
            "@ARQON_GFX|round_rect_outline|1|2|3|4|5|2|white",
            "@ARQON_GFX|clip_round_rect|1|2|3|4|5",
            "@ARQON_GFX|backdrop_blur|1|2|30|40|12|8",
            "@ARQON_GFX|glass_panel|1|2|30|40|12|8|rgba(255,255,255,0.12)|0.3|rgba(255,255,255,0.4)|1",
            "@ARQON_GFX|circle_outline|1|2|3|4|white",
            "@ARQON_GFX|ellipse|1|2|3|4|white",
            "@ARQON_GFX|ellipse_outline|1|2|3|4|5|white",
            "@ARQON_GFX|triangle|1|2|3|4|5|6|white",
            "@ARQON_GFX|arc|1|2|3|0|90|4|white",
            "@ARQON_GFX|font|sans-serif|bold",
            "@ARQON_GFX|shadow|black|8|2|3",
            "@ARQON_GFX|translate|1|2",
            "@ARQON_GFX|rotate|15",
            "@ARQON_GFX|scale|2|2",
            "@ARQON_GFX|camera|0|0|1",
            "@ARQON_GFX|clip_rect|0|0|10|10",
            "@ARQON_GFX|image|1|2|3|4|https://example.test/image.png",
        ] {
            assert!(parse_graphics_command(command).is_some(), "command was rejected: {command}");
        }
    }

    #[test]
    fn graphics_geometry_commands_preserve_every_argument_in_order() {
        let cases: [(&str, &[&str]); 12] = [
            ("@ARQON_GFX|rect|10|20|30|40|#123456", &["10", "20", "30", "40", "#123456"]),
            ("@ARQON_GFX|rect_outline|10|20|30|40|2|#123456", &["10", "20", "30", "40", "2", "#123456"]),
            ("@ARQON_GFX|round_rect|10|20|30|40|6|#123456", &["10", "20", "30", "40", "6", "#123456"]),
            ("@ARQON_GFX|round_rect_outline|10|20|30|40|6|2|#123456", &["10", "20", "30", "40", "6", "2", "#123456"]),
            ("@ARQON_GFX|circle|50|60|12|#123456", &["50", "60", "12", "#123456"]),
            ("@ARQON_GFX|circle_outline|50|60|12|3|#123456", &["50", "60", "12", "3", "#123456"]),
            ("@ARQON_GFX|ellipse|50|60|20|10|#123456", &["50", "60", "20", "10", "#123456"]),
            ("@ARQON_GFX|ellipse_outline|50|60|20|10|3|#123456", &["50", "60", "20", "10", "3", "#123456"]),
            ("@ARQON_GFX|triangle|10|20|30|40|50|60|#123456", &["10", "20", "30", "40", "50", "60", "#123456"]),
            ("@ARQON_GFX|arc|50|60|20|15|270|3|#123456", &["50", "60", "20", "15", "270", "3", "#123456"]),
            ("@ARQON_GFX|line|10|20|30|40|4|#123456", &["10", "20", "30", "40", "4", "#123456"]),
            ("@ARQON_GFX|quadratic|10|20|30|40|50|60|4|#123456", &["10", "20", "30", "40", "50", "60", "4", "#123456"]),
        ];

        for (raw, expected) in cases {
            let (kind, args) = parse_graphics_command(raw).expect("geometry command should parse");
            assert_eq!(args, expected.iter().map(|value| value.to_string()).collect::<Vec<_>>(), "wrong arguments for {kind}");
        }

        let (kind, args) = parse_graphics_command("@ARQON_GFX|bezier|10|20|30|40|50|60|70|80|4|#123456").unwrap();
        assert_eq!(kind, "bezier");
        assert_eq!(args, vec!["10", "20", "30", "40", "50", "60", "70", "80", "4", "#123456"].into_iter().map(str::to_string).collect::<Vec<_>>());
    }

    #[test]
    fn graphics_text_commands_preserve_font_and_alignment_arguments() {
        let (kind, args) = parse_graphics_command("@ARQON_GFX|text|24|48|22|#eeeeee|A | B | C").unwrap();
        assert_eq!(kind, "text");
        assert_eq!(args, vec!["24", "48", "22", "#eeeeee", "A | B | C"].into_iter().map(str::to_string).collect::<Vec<_>>());

        let (kind, args) = parse_graphics_command("@ARQON_GFX|font|Arial Black, sans-serif|700").unwrap();
        assert_eq!(kind, "font");
        assert_eq!(args, vec!["Arial Black, sans-serif", "700"].into_iter().map(str::to_string).collect::<Vec<_>>());

        let (kind, args) = parse_graphics_command("@ARQON_GFX|text_align|right").unwrap();
        assert_eq!(kind, "text_align");
        assert_eq!(args, vec!["right".to_string()]);

        for raw in [
            "@ARQON_GFX|text|24|48|22|#eeeeee",
            "@ARQON_GFX|font|Arial Black",
            "@ARQON_GFX|text_align",
        ] {
            assert!(parse_graphics_command(raw).is_none(), "incomplete text command was accepted: {raw}");
        }
    }

    #[test]
    fn graphics_transform_and_state_commands_preserve_arguments() {
        let cases: [(&str, &[&str]); 10] = [
            ("@ARQON_GFX|translate|12.5|-8", &["12.5", "-8"]),
            ("@ARQON_GFX|rotate|45", &["45"]),
            ("@ARQON_GFX|scale|2|0.5", &["2", "0.5"]),
            ("@ARQON_GFX|camera|100|200|1.5", &["100", "200", "1.5"]),
            ("@ARQON_GFX|clip_rect|10|20|300|200", &["10", "20", "300", "200"]),
            ("@ARQON_GFX|shadow|#000000|12|3|-2", &["#000000", "12", "3", "-2"]),
            ("@ARQON_GFX|alpha|0.45", &["0.45"]),
            ("@ARQON_GFX|clip_round_rect|10|20|300|200|18", &["10", "20", "300", "200", "18"]),
            ("@ARQON_GFX|backdrop_blur|10|20|300|200|18|14", &["10", "20", "300", "200", "18", "14"]),
            ("@ARQON_GFX|glass_panel|10|20|300|200|18|14|rgba(255,255,255,0.12)|0.3|rgba(255,255,255,0.4)|1", &["10", "20", "300", "200", "18", "14", "rgba(255,255,255,0.12)", "0.3", "rgba(255,255,255,0.4)", "1"]),
        ];

        for (raw, expected) in cases {
            let (kind, args) = parse_graphics_command(raw).expect("transform/effect command should parse");
            assert_eq!(args, expected.iter().map(|value| value.to_string()).collect::<Vec<_>>(), "wrong arguments for {kind}");
        }

        for raw in [
            "@ARQON_GFX|push_state",
            "@ARQON_GFX|pop_state",
            "@ARQON_GFX|reset_transform",
            "@ARQON_GFX|present",
        ] {
            let (_, args) = parse_graphics_command(raw).expect("state command should parse");
            assert!(args.is_empty(), "state command unexpectedly has arguments: {raw}");
        }
    }

    #[test]
    fn graphics_parser_rejects_incomplete_geometry_commands() {
        for raw in [
            "@ARQON_GFX|rect|10|20|30|40",
            "@ARQON_GFX|arc|50|60|20|15|270|3",
            "@ARQON_GFX|line|10|20|30|40|4",
            "@ARQON_GFX|quadratic|10|20|30|40|50|60|4",
            "@ARQON_GFX|bezier|10|20|30|40|50|60|70|80|4",
        ] {
            assert!(parse_graphics_command(raw).is_none(), "incomplete command was accepted: {raw}");
        }
    }
}


#[cfg(test)]
mod studio_validation_tests {
    use super::*;

    fn library(name: &str, entry: &str, targets: &[&str], dependencies: &[&str]) -> LibraryMetadata {
        LibraryMetadata {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            api_version: "1".to_string(),
            entry: entry.to_string(),
            description: "test library".to_string(),
            dependencies: dependencies.iter().map(|value| value.to_string()).collect(),
            targets: targets.iter().map(|value| value.to_string()).collect(),
            status: "stable".to_string(),
            capabilities: vec!["test".to_string()],
        }
    }

    #[test]
    fn graphics_window_parser_preserves_pipe_characters_in_titles() {
        let (kind, args) = parse_graphics_command("@ARQON_GFX|window|My|Game|640|480").unwrap();
        assert_eq!(kind, "window");
        assert_eq!(args, vec!["My|Game", "640", "480"]);
    }

    #[test]
    fn graphics_parser_rejects_unknown_and_incomplete_commands() {
        assert!(parse_graphics_command("@ARQON_GFX|unknown|1").is_none());
        assert!(parse_graphics_command("@ARQON_GFX|rect|1|2").is_none());
    }

    #[test]
    fn graphics_parser_preserves_the_final_text_argument() {
        let (kind, args) = parse_graphics_command("@ARQON_GFX|text|1|2|hello|14|white|world").unwrap();
        assert_eq!(kind, "text");
        assert_eq!(args, vec!["1", "2", "hello", "14", "white|world"]);
    }

    #[test]
    fn library_manifest_rejects_path_traversal_and_unknown_targets() {
        assert!(validate_library_metadata(&[library("graphics", "../outside.arq", &["desktop"], &[])]).is_err());
        assert!(validate_library_metadata(&[library("graphics", "graphics.arq", &["mobile"], &[])]).is_err());
    }

    #[test]
    fn desktop_libraries_cannot_depend_on_web_only_libraries() {
        let desktop = library("desktop", "desktop.arq", &["desktop"], &["webonly"]);
        let web_only = library("webonly", "webonly.arq", &["web"], &[]);
        assert!(validate_library_metadata(&[desktop, web_only]).is_err());
    }

    #[test]
    fn game_can_depend_on_graphics_without_making_graphics_mandatory() {
        let graphics = library("graphics", "graphics.arq", &["web", "desktop"], &[]);
        let game = library("game", "game.arq", &["web"], &["graphics"]);
        assert!(validate_library_metadata(&[graphics, game]).is_ok());
    }
}
