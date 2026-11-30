mod support;
use support::each_program;

const TYPES: &str = r#"
use std::test::assert_eq
enum P {
  None,
  At(String),
}
type R {
  a: Bool,
  b: String,
}
"#;

#[test]
fn assert_eq_rejects_differing_enums_and_records_no_function_returns() {
    for comparison in [
        r#"assert_eq (P::At("a")) (P::At("b"))"#,
        r#"assert_eq (P::None) (P::At("a"))"#,
        r#"assert_eq (R { a: true, b: "x" }) (R { a: true, b: "y" })"#,
        r#"assert_eq [P::At("a")] [P::At("b")]"#,
    ] {
        let source = format!("{TYPES}{comparison}\necho should-not-print\n");
        each_program(&source, |shell, _, (status, stdout, stderr)| {
            assert_ne!(status, 0, "{shell}: {comparison}\n{stderr}");
            assert!(!stdout.contains("should-not-print"), "{shell}: {stdout}");
            assert!(stderr.contains("assert_eq failed"), "{shell}: {stderr}");
            assert!(!stderr.contains("not found"), "{shell}: {stderr}");
        });
    }
}

#[test]
fn assert_eq_accepts_equal_enums_and_records() {
    let source = format!(
        r#"{TYPES}
fn check(p: P) {{
  let q = P::At("a")
  assert_eq $p $q
}}
let r = R {{ a: true, b: "x" }}
assert_eq $r (R {{ a: true, b: "x" }})
assert_eq (P::None) (P::None)
check (P::At("a"))
assert_eq [P::At("a"), P::None] [P::At("a"), P::None]
echo equal
"#
    );
    each_program(&source, |shell, _, (status, stdout, stderr)| {
        assert_eq!(
            (status, stdout.as_str()),
            (0, "equal\n"),
            "{shell}: {stderr}"
        );
    });
}
