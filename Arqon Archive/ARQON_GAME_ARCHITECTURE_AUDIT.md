# Arqon Game Architecture Audit

**Current status — 18 December 2026**

The initial findings below describe the pre-refactor, platformer-specific implementation. They are historical and have been superseded by the generic runtime described in `ARQON_GAME_RUNTIME.md`.

The current implementation includes a genre-neutral Game runtime, an Arqon-authored `game` library (0.7.0, experimental, Web-only), and a browser native-function bridge. The old platformer-specific Rust modules and their obsolete examples have been removed.

Current implemented areas: sessions and lifecycle, scenes, entities, 3D transforms, components, ordered systems, input actions, bounded events, snapshots, discrete 2D/3D collision queries, inventory data, interaction requests, and renderer-neutral 2D render data. Graphics remains an optional library.

Current limits and non-goals are documented in `ARQON_GAME_RUNTIME.md`: no full rigid-body solver, no 3D renderer, no autonomous Studio game loop, and no built-in audio/network/asset pipeline. Game is not being described as production-complete.

The audit-fix branch is `feature/game-session-lifecycle`; the changes must pass Linux/WASM and Windows CI before being merged to `main`.

---

**Audit target:** `feature/game-session-lifecycle`
**Scope:** Game library/runtime only. Network transport and internet/server infrastructure are explicitly out of scope and belong to a future separate Network library.

## Required library boundaries

- **Core:** language syntax, parsing and program execution. Game must not add genre-specific Core syntax.
- **Graphics:** rendering and presentation APIs. Game owns simulation state and decides what should be rendered; it does not replace Graphics.
- **Game:** game lifecycle, world/scene state, entities, components, simulation scheduling, normalized input snapshots, physics integration contracts, collision/query contracts, and game-facing resource handles where appropriate.
- **Network (future separate library):** sockets, transports, client/server hosting, replication transport, matchmaking and internet-facing services. Game may expose stable integration points but must not implement or depend on Network.
- **Other facilities:** audio, UI, storage, asset pipelines and platform services should remain separate libraries unless a narrowly scoped Game integration contract is required.

## Audit findings

The previous Game implementation is not yet a genre-neutral engine foundation.

1. `PlatformerSession` combines a side-view player, tile world, terrain generation, camera, inventory, item registry, object store and session lifecycle. This is a platformer demo model, not the universal runtime.
2. The world model is tile/chunk-centric. `CHUNK_SIZE = 32` is appropriate for that tile-world implementation, not a universal world representation.
3. The available camera is `Camera2D`; the existing object transform is `Transform2D`. There was no general 3D transform/world API before this audit change.
4. Physics currently centers on platformer movement and tile collision. It is not a general physics abstraction and does not provide a 3D rigid-body/constraint/character-controller framework.
5. Object component maps can store custom data, but a general system scheduler that executes game-defined behavior was absent.
6. Input was passed through specific demo/platformer function signatures rather than a general named action/axis snapshot.
7. Inventory and mining/placement are genre-specific features and must remain optional modules/examples, not mandatory world behavior.
8. There is no multiplayer transport in Game. This is intentional under the agreed library boundary; future Network will own connectivity and transport.
9. Hard limits exist in specialized data structures (for example tile registry/map/chunk and platformer visible-tile limits). These are implementation safety limits for those structures, not acceptable universal limits for all game worlds. They must not be inherited by the general runtime.
10. The current WASM bridge exposes demo-specific platformer calls. A stable general runtime bridge and Studio integration are still required.

## Work started in this audit pass

Added `runtime.rs` and exported `pub mod runtime`.

The new first foundation provides:
- generic `RuntimeWorld` and stable entity IDs;
- arbitrary entity component payloads owned by the game or optional libraries;
- full 3D position, quaternion rotation and scale via `Transform3D`;
- generic named axes/buttons/pointer snapshots via `InputFrame`;
- generic runtime lifecycle and simulation clock via `GameRuntime`;
- tests for custom entity data, 3D transforms, input and lifecycle.

This paragraph described the initial audit state. The legacy platformer implementation has since been removed; the generic runtime foundations remain separate from the final Arqon-authored API.

## Architecture work still required before feature expansion

### P0 — establish the universal runtime contract
- Separate general world/scene/entity/component APIs from all genre-specific modules.
- Add scene management and safe entity/component mutation during system execution.
- Add deterministic system scheduling with explicit update phases and priorities.
- Add typed runtime events and lifecycle hooks.
- Add action mapping and input contexts without binding Game to a specific OS/windowing API.
- Add a general serialization/snapshot contract independent of PlatformerSave.
- Define host boundary for desktop and WASM without duplicating authoritative simulation state.

### P1 — general simulation capabilities
- General physics integration boundary and collision/query APIs.
- 2D and 3D spatial queries, transforms, hierarchy and coordinate spaces.
- Pluggable physics backends; avoid forcing one physics model on every genre.
- Time scaling, fixed-step simulation, pause, single-step and deterministic update controls.
- Resource handles and lifecycle contracts that can be consumed by Graphics without moving rendering into Game.

### P2 — integration and validation
- General WASM/desktop API and Studio-facing bridge.
- Examples demonstrating unrelated game styles using the same runtime.
- Regression tests for extension points and custom components/systems.
- Performance profiling and explicit configurable safety budgets.
- The former platformer sample was removed from the universal Game crate and browser API; genre-specific mechanics must be authored by each game.

## Explicit non-goals for Game

- Internet sockets, matchmaking, dedicated server hosting, NAT traversal and network replication transport.
- Built-in inventory, weapons, crafting, block mining, teams, rounds or genre rules as mandatory engine behavior.
- Reimplementing Graphics rendering.
- Requiring paid hosting or third-party services.

## Readiness gate

Game is **not ready for broad gameplay-feature development** until P0 is implemented and tested. P1 must have a stable design and at least the core extensible contracts before claiming 3D/game-genre universality. Multiplayer transport remains a separate Network project and must not block the Game core, provided the integration boundary is designed cleanly.

A source change is not considered verified until Rust tests, desktop compilation, WASM compilation and relevant integration tests actually pass. A missing CI run is not a passing result.

## Scheduler and event foundation added

The generic runtime now also exports `systems`:

- `GameSystem` is the extension contract for game-authored behavior.
- `RuntimeScheduler` runs registered systems in deterministic phase, priority, then registration order.
- Update phases are `PreUpdate`, `Update`, `PostUpdate`, and `LateUpdate`.
- Each system receives the generic mutable `RuntimeWorld`, an immutable frame/input context, and the shared event queue. This allows safe sequential world changes without exposing conflicting simultaneous mutable borrows.
- `RuntimeEvent` is a namespaced event envelope with structured payload and frame number; `EventQueue` preserves FIFO order and supports draining by event kind.
- Duplicate system names, invalid timing/input/world state, oversized event payloads, and event queue overflow are rejected.

This establishes an execution extension point, not a complete ECS: component storage remains user-defined JSON data, and systems are Rust extensions for now. A scripting/Core binding and a host/WASM bridge are still separate work. The scheduler is not yet wired into `GameRuntime::advance`; the host currently composes those APIs explicitly.

## Remaining P0 work

- Scene collection/activation/transition management (the current `RuntimeWorld` is one world, not a scene stack).
- Input action mapping and named contexts above the normalized host `InputFrame`.
- General save/snapshot versioning and restore validation.
- Desktop/WASM host bridge and Studio integration.
- End-to-end tests proving system scheduling through the actual host runtime.

## Scene management foundation added

The generic `scenes` module now provides:

- Stable `SceneId` values and a `SceneManager` that owns multiple independent `RuntimeWorld` instances.
- Scene creation from a name or insertion of an existing validated world.
- Explicit activation and removal, with the active reference cleared when the active scene is removed.
- Read/write access to individual scenes and the active scene/world.
- Validation of scene IDs, active-scene references and contained worlds.

The manager activates the first inserted scene by default. Scene switching is currently an explicit host/game operation; transition effects, async loading, additive scene layers and scheduler wiring are not implemented yet.

## Existing inventory defect found during CI investigation

The Windows Game Runtime test run exposed an existing inventory insertion bug: after placing the requested amount into the first empty slot, insertion continued through every remaining empty slot and created zero-count stacks. This made otherwise valid platformer sessions fail validation and broke save round-trip tests.

Fixed the insertion loop to stop as soon as the requested amount is fully placed, and added a regression test for inserting one item into the default-capacity inventory. The diagnostic for invalid stack sizes now reports the item ID, actual count, allowed limit and stackability.

## Host-independent input action mapping added

The generic `input` module now adds:

- Named `InputContext` objects with explicit priorities and enable/disable controls.
- Button mappings from host-provided normalized source names to game-defined actions.
- Axis mappings with configurable scale and deadzone.
- An `ActionFrame` containing down/pressed/released actions and resolved axes.
- Higher-priority contexts override lower-priority mappings for the same action; mappings within one priority layer combine deterministically.
- No keyboard/controller/window/OS APIs are embedded in Game. The host supplies `InputFrame` source names.

This is a mapping contract only. Device discovery, rebinding UI, persistence of user preferences and actual host event translation remain outside this module.

## Integrated GameSession added

The new `session` module composes the previously separate foundations into one public game loop:

- Owns the scene manager, action map, event queue, scheduler and lifecycle clock.
- Requires an active scene before starting.
- Evaluates normalized host input through enabled action contexts before each simulation tick.
- Exposes both raw normalized input and resolved actions to every game system through `FrameContext`.
- Runs registered systems against the active scene's generic world.
- Advances elapsed time and frame counters only after a successful scheduler tick.
- Supports pause, resume, stop and reset. Reset clears timing, queued events and scheduler tick while preserving scene data, registered systems and input configuration.

This is the first integrated generic simulation loop. It is still a Rust API: the Arqon script/Core bridge, Studio controls, and Desktop/WASM host integration remain to be implemented. System-owned internal state is intentionally not reset automatically; games must define that behavior in their own systems.

## Typed component access and generic snapshots added

The generic entity model now provides typed serde-based component helpers (`set_component`, `component`, `has_component`, `remove_component`) over its namespaced component storage, plus world queries by component key and exact tag. This gives Rust game systems typed access without forcing a fixed component schema into Game. It remains serialized dynamic storage rather than a high-performance archetype ECS; archetype storage and query acceleration remain future optimization work.

A versioned generic `GameSnapshot` now serializes and validates the complete scene manager, all contained generic worlds/entities, active-scene selection, elapsed simulation time and frame number. `GameSession` can create and restore snapshots. Restore returns the session to Ready, clears queued events and restores the scheduler clock while preserving registered systems and input mappings. System-private state and host/device configuration are intentionally not included and must be handled by game/host extensions.

## Current readiness after integrated foundations

Implemented generic foundations include the runtime world/entity model, 3D transform data, normalized input frames, typed component access, system scheduler, event queue, scene manager, action mapping contexts, integrated `GameSession`, versioned generic snapshots, generic collision detection, and renderer-neutral 2D scene extraction. The former tile/chunk platformer and top-down collectible demo implementations have been removed from the Game crate and browser API.

The remaining work to call the Game foundation production-ready is now narrower and explicit:

### Required before a stable 1.0 foundation
1. Compile and run the full `arqon_game` test suite on the canonical Windows CI workflow; resolve every failure.
2. Add actual Arqon Engine/Studio host bindings for creating sessions, registering or invoking systems, forwarding normalized input, advancing frames, and rendering active scenes through Graphics.
3. Verify the same runtime contracts under the supported WASM target.
4. Define and test a stable component schema/versioning contract for snapshots, including migrations for game-authored component data.
5. Add end-to-end examples that exercise the generic API rather than only the legacy platformer entry point.

### Follow-up capabilities
- Replace dynamic JSON-backed component storage with an archetype-oriented ECS only when profiling demonstrates the need; the current typed serde access API is functional but not an archetype ECS.
- Add separate reusable 2D and 3D physics/collision modules and connect them through game systems.
- Add resource lifecycle and rendering integration with Graphics.
- Keep networking transport, servers, matchmaking and replication infrastructure in the separate Network library.

No production-ready or cross-platform-complete claim should be made until the required tests and host integration pass.

The `foundation_check` example now covers only the generic `GameSession`, input mapping, scheduled systems, events, snapshots, generic collision detection and renderer-neutral scene extraction. It contains no preset items, tiles, terrain, player controller or genre rules.


## Transform-aware collision integration added

The new `physics` module connects generic entity transforms, user-defined collider components and the existing collision geometry:

- `Collider` is stored as a normal entity component under `arqon.collider`; each game can choose 2D or 3D geometry.
- World-space collider geometry is derived from entity translation and scale, including collider offsets.
- `CollisionDetectionSystem` runs in `PostUpdate`, checks active entities, and emits deterministic `game.collision.overlap` events with ordered entity IDs and sensor metadata.
- The generic `GameSession` foundation example now exercises the complete path from collider components through the scheduled system to overlap events.

Current limits are intentional and must not be confused with a complete physics engine:

- This is discrete overlap detection only. It does not resolve penetration, apply impulses/forces, integrate velocity, perform continuous collision detection, or provide a broadphase acceleration structure.
- Box colliders are axis-aligned; rotated AABBs are rejected. Circle and sphere colliders require uniform scale in their relevant dimensions.
- Pair testing is currently quadratic in the number of active collider entities, with a configurable per-frame pair cap. Large worlds need a spatial broadphase before this is suitable for production-scale workloads.
- Collider offsets are scaled and translated but are not rotated by the entity quaternion.

## Generic Game rendering status

The generic GameSession and collision system do not yet produce graphics output themselves. Graphics 1.0 remains a separate drawing library. Browser smoke tests verify Graphics drawing commands; the old platformer rendering path has been removed. There is not yet a generic Game-to-Graphics bridge that traverses active scenes/entities and submits their render data. Manual visual testing of the universal Game runtime is therefore not ready; the Rust runtime, physics queries and event flow can be tested independently, but visual scene rendering still requires the host/Graphics integration step.


## Renderer-neutral scene extraction added

The Game runtime now exposes an opt-in 2D visual component contract:

- Entities may carry `arqon.render2d` with a rectangle, circle, line, or text primitive.
- `GameSession::render_frame_2d()` extracts only the active scene.
- Inactive entities and invisible renderables are skipped; entities without render components remain logic-only.
- Items are sorted deterministically by layer and then stable entity ID.
- Generic 3D transforms are projected into 2D position, Z depth, XY scale and rotation around Z.
- The resulting `RenderFrame2D` is renderer-neutral and serializable. It does not create a window, issue Graphics commands, or own GPU/Canvas resources.

This is the Game-side render contract and extraction stage, not yet a complete Game-to-Graphics host bridge. The browser and Desktop hosts still need a shared adapter that consumes `RenderFrame2D` and submits the corresponding Graphics drawing operations. Graphics 1.0 remains unchanged. The current Graphics browser renderer is Canvas 2D; it does not provide a 3D renderer, so this bridge is initially limited to 2D output.

The foundation example now verifies extraction of a background rectangle and text item, including stable layer ordering. Manual visual testing of generic Game scenes is still gated on the host adapter and a runnable scene entry point.


## Arqon implementation and self-hosting requirement

Game's intended public API and reusable library behavior are to be authored in Arqon (`.arq`), not exposed as a Rust-only programming surface. Current Rust Game modules are part of the temporary bootstrap runtime. They are not the final user-facing implementation model. The self-hosting and migration requirements are recorded in `ARQON_SELF_HOSTING_ROADMAP.md`.

The renderer-neutral extraction added in this branch is a bootstrap-stage internal contract. The next integration must expose scene creation, entity/component authoring, frame execution and rendering through an Arqon-authored Game library API, with only a narrow host backend for platform/GPU/window operations. Do not treat a Rust API as the final Game developer experience.

## Generic interaction request pipeline added

The generic runtime now has an opt-in interaction contract:

- Entities opt in with the `arqon.interactable` component and declare allowed action names (or `*` for game-defined actions).
- A game/host submits a request containing source entity, target entity, action name and arbitrary structured data.
- `InteractionSystem` validates that both entities exist and are active, and that the target allows the requested action.
- Valid requests become `game.interaction.accepted` events; invalid requests become `game.interaction.rejected` events.
- Game-authored systems consume accepted events and implement the actual behavior. The core does not decide what "open", "talk", "use", "inspect", or any other action means.

This deliberately does not impose a player model, tile grid, inventory, camera, input device, interaction distance, UI prompt or genre. Target selection and range/visibility checks belong to the game or a separately selected query/physics capability. The Rust module remains temporary bootstrap code. The Arqon-authored `.arq` item API now exposes compact and extended definitions, tags, scalar properties, named actions and action parameters; the Rust registry remains a separate bootstrap implementation and is not the public Arqon data model.


## Generic item actions

Item definitions and inventories are genre-neutral. An item action is stored as a game-defined name plus typed parameters; the Game core validates the data but does not prescribe built-in actions such as healing, attacking, equipping, mining or placing blocks. Individual games interpret their own action names.

No tile-placement or mining action exists in the Game crate. Generic item actions are only developer-supplied names and structured parameters; Game does not define their meaning.
