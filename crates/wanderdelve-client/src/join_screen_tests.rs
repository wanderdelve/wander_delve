use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::join::JoinScreen;
use crate::servers::{self, Saved};
use crate::testing::{self, fresh};
use crate::{App, Shared};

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
fn a_server_found_on_the_network_is_listed_as_saved_once_it_is() {
    let (_dir, shared) = fresh();
    let path = shared.folders.servers();
    let finder = crate::lan::Finder::listening(0, false);
    let beacon = wanderdelve_protocol::lan::Beacon {
        name: "Nev's server".into(),
        hash: "abc".into(),
        port: 1,
        protocol: wanderdelve_protocol::PROTOCOL_VERSION,
        ..Default::default()
    };
    let record = wanderdelve_server::lan::record(&beacon, "nevs-mac.local.", "127.0.0.1").unwrap();
    finder.hear(mdns_sd::ServiceEvent::ServiceResolved(Box::new(
        record.as_resolved_service(),
    )));
    let mut screen = JoinScreen::default();
    screen.finder = Some(finder);
    let mut harness = testing::harness(App::new(screen, shared));
    harness.run_steps(2);
    assert!(harness.query_by_label("None yet.").is_some());
    harness.get_by_label("Nev's server").click();
    harness.run_steps(2);
    harness.get_by_label("Save").click();
    harness.run_steps(2);
    assert_eq!(servers::load(&path).len(), 1);
    for label in ["Forget", "All those found are saved."] {
        assert!(harness.query_by_label(label).is_some(), "there's no {label:?}");
    }
    assert!(harness.query_by_label("None yet.").is_none());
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
fn a_phone_hears_the_whole_network_only_while_join_shows() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let server = testing::Server::at_sea();
    let (_dir, mut shared) = testing::fresh();
    shared.server = Some(server.addr.clone());
    let hearing = Arc::new(AtomicBool::new(false));
    shared.ear = Some(Arc::new({
        let hearing = hearing.clone();
        move |on| hearing.store(on, Ordering::Relaxed)
    }));
    let mut harness = testing::harness(App::new(crate::screens::start::Start::default(), shared));
    harness.run();
    assert!(!hearing.load(Ordering::Relaxed));
    harness.get_by_label("Join").click();
    testing::wait_until_shows(&mut harness, "1 package");
    assert!(hearing.load(Ordering::Relaxed));
    harness.get_by_label("1 package").click();
    harness.run_steps(3);
    assert!(!hearing.load(Ordering::Relaxed), "another screen's over it");
    harness.get_by_label("‹ Back").click();
    harness.run_steps(3);
    assert!(hearing.load(Ordering::Relaxed));
    harness.get_by_label("‹ Back").click();
    harness.run_steps(3);
    assert!(!hearing.load(Ordering::Relaxed));
}

#[test]
fn forgetting_a_server_forgets_its_certificate_too() {
    let (_dir, shared) = fresh();
    let saved = Saved {
        name: "Sam's".into(),
        address: "127.0.0.1:1".into(),
    };
    servers::save(&shared.folders.servers(), &[saved]).unwrap();
    let pins = shared.pins.clone();
    pins.set("127.0.0.1:1", &"ab".repeat(32));
    let mut harness = join(shared);
    harness.run_steps(2);
    harness.get_by_label("Sam's").click();
    harness.run_steps(2);
    harness.get_by_label("Forget").click();
    harness.run_steps(2);
    assert_eq!(pins.get("127.0.0.1:1"), None);
}

#[test]
fn a_server_added_without_a_port_is_saved_with_the_default_one() {
    let (_dir, shared) = fresh();
    let path = shared.folders.servers();
    let mut harness = join(shared);
    harness.run_steps(2);
    harness.get_by_label("Add server").click();
    harness.run_steps(2);
    type_into(&mut harness, "Server name", "Sam's");
    type_into(&mut harness, "Address", "play.example.com");
    harness.get_by_label("Save").click();
    harness.run_steps(2);
    assert_eq!(servers::load(&path)[0].address, "play.example.com:8090");
}

#[test]
fn a_server_on_another_protocol_says_both_versions_and_who_updates() {
    use crate::screens::join::other_version;
    use wanderdelve_protocol::PROTOCOL_VERSION;
    assert_eq!(other_version("0.1.0", PROTOCOL_VERSION), None);
    let newer = other_version("0.2.0", PROTOCOL_VERSION + 1).unwrap();
    assert!(
        newer.contains(&format!("version 0.2.0 (protocol {})", PROTOCOL_VERSION + 1)),
        "{newer}"
    );
    assert!(
        newer.contains(&format!("(protocol {PROTOCOL_VERSION})")),
        "{newer}"
    );
    assert!(newer.ends_with("update the app to join."), "{newer}");
    let older = other_version("0.0.9", PROTOCOL_VERSION - 1).unwrap();
    assert!(older.ends_with("its host needs to update it."), "{older}");
}

#[test]
fn on_a_phone_a_known_server_s_join_stays_in_sight() {
    let server = testing::Server::at_sea();
    let (_dir, mut shared) = testing::fresh();
    shared.server = Some(server.addr.clone());
    let mut h = testing::on_a_phone(egui_kittest::Harness::builder(), JoinScreen::default(), shared);
    testing::wait_until_shows(&mut h, "1 package");
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(851.0, 393.0));
    let join = h
        .get_by_role_and_label(egui::accesskit::Role::Button, "Join")
        .rect();
    assert!(screen.contains_rect(join), "Join's at {join:?}");
}

#[test]
fn without_downloads_join_names_what_you_lack_and_says_to_ask_the_host() {
    use crate::screens::join::lacking;
    use wanderdelve_protocol::status::Package;
    let package = |name: &str, version: &str| Package {
        name: name.into(),
        version: version.into(),
        hash: "abc".into(),
        size: 10,
        release: true,
    };
    let both = [package("stock-objects", "1.4"), package("ember", "")];
    assert_eq!(
        lacking(&both, false),
        "You don't have stock-objects 1.4 and ember, and this server doesn't offer downloads: ask its host for them."
    );
    let three = [package("a", "1.0"), package("b", "2.1"), package("c", "0.3")];
    assert!(lacking(&three, false).starts_with("You don't have a 1.0, b 2.1 and c 0.3, and"));
    assert!(lacking(&both[..1], false).ends_with("ask its host for it."));
    assert_eq!(lacking(&both, true), "You don't have everything it runs.");
    assert_eq!(lacking(&[], false), "You don't have everything it runs.");
}
