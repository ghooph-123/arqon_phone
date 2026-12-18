# Arqon Game

## Current library entry point

Use `lib game` to load the Game API. Game simulation, scenes, entities, input, events, inventory, and snapshots do not require Graphics.

The 2D drawing facade delegates to the Graphics library. Import Graphics before Game when using drawing functions:

```arq
lib graphics
lib game
```

The public `.arq` surface contains a genre-neutral 2D rendering facade, camera and collision utilities, plus a browser-hosted generic scene/entity runtime:

| Function | Purpose |
|---|---|
| `game_window(title, width, height)` | Configure the drawing surface |
| `game_frame_clear(color)` | Clear the frame |
| `game_draw_rect(x, y, width, height, color)` | Draw a filled rectangle |
| `game_draw_circle(x, y, radius, color)` | Draw a filled circle |
| `game_draw_line(x1, y1, x2, y2, width, color)` | Draw a line |
| `game_draw_text(x, y, size, color, value)` | Draw text |
| `game_frame_present()` | Present the completed frame |
| `game_camera_new(width, height, smoothing)` | Create a camera state |
| `game_camera_valid(camera)` | Validate a camera state |
| `game_camera_follow(camera, target_x, target_y, delta)` | Return an updated camera that follows a target |
| `game_camera_world_to_screen(camera, x, y)` | Convert world coordinates to screen coordinates |
| `game_camera_screen_to_world(camera, x, y)` | Convert screen coordinates to world coordinates |
| `game_camera_visible_tile_bounds(camera, tile_size, margin)` | Calculate inclusive visible tile bounds |
| `game_event_queue_count(queue)` / `game_event_queue_has(queue, name)` / `game_event_queue_find(queue, name)` | Inspect queued events without removing them; `find` returns `[found, event, index]` |
| `game_interaction_request_accept/reject/cancel(request)` | Resolve a pending interaction request with the corresponding status |
| `game_runtime_scene(name)` / `game_runtime_scene_activate(id)` / `game_runtime_scene_remove(id)` | Create, activate, and remove scenes |
| `game_runtime_scene_count()` / `game_runtime_scene_active()` | Query scene count and active scene ID |
| `game_runtime_start/pause/resume/stop()` | Control the simulation session lifecycle |
| `game_runtime_step(delta, down, pressed, released, axes)` | Advance one frame with normalized host input |
| `game_input_context`, `game_input_bind_button`, `game_input_bind_axis` | Map host-neutral controls to game-defined actions |
| `game_input_down`, `game_input_pressed`, `game_input_released`, `game_input_axis` | Read resolved actions for the most recent simulation frame |
| `game_runtime_entity(name)` and entity helpers | Spawn, move, tag, activate, and remove generic entities |
| `game_runtime_entity_set_transform/transform(id)` | Set or read position, quaternion rotation, and scale |
| `game_runtime_entity_component_set/get/remove` | Store and query game-owned JSON-compatible component values |
| `game_runtime_entity_draw_rect/circle/line/text` | Attach renderer-neutral 2D primitives to entities |
| `game_runtime_render_frame()` | Extract the active scene's sorted renderer-neutral draw list as JSON text |
| `game_runtime_render_camera(camera)` | Render the active scene through a camera state returned by `game_camera_new` / `game_camera_follow` |
| `game_runtime_entity_draw_image(id, width, height, url, layer)` | Render an image asset using the entity transform |
| `game_runtime_entity_draw_sprite(id, sx, sy, sw, sh, width, height, url, layer)` | Render a source rectangle from a sprite atlas |
| `game_runtime_entity_draw_animated_sprite(id, frame_width, frame_height, frame_count, fps, width, height, url, layer)` | Render a looping horizontal sprite animation |
| `game_runtime_entity_draw_tilemap(id, columns, rows, tile_size, atlas_tile_size, atlas_columns, tiles, url, layer)` | Render a bounded row-major tilemap from an atlas; tile ID 0 is transparent |
| `game_physics_enable(gravity_x, gravity_y)` | Register the optional 2D rigid-body solver before starting the session |
| `game_collision_enable()` | Register discrete overlap detection and publish `game.collision.overlap` events |
| `game_runtime_events()` | Drain queued events as `[kind, payload_json, frame]` tuples |
| `game_item_register(id, name, stackable, max_stack)` | Register a game-defined item for runtime inventories |
| `game_runtime_entity_inventory_create/insert/remove/count/slots(...)` | Attach and operate on an entity's bounded inventory |
| `game_runtime_entity_interactable(id, actions)` | Mark an entity as accepting a named set of interaction actions |
| `game_interactions_enable()` | Register validation for interaction requests |
| `game_runtime_interact(request_id, source_id, target_id, action, payload_json)` | Queue a generic interaction request for validation |
| `game_runtime_entity_collider_aabb/circle(...)` | Attach an axis-aligned box or circle collider; a collider without a body is static |
| `game_runtime_entity_rigidbody2d(...)` | Attach mass, velocity, restitution, friction, gravity scale, and static/dynamic state |
| `game_runtime_entity_body_acceleration(id, x, y)` | Set persistent per-body acceleration |
| `game_runtime_snapshot()` / `game_runtime_restore(snapshot)` | Save and restore scenes, entities, components, and simulation timing |

Camera state is a five-value Arqon list: `[x, y, viewport_width, viewport_height, smoothing]`. Camera functions return a new state rather than mutating the input list. Invalid camera parameters or invalid operations return an empty list; validate inputs with `game_camera_valid` before using a state. Smoothing uses the same exponential follow behavior as the bootstrap camera implementation.

The Arqon Engine integration test executes these functions from the actual `game.arq` library and checks their results. The complete falling-body example is available in `game_physics_example.arq`; the browser-host integration suite executes that file against the real Game and Graphics libraries. The inventory and interaction example is `game_inventory_interaction_example.arq`; the browser-host integration suite executes it against the real Game library. The image/sprite example is `game_sprite_example.arq` and uses the local pixel-art atlas at `site/assets/game_sprite_sheet.svg`. The animated sprite example is `game_animated_sprite_example.arq`; it uses a four-frame walk cycle at `site/assets/game_walk_cycle.svg`. The tilemap example is `game_tilemap_example.arq` and uses the same four-entry atlas.

## Runtime bridge (0.15.0)

The browser host now connects Arqon-authored scene and entity calls to `GameSession`. The host supplies normalized button and axis frames; Arqon code defines input contexts and action names. Action state is available after each successful simulation step. Generic components accept numbers, text, booleans, and nested lists; objects read back as JSON text. Missing components return an empty list.

The renderer-neutral frame contains active entities with visible shape, text, image, static/animated sprite, and tilemap components, sorted by layer and stable entity ID. The browser bridge applies entity translation, quaternion-derived 2D rotation, and scale as a scoped Graphics transform. `game_runtime_render_camera(camera)` additionally projects world positions into viewport coordinates; pass the five-value camera state returned by `game_camera_new` or `game_camera_follow`. The camera viewport dimensions and smoothing are validated by the host. Snapshot data is versioned and validated before restore; systems and input-device state are intentionally not serialized.

The browser bridge is an explicit frame-stepping API, not an autonomous continuous loop. It does not yet provide native Windows game windows, a GPU backend, a 3D renderer, continuous collision detection, constraints, or angular rigid-body dynamics. The optional 2D solver uses semi-implicit Euler integration and discrete impulse response for axis-aligned boxes and circles. Enable it once with `game_physics_enable` before starting the session. Image and sprite renderables use the entity's position, rotation, scale, depth, and layer. Asset URLs must be HTTP(S) or local asset paths; sprite source coordinates are measured in source-image pixels. The browser Graphics layer performs the actual image loading and caching. Animated sprites use the Graphics frame clock, loop horizontally through the declared frame count, and accept 1–60 FPS; they preserve the same entity transforms and layer ordering. Tilemaps use a flat row-major list, with 0 as an empty cell and positive one-based atlas tile IDs. Grid dimensions are limited to 256 per axis and 10,000 cells total to match Arqon's list limit; each non-empty cell expands to a Graphics sprite command. When rendered through `game_runtime_render_camera(camera)`, tilemap cells outside the camera viewport are culled using the entity position, rotation, and scale. The full tilemap data is still retained and expanded per render; chunk streaming is not implemented.

The browser host runs physics at a fixed 1/60-second step, executes at most 8 substeps per host frame, and retains unprocessed time in a bounded accumulator (2 seconds maximum). Colliders without a rigid body are treated as static; sensor colliders do not receive physical response. Call `game_collision_enable` before starting to publish overlap events; call `game_runtime_events` to drain them. Register item definitions with `game_item_register` before inserting items. Entity inventories are stored as components and are included in Game snapshots; item definitions live in the browser host registry, so register them again during startup before restoring a saved inventory. `game_interactions_enable` registers the generic request validator; `game_runtime_interact` queues a request and the next simulation step emits accepted or rejected events, which are read through `game_runtime_events`.

The library contains no prebuilt player, world, item catalog, block, enemy, objective, or genre-specific action. It exposes generic runtime, inventory, interaction, physics, image/sprite rendering, and other 2D primitives; each game defines its own content, rules, state, and behavior.


## Events and object interactions

The Arqon-authored event layer uses plain list values and a bounded FIFO queue:

- game_event_new(name, source_id, target_id, payload, timestamp) creates a validated event: [name, source_id, target_id, payload, timestamp].
- game_event_queue_new() creates an empty queue.
- game_event_queue_push(queue, event) returns [True, updated_queue, ""] or [False, original_queue, error].
- game_event_queue_take(queue, name) removes the first matching event and returns [True, event, remaining_queue]; a miss returns [False, [], original_queue].
- Queues are capped at 1024 events. Event payloads may be numbers, text, booleans, or lists.

Interactions use explicit request state:

- game_interaction_request_new(id, source_id, target_id, action, payload) creates a pending request.
- game_interaction_request_transition(request, status) allows one transition from pending to accepted, rejected, or cancelled.
- game_interaction_request_event(request, timestamp) converts an accepted request into an event named interaction:<action>. Unaccepted or invalid requests return an empty list.

These helpers are deterministic data operations. They do not silently execute game-specific actions; the game decides whether to accept a request and what to do when its event is consumed. The browser runtime bridge also exposes `game_interactions_enable`, `game_runtime_entity_interactable`, and `game_runtime_interact`. The generic InteractionSystem validates that both entities exist and that the target allows the requested action, then emits `game.interaction.accepted` or `game.interaction.rejected`; it does not execute the action itself.

## Architecture

Game's public API and reusable behavior are being authored in Arqon. Graphics performs drawing. A future internal Host backend will provide platform services such as native windows, input events, and GPU/device access. Developers should not need to write Rust to use Game.

The Rust Game runtime provides generic session, storage, scheduling, validation, lifecycle hooks, snapshots, and host-bridge machinery. Game-specific behavior and reusable public helpers remain authored in Arqon.


## Generic items and inventory

The Arqon-authored item API supports both the original compact definition and an extended metadata definition.

- `game_item_definition_new(id, name, stackable, max_stack)` keeps the compact four-value format.
- `game_item_definition_new_full(id, name, stackable, max_stack, tags, properties, actions)` creates an extended definition.
- Tags are a list of strings. `game_item_definition_has_tag(definition, tag)` checks them case-insensitively.
- Properties are `[key, scalar_value]` pairs. Values may be numbers, text or booleans. `game_item_definition_find_property(definition, key)` returns `[True, value]` or `[False, []]`.
- Actions are `[name, parameter_pairs]` entries. `game_item_definition_find_action(definition, name)` returns `[True, action]` or `[False, []]`.
- Property and action parameter keys must be non-empty text; metadata collections have explicit size limits.

Inventories accept both compact and extended item definitions. The Game core stores and validates action names and parameters but does not assign them built-in meanings. A game-specific module interprets actions such as `restore_health`, `open_gate`, `place_tile` or `activate_device`. The browser host adds entity inventory operations: create a bounded inventory, insert/remove a complete amount atomically, query item counts, and read slot contents. Inventory components are snapshot-safe. The item registry itself is host-level runtime configuration and must be rebuilt from game code before restoring snapshots in a fresh host.


## Arqon-authored collision API (0.3.0)

The Game library now authors collision-shape validation, all supported 2D/3D overlap pairs, and transform-aware collider geometry in `game.arq`. Shape values are ordinary lists, so game code can inspect and extend them without Rust types:

- `game_aabb2`, `game_circle2`, `game_aabb3`, `game_sphere3`
- `game_collision_shape_valid`
- `game_collision_overlap_result` — returns `[True, overlaps]` or `[False, error_message]`
- `game_collider_world_shape` — applies translation, offset, scale, and the current rotation restrictions.

The API retains inclusive touching-boundary behavior, rejects invalid dimensions and negative extents/radii, rejects cross-dimensional comparisons, and enforces uniform scale for circles/spheres. The Rust collision and physics modules remain the runtime integration layer; the optional 2D rigid-body system is now reachable through the Arqon Game browser API.


## Runtime safety limits

The current Rust runtime enforces limits for scene count (4,096), total entities across one scene manager (1,000,000), scheduler systems (4,096), input contexts (4,096), total input bindings (65,536), queued events (65,536 and 16 MiB aggregate payload), one event payload (1 MiB), encoded snapshots (16 MiB), collision candidate checks (1,000,000 per frame), and render command output (16 MiB). Entity component payloads are limited to 1 MiB each and 4 MiB per entity. These are safety ceilings, not performance guarantees.

System-private state is not serialized in snapshots. Custom systems receive `on_reset` and `on_restore(restored_frame)` lifecycle hooks and must reconcile their own state. Custom systems must not leave partial world mutations when returning an error.
