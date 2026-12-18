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
| `status` | Maturity label, such as `experimental` or `stable` |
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

The manifest's `dependencies` list documents and validates package relationships. The source-level `lib dependency` directive controls Engine load order; keep the two lists consistent.

## 4. Current packages

### `graphics` — v1.1.0, API 1, stable

The cross-platform 2D drawing API provides 36 commands across both Web and Desktop renderers:

- Scene and frame: `g_window`, `g_clear`, `g_present`.
- Shapes and paths: `g_rect`, `g_rect_outline`, `g_round_rect`, `g_circle`, `g_circle_outline`, `g_ellipse`, `g_ellipse_outline`, `g_triangle`, `g_arc`, `g_line`, `g_quadratic`, `g_bezier`, `g_gradient_rect`.
- Text: `g_text`, `g_text_align`, `g_font`.
- State and effects: `g_alpha`, `g_shadow`, `g_push_state`, `g_pop_state`, `g_clip_rect`, `g_clip_round_rect`, `g_backdrop_blur`, `g_glass_panel`.
- Rounded surfaces: `g_round_rect_outline`.
- Transforms and camera: `g_translate`, `g_rotate`, `g_scale`, `g_reset_transform`, `g_camera`.
- Images and animation: `g_image`, `g_sprite`, `g_animated_sprite`.

Both renderers use logical-pixel coordinates and high-density canvas backing stores. Images load asynchronously and are cached by URL. Sprite sheets support row-major frame animation; an animated sprite is continuously redrawn after it is included in a presented frame. The full API and argument order are documented in `libraries/GRAPHICS.md`.

Audio and a general-purpose animation/timing API are not part of Graphics 1.1.0.

### `game` — v0.1.0, API 1

The experimental `game` package depends on `graphics`. Its current scene-description functions are:

- `g_touch_world(title, width, height, collectibles)`
- `g_touch_player(x, y)`
- `g_touch_wall(x, y, width, height)`
- `g_touch_crystal(x, y)`
- `g_touch_exit(x, y)`
- `g_touch_start()`

Example:

```arqon
lib game

call g_touch_world("Forest", 800, 600, 8)
call g_touch_player(68, 300)
call g_touch_exit(735, 535)
call g_touch_start()
```

This package currently describes a scene for the Web Game Runtime; it is not yet a general entity/component API.

## 5. Error locations

The Engine preserves original source line numbers after removing `lib` directives and inserting library source. Runtime or syntax errors originating inside a library identify that library and its own line number.

## 6. Hosts

### Desktop Studio

Desktop Studio reads `libraries/manifest.json`, validates the catalogue, and loads the registered `.arq` sources from the library resource directory (or the development `libraries/` directory). The **Библиотеки** panel lists available packages and inserts the appropriate `lib name` directive. The `graphics` package targets both Web and Desktop. Desktop Studio opens a dedicated graphics window and uses the same ordered command protocol as the browser renderer.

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
