# Arqon Library System

**Status:** usable first-generation loader; catalogue and dependency support are implemented.
**Core compatibility:** Arqon Core v1.0 remains frozen. The `lib` directive belongs to the host/library layer and is not added to the frozen Core grammar.

## 1. Program syntax

A library is connected at the beginning of a program:

```arqon
lib graphics

call g_window("My first scene", 800, 600)
call g_clear("#202020")
call g_rect(100, 100, 240, 120, "#ffffff")
call g_present()
```

Rules:

- The form is exactly `lib name`; omit the `.arq` extension.
- Directives must be before the first executable statement.
- Blank lines and `//` comments may appear among directives.
- A library can be connected only once directly in one program.
- A missing library, invalid name, duplicate directive, dependency cycle, or missing dependency is a `Library Error`.
- Library functions use ordinary Arqon syntax and the existing Engine.
- Library functions share the program's global function namespace. Duplicate function names are errors; there are no namespaces or aliases yet.

## 2. Library package layout

The canonical registry is:

```text
libraries/
  manifest.json
  graphics.arq
  game.arq
```

`manifest.json` is the package catalogue. Its schema version is separate from individual library versions.

Each entry contains:

| Field | Meaning |
|---|---|
| `name` | Identifier used after `lib`; also the package key |
| `version` | Library release version |
| `api_version` | Compatibility version of the public API |
| `entry` | Single `.arq` source file within `libraries/` |
| `description` | Short catalogue description |
| `dependencies` | Other library names required by this package |
| `targets` | Supported hosts, currently `web` and/or `desktop` |
| `status` | Maturity label, e.g. `experimental` |
| `capabilities` | Machine-readable feature tags |

Package names and entry paths are validated by Studio. Entry paths must be a single filename ending in `.arq`; directory traversal is not accepted.

## 3. Dependencies and load order

A library declares dependencies at the beginning of its own `.arq` file using the same directive:

```arqon
lib base
// Functions in this library may now call functions from base.
fn helper(value): {
    ret call base_helper(value)
}
```

The loader resolves dependencies depth-first, before the library that needs them. A dependency already loaded through another package is reused once. Circular dependencies and repeated dependency declarations within one package are rejected.

The manifest's `dependencies` list documents and validates package relationships. The source-level `lib dependency` directive controls Engine load order; keep the two lists consistent. Libraries that are intentionally independent must not declare an implicit dependency merely because they can call each other's functions when both are imported.

## 4. Current packages

### `graphics` — v0.1.0, API 1

The basic 2D drawing API currently provides:

- `g_window(title, width, height)` — set logical scene dimensions.
- `g_clear(color)` — clear the back buffer.
- `g_rect(x, y, width, height, color)` — filled rectangle.
- `g_circle(x, y, radius, color)` — filled circle.
- `g_line(x1, y1, x2, y2, width, color)` — line.
- `g_text(x, y, size, color, value)` — text.
- `g_present()` — copy the completed back buffer to the visible canvas.

The Web host uses an off-screen buffer, so drawing commands become visible when `g_present()` is called. The current API is an experimental primitive renderer; image assets, sprite sheets, audio, and a general animation/timing API are not implemented yet. The `graphics` package has no dependency on `game`.

### `game` — v0.7.0, API 1

The experimental `game` package is independent of `graphics` at import time. Import both explicitly when using the Game drawing facade (`lib graphics` followed by `lib game`). The Game package exposes:

- `game_window(title, width, height)`
- `game_frame_clear(color)`
- `game_draw_rect(x, y, width, height, color)`
- `game_draw_circle(x, y, radius, color)`
- `game_draw_line(x1, y1, x2, y2, width, color)`
- `game_draw_text(x, y, size, color, value)`
- `game_frame_present()`

It contains no prebuilt player, world, blocks, collectibles, enemies, inventory entries, or gameplay actions. Developers define all game state, content, and rules themselves. The generic Rust Game runtime is still being connected to the Arqon-authored library API.

## 5. Error locations

The Engine preserves original source line numbers after removing `lib` directives and inserting library source. Runtime or syntax errors originating inside a library identify that library and its own line number.

## 6. Hosts

### Desktop Studio

Desktop Studio reads `libraries/manifest.json`, validates the catalogue, and loads the registered `.arq` sources from the library resource directory (or the development `libraries/` directory). The **Библиотеки** panel lists available packages and inserts the appropriate `lib name` directive. Current graphics/game packages target the Web host; desktop graphics rendering is not implemented yet.

### Web Studio

The browser build embeds the registry metadata and registered source files into the WebAssembly package. The current published packages are `graphics` and `game`. The **Библиотеки** panel lists the packages available in that published build. Adding a package to the repository does not make it available in the web build until the registry and build workflow include it.

### Native Engine API

Hosts provide library source text to:

- `run_with_libraries(source, libraries, input, on_output)`
- `run_with_replay_and_libraries(source, libraries, inputs, seed)`

The older `run`, `run_with_input`, `run_with_io`, and `run_with_replay` APIs remain available. Programs without `lib` directives continue to run through those APIs unchanged.

## 7. Current limits

Implemented:
- explicit `lib name` directives;
- manifest-backed package catalogue;
- host-provided library registries;
- transitive dependencies and deterministic dependency-first loading;
- duplicate, missing, invalid-name, and cyclic-dependency errors;
- original source line mapping;
- desktop and browser catalogue views.

Not implemented:
- online package downloads or a public package server;
- semantic version ranges and automatic version selection;
- cryptographic package signing;
- isolated namespaces;
- automatic library updates;
- arbitrary third-party library installation from the web.

Library code currently runs with the same permissions and runtime limits as the calling Arqon program. Only install libraries from sources you trust.
