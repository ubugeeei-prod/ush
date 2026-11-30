//! Compiler tests must see the tools supplied by the build, even when
//! zsh startup files would replace PATH.

mod support;

use std::{fs, os::unix::fs::PermissionsExt};

use tempfile::tempdir;
use ush_compiler::UshCompiler;

#[test]
fn zsh_keeps_check_inputs_with_and_without_ignored_sigpipe() {
    if support::shell::command("zsh")
        .args(["-c", ":"])
        .status()
        .is_err()
    {
        return;
    }
    let dir = tempdir().unwrap();
    let bin = dir.path().join("check inputs");
    fs::create_dir(&bin).unwrap();
    let git = bin.join("git");
    fs::write(&git, "#!/bin/sh\nprintf 'check-input-git\\n'\n").unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let mut check_path = vec![bin];
    check_path.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let check_path = std::env::join_paths(check_path).unwrap();
    // Reproduce startup configuration that discards Nix nativeCheckInputs.
    fs::write(dir.path().join(".zshenv"), "export PATH=/missing\n").unwrap();
    let script = dir.path().join("program with spaces.sh");
    fs::write(
        &script,
        UshCompiler::for_target(ush_compiler::ShellTarget::Zsh)
            .compile_source("use $bin::*\ngit --version\n")
            .unwrap(),
    )
    .unwrap();

    for ignore_sigpipe in [false, true] {
        let output = support::shell::with_sigpipe("zsh", ignore_sigpipe)
            .arg(&script)
            .env("ZDOTDIR", dir.path())
            .env("PATH", &check_path)
            .env_remove("__ETC_ZSHENV_SOURCED")
            .env_remove("__NIX_DARWIN_SET_ENVIRONMENT_DONE")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "ignore_sigpipe={ignore_sigpipe}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout, b"check-input-git\n");
    }
}
