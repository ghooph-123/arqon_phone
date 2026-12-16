# Arqon Game Runtime

**Status:** separate Rust runtime foundation, under development.
**Core compatibility:** Arqon Core v1.0 is not modified.

## Responsibility split

- **Arqon Core v1.0** remains the general-purpose language interpreter.
- **Arqon Game Runtime** owns persistent world state, frame updates, movement, collision checks, collectible state, and game events.
- **Graphics Library** describes the scene and exposes drawing commands.
- **Browser host** samples keyboard/touch input and draws the state returned by the runtime. It does not decide movement, collisions, collection, or victory.

The runtime is a separate crate at `arqon_game/`. It can evolve without changing Core v1.0 language semantics.

## Current runtime model

The first runtime model contains:
- world dimensions and title;
- player position, radius, normal speed, and dash speed;
- rectangular obstacles;
- collectible objects;
- an exit point;
- collected count and victory state.

Each frame the host supplies normalized input axes, a dash flag, and elapsed time. The runtime clamps invalid input and frame delta, normalizes diagonal movement, applies wall collision, updates collectibles, and returns typed events such as collectible pickup and victory. The WASM bridge returns both the updated world state and those events; the browser host only displays the event messages.

The WASM host exposes the same Rust update implementation through `step_game_world`. The browser does not implement a second copy of the physics rules.

## Important boundary

This is not yet a general Arqon-authored event loop. Current Arqon code can declare the Forest Lights scene through the graphics library, while the runtime currently supplies the reusable movement/obstacle/collectible rules for that demo.

The next language-level design must be specified separately before implementation. Candidate areas include:
- persistent game sessions;
- frame and input events;
- entities/components;
- update callbacks;
- rendering submission.

No syntax such as `game`, `player`, `key()`, or `draw()` is part of Core v1.0 or approved merely by appearing in design examples.
