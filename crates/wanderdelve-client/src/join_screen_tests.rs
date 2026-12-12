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
