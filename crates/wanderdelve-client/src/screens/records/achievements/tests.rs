use std::path::Path;

use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use super::*;
use crate::screens::records::Tab;
use crate::screens::records::achievement_fields as fields;
use crate::{Shared, testing};

type Window = Harness<'static, (RecordsScreen, Shared)>;

/// A World up to level 20: a wolf and a miller on its Land, in zone Vale with a location, whose
/// quests are The hunt and then The feast; a herbalism with nodes and a recipe; and a class.
fn write_world(at: &Path) {
    let object = |v: Value| v.as_object().unwrap().clone();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut put = |kind: &str, id: &str, r: Value| {
        package.records.insert(kind, id, object(r)).unwrap();
    };
    let settings = json!({"name": "Hills", "levelCap": 20, "continents": [{"key": "main"}], "professions": {"herbalism": "herbalism"}});
    put("world", "settings", settings);
    put("creatures", "wolf", json!({"id": "wolf", "name": "Wolf"}));
    put("npcs", "miller", json!({"id": "miller", "name": "Miller"}));
    put("items", "sage", json!({"id": "sage", "name": "Sage"}));
    put("items", "tea", json!({"id": "tea", "name": "Tea"}));
    put("classes", "knight", json!({"id": "knight", "name": "Knight"}));
    let node = |id: &str| json!({"id": id, "name": id, "level": 1, "loot": [{"item": "sage"}]});
    let tea = json!({"id": "tea", "learn": 1, "gray": 40, "makes": {"item": "tea", "count": 1},
        "reagents": [{"item": "sage", "count": 1}]});
    let herbalism = json!({"id": "herbalism", "name": "Herbalism", "ranks": [{"name": "Apprentice", "max": 50}], "gathers": {"from": "node"},
        "nodes": [node("sagebrush"), node("mint")], "recipes": [tea]});
    put("professions", "herbalism", herbalism);
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let mut put = |kind: &str, r: Value| {
        let id = r["id"].as_str().unwrap().to_string();
        land.records.insert(kind, &id, object(r)).unwrap();
    };
    let square = |side: i64| json!([[0, 0], [side, 0], [side, side], [0, side]]);
    put(
        "zones",
        json!({"id": "vale", "name": "Vale", "points": square(1000)}),
    );
    put(
        "locations",
        json!({"id": "mill", "name": "Mill", "points": square(100)}),
    );
    put(
        "spawns",
        json!({"id": "wolf0001", "creature": "wolf", "at": [10, null, 10]}),
    );
    put(
        "spawns",
        json!({"id": "miller01", "npc": "miller", "at": [20, null, 10], "vendor": {"sells": ["sage"]}}),
    );
    for (id, name, next) in [("hunt", "The hunt", "feast"), ("feast", "The feast", "")] {
        let mut q = json!({"id": id, "name": name, "zone": "vale", "giver": "miller01",
            "turnIn": "miller01", "objectives": [{"id": "wolves", "kill": "wolf", "count": 1}]});
        if !next.is_empty() {
            q["next"] = json!(next);
        }
        put("quests", q);
    }
    package.lands.insert("main".into(), land);
    package.write(at).unwrap();
}

fn window(builder: HarnessBuilder<(RecordsScreen, Shared)>) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    write_world(dir.path());
    let screen = RecordsScreen::at(dir.path(), Tab::Achievements);
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (screen, shared): &mut (RecordsScreen, Shared)| {
            crate::theme::install(ui.ctx());
            crate::screen::Screen::ui(screen, ui, shared);
        },
        (screen, testing::fileless()),
    );
    wait(&mut h);
    (dir, h)
}

/// Steps till what the World has is read as it's saved.
fn wait(h: &mut Window) {
    for _ in 0..800 {
        h.step();
        let records = &h.state().0;
        if records.achievements.facts.is_for(&records.saves) {
            h.run_ok();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never read the World");
}

fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_ok();
    h.get_by_label(label).click();
    h.run_ok();
}

fn retype(h: &mut Window, label: &str, words: &str) {
    press(h, label);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label(label).type_text(words);
    h.run_ok();
    h.key_press(egui::Key::Tab);
    h.run_ok();
}

fn shows(h: &Window, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn file(h: &Window) -> Obj {
    h.state().0.catalog.as_ref().unwrap().achievement_file().unwrap()
}

fn add(h: &mut Window, name: &str) {
    retype(h, "New", name);
    press(h, "Add achievement");
}

/// Has the one picked completed by what's called `words`.
fn completed_by(h: &mut Window, words: &str) {
    press(h, "Completed by");
    press(h, words);
}

#[test]
fn stock_ones_are_turned_off_and_on_one_at_a_time_or_all_together() {
    let (_dir, mut h) = window(Harness::builder());
    assert!(shows(&h, "Levels (2)") && shows(&h, "reach level 10"));
    assert!(shows(&h, "explore Vale") && shows(&h, "finish every quest in Vale"));
    press(&mut h, "Level 10");
    assert_eq!(file(&h)["off"], json!(["stock/level/10"]));
    let top = |h: &Window, label: &str| h.get_by_label(label).rect().top();
    assert!(top(&h, "Level 10") < top(&h, "Level 20"), "it stays where it was");
    press(&mut h, "Show");
    press(&mut h, "turned off");
    assert!(shows(&h, "Level 10") && !shows(&h, "Level 20"));
    press(&mut h, "Level 10");
    assert_eq!(file(&h)["off"], json!([]));
    assert!(shows(&h, "Nothing fits"));
    let every = "Stock achievements, made from the World";
    press(&mut h, every);
    assert_eq!(file(&h)["off"], json!(["stock/*"]));
    press(&mut h, "Level 10");
    assert_eq!(file(&h)["off"], json!(["stock/*"]), "it's every one or none");
    press(&mut h, every);
    assert_eq!(file(&h)["off"], json!([]));
}

#[test]
fn one_is_added_filled_in_found_and_removed() {
    let (_dir, mut h) = window(Harness::builder());
    add(&mut h, "Tea time");
    retype(&mut h, "What it asks", "Drink tea.");
    retype(&mut h, "Title", "the Steeped");
    press(&mut h, "Hidden till it's earned");
    press(&mut h, "Add item");
    retype(&mut h, "Count", "3");
    let a = file(&h)["achievements"][0].clone();
    assert_eq!(
        (&a["text"], &a["title"], &a["hidden"], &a["category"]),
        (
            &json!("Drink tea."),
            &json!("the Steeped"),
            &json!(true),
            &json!("General")
        )
    );
    assert_eq!(a["items"], json!([{"item": "sage", "count": 3}]));
    assert_eq!(a["coin"], json!({"count": 10000}));
    retype(&mut h, "What it asks", " ");
    assert_eq!(file(&h)["achievements"][0]["text"], "");
    retype(&mut h, "Letters come from", "The Cook");
    assert_eq!(file(&h)["mailFrom"], "The Cook");

    retype(&mut h, "Find", "tea");
    assert!(shows(&h, "General (1)") && !shows(&h, "Level 10"));
    press(&mut h, "Remove achievement");
    assert!(shows(&h, "Undo brings it back."));
    press(&mut h, "Remove it");
    assert_eq!(file(&h)["achievements"], json!([]));
}

#[test]
fn each_criterion_starts_whole_from_what_the_world_has() {
    let (_dir, mut h) = window(Harness::builder());
    add(&mut h, "Goal");
    for (key, words) in fields::CRITERIA {
        if key == "coin" {
            continue;
        }
        completed_by(&mut h, words);
        let a = file(&h)["achievements"][0].clone();
        assert_eq!(
            criterion_of(a.as_object().unwrap()),
            key,
            "{:?}",
            h.state().0.problem
        );
        let all = h.state().0.achievements.all.clone().unwrap().1.unwrap();
        assert!(all.problems.is_empty(), "{key}: {:?}", all.problems);
    }
}

#[test]
fn criteria_take_places_nodes_quests_and_levels_picked_by_name() {
    let (_dir, mut h) = window(Harness::builder());
    add(&mut h, "Goal");
    let goal = |h: &Window, key: &str| file(h)["achievements"][0][key].clone();
    completed_by(&mut h, "Kills, from when it ships");
    press(&mut h, "Creature");
    press(&mut h, "Wolf");
    press(&mut h, "In zone");
    press(&mut h, "Vale");
    assert_eq!(
        goal(&h, "kill"),
        json!({"count": 10, "creature": "wolf", "zone": "vale"})
    );
    assert!(shows(&h, "kill 10 Wolf in Vale"));

    completed_by(&mut h, "Each kind of node gathered once, from when it ships");
    press(&mut h, "mint");
    assert_eq!(
        goal(&h, "gatherEach"),
        json!({"profession": "herbalism", "nodes": ["sagebrush"]})
    );

    completed_by(&mut h, "Quests finished");
    assert_eq!(goal(&h, "questsDone"), json!({"zone": "vale"}));
    press(&mut h, "Every quest in");
    press(&mut h, "the quests picked below");
    press(&mut h, "The hunt");
    assert_eq!(goal(&h, "questsDone"), json!({"quests": ["feast", "hunt"]}));

    completed_by(&mut h, "Every place discovered");
    press(&mut h, "Where");
    press(&mut h, "all of main");
    assert_eq!(goal(&h, "explore"), json!({"continent": "main"}));

    completed_by(&mut h, "A level reached");
    retype(&mut h, "Level", "40");
    assert!(shows(&h, "level cap is 20"));
    press(&mut h, "Show");
    press(&mut h, "with problems");
    assert!(shows(&h, "General (1)") && !shows(&h, "Levels (2)"));
}

#[test]
fn one_others_need_says_so_before_it_goes() {
    let (_dir, mut h) = window(Harness::builder());
    add(&mut h, "Part");
    let part = h.state().0.achievements.picked.clone().unwrap();
    add(&mut h, "Whole");
    completed_by(&mut h, "Other achievements earned");
    press(&mut h, "Met by");
    press(&mut h, "the account's characters between them");
    let whole = file(&h)["achievements"][1].clone();
    assert_eq!(whole["scope"], "account");
    // One that isn't an aggregate has no account to be met by.
    completed_by(&mut h, "Copper earned, from when it ships");
    assert!(file(&h)["achievements"][1].get("scope").is_none());
    let id = whole["id"].as_str().unwrap().to_string();
    let needs = json!({"achievements": [part]});
    h.state_mut()
        .0
        .change_achievement(&id, needs.as_object().unwrap());
    h.run_ok();
    press(&mut h, "Part");
    press(&mut h, "Remove achievement");
    assert!(shows(&h, "These need it: Whole."));
    press(&mut h, "Cancel");
    assert_eq!(file(&h)["achievements"].as_array().unwrap().len(), 2);
}

#[test]
fn saving_reads_the_world_again() {
    let (dir, mut h) = window(Harness::builder());
    add(&mut h, "Goal");
    press(&mut h, "Save (Ctrl+S)");
    assert!(dir.path().join("records/world/achievements.json").exists());
    assert!(
        !shows(&h, "Reading the World…"),
        "it shows as it was till it's read"
    );
    wait(&mut h);
    assert!(shows(&h, "General (1)"));
}

#[test]
fn words_and_defaults_say_whats_missing() {
    let facts = Facts::default();
    let none = form::owned(Vec::new());
    for key in [
        "killEach",
        "gatherEach",
        "explore",
        "questsDone",
        "skill",
        "recipes",
        "achievements",
        "x",
    ] {
        assert!(new_criterion(key, &facts, &none).is_err(), "{key}");
    }
    let words = |v: Value| criterion_words(v.as_object().unwrap(), &facts);
    assert_eq!(words(json!({})), "nothing completes it");
    assert_eq!(
        words(json!({"kill": {"count": 2, "rare": true, "classification": "elite", "zone": "fen"}})),
        "kill 2 rare elite of anything in fen"
    );
    assert_eq!(
        words(json!({"craft": {"count": 5, "profession": "weaving"}})),
        "make 5 things with weaving"
    );
    assert_eq!(words(json!({"gather": {"count": 5}})), "gather 5 things");
    assert_eq!(
        words(json!({"level": {"level": 9, "class": "knight", "origin": "elf"}})),
        "reach level 9 as elf knight"
    );
    assert_eq!(
        words(json!({"questsDone": {"quests": ["a", "b"]}})),
        "finish 2 quests"
    );
    assert_eq!(
        words(json!({"achievements": ["a"], "scope": "account"})),
        "earn 1 achievements, on the account"
    );
}

#[test]
fn a_package_that_isnt_a_world_says_so() {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("bits", "Bits"))
        .write(dir.path())
        .unwrap();
    let screen = RecordsScreen::at(dir.path(), Tab::Achievements);
    let mut h = Harness::builder().build_ui_state(
        |ui, (screen, shared): &mut (RecordsScreen, Shared)| {
            crate::theme::install(ui.ctx());
            crate::screen::Screen::ui(screen, ui, shared);
        },
        (screen, testing::fileless()),
    );
    h.run_ok();
    assert!(shows(
        &h,
        "Achievements are a World's, and this package isn't a World"
    ));
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_achievements() {
    let (_dir, mut h) = window(Harness::builder());
    add(&mut h, "Wolf hunter");
    retype(&mut h, "What it asks", "Kill ten wolves in the Vale.");
    press(&mut h, "Add item");
    completed_by(&mut h, "Kills, from when it ships");
    press(&mut h, "Level 10");
    h.render()
        .unwrap()
        .save(testing::pictures_dir().join("records-achievements.png"))
        .unwrap();
}
