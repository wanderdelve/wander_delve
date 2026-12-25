use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::App;
use crate::screens::records::RecordsScreen;
use crate::screens::start::Start;
use crate::testing::{self, click, fileless, wait_for, wait_until_shows};

/// Package `hills`, with item Bread and loot table Box, which gives Bread.
fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let object = |v: Value| v.as_object().unwrap().clone();
    let bread =
        json!({"id": "bread", "name": "Bread", "quality": "common", "itemLevel": 5, "slot": "", "stack": 20});
    package.records.insert("items", "bread", object(bread)).unwrap();
    let pool = json!({"chance": 0.5, "items": ["bread"]});
    let table = json!({"name": "Box", "bands": [{"from": 1, "gold": 5, "pools": [pool]}]});
    package
        .records
        .insert("loot-tables", "box", object(table))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    dir
}

fn opened(dir: &tempfile::TempDir) -> egui_kittest::Harness<'static, App> {
    let mut app = App::new(Start::default(), fileless());
    app.open(RecordsScreen::open(dir.path()));
    let mut harness = testing::harness(app);
    wait_for(&mut harness, "Records of hills");
    harness
}

/// The package's records of `kind` as it's saved.
fn saved(harness: &mut egui_kittest::Harness<'_, App>, dir: &tempfile::TempDir, kind: &str) -> Vec<Value> {
    click(harness, "Save (Ctrl+S)");
    let read = Package::read(dir.path()).unwrap();
    read.records
        .of(kind)
        .map(|(_, r)| Value::Object(r.clone()))
        .collect()
}

/// Puts `text` in place of what's in the field labelled `label`, and leaves it.
fn retype(harness: &mut egui_kittest::Harness<'_, App>, label: &str, text: &str) {
    harness.get_by_label(label).scroll_to_me();
    testing::settle(harness);
    harness.get_by_label(label).click();
    testing::settle(harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get_by_label(label).type_text(text);
    testing::settle(harness);
    harness.key_press(egui::Key::Tab);
    testing::settle(harness);
}

/// Picks the faction in the list whose line starts with `name`.
fn pick_faction(harness: &mut egui_kittest::Harness<'_, App>, name: &str) {
    let line = format!("{name} ·");
    harness.query_all_by_label_contains(&line).next().unwrap().click();
    testing::settle(harness);
}

/// Clicks what's labelled `label`, scrolled to first.
fn press(harness: &mut egui_kittest::Harness<'_, App>, label: &str) {
    harness.get_by_label(label).scroll_to_me();
    testing::settle(harness);
    click(harness, label);
}

fn helm(items: &[Value]) -> Value {
    items.iter().find(|i| i["name"] == "Iron Helm").cloned().unwrap()
}

/// The last of the widgets labelled `label`, such as a field of a form inside another.
fn last<'h>(harness: &'h egui_kittest::Harness<'_, App>, label: &'h str) -> egui_kittest::Node<'h> {
    harness.get_all_by_label(label).last().unwrap()
}

/// Puts `text` in place of what's in the last field labelled `label`, and leaves it.
fn retype_last(harness: &mut egui_kittest::Harness<'_, App>, label: &str, text: &str) {
    last(harness, label).scroll_to_me();
    testing::settle(harness);
    last(harness, label).click();
    testing::settle(harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    last(harness, label).type_text(text);
    testing::settle(harness);
    harness.key_press(egui::Key::Tab);
    testing::settle(harness);
}

/// Clicks the last widget labelled `label`, scrolled to first.
fn press_last(harness: &mut egui_kittest::Harness<'_, App>, label: &str) {
    last(harness, label).scroll_to_me();
    testing::settle(harness);
    last(harness, label).click();
    testing::settle(harness);
}

#[test]
fn an_item_casts_an_ability_and_puts_on_statuses_set_in_their_forms() {
    let dir = package();
    let mut harness = opened(&dir);
    retype(&mut harness, "New item", "Potion");
    click(&mut harness, "Add item");
    wait_until_shows(&mut harness, "Budget ");
    assert!(
        harness.query_by_label("Play").is_none(),
        "no stage till it casts something"
    );
    press(&mut harness, "Ability it casts");
    retype_last(&mut harness, "Name", "Quaff");
    assert!(
        harness.query_by_label("Play").is_some(),
        "the stage plays what it casts"
    );
    press_last(&mut harness, "Target");
    click(&mut harness, "self");
    press(&mut harness, "Add effect");
    press_last(&mut harness, "Type");
    click(&mut harness, "heal");
    retype(&mut harness, "min", "50");
    retype(&mut harness, "max", "80");
    press(&mut harness, "Add status");
    retype_last(&mut harness, "Name", "Soothed");
    retype(&mut harness, "Duration s", "10");
    press_last(&mut harness, "Add effect");
    press_last(&mut harness, "Stat");
    click(&mut harness, "stamina");
    retype_last(&mut harness, "Add", "5");
    let items = saved(&mut harness, &dir, "items");
    let potion = items.iter().find(|i| i["name"] == "Potion").unwrap();
    assert_eq!(
        potion["use"],
        json!({"name": "Quaff", "target": "self", "effects": [{"type": "heal", "affects": "target", "amount": [50, 80]}]})
    );
    assert_eq!(
        potion["statuses"],
        json!([{"id": "status-1", "name": "Soothed", "kind": "buff", "duration": 10,
            "effects": [{"type": "stat", "stat": "stamina", "add": 5}]}])
    );

    // The ability's status effect offers the item's statuses.
    let first = harness.get_all_by_label("Type").next().unwrap();
    first.scroll_to_me();
    testing::settle(&mut harness);
    harness.get_all_by_label("Type").next().unwrap().click();
    testing::settle(&mut harness);
    click(&mut harness, "status");
    press_last(&mut harness, "Status");
    click(&mut harness, "Soothed");
    let items = saved(&mut harness, &dir, "items");
    let potion = items.iter().find(|i| i["name"] == "Potion").unwrap();
    assert_eq!(potion["use"]["effects"][0]["status"], json!("status-1"));
}

#[test]
fn an_item_is_added_set_and_given_stats_three_ways() {
    let dir = package();
    let mut harness = opened(&dir);
    retype(&mut harness, "New item", "Iron Helm");
    click(&mut harness, "Add item");
    wait_until_shows(&mut harness, "Budget ");
    press(&mut harness, "Slot");
    click(&mut harness, "Head");
    retype(&mut harness, "Item level", "200");
    press(&mut harness, "Quality");
    click(&mut harness, "epic");
    press(&mut harness, "Armor type");
    click(&mut harness, "plate");
    let item = helm(&saved(&mut harness, &dir, "items"));
    assert_eq!(
        (&item["slot"], &item["itemLevel"], &item["armorType"]),
        (&json!("head"), &json!(200), &json!("plate"))
    );
    assert!(
        item["stats"]["critRating"].as_f64().is_some_and(|h| h > 0.0),
        "standard stats: {item}"
    );

    press(&mut harness, "critRating");
    press(&mut harness, "masteryRating");
    let item = helm(&saved(&mut harness, &dir, "items"));
    assert!(item["stats"].get("critRating").is_none(), "{item}");
    assert!(
        item["stats"]["masteryRating"].as_f64().is_some_and(|h| h > 0.0),
        "{item}"
    );

    press(&mut harness, "Free");
    press(&mut harness, "Add stat");
    click(&mut harness, "versatilityRating");
    retype(&mut harness, "versatilityRating", "5000");
    harness.key_press(egui::Key::Enter);
    testing::settle(&mut harness);
    let item = helm(&saved(&mut harness, &dir, "items"));
    assert_eq!(item["stats"]["versatilityRating"], json!(5000));
    press(&mut harness, "Fit to budget");
    let item = helm(&saved(&mut harness, &dir, "items"));
    assert!(
        item["stats"]["versatilityRating"].as_f64().unwrap() < 5000.0,
        "{item}"
    );
    assert!(harness.query_by_label("Fit to budget").is_none(), "within it now");

    click(&mut harness, "Undo (Ctrl+Z)");
    wait_until_shows(&mut harness, "Fit to budget");
    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label("Leave without saving?").is_none(),
        "Escape never leaves"
    );
    press(&mut harness, "‹ Back");
    wait_for(&mut harness, "Leave without saving?");
    click(&mut harness, "Stay");
}

#[test]
fn an_items_icon_is_named_and_its_colours_taken_away() {
    let dir = package();
    let mut package = Package::read(dir.path()).unwrap();
    let mut bread = package.records.of("items").next().unwrap().1.clone();
    bread.insert("iconColors".into(), json!(["#c08040"]));
    package.records.insert("items", "bread", bread).unwrap();
    package.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Bread · common 5 · Not worn");
    retype(&mut harness, "Icon", "bread");
    let item = |h: &mut _| saved(h, &dir, "items")[0].clone();
    let bread = item(&mut harness);
    assert_eq!(
        (&bread["icon"], &bread["iconColors"]),
        (&json!("bread"), &json!(["#c08040"]))
    );
    click(&mut harness, "×");
    let bread = item(&mut harness);
    assert_eq!(bread["icon"], json!("bread"));
    assert!(bread.get("iconColors").is_none(), "{bread}");
}

#[test]
fn undo_and_redo_have_keys_of_their_own() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Bread · common 5 · Not worn");
    retype(&mut harness, "Stack size", "40");
    let stack = |h: &mut _| saved(h, &dir, "items")[0]["stack"].clone();
    let keys = egui::Modifiers::COMMAND;
    harness.key_press_modifiers(keys, egui::Key::Z);
    testing::settle(&mut harness);
    assert_eq!(stack(&mut harness), json!(20));
    harness.key_press_modifiers(keys | egui::Modifiers::SHIFT, egui::Key::Z);
    testing::settle(&mut harness);
    assert_eq!(stack(&mut harness), json!(40));
}

#[test]
fn an_item_a_loot_table_names_is_removed_only_when_asked_twice() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Bread · common 5 · Not worn");
    retype(&mut harness, "Stack size", "40");
    assert_eq!(saved(&mut harness, &dir, "items")[0]["stack"], json!(40));
    press(&mut harness, "Remove item");
    wait_until_shows(&mut harness, "loot table box name it.");
    click(&mut harness, "Cancel");
    assert_eq!(saved(&mut harness, &dir, "items").len(), 1);
    press(&mut harness, "Remove item");
    click(&mut harness, "Remove anyway");
    assert!(saved(&mut harness, &dir, "items").is_empty());
}

#[test]
fn a_loot_table_gets_bands_and_pools_and_refuses_what_the_game_wouldnt_read() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Loot tables");
    click(&mut harness, "Box");
    retype(&mut harness, "Gold", "12");
    retype(&mut harness, "Count", "1-3");
    press(&mut harness, "Add band");
    let table = &saved(&mut harness, &dir, "loot-tables")[0];
    assert_eq!(table["bands"][0]["gold"], json!(12));
    assert_eq!(table["bands"][0]["pools"][0]["count"], json!([1, 3]));
    assert_eq!(table["bands"][1]["from"], json!(11));

    let first_chance = harness.query_all_by_label("Chance").next().unwrap();
    first_chance.click();
    testing::settle(&mut harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness
        .query_all_by_label("Chance")
        .next()
        .unwrap()
        .type_text("7");
    harness.key_press(egui::Key::Tab);
    testing::settle(&mut harness);
    wait_until_shows(&mut harness, "no chance from 0 to 1");
    assert_eq!(
        saved(&mut harness, &dir, "loot-tables")[0]["bands"][0]["pools"][0]["chance"],
        json!(0.5)
    );

    retype(&mut harness, "New loot table", "Sack");
    click(&mut harness, "Add table");
    press(&mut harness, "Remove loot table");
    let tables = saved(&mut harness, &dir, "loot-tables");
    assert_eq!(tables.len(), 1, "only Box is left");
}

/// Package `hills` with two quests, and dialogue greet, which placed NPC keeper says.
fn with_greeting() -> tempfile::TempDir {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let object = |v: Value| v.as_object().unwrap().clone();
    let greet = json!({"id": "greet", "start": "hello", "lines": {"hello": {"text": "Hail.", "at": [0, 0]}}});
    read.records.insert("dialogues", "greet", object(greet)).unwrap();
    let land = &mut read.lands.get_mut("main").unwrap().records;
    let keeper = json!({"id": "keeper", "npc": "townsman", "at": [10, null, 10], "dialogue": "greet"});
    land.insert("spawns", "keeper", object(keeper)).unwrap();
    for (id, name, level) in [("rats0001", "Rats", 3), ("road0001", "The north road", 5)] {
        let q = json!({"id": id, "name": name, "level": level, "objectives": []});
        land.insert("quests", id, object(q)).unwrap();
    }
    read.write(dir.path()).unwrap();
    dir
}

/// Types `text` in the field labelled `label`, shown already, and leaves it.
fn say(harness: &mut egui_kittest::Harness<'_, App>, label: &str, text: &str) {
    harness.get_by_label(label).click();
    testing::settle(harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get_by_label(label).type_text(text);
    testing::settle(harness);
    harness.key_press(egui::Key::Tab);
    testing::settle(harness);
}

/// Drags from `from` by `by`.
fn drag_by(harness: &mut egui_kittest::Harness<'_, App>, from: egui::Pos2, by: egui::Vec2) {
    harness.drag_at(from);
    testing::settle(harness);
    harness.hover_at(from + by / 2.0);
    testing::settle(harness);
    harness.hover_at(from + by);
    testing::settle(harness);
    harness.drop_at(from + by);
    testing::settle(harness);
}

/// The dialogue saved that isn't greet.
fn new_dialogue(harness: &mut egui_kittest::Harness<'_, App>, dir: &tempfile::TempDir) -> Value {
    let all = saved(harness, dir, "dialogues");
    all.into_iter().find(|d| d["id"] != "greet").unwrap()
}

#[test]
fn a_dialogue_gets_lines_choices_conditions_and_openings_and_asks_before_going_if_said() {
    let dir = with_greeting();
    let mut harness = opened(&dir);
    click(&mut harness, "Dialogue");
    click(&mut harness, "New dialogue");
    wait_until_shows(&mut harness, "hello says");
    say(&mut harness, "hello says", "Good day.");
    click(&mut harness, "goes");
    click(&mut harness, "to a new line");
    say(&mut harness, "line2 says", "The road north is closed.");
    click(&mut harness, "Only when…");
    say(&mut harness, "Find a quest", "rat");
    assert!(harness.query_by_label("The north road (5)").is_none());
    click(&mut harness, "Rats (3)");
    click(&mut harness, "is");
    click(&mut harness, "not finished");
    click(&mut harness, "And also…");
    click(&mut harness, "The north road (5)");
    click(&mut harness, "Add choice to line2");
    click(&mut harness, "Open at line2 when…");
    press_last(&mut harness, "The north road (5)");
    let d = new_dialogue(&mut harness, &dir);
    let hello = &d["lines"]["hello"];
    assert_eq!(
        (&hello["text"], &hello["choices"][0]["next"]),
        (&json!("Good day."), &json!("line2"))
    );
    assert_eq!(
        hello["choices"][0]["when"],
        json!({"finished": ["road0001"], "notFinished": ["rats0001"]})
    );
    assert_eq!(d["lines"]["line2"]["text"], "The road north is closed.");
    assert_eq!(d["lines"]["line2"]["choices"].as_array().unwrap().len(), 1);
    assert_eq!(
        d["openings"],
        json!([{"line": "line2", "when": {"finished": ["road0001"]}}])
    );

    // The last condition taken off leaves it always offered.
    for _ in 0..2 {
        harness
            .query_all_by_label("Don't ask this")
            .next()
            .unwrap()
            .click();
        testing::settle(&mut harness);
    }
    let d = new_dialogue(&mut harness, &dir);
    assert!(d["lines"]["hello"]["choices"][0].get("when").is_none());
    click(&mut harness, "Take away line2 choice 1");
    click(&mut harness, "Remove line2");
    let d = new_dialogue(&mut harness, &dir);
    assert!(d.get("openings").is_none());
    assert_eq!(d["lines"]["hello"]["choices"][0]["do"], "close");
    click(&mut harness, "Remove dialogue");
    assert_eq!(
        saved(&mut harness, &dir, "dialogues").len(),
        1,
        "only greet's left"
    );

    click(&mut harness, "greet: Hail.");
    click(&mut harness, "Remove dialogue");
    wait_until_shows(&mut harness, "main/keeper say it.");
    click(&mut harness, "Remove anyway");
    assert!(saved(&mut harness, &dir, "dialogues").is_empty());
}

#[test]
fn a_dialogues_cards_are_dragged_by_their_tops_and_the_graph_by_where_its_empty() {
    let dir = with_greeting();
    let mut harness = opened(&dir);
    click(&mut harness, "Dialogue");
    click(&mut harness, "greet: Hail.");
    let top = |h: &egui_kittest::Harness<'_, App>| h.get_by_label("starts here").rect().center();
    let was = top(&harness);
    let by = egui::vec2(120.0, 60.0);
    drag_by(&mut harness, was, by);
    assert!((top(&harness) - was - by).length() < 1.0);
    let at = &saved(&mut harness, &dir, "dialogues")[0]["lines"]["hello"]["at"];
    assert_eq!(*at, json!([120.0, 60.0]));
    click(&mut harness, "Undo (Ctrl+Z)");
    assert!((top(&harness) - was).length() < 1.0, "back as one step");

    let empty = was + egui::vec2(450.0, 300.0);
    drag_by(&mut harness, empty, by);
    assert!((top(&harness) - was - by).length() < 1.0, "the view moved");
    let at = &saved(&mut harness, &dir, "dialogues")[0]["lines"]["hello"]["at"];
    assert_eq!(*at, json!([0, 0]), "the line didn't");
    click(&mut harness, "Show the start");
    assert!((top(&harness) - was).length() < 1.0);

    // A frame here is a quarter of a second, and each event takes one.
    let slow = |o: &mut egui::Options| o.input_options.max_double_click_delay = 2.0;
    harness.ctx.options_mut(slow);
    harness.run_steps(12); // so the last click isn't one of them
    for pressed in [true, false, true, false] {
        harness.event(egui::Event::PointerMoved(empty));
        harness.event(egui::Event::PointerButton {
            pos: empty,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    testing::settle(&mut harness);
    wait_until_shows(&mut harness, "line2 says");
    assert!(harness.query_by_label("nothing leads here").is_some());
    click(&mut harness, "Add line");
    wait_until_shows(&mut harness, "line3 says");
}

#[test]
fn a_dialogues_graph_zooms_about_the_pointer_shows_all_and_still_drags_true() {
    let dir = with_greeting();
    let mut harness = opened(&dir);
    click(&mut harness, "Dialogue");
    click(&mut harness, "greet: Hail.");
    // Places on the zoomed layer are as it's laid out, so they're taken where it's drawn.
    let shown = |h: &egui_kittest::Harness<'_, App>| {
        let at = h.get_by_label("starts here").rect().center();
        let all = h
            .ctx
            .memory(|m| m.to_global.values().copied().collect::<Vec<_>>());
        assert!(all.len() <= 1, "only the graph's");
        all.first().map_or(at, |drawn_as| *drawn_as * at)
    };
    let was = shown(&harness);
    harness.event(egui::Event::PointerMoved(was));
    harness.event(egui::Event::Zoom(0.5));
    testing::settle(&mut harness);
    assert!(harness.query_by_label("50%").is_some());
    assert!(
        (shown(&harness) - was).length() < 1.0,
        "what's under the pointer stays"
    );

    drag_by(&mut harness, was, egui::vec2(60.0, 30.0));
    assert!((shown(&harness) - was - egui::vec2(60.0, 30.0)).length() < 1.0);
    let at = &saved(&mut harness, &dir, "dialogues")[0]["lines"]["hello"]["at"];
    assert_eq!(*at, json!([120.0, 60.0]), "twice as far at half the size");

    for _ in 0..12 {
        if !testing::disabled(&harness, "−") {
            click(&mut harness, "−");
        }
    }
    assert!(harness.query_by_label("20%").is_some(), "as far out as it goes");
    click(&mut harness, "Add line");
    click(&mut harness, "Show all");
    assert!(harness.query_by_label("20%").is_none());
    let view = egui::Rect::from_min_max(egui::pos2(320.0, 180.0), testing::SIZE.to_pos2());
    assert!(view.contains(shown(&harness)));
    click(&mut harness, "Show the start");
    assert!(harness.query_by_label("100%").is_some());
    let across = shown(&harness).x - was.x;
    assert!(across.abs() < 1.0, "lower down, under the new line's problems");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the graph over"]
fn pictures_of_the_dialogue_graph() {
    let dir = with_greeting();
    let mut read = Package::read(dir.path()).unwrap();
    let talk = json!({"id": "innkeep", "start": "hello", "lines": {
        "hello": {"text": "Welcome to the Lantern. Mind the step, it's older than I am.", "at": [0, 0], "choices": [
            {"text": "What news from the north?", "next": "news", "when": {"inLog": ["road0001"]}},
            {"text": "Show me what you have.", "do": "vendor"}]},
        "news": {"text": "The road's shut past the mill. Nobody who went up has come back down.", "at": [420, 60],
            "choices": [{"text": "Anything else?", "next": "hello"}]}},
        "openings": [{"line": "news", "when": {"finished": ["rats0001"]}}]});
    let talk = talk.as_object().unwrap().clone();
    read.records.insert("dialogues", "innkeep", talk).unwrap();
    read.write(dir.path()).unwrap();
    let mut app = App::new(Start::default(), fileless());
    app.open(RecordsScreen::open(dir.path()));
    let mut harness = testing::harness_from(egui_kittest::Harness::builder().wgpu(), app);
    harness.run_steps(4);
    click(&mut harness, "Dialogue");
    harness.get_by_label_contains("innkeep:").click();
    harness.run_steps(4);
    let out = crate::testing::pictures_dir();
    harness
        .render()
        .unwrap()
        .save(out.join("dialogue-graph.png"))
        .unwrap();
    click(&mut harness, "Show all");
    harness.run_steps(4);
    let drawn_as = harness.ctx.memory(|m| *m.to_global.values().next().unwrap());
    let at = drawn_as * last(&harness, "Only when…").rect().center();
    harness.hover_at(at);
    harness.drag_at(at);
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(6);
    let zoomed = harness.render().unwrap();
    zoomed.save(out.join("dialogue-zoomed.png")).unwrap();
}

#[test]
fn a_faction_is_added_set_linked_closes_an_area_and_asks_before_going_if_named() {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let object = |v: Value| v.as_object().unwrap().clone();
    let area = json!({"id": "vault", "points": [[0, 0], [100, 0], [100, 100]]});
    read.lands
        .get_mut("main")
        .unwrap()
        .records
        .insert("regions", "vault", object(area))
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Factions");
    retype(&mut harness, "New faction", "Wardens");
    click(&mut harness, "Add faction");
    retype(&mut harness, "New faction", "Rivermen");
    click(&mut harness, "Add faction");
    harness
        .query_all_by_label_contains("Rivermen ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    retype(&mut harness, "Group", "The Vale");
    press(&mut harness, "Starts at");
    click(&mut harness, "Friendly");
    press(&mut harness, "Can't be set at war");
    press(&mut harness, "Add link");
    press(&mut harness, "Add closed area");
    let factions = saved(&mut harness, &dir, "factions");
    let rivermen = factions.iter().find(|f| f["name"] == "Rivermen").unwrap();
    let wardens = factions.iter().find(|f| f["name"] == "Wardens").unwrap();
    assert_eq!(
        (&rivermen["group"], &rivermen["start"], &rivermen["peaceful"]),
        (&json!("The Vale"), &json!("friendly"), &json!(true))
    );
    assert_eq!(
        rivermen["links"],
        json!([{"faction": wardens["id"], "share": 0.5}])
    );
    assert_eq!(
        rivermen["closes"],
        json!([{"continent": "main", "area": "vault", "below": "friendly"}])
    );

    pick_faction(&mut harness, "Wardens");
    press(&mut harness, "Remove faction");
    wait_until_shows(&mut harness, "It's named by 1 faction.");
    click(&mut harness, "Cancel");
    pick_faction(&mut harness, "Rivermen");
    press(&mut harness, "Take away link 1");
    pick_faction(&mut harness, "Wardens");
    press(&mut harness, "Remove faction");
    assert_eq!(
        saved(&mut harness, &dir, "factions").len(),
        1,
        "named by nothing now"
    );
    harness
        .query_all_by_label_contains("Rivermen ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    press(&mut harness, "Add link");
    wait_until_shows(&mut harness, "there's no other faction to link to");
}

#[test]
fn an_origin_is_added_offered_with_its_classes_and_arrivals_and_asks_before_going_if_offered() {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let object = |v: Value| v.as_object().unwrap().clone();
    let r = &mut read.records;
    r.insert(
        "world",
        "settings",
        object(json!({"origins": [{"origin": "sleeper", "arrivals": ["dock"]}]})),
    )
    .unwrap();
    r.insert(
        "origins",
        "sleeper",
        object(json!({"id": "sleeper", "name": "Sleeper", "body": "humanoid"})),
    )
    .unwrap();
    r.insert(
        "classes",
        "knight",
        object(json!({"id": "knight", "name": "Knight"})),
    )
    .unwrap();
    let land = &mut read.lands.get_mut("main").unwrap().records;
    for (id, name) in [("dock", "Dock"), ("gate", "Gate")] {
        let a = json!({"id": id, "name": name, "at": [10, 10], "yaw": 0});
        land.insert("arrivals", id, object(a)).unwrap();
    }
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Origins");
    retype(&mut harness, "New origin", "Wanderer");
    click(&mut harness, "Add origin");
    retype(&mut harness, "Description", "Walked in from the hills.");
    press(&mut harness, "Offer it");
    wait_until_shows(&mut harness, "Offered 2 of 2");
    press(&mut harness, "Offer it earlier");
    press(&mut harness, "Opens every class");
    press(&mut harness, "Gate, main");
    let world = &saved(&mut harness, &dir, "world")[0];
    let origins = saved(&mut harness, &dir, "origins");
    let wanderer = origins.iter().find(|o| o["name"] == "Wanderer").unwrap();
    assert_eq!(wanderer["description"], json!("Walked in from the hills."));
    assert_eq!(
        world["origins"][0],
        json!({"origin": wanderer["id"], "classes": ["knight"], "arrivals": ["dock", "gate"]})
    );

    press(&mut harness, "Withdraw offer");
    assert_eq!(
        saved(&mut harness, &dir, "world")[0]["origins"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    press(&mut harness, "Offer it");
    press(&mut harness, "Remove origin");
    wait_until_shows(&mut harness, "The World offers it.");
    click(&mut harness, "Remove anyway");
    assert_eq!(saved(&mut harness, &dir, "origins").len(), 1);
    assert_eq!(
        saved(&mut harness, &dir, "world")[0]["origins"],
        json!([{"origin": "sleeper", "arrivals": ["dock"]}])
    );
}

#[test]
fn a_profession_is_added_set_ranked_given_entries_listed_and_removed() {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let settings = json!({"professions": {}});
    read.records
        .insert("world", "settings", settings.as_object().unwrap().clone())
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Professions");
    retype(&mut harness, "New profession", "Weaving");
    click(&mut harness, "Add profession");
    wait_until_shows(&mut harness, "listed as weaving, its own");
    retype(&mut harness, "Description", "Cloth from thread.");
    press(&mut harness, "Kind");
    click(&mut harness, "secondary");
    press(&mut harness, "Gathers");
    press(&mut harness, "From");
    click(&mut harness, "water");
    retype(&mut harness, "Rank 1 up to", "80");
    press(&mut harness, "Add rank");
    press(&mut harness, "Add recipe");
    let p = saved(&mut harness, &dir, "professions")[0].clone();
    assert_eq!(
        (&p["description"], &p["kind"]),
        (&json!("Cloth from thread."), &json!("secondary"))
    );
    assert_eq!(p["gathers"], json!({"from": "water"}));
    assert_eq!(
        (p["ranks"][0]["max"].clone(), p["ranks"].as_array().unwrap().len()),
        (json!(80), 5)
    );
    let recipe = p["recipes"][0]["id"].as_str().unwrap().to_string();

    // A new recipe opens in its form.
    retype_last(&mut harness, "Name", "Bolt of linen");
    retype(&mut harness, "Gray", "55");
    press(&mut harness, "Item");
    press_last(&mut harness, "Bread (bread)");
    press(&mut harness, "Add reagent");
    press_last(&mut harness, "Item");
    press_last(&mut harness, "Bread (bread)");
    retype_last(&mut harness, "Count", "3");
    let p = saved(&mut harness, &dir, "professions")[0].clone();
    let made = &p["recipes"][0];
    assert_eq!(
        (&made["gray"], &made["makes"], &made["reagents"]),
        (
            &json!(55),
            &json!({"item": "bread"}),
            &json!([{"item": "bread", "count": 3}])
        )
    );
    press(&mut harness, &format!("Close {recipe}"));
    assert!(harness.query_by_label("Gray").is_none(), "it closes");
    press(&mut harness, &format!("Copy {recipe}"));
    let p = saved(&mut harness, &dir, "professions")[0].clone();
    assert_eq!(p["recipes"].as_array().unwrap().len(), 2);
    press(&mut harness, &format!("Take away {recipe}"));
    assert_eq!(
        saved(&mut harness, &dir, "professions")[0]["recipes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    press(&mut harness, "items (0)");
    press(&mut harness, "Add item");
    retype_last(&mut harness, "Name", "Linen");
    press(&mut harness, "Teaches");
    press_last(&mut harness, "Bolt of linen");
    let p = saved(&mut harness, &dir, "professions")[0].clone();
    let linen = &p["items"][0];
    assert_eq!(linen["name"], json!("Linen"));
    assert!(
        linen["teaches"].as_str().unwrap().starts_with("weaving/"),
        "{linen}"
    );

    press(&mut harness, "Unlist from the World");
    assert_eq!(saved(&mut harness, &dir, "world")[0]["professions"], json!({}));
    retype(&mut harness, "List as", "weave");
    press(&mut harness, "List in the World");
    assert_eq!(
        saved(&mut harness, &dir, "world")[0]["professions"],
        json!({"weave": "weaving"})
    );
    press(&mut harness, "Remove profession");
    assert!(saved(&mut harness, &dir, "professions").is_empty());
    assert_eq!(saved(&mut harness, &dir, "world")[0]["professions"], json!({}));
}

#[test]
fn a_class_is_added_given_parts_talents_and_fields_simulated_and_asks_before_going_if_opened() {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let object = |v: Value| v.as_object().unwrap().clone();
    let offers = json!({"origins": [{"origin": "sleeper", "arrivals": ["dock"]}]});
    read.records.insert("world", "settings", object(offers)).unwrap();
    let sleeper = json!({"id": "sleeper", "name": "Sleeper", "body": "humanoid"});
    read.records
        .insert("origins", "sleeper", object(sleeper))
        .unwrap();
    let dock = json!({"id": "dock", "name": "Dock", "at": [10, 10], "yaw": 0});
    read.lands
        .get_mut("main")
        .unwrap()
        .records
        .insert("arrivals", "dock", object(dock))
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Classes");
    retype(&mut harness, "New class", "Knight");
    click(&mut harness, "Add class");
    retype(&mut harness, "Description", "Holds the line.");
    press(&mut harness, "strength");
    press(&mut harness, "Add to abilities");
    press(&mut harness, "resources (0)");
    press(&mut harness, "Add Rage");
    press(&mut harness, "Add talent at 15");
    let class = saved(&mut harness, &dir, "classes")[0].clone();
    assert_eq!(
        (&class["description"], &class["primaryStats"]),
        (&json!("Holds the line."), &json!(["strength"]))
    );
    assert_eq!(class["resources"][0]["key"], json!("rage"));
    assert_eq!(class["talents"]["15"].as_array().unwrap().len(), 1);
    let ability = class["abilities"][0]["id"].as_str().unwrap().to_string();
    let talent = class["talents"]["15"][0]["id"].as_str().unwrap().to_string();

    press(&mut harness, "abilities (1)");
    press(&mut harness, &format!("Edit {ability}"));
    retype_last(&mut harness, "Name", "Shield Bash");
    retype(&mut harness, "Cooldown s", "12");
    press(&mut harness, &format!("Edit {talent}"));
    assert!(
        harness.query_by_label("Cooldown s").is_none(),
        "one thing opens at a time"
    );
    retype_last(&mut harness, "Name", "Bulwark");
    press(&mut harness, "Add grant");
    press_last(&mut harness, "Ability");
    press_last(&mut harness, "Shield Bash");
    let class = saved(&mut harness, &dir, "classes")[0].clone();
    assert_eq!(
        (&class["abilities"][0]["name"], &class["abilities"][0]["cooldown"]),
        (&json!("Shield Bash"), &json!(12))
    );
    let bulwark = &class["talents"]["15"][0];
    assert_eq!(
        (&bulwark["name"], &bulwark["grants"]),
        (&json!("Bulwark"), &json!([{"ability": ability}]))
    );
    press(&mut harness, &format!("Take away {talent}"));
    let class = saved(&mut harness, &dir, "classes")[0].clone();
    assert!(
        class["talents"]["15"].as_array().is_none_or(Vec::is_empty),
        "{}",
        class["talents"]
    );

    harness.get_by_label("Simulate").scroll_to_me();
    testing::settle(&mut harness);
    harness.get_by_label("Simulate").click();
    // A spinner shows while it fights, so step rather than run till it's done. The package has no
    // mob for it to fight, so it says so.
    let said = "the World has no normal melee mob at level 10 to fight";
    for _ in 0..1000 {
        harness.step();
        if harness.query_by_label_contains(said).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    testing::settle(&mut harness);
    assert!(harness.query_by_label_contains(said).is_some(), "{said}");
    assert!(!testing::disabled(&harness, "Simulate"), "it can run again");

    retype(&mut harness, "New class", "Guard");
    click(&mut harness, "Add class");
    click(&mut harness, "Origins");
    harness
        .query_all_by_label_contains("Sleeper ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    press(&mut harness, "Opens every class");
    for name in ["Knight", "Guard"] {
        let ticked = harness.get_by_label(name).accesskit_node().toggled();
        if ticked != Some(egui::accesskit::Toggled::True) {
            press(&mut harness, name);
        }
    }
    let opens = &saved(&mut harness, &dir, "world")[0]["origins"][0]["classes"];
    assert_eq!(opens.as_array().unwrap().len(), 2, "{opens}");
    click(&mut harness, "Classes");
    harness
        .query_all_by_label_contains("Knight ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    press(&mut harness, "Remove class");
    wait_until_shows(&mut harness, "They stop opening it.");
    // Another picked while it asks stays: the one asked about goes.
    harness
        .query_all_by_label_contains("Guard ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    click(&mut harness, "Take it away anyway");
    let classes = saved(&mut harness, &dir, "classes");
    assert_eq!(classes.len(), 1, "only Guard's left");
    assert_eq!(classes[0]["name"], "Guard");
    assert_eq!(
        saved(&mut harness, &dir, "world")[0]["origins"][0]["classes"],
        json!([classes[0]["id"]])
    );
}

/// Types `text` in place of what's in the field labelled `label`, and stays in it.
fn start_typing(harness: &mut egui_kittest::Harness<'_, App>, label: &str, text: &str) {
    harness.get_by_label(label).click();
    testing::settle(harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get_by_label(label).type_text(text);
    testing::settle(harness);
}

#[test]
fn text_still_being_typed_is_kept_by_a_click_elsewhere_saving_or_escape() {
    let dir = package();
    let mut harness = opened(&dir);
    let name = |dir: &tempfile::TempDir| {
        let read = Package::read(dir.path()).unwrap();
        read.records.get("items", "bread").unwrap()["name"].clone()
    };
    harness
        .query_all_by_label_contains("Bread")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    start_typing(&mut harness, "Name", "Rye");
    click(&mut harness, "Save (Ctrl+S)");
    assert_eq!(name(&dir), "Rye", "the click that saves");
    start_typing(&mut harness, "Name", "Oat");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    testing::settle(&mut harness);
    assert_eq!(name(&dir), "Oat", "the keys that save");
    start_typing(&mut harness, "Name", "Barley");
    click(&mut harness, "Loot tables");
    click(&mut harness, "Save (Ctrl+S)");
    assert_eq!(name(&dir), "Barley", "a click on another tab");
    click(&mut harness, "Items");
    harness
        .query_all_by_label_contains("Barley")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    start_typing(&mut harness, "Name", "Spelt");
    click(&mut harness, "‹ Back");
    click(&mut harness, "Save and leave");
    assert_eq!(name(&dir), "Spelt", "Back, which asks first");
}

#[test]
fn an_item_is_given_text_to_read_and_clearing_it_takes_its_look_and_set() {
    let dir = package();
    let mut harness = opened(&dir);
    harness
        .query_all_by_label_contains("Bread ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    press(&mut harness, "Text to read");
    retype(
        &mut harness,
        "Text, read by using it",
        "# Rye\n\nBake it.\n---\nEat it.",
    );
    press(&mut harness, "Look");
    click(&mut harness, "stone");
    press(&mut harness, "Keep in the Library");
    retype(&mut harness, "Set", "Recipes");
    let item = saved(&mut harness, &dir, "items").remove(0);
    assert_eq!(
        (&item["look"], &item["inLibrary"], &item["set"]),
        (&json!("stone"), &json!(false), &json!("Recipes"))
    );
    press(&mut harness, "On");
    assert!(harness.query_by_label("Eat it.").is_some() && harness.query_by_label("Rye").is_none());
    press(&mut harness, "Back");
    assert!(harness.query_by_label("Rye").is_some());
    retype(&mut harness, "Text, read by using it", " ");
    let item = saved(&mut harness, &dir, "items").remove(0);
    for gone in ["text", "look", "inLibrary", "set"] {
        assert!(item.get(gone).is_none(), "{gone}");
    }
}

#[test]
fn a_flag_is_added_with_notes_and_asks_before_going_if_a_quest_gives_it() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Flags");
    retype(&mut harness, "New flag", "The cellar's open");
    click(&mut harness, "Add flag");
    retype(&mut harness, "Notes", "Dorcas has unlocked it");
    let flags = saved(&mut harness, &dir, "flags");
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0]["notes"], "Dorcas has unlocked it");
    drop(harness);

    let mut read = Package::read(dir.path()).unwrap();
    let quest = json!({"id": "rats", "name": "Rats", "flags": {"accept": [flags[0]["id"]]}});
    let main = read.lands.get_mut("main").unwrap();
    main.records
        .insert("quests", "rats", quest.as_object().unwrap().clone())
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Flags");
    click(&mut harness, "The cellar's open");
    press(&mut harness, "Remove flag");
    wait_until_shows(&mut harness, "It's named by 1 quest.");
    click(&mut harness, "Remove anyway");
    assert!(saved(&mut harness, &dir, "flags").is_empty());
}

#[test]
fn an_ability_opened_plays_on_its_stage_and_closing_it_puts_the_stage_away() {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let bolt = json!({"id": "bolt", "name": "Bolt", "target": "enemy", "range": 30, "castTime": 1,
        "visuals": [{"effect": "glow", "when": "cast"}]});
    let mage = json!({"id": "mage", "name": "Mage", "abilities": [bolt]});
    read.records
        .insert("classes", "mage", mage.as_object().unwrap().clone())
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Classes");
    harness
        .query_all_by_label_contains("Mage ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label("Play").is_none(),
        "no stage till an ability's open"
    );
    press(&mut harness, "Edit bolt");
    assert!(harness.query_by_label("Play").is_some() && harness.query_by_label("Loop").is_some());
    let view = harness
        .state()
        .shared()
        .view
        .as_ref()
        .expect("the stage asks for the world's view");
    assert!(
        view.particles.is_some() && view.figures.is_some(),
        "it draws as play does"
    );
    let shapes = view.shapes.as_ref().unwrap().lock().unwrap();
    assert!(!shapes.is_empty(), "its cast glow shows");
    drop(shapes);
    press(&mut harness, "Close bolt");
    assert!(harness.query_by_label("Play").is_none());
    assert!(harness.state().shared().view.is_none());
}

#[test]
fn an_item_a_profession_makes_plays_what_it_casts_on_the_stage() {
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let tonic = json!({"id": "tonic", "name": "Tonic", "use": {"name": "Sip", "target": "self"}});
    let brewing = json!({"name": "Brewing", "items": [tonic, {"id": "cup", "name": "Cup"}]});
    read.records
        .insert("professions", "brewing", brewing.as_object().unwrap().clone())
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Professions");
    harness
        .query_all_by_label_contains("Brewing ·")
        .next()
        .unwrap()
        .click();
    testing::settle(&mut harness);
    press(&mut harness, "items (2)");
    press(&mut harness, "Edit cup");
    assert!(harness.query_by_label("Play").is_none(), "a cup casts nothing");
    press(&mut harness, "Edit tonic");
    assert!(harness.query_by_label("Play").is_some());
}

#[test]
fn a_kit_gets_abilities_with_parameters_that_play_cast_by_a_creature_that_picks_them() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Creature abilities");
    retype(&mut harness, "New kit", "Beasts");
    click(&mut harness, "Add kit");
    press(&mut harness, "Add to abilities");
    assert!(harness.query_by_label("Play").is_some(), "the new ability plays");
    retype_last(&mut harness, "Name", "Bite");
    press(&mut harness, "Add parameter");
    retype_last(&mut harness, "Key", "damage");
    retype_last(&mut harness, "Least", "1");
    let kit = saved(&mut harness, &dir, "kits")[0].clone();
    assert_eq!(kit["id"], json!("beasts"));
    let bite = &kit["abilities"][0];
    assert_eq!(bite["ability"]["name"], json!("Bite"));
    assert_eq!(bite["params"]["damage"]["min"], json!(1));
    assert!(bite["params"]["damage"].get("key").is_none(), "kept by key");
    press(&mut harness, "statuses (0)");
    assert!(harness.query_by_label("Play").is_none(), "statuses don't play");
    press(&mut harness, "Add to statuses");
    retype_last(&mut harness, "Name", "Bleeding");
    assert_eq!(
        saved(&mut harness, &dir, "kits")[0]["statuses"][0]["name"],
        json!("Bleeding")
    );

    // A creature that picks it lends its look, and keeps it from going unasked.
    let mut read = Package::read(dir.path()).unwrap();
    let id = bite["id"].as_str().unwrap();
    let wolf = json!({"id": "wolf", "look": {"body": "wolf"}, "abilities": [format!("beasts/{id}")]});
    read.records
        .insert("creatures", "wolf", wolf.as_object().unwrap().clone())
        .unwrap();
    read.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Creature abilities");
    click(&mut harness, "beasts · kit");
    press(&mut harness, &format!("Edit {id}"));
    assert!(harness.query_by_label("Play").is_some());
    press(&mut harness, &format!("Take away {id}"));
    wait_until_shows(&mut harness, "wolf pick it, and would lose it.");
    click(&mut harness, "Take it away anyway");
    assert_eq!(saved(&mut harness, &dir, "kits")[0]["abilities"], json!([]));
}

#[test]
fn a_creature_ability_of_its_own_is_added_set_played_and_removed() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Creature abilities");
    retype(&mut harness, "New ability", "Tail Swipe");
    click(&mut harness, "Add ability");
    assert!(harness.query_by_label("Play").is_some());
    retype(&mut harness, "Cooldown s", "8");
    let swipe = saved(&mut harness, &dir, "abilities")[0].clone();
    assert_eq!(
        (&swipe["name"], &swipe["cooldown"]),
        (&json!("Tail Swipe"), &json!(8))
    );
    press(&mut harness, "Remove ability");
    assert!(saved(&mut harness, &dir, "abilities").is_empty());
    assert!(harness.query_by_label("Play").is_none());
}

#[test]
fn a_class_takes_a_heal_curve_beside_its_level_curve() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Classes");
    retype(&mut harness, "New class", "Cleric");
    click(&mut harness, "Add class");
    press(&mut harness, "More");
    // Its curves in order: the level curve, the heal curve, then the auto-attack's.
    assert!(harness.query_by_label_contains("Heal level curve").is_some());
    harness
        .get_all_by_label("Add point")
        .nth(1)
        .unwrap()
        .scroll_to_me();
    testing::settle(&mut harness);
    harness.get_all_by_label("Add point").nth(1).unwrap().click();
    testing::settle(&mut harness);
    let class = saved(&mut harness, &dir, "classes")[0].clone();
    assert_eq!(class["healCurve"], json!([[10, 1]]));
    assert!(class.get("levelCurve").is_none(), "the level curve is its own");
}
