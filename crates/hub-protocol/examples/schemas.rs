#![allow(missing_docs)]

use hub_protocol::sync_schemas;
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let check = env::args().any(|arg| arg == "--check");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas");
    match sync_schemas(&dir, check) {
        Ok(()) => {
            println!(
                "{} {} schemas in {}",
                if check { "Checked" } else { "Generated" },
                hub_protocol::all_schemas().len(),
                dir.display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
