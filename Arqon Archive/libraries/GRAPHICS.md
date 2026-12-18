# Arqon Graphics

Graphics is a 2D drawing library for Arqon. Its API is exposed through `lib graphics` and is rendered by the browser editor and Arqon Studio Desktop.

## Coordinate system

- The origin `(0, 0)` is at the top-left corner.
- X increases to the right; Y increases downward.
- Coordinates and sizes use logical pixels. Web and Desktop renderers scale the backing canvas for high-density displays.
- Drawing commands are processed in the order they are called.
- Colors use CSS color values such as `"#ffffff"`, `"#222"`, or `"rgba(0,0,0,0.5)"`.

## Window and frame

| Function | Arguments | Purpose |
|---|---|---|
| `g_window(title, width, height)` | title, width, height | Creates or configures the drawing window. |
| `g_clear(color)` | color | Clears the drawing surface and fills it with a background color. |
| `g_present()` | none | Presents the current backbuffer to the visible surface. |

## Shapes and paths

| Function | Arguments | Purpose |
|---|---|---|
| `g_rect(x, y, width, height, color)` | x, y, width, height, color | Filled rectangle. |
| `g_rect_outline(x, y, width, height, line_width, color)` | x, y, width, height, line width, color | Rectangle outline. |
| `g_round_rect(x, y, width, height, radius, color)` | x, y, width, height, radius, color | Filled rounded rectangle. |
| `g_round_rect_outline(x, y, width, height, radius, line_width, color)` | rounded rectangle, radius, line width, color | Rounded rectangle outline. |
| `g_circle(x, y, radius, color)` | center x/y, radius, color | Filled circle. |
| `g_circle_outline(x, y, radius, line_width, color)` | center x/y, radius, line width, color | Circle outline. |
| `g_ellipse(x, y, radius_x, radius_y, color)` | center x/y, radii, color | Filled ellipse. |
| `g_ellipse_outline(x, y, radius_x, radius_y, line_width, color)` | center x/y, radii, line width, color | Ellipse outline. |
| `g_triangle(x1, y1, x2, y2, x3, y3, color)` | three points, color | Filled triangle. |
| `g_line(x1, y1, x2, y2, width, color)` | two points, width, color | Straight line. |
| `g_arc(x, y, radius, start_degrees, end_degrees, line_width, color)` | center, radius, start/end angles, line width, color | Arc measured in degrees. |
| `g_quadratic(x1, y1, control_x, control_y, x2, y2, line_width, color)` | start, control point, end, line width, color | Quadratic Bézier curve. |
| `g_bezier(x1, y1, control1_x, control1_y, control2_x, control2_y, x2, y2, line_width, color)` | start, two control points, end, line width, color | Cubic Bézier curve. |
| `g_gradient_rect(x, y, width, height, color_start, color_end)` | rectangle, start/end colors | Vertical color gradient. |

## Text

| Function | Arguments | Purpose |
|---|---|---|
| `g_text(x, y, size, color, value)` | position, size, color, text | Draws text. The Y coordinate is the alphabetic baseline. |
| `g_text_align(align)` | `left`, `center`, `right`, `start`, or `end` | Sets horizontal text alignment. |
| `g_font(family, weight)` | font family, weight | Sets the font family and weight. Supports CSS generic families, comma-separated fallbacks, and weights such as `normal`, `bold`, or `100`–`900`. |

## Images, sprites, and asset lifecycle

| Function | Arguments | Purpose |
|---|---|---|
| `g_image(x, y, width, height, url)` | destination rectangle, URL | Draws an image scaled to the destination rectangle. |
| `g_sprite(source_x, source_y, source_width, source_height, x, y, width, height, url)` | source rectangle, destination rectangle, URL | Draws a cropped region of an image. |
| `g_animated_sprite(frame_width, frame_height, frame_count, fps, x, y, width, height, url)` | frame size, frame count, FPS, destination rectangle, spritesheet URL | Animates row-major frames from a spritesheet. FPS is limited to 1–60; frame count is limited to the number of complete frames in the sheet. |

Images load asynchronously and are cached by URL. A failed load or an image exceeding the pixel budget is reported in the visible output panel and the developer console. The cache is bounded to 16 unique URLs and 4 million decoded pixels per image.

| Function | Arguments | Purpose |
|---|---|---|
| `g_preload_image(url)` | asset URL | Starts loading an image before its first draw command. |
| `g_retry_image(url)` | asset URL | Discards the cached entry and retries loading the URL. Use after fixing a failed or replaced asset. |
| `g_clear_image_cache()` | none | Releases all cached image objects. Use when changing levels or replacing an asset set. |

Preloading is asynchronous: a preloaded image is drawn once loading completes. The renderer schedules a redraw when the image finishes loading. Retry and cache-clear commands are processed in drawing-command order. The complete lifecycle example is `graphics_asset_lifecycle_example.arq`.

## State, transforms, and effects

| Function | Arguments | Purpose |
|---|---|---|
| `g_alpha(opacity)` | opacity from 0 to 1 | Sets global drawing opacity. |
| `g_shadow(color, blur, offset_x, offset_y)` | color, blur, X/Y offset | Sets the drawing shadow. |
| `g_backdrop_blur(x, y, width, height, radius, blur)` | region, corner radius, blur strength | Blurs the already-drawn scene inside a rounded region. |
| `g_glass_panel(x, y, width, height, radius, blur, tint, opacity, border_color, border_width)` | geometry, blur, tint, opacity, border | Draws a rounded translucent panel with backdrop blur and a subtle outline. |
| `g_translate(x, y)` | X/Y offset | Moves the drawing origin. |
| `g_rotate(degrees)` | angle in degrees | Rotates subsequent drawing. |
| `g_scale(x, y)` | X/Y scale | Scales subsequent drawing. |
| `g_reset_transform()` | none | Resets the transform to the logical canvas coordinate system. |
| `g_camera(x, y, zoom)` | camera center, zoom | Centers the view on a world coordinate and applies zoom. |
| `g_clip_rect(x, y, width, height)` | clipping rectangle | Clips subsequent drawing to a rectangle. |
| `g_clip_round_rect(x, y, width, height, radius)` | rounded clipping rectangle | Clips subsequent drawing to a rounded rectangle; use inside `g_push_state()` / `g_pop_state()`. |
| `g_push_state()` | none | Saves the current drawing state. |
| `g_pop_state()` | none | Restores the most recently saved drawing state. |

## Example

```arqon
lib graphics

call g_window("Arqon Graphics", 800, 600)
call g_clear("#151820")

call g_font("Arial, sans-serif", "bold")
call g_text_align("center")
call g_text(400, 90, 32, "#ffffff", "Hello, Arqon")

call g_gradient_rect(150, 150, 500, 220, "#315a8a", "#111827")
call g_round_rect(250, 220, 300, 90, 18, "#ffffff")
call g_glass_panel(220, 340, 360, 120, 22, 14, "#ffffff", 0.12, "rgba(255,255,255,0.35)", 1)
call g_text(400, 275, 22, "#111111", "Graphics is running")

call g_present()
```

The browser and Desktop renderers share the same drawing API and command protocol. Their renderer-specific checks are run in GitHub Actions.

## Liquid Glass surfaces

Draw the scene behind a glass surface first. Then call `g_glass_panel` so the renderer can sample and blur the already-rendered pixels beneath the panel. The tint opacity is clamped to 0–1, and backdrop blur is clamped to a safe maximum by the renderer. Use `g_shadow` before the panel for depth and `g_round_rect_outline` for additional edge highlights. Backdrop blur is a screen-space effect and is intended for interface panels rather than world-space objects.
