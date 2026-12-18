# Arqon

Arqon is a custom programming language, execution engine, library system, and editor.

**Current baseline (18 December 2026):**
- **Core Engine 1.1.0** — canonical interpreter and language implementation.
- **Graphics 1.1.0** — stable 2D drawing library for Web and Desktop.
- **Game 0.7.0** — experimental, genre-neutral game runtime library for Web.
- **Arqon Studio** — Tauri desktop editor.
- **Browser Studio** — WebAssembly editor published through GitHub Pages.

## Repository layout

The canonical project source is under [Arqon Archive](Arqon%20Archive/).

| Path | Purpose |
|---|---|
| `Arqon Archive/arqon_engine` | Core interpreter |
| `Arqon Archive/arqon_game` | Generic Game runtime and tests |
| `Arqon Archive/arqon_web` | WebAssembly host and browser bridge |
| `Arqon Archive/arqon_studio` | Desktop Studio |
| `Arqon Archive/libraries` | Arqon-authored libraries and manifest |
| `Arqon Archive/examples` | Language and runtime examples |
| `Arqon Archive/ARQON_SPEC.md` | Normative language specification |

The starter ZIP is a bootstrap template used by CI. The source crates and libraries in `Arqon Archive` are the maintained source of truth.

## Build and verification

The active workflows are in the repository-root `.github/workflows/` directory:

- `build.yml` tests Engine, Game, Web host, builds the WASM runtime, runs browser smoke tests, prepares the site, and deploys Pages from `main`.
- `engine-windows.yml` checks the native Windows Engine, Game Runtime, foundation example, and Studio integration.

Run crate tests from `Arqon Archive`:

```powershell
cargo test --manifest-path arqon_engine/Cargo.toml --all-targets
cargo test --manifest-path arqon_game/Cargo.toml --all-targets
cargo test --manifest-path arqon_web/Cargo.toml --all-targets
cargo run --manifest-path arqon_game/Cargo.toml --example foundation_check
```

## Current limitations

- Game is experimental and currently targets the Web host; it is not a finished production game engine.
- Graphics is 2D. The Game collision layer provides discrete overlap queries, not a complete rigid-body solver.
- Game stepping is explicit; Studio does not yet provide an autonomous fixed-step game loop.
- Audio, networking, multiplayer transport, and a general asset pipeline are separate future libraries.

## Published editor

[Open Arqon Studio](https://ghooph-123.github.io/arqon_project/)

For implementation details and current decisions, start with [the project overview](Arqon%20Archive/README.md), [the language specification](Arqon%20Archive/ARQON_SPEC.md), and [the Game API](Arqon%20Archive/libraries/GAME.md).
