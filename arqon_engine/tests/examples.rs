use arqon_engine::run_with_input;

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
