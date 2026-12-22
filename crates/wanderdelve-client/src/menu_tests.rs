//! The play menu, logging off and Escape.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    CancelLogOffFromClient, ClientMessage, LogOffFromClient, LogOffStoppedFromServer, LoggedOffFromServer,
    LoggingOffFromServer, ServerMessage,
};

use crate::menu::{Escape, Menu, escape, seconds_left};

#[test]
fn escape_does_the_first_thing_that_applies() {
    assert_eq!(escape(true, true, true, true), Escape::Nothing);
    assert_eq!(escape(false, true, true, true), Escape::Stay);
    assert_eq!(escape(false, false, true, true), Escape::Close);
    assert_eq!(escape(false, false, false, true), Escape::Untarget);
    assert_eq!(escape(false, false, false, false), Escape::Menu);
}

#[test]
fn logging_off_counts_down_till_its_stopped_or_done() {
    let mut m = Menu::default();
    m.hear(
        &ServerMessage::LoggingOff(LoggingOffFromServer { seconds: 20.0 }),
        100.0,
    );
    assert_eq!(m.logging_off, Some(120.0));
    assert_eq!(seconds_left(120.0 - 100.5), 20);
    assert_eq!(seconds_left(-1.0), 0);
    m.hear(
        &ServerMessage::LogOffStopped(LogOffStoppedFromServer::default()),
        101.0,
    );
    assert_eq!(m.logging_off, None);
    assert!(!m.leave);
    m.hear(&ServerMessage::LoggedOff(LoggedOffFromServer {}), 102.0);
    assert!(m.leave);
}

type Shown = (Menu, Vec<ClientMessage>);

fn harness(menu: Menu) -> Harness<'static, Shown> {
    harness_on(menu, false)
}

fn harness_on(menu: Menu, phone: bool) -> Harness<'static, Shown> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            move |ui, (menu, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                let screen = ui.ctx().content_rect();
                sent.extend(menu.show(
                    ui.ctx(),
                    screen,
                    100.0,
                    phone,
                    |action| {
                        if action == "quests" {
                            "L".into()
                        } else {
                            String::new()
                        }
                    },
                    |ui| {
                        ui.label("Play's own");
                    },
                    Some(|ui: &mut egui::Ui| {
                        ui.label("Open to the network");
                    }),
                ));
            },
            (menu, Vec::new()),
        );
    h.run();
    h
}

#[test]
fn the_menu_runs_an_entry_as_its_key_and_logs_off() {
    let mut h = harness(Menu::default());
    h.get_by_label("Menu").click();
    h.run();
    assert!(h.query_by_label("Quest log").is_none(), "it's under Journey");
    h.get_by_label("Journey").click();
    h.run();
    h.get_by_label("L");
    h.get_by_label("Quest log").click();
    h.run();
    assert_eq!(h.state_mut().0.take_picked(), vec!["quests"]);
    assert!(!h.state().0.open, "it closes as one's picked");
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label("Play's own");
    assert_eq!(h.state().0.group, 1, "it shows the group last picked");
    h.get_by_label("Multiplayer").click();
    h.run();
    h.get_by_label("Open to the network");
    h.get_by_label("Log off").click();
    h.run();
    assert_eq!(h.state().1, vec![ClientMessage::LogOff(LogOffFromClient {})]);
}

#[test]
fn the_countdown_stays_or_leaves_now() {
    let mut menu = Menu::default();
    menu.hear(
        &ServerMessage::LoggingOff(LoggingOffFromServer { seconds: 20.0 }),
        90.0,
    );
    let mut h = harness(menu);
    h.get_by_label("Logging off in 10");
    h.get_by_label("Stay").click();
    h.run();
    assert_eq!(
        h.state().1,
        vec![ClientMessage::CancelLogOff(CancelLogOffFromClient {})]
    );
    h.get_by_label("Leave now").click();
    h.run();
    assert!(h.state().0.leave);
}

#[test]
fn a_character_with_no_class_picks_one_from_a_window() {
    let classes = vec!["Knight".to_string(), "Cleric".to_string()];
    let mut h = Harness::builder().build_ui_state(
        |ui, (classes, picked): &mut (Vec<String>, Option<String>)| {
            crate::theme::install(ui.ctx());
            if let Some(class) = crate::menu::pick_a_class(ui.ctx(), classes) {
                *picked = Some(class);
            }
        },
        (classes, None),
    );
    h.run();
    h.get_by_label("Pick a class");
    h.get_by_label("Cleric").click();
    h.run();
    assert_eq!(h.state().1.as_deref(), Some("Cleric"));

    // With a class, there's nothing to pick.
    h.state_mut().0.clear();
    h.run();
    assert!(h.query_by_label("Pick a class").is_none());
}

/// The open menu in a window `size` across and down, with as much beside its entries as play adds
/// while its server's open to the LAN.
fn open_in(size: [f32; 2]) -> Harness<'static> {
    let mut menu = Menu::default();
    menu.open = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let screen = ui.ctx().content_rect();
            menu.show(
                ui.ctx(),
                screen,
                0.0,
                false,
                |_| "Shift+K".into(),
                |ui| {
                    for k in 0..12 {
                        let _ = ui.button(format!("More {k}"));
                    }
                },
                None::<fn(&mut egui::Ui)>,
            );
        });
    h.run();
    h
}

#[test]
fn the_menu_fits_its_window_and_log_off_always_shows() {
    for size in [[1280.0, 720.0], [1000.0, 600.0], [700.0, 300.0]] {
        let h = open_in(size);
        let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        for label in [
            "Log off",
            "Leave now",
            "Character",
            "Journey",
            "Report a problem…",
        ] {
            let rect = h.get_by_label(label).rect();
            assert!(whole.contains_rect(rect), "{label} at {rect:?} in {size:?}");
        }
    }
    // The groups are left of their entries, and play's own under them, scrolling past.
    let h = open_in([1000.0, 600.0]);
    assert!(h.get_by_label("Character").rect().left() > h.get_by_label("Journey").rect().right());
    assert!(h.get_by_label("More 0").rect().top() > h.get_by_label("Report a problem…").rect().bottom());
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_play_menu() {
    for (size, name) in [
        ([1280.0, 720.0], "play-menu.png"),
        ([700.0, 300.0], "play-menu-short.png"),
    ] {
        let mut menu = Menu::default();
        menu.open = true;
        let mut audio = crate::options::Options::default().audio;
        let mut h = Harness::builder()
            .with_size(egui::vec2(size[0], size[1]))
            .wgpu()
            .build_ui(move |ui| {
                crate::theme::install(ui.ctx());
                let screen = ui.ctx().content_rect();
                menu.show(
                    ui.ctx(),
                    screen,
                    0.0,
                    false,
                    |_| "K".into(),
                    |ui| {
                        let _ = ui.button("Walk to a click: on");
                        ui.separator();
                        for (label, volume, muted) in audio.each() {
                            ui.horizontal(|ui| {
                                let label = ui.add_sized([64.0, 18.0], egui::Label::new(label));
                                crate::volume_view::volume(ui, label.id, volume, muted, 110.0);
                            });
                        }
                    },
                    None::<fn(&mut egui::Ui)>,
                );
            });
        h.run();
        h.render()
            .unwrap()
            .save(crate::testing::pictures_dir().join(name))
            .unwrap();
    }
}
#[test]
fn the_menu_stays_put_once_it_shows() {
    let mut h = harness(Menu::default());
    h.get_by_label("Menu").click();
    h.run_steps(2);
    let first = h.get_by_label("Character").rect();
    h.run();
    assert_eq!(
        h.get_by_label("Character").rect(),
        first,
        "or a click lands on another entry"
    );
}

#[test]
fn a_phone_s_menu_opens_from_over_shift_as_a_grid_a_tap_outside_shutting_it() {
    let mut h = harness_on(Menu::default(), true);
    let button = h.get_by_label("menu").rect();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0));
    let layout = crate::touch::Layout::on(screen, 1.0);
    assert_eq!(button.center().x, layout.shift.x, "it's over shift");
    assert_eq!((button.left(), button.bottom()), (195.0, 712.0));
    h.get_by_label("menu").click();
    h.run();
    assert!(h.query_by_label("Quests").is_none(), "it's under Journey");
    h.get_by_label("Journey").click();
    h.run();
    assert!(
        h.query_by_label("You").is_none(),
        "its entries take the groups' place"
    );
    h.get_by_label("‹ Back").click();
    h.run();
    h.get_by_label("Journey").click();
    h.run();
    h.get_by_label("Quests").click();
    h.run();
    assert_eq!(h.state_mut().0.take_picked(), vec!["quests"]);
    assert!(!h.state().0.open, "an entry shuts it");
    assert_eq!(h.state().0.phone_group, None, "it opens on the groups again");
    h.get_by_label("menu").click();
    h.run();
    h.get_by_label("Play's own");
    assert!(
        h.query_by_label("Bags").is_none(),
        "bags are on the utility register"
    );
    // A tap outside, on the dimmed world, shuts it.
    h.get_by_label("menu").click();
    h.run();
    h.get_by_label("menu").click();
    h.run();
    assert!(h.state().0.open);
    let at = egui::pos2(500.0, 20.0);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run();
    }
    assert!(!h.state().0.open);
    h.get_by_label("menu").click();
    h.run();
    h.get_by_label("Log off").click();
    h.run();
    assert!(matches!(h.state().1.last(), Some(ClientMessage::LogOff(_))));
}

#[test]
fn a_phone_s_menu_stays_on_its_screen_and_scrolls() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(851.0, 393.0))
        .build_ui_state(
            |ui, (menu, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                crate::phone_windows::set(ui.ctx(), true);
                let screen = ui.ctx().content_rect();
                let more = |ui: &mut egui::Ui| {
                    for k in 0..12 {
                        ui.add(egui::Button::new(format!("Setting {k}")).min_size(egui::vec2(200.0, 40.0)));
                    }
                };
                sent.extend(menu.show(
                    ui.ctx(),
                    screen,
                    100.0,
                    true,
                    |_| String::new(),
                    more,
                    None::<fn(&mut egui::Ui)>,
                ));
            },
            (Menu::default(), Vec::new()),
        );
    h.run();
    h.get_by_label("menu").click();
    h.run();
    let screen = h.ctx.content_rect();
    let groups = crate::menu::PHONE_GROUPS.iter().map(|g| g.name);
    let acts = crate::menu::PHONE_ACTS.iter().map(|(label, _)| *label);
    for label in groups.chain(acts).chain(["Log off", "Leave now"]) {
        let rect = h.get_by_label(label).rect();
        assert!(screen.contains_rect(rect), "{label} is at {rect:?}");
    }
    let last = |h: &Harness<'_, Shown>| h.get_by_label("Setting 11").rect();
    assert!(!screen.contains_rect(last(&h)), "there's more to scroll to");
    h.get_by_label("Setting 11").scroll_to_me();
    h.run();
    assert!(screen.contains_rect(last(&h)), "it's at {:?}", last(&h));
}

#[test]
fn holding_a_phone_s_button_shows_the_tracker_till_it_s_let_go() {
    let mut h = harness_on(Menu::default(), true);
    let at = h.get_by_label("menu").rect().center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.event(egui::Event::PointerMoved(at));
    h.event(press(true));
    // Well past the longest press that still counts as a tap.
    for _ in 0..12 {
        h.step();
        h.event(egui::Event::PointerMoved(at));
    }
    h.step();
    assert!(h.state().0.tracker, "it still shows while held");
    h.event(press(false));
    h.run();
    assert!(!h.state().0.tracker);
    assert!(!h.state().0.open, "a hold doesn't open the menu");
}

#[test]
fn a_finger_held_on_a_phone_s_button_shows_the_tracker_till_it_lifts() {
    let mut h = harness_on(Menu::default(), true);
    let at = h.get_by_label("menu").rect().center();
    // As a phone gives a touch: the touch, and the pointer egui makes of it.
    let touch = |phase| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(7),
        phase,
        pos: at,
        force: None,
    };
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.event(touch(egui::TouchPhase::Start));
    h.event(egui::Event::PointerMoved(at));
    h.event(press(true));
    // Well past a long touch, which egui takes for a context menu's.
    for _ in 0..12 {
        h.step();
    }
    assert!(h.state().0.tracker, "it still shows while held");
    h.event(touch(egui::TouchPhase::End));
    h.event(press(false));
    h.event(egui::Event::PointerGone);
    h.run();
    assert!(!h.state().0.tracker);
    assert!(!h.state().0.open, "a hold doesn't open the menu");
}

#[test]
fn a_window_open_over_a_phone_s_button_covers_it() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (menu, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                let screen = ui.ctx().content_rect();
                sent.extend(menu.show(
                    ui.ctx(),
                    screen,
                    100.0,
                    true,
                    |_| String::new(),
                    |_| {},
                    None::<fn(&mut egui::Ui)>,
                ));
                egui::Window::new("Bags")
                    .fixed_pos(egui::pos2(0.0, 500.0))
                    .fixed_size(egui::vec2(400.0, 280.0))
                    .show(ui.ctx(), |ui| {
                        ui.label("bags");
                        ui.allocate_space(egui::vec2(380.0, 260.0));
                    });
            },
            (Menu::default(), Vec::new()),
        );
    h.run();
    let at = h.get_by_label("menu").rect().center();
    let top = h.ctx.layer_id_at(at).map(|l| l.order);
    assert_eq!(top, Some(egui::Order::Middle), "the window's over it");
}
