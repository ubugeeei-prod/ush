mod support;

use support::each_program;
use ush_compiler::UshCompiler;

#[test]
fn expressions_allow_call_arguments_with_parentheses_inside_strings() {
    let output = UshCompiler::default()
        .compile_source(
            r#"
            use std::regex::capture
            print $ capture("release-v0.3.4", "v([0-9.]+)", 1)
            "#,
        )
        .expect("compile source");

    assert!(output.contains("ush_fn_std__regex__capture"));
}

#[test]
fn text_after_a_closing_bracket_is_not_dropped() {
    let prelude = r#"
        enum Shape {
          Full(Int),
          Http { code: Int },
        }
        let xs = ["a", "b", "c"]
    "#;
    for (line, message) in [
        ("xs.len() - 1", "unsupported expression: xs.len() - 1"),
        ("xs.len() * 2", "unsupported expression: xs.len() * 2"),
        (
            "Shape::Full(1) - 1",
            "invalid function call: Shape::Full(1) - 1",
        ),
        (
            "Shape::Http { code: 1 } - 1",
            "unknown function: Shape::Http",
        ),
    ] {
        let error = UshCompiler::default()
            .compile_source(&format!("{prelude}let c = {line}\n"))
            .expect_err("trailing text must not compile");
        assert!(format!("{error:#}").contains(message), "{line}: {error:#}");
    }
}

#[test]
fn adding_to_a_method_call_keeps_the_addition() {
    each_program(
        "let xs = [\"a\", \"b\", \"c\"]\nlet c = xs.len() + 1\necho c $c\n",
        |shell, _, (status, stdout, stderr)| {
            assert_eq!(status, 0, "{shell}: {stderr}");
            assert_eq!(stdout, "c 4\n", "{shell}");
        },
    );
}
