# Arqon Game

## Current library entry point

Connect the library with:

```arq
lib game
```

The current public `.arq` surface provides a small, genre-neutral 2D rendering facade over Graphics:

| Function | Purpose |
|---|---|
| `game_window(title, width, height)` | Configure the drawing surface |
| `game_frame_clear(color)` | Clear the frame |
| `game_draw_rect(x, y, width, height, color)` | Draw a filled rectangle |
| `game_draw_circle(x, y, radius, color)` | Draw a filled circle |
| `game_draw_line(x1, y1, x2, y2, width, color)` | Draw a line |
| `game_draw_text(x, y, size, color, value)` | Draw text |
| `game_frame_present()` | Present the completed frame |

A complete runnable example is in `game_example.arq`.

## Important current limitations

This is the first public Game-to-Graphics connection, not the completed Game runtime. It currently provides immediate 2D drawing only. It does not yet expose generic scene/entity/component authoring, a continuous game loop, normalized input, physics simulation, 3D rendering, or standalone Windows game windows.

The older `g_touch_*` and `g_platformer_start` functions remain temporarily for compatibility with existing experiments. They are legacy interfaces, not the direction of the universal Game API.

## Architecture

Game's public API and reusable behavior are being authored in Arqon. Graphics performs drawing. A future internal Host backend will provide platform services such as native windows, input events, and GPU/device access. Developers should not need to write Rust to use Game.

The Rust Game runtime remains a temporary bootstrap implementation while the Arqon-authored API and host bridge are brought online.
