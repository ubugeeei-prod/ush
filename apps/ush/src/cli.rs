use std::{ffi::OsString, path::PathBuf};

use clap::{CommandFactory, Parser, Subcommand, error::ErrorKind};

#[derive(Debug, Parser)]
#[command(name = "ush", version, about = "ush (ubugeeei shell)")]
pub struct Cli {
    /// Shell interpreter for compilation or execution.
    #[arg(
        long = "shell-target",
        default_value = "sh",
        value_name = "sh|bash|zsh|ash"
    )]
    pub target: ush_compiler::ShellTarget,
    /// Force the stylish (human-formatted) output renderer.
    #[arg(short = 's', long = "stylish")]
    pub stylish: bool,

    /// Force plain (POSIX-friendly) output, overriding stylish.
    #[arg(long = "plain")]
    pub plain: bool,

    /// Suppress interactive prompts (the same as USH_INTERACTION=false).
    #[arg(long = "no-interaction")]
    pub no_interaction: bool,

    /// Path to the ush config file. Defaults to ~/.config/ush/config.toml.
    #[arg(long = "config", value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Treat this invocation as a login shell (loads the profile file).
    ///
    /// A leading `-` in `argv[0]` — how terminal emulators mark a
    /// login shell — has the same effect, see `Cli::parse_argv`.
    #[arg(short = 'l', long = "login")]
    pub login: bool,

    /// Force interactive behaviour (loads the rc file).
    ///
    /// Accepted for POSIX compatibility. Editor terminals and agent
    /// runners spawn `$SHELL -i -c ...`, and rejecting `-i` made
    /// every such session fail before it started.
    #[arg(short = 'i', long = "interactive")]
    pub interactive: bool,

    /// Skip the env file (~/.config/ush/env.sh etc.).
    #[arg(long = "no-env", alias = "noenv", conflicts_with = "env_file")]
    pub no_env: bool,

    /// Use FILE as the env file instead of the default lookup.
    #[arg(long = "env-file", value_name = "FILE", conflicts_with = "no_env")]
    pub env_file: Option<PathBuf>,

    /// Skip the profile file even in login mode.
    #[arg(
        long = "no-profile",
        alias = "noprofile",
        conflicts_with = "profile_file"
    )]
    pub no_profile: bool,

    /// Use FILE as the profile file instead of the default lookup.
    #[arg(
        long = "profile-file",
        value_name = "FILE",
        conflicts_with = "no_profile"
    )]
    pub profile_file: Option<PathBuf>,

    /// Skip the rc file (~/.config/ush/.config.ush etc.).
    #[arg(long = "no-rc", alias = "norc", conflicts_with = "rc_file")]
    pub no_rc: bool,

    /// Use FILE as the rc file instead of the default lookup.
    #[arg(long = "rc-file", value_name = "FILE", conflicts_with = "no_rc")]
    pub rc_file: Option<PathBuf>,

    /// Run COMMAND non-interactively and exit (POSIX `sh -c`).
    #[arg(short = 'c', value_name = "COMMAND")]
    pub command: Option<String>,

    /// Print the parsed `.ush` AST and exit (debugging aid).
    #[arg(long = "print-ast")]
    pub print_ast: bool,

    #[command(subcommand)]
    pub action: Option<Action>,

    // One positional: clap matches subcommand names on the first word of
    // every positional, so a separate ARGS would let script arguments be
    // taken as subcommands.
    /// `.ush` or `.sh` script to execute, then the arguments forwarded
    /// to it as `$1`, `$2`, ….
    #[arg(
        value_names = ["SCRIPT", "ARGS"],
        num_args = 1..,
        trailing_var_arg = true
    )]
    invocation: Vec<OsString>,

    #[arg(skip)]
    pub script: Option<PathBuf>,

    #[arg(skip)]
    pub script_args: Vec<String>,
}

impl Cli {
    /// Parses the process arguments, honouring the POSIX convention
    /// that a login shell is launched with a `-` in front of
    /// `argv[0]`.
    ///
    /// Ghostty, Terminal.app, and most editor terminals start a login
    /// shell that way rather than by passing `-l`. Ignoring it meant
    /// the profile never ran, which is why a `PATH` set up in
    /// `~/.ush_profile` looked like it had been thrown away.
    pub fn parse_argv() -> Self {
        let argv0_is_login = std::env::args_os()
            .next()
            .map(|arg| arg.to_string_lossy().starts_with('-'))
            .unwrap_or(false);

        let mut cli = Self::parse();
        cli.login |= argv0_is_login;
        let mut invocation = std::mem::take(&mut cli.invocation).into_iter();
        cli.script = invocation.next().map(PathBuf::from);
        cli.script_args = invocation
            .map(|arg| {
                arg.into_string().unwrap_or_else(|arg| {
                    Self::command()
                        .error(
                            ErrorKind::InvalidUtf8,
                            format!("script argument is not UTF-8: {}", arg.display()),
                        )
                        .exit()
                })
            })
            .collect();
        cli
    }

    /// True when this session should behave like an interactive
    /// shell: an explicit `-i`, or a bare `ush` that drops into the
    /// REPL.
    pub fn is_interactive(&self) -> bool {
        self.interactive
            || (self.action.is_none() && self.script.is_none() && self.command.is_none())
    }
}

#[derive(Debug, Clone, Subcommand)]
pub enum Action {
    /// Install editor language support without a marketplace or package manager.
    #[command(alias = "ide")]
    Editor {
        #[command(subcommand)]
        action: crate::editor::Action,
    },
    /// Lower `.ush` sources to POSIX `sh`.
    ///
    /// One input prints to stdout or writes `-o FILE`. Several inputs
    /// need `--out-dir`, which writes each as `DIR/<stem>.sh`; a relative
    /// DIR is taken from each input's own directory.
    Compile {
        /// Interpreter for the generated executable.
        #[arg(long, default_value = "sh", value_name = "sh|bash|zsh|ash")]
        target: ush_compiler::ShellTarget,
        /// `.ush` sources to compile.
        #[arg(value_name = "INPUT", required = true)]
        inputs: Vec<PathBuf>,
        /// Write generated `sh` to FILE instead of stdout.
        #[arg(short, long, value_name = "FILE", conflicts_with = "out_dir")]
        output: Option<PathBuf>,
        /// Write each input to `DIR/<stem>.sh`; a relative DIR is taken from the input's directory.
        #[arg(long, value_name = "DIR")]
        out_dir: Option<PathBuf>,
        /// Also emit a sourcemap to FILE.
        #[arg(long = "sourcemap", value_name = "FILE")]
        sourcemap: Option<PathBuf>,
        /// Emit a deterministic shell artifact intended to be checked in.
        ///
        /// The output may live in any directory: it records the path back
        /// to its source and the command that regenerates it.
        #[arg(long)]
        checked_in: bool,
        /// Compare with the existing outputs instead of writing them.
        ///
        /// Exits 1 and shows the first differing lines when an output is
        /// stale or missing.
        #[arg(long)]
        check: bool,
    },
    /// Format a `.ush` source file in-place (or print the result).
    Format {
        input: PathBuf,
        /// Exit non-zero if the file is not already formatted.
        #[arg(long)]
        check: bool,
        /// Print the formatted file to stdout instead of writing back.
        #[arg(long)]
        stdout: bool,
    },
    /// Type-check a `.ush` source file without producing output.
    Check { input: PathBuf },
    /// Show the effect row `ush` infers for every function.
    ///
    /// Effects are inferred whether or not they are declared; an
    /// `#[effects(...)]` row turns the inference into a check.
    Effects {
        input: PathBuf,
        /// Only list functions whose effects are not declared.
        #[arg(long)]
        undeclared: bool,
    },
    /// Map a generated-shell line back to the `.ush` code behind it.
    ///
    /// Takes the line numbers `/bin/sh` prints in its own errors, or
    /// the `G####` ids from a sourcemap listing.
    Explain {
        input: PathBuf,
        #[arg(value_name = "LINE", required = true)]
        lines: Vec<String>,
    },
    /// Run inline `test` blocks in one or more `.ush` files.
    Test {
        #[arg(value_name = "TARGET")]
        targets: Vec<String>,
    },
}
