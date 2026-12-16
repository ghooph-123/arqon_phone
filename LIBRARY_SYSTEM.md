# Arqon Library System

**Status:** first implementation  
**Core compatibility:** Arqon Core v1.0 remains frozen and unchanged.

## Connecting a library

A program connects a library with a top-level directive:

```arqon
lib graphics

call g_window("My first scene", 800, 600)
call g_clear("#202020")
call g_rect(100, 100, 240, 120, "#ffffff")
call g_present()
```

The directive uses the library name without the `.arq` extension. The loader resolves `graphics` to `graphics.arq`.

## Resolution rules

- Library directives must appear before the program's first executable statement. Blank lines and `//` comments may appear between directives.
- Multiple different libraries may be connected by writing one `lib name` directive per line.
- A library is loaded once per program. Repeating the same name is a `Library Error`.
- A missing library is a `Library Error`; it is not silently ignored.
- Library source is parsed by the regular Arqon Engine. Library functions use the same language syntax and runtime as user functions.
- Library functions are available to the program after the library declarations are loaded.
- Function-name collisions are reported by the normal duplicate-function check.
- Library code does not add new keywords or change Core v1.0 semantics.

## Library locations

- **Arqon Studio desktop:** `libraries/<name>.arq` in the application resource folder or current working directory.
- **Arqon Studio Web:** libraries are registered by the web runtime and supplied to the same Engine library resolver. The first registered library is `graphics`.

## Engine API

Native hosts provide a map of library names to source text:

- `run_with_libraries(source, libraries, input, on_output)`
- `run_with_replay_and_libraries(source, libraries, inputs, seed)`

The existing `run`, `run_with_input`, `run_with_io`, and `run_with_replay` APIs remain available and continue to run programs that do not connect external libraries.

## Current limitation

The first version uses host-provided library registries. It does not yet include a package manager, online library catalogue, version constraints, dependency resolution, or automatic download of third-party libraries. Those are separate future features.
