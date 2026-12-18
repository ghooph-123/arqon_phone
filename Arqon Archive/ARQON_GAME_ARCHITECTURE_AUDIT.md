# Arqon Game — architecture audit

**Audit scope:** the complete generic Game runtime, Arqon-authored Game library, browser host bridge, and their integration boundaries.

**Current status:** the original genre-specific Platformer Game layer has been removed from the universal runtime. The generic runtime foundation is implemented and covered by Rust, browser-host, WASM, and Windows CI. The public Game package remains **experimental**.

## 1. Required library boundaries

- **Core:** language syntax, parsing, type system, and program execution. Game must not add genre-specific Core syntax.
- **Graphics:** renderer and presentation APIs. Game owns simulation state and render descriptions; Graphics performs drawing.
- **Game:** scene/world state, entities, components, lifecycle, systems, input action mapping, snapshots, collision queries, and optional generic gameplay data helpers.
- **Network (future separate library):** sockets, transport, matchmaking, hosting, and replication transport. Game must not implement or depend on internet transport.
- **Other facilities:** audio, UI, storage, asset pipelines, and platform services remain separate libraries unless a narrow integration contract is required.

## 2. Current architecture

### Rust runtime: `arqon_game`

- `runtime`: stable entity IDs, validated 3D transforms, generic components, normalized host input, and world storage.
- `scenes`: multiple independent worlds, stable scene IDs, activation/removal, and scene-wide limits.
- `systems`: deterministic phase/priority/registration ordering, lifecycle hooks, structured runtime events, and bounded event queue.
- `session`: integrated GameSession lifecycle, simulation clock, input evaluation, scheduler execution, events, snapshots, and render extraction.
- `snapshot`: versioned snapshot validation, bounded encoding, decoding, and restore.
- `input`: named contexts, priority, button/axis bindings, and resolved action frames.
- `collision` and `physics`: validated 2D/3D shape queries, transform-aware colliders, and bounded discrete overlap detection.
- `render`: renderer-neutral 2D primitives, image/sprite assets, bounded tilemap expansion, and deterministic scene render extraction; the browser host culls offscreen tilemap cells for explicit camera renders.
- `inventory`, `objects`, `interactions`, and `camera`: optional reusable helpers; none is required by every game.

### Arqon-authored API: `libraries/game.arq`

The public library exposes generic scene/session/entity operations, components, transforms, input actions, snapshots, rendering helpers, collision math, inventory/item data, objects, events, and interaction requests.

The library uses ordinary Arqon syntax. The Rust runtime and host bridge provide native operations behind the Arqon-authored facade.

### Browser host: `arqon_web`

The browser host supplies the `native_game_runtime_*`, `native_game_input_*`, item registry, inventory, and interaction operations to the Engine. It owns the browser-side GameSession and translates renderer-neutral scene data, including image and sprite-atlas commands, into the Graphics command protocol.

### Graphics integration

Graphics is optional:
- Logic-only programs may import `lib game`.
- Programs that call Game's Graphics drawing facade import `lib graphics` before `lib game`.

Game does not replace Graphics or own a Canvas/WebGL renderer.

## 3. Lifecycle and consistency rules

- A GameSession requires an active scene before start.
- Start validates the complete scene manager.
- Each running frame checks scene-manager limits, validates normalized input and mappings, runs systems in deterministic order, validates the active world before and after the system phase, and advances the clock only on success.
- Reset clears timing, queued events, and last resolved actions while preserving scenes, systems, and input configuration. Every system receives `on_reset`.
- Snapshot restore validates the complete snapshot, restores scenes and timing, clears pending events/actions, and calls `on_restore(restored_frame)` on each system.
- Systems that keep private state must implement lifecycle hooks when that state needs reset or reconciliation.
- Built-in interaction and collision systems stage their event-queue changes and commit only after successful processing.
- A custom GameSystem must validate its preconditions before mutation and must not leave partial world changes if it returns an error. The scheduler validates the world after each complete system phase but does not clone the entire world for rollback.

## 4. Resource and input limits

| Area | Current limit |
|---|---:|
| Scenes per manager | 4,096 |
| Entities across one scene manager | 1,000,000 |
| Systems per scheduler | 4,096 |
| Input contexts | 4,096 |
| Input bindings across contexts | 65,536 |
| Input entries per frame collection | 4,096 |
| Entity component payload | 1 MiB each |
| Entity component storage | 4 MiB total |
| Runtime events | 65,536 and 16 MiB aggregate |
| One runtime event payload | 1 MiB |
| Encoded snapshot | 16 MiB |
| Collision colliders per frame | 1,414 |
| Collision candidate-pair checks per frame | 1,000,000 |
| Render items | 1,000,000 |
| Graphics command stream | 16 MiB / 65,536 commands |
| Desktop Graphics windows | 4 simultaneous |
| Unique image URLs per Graphics window | 16 |
| Decoded image pixels per image | 4,000,000 |
| Game object instances | 100,000 |
| Inventory slots | 256 |

Collision coordinates and dimensions are additionally bounded to keep floating-point distance arithmetic finite. Engine source, token, list, text, loop, and output limits are documented in `ENGINE_COMPLETION_PLAN.md` and `ARQON_SPEC.md`.

## 5. CI coverage

The repository workflows are expected to check:
- Engine unit tests and canonical Arqon example integration tests.
- Game runtime unit tests and the foundation example.
- Browser Game host integration tests.
- Full Game capability program through the WASM runtime.
- Web Studio, Desktop Studio, and Graphics Studio JavaScript syntax.
- Windows Engine/Game/Studio integration.
- Website preparation and Pages deployment (deployment only from `main`).

A workflow result is evidence only for the exact commit it checked. A skipped, cancelled, pending, or missing run is not a pass.

## 6. Remaining product limitations

These are known scope limitations, not defects in the generic runtime contract:

1. **Game maturity:** the package remains experimental; it is not a complete production game engine.
2. **Desktop Game host:** Game currently targets Web. Desktop Studio is an editor/runtime shell, not a native game-window backend.
3. **Rendering:** Graphics is 2D. Game renders 2D primitives, images, and sprite-atlas regions with entity translation, rotation, scale, and an explicit camera state through `game_runtime_render_camera`; 3D rendering and a full autonomous Studio game loop are not implemented.
4. **Physics:** the optional fixed-step 2D rigid-body system integrates velocity, acceleration, and gravity and resolves discrete AABB/circle contacts; overlap events can be drained from Arqon. Constraints, continuous collision detection, angular dynamics, rotated box colliders, and a built-in character controller are not implemented.
5. **Scene loading:** scene activation is explicit. Async streaming, transition effects, additive scene layers, and asset lifecycle management are not implemented.
6. **Input devices:** Game receives normalized host input. Studio does not yet provide a full device-mapping UI.
7. **System rollback:** custom systems own their internal state and must obey the update contract; the scheduler does not copy a potentially large world every frame to provide automatic rollback.
8. **Network:** no sockets, multiplayer hosting, matchmaking, or replication transport. These belong to a future separate Network library.
9. **Self-hosting:** Engine, Game runtime, and host integrations are still substantially implemented in Rust. Arqon is not yet self-hosted.

## 7. Architecture decisions

- Genre-specific mechanics must be authored by each game or optional library, not embedded in the universal runtime.
- Inventory, object data, interactions, and camera helpers are optional; they are not mandatory world behavior.
- Network transport must remain outside Game.
- Graphics remains a separate presentation library.
- Changes to the public API must update `libraries/GAME.md`, `libraries/manifest.json`, examples, and integration tests together.
- Changes to runtime limits must update tests and the documentation in the same change.
