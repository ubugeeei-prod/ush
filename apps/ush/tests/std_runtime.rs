use std::{
    fs,
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::Path,
    process::{Command, Output},
};
use tempfile::tempdir;

const USH: &str = env!("CARGO_BIN_EXE_ush");

fn compile(root: &Path, source: &str, shell: &str) -> std::path::PathBuf {
    let input = root.join("runtime.ush");
    let output = root.join("runtime.sh");
    fs::write(&input, source).unwrap();
    let result = Command::new(USH)
        .args(["compile", "--target", shell])
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    output
}

fn run(shell: &str, source: &str, host: &str) -> Output {
    let dir = tempdir().unwrap();
    let _socket = UnixListener::bind(dir.path().join("socket")).unwrap();
    let script = compile(dir.path(), source, shell);
    shell_command(shell)
        .arg(script)
        .current_dir(dir.path())
        .env("USH_RUNTIME", host)
        .env("TZ", "Asia/Tokyo")
        .output()
        .unwrap()
}

fn shell_command(shell: &str) -> Command {
    let mut command = Command::new(shell);
    // nix-darwin's /etc/zshenv replaces PATH unless RCS is off.
    if shell == "zsh" {
        command.arg("-f");
    }
    command
}

fn each_shell(mut check: impl FnMut(&str)) {
    let mut ran = 0;
    for shell in ["sh", "bash", "zsh"] {
        if shell_command(shell).arg("-c").arg(":").status().is_ok() {
            ran += 1;
            check(shell);
        }
    }
    assert!(ran > 0);
}

#[test]
fn runtime_backed_values_and_filesystem_operations_work_on_every_shell() {
    each_shell(|shell| {
        for source in [
            include_str!("fixtures/runtime/values.ush"),
            include_str!("fixtures/runtime/filesystem.ush"),
        ] {
            let dir = tempdir().unwrap();
            let _socket = UnixListener::bind(dir.path().join("socket")).unwrap();
            let input = dir.path().join("runtime.ush");
            fs::write(&input, source).unwrap();
            let output = Command::new(USH)
                .args(["--shell-target", shell, "test"])
                .arg(&input)
                .current_dir(dir.path())
                .env("USH_RUNTIME", USH)
                .env("TZ", "Asia/Tokyo")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{shell}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(stdout.contains("1 passed; 0 failed"), "{shell}: {stdout}");
        }
    });
}

#[test]
fn runtime_errors_are_readable_and_abort_at_the_source_call() {
    each_shell(|shell| {
        for (call, message) in [
            (r#"std::string::slice "abc" 2 1"#, "slice range"),
            (r#"std::bytes::from_hex "0""#, "hexadecimal"),
            (r#"std::bytes::decode_base64 "%%%""#, "invalid base64"),
            (r#"std::bytes::decode_base64 "Zh==""#, "invalid base64"),
            ("std::bytes::to_text [0]", "cannot contain NUL"),
            ("std::bytes::to_text [255]", "valid UTF-8"),
            ("std::bytes::to_hex [256]", "too large"),
            ("std::int::add 9223372036854775807 1", "integer overflow"),
            ("std::int::div 1 0", "division by zero"),
            ("std::int::pow 2 -1", "exponent"),
            ("std::random::int 2 1", "min must not exceed max"),
            ("std::random::bytes -1", "nonnegative index"),
            ("std::time::sleep_millis -1", "nonnegative"),
            (r#"std::time::format_utc 0 "%s""#, "unsupported time format"),
            (r#"std::fs::read_bytes "missing""#, "No such file"),
            (r#"std::fs::write_atomic "." "bad""#, "persist"),
        ] {
            let output = run(shell, &format!("{call}\nprint \"unreachable\"\n"), USH);
            assert!(!output.status.success(), "{shell}: {call}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains(message), "{shell}: {call}: {stderr}");
            assert!(stderr.contains("runtime.ush:1:"), "{shell}: {stderr}");
            assert!(!String::from_utf8_lossy(&output.stdout).contains("unreachable"));
            assert!(!stderr.contains("stack backtrace"), "{stderr}");
        }
    });
}

#[test]
fn missing_runtime_does_not_affect_portable_programs() {
    each_shell(|shell| {
        let output = run(
            shell,
            r#"print std::string::to_upper_ascii "abc""#,
            "/missing/ush",
        );
        assert!(output.status.success());
        assert_eq!(output.stdout, b"ABC\n");
        let output = run(shell, "print std::runtime::available", "/missing/ush");
        assert!(output.status.success());
        assert_eq!(output.stdout, b"false\n");
        let output = run(shell, r#"print std::string::length "abc""#, "/missing/ush");
        assert_eq!(output.status.code(), Some(127));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("std::string::length requires the ush runtime"));
        assert!(stderr.contains("USH_RUNTIME"));
        assert!(stderr.contains("runtime.ush:1:"));
    });
}

#[test]
fn zsh_startup_files_do_not_replace_the_path_programs_run_with() {
    if shell_command("zsh").args(["-c", ":"]).status().is_err() {
        return;
    }
    let dir = tempdir().unwrap();
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let tool = bin.join("git");
    fs::write(&tool, "#!/bin/sh\nprintf 'from check inputs\\n'\n").unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(dir.path().join(".zshenv"), "export PATH=/missing\n").unwrap();
    let script = compile(dir.path(), "use $bin::*\ngit --version\n", "zsh");
    let mut path = vec![bin];
    path.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let output = shell_command("zsh")
        .arg(script)
        .env("ZDOTDIR", dir.path())
        .env("PATH", std::env::join_paths(path).unwrap())
        .env_remove("__ETC_ZSHENV_SOURCED")
        .env_remove("__NIX_DARWIN_SET_ENVIRONMENT_DONE")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"from check inputs\n");
}

#[test]
fn runtime_protocol_rejects_invalid_versions_arities_and_operations() {
    for args in [
        vec!["v2", "ping"],
        vec!["v1", "ping", "extra"],
        vec!["v1", "std::missing::operation"],
        vec!["v1", "std::bytes::from_hex"],
    ] {
        let output = Command::new(USH)
            .arg("__runtime")
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
    }
}

#[test]
fn configured_runtime_paths_can_contain_spaces() {
    let dir = tempdir().unwrap();
    let host = dir.path().join("ush runtime");
    std::os::unix::fs::symlink(USH, &host).unwrap();
    let output = run(
        "sh",
        r#"print std::string::length "😀""#,
        host.to_str().unwrap(),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"1\n");
}

#[test]
fn atomic_replacement_preserves_special_mode_bits_when_permitted() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("atomic");
    fs::write(&path, "old").unwrap();
    if let Err(error) = fs::set_permissions(&path, fs::Permissions::from_mode(0o4440)) {
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        eprintln!("setuid modes are prohibited in this environment: {error}");
        return;
    }
    if fs::metadata(&path).unwrap().permissions().mode() & 0o7777 != 0o4440 {
        eprintln!("the filesystem masks setuid bits when setting permissions");
        return;
    }
    let output = Command::new(USH)
        .args(["__runtime", "v1", "std::fs::write_atomic"])
        .arg(&path)
        .arg("new")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o7777,
        0o4440
    );
}
