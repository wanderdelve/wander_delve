use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{Character, ClientMessage, ShownStatus};
use wanderdelve_rules::combat::{Build, Class, RESTING_ID};

use crate::hud::Book;
use crate::scene::Scene;
use crate::talents_view::{State, TalentsWindow, left_note, rows, spec_state};

/// A class of two specializations and two tiers, the second's first talent needing the first's.
fn class() -> Class {
    serde_json::from_value(serde_json::json!({
        "id": "knight",
        "name": "Knight",
        "specializations": [
            {"id": "guard", "name": "Guard", "description": "Stands in front."},
            {"id": "blade", "name": "Blade", "description": "Hits hard."}
        ],
        "talents": {
            "15": [
                {"id": "both", "name": "Both", "description": "For anyone.", "grants": [{"status": "tboth"}]},
                {"id": "guardonly", "name": "Guard Only", "grants": [{"status": "tguard", "spec": "guard"}],
                    "specializations": {"guard": "Blocks more."}},
                {"id": "gift", "name": "Gift", "grants": [{"ability": "gifted"}]}
            ],
            "20": [
                {"id": "after", "name": "After", "requires": "both", "grants": [{"status": "tafter"}]},
                {"id": "free", "name": "Free", "grants": [{"status": "tfree"}]}
            ]
        }
    }))
    .unwrap()
}

fn build(spec: &str, talents: &[(&str, &str)]) -> Build {
    Build {
        specialization: spec.into(),
        talents: talents
            .iter()
            .map(|(t, p)| (t.to_string(), p.to_string()))
            .collect(),
    }
}

fn scene(level: i64, build: Build, resting: bool) -> Scene {
    let statuses = resting
        .then(|| ShownStatus {
            status: RESTING_ID.into(),
            ..Default::default()
        })
        .into_iter()
        .collect();
    let mut scene = Scene::default();
    scene.you = Some(Character {
        id: 1,
        class: "knight".into(),
        level,
        statuses,
        ..Default::default()
    });
    scene.build = build;
    scene
}

fn states(class: &Class, level: i64, b: &Build, resting: bool) -> Vec<Vec<(String, State)>> {
    rows(class, level, b, resting)
        .into_iter()
        .map(|r| {
            r.tiles
                .into_iter()
                .map(|t| (t.talent.id.clone(), t.state))
                .collect()
        })
        .collect()
}

fn s(id: &str, state: State) -> (String, State) {
    (id.into(), state)
}

#[test]
fn each_talent_shows_whether_its_yours_to_pick_needs_one_above_or_waits_for_a_level_or_a_rest() {
    let class = class();
    let b = build("guard", &[("15", "gift")]);
    assert_eq!(
        states(&class, 17, &b, true),
        [
            vec![
                s("both", State::Open),
                s("guardonly", State::Open),
                s("gift", State::Picked)
            ],
            vec![s("after", State::Locked), s("free", State::Locked)],
        ]
    );
    assert_eq!(
        states(&class, 20, &b, false),
        [
            vec![
                s("both", State::Rest),
                s("guardonly", State::Rest),
                s("gift", State::Picked)
            ],
            vec![s("after", State::Needs), s("free", State::Open)],
        ],
        "out of a rest area, a choice made stays"
    );
    let none = states(&class, 20, &build("", &[]), true);
    assert_eq!(
        none[0],
        [s("both", State::Open), s("gift", State::Open)],
        "no Guard Only"
    );
    assert_eq!(spec_state(&b, 20, "guard", false), State::Picked);
    assert_eq!(spec_state(&b, 20, "blade", false), State::Rest);
    assert_eq!(spec_state(&b, 20, "blade", true), State::Open);
    assert_eq!(spec_state(&build("", &[]), 9, "blade", true), State::Locked);
    assert_eq!(
        spec_state(&build("", &[]), 10, "blade", false),
        State::Open,
        "not made yet"
    );
}

#[test]
fn the_note_counts_the_choices_left_to_make() {
    let book = Book::of(&[Arc::new(class())]);
    assert_eq!(left_note(&scene(9, build("", &[]), false), &book), None);
    assert_eq!(
        left_note(&scene(10, build("", &[]), false), &book).as_deref(),
        Some("1 choice to make in Talents")
    );
    assert_eq!(
        left_note(&scene(20, build("guard", &[]), false), &book).as_deref(),
        Some("2 choices to make in Talents")
    );
    let all = build("guard", &[("15", "both"), ("20", "after")]);
    assert_eq!(left_note(&scene(20, all, false), &book), None);
}

fn tile<'a>(h: &'a Harness<'static, State2>, name: &'a str) -> egui_kittest::Node<'a> {
    h.get_by_role_and_label(egui::accesskit::Role::Button, name)
}

type State2 = (TalentsWindow, Scene, Book, Vec<ClientMessage>);

fn harness(scene: Scene) -> Harness<'static, State2> {
    let book = Book::of(&[Arc::new(class())]);
    let mut window = TalentsWindow::default();
    window.open = true;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(700.0, 600.0))
        .build_ui_state(
            |ui, (window, scene, book, sent): &mut State2| {
                crate::theme::install(ui.ctx());
                sent.extend(window.show(ui.ctx(), scene, book));
            },
            (window, scene, book, Vec::new()),
        );
    harness.run();
    harness
}

#[test]
fn picking_a_talent_asks_for_the_build_it_makes_and_others_cant_be_picked() {
    let mut h = harness(scene(20, build("guard", &[("15", "both")]), false));
    assert!(h.query_by_label_contains("Out of a rest area").is_some());
    assert!(!tile(&h, "After").accesskit_node().is_disabled());
    assert!(
        tile(&h, "Gift").accesskit_node().is_disabled(),
        "it would change Both"
    );
    assert!(tile(&h, "Blade").accesskit_node().is_disabled());
    tile(&h, "Gift").click();
    h.run();
    assert!(h.state().3.is_empty());
    tile(&h, "After").hover();
    h.run();
    assert!(h.query_by_label("For anyone.").is_none());
    assert!(h.query_by_label("Needs Both above it.").is_some());
    tile(&h, "After").click();
    h.run();
    let sent = &h.state().3;
    let Some(ClientMessage::Build(m)) = sent.last() else {
        panic!("{sent:?}");
    };
    assert_eq!(m.specialization, "guard");
    assert_eq!(m.talents, build("", &[("15", "both"), ("20", "after")]).talents);
}

#[test]
fn a_specialization_is_picked_from_its_card() {
    let mut h = harness(scene(10, build("", &[]), false));
    assert!(
        h.query_by_label_contains("Out of a rest area").is_none(),
        "nothing's made"
    );
    tile(&h, "Blade").hover();
    h.run();
    assert!(h.query_by_label("Hits hard.").is_some());
    tile(&h, "Blade").click();
    h.run();
    assert!(
        matches!(h.state().3.last(), Some(ClientMessage::Build(m)) if m.specialization == "blade"),
        "{:?}",
        h.state().3
    );
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_talents() {
    let book = Book::of(&[Arc::new(class())]);
    let mut window = TalentsWindow::default();
    window.open = true;
    let scene = scene(17, build("guard", &[("15", "both")]), false);
    let mut h = Harness::builder()
        .with_size(egui::vec2(700.0, 600.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            window.show(ui.ctx(), &scene, &book);
        });
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Guard Only")
        .hover();
    h.run();
    let path = crate::testing::pictures_dir().join("talents.png");
    h.render().unwrap().save(path).unwrap();
}
