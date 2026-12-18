# Arqon Game Runtime

**Status:** generic runtime foundation under development; Rust remains temporary bootstrap code.
**Core:** no Game-specific syntax is added to Arqon Core.
**Public library:** `libraries/game.arq` exposes the generic session, scene/entity, input-action, component, snapshot, collision, camera, and scene-rendering APIs. Graphics remains the 2D presentation backend.

## Responsibility boundaries

- **Core** parses and executes Arqon programs.
- **Graphics** draws and presents visual output.
- **Game** owns generic scenes, entities, components, simulation scheduling, normalized input, events, interactions, collision queries, snapshots, and renderer-neutral scene data.
- **Network** will be a separate library for connections, servers, replication transport, and matchmaking.
- Platform-specific window, input-device, and GPU operations belong behind a narrow host boundary.

## Current generic runtime modules

- `runtime.rs`: entity identifiers, generic worlds, validated 3D position/quaternion/scale transforms, component data, and runtime lifecycle.
- `scenes.rs`: multiple independently managed scenes, stable scene IDs, activation, removal, and active-scene selection.
- `systems.rs`: deterministic system scheduling, update phases, and event queue.
- `input.rs`: host-independent named action and axis mapping.
- `session.rs`: integrated game loop, lifecycle controls, systems, scenes, and events.
- `snapshot.rs`: versioned generic scene/world snapshot encoding and validation.
- `interactions.rs`: generic interaction requests and acceptance/rejection events; game-authored systems define behavior.
- `physics.rs` and `collision.rs`: generic 2D/3D collider geometry and discrete overlap detection.
- `render.rs`: renderer-neutral extraction of generic 2D render components from the active scene.
- `inventory.rs` and the item definitions: generic developer-defined item data and stack operations, without built-in item categories or action meanings.
- `objects.rs`: reusable generic object-definition and instance data structures.

## Explicitly removed

The universal Game crate and browser API no longer contain the old top-down player/wall/collectible demo, tile/chunk world, platformer controller/session, preset terrain, preset blocks, or their host functions. The old sample game programs and their Game-specific smoke tests were removed as well.

There are no built-in weapons, potions, blocks, enemies, collectibles, player characters, objectives, crafting recipes, or predefined actions such as attacking, healing, mining, or placing. Game stores generic data and dispatches generic events; each developer defines the actual game content and behavior.

## Current limitations

- The Rust runtime is still bootstrap code; the final developer-facing implementation must be authored in `.arq`.
- Game session execution is currently driven by explicit `game_runtime_step(...)` calls; Studio does not yet own an autonomous fixed-step loop or device-input mapping UI.
- Scene creation returns a stable scene ID; `game_runtime_scene_activate`, `game_runtime_scene_remove`, `game_runtime_scene_count`, and `game_runtime_scene_active` manage multiple scenes.
- `game_runtime_entity_set_transform` and `game_runtime_entity_transform` expose validated 3D position, quaternion rotation, and scale.
- `game_runtime_render()` extracts visible active-scene render components and emits Graphics commands for rectangles, circles, lines, and text. Call it after simulation steps; set up the Graphics canvas with `game_window(...)` first.
- Scene rendering currently projects position and scale into 2D. Rotation-aware drawing, camera application, and a full automatic Studio game loop remain future integration work.
- Collision detection is discrete overlap detection, not a complete physics solver.
- Graphics remains a 2D renderer; generic 3D rendering is not implemented.

## Verification

`arqon_game` tests and `foundation_check` validate generic runtime behavior. Browser/WASM integration tests validate the Game host bridge, input actions, entity components, snapshot round-tripping, and conversion of scene render items into Graphics commands. No claim of a production-ready or fully self-hosted Game implementation should be made until the Arqon-authored API, host bridge, and supported-target CI are complete.


## Arqon-authored collision layer

The public `game` library now contains the collision-shape data contract, validation, 2D/3D overlap mathematics, and transform-aware collider geometry. The Rust collision/physics modules remain temporarily because the runtime scheduler and entity-component query system still execute there. They are retained as the reference and integration layer; no collision capability has been removed. The Arqon API is covered by Engine tests for boundary contact, corner separation, 2D/3D shape pairs, dimension mismatch, invalid geometry, transform scale, non-uniform circle scale, and rotated AABB rejection.
