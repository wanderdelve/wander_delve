//! The Library and inspecting: what they keep, how they read, and their windows.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    ClientMessage, InspectedFromServer, LibraryEntry, LibraryFromClient, LibraryFromServer, LibrarySet,
    ServerMessage, ShownItem,
};

use crate::library::{self, Library};
use crate::library_view::LibraryWindows;
use crate::objects::Objects;

fn entry(zone: &str, name: &str, kind: &str) -> LibraryEntry {
    LibraryEntry {
        readable: format!("object:main:{name}{kind}"),
        zone: zone.into(),
        name: name.into(),
        kind: kind.into(),
        text: format!("About {name}{kind}"),
        ..Default::default()
    }
}

fn library_message() -> ServerMessage {
    ServerMessage::Library(LibraryFromServer {
        readables: vec![
            entry("Westfold", "The Well", ""),
            entry("", "", "old-stone"),
            entry("Westfold", "A Letter", ""),
        ],
        sets: vec![LibrarySet {
            name: "Tales of the Vale".into(),
            read: 2,
            of: 5,
        }],
    })
}

fn inspected() -> InspectedFromServer {
    InspectedFromServer {
        id: 2,
        name: "Ada".into(),
        level: 12,
        class: "Knight".into(),
        title: "the Bold".into(),
        items: vec![ShownItem {
            at: "head".into(),
            name: "Iron helm".into(),
            quality: "uncommon".into(),
            ..Default::default()
        }],
    }
}

#[test]
fn the_library_reads_by_zone_and_an_inspected_player_by_level_and_class() {
    let ServerMessage::Library(lib) = library_message() else {
        unreachable!()
    };
    let zones: Vec<(String, Vec<String>)> = library::by_zone(&lib.readables)
        .into_iter()
        .map(|(z, v)| (z, v.into_iter().map(library::entry_name).collect()))
        .collect();
    assert_eq!(
        zones,
        [
            (
                "Westfold".to_string(),
                vec!["The Well".to_string(), "A Letter".to_string()]
            ),
            ("Elsewhere".to_string(), vec!["Old stone".to_string()])
        ]
    );
    assert_eq!(library::to_read(&lib.readables[0]).text, "About The Well");
    let mut i = inspected();
    assert_eq!(library::inspected_line(&i), "the Bold, Level 12 Knight");
    i.title.clear();
    i.class.clear();
    assert_eq!(library::inspected_line(&i), "Level 12");
}

type Shown = (LibraryWindows, Library, Objects, bool);

fn harness(library: Library) -> Harness<'static, Shown> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (windows, library, objects, secrets): &mut Shown| {
                crate::theme::install(ui.ctx());
                *secrets |= windows.show(ui.ctx(), library, objects, 1).secrets;
            },
            (LibraryWindows::default(), library, Objects::default(), false),
        );
    h.run();
    h
}

#[test]
fn the_library_asks_as_it_opens_and_reads_again_what_you_pick() {
    let mut library = Library::default();
    let mut h = harness(Library::default());
    assert_eq!(
        h.state_mut().0.toggle(),
        vec![ClientMessage::Library(LibraryFromClient {})]
    );
    h.run();
    h.get_by_label("Asking…");
    library.hear(&library_message());
    h.state_mut().1 = library;
    h.run();
    h.get_by_label("Tales of the Vale: 2 of 5");
    h.get_by_label("Old stone").click();
    h.run();
    assert_eq!(h.state().2.reading.as_ref().unwrap().text, "About old-stone");
    h.get_by_label("Secrets found").click();
    h.run();
    assert!(h.state().3);
    assert!(h.state_mut().0.toggle().is_empty(), "closing asks nothing");
}

#[test]
fn inspecting_shows_what_they_wear() {
    let mut library = Library::default();
    library.hear(&ServerMessage::Inspected(inspected()));
    let mut h = harness(library);
    h.get_by_label("the Bold, Level 12 Knight");
    assert_eq!(
        h.query_all_by_label("Iron helm").count(),
        2,
        "its slot and its name"
    );
    h.get_by_label("Close window").click();
    h.run();
    assert!(h.state().1.inspected.is_none());
}
