# Arqon Library System

**Current status — 18 December 2026**

The library loader is implemented in the Core Engine and used by the WebAssembly host and Desktop Studio. The `lib` directive is a source preprocessor directive: it is resolved before normal Arqon parsing and is not a runtime statement.

## Current catalogue

| Library | Library version | Status | Targets | Purpose |
|---|---:|---|---|---|
| `graphics` | 1.1.0 | Stable | Web, Desktop | Renderer-neutral 2D drawing commands |
| `game` | 0.7.0 | Experimental | Web | Generic game-session API backed by the Game runtime |

The Game Rust crate has its own crate version (0.1.0). That is separate from the public Arqon library version (0.7.0).

## Import rules

Library directives must appear at the beginning of a program, before executable statements. Blank lines and comments may precede them.

```arqon
lib graphics
lib game

say("Game runtime loaded")
```

For logic-only Game programs, import only `game`. Graphics is optional. If a Game program uses drawing functions, import `graphics` before `game`.

The loader resolves dependencies before execution, removes directive lines from the executable source, and preserves source-line origins so errors in library code can be mapped back to the original library.

## Manifest

The catalogue is defined by `libraries/manifest.json`. Each entry declares:

- `name`: unique library identifier.
- `version`: library release version.
- `api_version`: compatible Core API version.
- `status`: `stable`, `experimental`, or `deprecated`.
- `entry`: one Arqon `.arq` source file in the library directory.
- `dependencies`: other library names required by the source.
- `targets`: `web` and/or `desktop`.
- `capabilities` and `description`: catalogue metadata.

The manifest and source must agree on declared dependencies. Missing dependencies, duplicate names, invalid targets, unsupported target dependencies, invalid entry paths, and dependency cycles are rejected.

## Resolution and safety limits

The Engine enforces these limits while resolving libraries:

- Maximum 256 connected libraries.
- Maximum dependency depth 64.
- Maximum combined connected-library source size 1,000,000 bytes.
- Maximum expanded program source size 1,000,000 bytes.

Desktop Studio additionally validates the manifest, limits it to 128 entries, limits each library source to 1 MB, limits all loaded desktop library files to 16 MB, and resolves entry paths inside the library directory before reading them.

## Host integration

The Engine exposes library-aware execution APIs. Hosts supply a map of library names to source strings. The Web host supplies the Game native functions; Desktop Studio loads only libraries whose manifest includes the `desktop` target.

Consequently, `game` is intentionally unavailable in Desktop Studio at this stage. The browser editor is the supported host for the current Game library.

## Current limitations

- There is no remote package registry or package installer.
- There is no cryptographic package signing or publisher identity system.
- There are no semantic-version dependency ranges or automatic upgrade resolver.
- There are no namespaces or alias imports.
- The Game library remains experimental and Web-only.
- A library that needs host-native behavior must be implemented by a host that registers the corresponding native functions.

The canonical manifest and source files are in `libraries/`. This document describes the current implementation; older handoff notes elsewhere in the archive are historical.
