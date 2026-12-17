//! The Key settings window in play.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::character_keys::{Keys, Store};
use crate::keys::KeyBindings;
use crate::net::Login;

/// The keys, yours, and how often yours changed.
type Shown = (Keys, KeyBindings, usize);

fn harness(mut keys: Keys) -> Harness<'static, Shown> {
    keys.open = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(800.0, 700.0))
        .build_ui_state(
            |ui, (keys, yours, changed): &mut Shown| {
                crate::theme::install(ui.ctx());
                keys.poll();
                *changed += usize::from(keys.window(ui.ctx(), yours, None));
            },
            (keys, KeyBindings::default(), 0),
        );
    h.run();
    h
}

#[test]
fn a_character_that_cant_keep_its_own_changes_yours() {
    let mut h = harness(Keys::none());
    assert!(h.query_by_label("This character keeps its own keys").is_none());
    h.get_by_label("These are your keys, for every character that doesn't keep its own.");
    h.get_by_label("Space").click();
    h.run();
    assert_eq!(h.state().2, 0, "nothing's changed till a key's pressed");
    h.key_press(egui::Key::F);
    h.run();
    let (keys, yours, changed) = h.state();
    assert_eq!((yours.key_of("jump"), *changed), ("KeyF", 1));
    assert_eq!(keys.bindings(yours).key_of("jump"), "KeyF");
}

#[test]
fn keys_that_couldnt_be_read_cant_be_written_over() {
    let login = Login::Player {
        name: "Nev".into(),
        character: 1,
    };
    let mut keys = Keys::new(Store::Alone, &login);
    // No game is running to read them from.
    keys.read(&egui::Context::default(), None);
    let mut h = harness(keys);
    h.get_by_label("The server said: the game has stopped");
    h.get_by_label("This character keeps its own keys").click();
    h.run();
    h.get_by_label("These are your keys, for every character that doesn't keep its own.");
    h.get_by_label("Try again").click();
    h.run();
    h.get_by_label("The server said: the game has stopped");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_key_settings_in_play() {
    let mut keys = Keys::none();
    keys.open = true;
    let mut yours = KeyBindings::default();
    let mut h = Harness::builder()
        .with_size(egui::vec2(800.0, 700.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            keys.window(ui.ctx(), &mut yours, None);
        });
    h.run();
    let path = crate::testing::pictures_dir().join("key-settings-play.png");
    h.render().unwrap().save(path).unwrap();
    println!("space {:?}", h.get_by_label("Space").rect());
}
