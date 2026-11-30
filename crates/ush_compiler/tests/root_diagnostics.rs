//! A compile error in the root script names one line: the innermost
//! statement, not every block around it.

mod support;

use support::modules::Project;

const NESTED_CALL: &str = "#!/usr/bin/env ush\n# header\n# header\nuse std::process::{args}\nuse std::string::{upper}\nfor word in args {\n  echo (upper word)\n}\n";

const NESTED_PARSE: &str = "fn f() {\n  if true {\n    let x = \n  }\n}\n";

#[test]
fn nested_statements_report_only_the_innermost_line() {
    let project = Project::new(&[
        ("call.ush", NESTED_CALL),
        ("parse.ush", NESTED_PARSE),
        ("lib/a.ush", "pub fn a() {\n}\n"),
        ("call_mod.ush", &format!("mod \"lib/a.ush\"\n{NESTED_CALL}")),
        (
            "parse_mod.ush",
            &format!("mod \"lib/a.ush\"\n{NESTED_PARSE}"),
        ),
    ]);
    assert_eq!(
        project.error("call.ush"),
        "failed to compile call.ush: line 7: unknown function: std::string::upper"
    );
    assert_eq!(
        project.error("parse.ush"),
        "failed to compile parse.ush: line 3: empty expression"
    );
    assert_eq!(
        project.error("call_mod.ush"),
        "failed to compile call_mod.ush: line 8: unknown function: std::string::upper"
    );
    assert_eq!(
        project.error("parse_mod.ush"),
        "failed to compile parse_mod.ush: line 4: empty expression"
    );
}
