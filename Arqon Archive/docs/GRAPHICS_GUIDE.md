# Arqon Graphics 2D

Graphics — библиотека 2D-рисования для Arqon Studio Web и Desktop. Она работает поверх Engine и не меняет Core.

Подключение:
```arq
lib graphics
```

Координаты задаются от левого верхнего угла. Углы вращения и дуг задаются в градусах. Цвета принимают CSS-форматы: HEX, RGB, RGBA и именованные цвета.

## Окно и вывод кадра
- `g_window(title, width, height)` — открыть окно/сцену.
- `g_clear(color)` — залить фон и очистить предыдущий кадр.
- `g_present()` — вывести подготовленный буфер на экран.

## Фигуры
- `g_rect(x, y, width, height, color)`
- `g_rect_outline(x, y, width, height, line_width, color)`
- `g_round_rect(x, y, width, height, radius, color)`
- `g_circle(x, y, radius, color)`
- `g_circle_outline(x, y, radius, line_width, color)`
- `g_ellipse(x, y, radius_x, radius_y, color)`
- `g_ellipse_outline(x, y, radius_x, radius_y, line_width, color)`
- `g_triangle(x1, y1, x2, y2, x3, y3, color)`
- `g_line(x1, y1, x2, y2, width, color)`
- `g_arc(x, y, radius, start_degrees, end_degrees, line_width, color)`

## Кривые и градиенты
- `g_quadratic(x1, y1, control_x, control_y, x2, y2, line_width, color)` — квадратичная кривая Безье.
- `g_bezier(x1, y1, c1x, c1y, c2x, c2y, x2, y2, line_width, color)` — кубическая кривая Безье.
- `g_gradient_rect(x, y, width, height, color_start, color_end)` — вертикальный градиент.

## Текст и стили
- `g_text(x, y, size, color, value)`
- `g_text_align("left" | "center" | "right")`
- `g_font(family, weight)`
- `g_alpha(opacity)` — прозрачность от 0 до 1.
- `g_shadow(color, blur, offset_x, offset_y)` — тень.

## Трансформации и состояние
- `g_translate(x, y)`, `g_rotate(degrees)`, `g_scale(x, y)`
- `g_reset_transform()`
- `g_camera(x, y, zoom)`
- `g_clip_rect(x, y, width, height)`
- `g_push_state()` / `g_pop_state()` — сохранить и восстановить состояние Canvas.

## Изображения и спрайты
- `g_image(x, y, width, height, url)` — вывести изображение.
- `g_sprite(source_x, source_y, source_width, source_height, x, y, width, height, url)` — вывести фрагмент изображения.
- `g_animated_sprite(frame_width, frame_height, frame_count, fps, x, y, width, height, url)` — циклическая анимация спрайт-листа. Кадры читаются слева направо, затем со следующей строки. FPS ограничивается диапазоном 1–60.

URL изображения должен быть доступен WebView/браузеру и разрешать загрузку с текущего источника (CORS). Локальный менеджер ресурсов, ввод мыши/клавиатуры, аудио и 3D не входят в эту версию Graphics.

## Пример
Запусти `examples/15_graphics_advanced.arq` в Studio. Пример демонстрирует основные фигуры, градиенты, кривые, прозрачность, трансформации и текст.
