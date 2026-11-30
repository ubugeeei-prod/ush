use std::{fs, process::Command};

use tempfile::tempdir;

fn ush() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ush"))
}

#[test]
fn sh_scripts_run_through_posix_sh_with_arguments() {
    let dir = tempdir().expect("tempdir");
    let script = dir.path().join("hello.sh");
    fs::write(
        &script,
        "#!/bin/sh\nprintf 'hello:%s\\n' \"$1\"\nprintf 'mode:%s\\n' \"$USH_STYLISH\"\n",
    )
    .expect("write script");

    let output = ush()
        .args(["-s", script.to_str().unwrap(), "world"])
        .output()
        .expect("run ush");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "hello:world\nmode:true\n"
    );
}

#[test]
fn words_after_the_script_reach_it_even_when_they_name_a_subcommand() {
    let dir = tempdir().expect("tempdir");
    let script = dir.path().join("args.ush");
    fs::write(
        &script,
        "use std::process::args\n\necho (args.join(\",\"))\n",
    )
    .expect("write script");
    let script = script.to_str().unwrap();

    for (args, expected) in [
        (vec!["check"], "check\n"),
        (vec!["test", "x"], "test,x\n"),
        (vec!["help"], "help\n"),
        (vec!["compile", "--plain", "-c"], "compile,--plain,-c\n"),
        (vec!["--", "check"], "--,check\n"),
    ] {
        let output = ush()
            .args(["--plain", script])
            .args(&args)
            .output()
            .expect("run ush");
        assert!(output.status.success(), "{args:?}: {output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    }
}

#[test]
fn sh_scripts_receive_words_that_name_a_subcommand() {
    let dir = tempdir().expect("tempdir");
    let script = dir.path().join("args.sh");
    fs::write(&script, "#!/bin/sh\nprintf '%s,' \"$@\"\n").expect("write script");

    let output = ush()
        .args([script.to_str().unwrap(), "format", "effects", "--version"])
        .output()
        .expect("run ush");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "format,effects,--version,"
    );
}

#[test]
fn a_subcommand_before_any_script_still_runs() {
    let dir = tempdir().expect("tempdir");
    let script = dir.path().join("ok.ush");
    fs::write(&script, "echo \"ok\"\n").expect("write script");

    let output = ush()
        .args(["--shell-target", "bash", "check", script.to_str().unwrap()])
        .output()
        .expect("run ush");

    assert!(output.status.success(), "{output:?}");
}
