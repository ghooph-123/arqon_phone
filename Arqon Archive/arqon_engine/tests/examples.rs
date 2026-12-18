use arqon_engine::{run_with_input, run_with_libraries};

#[test]
fn hello_world_example_runs() {
    let output = run_with_input(
        include_str!("../../examples/01_hello_world.arq"),
        |_| Ok(String::new()),
    )
    .expect("hello world example should run");
    assert_eq!(output, "Привет, Arqon!\nCore v1.0 работает.\n");
}

#[test]
fn variables_and_lists_example_runs() {
    let output = run_with_input(
        include_str!("../../examples/02_variables_and_lists.arq"),
        |_| Ok(String::new()),
    )
    .expect("variables and lists example should run");
    assert_eq!(
        output,
        "Игрок: Mira\nЗдоровье: 100\nПредметов: 2\nПосле события:\nЗдоровье: 85\nНовый инвентарь: Key, Map, Potion\nПоследний предмет: Potion\n"
    );
}

#[test]
fn functions_and_conditions_example_runs() {
    let output = run_with_input(
        include_str!("../../examples/03_functions_and_conditions.arq"),
        |_| Ok(String::new()),
    )
    .expect("functions and conditions example should run");
    assert_eq!(
        output,
        "Очки: 45\nНаграда: 55\nРезультат: отлично\n"
    );
}

#[test]
fn interactive_quiz_example_runs_with_test_answers() {
    let mut answers = vec!["Arqon".to_string(), "say".to_string()].into_iter();
    let mut prompts = Vec::new();
    let output = run_with_input(
        include_str!("../../examples/04_interactive_quiz.arq"),
        |prompt| {
            prompts.push(prompt.to_string());
            Ok(answers.next().expect("quiz requested an unexpected extra answer"))
        },
    )
    .expect("interactive quiz example should run");
    assert_eq!(prompts, vec!["Как называется этот язык? ", "Какой командой выводят текст? "]);
    assert_eq!(
        output,
        "Викторина Arqon\nВерно!\nПравильно!\nТвой результат: 2 из 2\n"
    );
}

#[test]
fn inventory_loop_example_runs() {
    let output = run_with_input(
        include_str!("../../examples/05_inventory_loop.arq"),
        |_| Ok(String::new()),
    )
    .expect("inventory loop example should run");
    assert_eq!(
        output,
        "Содержимое сумки:\n1. Ключ\n2. Карта\n3. Факел\nВсего предметов: 3\n"
    );
}

#[test]
fn random_choice_example_runs() {
    let output = run_with_input(
        include_str!("../../examples/06_random_choice.arq"),
        |_| Ok(String::new()),
    )
    .expect("random example should run");
    assert!(output.starts_with("Направление: "));
    assert!(output.contains("\nРезультат броска: "));
}

#[test]
fn last_signal_story_runs_through_all_three_inputs() {
    let source = include_str!("../../examples/07_last_signal.arq");

    let mut first_answers = vec!["1", "1", "1"].into_iter();
    let mut first_prompts = Vec::new();
    let first_output = run_with_input(source, |prompt| {
        first_prompts.push(prompt.to_string());
        Ok(first_answers.next().expect("unexpected extra input request").to_string())
    }).expect("truth route should execute without Engine errors");

    assert_eq!(
        first_prompts,
        vec!["Куда пойдёшь? ", "Что проверишь? ", "Последнее решение: "]
    );
    assert!(first_output.contains("КОНЦОВКА: ПРАВДА"));

    let mut second_answers = vec!["2", "2", "2"].into_iter();
    let second_output = run_with_input(source, |_| {
        Ok(second_answers.next().expect("unexpected extra input request").to_string())
    }).expect("protocol route should execute without Engine errors");

    assert!(second_output.contains("КОНЦОВКА: ПОСЛЕДНИЙ ПРОТОКОЛ"));
}


#[test]
fn blockworld_survival_session_crafts_and_mines() {
    let source = include_str!("../../examples/08_blockworld.arq");
    let mut answers = vec![
        "Alex", "1", "1", "1", "4", "1", "4", "1", "3", "0"
    ].into_iter();
    let mut prompts = Vec::new();

    let output = run_with_input(source, |prompt| {
        prompts.push(prompt.to_string());
        Ok(answers.next().expect("Blockworld requested an unexpected extra answer").to_string())
    }).expect("Blockworld survival session should run without Engine errors");

    assert_eq!(prompts.first().map(String::as_str), Some("Имя игрока: "));
    assert!(output.contains("Добро пожаловать, Alex."));
    assert!(output.contains("Ты собрал верстак."));
    assert!(output.contains("Создана деревянная кирка."));
    assert!(output.contains("Кирка звенит о породу."));
    assert!(output.contains("СЕССИЯ ЗАВЕРШЕНА"));
    assert!(output.contains("Спасибо за игру, Alex."));
}


#[test]
fn greenfall_graphics_game_runs_through_core_with_library_prelude() {
    use std::collections::HashMap;
    let game = format!("lib graphics\n{}", include_str!("../../examples/09_greenfall_2d.arq"));
    let libraries = HashMap::from([("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string())]);
    let mut answers = vec!["d", "e", "q"].into_iter();
    let output = run_with_libraries(&game, &libraries, |_| {
        Ok(answers.next().expect("Greenfall requested an unexpected extra input").to_string())
    }, |_| {}).expect("Greenfall must execute without Core errors");
    assert!(output.contains("@ARQON_GFX|window|GREENFALL — Долина|800|600"));
    assert!(output.contains("@ARQON_GFX|present"));
    assert!(output.contains("Ты срубил дерево."));
    assert!(output.contains("Дерево: 1   Камень: 0   Кристаллы: 0"));
}


#[test]
fn forest_lights_mobile_game_emits_a_complete_touch_world_without_input() {
    use std::collections::HashMap;
    let game = include_str!("../../examples/10_forest_lights_mobile.arq");
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
        ("game".to_string(), include_str!("../../libraries/game.arq").to_string()),
    ]);
    let output = run_with_libraries(game, &libraries, |_| {
        panic!("Forest Lights must not request sequential input");
    }, |_| {}).expect("The exact copy-paste Forest Lights program must run without Core errors");

    assert!(output.contains("@ARQON_TOUCH|world|Лесные огни|800|600|8"));
    assert!(output.contains("@ARQON_TOUCH|player|68|300"));
    assert_eq!(output.matches("@ARQON_TOUCH|crystal|").count(), 8);
    assert_eq!(output.matches("@ARQON_TOUCH|wall|").count(), 6);
    assert!(output.contains("@ARQON_TOUCH|exit|735|535"));
    assert!(output.contains("@ARQON_TOUCH|start"));
}


#[test]
fn lib_directive_loads_functions_from_supplied_library() {
    use std::collections::HashMap;
    use arqon_engine::run_with_libraries;

    let source = "lib math\nlet result = call twice(21)\nsay(result)\n";
    let library = "fn twice(value): {\n    ret value * 2\n}\n";
    let libraries = HashMap::from([("math".to_string(), library.to_string())]);
    let output = run_with_libraries(source, &libraries, |_| Ok(String::new()), |_| {})
        .expect("lib directive should resolve and expose library functions");
    assert_eq!(output, "42\n");
}

#[test]
fn lib_directive_reports_missing_library() {
    use std::collections::HashMap;
    use arqon_engine::run_with_libraries;

    let error = run_with_libraries("lib absent\nsay(1)\n", &HashMap::new(), |_| Ok(String::new()), |_| {})
        .expect_err("missing library must be reported");
    assert_eq!(error.kind, "Library Error");
    assert!(error.message.contains("absent"));
}

#[test]
fn lib_directive_rejects_duplicate_library() {
    use std::collections::HashMap;
    use arqon_engine::run_with_libraries;

    let libraries = HashMap::from([("math".to_string(), "fn twice(value): { ret value * 2 }".to_string())]);
    let error = run_with_libraries("lib math\nlib math\nsay(1)\n", &libraries, |_| Ok(String::new()), |_| {})
        .expect_err("duplicate library must be rejected");
    assert_eq!(error.kind, "Library Error");
}


#[test]
fn library_dependencies_load_in_dependency_order() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("base".to_string(), "fn twice(value): { ret value * 2 }".to_string()),
        ("math".to_string(), "lib base\nfn quadruple(value): { ret call twice(value) * 2 }".to_string()),
    ]);
    let output = run_with_libraries(
        "lib math\nsay(call quadruple(5))",
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect("transitive library dependencies should load");
    assert_eq!(output, "20\n");
}

#[test]
fn library_dependency_cycles_are_rejected() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("first".to_string(), "lib second\nfn first(): { ret 1 }".to_string()),
        ("second".to_string(), "lib first\nfn second(): { ret 2 }".to_string()),
    ]);
    let error = run_with_libraries(
        "lib first\nsay(1)",
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect_err("cyclic library dependencies must be rejected");
    assert_eq!(error.kind, "Library Error");
    assert!(error.message.contains("Circular library dependency"));
}

#[test]
fn missing_transitive_library_dependency_is_reported() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), "lib colors\nfn draw(): { say(1) }".to_string()),
    ]);
    let error = run_with_libraries(
        "lib graphics\nsay(1)",
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect_err("missing transitive dependencies must be rejected");
    assert_eq!(error.kind, "Library Error");
    assert!(error.message.contains("colors"));
}


#[test]
fn errors_in_program_keep_original_line_numbers_after_libraries() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("base".to_string(), "fn helper(): {\n    ret 1\n}\n".to_string()),
    ]);
    let error = run_with_libraries(
        "lib base\n\nsay(missing)",
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect_err("undefined program variable should fail");
    assert_eq!(error.line, 3);
    assert!(!error.message.contains("In library"));
}

#[test]
fn runtime_errors_in_library_report_library_source_line() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("broken".to_string(), "fn broken(): {\n    ret missing\n}\n".to_string()),
    ]);
    let error = run_with_libraries(
        "lib broken\ncall broken()",
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect_err("undefined name in library should fail");
    assert_eq!(error.line, 2);
    assert!(error.message.contains("In library 'broken'"));
}



#[test]
fn lost_observatory_game_declares_nine_collectibles_and_a_finish() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
        ("game".to_string(), include_str!("../../libraries/game.arq").to_string()),
    ]);
    let output = run_with_libraries(
        include_str!("../../examples/12_lost_observatory.arq"),
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect("Lost Observatory game should execute");
    assert!(output.contains("@ARQON_TOUCH|world|Затерянная обсерватория|900|600|9"));
    assert!(output.contains("@ARQON_TOUCH|player|55|300"));
    assert_eq!(output.matches("@ARQON_TOUCH|crystal|").count(), 9);
    assert!(output.contains("@ARQON_TOUCH|exit|835|65"));
    assert!(output.contains("@ARQON_TOUCH|start"));
}

#[test]
fn graphics_primitives_example_emits_complete_frame_commands() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let output = run_with_libraries(
        include_str!("../../examples/11_graphics_primitives.arq"),
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect("graphics primitive example should run");
    for expected in [
        "@ARQON_GFX|window|Arqon Graphics|800|600",
        "@ARQON_GFX|clear|#101820",
        "@ARQON_GFX|rect|60|70|220|130|#ffffff",
        "@ARQON_GFX|circle|400|180|55|#66ccff",
        "@ARQON_GFX|line|80|280|700|420|5|#ffcc66",
        "@ARQON_GFX|text|80|500|30|#ffffff|Arqon Graphics API",
        "@ARQON_GFX|present",
    ] {
        assert!(output.contains(expected), "missing graphics command: {expected}");
    }
}

#[test]
fn runtime_graphics_showcase_uses_every_graphics_command() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let output = run_with_libraries(
        include_str!("../../examples/13_runtime_showcase.arq"),
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect("runtime showcase should execute");
    for expected in [
        "@ARQON_GFX|window|Arqon Runtime Showcase|800|600",
        "@ARQON_GFX|clear|#111820",
        "@ARQON_GFX|rect|45|55|250|150|#34495e",
        "@ARQON_GFX|circle|430|145|65|#2ecc71",
        "@ARQON_GFX|line|80|300|700|420|6|#f1c40f",
        "@ARQON_GFX|text|55|500|30|#ffffff|Arqon Graphics",
        "@ARQON_GFX|present",
    ] {
        assert!(output.contains(expected), "missing command: {expected}");
    }
    assert!(output.contains("Все команды graphics выполнены."));
}


#[test]
fn platformer_library_calls_a_real_host_native_function() {
    use arqon_engine::{run_with_libraries_and_native_functions, Value};
    use std::collections::HashMap;

    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
        ("game".to_string(), include_str!("../../libraries/game.arq").to_string()),
    ]);
    let mut launch = None;
    let output = run_with_libraries_and_native_functions(
        include_str!("../../examples/14_platformer_world.arq"),
        &libraries,
        |_| panic!("Platformer startup must not request terminal input"),
        |_| {},
        |name, args| {
            if name != "g_platformer_start_native" {
                return None;
            }
            if args.len() != 2 {
                return Some(Err("g_platformer_start_native expects title and seed".into()));
            }
            let title = match &args[0] {
                Value::Text(value) => value.clone(),
                _ => return Some(Err("Platformer title must be text".into())),
            };
            let seed = match &args[1] {
                Value::Number(value) if *value >= 0.0 && *value <= u32::MAX as f64 && value.fract() == 0.0 => *value as u64,
                _ => return Some(Err("Platformer seed must be a non-negative 32-bit integer".into())),
            };
            launch = Some((title, seed));
            Some(Ok(Value::Bool(true)))
        },
    ).expect("Platformer library must invoke the host-native function");

    assert!(output.is_empty(), "Game startup must not fake a runtime call through say(); unexpected output: {output:?}; launch: {launch:?}");
    assert_eq!(launch, Some(("Arqon: Большой мир".to_string(), 20261216)));
}


#[test]
fn graphics_advanced_api_emits_shapes_transforms_and_assets() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let source = r##"lib graphics
call g_window("Advanced | Graphics", 960, 640)
call g_clear("#101820")
call g_round_rect(20, 20, 180, 90, 12, "#334455")
call g_rect_outline(30, 30, 160, 70, 3, "#ffffff")
call g_ellipse(300, 100, 80, 40, "#55aaff")
call g_triangle(400, 40, 500, 180, 350, 180, "#ffaa55")
call g_arc(600, 100, 50, 0, 270, 4, "#ffffff")
call g_alpha(0.5)
call g_translate(10, 20)
call g_rotate(15)
call g_scale(2, 2)
call g_reset_transform()
call g_camera(0, 0, 1.25)
call g_clip_rect(0, 0, 900, 600)
call g_push_state()
call g_pop_state()
call g_text_align("center")
call g_font("sans-serif", "bold")
call g_shadow("#000000", 8, 2, 3)
call g_image(10, 10, 100, 100, "https://example.com/image.png")
call g_sprite(0, 0, 32, 32, 100, 100, 64, 64, "https://example.com/sheet.png")
call g_present()
"##;
    let output = run_with_libraries(source, &libraries, |_| Ok(String::new()), |_| {})
        .expect("advanced Graphics API must execute");
    for expected in [
        "@ARQON_GFX|window|Advanced | Graphics|960|640",
        "@ARQON_GFX|round_rect|20|20|180|90|12|#334455",
        "@ARQON_GFX|ellipse|300|100|80|40|#55aaff",
        "@ARQON_GFX|triangle|400|40|500|180|350|180|#ffaa55",
        "@ARQON_GFX|arc|600|100|50|0|270|4|#ffffff",
        "@ARQON_GFX|camera|0|0|1.25",
        "@ARQON_GFX|image|10|10|100|100|https://example.com/image.png",
        "@ARQON_GFX|sprite|0|0|32|32|100|100|64|64|https://example.com/sheet.png",
        "@ARQON_GFX|present",
    ] {
        assert!(output.contains(expected), "missing advanced Graphics command: {expected}");
    }
}


#[test]
fn graphics_curves_gradients_and_animated_sprites_execute() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let source = r##"lib graphics
call g_window("Motion", 800, 600)
call g_gradient_rect(0, 0, 800, 600, "#101820", "#304050")
call g_quadratic(10, 20, 80, 100, 160, 20, 3, "#ffffff")
call g_bezier(10, 100, 80, 0, 160, 200, 240, 100, 4, "#ffaa55")
call g_animated_sprite(32, 32, 6, 12, 100, 100, 128, 128, "https://example.test/sheet.png")
call g_present()
"##;
    let output = run_with_libraries(source, &libraries, |_| Ok(String::new()), |_| {})
        .expect("extended Graphics commands should execute");
    for expected in [
        "@ARQON_GFX|gradient_rect|0|0|800|600|#101820|#304050",
        "@ARQON_GFX|quadratic|10|20|80|100|160|20|3|#ffffff",
        "@ARQON_GFX|bezier|10|100|80|0|160|200|240|100|4|#ffaa55",
        "@ARQON_GFX|animated_sprite|32|32|6|12|100|100|128|128|https://example.test/sheet.png",
    ] {
        assert!(output.contains(expected), "missing Graphics command: {expected}");
    }
}


#[test]
fn graphics_liquid_glass_api_emits_panel_blur_and_rounded_clip_commands() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let source = r##"lib graphics
call g_window("Liquid Glass", 960, 640)
call g_clear("#101820")
call g_round_rect_outline(20, 20, 300, 180, 24, 2, "rgba(255,255,255,0.4)")
call g_push_state()
call g_clip_round_rect(30, 30, 280, 160, 20)
call g_pop_state()
call g_backdrop_blur(40, 40, 260, 140, 18, 16)
call g_glass_panel(40, 40, 260, 140, 18, 16, "#ffffff", 0.12, "rgba(255,255,255,0.35)", 1)
call g_present()
"##;
    let output = run_with_libraries(source, &libraries, |_| Ok(String::new()), |_| {})
        .expect("Liquid Glass Graphics API should execute");
    for expected in [
        "@ARQON_GFX|round_rect_outline|20|20|300|180|24|2|rgba(255,255,255,0.4)",
        "@ARQON_GFX|clip_round_rect|30|30|280|160|20",
        "@ARQON_GFX|backdrop_blur|40|40|260|140|18|16",
        "@ARQON_GFX|glass_panel|40|40|260|140|18|16|#ffffff|0.12|rgba(255,255,255,0.35)|1",
        "@ARQON_GFX|present",
    ] {
        assert!(output.contains(expected), "missing Liquid Glass command: {expected}");
    }
}


#[test]
fn liquid_glass_dashboard_example_runs() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let output = run_with_libraries(
        include_str!("../../examples/16_liquid_glass_dashboard.arq"),
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect("Liquid Glass dashboard example should execute");
    assert!(output.contains("@ARQON_GFX|glass_panel|"));
    assert!(output.contains("@ARQON_GFX|round_rect|"));
    assert!(output.contains("@ARQON_GFX|present"));
}


#[test]
fn liquid_glass_command_center_example_runs() {
    use std::collections::HashMap;
    let libraries = HashMap::from([
        ("graphics".to_string(), include_str!("../../libraries/graphics.arq").to_string()),
    ]);
    let output = run_with_libraries(
        include_str!("../../examples/17_liquid_glass_command_center.arq"),
        &libraries,
        |_| Ok(String::new()),
        |_| {},
    ).expect("Liquid Glass command center example should execute");
    assert!(output.contains("@ARQON_GFX|glass_panel|"));
    assert!(output.matches("@ARQON_GFX|glass_panel|").count() >= 10);
    assert!(output.contains("@ARQON_GFX|round_rect|"));
    assert!(output.contains("@ARQON_GFX|present"));
}
