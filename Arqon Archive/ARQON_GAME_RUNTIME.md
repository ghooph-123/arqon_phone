# Arqon Game Runtime — architecture and current boundaries

**Current status — 18 December 2026**

The generic Game runtime is integrated into Core 1.1 and exposed through the Arqon-authored `game` library (version 0.7.0). The library is experimental and currently supported by the WebAssembly host only.

The old genre-specific platformer/tile-world implementation has been removed. The current architecture is a reusable runtime foundation rather than a prebuilt game genre.

## Architecture

| Layer | Responsibility |
|---|---|
| Arqon library | Public `.arq` functions and readable Game API |
| Game Rust crate | Runtime state, scenes, entities, transforms, systems, input, snapshots, collision, inventory, interactions, and render data |
| Web host | Registers native Game functions and bridges them to the runtime |
| Graphics library | Optional 2D drawing command facade |
| Browser renderer | Consumes the renderer-neutral Graphics command stream |

The Game crate is deliberately separated from the Web host. The runtime can be tested natively; browser-specific behavior stays in `arqon_web`.

## Implemented runtime areas

- **Sessions:** ready, running, paused, and stopped lifecycle; explicit frame stepping; elapsed-time and frame counters.
- **Scenes:** scene creation, insertion, activation, removal, stable IDs, and active-scene access.
- **Entities:** stable IDs, names, active state, tags, transforms, and JSON-backed components.
- **Transforms:** validated 3D position, quaternion rotation, and scale; 2D projection for the current renderer.
- **Systems:** ordered system registration, deterministic frame context, event access, and system reset hooks.
- **Input:** bounded input frames, named contexts, button/axis bindings, priorities, and action aggregation.
- **Events:** bounded event queue with per-event and total payload budgets.
- **Snapshots:** validated scene/world snapshots with bounded JSON encoding and restoration.
- **Collision:** validated 2D/3D overlap queries and a bounded discrete collision-detection system.
- **Inventory:** item definitions, stack validation, insertion/removal, and counts.
- **Interactions:** validated interaction requests and accepted/rejected result events.
- **Rendering:** renderer-neutral 2D primitives and render-frame extraction; the Graphics library turns these into host commands.

## Resource limits

The current implementation applies explicit limits, including:

- 100,000 entities per world.
- 4 MiB metadata per entity and 64 MiB total entity metadata per world.
- 4,096 scenes and 128 MiB total scene/world metadata per session.
- 1 MiB per component payload.
- 16 MiB encoded Game snapshot.
- 100,000 render items per frame.
- 1,414 colliders in the discrete collision system.
- 16,384 total input bindings.
- 65,536 queued events, with bounded per-event and total payload sizes.

Limits are enforced at the relevant mutation, validation, serialization, or execution boundaries. They are not performance guarantees; practical limits depend on the host device.

## Explicit frame lifecycle

The Game runtime does not create an autonomous loop. A host or Arqon program controls the lifecycle:

1. Create or load scenes and entities.
2. Configure input contexts and systems.
3. Start the session.
4. Supply an input frame and call the step function.
5. Read events, render data, or a snapshot.
6. Pause, resume, stop, reset, or restore as needed.

A failed system update stops the session. The runtime does not promise transactional rollback of arbitrary custom-system mutations; custom systems should validate before mutating and implement the reset hook when they own transient state.

## Collision and physics boundary

The collision layer performs validated discrete overlap tests and emits collision events. It is not a complete rigid-body physics engine: there is no continuous collision detection, constraint solver, joints, material model, or full 3D physics simulation.

## Rendering boundary

The current renderer is 2D. Game transforms are projected into 2D render data. The runtime does not include a 3D renderer, scene graph editor, asset pipeline, animation system, or autonomous Studio game loop.

Graphics is optional: a Game program that only uses logic, entities, input, and state does not need to import Graphics. Drawing programs import `graphics` before `game`.

## Deliberately out of scope for this release

Audio, networking, multiplayer transport, a general asset manager, scripting hot reload, and a full rigid-body solver are separate future systems. They are not silently implied by the current Game API.

## Verification

The repository includes native Game Runtime tests, a foundation example, browser-host tests, and a WASM capability program that exercises scenes, components, simulation, collision, inventory, snapshot restoration, lifecycle transitions, and Graphics output. The active Linux/WASM and Windows workflows are in the repository-root `.github/workflows/` directory.

The current Game layer is an experimental foundation, not a claim that a complete production game engine is finished.
