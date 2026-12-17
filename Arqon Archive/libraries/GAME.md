# Arqon Game

## Current library entry point

Connect the library with:

```arq
lib game
```

The public `.arq` surface currently contains a genre-neutral 2D rendering facade over Graphics and an Arqon-authored 2D camera utility:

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

Camera state is a five-value Arqon list: `[x, y, viewport_width, viewport_height, smoothing]`. Camera functions return a new state rather than mutating the input list. Invalid camera parameters or invalid operations return an empty list; validate inputs with `game_camera_valid` before using a state. Smoothing uses the same exponential follow behavior as the bootstrap camera implementation.

The Arqon Engine integration test executes these functions from the actual `game.arq` library and checks their results.

## Important current limitations

This is the first public Game-to-Graphics connection, not the completed Game runtime. It currently provides immediate 2D drawing only. It does not yet expose generic scene/entity/component authoring, a continuous game loop, normalized input, physics simulation, 3D rendering, or standalone Windows game windows. It ships no sample gameplay or genre templates.

The library contains no prebuilt player, world, item, block, enemy, objective, or genre-specific action. It only exposes reusable drawing calls; each game defines its own content, rules, state, and behavior.

## Architecture

Game's public API and reusable behavior are being authored in Arqon. Graphics performs drawing. A future internal Host backend will provide platform services such as native windows, input events, and GPU/device access. Developers should not need to write Rust to use Game.

The Rust Game runtime remains a temporary bootstrap implementation while the Arqon-authored API and host bridge are brought online.


## Generic items and inventory

The generic item and inventory data structures store only developer-defined identifiers, metadata, stack limits, and action names with parameters. The Game core ships no sample items, categories, or predefined action meanings.

The Game core treats an action as a name plus structured parameters. It does not decide what actions such as `restore_health`, `open_gate`, `place_tile` or `activate_device` mean. A game-specific module interprets those names. The current Rust implementation is still temporary bootstrap code; the public Arqon-authored item API remains future work.


## Arqon-authored collision API (0.3.0)

The Game library now authors collision-shape validation, all supported 2D/3D overlap pairs, and transform-aware collider geometry in `game.arq`. Shape values are ordinary lists, so game code can inspect and extend them without Rust types:

- `game_aabb2`, `game_circle2`, `game_aabb3`, `game_sphere3`
- `game_collision_shape_valid`
- `game_collision_overlap_result` — returns `[True, overlaps]` or `[False, error_message]`
- `game_collider_world_shape` — applies translation, offset, scale, and the current rotation restrictions.

The API retains inclusive touching-boundary behavior, rejects invalid dimensions and negative extents/radii, rejects cross-dimensional comparisons, and enforces uniform scale for circles/spheres. The Rust collision and physics modules remain as bootstrap/runtime integration while parity and host execution are developed; they have not been deleted.
