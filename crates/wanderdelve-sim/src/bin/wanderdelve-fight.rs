//! See wanderdelve_sim::tools::fight for what it does and how it's used.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match wanderdelve_sim::tools::fight::run(&args, &mut std::io::stdout(), &mut std::io::stderr()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fight: {e}");
            ExitCode::FAILURE
        }
    }
}
