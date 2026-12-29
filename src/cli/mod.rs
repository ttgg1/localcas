//! Headless localcas CLI built with clap.

pub mod args;
pub mod backend;
pub mod error;
pub mod one_shot;
pub mod protocol;
pub mod serve;

use clap::Parser;

use args::{Cli, Command};
use error::EXIT_USAGE;

/// Parse process arguments and run the selected one-shot command.
///
/// `--version`, `-V`, `--help`, and clap argument errors are handled by clap
/// itself (printing to stdout/stderr and exiting with clap's code). The
/// binary calls this only when at least one argument is present; no arguments
/// launch the GUI.
pub fn run_from_env() -> i32 {
    let cli = Cli::parse();
    dispatch(cli)
}

/// Dispatch an already parsed CLI.
pub fn dispatch(cli: Cli) -> i32 {
    match cli.command {
        Some(Command::Eval(args)) => one_shot::run_eval(args),
        Some(Command::Backends(args)) => one_shot::run_backends(args),
        Some(Command::Check(args)) => one_shot::run_check(args),
        Some(Command::Serve(args)) => serve::run_serve(args),
        None => {
            eprintln!("error: missing subcommand");
            EXIT_USAGE
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
