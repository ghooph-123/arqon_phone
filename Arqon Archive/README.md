# Arqon — canonical source directory

This directory contains the maintained source crates, libraries, examples, specifications, and editor assets for the Arqon project. It is named `Arqon Archive` for historical reasons; it is **not** a frozen copy of the current project.

**Current baseline:** Core Engine 1.1.0; Graphics 1.1.0 (stable); Game 0.7.0 (experimental, Web target). The current source tree is maintained on the repository's `main` branch after reviewed changes are merged.

## Source of truth

- `arqon_engine/src/lib.rs` — canonical Core Engine.
- `arqon_game/src/` — generic Game runtime foundation.
- `arqon_web/src/lib.rs` — WebAssembly host and Game bridge.
- `arqon_studio/src/` — desktop Studio host.
- `libraries/manifest.json` and `libraries/*.arq` — library catalogue and Arqon-authored APIs.
- `ARQON_SPEC.md` — normative language specification.
- `examples/` — maintained language and capability examples.

`Arqon_Phone_Starter.zip` is a bootstrap template consumed by CI. It is not the authoritative source for Engine, Game, Web host, or libraries; the workflow synchronizes those from the maintained source files.

## Active automation

GitHub Actions workflows are maintained in the repository-root `.github/workflows/` directory. The nested `.github/workflows/` directory in this folder is historical and is not used by GitHub Actions.

- `build.yml` tests the triggering commit, builds the WebAssembly runtime, runs browser smoke tests, prepares the site, and deploys GitHub Pages only from `main`.
- `engine-windows.yml` checks native Windows Engine, Game Runtime, foundation example, and Studio integration.

Both workflows run on pushes and pull requests that touch the project tree.

## Main documentation

- [Language specification](ARQON_SPEC.md)
- [Language guide](docs/ARQON_LANGUAGE_GUIDE.md)
- [Library system](LIBRARY_SYSTEM.md)
- [Game runtime architecture and limitations](ARQON_GAME_RUNTIME.md)
- [Game library API](libraries/GAME.md)
- [Graphics library API](libraries/GRAPHICS.md)
- [Examples](examples/README.md)
- [Historical handoff notes](ARQON_ARCHIVE_HANDOFF.md)

## Current status

The generic Game runtime replaces the old genre-specific platformer implementation. Old platformer/tile-world source files and their examples were removed. The current Game layer provides scenes, entities, 3D transforms, components, input actions, events, interactions, inventory data, snapshots, collision queries, and renderer-neutral 2D scene extraction.

Game remains experimental: there is no full rigid-body solver, no 3D renderer, no autonomous Studio game loop, and no built-in audio or networking layer. See `ARQON_GAME_RUNTIME.md` for the exact boundaries.

Published browser editor: https://ghooph-123.github.io/arqon_project/
