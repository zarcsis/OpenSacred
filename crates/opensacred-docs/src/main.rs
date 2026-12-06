//! `opensacred-docs`' command: `report` prints what an audit of the documents and the code
//! targets ([`opensacred_docs::report`]), `impact` the impact list of the work tree's diff against
//! a base, or of a diff's file ([`opensacred_docs::impact`]).

use std::fs;
use std::process::{Command, ExitCode};

use opensacred_docs::impact::{impact, parse};

/// The usage, printed on a wrong command.
const USAGE: &str = "usage: cargo run -p opensacred-docs -- report\n       cargo run -p opensacred-docs -- impact [BASE | --diff FILE]   (BASE: origin/main)";

/// The output of `git` with `args` in the checkout, or what failed.
fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(opensacred_docs::root())
        .args(args)
        .output()
        .map_err(|error| format!("git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("git {}: {error}", args.join(" ")))
}

/// The diff that `impact`'s arguments name: a file's, or the work tree's against the merge base of
/// the base and `HEAD`.
fn diff(arguments: &[String]) -> Result<String, String> {
    if let [flag, file] = arguments
        && flag == "--diff"
    {
        return fs::read_to_string(file).map_err(|error| format!("{file}: {error}"));
    }
    let base = arguments.first().map_or("origin/main", String::as_str);
    let merge_base = git(&["merge-base", base, "HEAD"])?;
    git(&[
        "diff",
        "--no-color",
        "--no-renames",
        "--no-ext-diff",
        "--unified=0",
        merge_base.trim(),
    ])
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let root = opensacred_docs::root();
    let printed = match arguments.first().map(String::as_str) {
        Some("report") => opensacred_docs::report::report(&root).map_err(|error| error.to_string()),
        Some("impact") => diff(&arguments[1..])
            .and_then(|diff| impact(&root, &parse(&diff)).map_err(|error| error.to_string())),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match printed {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
