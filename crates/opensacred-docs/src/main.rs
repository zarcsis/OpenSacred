//! `opensacred-docs`' command: `report` prints what an audit of the documents and the code
//! targets ([`opensacred_docs::report`]).

use std::process::ExitCode;

fn main() -> ExitCode {
    let command = std::env::args().nth(1);
    match command.as_deref() {
        Some("report") => match opensacred_docs::report::report(&opensacred_docs::root()) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("report: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: cargo run -p opensacred-docs -- report");
            ExitCode::from(2)
        }
    }
}
