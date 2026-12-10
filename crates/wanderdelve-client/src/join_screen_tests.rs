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
    // You don't have its world of sea.
    assert!(harness.query_by_label("not here").is_some());
    assert!(join_button_disabled(&harness));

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
fn a_world_you_lack_downloads_from_the_server_and_then_you_can_join() {
    let dir = tempfile::tempdir().unwrap();
    let zip = crate::worlds_tests::zip_world(dir.path(), "fixture", &[]);
    let server = Server::on(&zip);
    let (data, mut shared) = fresh();
    let worlds = crate::worlds::ZipWorlds::new(data.path().join("worlds"));
    shared.worlds = std::sync::Arc::new(worlds.clone());
    shared.server = Some(server.addr.clone());
    let mut harness = join(shared);
    testing::wait_until_shows(&mut harness, "Download its world (");
    harness.get_by_label_contains("Download its world (").click();
    harness.step();
    testing::wait_until_shows(&mut harness, "Downloaded.");
    type_into(&mut harness, "Name", "Nev");
    testing::wait_for_enabled_button(&mut harness, "Join");

    use crate::worlds::Worlds;
    let hash = wanderdelve_world::files::Files::open(&zip)
        .unwrap()
        .hash()
        .unwrap();
    let id = worlds.by_hash(&hash).unwrap();
    assert_eq!(id, format!("fixture-{}", &hash[..8]));
}

#[test]
fn a_download_that_isnt_what_the_server_said_is_refused() {
    use crate::worlds::Worlds;
    let dir = tempfile::tempdir().unwrap();
    let zip = crate::worlds_tests::zip_world(dir.path(), "fixture", &[]);
    let bytes = std::fs::read(&zip).unwrap();
    let worlds = crate::worlds::ZipWorlds::new(dir.path().join("worlds"));
    let wrong = "0".repeat(64);
    assert!(worlds.install("Fixture", &bytes, &wrong).is_err());
    assert!(worlds.install("Fixture", b"not a zip", &wrong).is_err());
    assert_eq!(std::fs::read_dir(dir.path().join("worlds")).unwrap().count(), 0);
}

#[test]
fn a_games_packages_you_lack_download_from_its_server_and_then_you_can_join() {
    use crate::worlds::Worlds;
    use wanderdelve_source::Kind;
    let dir = tempfile::tempdir().unwrap();
    let world = crate::worlds_tests::release_of(dir.path(), "small", Kind::World);
    let assets = crate::worlds_tests::release_of(dir.path(), "stock-bits", Kind::Assets);
    let world_path = world.write_to(&dir.path().join("served")).unwrap();
    let assets_path = assets.write_to(&dir.path().join("served")).unwrap();
    let server = Server::of_releases(&world_path, &[&assets_path]);
    let (data, mut shared) = fresh();
    let worlds =
        crate::worlds::ZipWorlds::new(data.path().join("worlds")).with_packages(data.path().join("packages"));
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
