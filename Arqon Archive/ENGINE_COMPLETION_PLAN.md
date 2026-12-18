# Arqon Engine — завершение и развитие Core

**Версия документа:** 2.2  
**Дата фиксации Core v1.0:** 2026-12-16  
**Статус:** Core v1.1 — внедрён; Linux, WASM и Windows CI пройдены  
**Репозиторий:** `ghooph-123/arqon_project`, ветка `main`  
**Проверенный commit исходников и CI:** `7b87ad0d4edd6b352d060a2381d4ff3d14c711e8`  
**Commit спецификации:** `82eb3567302088a492678da74785640a03e48fce`  
**Основной исходник:** `arqon_engine/src/lib.rs`

> Готовность означает прохождение перечисленных проверок в объявленной области поддержки. Это не обещание отсутствия любых мыслимых ошибок и не утверждение, что в язык уже входят все возможные будущие функции.

## 1. Область Core v1.0

В Core v1.0 входят только синтаксис и семантика, зафиксированные в `ARQON_SPEC.md` и реализованные в Engine:

- лексический анализ и разбор исходного текста;
- типы Number, FixedNumber, Text, Boolean и List;
- переменные, изменение значений и области видимости;
- арифметика, сравнения и логические операции;
- строки, конкатенация и интерполяция;
- списки, индексация, размер, замена, добавление и вставка;
- `say`, `inp`, `if/elif/else`, `while`, `lp`, `break`;
- функции, `call`, `ret`;
- встроенные функции `len`, `cnt`, `round`, `random`;
- контролируемые ошибки и ограничения ресурсов.

Arqon Studio и браузерная версия не являются частью семантики Engine, но их интеграция проверяется, чтобы изменения ядра не ломали поддерживаемые способы запуска.

## 2. Источники истины

1. `ARQON_SPEC.md` — правила языка, подтверждённое поведение и открытые решения.
2. `arqon_engine/src/lib.rs` — каноническая реализация.
3. `arqon_engine/Cargo.toml` — самостоятельный Cargo-манифест канонического Engine.
4. `arqon_studio/Cargo.toml` и `arqon_studio/src/main.rs` — интеграция настольной Studio.
5. `.github/workflows/engine-windows.yml` — Windows-проверки Engine и Studio.
6. `.github/workflows/build.yml` — проверка полного скрипта, WASM-сборки, WASM runtime smoke tests и публикации сайта.

Изменение утверждённого синтаксиса или семантики требует явного решения автора и обновления спецификации. Исправление дефекта должно сопровождаться регрессионным тестом.

## 3. Результат аудита исходника

Проверенный файл содержит **2 774 строки** и **59 тестов**.

В ходе аудита исправлены и усилены следующие области:

1. **Обработка паник.** В производственной части Engine не осталось вызовов `.unwrap()`, `unreachable!`, `panic!`, `todo!` или `unimplemented!`. Ожидаемые внутренние состояния, ранее выраженные через `unwrap`/ `unreachable!`, теперь возвращают контролируемые ошибки.
2. **Сравнение списков.** Числа сравниваются по числовому значению независимо от представления Number/FixedNumber. Несовместимые типы внутри списков, в том числе вложенных, дают Type Error согласно спецификации.
3. **Порядок вычисления `add`.** При вставке сначала вычисляется индекс, затем значение; после этого Engine получает актуальное состояние списка и выполняет вставку.
4. **Ограничение памяти вывода.** `say` проверяет лимит по мере формирования строки и не накапливает все аргументы заранее. Отдельно проверяется пустой `say()`, который тоже добавляет перевод строки.
5. **Аргументы вызовов.** Вызовы функций и режим выбора `random` ограничены по количеству и совокупному оценочному размеру значений.
6. **Отображение списков.** Список форматируется последовательно в один выходной буфер, без временного массива строк. Оценка размера учитывает сохранённую десятичную точность FixedNumber, чтобы многократное форматирование одного значения не обходило лимит.
7. **Лексер.** Лимит токенов проверяется непосредственно во время токенизации, до накопления неограниченного массива токенов.
8. **Диагностика.** Ошибки превышения размера списка и строковой интерполяции сохраняют строку исходного выражения.
9. **Платформенный RNG.** Источник seed выбирается условно для native и WASM прямо в каноническом исходнике. Сборка больше не требует переписывать `lib.rs` скриптом перед компиляцией.
10. **Сборка проекта.** Добавлен `arqon_engine/Cargo.toml`, поэтому зависимость `../arqon_engine` из Arqon Studio разрешается непосредственно в репозитории.

## 4. Зафиксированные ограничения ресурсов

| Ограничение | Значение |
|---|---:|
| Размер исходника | 1 000 000 байт |
| Количество токенов | 200 000 |
| Глубина скобок/разделителей | 128 |
| Глубина унарных операторов | 128 |
| Глубина цепочки возведения в степень | 128 |
| Длина цепочки операторов одного уровня | 128 |
| Глубина вызовов функций | 64 |
| Общее количество итераций циклов за запуск | 1 000 000 |
| Размер одного текстового значения | 16 MiB |
| Элементы одного списка | 10 000 |
| Оценочный размер одного списка | 16 MiB |
| Аргументы одного вызова / варианты random | 10 000 |
| Оценочный размер аргументов одного вызова / вариантов random | 16 MiB |
| Вывод одной программы | 16 MiB |

Превышение лимита должно приводить к диагностике Arqon, а не к неконтролируемой панике или переполнению стека. Изменять лимиты можно только вместе с обновлением спецификации и тестов.

## 5. Тестовое покрытие

В каноническом Engine — **59 unit-тестов**. Дополнительно добавлены **6 интеграционных тестов учебных программ** из папки `examples/`. Они покрывают обычное выполнение, ошибки, граничные значения, ресурсы, типы, списки, функции, циклы, ввод/вывод и диагностику.

Дополнительно выполняются:

- 64 000 упорядоченных троек токенов с проверкой отсутствия паники;
- 2 048 детерминированных псевдослучайных некорректных исходников с проверкой отсутствия паники;
- таблица распространённых пользовательских ошибок с проверкой ожидаемой категории;
- сквозная программа, использующая основные конструкции языка.

## 6. Фактические результаты CI

### Windows

Workflow run: `49632472021` — **success**.

Подтверждено:

- тесты Engine из проекта-архива: **59 passed, 0 failed**;
- тесты канонического `arqon_engine`: **59 passed, 0 failed**;
- `cargo check` канонического Engine: success;
- `cargo check` Arqon Studio с зависимостью на канонический Engine: success;
- ошибок компиляции и предупреждений в проверенных шагах не обнаружено.

### Браузер / WASM / Pages

Workflow run: `49632471939` — **success**.

Подтверждено:

- тесты Engine: **59 passed, 0 failed**;
- полная сквозная пользовательская программа на Rust Engine: success;
- сборка WebAssembly через `wasm-pack`: success;
- запуск собранного WASM-модуля в Node.js: success;
- runtime smoke tests проверили чтение размера и элемента списка через `nm`, добавление через `add`, ввод через `inp`, диапазон `random` и контролируемую ошибку деления на ноль;
- подготовка и загрузка сайта: success;
- GitHub Pages deployment: success.

Адрес опубликованной браузерной версии:

`https://ghooph-123.github.io/arqon_project/`

WASM runtime smoke test проверяет скомпилированный модуль и JavaScript bridge в Node.js с имитацией `window.prompt`. Это не является полным ручным тестированием интерфейса в каждом реальном браузере или на каждом устройстве. Studio прошла компиляционную проверку, но её интерактивный GUI не запускался в автоматическом тесте.

## 7. Открытые решения, не входящие в Core v1.0

Следующие темы остаются будущими решениями или возможностями и **не считаются дефектами текущего ядра**, поскольку не утверждены как обязательная часть Core v1.0:

- полная формальная EBNF/PEG-грамматика;
- политика зарезервированных имён и полный переносимый стандарт Unicode-идентификаторов;
- экспоненциальная запись чисел;
- дополнительные escape-последовательности и экранирование фигурных скобок интерполяции;
- многострочные строки и комментарии;
- неявные преобразования и отдельный Null/Void;
- локализованное сравнение строк;
- дополнительные операции списков `del`, `clear`, `cln`, `has`;
- `lp list as item` — ранее упоминалось, но не утверждено;
- единая семантика отмены ввода, EOF и пустого ввода;
- модули, импорт, пользовательские исключения, классы, асинхронность и дополнительные стандартные библиотеки;
- криптографические/статистические гарантии RNG и точная межархитектурная идентичность `f64`.

Особенно важно: в браузерном адаптере отмена `window.prompt` сейчас превращается в пустую строку; настольная Studio не предоставляет отдельную кнопку отмены ввода. Это открытая политика адаптеров, а не дефект вычислительного ядра.

Текущий парсер также допускает смешанные разделители в литерале списка, хотя нормативный стиль остаётся: запятые для однострочной записи и точки с запятой для многострочной. Не следует полагаться на смешанную запись как на гарантированную форму.

## 8. Правила после заморозки

После фиксации Core v1.0:

1. Новые языковые возможности и синтаксис не добавляются без отдельного предложения и явного одобрения автора.
2. Исправления дефектов разрешены; каждое сопровождается воспроизводящим регрессионным тестом.
3. Изменения проходят Windows-тесты, проверку канонического Engine, проверку Studio, WASM-сборку и WASM runtime smoke tests.
4. Любое изменение нормативного поведения отражается в `ARQON_SPEC.md`.
5. Изменение лимитов требует обновления раздела ресурсов и соответствующих тестов.
6. Успешная сборка сама по себе не считается доказательством корректности; обязательны тесты результата и ошибок.

## 9. Итоговый статус

**Arqon Core v1.0: ОФИЦИАЛЬНО ЗАМОРОЖЕН 16.12.2026.**

Решение о заморозке принято автором проекта 16.12.2026. С этого момента состав языка, его синтаксис, семантика и ресурсные лимиты Core v1.0 считаются зафиксированными. Новые языковые возможности относятся к будущей версии и не добавляются в Core v1.0. В рамках замороженной версии разрешены только исправления подтверждённых дефектов с регрессионными тестами; такие исправления не должны намеренно менять утверждённое поведение языка. Открытые решения из раздела 7 остаются за пределами Core v1.0.


## 10. Core v1.1 — внедрение утверждённых возможностей (17.12.2026)

Автор утвердил расширение Core v1.1. Следующие правила внедряются в канонический Engine и обе среды редактирования:

- `clear list` — очистка всего списка в памяти текущего запуска;
- `del list index` — удаление одного элемента с нулевой индексацией;
- `has(list_variable, value)` — строгая по типу и значению проверка наличия;
- `cln(value)` — копирование Number, Text, Boolean и глубокое копирование List;
- `lp list as item:` — перебор списка; прежняя форма `lp count:` остаётся;
- переменные и вызовы функций разрешены в литералах списков, в том числе `inp()`;
- выравнивание многострочных фигурных скобок проверяется лексером/парсером; `say(...)` не становится многострочным.

Состояние ветки на 17.12.2026: изменения Engine, обеих подсветок, спецификации и руководства внесены. Проверки пройдены: 84 unit-теста Engine на Linux, полная тестовая программа, сборка WASM, WASM smoke-test новых конструкций, JavaScript syntax-check; Windows CI прошёл Engine, Game Runtime, foundation example и Studio integration. Pages deploy намеренно выполняется только при push в main.

Все перечисленные изменения должны сопровождаться тестами на нормальные случаи, ошибки типов/аргументов, индексы, пустые списки, область видимости, запрет мутации и сохранение старого счётного `lp`.


---

## 11. Repository-wide reliability audit — 18 December 2026

The audit branch `audit/runtime-integrity` closes the findings discovered during a pass across the Engine, Game runtime, browser host, Desktop Studio, Graphics frontends, CI workflows, library manifests, examples, and current project documentation.

### Changes made

- Added limits for library source size, source line count, connected library count, and dependency depth.
- Added validation for resolved action frames and scene-wide resource budgets.
- Made scheduler event publication transactional across system failures; added system reset/restore hooks.
- Bounded event payloads, input contexts/bindings, collision candidate work, render output, and snapshots.
- Corrected 2D render extraction to apply entity position, rotation, scale, and depth ordering.
- Bounded browser/Desktop Graphics command history, image caches, state stacks, open windows, and pending input requests.
- Added a restrictive Desktop Studio Content Security Policy and cleanup for failed/completed input requests.
- Removed inactive duplicate workflow files and refreshed the README, library, and Game architecture documentation.
- Bumped the Service Worker cache to v31.

### Verified CI for audit commit

Audit code commit: `89406d2a7c069f83ef4020ad123b683331756da4`  
Merged into `main` by PR #6 at commit: `88c855f56ab8d5794dc252816ef4540725055ed7`

| Check | Result |
|---|---:|
| Engine unit tests — Linux | 87 passed |
| Canonical Engine example integration tests | 29 passed |
| Game Runtime unit tests — Linux | 84 passed |
| Browser host integration tests | 11 passed |
| Full Engine user-program regression | 1 passed |
| Engine unit tests — Windows | 87 passed |
| Game Runtime unit tests — Windows | 84 passed |
| Game foundation integration checks — Windows | 12 passed |
| WASM build and runtime smoke tests | Passed |
| Full Game capability program in WASM | Passed |
| Desktop Studio integration — Windows | Passed |
| Website preparation and JavaScript syntax checks | Passed |

Workflow runs: audit Linux/WASM `50278128168`; audit Windows `50278128192`; main Linux/WASM `50278799135`; main Windows `50278799315`. All completed successfully. Main deploy job `155080230728` completed successfully and published `https://ghooph-123.github.io/arqon_project/`.

### Remaining declared limitations

Game remains experimental. Custom `GameSystem` implementations must avoid partial world mutations when returning errors; the scheduler atomically commits events but does not clone the entire world for automatic rollback. The Game host remains frame-stepped, 2D, and Web-targeted; full rigid-body physics, native Desktop game windows, autonomous Studio game loops, 3D rendering, async scene streaming, and Network transport are not implemented.

These are explicit product-scope limitations. Passing CI is evidence for the tested revision and scenarios, not a mathematical proof that no undiscovered defect exists.


## 12. Game Runtime expansion — 18 December 2026

The Game Runtime was extended in three reviewed batches after the repository-wide reliability audit. These are Game/library changes; the frozen language Core v1.0 syntax and semantics were not changed.

### Merged work

- **PR #7 — camera-aware rendering:** added game_runtime_render_camera(camera) and connected camera projection to the browser Graphics bridge. Added regression coverage for viewport projection while preserving entity transform data and render ordering.
- **PR #8 — 2D rigid-body physics:** added AABB/AABB, circle/circle, and AABB/circle contact manifolds; optional rigid bodies with velocity, acceleration, gravity, mass, restitution, friction, sensors, and positional correction; Arqon wrappers for colliders and body properties; and an executable falling-body example.
- **PR #9 — collision events and fixed-step physics:** added game_collision_enable() and game_runtime_events(); added FixedStepPhysicsSystem2D with a 1/60-second browser default, up to 8 substeps per host frame, retained accumulated time, a 2-second backlog bound, and reset/restore handling. Multi-substep updates stage the world and event queue before commit.

Game library manifest version: **0.10.0**.

### Current supported Game scope

- Generic scenes, entities, components, systems, input actions, snapshots, render extraction, and 2D Graphics integration.
- Camera-aware 2D rendering through the browser host.
- Optional fixed-step 2D physics for axis-aligned boxes and circles.
- Collision overlap events available to Arqon as [kind, payload_json, frame] tuples.
- Executable example: libraries/game_physics_example.arq.

### Explicit limitations

This does not make Game a complete general-purpose engine. Continuous collision detection, constraint solving, angular rigid-body dynamics, rotated box colliders, 3D rendering/physics, native Desktop game windows, an autonomous Studio game loop, asynchronous scene streaming, and network transport remain unimplemented. The browser host remains explicitly frame-stepped.

### Verification

For PR #9 branch revision 3e8c5e250d4f582afe7d2a978c142e0ddfa9f74b, Linux CI passed Engine tests, canonical examples, Game Runtime tests, browser-host integration tests, the full Engine user-program regression, WASM build/runtime tests, website preparation, and JavaScript syntax checks. Windows CI passed Engine tests, Game Runtime tests, the Game foundation example, and Desktop Studio integration. Browser WASM cache keys were bumped to v40.

PR #9 was squash-merged into main at 4011bbd6094f5242e45721d346247f2857817db7. Main-branch verification then passed: browser build, Engine/Game/browser integration, WASM build/runtime, website preparation and deployment in run 50289243264; Windows Engine/Game/Studio checks in run 50289243265. The main deploy job completed successfully and published https://ghooph-123.github.io/arqon_project/. The latest documentation-only main commit is 01ab5f2881533b423e43f0e6cabc662dc4f7c27a.

Passing CI verifies the tested scenarios and revision; it is not proof that no undiscovered defects remain.


## 13. Runtime inventory and interaction bridge — 18 December 2026

PR #10 was squash-merged into main at 8ab141bd7f0a7dea0a66f6d9d750db3df38c3f7f.

### Added

- BrowserGameHost now owns an ItemRegistry and exposes item registration to Arqon.
- Entity inventories are stored as the arqon.inventory component. Arqon can create an inventory, atomically insert/remove complete amounts, query counts, and inspect slot contents.
- Inventory components are part of scene snapshots. Item definitions remain host-level configuration and must be registered by game code before restoring inventory snapshots in a fresh host.
- The browser host exposes Interactable components, InteractionSystem registration, and generic interaction request submission.
- InteractionSystem validates source/target availability and the target's allowed action list, then emits game.interaction.accepted or game.interaction.rejected. It deliberately does not execute game-specific behavior.
- Added libraries/game_inventory_interaction_example.arq and browser-host integration coverage for inventory atomicity, slot layout, snapshot restoration, and accepted/rejected interactions.

Game library manifest version: 0.11.0. Browser WASM cache keys: v41.

### Verification

Main browser workflow 50290893957 completed successfully, including Engine tests, canonical examples, Game Runtime tests, browser-host integration, full user-program regression, WASM build/runtime, website preparation, and deployment. Main Windows workflow 50290894039 completed successfully, including Engine, Game Runtime, foundation example, and Desktop Studio integration.

The deployed site is https://ghooph-123.github.io/arqon_project/.

Passing CI verifies tested scenarios, not the absence of all possible defects.


## 14. Game image, sprite, and animation rendering — 18 December 2026

Two further reviewed Game Runtime batches were merged after the inventory/interaction bridge.

### PR #11 — image and sprite-atlas rendering

Merge commit: `c827ab51da0f332b696003dcc105600dd176f13f`.

- Added validated `Image` and `Sprite` render primitives to `arqon_game`.
- Exposed `game_runtime_entity_draw_image(...)` and `game_runtime_entity_draw_sprite(...)` through the public Game Arqon library and browser host.
- Translated render items through the existing Graphics image/sprite command protocol, preserving entity translation, rotation, scale, depth, and layer.
- Added safe asset URL validation and bounded source rectangles/destination dimensions.
- Added a pixel-art atlas at `site/assets/game_sprite_sheet.svg`, executable example `libraries/game_sprite_example.arq`, Rust render tests, and a browser-host test executing the actual Arqon example.
- Updated Game manifest to 0.12.0 and browser WASM cache keys to v42.

### PR #12 — animated sprite rendering

Merge commit: `7c991fc6ac64f85f61295b61b0a79cd5e90f0419`.

- Added validated `AnimatedSprite` render primitive with frame dimensions, bounded frame count, and FPS from 1 to 60.
- Exposed `game_runtime_entity_draw_animated_sprite(...)` and connected it to the existing Graphics `animated_sprite` command.
- Animation loops through the declared horizontal frames using the Graphics frame clock; it preserves the entity transform, depth, and layer.
- Added a four-frame pixel-art walk cycle at `site/assets/game_walk_cycle.svg`, runnable example `libraries/game_animated_sprite_example.arq`, render validation/extraction tests, and browser-host integration coverage.
- Updated Game manifest to 0.13.0 and browser WASM cache keys to v43.

### Verification

| Workflow | Result |
|---|---|
| PR #11 browser/WASM feature run 50291972465 | Success |
| PR #11 Windows Engine/Game/Studio feature run 50291972476 | Success |
| PR #11 main browser/WASM + deploy run 50295288898 | Build/deploy was superseded/cancelled by subsequent main revision; PR #12 includes the complete superset |
| PR #11 main Windows run 50295288855 | Success |
| PR #12 browser/WASM feature run 50295670942 | Success |
| PR #12 Windows Engine/Game/Studio feature run 50295659152 | Success |
| PR #12 main browser/WASM + deploy run 50296053648 | Success |
| PR #12 main Windows Engine/Game/Studio run 50296053643 | Success |

The PR #12 main deployment published `https://ghooph-123.github.io/arqon_project/`. Main revision: `7c991fc6ac64f85f61295b61b0a79cd5e90f0419`.

### Status at the end of PR #12

At this point the runtime had image, static sprite, and animated sprite rendering. Tilemap rendering, camera culling, and asset lifecycle controls were not yet present at the PR #12 revision. Those were delivered in the subsequent PRs documented below.

Passing CI verifies the tested scenarios and revision, not the absence of all possible defects.


## 15. Tilemaps, camera culling, and Graphics asset lifecycle — 18 December 2026

### PR #13 — bounded tilemap rendering

Merge commit: `1335c523bcc1fa28528a823e6985395304a44600`.

- Added a generic row-major Tilemap render primitive with bounded grid dimensions and cell count.
- Tile ID 0 is transparent; positive one-based IDs select cells from a sprite atlas.
- Added Arqon API `game_runtime_entity_draw_tilemap(...)`, example `libraries/game_tilemap_example.arq`, and browser-host integration coverage.
- Updated Game manifest to 0.14.0 and browser WASM cache keys to v44.

### PR #14 — camera-aware tilemap culling

Merge commit: `d49e356a5c6d1433e2b7c3c698b8afcf98611941`.

- Camera rendering now culls tilemap cells outside the viewport.
- Culling accounts for the tilemap entity's translation, rotation, and scale.
- The full tilemap remains resident and is traversed during camera rendering; chunk streaming and incremental dirty-region updates are not implemented.
- Updated Game manifest to 0.15.0 and browser WASM cache keys to v45.

### PR #15 — Graphics asset lifecycle

Merge commit: `b0847f6846aa55a34ba2d769ab7d55d0375bca49`.

- Added `g_preload_image(url)`, `g_retry_image(url)`, and `g_clear_image_cache()`.
- Image load failures and images exceeding the decoded-pixel budget are reported in the visible output panel and developer console.
- Cached image objects are released safely; the cache remains bounded to 16 unique URLs and 4 million decoded pixels per image.
- Added `libraries/graphics_asset_lifecycle_example.arq` and an Engine integration test for command ordering.
- Synchronized `arqon_graphics/graphics.arq` with the public Graphics library.
- Updated Graphics manifest to 1.2.0 and browser WASM cache keys to v46.

### Current supported Game scope

- Generic scenes/entities/components/systems, input actions, lifecycle, snapshots, inventory, and generic interaction requests.
- Renderer-neutral 2D shapes, text, images, static/animated atlas sprites, and bounded row-major tilemaps.
- Camera-aware tilemap cell culling.
- Optional fixed-step 2D physics with discrete AABB/circle contacts, restitution, friction, sensors, and collision events.
- Browser host remains explicit frame-stepped; Game package remains experimental and Web-targeted.

### Remaining limitations

- Sound/audio library and Game audio lifecycle.
- Continuous collision detection, constraint solving, angular rigid-body dynamics, and rotated box colliders.
- Tilemap chunk streaming and dirty-region updates.
- Autonomous Studio game loop and native Desktop game host.
- 3D rendering and 3D physics.

### Verification for PR #15 feature head

- Linux browser workflow 50299610719: success, including Engine tests, canonical examples, 103 Game Runtime tests, browser-host integration (including the new Graphics asset lifecycle test), full user-program regression, WASM build/runtime, website preparation, and JavaScript syntax check.
- Windows workflow 50299610769: success, including native Engine tests/build, canonical Engine tests, Game Runtime tests, foundation example, and Desktop Studio integration.
- PR #15 merged to main at `b0847f6846aa55a34ba2d769ab7d55d0375bca49`.

The main-branch workflows for this merge are running separately. Passing CI verifies tested scenarios, not the absence of all possible defects.
