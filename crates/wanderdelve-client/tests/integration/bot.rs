use clap::Parser;
use wanderdelve_bots::{Log, distance};

use wanderdelve_client::bot::{Args, run};
use wanderdelve_client::folders::Folders;
use wanderdelve_client::testing::Server;

fn args(server: &Server, more: &[&str]) -> Args {
    let mut all = vec!["wanderdelve-bot", "--server", &server.addr, "--player", "Nev"];
    all.extend_from_slice(more);
    Args::parse_from(all)
}

#[test]
fn a_bot_walks_your_character_on_a_server_with_the_world_you_have() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path().join("data"));
    let mut world = wanderdelve_source::testing::fixture();
    wanderdelve_client::testing::install_releases(&folders.packages(), &mut world);
    let server = Server::of_world(&mut world);
    // From the fixture's spawn, at (256, 51.2).
    let route = r#"{"to": [[266, 51.2]]}"#;
    let at = run(
        &args(&server, &["--strategy", "route", "--config", route]),
        &folders,
        Log::discard(),
    )
    .unwrap();
    assert!(distance(at, [266.0, at[1], 51.2]) <= 3.0, "{at:?}");
}

#[test]
fn a_bot_needs_the_world_the_server_runs() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::at_sea();
    let folders = Folders::at(dir.path());
    let err = run(&args(&server, &[]), &folders, Log::discard()).unwrap_err();
    assert!(err.contains("you haven't got the world"), "{err}");
    let err = run(
        &args(&server, &["--strategy", "nothing"]),
        &folders,
        Log::discard(),
    )
    .unwrap_err();
    assert!(err.contains("unknown strategy"), "{err}");
}
