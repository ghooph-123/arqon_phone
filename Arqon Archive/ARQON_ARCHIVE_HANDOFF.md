# Current status update — 18 December 2026

This handoff now contains historical project context. The repository is active; see [README.md](README.md) for the current source layout and authoritative root-level CI workflows.

The repository-wide reliability audit is recorded in [ENGINE_COMPLETION_PLAN.md](ENGINE_COMPLETION_PLAN.md), section 11, and [ARQON_GAME_ARCHITECTURE_AUDIT.md](ARQON_GAME_ARCHITECTURE_AUDIT.md). Audit branch `audit/runtime-integrity` passed Linux/WASM and Windows CI on commit `89406d2a7c069f83ef4020ad123b683331756da4`. PR #6 was squash-merged into `main` at `88c855f56ab8d5794dc252816ef4540725055ed7`; main Linux/WASM and Windows CI passed, and GitHub Pages deployment succeeded at https://ghooph-123.github.io/arqon_project/.

The historical notes below describe earlier project states and decisions; they are not current build or deployment instructions.

---

# Arqon — подробная точка остановки и инструкция по возобновлению

**Дата архивирования исходной точки:** 16 декабря 2026 года  
**Последнее обновление:** 17 декабря 2026 года  
**Статус:** архивная точка сохранена; разработка Core v1.1 возобновлена 17.12.2026  
**Репозиторий:** https://github.com/ghooph-123/arqon_project  
**Папка архива:** `Arqon Archive/`  
**Последний проверенный commit до перемещения:** `60930ba7dda1837fb4707a890a347a932c7776c0`  
**Последний опубликованный сайт:** https://ghooph-123.github.io/arqon_project/

> **Актуализация 17.12.2026:** дальнейший раздел документа описывает состояние проекта на момент архивирования 16.12.2026 и сохраняется как историческая запись. Разработка возобновлена в ветке `feature/core-v1.1-language-features` (последний проверенный код: `e57ab92179a6036334206de1b784018201bde668`; актуальная ветка включает последующие исправления CI и документации). Автор утвердил развитие Core v1.1: `clear`, `del`, `has()`, `cln()`, оба режима `lp`, выражения/вызовы внутри списков и выравнивание многострочных фигурных скобок. Актуальные нормативные правила находятся в `ARQON_SPEC.md`, раздел «Дополнение Core v1.1». CI подтверждён: 84 unit-теста Engine на Linux, полная тестовая программа, WASM build и smoke-test, JavaScript syntax-check; Windows CI успешно проверил Engine, Game Runtime, foundation example и Studio integration. Pages deploy ограничен main.

---

Этот документ нужен, чтобы через месяцы или годы можно было восстановить не только файлы, но и контекст: что было сделано, какие решения приняты, что действительно работает, что является лишь заготовкой и с какого места продолжать. Если сведения в этом документе расходятся с исходниками, сначала сверяй исходники и тесты; для языка нормативным источником остаётся `ARQON_SPEC.md`.

---

# 1. Почему проект остановлен

Arqon начинался как разработка собственного языка программирования, Engine, библиотек и среды разработки. Позже стало понятно, что само наличие нового языка не делает его полезным продуктом. Поэтому проект не объявляется провалом или завершённым продуктом: он **заморожен как исследовательский и учебный проект**, а приоритет разработки может быть перенесён на прикладные программы и игры.

Решение на момент архива:
- не удалять Arqon;
- сохранить репозиторий целиком;
- зафиксировать все принятые решения и незавершённые задачи;
- не продолжать сейчас разработку новых возможностей;
- при желании вернуться к Arqon позднее, восстановив рабочую структуру из этой папки.

Архивирование — это пауза, а не отказ от проекта.

# 2. Состояние языка Arqon Core v1.0

## 2.1. Заморозка

**Arqon Core v1.0 официально заморожен 16.12.2026.**

Это означает:
- синтаксис и семантика Core v1.0 не должны расширяться в рамках этой версии;
- допустимы только исправления подтверждённых дефектов, не меняющие намеренно утверждённое поведение;
- новые языковые возможности, если когда-нибудь понадобятся, обсуждаются как отдельная будущая версия;
- игровой API, библиотечный слой и host API не следует выдавать за встроенные команды Core.

Нормативный документ: `ARQON_SPEC.md`. Учебное руководство: `docs/ARQON_LANGUAGE_GUIDE.md`. Канонический исходник Engine: `arqon_engine/src/lib.rs`.

## 2.2. Подтверждённая модель Core

Core — интерпретируемый язык с динамическими значениями. Engine разбирает программу целиком до исполнения. Основные типы: Number, Text, Boolean и List.

Ключевые формы синтаксиса:

```arqon
let player_name = "Mira"
let hp = 100
ch hp = hp - 10

say("Игрок: {player_name}")
say("HP: ", hp)

fn double(value): {
    ret value * 2
}

let result = call double(21)
say(result)

if hp > 50: {
    say("В порядке")
elif hp > 0:
    say("Ранен")
else:
    say("Выбыл")
}

let items = ["Ключ", "Карта", "Фонарь"]
say(items nm 0)
say(items nm)
add items "Рация"
add items 1 "Аптечка"

while hp > 0: {
    ch hp = hp - 1
}
```

Особенно важно не забыть утверждённые правила:
- аргументы функций разделяются запятыми: `cnt(text, "Arqon")`, `round(3.14159, 2)`;
- пользовательские функции объявляются через `fn`, вызываются через `call`, возвращают через `ret`;
- `let` создаёт переменную, `ch` изменяет существующую;
- глобальные переменные видны внутри функций; локальные переменные функции снаружи недоступны;
- однострочные комментарии начинаются с `//`;
- однострочный список: `[1, 2, 3]`; многострочный список использует `;` между элементами, завершающая `;` допустима;
- длина списка: `items nm`; доступ к элементу: `items nm index`; индексация с нуля;
- добавление в конец: `add items "Iris"`; вставка по индексу: `add items 1 "Iris"`;
- отдельной команды `ins` нет;
- строковые сравнения `==` и `!=` проверяют содержимое, сравнения порядка лексикографические;
- Boolean сравниваются только через `==` и `!=`;
- ветви `if / elif / else` используют одну общую пару фигурных скобок;
- Core v1.0 не имеет встроенного `import`, классов, асинхронности и автоматического преобразования Text в Number.

Не придумывать синтаксис по аналогии с Python, JavaScript или другим языком. Перед написанием любого Arqon-примера проверять его по `ARQON_SPEC.md` и, по возможности, прогонять через реальный Engine.

# 3. Репозиторий и назначение основных файлов

Исходная структура целиком находится в этой папке:

- `.github/workflows/build.yml` — сборка браузерной версии, проверка WASM/сайта и деплой GitHub Pages.
- `.github/workflows/engine-windows.yml` — нативные Windows-тесты и проверки Engine/Game Runtime/Studio.
- `ARQON_SPEC.md` — нормативная спецификация Core v1.0.
- `ENGINE_COMPLETION_PLAN.md` — прежний план завершения Engine; перед возобновлением проверить актуальность.
- `ARQON_GAME_RUNTIME.md` — описание ранней архитектуры Game Runtime; документ частично устарел после появления платформера, его надо обновить.
- `LIBRARY_SYSTEM.md` — устройство загрузчика библиотек и каталога.
- `arqon_engine/` — Rust Engine и интеграционные тесты.
- `arqon_game/` — отдельный Rust Game Runtime.
- `arqon_web/` — WASM-мост между Engine/Game Runtime и браузером.
- `arqon_studio/` — настольная Tauri Studio.
- `site/` — браузерная Studio, редактор и рендеринг игры.
- `libraries/` — исходники библиотек Arqon и `manifest.json`.
- `arqon_graphics/graphics.arq` — отдельная копия исходника графической библиотеки.
- `docs/ARQON_LANGUAGE_GUIDE.md` — учебное руководство по языку.
- `examples/` — демонстрационные программы, включая текстовые, графические и игровые примеры.
- `Arqon_Phone_Starter.zip` — архив стартового проекта для телефона; не удалять и не пересобирать без необходимости.

Важное правило: единственный канонический исходник Engine — `arqon_engine/src/lib.rs`. Не создавать вторые конкурирующие копии исходника и не возвращать удалённые устаревшие файлы.

# 4. Engine: что реализовано

Engine написан на Rust. В репозитории crate `arqon_engine`, версия crate — `1.1.0`. Это номер Rust-пакета, а не версия языка: язык остаётся Arqon Core v1.0.

В Engine реализованы:
- лексический анализ, парсер и интерпретатор;
- переменные, функции, области видимости и возврат значений;
- списки и утверждённые операции со списками;
- арифметика, сравнения, логические выражения и условия;
- циклы и break;
- строки и интерполяция;
- встроенные функции Core;
- контролируемые ошибки с номером строки;
- ресурсные ограничения против чрезмерного потребления памяти/времени;
- ввод/вывод через host callbacks;
- потоковый вывод через `run_with_io`;
- пошаговое воспроизведение программы с вводом через replay API;
- загрузка библиотек через host-side library resolver;
- новый механизм host-native functions для интеграции с внешними Runtime.

## 4.1. Native host function API — последнее изменение перед архивом

Это особенно важно, потому что предыдущая попытка запуска платформера была ошибочной.

Раньше `g_platformer_start()` выводила строку вида `@ARQON_PLATFORMER|start|...` через `say()`. Это было лишь текстовое сообщение, а не настоящий вызов игрового движка. Такой способ запуска признан неправильным и заменён.

В последней версии:
- Engine предоставляет `run_with_libraries_and_native_functions(...)`;
- host передаёт callback, который может обработать конкретную нативную функцию и её аргументы;
- пользовательская библиотека `libraries/game.arq` содержит обёртку:
  
  ```arqon
  fn g_platformer_start(title, seed): {
      ret call g_platformer_start_native(title, seed)
  }
  ```

- `g_platformer_start_native` не является встроенной командой Core и не добавляет синтаксис в язык;
- WASM host регистрирует эту функцию и при её вызове создаёт реальную `PlatformerSession` в Rust;
- запуск больше не передаёт игровую команду через `say()`.

Тест Engine: `platformer_library_calls_a_real_host_native_function`. Он проверяет, что библиотека вызывает callback с названием и seed, а обычный текстовый вывод остаётся пустым.

**Граница текущего решения:** пока это общий механизм host callback на стороне Engine, но браузерный Game API реализует только конкретный запуск `g_platformer_start_native`. Это ещё не полноценная система произвольных игровых API, событий и callback-ов.

# 5. Library System

Файлы:
- `libraries/manifest.json`
- `libraries/graphics.arq`
- `libraries/game.arq`
- описание: `LIBRARY_SYSTEM.md`

## 5.1. Как подключаются библиотеки

Пример:

```arqon
lib game

call g_platformer_start("Arqon: Большой мир", 20261216)
```

`lib name` — директива host/library layer, а не новая встроенная команда Core v1.0. Host передаёт зарегистрированные исходники в Engine; resolver подключает зависимости в правильном порядке. Core не имеет универсального `import`.

Библиотеки используют обычные функции Arqon (`fn`, `call`, `ret`) и могут обращаться к host-native API, если конкретная среда его предоставляет.

## 5.2. Текущие библиотеки

### graphics v1.0.0 — stable

Graphics — стабильная кроссплатформенная 2D-библиотека для Web и Desktop. Она содержит 32 команды: фигуры и контуры, дуги и кривые Безье, градиенты, текст и шрифты, прозрачность и тени, трансформации, камеру, clipping, сохранение состояния Canvas, изображения, фрагменты спрайтов и циклическую анимацию спрайт-листов.

Команды по-прежнему передаются через внутренний протокол `@ARQON_GFX`, но обе среды используют согласованный набор команд и проверяются CI. Полный публичный API и примеры находятся в `libraries/GRAPHICS.md` и `docs/GRAPHICS_GUIDE.md`. Звук, 3D, локальный менеджер ресурсов и универсальная система таймингов не входят в Graphics 1.0.0.

### game v0.1.0

Зависит от `graphics`. Содержит старые функции описания сцены:
- `g_touch_world`
- `g_touch_player`
- `g_touch_wall`
- `g_touch_crystal`
- `g_touch_exit`
- `g_touch_start`

Они используют старый протокол `@ARQON_TOUCH` через `say()`. Он обслуживает ранний демонстрационный режим Forest Lights / Lost Observatory. Не путать его с новым нативным запуском платформера.

Новая функция:
- `g_platformer_start(title, seed)` — обёртка над host-native вызовом `g_platformer_start_native`.

В `manifest.json` Graphics имеет статус stable, а Game остаётся experimental. Онлайн-репозитория библиотек, автоматического обновления, криптографической подписи и изолированных пространств имён нет.

# 6. Game Runtime: текущее состояние

Game Runtime — отдельный crate `arqon_game`, не часть Core. Он может развиваться без изменения синтаксиса Core v1.0.

Основные файлы:
- `arqon_game/src/lib.rs` — типы, реестр тайлов и предметов, ранний GameWorld.
- `arqon_game/src/world.rs` — чанки, генерация местности, физика и взаимодействие с тайлами.
- `arqon_game/src/camera.rs` — камера 2D.
- `arqon_game/src/platformer.rs` — интегрированная платформерная сессия.
- `arqon_game/src/objects.rs` — реестр описаний игровых объектов.
- `arqon_game/examples/foundation_check.rs` — пример/проверка фундамента.
- `ARQON_GAME_RUNTIME.md` — прежняя документация; её следует привести в соответствие с текущим состоянием при возобновлении.

## 6.1. Тайлы и реестр

Реализованы:
- `TileId`;
- `TileCollision::{None, Solid, OneWay}`;
- `TileDefinition` с именем, collision, mineable, hardness, texture, tags и custom properties;
- `TileRegistry` с регистрацией и поиском по ID/имени;
- `TileMap` и `ChunkedTileWorld`;
- проверка валидности определений и карт.

Реестр расширяемый: тип тайла не зашит в enum с фиксированным списком материалов. Новые тайлы можно регистрировать данными.

## 6.2. Большой мир и чанки

Реализован `ChunkedTileWorld`:
- размер чанка — 32×32 тайла;
- координаты мира знаковые, поддерживают отрицательные значения;
- отсутствующие чанки трактуются как fill tile;
- чанки выделяются по мере необходимости;
- пустые чанки освобождаются;
- есть ограничение на количество выделенных чанков;
- сериализация чанков адаптирована для JSON;
- `TerrainProfile` создаёт процедурный слоистый рельеф по seed;
- чанки генерируются по запросу, существующие изменения не перезаписываются при повторной генерации.

Текущая генерация простая: поверхность, слой почвы и глубокий камень. Это основа бесконечно расширяемого мира, а не генератор полноценной Terraria-карты с пещерами, биомами, рудами, структурами и подземельями.

## 6.3. Физика персонажа

Реализованы:
- `PlatformerInput`;
- `PhysicsConfig`;
- `PlatformerBody`;
- горизонтальное ускорение, трение и движение;
- ускорение в воздухе;
- гравитация и ограничение скорости падения;
- прыжок при нахождении на земле;
- коллизии с Solid и OneWay тайлами;
- подшаги движения для проверки коллизий;
- тесты падения, приземления, прыжка, стены и односторонней платформы.

## 6.4. Камера

`Camera2D` поддерживает:
- положение в мировых координатах;
- размеры viewport;
- плавное следование за целью;
- world-to-screen и screen-to-world;
- вычисление границ видимых тайлов, включая отрицательные координаты.

## 6.5. PlatformerSession — интегрированный первый прототип

`PlatformerSession::new(seed, viewport_width, viewport_height)`:
- создаёт registry с grass, dirt и stone;
- настраивает TerrainProfile;
- создаёт chunked world;
- размещает персонажа над поверхностью;
- создаёт камеру и генерирует чанки вокруг видимой области.

`PlatformerSession::step(input, dt, viewport)`:
- обновляет физику;
- двигает камеру;
- создаёт нужные чанки;
- возвращает видимые тайлы.

Сессия сериализуется в JSON и используется через WASM.

Текущий игровой пример: `examples/14_platformer_world.arq`:

```arqon
// @arqon:platformer

lib game

call g_platformer_start("Arqon: Большой мир", 20261216)
```

В браузере:
- A/D или стрелки — движение;
- Space/W/стрелка вверх — прыжок;
- на телефоне — виртуальный джойстик и кнопка прыжка;
- камера следует за игроком;
- мир генерируется чанками по мере перемещения.

**Это только первый технический прототип. Это ещё не Terraria и не полноценный конструктор игр.** Визуализация пока простая, с примитивными блоками и персонажем-заглушкой.

# 7. Что ещё существует, но не завершено

## 7.1. ItemRegistry

В `arqon_game/src/lib.rs` есть:
- `ItemId`;
- `PropertyValue` с Bool, Integer, Number и Text;
- `ItemEffect`;
- `ItemAction`;
- `ItemDefinition` с тегами, свойствами, действиями, stackable/max_stack и texture;
- `ItemRegistry`.

Это система описания предметов и их возможных действий. Она ещё не соединена с полноценным инвентарём, использованием предметов, добычей и размещением блоков в активной платформерной сессии.

## 7.2. GameObjectRegistry

В `arqon_game/src/objects.rs` есть:
- `GameObjectId`;
- `GameObjectDefinition`;
- `ComponentData`;
- `GameObjectRegistry`.

Это декларативный каталог определений объектов и компонентов. Он пока не создаёт экземпляры объектов, не обновляет их поведение и не управляет их отрисовкой.

## 7.3. Mine/place

В фундаменте уже есть операции добычи и установки тайлов, но полноценная игровая механика ещё не подключена к браузерному вводу и `PlatformerSession`. Нужны проверка дистанции, направление действия, проверка инструмента/прочности, обновление мира, дроп предметов и размещение с учётом коллизий.

## 7.4. Старые игры

Примеры:
- `examples/07_last_signal.arq` — текстовая интерактивная история; обе ветки финала проверяются тестом.
- `examples/09_greenfall_2d.arq` — ранняя пошаговая графическая игра.
- `examples/10_forest_lights_mobile.arq` — ранний мобильный пример.
- `examples/12_lost_observatory.arq` — сцена раннего touch runtime.
- `examples/13_runtime_showcase.arq` — демонстрация графических примитивов.
- `examples/14_platformer_world.arq` — текущий пример запуска платформерной сессии.
- `examples/08_blockworld.arq` — пример Blockworld.

Не считать старые примеры доказательством завершённости нового платформерного Runtime: они используют разные этапы архитектуры.

# 8. WASM и браузерная Studio

`arqon_web/src/lib.rs` связывает Rust-код с браузером через wasm-bindgen.

Основные функции:
- `run_arqon` — обычный запуск Arqon с библиотеками;
- `run_arqon_step` — replay-пошаговое выполнение с inp;
- `step_game_world` — шаг раннего GameWorld;
- `run_platformer_program` — запускает Arqon-программу через library resolver и native callback, затем создаёт PlatformerSession;
- `create_platformer_session` — напрямую создаёт платформерную сессию;
- `step_platformer_session` — выполняет шаг Rust-платформера и возвращает состояние, камеру, игрока и видимые тайлы;
- `list_arqon_libraries` — каталог библиотек.

Важное разделение:
- Rust Game Runtime — авторитетный источник состояния мира, физики и камеры;
- браузерный JavaScript собирает ввод и рисует полученное состояние;
- JavaScript не должен дублировать игровую физику и правила столкновений.

В `site/index.html` находятся редактор, переключение экранов, управление клавиатурой/сенсором и отрисовка Canvas. Там же пока есть legacy-режимы старых игр.

# 9. Последняя проверка перед архивированием

Последний проверенный commit: `60930ba7dda1837fb4707a890a347a932c7776c0`.

Для этого commit:
- GitHub Actions **Arqon Engine Windows Tests**, run ID `49814588083` — завершился успешно.
- GitHub Actions **Build Arqon for browser**, run ID `49814588089` — завершился успешно, включая сборку WASM, runtime smoke tests, JavaScript syntax check и deploy GitHub Pages.
- Windows pipeline подтвердил native Windows Engine tests, сборку, canonical Engine tests, Game Runtime tests, foundation example и Studio integration check.
- Browser pipeline подтвердил вызов `run_platformer_program`, создание сессии, изменение позиции игрока/камеры после движения и наличие видимых тайлов/чанков.

Ссылки:
- Windows run: https://github.com/ghooph-123/arqon_project/actions/runs/49814588083
- Browser build/deploy run: https://github.com/ghooph-123/arqon_project/actions/runs/49814588089
- Последняя веб-версия: https://ghooph-123.github.io/arqon_project/

CI не заменяет ручную проверку на физическом телефоне. На момент архива нельзя утверждать, что пользователь подтвердил полноценную работу игры на телефоне. Подтверждены автоматические проверки и публикация сайта.

# 10. Что сделать, если Arqon возобновляется

Не начинать с переписывания всего проекта. Сначала восстановить рабочее окружение, проверить состояние и выбрать одну цель.

## Шаг 1. Восстановление

1. Скопировать содержимое `Arqon Archive/` в корень нового рабочего репозитория или создать отдельную рабочую ветку и перенести файлы обратно в корень.
2. Убедиться, что `.github/workflows/` находится в корне репозитория. GitHub Actions не обнаруживает workflow-файлы, лежащие внутри `Arqon Archive/.github/workflows/`.
3. Проверить `git status`, ветку и последний commit.
4. Установить Rust stable и target `wasm32-unknown-unknown`, Node.js/npm и wasm-pack по требованиям workflow.
5. Запустить сначала тесты Engine, затем Game Runtime, затем WASM build.
6. Не менять Core v1.0 ради игровых функций.

## Шаг 2. Обновить документы

Перед новой разработкой:
- проверить `ARQON_SPEC.md` и оставить Core v1.0 замороженным;
- обновить `ARQON_GAME_RUNTIME.md`, потому что он описывает более раннюю модель;
- обновить `LIBRARY_SYSTEM.md`, добавив native host function API и различие между legacy protocol libraries и настоящими native вызовами;
- актуализировать `ENGINE_COMPLETION_PLAN.md` либо пометить его историческим;
- проверить, что все примеры соответствуют Core v1.0.

## Шаг 3. Продолжение Game Runtime

Рекомендуемый порядок, если цель — довести прототип до настоящей 2D sandbox/platformer игры:

1. **Закрепить архитектуру host API.** Сделать явную таблицу зарегистрированных native-функций, их аргументов, результатов и ошибок. Не использовать `say()` как канал вызова игровых операций. Определить, как host передаёт ввод, время кадра, события и состояние сессии.
2. **Стабилизировать жизненный цикл игры.** Старт, шаг кадра, пауза, завершение, сброс, ошибки, сериализация/восстановление. Избежать повторного создания сессии на каждом кадре.
3. **Доработать мир.** Проверить генерацию чанков, границы, negative coords, детерминизм, сохранение изменений игрока, ограничение памяти и выгрузку дальних чанков.
4. **Интегрировать добычу и размещение.** Вызовы Rust Runtime должны менять TileMap/ChunkedTileWorld, проверять расстояние и валидность действия.
5. **Инвентарь.** Стекование, перенос, выбор активного слота, подбор дропа, сохранение.
6. **Предметы и инструменты.** Связать ItemRegistry с действиями, тегами, прочностью, скоростью добычи и установкой тайлов.
7. **Объекты и компоненты.** Перейти от декларативного GameObjectRegistry к runtime-экземплярам с жизненным циклом и обновлением компонентов.
8. **Визуальная система.** Настоящие pixel-art tiles/textures, atlas/spritesheet, анимации, слои, параллакс, UI и корректное масштабирование на телефоне.
9. **Игровые системы.** Враги, здоровье, урон, физические объекты, жидкости/свет/биомы — только после стабильного базового цикла.
10. **Сохранения.** Версионируемый формат сохранения мира, чанков, игрока и инвентаря.
11. **Редактор/Studio.** Управление библиотеками, диагностика native API, отображение runtime-ошибок, импорт ресурсов.
12. **Реальный игровой прототип.** Сделать один законченный маленький sandbox-мир: пройти от старта к добыче блока, подбору материала, созданию/установке блока и сохранению/загрузке. Только после этого расширять контент.

## Шаг 4. Тестирование

Каждый этап должен сопровождаться:
- unit tests Rust;
- integration tests для реального Arqon-примера;
- WASM smoke tests;
- проверкой ошибок и граничных случаев;
- проверкой сайта после deploy;
- ручной проверкой на реальном телефоне и ПК, когда пользователь может её выполнить.

Не говорить «работает», если прошёл только компилятор. Разделять: компиляция, автоматические тесты, публикация, ручная функциональная проверка.

# 11. Правила работы над проектом при возобновлении

1. Один законченный этап за раз; не переписывать всё одним огромным коммитом.
2. Сначала изучать текущие файлы и тесты, потом редактировать.
3. Не придумывать синтаксис Arqon. Проверять каждый пример по спецификации.
4. Не менять замороженный Core v1.0 ради Game Runtime.
5. Не считать предложения утверждёнными решениями, пока автор явно их не одобрил.
6. Не выдавать legacy-протокол через `say()` за полноценный API.
7. Не дублировать Engine и не создавать альтернативный канонический исходник.
8. После изменений запускать релевантные Windows и browser CI.
9. Сначала исправлять причину ошибки, а не добавлять обходную проверку поверх неправильной архитектуры.
10. Давать пользователю точные сведения: что изменено, какой commit, какие тесты реально прошли и что ещё не проверено вручную.

# 12. Открытые вопросы, которые нельзя считать решёнными

- Будет ли Arqon развиваться как язык или останется учебным архивным проектом.
- Нужна ли будущая версия Core v2; сейчас Core v1.0 заморожен.
- Каким должен быть универсальный API игровых событий и callbacks.
- Как Arqon-программа сможет определять игровую логику, а не только параметры запуска сцены.
- Как будут задаваться пользовательские игровые объекты, компоненты и системы.
- Как устроить текстуры, ресурсы, звук, анимации и asset pipeline.
- Как реализовать сохранения и совместимость версий мира.
- Какой формат установки сторонних библиотек будет безопасным.
- Как поддержать desktop rendering наряду с browser host.

Ни один из этих пунктов не следует автоматически считать утверждённым.

---

# 13. Быстрый старт после возвращения — историческая заметка, заменена разделом 14

Открой сначала:
1. этот файл;
2. `ARQON_SPEC.md`;
3. `LIBRARY_SYSTEM.md`;
4. `ARQON_GAME_RUNTIME.md`;
5. `arqon_game/src/platformer.rs`;
6. `arqon_game/src/world.rs`;
7. `arqon_web/src/lib.rs`;
8. `libraries/game.arq`;
9. `examples/14_platformer_world.arq`;
10. оба workflow в `.github/workflows/`.

Проверочный пример последнего состояния:

```arqon
// @arqon:platformer

lib game

call g_platformer_start("Arqon: Большой мир", 20261216)
```

Этот пример запускает начальную платформерную сессию через native host API. Он не демонстрирует добычу блоков, инвентарь, крафт или полноценный sandbox gameplay.

**Точка остановки:** Arqon Core v1.0 заморожен; Engine и library loader работают; Game Runtime имеет расширяемые реестры, чанки, процедурную базовую местность, физику, камеру и первый WASM/browser platformer session. Следующий крупный шаг при возвращении — превратить эту сессию в настоящий интерактивный sandbox-runtime с добычей/размещением тайлов, предметами и сохранениями, не ломая Core.


# 14. Текущее состояние проекта — исторический срез; актуально см. раздел 15

Этот раздел — актуальная точка входа. Устаревшие платформерные инструкции в разделах 10–13 являются историческими и не описывают текущую архитектуру Game Runtime.

## Каноническое состояние

- Репозиторий: ghooph-123/arqon_project.
- Рабочая ветка: main.
- Последний кодовый merge: PR #9, commit 4011bbd6094f5242e45721d346247f2857817db7.
- Последнее обновление completion plan: commit 37fd00103f2f9e88f13e71c92820a30869db5271.
- Core v1.0 остаётся замороженным; изменения Game Runtime не должны менять синтаксис или семантику языка.
- Game library manifest: версия 0.10.0.
- Browser WASM cache keys: v40.

## Что уже реализовано

1. Общий Game Runtime: сцены, сущности, компоненты, системы, ввод, снимки состояния, render extraction.
2. Camera-aware rendering через game_runtime_render_camera(camera).
3. Опциональная 2D-физика: AABB и круговые коллайдеры, масса, скорость, ускорение, гравитация, упругость, трение, сенсоры и коррекция проникновения.
4. Fixed-step physics в browser host: 1/60 секунды, максимум 8 подшагов за кадр, накопитель с лимитом 2 секунды, сброс накопителя при reset/restore.
5. События столкновений: game_collision_enable() и game_runtime_events(); события возвращаются как [kind, payload_json, frame].
6. Исполняемый пример: libraries/game_physics_example.arq.

## Что остаётся вне реализации

- Continuous collision detection.
- Constraints и angular rigid-body dynamics.
- Поворачиваемые box colliders.
- 3D rendering/physics.
- Native Desktop game windows и автономный Studio game loop.
- Async scene streaming и Network transport.
- Полноценный asset pipeline, звук, анимации и редактор игровых ресурсов.
- Ручная проверка игры пользователем на физическом ПК/телефоне.

Не называть Game завершённым универсальным игровым движком. Текущий результат — расширяемый 2D frame-stepped browser runtime с ограниченной физикой и событиями.

## Последние проверки

Для PR #9 Linux CI прошёл Engine unit tests, canonical examples, Game Runtime tests, browser-host integration, full user-program regression, WASM build/runtime, website preparation и JavaScript syntax checks. Windows CI прошёл Engine tests, Game Runtime tests, Game foundation example и Desktop Studio integration. PR #9 merged в main.

После merge main-branch CI завершился успешно:
- Browser workflow run 50289243264: Engine/Game/browser tests, WASM build/runtime, website preparation и deploy — success.
- Windows workflow run 50289243265: Engine/Game/Studio integration — success.
- Сайт опубликован: https://ghooph-123.github.io/arqon_project/.
- Последний docs-only commit main: 01ab5f2881533b423e43f0e6cabc662dc4f7c27a.

## Файлы, с которых начинать следующий сеанс

1. ENGINE_COMPLETION_PLAN.md — актуальный статус и ограничения.
2. ARQON_SPEC.md — замороженная спецификация языка.
3. ARQON_GAME_RUNTIME.md — API и поведение Game Runtime.
4. ARQON_GAME_ARCHITECTURE_AUDIT.md — архитектурные ограничения.
5. libraries/GAME.md — публичная документация Game API.
6. libraries/manifest.json — версии и capabilities.
7. libraries/game.arq — Arqon API-обёртки.
8. libraries/game_physics_example.arq — исполняемый пример физики и событий.
9. arqon_game/src/physics.rs — коллизии, rigid bodies и fixed-step wrapper.
10. arqon_web/src/lib.rs — browser host и native Game API.

## Правила следующего этапа

- Работать блоками по 2–3 законченных изменения.
- Сначала изучать текущий main и тесты; не продолжать старые platformer-файлы из исторического раздела.
- Не менять замороженный Core v1.0.
- Для каждой новой функции добавлять Rust unit tests и тест реального Arqon-примера.
- При изменении browser WASM обновлять обе cache keys в site/index.html.
- Перед merge требовать зелёные Linux/WASM и Windows проверки.
- Отдельно указывать, что прошло автоматически и что не проверено вручную.


# 15. Исторический срез — Game Runtime 0.11.0

- Main code merge: PR #10, commit 8ab141bd7f0a7dea0a66f6d9d750db3df38c3f7f.
- Последний docs update в этом блоке: будет записан следующим коммитом.
- Game manifest: 0.11.0.
- Browser WASM cache keys: v41.
- Main Linux/browser workflow 50290893957: success, включая WASM build/runtime и deployment.
- Main Windows workflow 50290894039: success, включая Game Runtime и Desktop Studio integration.
- Сайт опубликован: https://ghooph-123.github.io/arqon_project/.

## Новые возможности после версии 0.10.0

1. Host-level ItemRegistry с регистрацией предметов из Arqon.
2. Компонентный инвентарь сущности: создание, атомарное добавление/удаление, подсчёт и чтение слотов.
3. Инвентарь входит в snapshot мира. ItemRegistry не сериализуется: при новом запуске определения предметов нужно зарегистрировать до восстановления snapshot.
4. Interactable component с allow-list действий.
5. InteractionSystem проверяет существование source/target и разрешённость действия, публикует accepted/rejected events.
6. Пример libraries/game_inventory_interaction_example.arq.

## Следующие реальные ограничения

- ItemRegistry остаётся конфигурацией browser host, а не частью snapshot.
- InteractionSystem только валидирует запрос; игровые действия выполняет код конкретной игры.
- Continuous collision detection, constraints, angular rigid-body dynamics и rotated box colliders отсутствуют.
- 3D rendering/physics, native Desktop game windows, автономный Studio loop, async scene streaming, network transport, звук и полноценный asset pipeline не реализованы.

## Файлы текущего блока

- libraries/game.arq — Arqon API wrappers.
- libraries/manifest.json — версии и capabilities.
- libraries/game_inventory_interaction_example.arq — runnable example.
- arqon_game/src/inventory.rs — inventory component.
- arqon_game/src/interactions.rs — generic interaction validation.
- arqon_web/src/lib.rs — item registry, inventory and interaction host bridge.
- GAME.md и ARQON_GAME_RUNTIME.md — публичная документация.

## Следующий рабочий порядок

1. Не менять frozen Core v1.0.
2. Сначала исследовать main, тесты и актуальные модули, а не исторические platformer файлы.
3. Работать блоками по 2–3 законченных изменения.
4. Для каждой публичной функции добавлять Rust tests и исполняемый Arqon integration test.
5. При изменении WASM обновлять обе cache keys в site/index.html.
6. Перед merge требовать зелёные Linux/WASM и Windows checks.


# 16. Актуальное состояние — Game Runtime 0.13.0

- Main revision: `7c991fc6ac64f85f61295b61b0a79cd5e90f0419`.
- PR #11 merged image and static sprite-atlas rendering.
- PR #12 merged looping animated sprite rendering.
- Game manifest version: 0.13.0.
- Browser WASM cache keys: v43.
- Main browser/WASM workflow 50296053648: success; deployment step 155138683424: success.
- Main Windows workflow 50296053643: success, including Desktop Studio integration.
- Published site: https://ghooph-123.github.io/arqon_project/.

## Newly available Game rendering APIs

- `game_runtime_entity_draw_image(id, width, height, url, layer)`.
- `game_runtime_entity_draw_sprite(id, source_x, source_y, source_width, source_height, width, height, url, layer)`.
- `game_runtime_entity_draw_animated_sprite(id, frame_width, frame_height, frame_count, fps, width, height, url, layer)`.

The image/static sprite examples are in `libraries/game_sprite_example.arq`; animated sprite example is `libraries/game_animated_sprite_example.arq`. Their atlas assets are under `site/assets/`. The animated sprite uses the Graphics frame clock, not the deterministic Game simulation clock.

## Verified CI

- PR #11 browser/WASM feature run 50291972465 and Windows feature run 50291972476: success.
- PR #12 browser/WASM feature run 50295670942 and Windows feature run 50295659152: success.
- Main browser/WASM + deploy run 50296053648: success.
- Main Windows Engine/Game/Studio run 50296053643: success.

## Remaining work — do not claim implemented

1. First-class tilemap/chunk rendering and camera-aware culling.
2. Sound/audio API and lifecycle.
3. Asset preloading, lifecycle, and failure reporting.
4. Physics expansion: continuous collision detection, constraints, angular dynamics, rotated box colliders.
5. Autonomous Game loop in Studio and native Desktop game host.
6. 3D rendering/physics.

Keep Core v1.0 frozen. Continue in small, reviewed batches. Each new public API requires Rust tests and a runnable Arqon integration example. Bump both browser WASM cache keys when the WASM wrapper changes. Require green Linux/WASM and Windows/Studio checks before merging.

The runtime remains experimental and Web-targeted. Automated CI is evidence for covered scenarios, not a guarantee of defect-free behavior.


# 17. Актуальное состояние — Game 0.15.0 / Graphics 1.2.0

- Main merge PR #13: `1335c523bcc1fa28528a823e6985395304a44600` — bounded row-major tilemap rendering.
- Main merge PR #14: `d49e356a5c6d1433e2b7c3c698b8afcf98611941` — camera-aware tilemap cell culling.
- Main merge PR #15: `b0847f6846aa55a34ba2d769ab7d55d0375bca49` — Graphics image preload/retry/cache release and visible asset failure reporting.
- Game manifest: 0.15.0.
- Graphics manifest: 1.2.0.
- Browser WASM cache keys: v46.

## New capabilities

1. `game_runtime_entity_draw_tilemap(...)` renders bounded row-major tilemaps from an atlas. Tile ID 0 is transparent; positive IDs are one-based.
2. `game_runtime_render_camera(camera)` culls offscreen tilemap cells using the map entity's transform. The complete grid remains resident; there is no chunk streaming.
3. `g_preload_image(url)`, `g_retry_image(url)`, and `g_clear_image_cache()` control the Graphics image cache.
4. Image loading failures and images over the pixel budget are reported in the visible output panel and developer console.
5. The Graphics library copy under `arqon_graphics/graphics.arq` is synchronized with `libraries/graphics.arq`.

## Verification

- PR #15 browser/WASM feature run 50299610719: success, including Engine, canonical examples, Game Runtime, browser-host integration, full user program, WASM build/runtime, and website JavaScript checks.
- PR #15 Windows feature run 50299610769: success, including Engine/Game checks and Desktop Studio integration.
- PR #15 merged at `b0847f6846aa55a34ba2d769ab7d55d0375bca49`.
- Main Linux/WASM and Windows workflows were triggered for the merge; see the current Actions runs before treating deployment as complete.

## Remaining work — current, not implemented

- Sound/audio library and Game audio lifecycle.
- Continuous collision detection, constraints, angular dynamics, and rotated box colliders.
- Tilemap chunk streaming and dirty-region updates.
- Autonomous Studio game loop and native Desktop game host.
- 3D rendering and physics.

## Next implementation order

1. Sound/audio library with explicit browser autoplay-unlock handling, playback lifecycle, and tests.
2. Improve 2D physics in a separate branch: start with continuous collision detection and rotated-box geometry; add constraints/angular dynamics only after the collision model is tested.
3. Design an autonomous Studio/browser Game loop and normalized device-input bridge without changing frozen Core v1.0.

Keep work in 2–3 substantial, independently tested changes per batch. Do not label the Game library complete while these declared limitations remain.
