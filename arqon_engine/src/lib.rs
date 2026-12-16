use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKGfn run_with_io_seeded<F, O>(
    source: &str,
    input: F,
    on_output: O,
    replay_seed: Option<u64>,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    let mut native_function = |_: &str, _: Vec<Value>| None;
    run_with_io_seeded_and_native(source, input, on_output, replay_seed, &mut native_function)
}

fn run_with_io_seeded_and_native<F, O>(
    source: &str,
    mut input: F,
    mut on_output: O,
    replay_seed: Option<u64>,
    native_function: &mut dyn FnMut(&str, Vec<Value>) -> Option<Result<Value, String>>,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error(
            "Resource Limit Error",
            "Program source exceeds the maximum supported size",
            1,
        ));
    }

    let tokens = tokenize(source)?;
    if tokens.len() > MAX_TOKEN_COUNT {
        return Err(error(
            "Resource Limit Error",
            "Program contains too many tokens",
            1,
        ));
    }

    let mut delimiter_depth = 0usize;
    for token in &tokens {
        match &token.kind {
            TokenKind::LeftParen | TokenKind::LeftBracket | TokenKind::LeftBrace => {
                delimiter_depth += 1;
                if delimiter_depth > MAX_DELIMITER_DEPTH {
                    return Err(error(
                        "Syntax Error",
                        "Maximum nesting depth exceeded",
                        token.line,
                    ));
                }
            }
            TokenKind::RightParen | TokenKind::RightBracket | TokenKind::RightBrace => {
                delimiter_depth = delimiter_depth.saturating_sub(1);
            }
            _ => {}
        }
    }

    let mut parser = Parser::new(tokens);
    let statements = parser.parse_program()?;

    let mut runtime = Runtime::new(&mut input, &mut on_output, native_function, replay_seed);
    runtime.execute_block(&statements)?;

    Ok(runtime.output)
}

/// Result of one browser-editor replay pass. When prompt is Some, collect
/// that input and call run_with_replay again with the full input list.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayOutcome {
    pub output: String,
    pub prompt: Option<String>,
}

const REPLAY_INPUT_REQUIRED: &str = "__ARQON_BROWSER_INPUT_REQUIRED__";
const REPLAY_INPUT_LIMIT: &str = "__ARQON_BROWSER_INPUT_LIMIT__";
const MAX_REPLAY_INPUTS: usize = 64;

/// Browser-only resumable execution. The source is replayed with previously
/// entered inputs; a fixed random seed keeps random() results stable.
pub fn run_with_replay(source: &str, inputs: &[String], seed: u64) -> Result<ReplayOutcome, ArqonError> {
    run_with_replay_and_libraries(source, &HashMap::new(), inputs, seed)
}

/// Browser replay execution with explicitly supplied library sources.
pub fn run_with_replay_and_libraries(
    source: &str,
    libraries: &HashMap<String, String>,
    inputs: &[String],
    seed: u64,
) -> Result<ReplayOutcome, ArqonError> {
    let resolved_source = resolve_library_source(source, libraries)?;
    let source = resolved_source.text.as_str();
    if inputs.len() > MAX_REPLAY_INPUTS {
        return Err(error("Resource Limit Error", "Browser execution supports at most 64 input prompts per run", 1));
    }

    let mut input_index = 0usize;
    let mut pending_prompt = None;
    let mut output = String::new();

    let result = run_with_io_seeded(
        source,
        |message| {
            if let Some(value) = inputs.get(input_index) {
                input_index += 1;
                Ok(value.clone())
            } else if input_index >= MAX_REPLAY_INPUTS {
                Err(REPLAY_INPUT_LIMIT.to_string())
            } else {
                pending_prompt = Some(message.to_string());
                Err(REPLAY_INPUT_REQUIRED.to_string())
            }
        },
        |chunk| output.push_str(chunk),
        Some(seed),
    );

    match result {
        Ok(_) => Ok(ReplayOutcome { output, prompt: None }),
        Err(error_value) if error_value.kind == "Runtime Error" && error_value.message == REPLAY_INPUT_REQUIRED =>
            Ok(ReplayOutcome { output, prompt: pending_prompt }),
        Err(error_value)
            if error_value.kind == "Runtime Error" && error_value.message == REPLAY_INPUT_LIMIT =>
        {
            Err(error("Resource Limit Error", "Browser execution supports at most 64 input prompts per run", error_value.line))
        }
        Err(error_value) => Err(map_resolved_error(error_value, &resolved_source.origins)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_exists() {
        assert_eq!(VERSION, "1.1.0");
    }

    #[test]
    fn prints_text() {
        assert_eq!(run("say(\"Hello\")").unwrap(), "Hello\n");
    }

    #[test]
    fn calculates_numbers() {
        assert_eq!(run("say(5 + 3)").unwrap(), "8\n");
    }

    #[test]
    fn concatenates_strings() {
        assert_eq!(run("say(\"ABV\" + \"BGDE\")").unwrap(), "ABVBGDE\n");
    }

    #[test]
    fn variables_work() {
        let program = r#"
let name = "Alex"
say("Hello, {name}!")
"#;
        assert_eq!(run(program).unwrap(), "Hello, Alex!\n");
    }

    #[test]
    fn output_is_emitted_in_execution_order_around_multiple_inputs() {
        use std::cell::RefCell;

        let events = RefCell::new(Vec::<String>::new());
        let program = r#"
say("Before first input")
let first = inp("First: ")
say("After first: {first}")
let second = inp("Second: ")
say("After second: {second}")
"#;

        let result = run_with_io(
            program,
            |prompt| {
                events.borrow_mut().push(format!("input:{prompt}"));
                Ok(if prompt == "First: " { "A" } else { "B" }.into())
            },
            |chunk| events.borrow_mut().push(format!("output:{}", chunk.trim_end())),
        ).unwrap();

        assert_eq!(result, "Before first input\nAfter first: A\nAfter second: B\n");
        assert_eq!(
            *events.borrow(),
            vec![
                "output:Before first input",
                "input:First: ",
                "output:After first: A",
                "input:Second: ",
                "output:After second: B",
            ].into_iter().map(str::to_string).collect::<Vec<_>>()
        );
    }

    #[test]
    fn input_callback_is_called() {
        let mut received = String::new();

        run_with_input(
            r#"let name = inp("Name: ")
say(name)"#,
            |prompt| {
                received = prompt.to_string();
                Ok("Alex".into())
            },
        )
        .unwrap();

        assert_eq!(received, "Name: ");
    }

    #[test]
    fn lists_work() {
        let program = r#"
let mods = ["Iris", "Sodium", "OptiFine"]
say(mods)
say(mods 0)
"#;

        assert_eq!(run(program).unwrap(), "Iris, Sodium, OptiFine\nIris\n");
    }

    #[test]
    fn list_add_works() {
        let program = r#"
let mods = ["Iris", "Sodium"]
add mods "OptiFine"
add mods 1 "Lithium"
say(mods)
"#;

        assert_eq!(run(program).unwrap(), "Iris, Lithium, Sodium, OptiFine\n");
    }

    #[test]
    fn if_works() {
        let program = r#"
let age = 20
if age >= 18: {
    say("Adult")
else:
    say("Child")
}
"#;

        assert_eq!(run(program).unwrap(), "Adult\n");
    }

    #[test]
    fn while_works() {
        let program = r#"
let age = 15
while age < 18: {
    ch age = age + 1
}
say(age)
"#;

        assert_eq!(run(program).unwrap(), "18\n");
    }

    #[test]
    fn lp_works() {
        let program = r#"
lp 3: {
    say("Hi")
}
"#;

        assert_eq!(run(program).unwrap(), "Hi\nHi\nHi\n");
    }

    #[test]
    fn functions_and_return_work() {
        let program = r#"
fn double(num): {
    let result = num * 2
    ret result
}
let answer = call double(5)
say(answer)
"#;

        assert_eq!(run(program).unwrap(), "10\n");
    }

    #[test]
    fn local_variable_shadows_global() {
        let program = r#"
let a = 20
fn test(): {
    let a = 15
    say(a)
}
say(a)
call test()
say(a)
"#;

        assert_eq!(run(program).unwrap(), "20\n15\n20\n");
    }

    #[test]
    fn inline_separator_works() {
        assert_eq!(
            run(r#"let a = 5 :: let b = 10 :: say(a + b)"#).unwrap(),
            "15\n"
        );
    }

    #[test]
    fn logical_operators_work() {
        let program = r#"
let age = 20
if age >= 18 and age < 30: {
    say("OK")
else:
    say("No")
}
"#;

        assert_eq!(run(program).unwrap(), "OK\n");
    }

    #[test]
    fn builtins_work() {
        let program = r#"
say(len("Arqon"))
say(cnt("Hello Arqon", "Arqon"))
say(round(3.14159, 2))
"#;
        assert_eq!(run(program).unwrap(), "5\nTrue\n3.14\n");
    }

    #[test]
    fn list_nm_size_and_index_work() {
        let p = r#"let mods = ["Fabric", "OptiFine", "Sodium"]
say(mods nm)
say(mods nm 1)"#;
        assert_eq!(run(p).unwrap(), "3\nOptiFine\n");
    }

    #[test]
    fn list_change_with_nm_works() {
        let p = r#"let mods = ["Fabric", "OptiFine", "Sodium"]
ch mods nm 1 = "Iris"
say(mods)"#;
        assert_eq!(run(p).unwrap(), "Fabric, Iris, Sodium\n");
    }

    #[test]
    fn add_accepts_variable_index_and_value() {
        let p = r#"let mods = ["Fabric", "OptiFine", "Sodium"]
let position = 1
let new_mod = "Iris"
add mods position new_mod
say(mods)"#;
        assert_eq!(run(p).unwrap(), "Fabric, Iris, OptiFine, Sodium\n");
    }

    #[test]
    fn inp_text_can_be_used_as_list_index() {
        let p = r#"let mods = ["Fabric", "OptiFine"]
let position = inp()
say(mods nm position)"#;
        let output = run_with_input(p, |_| Ok("1".into())).unwrap();
        assert_eq!(output, "OptiFine\n");
    }

    #[test]
    fn exponentiation_precedes_unary_minus() {
        assert_eq!(run("say(-2 ** 2)").unwrap(), "-4\n");
    }

    #[test]
    fn random_semicolon_choice_works() {
        let result = run(r#"say(random("A"; "B"; "C"))"#).unwrap();
        assert!(["A\n", "B\n", "C\n"].contains(&result.as_str()));
    }

    #[test]
    fn random_rejects_mixed_separators() {
        assert!(run("say(random(1, 2; 3))").is_err());
    }

    #[test]
    fn addition_overflow_returns_error() {
        let result = run("say(10 ** 308 + 10 ** 308)");
        assert!(result.unwrap_err().contains("Overflow Error"));
    }

    #[test]
    fn fixed_number_addition_overflow_returns_error() {
        let result = run("say(10 ** 308 + 0.0 + 10 ** 308)");
        assert!(result.unwrap_err().contains("Overflow Error"));
    }

    #[test]
    fn round_overflow_returns_error() {
        let result = run("say(round(10 ** 308, 15))");
        assert!(result.unwrap_err().contains("Overflow Error"));
    }

    #[test]
    fn random_rejects_unrepresentable_range_without_panicking() {
        let result = std::panic::catch_unwind(|| {
            run("say(random(-9223372036854775808, 9223372036854775807))")
        });
        assert!(result.is_ok());
        assert!(result.unwrap().is_err());
    }

    #[test]
    fn random_rejects_scaled_overflow_without_panicking() {
        let result = std::panic::catch_unwind(|| {
            run("say(random(10 ** 308, 10 ** 308))")
        });
        assert!(result.is_ok());
        assert!(result.unwrap().is_err());
    }

    #[test]
    fn numeric_values_inside_lists_compare_by_value() {
        assert_eq!(run("let a = [1] :: let b = [1.0] :: say(a == b)").unwrap(), "True\n");
    }

    #[test]
    fn nested_list_numeric_values_compare_by_value() {
        assert_eq!(
            run("let a = [[1]] :: let b = [[1.0]] :: say(a == b)").unwrap(),
            "True\n"
        );
    }

    #[test]
    fn add_evaluates_index_before_value() {
        let program = r#"
let order = 0
fn index(): {
    ch order = order * 10 + 1
    ret 0
}
fn value(): {
    ch order = order * 10 + 2
    ret "X"
}
let items = ["A"]
add items call index() call value()
say(order)
"#;
        assert_eq!(run(program).unwrap(), "12\n");
    }

    #[test]
    fn list_equality_rejects_incompatible_element_types() {
        let result = run(r#"let a = [1] :: let b = ["1"] :: say(a == b)"#);
        assert!(result.unwrap_err().contains("Type Error"));
    }

    #[test]
    fn nested_list_equality_rejects_incompatible_element_types() {
        let result = run("let a = [[True]] :: let b = [[1]] :: say(a == b)");
        assert!(result.unwrap_err().contains("Type Error"));
    }

    #[test]
    fn lists_with_different_lengths_are_not_equal() {
        assert_eq!(
            run("let a = [1, 2] :: let b = [1] :: say(a == b)").unwrap(),
            "False\n"
        );
    }

    #[test]
    fn excessive_delimiter_nesting_returns_error() {
        let source = format!("say({}1{})", "(".repeat(200), ")".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum nesting depth"));
    }

    #[test]
    fn excessive_unary_nesting_returns_error() {
        let source = format!("say({}1)", "-".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum unary operator"));
    }

    #[test]
    fn excessive_operator_chain_returns_error() {
        let source = format!("say({}1)", "1 + ".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum operator chain length"));
    }

    #[test]
    fn excessive_power_nesting_returns_error() {
        let source = format!("say({}1)", "1 ** ".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum exponentiation"));
    }

    #[test]
    fn oversized_source_returns_error() {
        let source = " ".repeat(MAX_SOURCE_BYTES + 1);
        assert!(run(&source).unwrap_err().contains("Resource Limit Error"));
    }

    #[test]
    fn nested_loops_obey_global_iteration_budget() {
        let source = "lp 1001: { lp 1001: {} }";
        assert!(run(source).unwrap_err().contains("Maximum total loop iteration"));
    }

    #[test]
    fn text_concatenation_obeys_size_limit() {
        let source = r#"
let text = "x"
let counter = 0
while counter < 25: {
    ch text = text + text
    ch counter = counter + 1
}
say(text)
"#;
        assert!(run(source).unwrap_err().contains("Maximum text value size"));
    }

    #[test]
    fn oversized_input_text_returns_error() {
        let result = run_with_input("say(inp())", |_| Ok("x".repeat(MAX_TEXT_BYTES + 1)));
        assert!(result.unwrap_err().message.contains("Maximum text value size"));
    }

    #[test]
    fn interpolation_expansion_obeys_size_limit() {
        let result = run_with_input(
            "let text = inp() :: say(\"{text}{text}\")",
            |_| Ok("x".repeat(MAX_TEXT_BYTES)),
        );
        assert!(result.unwrap_err().message.contains("Maximum interpolated text size"));
    }

    #[test]
    fn list_item_count_limit_is_enforced() {
        let items = std::iter::repeat("0")
            .take(MAX_LIST_ITEMS + 1)
            .collect::<Vec<_>>()
            .join(",");
        let source = format!("let items = [{items}]");
        assert!(run(&source).unwrap_err().contains("List exceeds the maximum supported"));
    }

    #[test]
    fn fixed_number_precision_counts_toward_list_size_limit() {
        let precision = "1".repeat(900_000);
        let literal = format!("0.{precision}");
        let elements = std::iter::repeat("value")
            .take(19)
            .collect::<Vec<_>>()
            .join(", ");
        let source = format!("\nlet value = {literal} :: let values = [{elements}]");
        let error = run_with_input(&source, |_| Ok(String::new())).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("List exceeds the maximum supported size"));
    }

    #[test]
    fn list_total_size_limit_is_enforced() {
        let chunk = "x".repeat(MAX_LIST_BYTES / 2 + 1);
        let result = run_with_input(
            "let items = [inp()] :: add items inp()",
            |_| Ok(chunk.clone()),
        );
        assert!(result.unwrap_err().message.contains("List exceeds the maximum supported size"));
    }

    #[test]
    fn oversized_output_returns_error() {
        let text = "x".repeat(200);
        let source = format!("let text = \"{text}\" :: lp 100000: {{ say(text) }}");
        assert!(run(&source).unwrap_err().contains("Maximum program output size"));
    }

    #[test]
    fn excessive_token_count_returns_error() {
        let source = "say(0)::".repeat(MAX_TOKEN_COUNT / 5 + 1);
        assert!(run(&source).unwrap_err().contains("too many tokens"));
    }

    #[test]
    fn recursive_function_depth_returns_error() {
        let source = r#"
fn recurse(n): {
    ret call recurse(n + 1)
}
say(call recurse(0))
"#;
        let result = std::panic::catch_unwind(|| run(source));
        assert!(result.is_ok());
        assert!(result.unwrap().unwrap_err().contains("Maximum function call depth"));
    }

    #[test]
    fn interpolation_size_error_reports_the_literal_line() {
        let chunk = "x".repeat(MAX_TEXT_BYTES / 2 + 1);
        let program = r#"let big = inp()
say("{big}{big}")"#;
        let error = run_with_input(program, |_| Ok(chunk.clone())).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("Maximum interpolated text size"));
    }

    #[test]
    fn say_checks_output_limit_while_building_the_line() {
        let chunk = "x".repeat(MAX_OUTPUT_BYTES / 2 + 1);
        let result = run_with_input(
            "let text = inp() :: say(text, text)",
            |_| Ok(chunk.clone()),
        );
        assert!(result.unwrap_err().message.contains("Maximum program output size"));
    }

    #[test]
    fn empty_say_cannot_exceed_output_limit() {
        let text = "x".repeat(MAX_OUTPUT_BYTES - 1);
        let result = run_with_input(
            "let text = inp() :: say(text) :: say()",
            |_| Ok(text.clone()),
        );
        assert!(result.unwrap_err().message.contains("Maximum program output size"));
    }

    #[test]
    fn function_arguments_obey_aggregate_memory_limit() {
        let chunk = "x".repeat(MAX_LIST_BYTES / 2 + 1);
        let program = r#"
let text = inp()
fn consume(first, second): {
    say("unreachable")
}
call consume(text, text)
"#;
        let result = run_with_input(program, |_| Ok(chunk.clone()));
        assert!(result.unwrap_err().message.contains("Argument values exceed"));
    }

    #[test]
    fn random_choice_arguments_obey_aggregate_memory_limit() {
        let chunk = "x".repeat(MAX_LIST_BYTES / 2 + 1);
        let result = run_with_input(
            "let text = inp() :: say(random(text; text; text))",
            |_| Ok(chunk.clone()),
        );
        assert!(result.unwrap_err().message.contains("Argument values exceed"));
    }

    #[test]
    fn common_user_errors_return_controlled_arqon_errors() {
        let cases = [
            ("say(missing)", "Name Error"),
            ("say(1 / 0)", "Zero Division Error"),
            ("say(1 % 0)", "Zero Division Error"),
            ("say(1 + True)", "Type Error"),
            ("say(-True)", "Type Error"),
            ("say(not 1)", "Type Error"),
            ("say(True < False)", "Type Error"),
            ("if 1: {}", "Type Error"),
            ("break", "Runtime Error"),
            ("ret 1", "Runtime Error"),
            ("let x = 1 :: let x = 2", "Name Error"),
            ("let x = [1] :: say(x nm -1)", "Index Error"),
            ("let x = [1] :: say(x nm 1)", "Index Error"),
            ("let x = [1] :: add x 3 \"x\"", "Index Error"),
            ("let x = 1 :: ch x nm 0 = 2", "Type Error"),
            ("let x = 1 :: add x \"x\"", "Type Error"),
            ("lp -1: {}", "Value Error"),
            ("lp 1.5: {}", "Value Error"),
            ("fn f(a): { ret a } :: call f()", "Argument Error"),
            ("fn f(a): { ret a } :: call f(1, 2)", "Argument Error"),
            ("fn f(a, a): { ret a }", "Name Error"),
            ("say(random(5, 1))", "Value Error"),
            ("say(random(\"A\"))", "Argument Error"),
            ("say(len(True))", "Type Error"),
            ("say(cnt(\"x\", 1))", "Type Error"),
            ("say(round(1, 16))", "Argument Error"),
            ("say(inp(1))", "Type Error"),
            ("say(1, )", "Syntax Error"),
        ];

        for (program, expected_kind) in cases {
            let result = run(program);
            assert!(
                result.as_ref().is_err_and(|message| message.contains(expected_kind)),
                "Expected {expected_kind} for {program:?}, got {result:?}"
            );
        }
    }

    #[test]
    fn logical_operators_short_circuit() {
        assert_eq!(
            run("say(False and missing) :: say(True or missing)").unwrap(),
            "False\nTrue\n"
        );
    }

    #[test]
    fn runtime_errors_report_the_source_line() {
        let error = run_with_input("let value = 1\nsay(missing)", |_| Ok(String::new()))
            .unwrap_err();
        assert_eq!(error.line, 2);
    }

    #[test]
    fn randomized_source_corpus_never_panics() {
        let alphabet = [
            'a', 'Z', '0', '9', '_', ' ', '\n', '\r', '\t', '"', '\\', '/',
            '+', '-', '*', '%', '=', '!', '<', '>', '(', ')', '[', ']', '{', '}',
            ',', ';', ':', '.', 'и', '🙂',
        ];
        let mut state = 0xA7C3_91E5_D42B_680Fu64;

        for case in 0..2_048 {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let length = (state as usize) % 128;
            let mut source = String::with_capacity(length * 4);

            for _ in 0..length {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                source.push(alphabet[(state as usize) % alphabet.len()]);
            }

            let result = std::panic::catch_unwind(|| run(&source));
            assert!(result.is_ok(), "Engine panicked on randomized case {case}: {source:?}");
        }
    }

    #[test]
    fn invalid_programs_never_panic_for_token_triples() {
        let tokens = [
            "let", "say", "if", "fn", "call", "ret", "break", "add", "ch",
            "[", "]", "(", ")", "{", "}", ":", "::", ",", ";", "+",
            "-", "*", "/", "%", "**", "==", "!=", ">", "<", "and",
            "or", "not", "True", "False", "0", "1.2", r#""x""#, "_bad", "bad_",
        ];

        for first in tokens {
            for second in tokens {
                for third in tokens {
                    let source = format!("{first} {second} {third}");
                    let result = std::panic::catch_unwind(|| run(&source));
                    assert!(result.is_ok(), "Engine panicked on: {source}");
                }
            }
        }
    }
    #[test]
    fn browser_replay_pauses_and_resumes_at_each_input_in_order() {
        let program = r#"say("Before first")
let first = inp("First: ")
say("After first: {first}")
let second = inp("Second: ")
say("After second: {second}")"#;

        let first = run_with_replay(program, &[], 123).unwrap();
        assert_eq!(first.output, "Before first\n");
        assert_eq!(first.prompt.as_deref(), Some("First: "));

        let second = run_with_replay(program, &["A".into()], 123).unwrap();
        assert_eq!(second.output, "Before first\nAfter first: A\n");
        assert_eq!(second.prompt.as_deref(), Some("Second: "));

        let complete = run_with_replay(program, &["A".into(), "B".into()], 123).unwrap();
        assert_eq!(complete.output, "Before first\nAfter first: A\nAfter second: B\n");
        assert_eq!(complete.prompt, None);
    }

    #[test]
    fn browser_replay_keeps_random_values_stable_between_passes() {
        let program = r#"let value = random(1, 100000)
say(value)
let answer = inp("Answer: ")
say(value)"#;

        let before_input = run_with_replay(program, &[], 987654).unwrap();
        let after_input = run_with_replay(program, &["ok".into()], 987654).unwrap();

        assert_eq!(before_input.prompt.as_deref(), Some("Answer: "));
        assert_eq!(after_input.prompt, None);
        assert!(after_input.output.starts_with(&before_input.output));
        let lines: Vec<&str> = after_input.output.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], lines[1]);
    }

    #[test]
    fn browser_replay_rejects_excessive_input_count() {
        let inputs = vec![String::new(); MAX_REPLAY_INPUTS];
        let program = (0..=MAX_REPLAY_INPUTS)
            .map(|index| format!("let value{index} = inp()"))
            .collect::<Vec<_>>()
            .join("\n");
        let result = run_with_replay(&program, &inputs, 1);
        assert_eq!(result.unwrap_err().kind, "Resource Limit Error");
    }

}