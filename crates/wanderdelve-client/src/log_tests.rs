use crate::log::{Log, Typed, Typing, chat_line, emote_line, read_line, type_of};

#[test]
fn lines_go_to_their_tabs_and_flash_the_ones_youre_not_on() {
    let mut log = Log::default();
    log.add("Bob says: hi", "say", "Bob");
    log.add("You hit it for 5.", "combat", "");
    log.add("Ann: lfg", "zone", "Ann");
    log.add("old", "system", "");
    assert_eq!(log.tabs[0].lines.len(), 2);
    assert_eq!(log.tabs[0].lines[1].kind, "status");
    assert_eq!(log.tabs[1].lines.len(), 1);
    assert!(!log.tabs[1].unread && log.tabs[2].unread);
    log.show(2);
    assert!(!log.tabs[2].unread);
    for k in 0..250 {
        log.add(format!("{k}"), "zone", "");
    }
    assert_eq!(log.tabs[2].lines.len(), 200);
    assert_eq!(type_of("nonsense"), "status");
}

#[test]
fn whispers_get_a_tab_each_and_quiet_ones_go() {
    let mut log = Log::default();
    log.whisper("Bob", "Ada", "psst", false, 0.0);
    log.whisper("Ada", "cy", "hello", true, 100.0);
    assert_eq!(log.reply_to, "Bob");
    let names: Vec<&str> = log.tabs.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names[5..], ["Bob", "cy"]);
    assert_eq!(log.tabs[5].lines[0].text, "Bob whispers: psst");
    assert!(log.tabs[5].unread);
    assert_eq!(log.tabs[6].lines[0].text, "To cy: hello");
    log.show(6);
    log.drop_quiet_whispers(800.0);
    assert_eq!(log.tabs.len(), 6);
    assert_eq!(log.tab().name, "cy");
}

#[test]
fn typed_lines_say_chat_pick_kinds_whisper_emote_or_command() {
    let chat = |kind: &str, text: &str, to: &str| Typing::Chat {
        kind: kind.into(),
        text: text.into(),
        to: to.into(),
    };
    assert_eq!(read_line("  ", "say", "", ""), Typing::Nothing);
    assert_eq!(read_line("hi there", "say", "", ""), chat("say", "hi there", ""));
    assert_eq!(
        read_line("hi", "whisper", "Bob", ""),
        chat("whisper", "hi", "Bob")
    );
    assert_eq!(
        read_line("/p pull now", "say", "", ""),
        chat("party", "pull now", "")
    );
    assert_eq!(read_line("/Y", "say", "", ""), Typing::SayAs("yell"));
    assert_eq!(
        read_line("/w Bob hey you", "say", "", ""),
        chat("whisper", "hey you", "Bob")
    );
    assert_eq!(
        read_line("/w Bob", "say", "", ""),
        Typing::WhisperTab("Bob".into())
    );
    assert!(matches!(read_line("/w", "say", "", ""), Typing::Error(_)));
    assert!(matches!(read_line("/r yes", "say", "", ""), Typing::Error(_)));
    assert_eq!(
        read_line("/r yes", "say", "", "Bob"),
        chat("whisper", "yes", "Bob")
    );
    assert_eq!(read_line("/smile", "say", "", ""), Typing::Emote("smile".into()));
    assert_eq!(
        read_line("/invite Bob", "say", "", ""),
        Typing::Command("/invite Bob".into())
    );
}

#[test]
fn chat_and_emotes_read_as_the_old_client_words_them() {
    assert_eq!(chat_line("say", "Bob", "hi"), "Bob says: hi");
    assert_eq!(chat_line("yell", "Bob", "hi"), "Bob yells: hi");
    assert_eq!(emote_line("Bob", "grin"), "Bob grins.");
    assert_eq!(emote_line("Bob", "wink"), "Bob makes a face.");
}

#[test]
fn up_and_down_step_through_what_you_typed() {
    let mut typed = Typed::default();
    typed.add("one");
    typed.add("two");
    typed.add("two");
    assert_eq!(typed.up("dra"), "two");
    assert_eq!(typed.up("two"), "one");
    assert_eq!(typed.up("one"), "one");
    assert_eq!(typed.down(), "two");
    assert_eq!(typed.down(), "dra");
}

#[test]
fn the_log_hears_lines_chat_emotes_and_what_you_walk_into_and_gain() {
    use wanderdelve_protocol::messages::{
        ChatFromServer, EmoteFromServer, LogFromServer, ServerMessage, XpFromServer, ZoneFromServer,
    };
    let mut log = Log::default();
    log.hear(
        &ServerMessage::Log(LogFromServer {
            kind: "error".into(),
            text: "No.".into(),
        }),
        1,
        0.0,
    );
    log.hear(
        &ServerMessage::Chat(ChatFromServer {
            kind: "say".into(),
            id: 2,
            name: "Bob".into(),
            text: "hi".into(),
            ..Default::default()
        }),
        1,
        0.0,
    );
    log.hear(
        &ServerMessage::Chat(ChatFromServer {
            kind: "whisper".into(),
            id: 2,
            name: "Bob".into(),
            text: "psst".into(),
            to: "Ada".into(),
        }),
        1,
        0.0,
    );
    log.hear(
        &ServerMessage::Emote(EmoteFromServer {
            id: 1,
            name: "Ada".into(),
            expression: "smile".into(),
            ..Default::default()
        }),
        1,
        0.0,
    );
    let zone = |zone: &str, name: &str, location: &str, location_name: &str| {
        ServerMessage::Zone(ZoneFromServer {
            zone: zone.into(),
            name: name.into(),
            location: location.into(),
            location_name: location_name.into(),
        })
    };
    log.hear(&zone("fen", "Mirefen", "", ""), 1, 0.0);
    log.hear(&zone("fen", "Mirefen", "mill", "the Old Mill"), 1, 0.0);
    log.hear(
        &ServerMessage::Xp(XpFromServer {
            gained: 40,
            bonus: 20,
            ..Default::default()
        }),
        1,
        0.0,
    );
    let texts: Vec<(&str, &str)> = log.tabs[0]
        .lines
        .iter()
        .map(|l| (l.text.as_str(), l.who.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            ("No.", ""),
            ("Bob says: hi", "Bob"),
            ("Ada smiles.", ""),
            ("You're in Mirefen now.", ""),
            ("You've come to the Old Mill.", ""),
            ("You gain 40 experience (20 rested bonus).", ""),
        ]
    );
    assert_eq!(log.tabs[5].lines[0].text, "Bob whispers: psst");
}

#[test]
fn a_line_you_type_is_said_sent_or_answered() {
    use wanderdelve_protocol::messages::{ChatFromClient, ClientMessage, CommandFromClient, EmoteFromClient};
    let mut log = Log::default();
    assert_eq!(log.hint(), "Say");
    assert_eq!(
        log.submit("/y hey", 0.0),
        Some(ClientMessage::Chat(ChatFromClient {
            kind: "yell".into(),
            text: "hey".into(),
            to: String::new(),
        }))
    );
    assert_eq!(log.hint(), "Yell");
    assert_eq!(log.submit("/s", 0.0), None);
    assert_eq!(log.hint(), "Say");
    assert_eq!(
        log.submit("/who", 0.0),
        Some(ClientMessage::Command(CommandFromClient { line: "/who".into() }))
    );
    assert_eq!(
        log.submit("/grin", 0.0),
        Some(ClientMessage::Emote(EmoteFromClient {
            expression: "grin".into()
        }))
    );
    assert_eq!(log.submit("/r hi", 0.0), None);
    assert_eq!(log.tabs[0].lines[0].kind, "error");
    assert_eq!(log.submit("/w Bob", 0.0), None);
    assert_eq!(log.hint(), "To Bob");
    assert_eq!(
        log.submit("psst", 0.0),
        Some(ClientMessage::Chat(ChatFromClient {
            kind: "whisper".into(),
            text: "psst".into(),
            to: "Bob".into(),
        }))
    );
    assert_eq!(log.typed.up(""), "psst");
}

#[test]
fn what_was_typed_reads_back_from_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("typed.txt");
    assert_eq!(Typed::read(&path), Typed::default(), "none kept yet");
    let mut typed = Typed::default();
    typed.add("/invite Bob");
    typed.add("hello");
    typed.save(&path).unwrap();
    let mut read = Typed::read(&path);
    assert_eq!(read.latest(), (2, Some("hello")));
    assert_eq!(read.up(""), "hello");
    assert_eq!(read.up(""), "/invite Bob");
}

#[test]
fn refusals_and_restart_warnings_are_logged() {
    use wanderdelve_protocol::messages::{RefusedFromServer, RestartingFromServer, ServerMessage};
    let mut log = Log::default();
    let refused = |why: &str| {
        ServerMessage::Refused(RefusedFromServer {
            ability: "smite".into(),
            why: why.into(),
        })
    };
    log.hear(&refused("you need an enemy targeted"), 1, 0.0);
    log.hear(&refused("you need an enemy targeted"), 1, 0.5);
    log.hear(&refused(""), 1, 0.6);
    let restarting = |seconds| ServerMessage::Restarting(RestartingFromServer { r#in: seconds });
    log.hear(&restarting(60), 1, 1.0);
    log.hear(&restarting(30), 1, 31.0);
    log.hear(&restarting(5), 1, 56.0);
    let lines: Vec<(&str, &str)> = log.tabs[0]
        .lines
        .iter()
        .map(|l| (l.text.as_str(), l.kind))
        .collect();
    assert_eq!(
        lines,
        [
            ("You need an enemy targeted.", "error"),
            ("The server restarts in 1 minute.", "status"),
            ("The server restarts in 30 seconds.", "status"),
        ],
        "a refusal pressed again isn't said twice, and the last seconds count down elsewhere"
    );
    assert_eq!(crate::log::refused_line("where to?"), "Where to?");
}

#[test]
fn the_chat_filter_masks_what_others_say_and_filter_turns_it_off() {
    use wanderdelve_protocol::messages::{ChatFromServer, ServerMessage};
    let said = |log: &mut Log, id: i64| {
        log.hear(
            &ServerMessage::Chat(ChatFromServer {
                kind: "say".into(),
                id,
                name: "Bob".into(),
                text: "sh1t happens, what the hell".into(),
                ..Default::default()
            }),
            1,
            0.0,
        );
        log.tabs[0].lines.back().unwrap().text.clone()
    };
    let mut log = Log::default();
    assert_eq!(said(&mut log, 2), "Bob says: s*** happens, what the hell");
    assert_eq!(
        said(&mut log, 1),
        "Bob says: sh1t happens, what the hell",
        "yours isn't"
    );
    assert_eq!(log.submit("/filter", 0.0), None);
    assert_eq!(
        log.tabs[0].lines.back().unwrap().text,
        "The chat filter is on. Use /filter on or /filter off."
    );
    assert_eq!(log.filter_set, None);
    log.submit("/filter OFF", 0.0);
    assert_eq!((log.filter, log.filter_set), (false, Some(false)));
    assert_eq!(said(&mut log, 2), "Bob says: sh1t happens, what the hell");
    log.submit("/filter maybe", 0.0);
    assert_eq!(
        log.tabs[0].lines.back().unwrap().text,
        "Use /filter on or /filter off."
    );
    assert!(!log.filter);
}

#[test]
fn bug_and_problem_ask_for_a_report_and_send_nothing() {
    let mut log = Log::default();
    assert_eq!(log.submit("/bug the door is stuck", 0.0), None);
    assert_eq!(log.report.take().as_deref(), Some("the door is stuck"));
    assert_eq!(log.submit("/Problem", 0.0), None);
    assert_eq!(
        log.report.take().as_deref(),
        Some(""),
        "alone, it opens the window"
    );
}

#[test]
fn the_tabs_are_a_ring_that_steps_toward_unread_ones() {
    let mut log = Log::default();
    let n = log.tabs.len();
    log.step(-1);
    assert_eq!(log.open, n - 1, "back from the first is the last");
    log.step(1);
    assert_eq!(log.open, 0);
    assert_eq!(log.unread_toward(), (false, false));
    log.add("Ann: lfg", "zone", "Ann");
    assert_eq!(log.unread_toward(), (false, true), "zone's two ahead, three back");
    log.show(4);
    assert_eq!(
        log.unread_toward(),
        (true, false),
        "two back, three ahead round the ring"
    );
}
