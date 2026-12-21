use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::log::Log;
use crate::log_view::place;

#[test]
fn the_log_sits_beside_the_bars_or_over_them_when_theres_no_room() {
    let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
    assert_eq!(place(view, 400.0, 700.0), (12.0, 784.0, 380.0));
    assert_eq!(place(view, 1000.0, 700.0), (12.0, 784.0, 440.0));
    assert_eq!(place(view, 200.0, 700.0), (12.0, 692.0, 220.0));
}

#[test]
fn clicking_a_tab_shows_its_lines_and_reads_them() {
    let mut log = Log::default();
    log.add("Bob says: hi", "say", "Bob");
    log.add("Ann: lfg", "zone", "Ann");
    let mut harness = Harness::new_ui_state(
        |ui, log: &mut Log| {
            crate::theme::install(ui.ctx());
            crate::log_view::show(ui, log, &mut Default::default(), 300.0, 0.0);
        },
        log,
    );
    harness.run();
    assert!(harness.query_by_label("Bob says: hi").is_some());
    assert!(harness.query_by_label("Zone •").is_some());
    harness.get_by_label("Zone •").click();
    harness.run();
    assert!(harness.query_by_label("Ann: lfg").is_some());
    assert!(harness.query_by_label("Bob says: hi").is_none());
    assert!(!harness.state().tabs[2].unread);
}

type Typed = (Log, Vec<wanderdelve_protocol::messages::ClientMessage>);

fn typing_harness() -> Harness<'static, Typed> {
    Harness::new_ui_state(
        |ui, (log, sent): &mut Typed| {
            crate::theme::install(ui.ctx());
            crate::log_view::open_on_keys(ui.ctx(), log);
            sent.extend(crate::log_view::show(
                ui,
                log,
                &mut Default::default(),
                300.0,
                0.0,
            ));
        },
        (Log::default(), Vec::new()),
    )
}

#[test]
fn enter_opens_the_box_and_a_line_typed_in_it_is_said() {
    use wanderdelve_protocol::messages::{ChatFromClient, ClientMessage};
    let mut harness = typing_harness();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.state().0.typing.is_some());
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .type_text("hello there");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let (log, sent) = harness.state();
    assert!(log.typing.is_none());
    assert_eq!(
        sent,
        &vec![ClientMessage::Chat(ChatFromClient {
            kind: "say".into(),
            text: "hello there".into(),
            to: String::new(),
        })]
    );
}

#[test]
fn a_slash_opens_the_box_with_it_and_escape_closes_it() {
    let mut harness = typing_harness();
    harness.run();
    harness.key_press(egui::Key::Slash);
    harness.run();
    assert_eq!(harness.state().0.typing.as_deref(), Some("/"));
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.state().0.typing.is_none());
    assert!(harness.state().1.is_empty());
}

#[test]
fn a_right_click_on_a_line_someone_said_asks_what_to_do_with_them() {
    use wanderdelve_protocol::messages::{ClientMessage, CommandFromClient};
    let mut harness = typing_harness();
    harness.state_mut().0.add("Bob says: hi", "say", "Bob");
    harness.state_mut().0.add("You're in Mirefen now.", "status", "");
    harness.run();
    // A line no one said has no menu.
    harness.get_by_label("You're in Mirefen now.").click_secondary();
    harness.run();
    assert!(harness.query_by_label("Ignore").is_none());
    harness.get_by_label("Bob says: hi").click_secondary();
    harness.run();
    harness.get_by_label("Invite to party").click();
    harness.run();
    assert_eq!(
        harness.state().1,
        [ClientMessage::Command(CommandFromClient {
            line: "/invite Bob".into()
        })]
    );
    harness.get_by_label("Bob says: hi").click_secondary();
    harness.run();
    harness.get_by_label("Inspect").click();
    harness.run();
    assert_eq!(
        harness.state().1[1],
        ClientMessage::Command(CommandFromClient {
            line: "/inspect Bob".into()
        })
    );
    harness.get_by_label("Bob says: hi").click_secondary();
    harness.run();
    harness.get_by_label("Whisper").click();
    harness.run();
    let log = &harness.state().0;
    assert_eq!(log.tabs[log.open].name, "Bob");
    assert!(log.typing.is_some(), "ready to type to them");
}

#[test]
fn the_log_keeps_the_size_you_set_within_the_view() {
    use crate::log_view::sized;
    use crate::options::LogLook;
    let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 600.0));
    assert_eq!(sized(&LogLook::default(), 300.0, view), (300.0, 140.0, 13.0));
    let set = LogLook {
        size: Some([500.0, 200.0]),
        text_px: Some(16.0),
    };
    assert_eq!(sized(&set, 300.0, view), (500.0, 200.0, 16.0));
    let huge = LogLook {
        size: Some([5000.0, 5000.0]),
        text_px: Some(99.0),
    };
    assert_eq!(sized(&huge, 300.0, view), (976.0, 480.0, 20.0));
}

#[test]
fn the_logs_text_grows_and_its_grip_resizes_it() {
    type Looked = (Log, crate::options::LogLook);
    let mut harness = Harness::new_ui_state(
        |ui, (log, look): &mut Looked| {
            crate::theme::install(ui.ctx());
            crate::log_view::show(ui, log, look, 300.0, 0.0);
        },
        (Log::default(), Default::default()),
    );
    harness.run();
    harness.get_by_label("A+").click();
    harness.run();
    assert_eq!(harness.state().1.text_px, Some(14.0));
    let grip = harness.get_by_label("Resize log").rect().center();
    let to = grip + egui::vec2(40.0, -30.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    harness.event(egui::Event::PointerMoved(grip));
    harness.run();
    harness.event(button(grip, true));
    harness.run();
    for step in 1..=4 {
        harness.event(egui::Event::PointerMoved(grip + (to - grip) * step as f32 / 4.0));
        harness.run();
    }
    harness.event(button(to, false));
    harness.run();
    assert_eq!(harness.state().1.size, Some([340.0, 170.0]));
}

fn phone_harness() -> Harness<'static, Typed> {
    Harness::new_ui_state(
        |ui, (log, sent): &mut Typed| {
            crate::theme::install(ui.ctx());
            sent.extend(crate::log_view::show_on(
                ui,
                log,
                &mut Default::default(),
                600.0,
                0.0,
                true,
            ));
        },
        (Log::default(), Vec::new()),
    )
}

#[test]
fn on_a_phone_the_box_stays_open_after_a_line_is_said() {
    let mut harness = phone_harness();
    harness.state_mut().0.typing = Some(String::new());
    harness.state_mut().0.focus_box = true;
    harness.run();
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .type_text("hello");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let (log, sent) = harness.state();
    assert_eq!(sent.len(), 1);
    assert_eq!(log.typing.as_deref(), Some(""));
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .type_text("again");
    harness.run();
    assert_eq!(
        harness.state().0.typing.as_deref(),
        Some("again"),
        "it kept the keyboard"
    );
}

#[test]
fn on_a_phone_arrows_step_round_the_tabs() {
    let mut harness = phone_harness();
    harness.run();
    harness.get_by_label("Log");
    assert!(
        harness.query_by_label("Combat").is_none(),
        "only the open tab's named"
    );
    harness.get_by_label("›").click();
    harness.run();
    assert_eq!(harness.state().0.open, 1);
    harness.get_by_label("‹").click();
    harness.run();
    harness.get_by_label("‹").click();
    harness.run();
    assert_eq!(harness.state().0.open, harness.state().0.tabs.len() - 1);
}

#[test]
fn on_a_phone_close_beside_the_box_puts_chat_away() {
    let mut harness = phone_harness();
    harness.state_mut().0.typing = Some("half a line".into());
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    let (log, sent) = harness.state();
    assert!(sent.is_empty());
    assert_eq!(log.typing, None);
    assert!(log.put_away);
}
