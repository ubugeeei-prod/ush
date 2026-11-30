//! Shell launches that preserve the test environment.
#![allow(dead_code)]

use std::{path::Path, process::Command};

pub fn command(shell: &str) -> Command {
    let mut command = Command::new(shell);
    // /etc/zshenv is always read, but nix-darwin guards its PATH changes
    // with RCS. -f also skips the user's .zshenv.
    if Path::new(shell)
        .file_name()
        .is_some_and(|name| name == "zsh")
    {
        command.arg("-f");
    }
    command
}

pub fn with_sigpipe(shell: &str, ignore_sigpipe: bool) -> Command {
    let mut outer = command(shell);
    if ignore_sigpipe {
        // Keep the startup flags on the exec'd shell as well as the wrapper.
        let inner = command(shell);
        outer
            .args(["-c", "trap '' PIPE; exec \"$@\"", "ush-test"])
            .arg(inner.get_program())
            .args(inner.get_args());
    }
    outer
}
