use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{
    ClientMessage, MailFromServer, MailLetter, Mailbox, MailboxesFromServer, NewMailFromServer,
    ServerMessage, ShownItem,
};

use crate::mail::{Mail, coin_words, copper_of, expires_in, letter_has, postage_for};
use crate::mail_view::{MailWindow, check_mail};

fn letter(id: i64) -> MailLetter {
    MailLetter {
        id,
        from: "Ada".into(),
        subject: "Spare cloth".into(),
        body: "For your bags.".into(),
        gold: 150,
        items: vec![ShownItem {
            at: "mail:0".into(),
            name: "Linen Cloth".into(),
            count: 3,
            ..Default::default()
        }],
        expires_at: "1970-01-03T01:00:00Z".into(),
        ..Default::default()
    }
}

fn open_with(letters: Vec<MailLetter>) -> Mail {
    let mut mail = Mail::default();
    mail.hear(&ServerMessage::Mail(MailFromServer {
        open: true,
        letters,
        sent: false,
    }));
    mail
}

#[test]
fn copper_reads_as_gold_silver_and_copper() {
    assert_eq!(coin_words(12_345), "1g 23s 45c");
    assert_eq!(coin_words(10_005), "1g 5c");
    assert_eq!(coin_words(0), "0c");
    assert_eq!(copper_of("1", "2", "3"), 10_203);
    assert_eq!(copper_of("", "x", "-4"), 0);
    assert_eq!(postage_for(0), 30);
    assert_eq!(postage_for(3), 90);
}

#[test]
fn a_letter_says_what_it_has_and_how_long_it_has_left() {
    let mut l = letter(1);
    assert_eq!(letter_has(&l), "1s 50c, 1 item");
    l.cod = 500;
    l.gold = 0;
    assert_eq!(letter_has(&l), "COD 5s, 1 item");
    assert_eq!(expires_in(&l.expires_at, 0.0).unwrap(), "2 days");
    assert_eq!(expires_in(&l.expires_at, 86_400.0).unwrap(), "1 day");
    assert_eq!(expires_in(&l.expires_at, 172_000.0).unwrap(), "1 hour");
    assert_eq!(expires_in(&l.expires_at, 200_000.0).unwrap(), "under an hour");
}

#[test]
fn a_mailbox_is_in_reach_within_15_feet_and_another_continents_are_forgotten() {
    let mut mail = Mail::default();
    mail.hear(&ServerMessage::Mailboxes(MailboxesFromServer {
        mailboxes: vec![Mailbox {
            key: "mailbox:0".into(),
            at: [100.0, 100.0],
        }],
    }));
    mail.hear(&ServerMessage::NewMail(NewMailFromServer { unread: 2 }));
    assert_eq!(mail.unread, 2);
    assert!(mail.mailbox_near([110.0, 5.0, 110.0]).is_some());
    assert!(mail.mailbox_near([112.0, 5.0, 112.0]).is_none());
    mail.hear(&ServerMessage::Welcome(Default::default()));
    assert!(mail.mailboxes.is_empty());
}

type Shown = (Mail, MailWindow, Vec<ClientMessage>, crate::items::Inventory);

fn harness(mail: Mail) -> Harness<'static, Shown> {
    let mut harness = Harness::new_ui_state(
        |ui, (mail, window, sent, inventory): &mut Shown| {
            let ctx = &ui.ctx().clone();
            crate::theme::install(ctx);
            sent.extend(window.show(ctx, mail, inventory, 0.0));
            sent.extend(check_mail(ctx, mail, [100.0, 5.0, 100.0]));
        },
        (mail, MailWindow::default(), Vec::new(), Default::default()),
    );
    harness.run();
    harness
}

fn sent(harness: &mut Harness<'static, Shown>) -> Vec<serde_json::Value> {
    std::mem::take(&mut harness.state_mut().2)
        .iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect()
}

#[test]
fn opening_a_letter_reads_it_and_what_is_on_it_is_taken() {
    let mut harness = harness(open_with(vec![letter(7)]));
    harness.get_by_label_contains("Ada · Spare cloth").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "mailLetter", "id": 7, "do": "read"})]
    );
    assert!(harness.query_by_label("Goes back in 2 days").is_some());
    assert!(harness.query_by_label("For your bags.").is_some());
    // It isn't empty, so it can't be deleted yet.
    assert!(harness.get_by_label("Delete").accesskit_node().is_disabled());

    for (button, take) in [
        ("Take 1s 50c", "gold"),
        ("Take Linen Cloth ×3", "mail:0"),
        ("Take all", "all"),
    ] {
        harness.get_by_label(button).click();
        harness.run();
        assert_eq!(
            sent(&mut harness),
            [serde_json::json!({"type": "takeMail", "id": 7, "take": take})]
        );
    }
    harness.get_by_label("Return").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "mailLetter", "id": 7, "do": "return"})]
    );
}

#[test]
fn a_letter_asking_cash_on_delivery_is_paid_before_its_items_are_taken() {
    let mut cod = letter(7);
    cod.gold = 0;
    cod.cod = 500;
    cod.read = true;
    cod.from_npc = true;
    let mut harness = harness(open_with(vec![cod]));
    harness.get_by_label_contains("Ada · Spare cloth").click();
    harness.run();
    assert!(sent(&mut harness).is_empty(), "already read");
    assert!(
        harness
            .get_by_label("Take Linen Cloth ×3")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness.query_by_label("Return").is_none(),
        "an NPC's can't go back"
    );
    harness.get_by_label("Pay 5s").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "mailLetter", "id": 7, "do": "pay"})]
    );
}

#[test]
fn a_letter_is_written_and_sent_with_copper_and_cleared_once_it_goes() {
    let mut harness = harness(open_with(Vec::new()));
    assert!(harness.query_by_label("You have no mail.").is_some());
    harness.get_by_label("Write").click();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Send")
            .accesskit_node()
            .is_disabled()
    );
    for (field, text) in [("To", "Bob"), ("Subject", "Hi"), ("Silver", "2")] {
        harness.get_by_label(field).focus();
        harness.get_by_label(field).type_text(text);
        harness.run();
    }
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Send")
        .click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [
            serde_json::json!({"type": "sendMail", "to": "Bob", "subject": "Hi", "body": "", "gold": 200, "items": []})
        ]
    );

    harness.state_mut().0.hear(&ServerMessage::Mail(MailFromServer {
        open: true,
        letters: Vec::new(),
        sent: true,
    }));
    harness.run();
    assert_eq!(
        harness
            .get_by_label("To")
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        ""
    );
}

fn carrying(items: &[(&str, &str, i64)]) -> ServerMessage {
    ServerMessage::Inventory(wanderdelve_protocol::messages::InventoryFromServer {
        items: items
            .iter()
            .map(|(at, name, count)| ShownItem {
                at: (*at).into(),
                name: (*name).into(),
                count: *count,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    })
}

#[test]
fn a_letter_carries_items_from_your_bags_with_postage_for_each() {
    let mut harness = harness(open_with(Vec::new()));
    harness.state_mut().3.hear(&carrying(&[
        ("bag:0", "Linen Cloth", 5),
        ("bag:1", "Copper Ring", 1),
        ("bag:2", "Old Hat", 1),
    ]));
    assert!(!harness.state().1.writing(&harness.state().0));
    for place in ["bag:0", "bag:1", "bag:2", "bag:1", "head"] {
        harness.state_mut().1.attach(place);
    }
    harness.run();
    assert!(
        harness.state().1.writing(&harness.state().0),
        "attaching opens the letter"
    );
    assert!(
        harness.query_by_label("Items (3/12)").is_some(),
        "once each, from bags only"
    );
    assert!(harness.query_by_label("Postage: 90c").is_some());
    harness.get_by_label("Copper Ring").click();
    harness.run();
    assert!(harness.query_by_label("Postage: 60c").is_some());
    // An item that leaves your bags leaves the letter.
    harness
        .state_mut()
        .3
        .hear(&carrying(&[("bag:0", "Linen Cloth", 5)]));
    harness.run();
    assert!(harness.query_by_label("Items (1/12)").is_some());
    harness.get_by_label("To").focus();
    harness.get_by_label("To").type_text("Bob");
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Send")
        .click();
    harness.run();
    assert_eq!(sent(&mut harness)[0]["items"], serde_json::json!(["bag:0"]));
}

#[test]
fn a_letter_with_items_can_ask_its_copper_on_delivery() {
    let mut harness = harness(open_with(Vec::new()));
    harness.get_by_label("Write").click();
    harness.run();
    assert!(
        harness
            .get_by_label("Ask on delivery")
            .accesskit_node()
            .is_disabled()
    );
    harness
        .state_mut()
        .3
        .hear(&carrying(&[("bag:0", "Linen Cloth", 5)]));
    harness.state_mut().1.attach("bag:0");
    harness.run();
    harness.get_by_label("Ask on delivery").click();
    harness.run();
    for (field, text) in [("To", "Bob"), ("Silver", "3")] {
        harness.get_by_label(field).focus();
        harness.get_by_label(field).type_text(text);
        harness.run();
    }
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Send")
        .click();
    harness.run();
    let sent = sent(&mut harness);
    assert_eq!(
        (&sent[0]["gold"], &sent[0]["cod"]),
        (&serde_json::json!(0), &serde_json::json!(300))
    );
    // Taking the items off sends the copper instead.
    harness.get_by_label("Linen Cloth ×5").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Send")
        .click();
    harness.run();
    let sent = self::sent(&mut harness);
    assert_eq!(sent[0]["gold"], serde_json::json!(300));
    assert!(sent[0].get("cod").is_none_or(|c| c == 0));
}

#[test]
fn a_letter_takes_twelve_items_at_most() {
    let mut window = MailWindow::default();
    for k in 0..14 {
        window.attach(&format!("bag:{k}"));
    }
    let mut harness = harness(open_with(Vec::new()));
    let items: Vec<(String, String, i64)> = (0..14)
        .map(|k| (format!("bag:{k}"), format!("Stone {k}"), 1))
        .collect();
    let items: Vec<(&str, &str, i64)> = items
        .iter()
        .map(|(a, n, c)| (a.as_str(), n.as_str(), *c))
        .collect();
    harness.state_mut().3.hear(&carrying(&items));
    harness.state_mut().1 = window;
    harness.run();
    assert!(harness.query_by_label("Items (12/12)").is_some());
    assert!(harness.query_by_label("Stone 12").is_none());
}

#[test]
fn at_a_mailbox_check_mail_opens_it_and_closing_the_window_shuts_it() {
    let mut mail = Mail::default();
    mail.hear(&ServerMessage::Mailboxes(MailboxesFromServer {
        mailboxes: vec![Mailbox {
            key: "mailbox:0".into(),
            at: [104.0, 100.0],
        }],
    }));
    mail.unread = 1;
    let mut harness = harness(mail);
    harness.get_by_label("Check mail (1 unread)").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "useObject", "key": "mailbox:0"})]
    );

    harness.state_mut().0.hear(&ServerMessage::Mail(MailFromServer {
        open: true,
        letters: Vec::new(),
        sent: false,
    }));
    harness.run();
    assert!(
        harness.query_by_label_contains("Check mail").is_none(),
        "it's open"
    );
    harness.get_by_label("Close window").click();
    harness.run();
    assert_eq!(sent(&mut harness), [serde_json::json!({"type": "closeMail"})]);
}

#[test]
fn unread_letters_show_as_a_note_by_the_menu() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let mut h = Harness::builder().build_ui_state(
        |ui, unread: &mut i64| {
            crate::theme::install(ui.ctx());
            let screen = ui.ctx().content_rect();
            crate::mail_view::unread_note(ui.ctx(), screen, *unread);
        },
        0,
    );
    h.run();
    assert!(h.query_by_label_contains("unread").is_none());
    *h.state_mut() = 1;
    h.run();
    h.get_by_label("1 unread letter");
    *h.state_mut() = 3;
    h.run();
    h.get_by_label("3 unread letters");
}
