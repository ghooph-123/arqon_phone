use arqon_engine::{run, run_with_input};

fn assert_error(source: &str, expected_kind: &str) {
    let error = run(source).expect_err("program should fail");
    assert!(
        error.contains(expected_kind),
        "expected {expected_kind:?}, got {error:?} for source:\n{source}"
    );
}

#[test]
fn stress_list_values_preserve_types_order_and_nested_values() {
    let source = r#"
let values = [17, "17", True, False, [1, "two", [3]]]
say(type(values nm 0), ":", values nm 0)
say(type(values nm 1), ":", values nm 1)
say(type(values nm 2), ":", values nm 2)
say(type(values nm 3), ":", values nm 3)
say(type(values nm 4), ":", values nm 4)
say(values)
"#;
    assert_eq!(
        run(source).unwrap(),
        "Number:17\nText:17\nBoolean:True\nBoolean:False\nList:1, two, 3\n17, 17, True, False, 1, two, 3\n"
    );
}

#[test]
fn stress_list_literals_evaluate_variables_calls_and_input_once() {
    let source = r#"
let name = "before"
let count = 12
fn make_value(): {
    ret "from-function"
}
let values = [name, count, call make_value(), inp("value: ")]
ch name = "after"
ch count = 99
say(values)
say(name)
say(count)
"#;
    let mut prompts = Vec::new();
    let output = run_with_input(source, |prompt| {
        prompts.push(prompt.to_string());
        Ok("input, still one element".to_string())
    }).unwrap();

    assert_eq!(prompts, vec!["value: "]);
    assert_eq!(
        output,
        "before, 12, from-function, input, still one element\nafter\n99\n"
    );
}

#[test]
fn stress_cln_is_independent_from_original_nested_list() {
    let source = r#"
let original = [1, [2, [3, 4]], "tail"]
let copied = cln(original)
ch original nm 1 = [200, [300]]
ch original nm 0 = 999
say(copied)
say(original)
say(type(cln(15)))
say(type(cln("text")))
say(type(cln(True)))
say(type(cln([1, [2]])))
"#;
    assert_eq!(
        run(source).unwrap(),
        "1, 2, 3, 4, tail\n999, 200, 300, tail\nNumber\nText\nBoolean\nList\n"
    );
}

#[test]
fn stress_has_checks_every_supported_value_type_strictly() {
    let source = r#"
let values = [0, 1, "1", True, False, [1, "x"], []]
say(has(values, 0))
say(has(values, 1))
say(has(values, "1"))
say(has(values, True))
say(has(values, False))
say(has(values, [1, "x"]))
say(has(values, []))
say(has(values, "missing"))
"#;
    assert_eq!(
        run(source).unwrap(),
        "True\nTrue\nTrue\nTrue\nTrue\nTrue\nTrue\nFalse\n"
    );
}

#[test]
fn stress_list_iteration_handles_nested_lists_and_nested_loops() {
    let source = r#"
let groups = [[1, 2], ["a", "b"], [True]]
let result = []
lp groups as group:
{
    lp group as value:
    {
        add result value
    }
}
say(result)
"#;
    assert_eq!(run(source).unwrap(), "1, 2, a, b, True\n");
}

#[test]
fn stress_list_iteration_allows_other_lists_and_counting_loops() {
    let source = r#"
let source = [2, 3]
let output = []
lp source as item:
{
    add output item
    add output item
    lp 2:
    {
        add output "x"
    }
}
say(output)
say(source)
"#;
    assert_eq!(
        run(source).unwrap(),
        "2, 2, x, x, 3, 3, x, x\n2, 3\n"
    );
}

#[test]
fn stress_list_commands_compose_without_leaking_between_runs() {
    let source = r#"
let values = [10, 20, 30, 40]
del values 0
del values 2
add values 50
add values 1 15
say(values)
clear values
add values "fresh"
say(values)
"#;
    assert_eq!(run(source).unwrap(), "20, 15, 30, 50\nfresh\n");
    assert_eq!(run("let values = [1, 2] :: say(values)").unwrap(), "1, 2\n");
}

#[test]
fn stress_invalid_arguments_and_names_return_the_expected_error_categories() {
    assert_error("let values = [1] :: say(has(values, 1, 2))", "Argument Error");
    assert_error("let values = [1] :: say(has(values))", "Argument Error");
    assert_error("say(has(missing, 1))", "Name Error");
    assert_error("let value = 1 :: say(has(value, 1))", "Type Error");
    assert_error("say(cln())", "Argument Error");
    assert_error("say(cln(1, 2))", "Argument Error");
    assert_error("say(cln(missing))", "Name Error");
    assert_error("clear missing", "Name Error");
    assert_error("let value = 1 :: clear value", "Type Error");
    assert_error("del missing 0", "Name Error");
    assert_error("let value = 1 :: del value 0", "Type Error");
    assert_error("let values = [1] :: del values 1", "Index Error");
}

#[test]
fn stress_list_loop_rejects_mutation_of_its_source_on_every_command_path() {
    assert_error("let values = [1] :: lp values as item: { add values 2 }", "Runtime Error");
    assert_error("let values = [1] :: lp values as item: { del values 0 }", "Runtime Error");
    assert_error("let values = [1] :: lp values as item: { clear values }", "Runtime Error");
    assert_error("let values = [1] :: lp values as item: { ch values = [2] }", "Runtime Error");
    assert_error("let values = [1] :: lp values as item: { ch values nm 0 = 2 }", "Runtime Error");
}

#[test]
fn stress_loop_scope_empty_lists_and_old_counting_loop_remain_compatible() {
    let source = r#"
let item = "outside"
let empty = []
let values = [1, "two", True]
lp empty as item:
{
    say("must-not-run")
}
lp values as item:
{
    say(type(item), ":", item)
}
lp 2:
{
    say("old-loop")
}
say(item)
"#;
    assert_eq!(
        run(source).unwrap(),
        "Number:1\nText:two\nBoolean:True\nold-loop\nold-loop\noutside\n"
    );
}

#[test]
fn stress_multiline_blocks_and_say_line_rules_are_enforced() {
    let source = r#"
fn compute():
{
    ret 6 * 7
}
if True:
{
    say(call compute())
}
"#;
    assert_eq!(run(source).unwrap(), "42\n");
    assert_error("if True:\n    {\n        say(1)\n    }", "Syntax Error");
    assert_error("if True:\n{\n    say(1)\n    }", "Syntax Error");
    assert_error("if True:\n\t{\n    say(1)\n}", "Syntax Error");
    assert_error("say(\n 1,\n 2\n)", "Syntax Error");
}

#[test]
fn stress_function_calls_inside_list_loops_keep_local_scope() {
    let source = r#"
let values = [1, 2, 3]
let result = []
fn transform(value): {
    let doubled = value * 2
    ret doubled
}
lp values as item:
{
    add result call transform(item)
}
say(result)
"#;
    assert_eq!(run(source).unwrap(), "2, 4, 6\n");
}
