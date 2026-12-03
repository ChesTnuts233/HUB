#![allow(missing_docs)]

use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = match hub_cli::Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) if std::env::args().any(|arg| arg == "--json") && error.use_stderr() => {
            eprintln!(
                "{}",
                serde_json::json!({"ok":false,"exit_code":2,"error":error.to_string()})
            );
            return ExitCode::from(2);
        }
        Err(error) => error.exit(),
    };
    let as_json = cli.json;
    match hub_cli::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let code = hub_cli::exit_code_for_error(&error);
            if as_json {
                eprintln!(
                    "{}",
                    serde_json::json!({"ok":false,"exit_code":code,"error":format!("{error:#}")})
                );
            } else {
                eprintln!("{error:#}");
            }
            ExitCode::from(code)
        }
    }
}
