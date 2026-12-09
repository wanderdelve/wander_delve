//! Plays one of your characters on a server as a bot (`wanderdelve_client::bot`). `--help` lists
//! its options.

use clap::Parser;
use wanderdelve_bots::Log;
use wanderdelve_client::bot::{Args, run};
use wanderdelve_client::folders::Folders;

fn main() -> std::process::ExitCode {
    let args = Args::parse();
    let folders = match &args.data_dir {
        Some(dir) => Some(Folders::at(dir)),
        None => Folders::standard(),
    };
    let Some(folders) = folders else {
        eprintln!("found no home folder; pass --data-dir");
        return std::process::ExitCode::FAILURE;
    };
    let log = Log::new(Box::new(std::io::stdout()), args.verbose);
    match run(&args, &folders, log) {
        Ok(_) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            std::process::ExitCode::FAILURE
        }
    }
}
