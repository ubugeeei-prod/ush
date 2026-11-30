use std::{env, fs, path::Path, process::Command};

use anyhow::{Result, bail};
use ush_compiler::UshCompiler;

pub fn handle_script_doc_request(script: &Path, args: &[String]) -> Result<bool> {
    let Some(request) = parse_request(args) else {
        return Ok(false);
    };
    render_doc_request(script, request)?;
    Ok(true)
}

#[derive(Clone)]
enum DocRequest {
    Help,
    Man(Option<String>),
    Complete(Option<String>),
}

fn parse_request(args: &[String]) -> Option<DocRequest> {
    match args.first()?.as_str() {
        "-h" | "--help" => Some(DocRequest::Help),
        "man" | "--man" => Some(DocRequest::Man(args.get(1).cloned())),
        "complete" | "--complete" => Some(DocRequest::Complete(args.get(1).cloned())),
        _ => None,
    }
}

fn render_doc_request(script: &Path, request: DocRequest) -> Result<()> {
    let compiler = UshCompiler;
    let compiled = compiler.compile_file(script)?;
    let temp = env::temp_dir().join(format!("ush-doc-{}.sh", std::process::id()));
    fs::write(&temp, compiled)?;
    let mut command = Command::new("/bin/sh");
    command.arg(&temp);
    match request {
        DocRequest::Help => {
            command.arg("--help");
        }
        DocRequest::Man(item) => {
            command.arg("--man");
            if let Some(item) = item {
                command.arg(item);
            }
        }
        DocRequest::Complete(prefix) => {
            command.arg("--complete");
            if let Some(prefix) = prefix {
                command.arg(prefix);
            }
        }
    }
    let output = command.output()?;
    let _ = fs::remove_file(&temp);
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    print!("{}", String::from_utf8_lossy(&output.stdout));
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    Ok(())
}
