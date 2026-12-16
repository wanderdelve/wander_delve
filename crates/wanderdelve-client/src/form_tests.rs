use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::form::{self, Field, Obj};

/// A spell, the shape the form's tested on.
fn spell() -> Vec<Field> {
    vec![
        form::text("name"),
        form::whole("castTime").label("cast s").min(0.0),
        form::check("facing").label("must face").default(true),
        form::select("school", form::opts(&["fire", "frost"])).none("none"),
        form::multi("dispels", form::opts(&["magic", "curse"])),
        form::amount("amount", None),
        form::list(
            "effects",
            "effect",
            || {
                vec![
                    form::select("type", form::opts(&["damage", "heal"])),
                    form::number("radius").show(|e| e.get("type") == Some(&json!("heal"))),
                ]
            },
            |_| Some(json!({"type": "damage"}).as_object().unwrap().clone()),
        ),
        form::group("channel", || vec![form::number("ticks")]).collapsed(),
        form::words("tags").adv("notes"),
    ]
}

type State = (Obj, usize);

fn opened(value: Value) -> Harness<'static, State> {
    let state = (value.as_object().unwrap().clone(), 0);
    Harness::builder()
        .with_size(egui::vec2(800.0, 1200.0))
        .build_ui_state(
            |ui, (value, changes): &mut State| {
                crate::theme::install(ui.ctx());
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if form::draw(ui, egui::Id::unique("spell"), &spell(), value) {
                        *changes += 1;
                    }
                });
            },
            state,
        )
}

fn retype(harness: &mut Harness<'_, State>, label: &str, text: &str) {
    harness.get_by_label(label).scroll_to_me();
    harness.run();
    harness.get_by_label(label).click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    if text.is_empty() {
        harness.key_press(egui::Key::Backspace);
    } else {
        harness.get_by_label(label).type_text(text);
    }
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
}

fn click(harness: &mut Harness<'_, State>, label: &str) {
    harness.get_by_label(label).scroll_to_me();
    harness.run();
    harness.get_by_label(label).click();
    harness.run();
}

#[test]
fn a_form_sets_each_kind_of_field_and_takes_a_key_away_once_it_is_left_empty() {
    let mut harness = opened(json!({"name": "Bolt"}));
    retype(&mut harness, "Name", "Fire Bolt");
    retype(&mut harness, "Cast s", "2.4");
    click(&mut harness, "Must face");
    click(&mut harness, "School");
    click(&mut harness, "fire");
    click(&mut harness, "curse");
    retype(&mut harness, "min", "10");
    retype(&mut harness, "max", "20");
    let (value, changes) = harness.state().clone();
    assert_eq!(
        Value::Object(value),
        json!({
            "name": "Fire Bolt",
            "castTime": 2,
            "facing": false,
            "school": "fire",
            "dispels": ["curse"],
            "amount": [10, 20],
        })
    );
    assert_eq!(changes, 7, "a change for each field set");

    retype(&mut harness, "max", "10");
    assert_eq!(
        harness.state().0["amount"],
        json!(10),
        "the same min and max is one number"
    );
    click(&mut harness, "Must face");
    retype(&mut harness, "Cast s", "");
    click(&mut harness, "School");
    click(&mut harness, "none");
    let value = &harness.state().0;
    for gone in ["facing", "castTime", "school"] {
        assert!(!value.contains_key(gone), "{gone} is taken away: {value:?}");
    }
}

#[test]
fn a_list_adds_entries_shows_a_field_by_what_the_entry_holds_and_removes_them() {
    let mut harness = opened(json!({"name": "Bolt"}));
    click(&mut harness, "Add effect");
    assert_eq!(harness.state().0["effects"], json!([{"type": "damage"}]));
    assert!(
        harness.query_by_label("Radius").is_none(),
        "a damage has no radius"
    );
    click(&mut harness, "Type");
    click(&mut harness, "heal");
    retype(&mut harness, "Radius", "8");
    assert_eq!(
        harness.state().0["effects"],
        json!([{"type": "heal", "radius": 8}])
    );

    click(&mut harness, "Channel");
    retype(&mut harness, "Ticks", "3");
    assert_eq!(harness.state().0["channel"], json!({"ticks": 3}));
    click(&mut harness, "More");
    retype(&mut harness, "Tags", "fire, ranged");
    assert_eq!(harness.state().0["tags"], json!(["fire", "ranged"]));

    click(&mut harness, "Remove effect");
    assert!(
        !harness.state().0.contains_key("effects"),
        "an empty list is left out"
    );
}

#[test]
fn an_amount_reads_and_writes_its_shortest_form() {
    let parts = form::read_amount(Some(&json!({"base": [3, 5], "attackPower": 0.2})));
    assert_eq!(
        Value::Object(parts.clone()),
        json!({"min": 3, "max": 5, "attackPower": 0.2})
    );
    assert_eq!(
        form::write_amount(&parts),
        json!({"base": [3, 5], "attackPower": 0.2})
    );
    let only = form::read_amount(Some(&json!(7)));
    assert_eq!(form::write_amount(&only), json!(7));
    assert_eq!(form::write_amount(&Obj::new()), Value::Null);
}

#[test]
fn a_field_shows_as_its_label_or_its_key_in_words() {
    assert_eq!(form::text("castWhileMoving").shown_as(), "Cast while moving");
    assert_eq!(form::text("gcd").label("GCD s").shown_as(), "GCD s");
}

#[test]
fn pairs_edit_an_object_a_row_at_a_time_each_new_row_taking_a_free_key() {
    let fields = vec![form::pairs(
        "weights",
        "status",
        "status",
        form::opts(&["burn", "chill"]),
        form::number("counts").label("this many"),
    )];
    let state = (json!({"weights": {"burn": 2}}).as_object().unwrap().clone(), 0);
    let mut harness = Harness::builder().build_ui_state(
        move |ui, (value, changes): &mut State| {
            crate::theme::install(ui.ctx());
            if form::draw(ui, egui::Id::unique("pairs"), &fields, value) {
                *changes += 1;
            }
        },
        state,
    );
    click(&mut harness, "Add status");
    assert_eq!(harness.state().0["weights"], json!({"burn": 2, "chill": 1}));
}

#[test]
fn a_list_shows_what_it_holds_that_is_not_among_its_options_to_take_off() {
    let mut harness = opened(json!({"dispels": ["hex", "curse"]}));
    harness.get_by_label("hex (missing) ×").click();
    harness.run();
    assert_eq!(harness.state().0["dispels"], json!(["curse"]));
    assert!(harness.query_by_label_contains("missing").is_none());
}

#[test]
fn a_number_typed_is_one_a_record_can_keep() {
    assert_eq!(super::form::number_in(" 1.5 "), Some(1.5));
    for text in ["", "ten", "nan", "inf", "-infinity"] {
        assert_eq!(super::form::number_in(text), None, "{text}");
    }
}
