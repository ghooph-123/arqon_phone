# Примеры программ Arqon

Примеры рассчитаны на актуальный Arqon Core v1.1. Нормативные правила находятся в `ARQON_SPEC.md`.

## Core

| Файл | Что демонстрирует |
|---|---|
| 01_hello_world.arq | вывод и базовая структура программы |
| 02_variables_and_lists.arq | переменные, изменение, списки и индексация |
| 03_functions_and_conditions.arq | функции, параметры, возврат и условия |
| 04_interactive_quiz.arq | ввод, сравнение строк и подсчёт результата |
| 05_inventory_loop.arq | циклы, списки и изменение состояния |
| 06_random_choice.arq | диапазонный и выборочный режимы random |
| 07_last_signal.arq | интерактивная программа с несколькими вводами |

## Graphics

| Файл | Что демонстрирует |
|---|---|
| 11_graphics_primitives.arq | базовые 2D-примитивы |
| 13_runtime_showcase.arq | полный набор команд Graphics |
| 15_graphics_advanced.arq | кривые, градиенты и расширенные примитивы |
| 16_liquid_glass_dashboard.arq | панели, размытие фона и скругления |
| 17_liquid_glass_command_center.arq | составной интерфейс на Liquid Glass |

## Game

- `game_capability_test.arq` — проверка возможностей универсального Game API.
- `libraries/game_example.arq` — минимальная сцена с выводом через Graphics.

Для логики Game достаточно `lib game`. Если программа использует рисование через фасад Game, подключай `lib graphics` перед `lib game`.

## Запуск и проверки

Открой пример в Arqon Studio или браузерном редакторе и нажми «Запустить». Для интерактивной викторины ответы вводятся в терминале.

Канонические регрессионные проверки:

```sh
cargo test --manifest-path arqon_engine/Cargo.toml --test examples
cargo test --manifest-path arqon_game/Cargo.toml --all-targets
cargo test --manifest-path arqon_web/Cargo.toml --all-targets
```

Эти проверки запускаются в CI вместе со сборкой WebAssembly и браузерными smoke-тестами.
