use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::placements::{Placement, write_lines};
use wanderdelve_source::{Manifest, Package};

use super::*;
use crate::screens::records::Tab;
use crate::{Shared, testing};

type Window = Harness<'static, (RecordsScreen, Shared)>;

/// Package `hills` open at its lore: entries The Salt War, which links to Amber and to `fen`,
/// which isn't there, and Amber; a quest The hunt and a sign by a gate on its Land.
fn window(builder: HarnessBuilder<(RecordsScreen, Shared)>) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let object = |v: Value| v.as_object().unwrap().clone();
    let quest = object(json!({"id": "hunt", "name": "The hunt"}));
    land.records.insert("quests", "hunt", quest).unwrap();
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let mut sign = Placement::new("sign", 10.0, 10.0);
    sign.id = Some("gate".into());
    sign.settings = Some(object(json!({"text": "Salt this way", "label": "Gate sign"})));
    let placements = dir.path().join("lands/main/placements");
    std::fs::create_dir_all(&placements).unwrap();
    std::fs::write(placements.join("0_0.jsonl"), write_lines(&[sign])).unwrap();
    let mut c = wanderdelve_edit::catalog::Catalog::open(dir.path()).unwrap();
    let war = json!({"name": "The Salt War", "type": "event", "status": "canon", "tags": ["salt"],
        "summary": "Two towns and one mine.", "text": "Fought over [[amber]] by the [[fen]]."});
    c.put_lore("salt-war", &object(war), true).unwrap();
    let amber = json!({"name": "Amber", "type": "item"});
    c.put_lore("amber", &object(amber), true).unwrap();
    c.save().unwrap();
    let screen = RecordsScreen::at(dir.path(), Tab::Lore);
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (screen, shared): &mut (RecordsScreen, Shared)| {
            crate::theme::install(ui.ctx());
            crate::screen::Screen::ui(screen, ui, shared);
        },
        (screen, testing::fileless()),
    );
    for _ in 0..800 {
        h.step();
        if h.state().0.lore.read {
            h.run_ok();
            return (dir, h);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never read what can show lore");
}

fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_ok();
    h.get_by_label(label).click();
    h.run_ok();
}

fn shows(h: &Window, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn entry(h: &Window, id: &str) -> Map<String, Value> {
    let c = h.state().0.catalog.as_ref().unwrap();
    c.lore_entries().unwrap().remove(id).unwrap()
}

/// Types `words` after what's in the entry's text.
fn write(h: &mut Window, words: &str) {
    h.get_by_label("Text").click();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::ArrowDown);
    h.get_by_label("Text").type_text(words);
    h.run_ok();
}

const WAR: &str = "The Salt War · event · canon";
const AMBER: &str = "Amber · item · draft";

#[test]
fn entries_are_found_by_word_type_tag_and_status() {
    let (_dir, mut h) = window(Harness::builder());
    assert!(shows(&h, "2 entries") && shows(&h, WAR) && shows(&h, "Two towns and one mine."));
    h.get_by_label("Find").click();
    h.run_ok();
    h.get_by_label("Find").type_text("mine");
    h.run_ok();
    assert!(shows(&h, "1 entry") && !shows(&h, AMBER));
    let lore = &mut h.state_mut().0.lore;
    (lore.find, lore.kind) = (String::new(), "item".into());
    h.run_ok();
    assert!(shows(&h, AMBER) && !shows(&h, WAR));
    let lore = &mut h.state_mut().0.lore;
    (lore.kind, lore.tag) = (String::new(), "salt".into());
    h.run_ok();
    assert!(!shows(&h, AMBER) && shows(&h, WAR));
    let lore = &mut h.state_mut().0.lore;
    (lore.tag, lore.status) = (String::new(), "dropped".into());
    h.run_ok();
    assert!(shows(&h, "0 entries"));
}

#[test]
fn a_new_entry_starts_with_its_types_headings_and_takes_fields() {
    let (_dir, mut h) = window(Harness::builder());
    h.get_by_label("New entry").click();
    h.run_ok();
    h.get_by_label("New entry").type_text("Old Mill");
    h.run_ok();
    press(&mut h, "Add entry");
    assert!(shows(&h, "[[old-mill]]"));
    assert!(
        entry(&h, "old-mill").get("text").is_none(),
        "a topic has no headings"
    );
    h.get_by_label("Type").click();
    h.run_ok();
    press(&mut h, "place");
    let e = entry(&h, "old-mill");
    assert_eq!(text(&e, "text"), starting_text("place"));
    h.get_by_label("Tags").click();
    h.run_ok();
    h.get_by_label("Tags").type_text("ruin, , river");
    h.key_press(egui::Key::Tab);
    h.run_ok();
    assert_eq!(entry(&h, "old-mill")["tags"], json!(["ruin", "river"]));
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(entry(&h, "old-mill").get("tags").is_none());
}

#[test]
fn text_is_kept_as_its_typed_and_undone_as_one_step() {
    let (dir, mut h) = window(Harness::builder());
    press(&mut h, AMBER);
    write(&mut h, "Washed up ");
    write(&mut h, "by storms.");
    // Saving takes what's typed though the text hasn't been left.
    press(&mut h, "Save (Ctrl+S)");
    let saved = std::fs::read_to_string(dir.path().join("assets/lore/amber.md")).unwrap();
    assert!(saved.contains("Washed up by storms."), "{saved}");
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(entry(&h, "amber").get("text").is_none());
    // Left for another entry, each entry's text is a step of its own.
    write(&mut h, "Yellow.");
    press(&mut h, WAR);
    write(&mut h, " It ended.");
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(text(&entry(&h, "amber"), "text"), "Yellow.");
    assert!(!text(&entry(&h, "salt-war"), "text").contains("ended"));
}

#[test]
fn typing_a_link_offers_entries_and_a_missing_one_is_made() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, AMBER);
    write(&mut h, "See [[am");
    assert!(!shows(&h, "Amber · item"), "not itself");
    press(&mut h, "Undo (Ctrl+Z)");
    write(&mut h, "See [[sal");
    press(&mut h, "The Salt War · event");
    assert_eq!(text(&entry(&h, "amber"), "text"), "See [[salt-war]]");
    write(&mut h, " and [[Old Mill");
    press(&mut h, "New entry: Old Mill");
    assert_eq!(
        text(&entry(&h, "amber"), "text"),
        "See [[salt-war]] and [[old-mill]]"
    );
    assert_eq!(entry(&h, "old-mill")["status"], "draft");

    press(&mut h, WAR);
    assert!(shows(&h, "Linked from (1)"));
    press(&mut h, "Make [[fen]]");
    assert!(shows(&h, "[[fen]]") && shows(&h, "Linked from (1)"));
    assert_eq!(entry(&h, "fen")["name"], "Fen");
    press(&mut h, "The Salt War");
    assert_eq!(h.state().0.lore.picked.as_deref(), Some("salt-war"));
}

#[test]
fn an_entry_is_shown_in_things_checked_again_and_taken_from_them() {
    let (dir, mut h) = window(Harness::builder());
    press(&mut h, WAR);
    assert!(shows(&h, "Shown in (0)"));
    for name in ["Gate sign, object on main", "The hunt, quest on main"] {
        press(&mut h, "Show it in…");
        press(&mut h, name);
    }
    assert!(shows(&h, "Shown in (2)"));
    press(&mut h, "Save (Ctrl+S)");
    assert!(h.state().1.written.contains(dir.path()));

    write(&mut h, " It ended.");
    h.key_press(egui::Key::Tab);
    h.run_ok();
    let stale = "the entry's changed since it was checked";
    assert_eq!(h.query_all_by_label(stale).count(), 2);
    h.query_all_by_label("It still fits").next().unwrap().click();
    h.run_ok();
    assert_eq!(h.query_all_by_label(stale).count(), 1);
    h.query_all_by_label("Stop showing").next().unwrap().click();
    h.run_ok();
    assert!(shows(&h, "Shown in (1)"));
}

#[test]
fn a_slug_is_renamed_everywhere_and_an_entry_named_elsewhere_asks_before_it_goes() {
    let (dir, mut h) = window(Harness::builder());
    press(&mut h, AMBER);
    press(&mut h, "Rename slug…");
    h.get_by_label("New slug").click();
    h.run_ok();
    h.get_by_label("New slug").type_text("-tears");
    h.run_ok();
    press(&mut h, "Rename");
    assert!(shows(&h, "[[amber-tears]]"));
    assert!(text(&entry(&h, "salt-war"), "text").contains("[[amber-tears]]"));
    // A Land that's open reads its package again, though nothing on the Land has changed.
    press(&mut h, "Save (Ctrl+S)");
    assert!(h.state().1.written.contains(dir.path()));

    press(&mut h, "Remove entry");
    let why = "It's linked from 1 place and shown in 0 places, which would name an entry there isn't.";
    assert!(shows(&h, why));
    press(&mut h, "Cancel");
    assert!(shows(&h, "[[amber-tears]]"));
    press(&mut h, "Remove entry");
    press(&mut h, "Remove it");
    assert!(shows(&h, "Pick an entry, or add one") && shows(&h, "1 entry"));
}

#[test]
fn a_link_being_typed_is_found_before_the_cursor() {
    assert_eq!(link_typed("to [[salt w", 11), Some((3, "salt w".into())));
    assert_eq!(link_typed("é [[a]] b", 9), None);
    assert_eq!(link_typed("[[a\nb", 5), None);
    assert_eq!(
        put_link("é [[sa, then", 2, 6, "salt-war"),
        ("é [[salt-war]], then".into(), 14)
    );
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_lore() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, WAR);
    press(&mut h, "Show it in…");
    press(&mut h, "The hunt, quest on main");
    write(&mut h, "\n\nThe [[am");
    h.render()
        .unwrap()
        .save(testing::pictures_dir().join("records-lore.png"))
        .unwrap();
}
