use wanderdelve_protocol::login::Credentials;
use wanderdelve_protocol::status::GameState;
use wanderdelve_server::manage::Change;

use crate::remote_admin::Remote;
use crate::testing::Server;
use crate::worlds_tests::game_in;

fn as_who(server: &Server, name: &str, password: &str) -> Remote {
    let pins = std::sync::Arc::new(crate::pins::Pins::default());
    let who = Credentials {
        name: name.into(),
        password: password.into(),
        ..Default::default()
    };
    Remote::new(&server.addr, pins, who)
}

/// Asks till the Game's `state`.
fn until(remote: &Remote, state: GameState) {
    for _ in 0..400 {
        if remote.state().unwrap().is_some_and(|s| s.state == state) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("never {state:?}");
}

#[test]
fn an_admin_stops_a_remote_game_manages_it_and_starts_it_again() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    crate::worlds_tests::players_in(&folder, &["Ada"]);
    let server = Server::of_game(&folder);
    assert_eq!(
        as_who(&server, "Nev", "wrong1").state().unwrap(),
        None,
        "a wrong password"
    );
    let nev = as_who(&server, "Nev", "secret1");
    let shown = nev.state().unwrap().expect("Nev's an admin");
    assert_eq!(shown.state, GameState::Running);
    let game = nev.game().unwrap();
    assert_eq!((game.name.as_str(), game.world.as_str()), ("Mine", "small"));
    assert!(nev.users().unwrap_err().contains("running"));

    nev.stop(0).unwrap();
    until(&nev, GameState::Stopped);
    let users = nev.users().unwrap();
    let ada = users.players.iter().find(|p| p.name == "Ada").unwrap().id;
    assert_eq!(nev.characters(ada).unwrap().len(), 1);
    nev.change(&Change::Ban(ada)).unwrap();
    assert!(
        nev.users()
            .unwrap()
            .players
            .iter()
            .any(|p| p.id == ada && p.banned_at.is_some())
    );
    assert!(nev.reports().unwrap().is_empty());
    assert_eq!(nev.screenshot(1).unwrap(), None);

    nev.start().unwrap();
    until(&nev, GameState::Running);
}
