# Arqon Project

Arqon is an actively maintained programming-language and development-environment project. The original archive pause on 16 December 2026 ended when Core v1.1 development resumed on 17 December 2026.

The folder name `Arqon Archive` is historical. This directory contains the current source tree used by the repository's root-level GitHub Actions workflows.

## Current components

- `arqon_engine/` — canonical Core interpreter and language runtime.
- `arqon_game/` — generic, experimental Game runtime.
- `arqon_web/` — browser/WASM host integration.
- `arqon_studio/` — Tauri Desktop Studio and its UI.
- `libraries/` — manifest-backed Arqon-authored Graphics and Game libraries.
- `examples/` — executable programs and integration fixtures.
- `docs/`, `ARQON_SPEC.md`, and the project plans — language and architecture documentation.

## Build and CI

The authoritative workflows live at the repository root:

- `.github/workflows/build.yml` — Engine/Game/browser host tests, WASM build and runtime smoke tests, website preparation, and Pages deployment.
- `.github/workflows/engine-windows.yml` — native Windows Engine, Game Runtime, foundation example, and Desktop Studio integration checks.

The browser workflow checks out the exact revision that triggered it. Pages deployment is restricted to `main`. A cancelled, skipped, pending, or missing job is not a passing check.

## Documentation

- [Arqon Core specification](ARQON_SPEC.md)
- [Engine completion and verification plan](ENGINE_COMPLETION_PLAN.md)
- [Game Runtime architecture audit](ARQON_GAME_ARCHITECTURE_AUDIT.md)
- [Game Runtime overview](ARQON_GAME_RUNTIME.md)
- [Library system](LIBRARY_SYSTEM.md)
- [Game library API](libraries/GAME.md)
- [Graphics library API](libraries/GRAPHICS.md)
- [Historical archive handoff](ARQON_ARCHIVE_HANDOFF.md)

The handoff document preserves the original pause and earlier decisions as history. It is not the current CI or release-status source.

## Published browser version

https://ghooph-123.github.io/arqon_project/
