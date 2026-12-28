//! The `urollup` executable: a thin process boundary over `urollup-core`.
//!
//! `main` only sets up the process streams, calls [`cli::run_for_process`] with injected
//! writers and terminal capabilities, and translates its [`cli::Exit`] into an
//! [`ExitCode`]; it never calls
//! `std::process::exit`.

mod cli;
mod progress_line;
mod progress_ticker;
mod render;
mod skill_install;
mod yaml;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

fn main() -> ExitCode {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut stderr = io::stderr();
    let terminals = cli::TerminalContext {
        stdout_is_terminal: stdout.is_terminal(),
        stderr_is_terminal: stderr.is_terminal(),
    };
    let mut input = stdin.lock();
    let mut out = io::BufWriter::new(stdout.lock());
    let exit = cli::run_for_process(
        std::env::args_os(),
        &mut input,
        &mut out,
        &mut stderr,
        terminals,
        &progress_line::TerminalFacts::detect(),
        cli::ColorEnvironment::from_process(),
        progress_ticker::ProgressIo::for_process(),
    );
    ExitCode::from(exit.code())
}
