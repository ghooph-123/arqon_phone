# Arqon Library System

**Status:** first-generation manifest-backed loader; dependency resolution, host-provided native functions, browser Game integration, and Web/Desktop Graphics integration are implemented.

**Core compatibility:** Core v1.1 syntax and semantics are defined by `ARQON_SPEC.md`. The `lib` directive and native host callbacks are embedding/runtime facilities; they do not add built-ins to the language core.

## 1. Program syntax

Libraries are connected at the beginning of a program:

```arqon
lib graphics

call g_window("My scene", 800, 600)
call g_clear("#202020")
call g_rect(100, 100, 240, 120, "#ffffff")
call g_present()
```

Rules:

- Use exactly `lib name`; omit the `.arq` extension.
- Directives must precede executable statements.
- Blank lines and `//` comments may appear among directives.
- A library may be connected only once directly in a program.
- Missing libraries, invalid names, duplicate directives, dependency cycles, and missing dependencies produce `Library Error`.
- Library functions use ordinary Arqon syntax and the existing Engine.
- Library functions share the program's global function namespace. Duplicate function names are rejected; namespaces and aliases are not implemented.

## 2. Package layout and manifest

The canonical catalogue is:

```text
libraries/
  manifest.json
  graphics.arq
  game.arq
```

The manifest schema version is independent of each package's version. Every package entry declares:

| Field | Meaning |
|---|---|
| `name` | Identifier used by `lib` |
| `version` | Package release version |
| `api_version` | Public API compatibility version |
| `entry` | One source file inside `libraries/` |
| `description` | Catalogue description |
| `dependencies` | Required package dependencies |
| `targets` | Supported hosts |
| `status` | Maturity label |
| `capabilities` | Machine-readable feature tags |

Package names and entry paths are validated by the host. Entry paths must be a single `.arq` filename; directory traversal is rejected.

## 3. Dependency resolution

A library may declare dependencies at the beginning of its own source with `lib dependency`. Dependencies are resolved depth-first and loaded before the library that requires them. A package already loaded through another dependency is reused once. Cycles and repeated dependency declarations within one package are rejected.

The manifest `dependencies` list documents and validates required package relationships. Source-level directives determine Engine load order; keep both representations consistent.

## 4. Published packages

### `graphics` — v1.1.0, API 1, stable

Targets: Web and Desktop.

Graphics provides renderer-neutral Arqon wrappers for 2D drawing: windows/frames, shapes, paths, text, gradients, transforms, camera, clipping, state, images, sprites, animation, blur, and glass-panel effects. The public command reference and argument order are documented in `libraries/GRAPHICS.md`.

Graphics is a 2D presentation library. It does not own Game simulation state, 3D rendering, audio, or a general-purpose game loop.

### `game` — v0.7.0, API 1, experimental

Target: Web.

Game provides a genre-neutral game API authored in Arqon and connected to the browser host. Its public surface includes:

- Scene creation, activation, removal, and scene counts.
- Session start, pause, resume, stop, stepping, frame, and elapsed-time queries.
- Entity creation/removal, active state, tags, 3D transforms, and generic components.
- Named input contexts, button/axis bindings, and action queries.
- Versioned snapshot encode/restore.
- Renderer-neutral 2D entity primitives and scene render extraction.
- Camera, collision, inventory, item-definition, object, event, and interaction helpers authored in Arqon.

Game's manifest dependency list is empty. A logic-only program can use `lib game` without importing Graphics. If the program calls Game's drawing facade, import Graphics first:

```arqon
lib graphics
lib game
```

The generic Rust runtime is in `arqon_game`; the browser host bridge is in `arqon_web`. Game is marked experimental because the browser host is frame-stepped and does not provide a native desktop game window, a complete rigid-body solver, or an autonomous Studio game loop.

## 5. Native host functions

A host may expose native functions to a library-backed program. Native functions belong to the embedding application; they are not language-level built-ins and do not change Core syntax.

The canonical Engine APIs are:

- `run_with_libraries_and_native_functions(source, libraries, input, on_output, native_function)`
- `run_with_replay_and_libraries_and_native_functions(source, libraries, inputs, seed, native_function)`

The callback receives a function name and evaluated argument values. It returns `None` when the host does not handle the name, or `Some(Result<Value, String>)` when it does. Host errors are surfaced as controlled runtime errors.

The browser Game bridge registers the `native_game_runtime_*` and `native_game_input_*` operations used by `libraries/game.arq`. Browser replay is deterministic for a fixed seed and previously supplied input list; at most 64 input prompts are supported in one replay run.

Older Engine entry points such as `run`, `run_with_input`, `run_with_io`, and `run_with_replay` remain available. Programs without `lib` directives continue to run through those APIs.

## 6. Hosts

### Desktop Studio

Desktop Studio validates the package catalogue and loads registered source files from bundled resources or the development `libraries/` directory. The library panel lists packages supported by that build. Graphics targets Desktop and Web. Game currently targets Web only.

### Web Studio

The browser build embeds the manifest and registered library sources into the WebAssembly package. The library panel lists the packages included in that build. Adding a source file to the repository does not publish it automatically: the manifest, host registry, and build workflow must include it.

### Native Engine

Native hosts explicitly provide library source text and may optionally register native functions through the APIs above. The Engine does not download or execute arbitrary package URLs.

## 7. Runtime safety limits

Important limits enforced by the current implementation include:

| Area | Limit |
|---|---:|
| Source file/program size | 1,000,000 bytes |
| Source lines | 100,000 |
| Connected libraries per program | 128 |
| Library dependency depth | 64 |
| One Engine text value | 16 MiB |
| One list | 10,000 items and 16 MiB estimated size |
| Browser replay input prompts | 64 |
| Scenes in one manager | 4,096 |
| Entities across one scene manager | 1,000,000 |
| Systems in one scheduler | 4,096 |
| Input contexts | 4,096 |
| Input bindings across contexts | 65,536 |
| Runtime events | 65,536 events and 16 MiB aggregate payload |
| One runtime event payload | 1 MiB |
| Encoded Game snapshot | 16 MiB |
| Collision colliders per frame | 1,414 |
| Collision candidate pairs per frame | 1,000,000 |
| Rendered Graphics command stream | 16 MiB |

These are implementation safety budgets, not promises of a target performance level. A host should still impose its own execution, memory, and UI responsiveness limits.

## 8. Current limits and non-goals

Not implemented:

- Online package downloads, public package hosting, or automatic updates.
- Semantic version ranges or automatic version selection.
- Cryptographic package signing or sandboxed third-party library permissions.
- Isolated namespaces, aliases, or independent module scopes.
- Native desktop Game host, native game windows, or a GPU-backed 3D renderer.
- Full rigid-body/constraint physics or continuous collision detection.
- Autonomous fixed-step Game loop and device-input configuration UI in Studio.
- Async scene streaming/transitions, general asset management, and audio.

Library code runs with the same permissions and runtime limits as the calling Arqon program. Only include library sources that you trust.
