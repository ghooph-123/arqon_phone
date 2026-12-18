# Arqon Graphics 2D — 1.1.0

Graphics — стабильная библиотека 2D-рисования для Arqon Studio Web и Desktop. Она работает поверх Engine и не меняет Core.

Подключение:

```arq
lib graphics
```

Координаты задаются от левого верхнего угла: X растёт вправо, Y — вниз. Размеры и координаты измеряются в логических пикселях. Углы вращения и дуг задаются в градусах. Цвета принимают CSS-форматы: HEX, RGB, RGBA и именованные цвета.

## Окно и вывод кадра

- `g_window(title, width, height)` — создать окно и задать размеры сцены.
- `g_clear(color)` — очистить буфер и залить фон.
- `g_present()` — вывести подготовленный буфер на экран. Для обычного кадра вызывай после команд рисования.

## Фигуры

- `g_rect(x, y, width, height, color)`
- `g_rect_outline(x, y, width, height, line_width, color)`
- `g_round_rect(x, y, width, height, radius, color)`
- `g_round_rect_outline(x, y, width, height, radius, line_width, color)`
- `g_circle(x, y, radius, color)`
- `g_circle_outline(x, y, radius, line_width, color)`
- `g_ellipse(x, y, radius_x, radius_y, color)`
- `g_ellipse_outline(x, y, radius_x, radius_y, line_width, color)`
- `g_triangle(x1, y1, x2, y2, x3, y3, color)`
- `g_line(x1, y1, x2, y2, width, color)`
- `g_arc(x, y, radius, start_degrees, end_degrees, line_width, color)`

## Кривые и градиенты

- `g_quadratic(x1, y1, control_x, control_y, x2, y2, line_width, color)` — квадратичная кривая Безье.
- `g_bezier(x1, y1, control1_x, control1_y, control2_x, control2_y, x2, y2, line_width, color)` — кубическая кривая Безье.
- `g_gradient_rect(x, y, width, height, color_start, color_end)` — вертикальный градиент.

## Текст и стили

- `g_text(x, y, size, color, value)` — вывести текст; координата Y задаёт базовую линию.
- `g_text_align(align)` — горизонтальное выравнивание: `left`, `center`, `right`, `start`, `end`.
- `g_font(family, weight)` — семейство шрифта и начертание. Поддерживаются CSS generic families, списки запасных шрифтов через запятую и веса `normal`, `bold`, `100`–`900`.
- `g_alpha(opacity)` — общая прозрачность от 0 до 1.
- `g_shadow(color, blur, offset_x, offset_y)` — тень.
- `g_backdrop_blur(x, y, width, height, radius, blur)` — размыть уже нарисованную сцену внутри скруглённой области.
- `g_glass_panel(x, y, width, height, radius, blur, tint, opacity, border_color, border_width)` — готовая стеклянная панель с размытием фона, полупрозрачной заливкой и обводкой.

## Трансформации и состояние

- `g_translate(x, y)` — смещение.
- `g_rotate(degrees)` — поворот.
- `g_scale(x, y)` — масштабирование.
- `g_reset_transform()` — сбросить матрицу трансформации к логическим координатам сцены.
- `g_camera(x, y, zoom)` — центрировать вид на координате мира и применить масштаб.
- `g_clip_rect(x, y, width, height)` — ограничить область последующего рисования.
- `g_clip_round_rect(x, y, width, height, radius)` — ограничить рисование скруглённой областью; используй внутри `g_push_state()` / `g_pop_state()`.
- `g_push_state()` / `g_pop_state()` — сохранить и восстановить состояние Canvas.

## Изображения и спрайты

- `g_image(x, y, width, height, url)` — вывести изображение.
- `g_sprite(source_x, source_y, source_width, source_height, x, y, width, height, url)` — вывести выбранный фрагмент изображения.
- `g_animated_sprite(frame_width, frame_height, frame_count, fps, x, y, width, height, url)` — циклическая анимация спрайт-листа.

Кадры спрайт-листа читаются слева направо, затем со следующей строки. Число кадров ограничивается количеством полных кадров в изображении, FPS — диапазоном 1–60. Изображения загружаются асинхронно и кэшируются по URL. Ошибки загрузки выводятся в консоль разработчика.

## Совместимость

Web и Desktop реализуют один и тот же набор из 36 команд Graphics. Рендереры используют логические координаты и увеличенную плотность пикселей для чёткого отображения на HiDPI-экранах. Команды группируются и обрабатываются кадрами анимации.

Аудио, 3D, локальный менеджер ресурсов и универсальная система таймингов не входят в Graphics 1.1.0.

## Пример

Запусти `examples/15_graphics_advanced.arq` в Studio. Пример демонстрирует основные фигуры, градиенты, кривые, прозрачность, трансформации и текст. Для Liquid Glass открой `examples/16_liquid_glass_dashboard.arq`.

## Liquid Glass

Рисуй фон и декоративные элементы до стеклянных панелей: `g_glass_panel` берёт пиксели, уже находящиеся под панелью, размывает их, накладывает полупрозрачную тонировку и рисует границу. Параметр `opacity` ограничен диапазоном 0–1, а сила размытия ограничена рендерером. Для карточек и кнопок используй умеренные радиусы, тонкую светлую обводку и мягкую тень. Эффект размытия экранный, поэтому лучше подходит для интерфейсных слоёв, чем для объектов игровой сцены.
