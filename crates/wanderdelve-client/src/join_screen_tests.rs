use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::screens::join::JoinScreen;
use crate::servers::{self, Saved};
use crate::testing::{self, Server, fresh, wait_for};
use crate::{App, Shared};

fn join_button_disabled(harness: &Harness<'static, App>) -> bool {
    harness
        .get_by_role_and_label(Role::Button, "Join")
        .accesskit_node()
        .is_disabled()
}

/// Types `text` into the field labelled `label`.
fn type_into(harness: &mut Harness<'static, App>, label: &str, text: &str) {
    let field = harness.get_by_label(label);
    field.focus();
    field.type_text(text);
    harness.run_steps(2);
}

fn join(shared: Shared) -> Harness<'static, App> {
    testing::harness(App::new(JoinScreen::default(), shared))
}

#[test]
fn saved_servers_are_listed_asked_how_they_are_and_can_be_forgotten() {
    let server = Server::at_sea();
    let (_dir, shared) = fresh();
    let path = shared.folders.servers();
    servers::save(
        &path,
        &[Saved {
            name: "The club".into(),
            address: server.addr.clone(),
        }],
    )
    .unwrap();
    let keychain = shared.keychain.clone();
    let login = crate::keychain::Remembered {
        name: "Nev".into(),
        password: "secret1".into(),
    };
    keychain.set(&server.addr, &login).unwrap();
    let mut harness = join(shared);
    wait_for(&mut harness, "The club");
    testing::wait_until_shows(&mut harness, " / 40 playing");
    harness.get_by_label("The club").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Test server").is_some());
    assert!(harness.query_by_label_contains("Certificate ").is_some());
    // You don't have its world of sea. Its packages are listed on a screen of their own.
    assert!(join_button_disabled(&harness));
    assert!(harness.query_by_label("not here").is_none());
    harness.get_by_label("1 package").click();
    harness.run_steps(2);
    assert_eq!(harness.state().titles(), ["Join", "Test server: packages"]);
    assert!(harness.query_by_label("not here").is_some());
    harness.get_by_label("‹ Back").click();
    harness.run_steps(2);

    harness.get_by_label("Forget").click();
    harness.run_steps(2);
    assert!(servers::load(&path).is_empty());
    assert_eq!(keychain.get(&server.addr), None);
    assert!(harness.query_by_label("The club").is_none());
}

#[test]
fn add_server_saves_it() {
    let (_dir, shared) = fresh();
    let path = shared.folders.servers();
    let mut harness = join(shared);
    harness.run_steps(2);
    harness.get_by_label("Add server").click();
    harness.run_steps(2);
    type_into(&mut harness, "Server name", "Sam's");
    type_into(&mut harness, "Address", "127.0.0.1:1");
    harness.get_by_label("Save").click();
    harness.run_steps(2);
    assert_eq!(
        servers::load(&path),
        vec![Saved {
            name: "Sam's".into(),
            address: "127.0.0.1:1".into()
        }]
    );
    testing::wait_until_shows(&mut harness, "It can't be reached");
}

#[test]
fn an_invite_trusts_its_server_and_fills_in_its_code() {
    let (_dir, shared) = fresh();
    let pins = shared.pins.clone();
    let mut harness = join(shared);
    harness.run_steps(2);
    harness.get_by_label("Connect to address").click();
    harness.run_steps(2);
    let print = "ab".repeat(32);
    type_into(
        &mut harness,
        "Address or invite",
        &format!("wanderdelve://127.0.0.1:1/invite/abcd-efgh?fingerprint={print}"),
    );
    harness.get_by_label("Connect").click();
    harness.run_steps(2);
    assert_eq!(pins.get("127.0.0.1:1"), Some(print));
    assert!(
        harness
            .query_by_label("Certificate abab abab abab abab")
            .is_some()
    );

    // An invite that disagrees with what you knew is refused.
    pins.set("127.0.0.1:2", &"cd".repeat(32));
    harness.get_by_label("Connect to address").click();
    harness.run_steps(2);
    type_into(
        &mut harness,
        "Address or invite",
        &format!(
            "wanderdelve://127.0.0.1:2/invite/abcd?fingerprint={}",
            "ab".repeat(32)
        ),
    );
    harness.get_by_label("Connect").click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label_contains("The invite is for another server")
            .is_some()
    );
    assert_eq!(pins.get("127.0.0.1:2"), Some("cd".repeat(32)));
}

#[test]
fn a_trusted_server_needs_only_your_name_but_takes_a_password() {
    let server = Server::at_sea();
    let (_dir, mut shared) = fresh();
    shared.server = Some(server.addr.clone());
    let mut harness = join(shared);
    wait_for(&mut harness, "Name");
    let optional = "Password, if you've set one, or to keep your name yours";
    assert!(harness.query_by_label(optional).is_some());
    assert!(harness.query_by_label("Remember me on this computer").is_none());
    type_into(&mut harness, optional, "secret1");
    assert!(harness.query_by_label("Remember me on this computer").is_some());
}

#[test]
fn a_server_whose_game_is_stopped_says_so_and_cant_be_joined() {
    let server = Server::at_sea();
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(server.server.stop_game());
    let (_dir, mut shared) = fresh();
    shared.server = Some(server.addr.clone());
    let mut harness = join(shared);
    testing::wait_until_shows(&mut harness, "Its Game is stopped, so no one can join.");
    assert!(join_button_disabled(&harness));
    assert!(harness.query_by_label_contains("its Game is stopped").is_some());
}

#[test]
fn a_server_running_a_world_from_its_folder_cant_be_joined() {
    let mut world = wanderdelve_source::testing::bare();
    world.manifest.dependencies.clear();
    let (_dir, path, _set) = wanderdelve_source::testing::set_with(&mut world);
    let server = Server::on(&path);
    let (_data, mut shared) = fresh();
    shared.server = Some(server.addr.clone());
    let mut harness = join(shared);
    testing::wait_until_shows(&mut harness, "Only a Game's server can be joined.");
    assert!(harness.query_by_label_contains("Download").is_none());
}

#[test]
fn a_games_packages_you_lack_download_from_its_server_and_then_you_can_join() {
    use crate::worlds::Worlds;
    let dir = tempfile::tempdir().unwrap();
    let world = crate::worlds_tests::release_of(dir.path(), "small", true);
    let assets = crate::worlds_tests::release_of(dir.path(), "stock-bits", false);
    let world_path = world.write_to(&dir.path().join("served")).unwrap();
    let assets_path = assets.write_to(&dir.path().join("served")).unwrap();
    let server = Server::of_releases(&world_path, &[&assets_path]);
    let (data, mut shared) = fresh();
    let worlds = crate::worlds::AppWorlds::new(data.path().join("games"), data.path().join("packages"));
    shared.worlds = std::sync::Arc::new(worlds.clone());
    shared.server = Some(server.addr.clone());
    let mut harness = join(shared);
    testing::wait_until_shows(&mut harness, "Download the 2 packages it runs (");
    harness
        .get_by_label_contains("Download the 2 packages it runs (")
        .click();
    harness.step();
    testing::wait_until_shows(&mut harness, "Downloaded.");
    type_into(&mut harness, "Name", "Nev");
    testing::wait_for_enabled_button(&mut harness, "Join");
    assert!(worlds.has_release(&world.hash) && worlds.has_release(&assets.hash));
    assert!(worlds.by_hash(&world.hash).is_some());
}
