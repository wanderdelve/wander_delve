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

/// Takes away the release at `zip`, which packages are made read-only: its bytes.
pub fn take_away(zip: &std::path::Path) -> Vec<u8> {
    let bytes = std::fs::read(zip).unwrap();
    let mut writable = std::fs::metadata(zip).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(zip, writable).unwrap();
    std::fs::remove_file(zip).unwrap();
    bytes
}

#[test]
fn an_admin_supplies_a_stopped_remote_games_missing_package() {
    let dir = tempfile::tempdir().unwrap();
    let world = game_in(dir.path(), "mine", "Mine");
    let server = Server::of_game(&dir.path().join("games/mine"));
    let nev = as_who(&server, "Nev", "secret1");
    nev.stop(0).unwrap();
    until(&nev, GameState::Stopped);
    let zip = take_away(&world);
    assert!(!nev.game().unwrap().packages[0].1);

    assert!(nev.supply(b"not a zip", &|_| {}).is_err());
    let sent = std::sync::atomic::AtomicU64::new(0);
    nev.supply(&zip, &|n| sent.store(n, std::sync::atomic::Ordering::Relaxed))
        .unwrap();
    assert_eq!(sent.into_inner(), zip.len() as u64, "it told how much went");
    assert!(nev.game().unwrap().packages[0].1, "installed");
}

#[test]
fn an_admin_makes_an_invite_to_a_stopped_remote_game() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let server = Server::of_game(&dir.path().join("games/mine"));
    let nev = as_who(&server, "Nev", "secret1");
    assert!(nev.invite().unwrap_err().contains("running"));
    nev.stop(0).unwrap();
    until(&nev, GameState::Stopped);
    nev.change(&Change::ByInvite).unwrap();
    let link = nev.invite().unwrap();
    let invite = crate::servers::Invite::parse(&link).expect("Join takes it");
    assert_eq!(invite.address, server.addr);
    let users = nev.users().unwrap();
    assert_eq!(users.invites.len(), 1);
    assert_eq!(users.invites[0].claimed_by, None);
}
