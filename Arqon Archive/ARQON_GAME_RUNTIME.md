# Arqon Game Runtime

**Status:** separate Rust runtime foundation, under development.
**Core compatibility:** Arqon Core v1.0/v1.1 is not modified by Game Runtime.
**Graphics compatibility:** the stable Graphics library remains a separate rendering layer.

## Responsibility split

- **Arqon Core** parses and executes the user's program.
- **Arqon Game Runtime** owns game state: world data, chunks, movement, collision, camera, and game-session lifecycle.
- **Graphics Library** draws shapes, images, sprites, text, and other visual output. It does not own game rules or world state.
- **Host (Web/Studio)** collects input, advances the Rust runtime, and renders the returned state. It must not maintain a second authoritative copy of physics or world rules.

Game is a separate Rust crate at `arqon_game/`. It must not add game-specific syntax to Core.

## Runtime models

The crate currently contains two models:

### General-purpose demo world

`GameWorld` is the earlier bounded top-down model used by the Forest Lights-style demo. It stores a player, walls, collectibles, an exit, and victory state. `GameInput` advances it and returns typed collection/victory events. The WASM bridge exposes this model through `step_game_world`.

### Chunked platformer world

`PlatformerSession` is the newer side-view world model used by the native platformer launch path. It owns:

- extensible tile definitions and collision properties;
- a sparse world split into 32×32 chunks, including negative world coordinates;
- deterministic seed-based terrain generation;
- player body, movement physics, and tile collision;
- a 2D camera that follows the player;
- the visible tile list used by the renderer;
- session lifecycle state;
- a bounded item inventory and item registry;
- configured block drops and item-driven block placement;
- a bounded runtime object store with transforms, velocities, mutable component state, activation, tag queries, and spawn/despawn lifecycle.

The runtime is authoritative for player movement, collisions, camera position, and generated world data. The host sends normalized horizontal input, jump state, frame delta, and viewport dimensions to `step_platformer_session`.

## Platformer session lifecycle

A platformer session supports:

- `pause()` — freezes simulation updates while retaining the current world and player state;
- `resume()` — resumes simulation updates;
- `is_paused()` — reports the current pause state;
- `reset()` — rebuilds the initial session using the same terrain seed and current viewport dimensions.

The serialized `paused` field has a default value of `false`, so session data written before this field existed remains readable.

The WebAssembly host exposes:
- `run_platformer_program` — executes the Arqon program and handles the `g_platformer_start_native` host function;
- `step_platformer_session` — advances the authoritative Rust session and returns the updated session, player, camera, and visible tiles;
- `set_platformer_paused` — pauses or resumes a serialized session;
- `reset_platformer_session` — resets a serialized session to its seeded initial state;
- `mine_platformer_tile` — mines a reachable tile and returns the updated session and visible tiles;
- `place_platformer_tile` — places a tile using a registered inventory item;
- `register_platformer_object` — registers a reusable object definition;
- `spawn_platformer_object` — creates an instance from a registered definition;
- `set_platformer_object_velocity` — updates instance velocity for Rust-side frame simulation;
- `despawn_platformer_object` — removes an instance;
- `save_platformer_session` — creates a versioned, validated save container;
- `load_platformer_session` — validates a save and restores its complete session.

The browser platformer view provides pause, resume, and restart controls. These controls update the Rust session rather than maintaining an independent JavaScript pause flag.

## Inventory and block interaction

The platformer session owns an item registry and a 24-slot inventory. Inventory operations are transactional: insertion or removal either completes fully or leaves the inventory unchanged. Stack limits come from each registered item definition.

Terrain tiles may declare a drop item. Mining checks reach, tile registration, and mineability; the drop must fit in inventory before the world tile is removed. Placement is driven by an item's `PlaceTile` action, checks reach and occupancy, prevents placement inside the player, and consumes the item only after the world accepts the tile.

The initial platformer registers grass, dirt, and stone as stackable block items. Their inventory entries can be mined and placed again. This is the first connected gameplay loop; crafting, tools, mining hardness/progress, and selected hotbar slots remain separate work. The browser host currently maps primary click/tap to mining, secondary click to placement, and a mobile mode toggle to placement.

## Runtime game objects

`GameObjectRegistry` stores reusable type definitions. `GameObjectStore` owns live instances with stable IDs, transforms, linear velocity, active state, and mutable component payloads copied from the definition at spawn time. The store supports bounded spawning, lookup, tag queries, despawning, validation, and serialization.

Active instances advance in the Rust platformer frame step. Inactive instances retain their state. The update is atomic if a velocity would produce a non-finite position. Component payloads are data-driven; custom component behavior and collision integration still require gameplay systems.

## Save and load

`PlatformerSave` wraps the complete session in a format identifier and explicit save version. Encoding and loading both validate the session; loading rejects unknown formats, unsupported versions, malformed JSON, and payloads larger than 64 MiB. The save includes generated and edited chunks, player and camera state, inventory, item definitions, object definitions and instances, and pause state.

The browser host provides Save and Load controls backed by local browser storage. This is browser-local persistence; exporting files and native desktop save locations remain separate host work.

## Library boundary

`libraries/game.arq` depends on Graphics for rendering and provides the Arqon-facing wrapper:

```arqon
lib game
call g_platformer_start("My game", 2026)
```

The wrapper calls the host-native `g_platformer_start_native` function. It is not a Core built-in and does not send game commands through `say()`.

The legacy `g_touch_*` functions and `@ARQON_TOUCH` output protocol belong to the earlier demo path. They are not the transport for the native platformer runtime.

## Current architectural boundaries

- Rust owns authoritative simulation state. JavaScript may collect input and render returned data, but must not duplicate physics or world mutation rules.
- Graphics remains responsible for drawing; Game remains responsible for game state and rules.
- Game-specific features belong in the Game crate, library, or host integration—not in Core syntax.
- New serialized fields should use compatible defaults where practical.
- Every runtime behavior change should include Rust tests and, when exposed to WebAssembly, a browser-host regression check.

## Remaining development areas

The runtime is not yet a complete general-purpose game engine. The next major areas include:
- connecting tile mining and placement to player interaction and input;
- inventory state, item stacks, and item use;
- runtime instances and updates for registered game objects/components;
- general game events and reusable gameplay systems;
- asset/resource handling and richer rendering integration;
- save/load APIs for complete worlds and sessions;
- a documented Arqon-facing Game API and a complete sample game;
- consistent Web and Desktop host support and performance validation.

No syntax such as `game`, `player`, `key()`, or `draw()` becomes part of Core merely by appearing in examples.
