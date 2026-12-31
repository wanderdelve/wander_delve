//! `delvedit`: the editor on the command line (`wanderdelve_edit::cli`).

use clap::Parser;

fn main() {
    match wanderdelve_edit::cli::run(wanderdelve_edit::cli::Cli::parse()) {
        Ok(printed) => {
            println!("{}", printed.text);
            if printed.wanting {
                std::process::exit(1);
            }
        }
        Err(e) => {
            if let Some(stopped) = e.downcast_ref::<wanderdelve_edit::cli::Stopped>() {
                println!("{}", stopped.done);
            }
            eprintln!("delvedit: {e:#}");
            std::process::exit(1);
        }
    }
}
