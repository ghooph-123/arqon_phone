# Arqon Game Runtime

**Status:** generic runtime foundation implemented and CI-integrated; the public Game package remains experimental, and Rust remains temporary bootstrap code.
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
- `systems.rs`: deterministic system scheduling, update phases, bounded event queue, and reset/restore lifecycle hooks.
- `input.rs`: host-independent named action and axis mapping.
- `session.rs`: integrated frame-stepped session, lifecycle controls, systems, scenes, input mapping, events, snapshots, and render extraction.
- `snapshot.rs`: versioned generic scene/world snapshot encoding and validation.
- `interactions.rs`: generic interaction requests and acceptance/rejection events; game-authored systems define behavior.
- `physics.rs` and `collision.rs`: generic 2D/3D collider geometry and discrete overlap detection.
- `render.rs`: renderer-neutral extraction of 2D rectangles, circles, lines, text, full images, source-rectangle sprites, looping animated sprites, and bounded row-major tilemaps from the active scene, with deterministic layer/entity ordering.
- `inventory.rs` and the item definitions: generic developer-defined item data and stack operations, without built-in item categories or action meanings. The browser host exposes item registration and entity inventory create/insert/remove/count/slot queries; inventory components are included in snapshots, while item definitions must be registered again in a fresh host before restore.
- `objects.rs`: reusable generic object-definition and instance data structures.
- `camera.rs`: validated 2D camera follow and world/screen/tile-bound helpers.

## Explicitly removed

The universal Game crate and browser API no longer contain the old top-down player/wall/collectible demo, tile/chunk world, platformer controller/session, preset terrain, preset blocks, or their host functions. The old sample game programs and their Game-specific smoke tests were removed as well.

There are no built-in weapons, potions, blocks, enemies, collectibles, player characters, objectives, crafting recipes, or predefined actions such as attacking, healing, mining, or placing. Game stores generic data and dispatches generic events; each developer defines the actual game content and behavior.

## Current limitations

- The Rust runtime is still bootstrap code; the final developer-facing implementation must be authored in `.arq`.
- Game session execution is currently driven by explicit `game_runtime_step(...)` calls; Studio does not yet own an autonomous fixed-step loop or device-input mapping UI.
- Scene creation returns a stable scene ID; `game_runtime_scene_activate`, `game_runtime_scene_remove`, `game_runtime_scene_count`, and `game_runtime_scene_active` manage multiple scenes.
- `game_runtime_entity_set_transform` and `game_runtime_entity_transform` expose validated 3D position, quaternion rotation, and scale.
- `game_runtime_render()` extracts visible active-scene render components and emits Graphics commands for rectangles, circles, lines, text, images, sprites, animated sprites, and tilemaps. Tilemap cells expand to atlas sprite commands; the grid is bounded to 10,000 cells. `game_runtime_render_camera(camera)` culls offscreen cells using the map entity's position, rotation, and scale; chunk streaming is not implemented. Animated sprite timing uses the Graphics frame clock. Call it after simulation steps; set up the Graphics canvas with `game_window(...)` first.
- `game_runtime_render_camera(camera)` uses a five-value camera state from `game_camera_new` / `game_camera_follow` and applies its world-to-viewport offset before emitting Graphics commands.
- Scene rendering applies entity translation, quaternion-derived 2D rotation, scale, depth, and layer. Camera following remains explicitly controlled by game code; a full automatic Studio game loop remains future work.
- The browser host registers `FixedStepPhysicsSystem2D` through `game_physics_enable`: a 1/60-second fixed step, at most 8 substeps per host frame, and a bounded 2-second accumulator. The solver integrates velocity, acceleration, and gravity, and resolves discrete AABB/circle contacts with restitution, friction, and positional correction. Continuous collision detection, constraints, angular dynamics, and rotated box colliders are not implemented.
- `game_collision_enable()` registers overlap detection. `game_runtime_events()` drains queued events as `[kind, payload_json, frame]` tuples; overlap events use kind `game.collision.overlap`. Register physics before collision detection if events should reflect post-solver positions. Candidate-pair work is capped per frame, and collision coordinates/dimensions are bounded.
- `game_interactions_enable()` registers the generic interaction validator. `game_runtime_entity_interactable(id, actions)` attaches an action allow-list, and `game_runtime_interact(request_id, source_id, target_id, action, payload_json)` queues a request. The next simulation step emits `game.interaction.accepted` or `game.interaction.rejected`; read and drain the results with `game_runtime_events()`.
- Graphics remains a 2D renderer; generic 3D rendering is not implemented.

## Safety budgets

The runtime enforces limits for scene count, total entities across a scene manager, scheduler systems, input contexts/bindings, per-frame input entries, event count and aggregate payload bytes, snapshot size, collision pair checks, render item count, and Graphics command output. The exact values are maintained in `ARQON_GAME_ARCHITECTURE_AUDIT.md` and regression-tested.

`GameSystem::on_reset` and `GameSystem::on_restore` allow custom systems to reconcile private state when a session resets or a snapshot is restored. A custom system must validate preconditions before mutation and must not leave partial world changes if it returns an error; the scheduler does not clone the entire world to roll back arbitrary extension code.

## Verification

`arqon_game` unit tests and `foundation_check` validate generic runtime behavior. Browser/WASM integration tests validate the Game host bridge, input actions, entity components, snapshot round-tripping, and conversion of scene render items into Graphics commands. Windows CI checks the Game runtime and Desktop Studio integration. These checks cover the declared interfaces, not every possible custom game or host environment; Game remains experimental and is not claimed to be a production-ready or self-hosted engine.


## Arqon-authored collision layer

The public `game` library now contains the collision-shape data contract, validation, 2D/3D overlap mathematics, and transform-aware collider geometry. The Rust collision/physics modules remain temporarily because the runtime scheduler and entity-component query system still execute there. They are retained as the reference and integration layer; no collision capability has been removed. The Arqon API is covered by Engine tests for boundary contact, corner separation, 2D/3D shape pairs, dimension mismatch, invalid geometry, transform scale, non-uniform circle scale, and rotated AABB rejection.
