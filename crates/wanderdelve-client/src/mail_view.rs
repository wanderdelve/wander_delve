//! The Mail window, open while your mail is: an inbox of your letters, newest first, and a letter
//! to write. Opening a letter marks it read and shows what's on it, to take one thing at a time or
//! all at once; one that asks to be paid for its items, cash on delivery, is paid first. A letter
//! can be sent back, unless an NPC sent it, and deleted once it's empty. Also the Check mail
//! prompt while you stand at a mailbox.

use egui::RichText;
use wanderdelve_protocol::messages::{
    ClientMessage, CloseMailFromClient, MailLetter, MailLetterFromClient, SendMailFromClient,
    TakeMailFromClient, UseObjectFromClient,
};

use crate::mail::{self, Mail};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Inbox,
    Send,
}

/// A letter being written.
#[derive(Debug, Default)]
struct Draft {
    to: String,
    subject: String,
    body: String,
    gold: String,
    silver: String,
    copper: String,
}

/// The Mail window's state between frames.
#[derive(Debug, Default)]
pub struct MailWindow {
    tab: Tab,
    /// The letter open, by id.
    reading: Option<i64>,
    draft: Draft,
}

impl MailWindow {
    /// Draws it while your mail's open, giving what to send the server. `now` is the time in
    /// seconds since 1970.
    pub fn show(&mut self, ctx: &egui::Context, mail: &mut Mail, now: f64) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if mail.sent {
            mail.sent = false;
            self.draft = Draft::default();
        }
        if !mail.open {
            self.reading = None;
            return send;
        }
        if !mail.letters.iter().any(|l| Some(l.id) == self.reading) {
            self.reading = None;
        }
        let mut open = true;
        egui::Window::new("Mail")
            .open(&mut open)
            .default_size([460.0, 440.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, name) in [(Tab::Inbox, "Inbox"), (Tab::Send, "Write")] {
                        if ui.selectable_label(self.tab == tab, name).clicked() {
                            self.tab = tab;
                        }
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Inbox => self.inbox(ui, mail, now, &mut send),
                    Tab::Send => self.write(ui, &mut send),
                }
            });
        if !open {
            send.push(ClientMessage::CloseMail(CloseMailFromClient {}));
        }
        send
    }

    fn inbox(&mut self, ui: &mut egui::Ui, mail: &Mail, now: f64, send: &mut Vec<ClientMessage>) {
        if mail.letters.is_empty() {
            ui.label(theme::muted("You have no mail."));
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("letters")
            .max_height(180.0)
            .show(ui, |ui| {
                for letter in &mail.letters {
                    let mut line = format!("{} · {}", letter.from, letter.subject);
                    let has = mail::letter_has(letter);
                    if !has.is_empty() {
                        line += &format!(" · {has}");
                    }
                    if letter.returned {
                        line += " · returned";
                    }
                    let text = if letter.read {
                        RichText::new(line).color(theme::MUTED)
                    } else {
                        RichText::new(line).strong()
                    };
                    let on = self.reading == Some(letter.id);
                    if ui.selectable_label(on, text).clicked() {
                        self.reading = (!on).then_some(letter.id);
                        if !on && !letter.read {
                            send.push(letter_do(letter.id, "read"));
                        }
                    }
                }
            });
        let Some(letter) = mail.letters.iter().find(|l| Some(l.id) == self.reading) else {
            return;
        };
        ui.separator();
        read(ui, letter, now, send);
    }

    fn write(&mut self, ui: &mut egui::Ui, send: &mut Vec<ClientMessage>) {
        let d = &mut self.draft;
        field(ui, "To", &mut d.to, "mail to", 200.0);
        field(ui, "Subject", &mut d.subject, "mail subject", 300.0);
        let label = ui.label(theme::muted("Letter"));
        ui.add(
            egui::TextEdit::multiline(&mut d.body)
                .id_salt("mail body")
                .desired_rows(5)
                .desired_width(400.0),
        )
        .labelled_by(label.id);
        ui.horizontal(|ui| {
            field(ui, "Gold", &mut d.gold, "mail gold", 50.0);
            field(ui, "Silver", &mut d.silver, "mail silver", 40.0);
            field(ui, "Copper", &mut d.copper, "mail copper", 40.0);
        });
        ui.label(theme::muted(format!(
            "Postage: {}",
            mail::coin_words(mail::postage_for(0))
        )));
        let ready = !d.to.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Send")).clicked() {
            send.push(ClientMessage::SendMail(SendMailFromClient {
                to: d.to.trim().into(),
                subject: d.subject.trim().into(),
                body: d.body.trim().into(),
                gold: mail::copper_of(&d.gold, &d.silver, &d.copper),
                ..Default::default()
            }));
        }
    }
}

/// A letter open: what it says, what's on it to take, and what you can do with it.
fn read(ui: &mut egui::Ui, letter: &MailLetter, now: f64, send: &mut Vec<ClientMessage>) {
    ui.label(RichText::new(&letter.subject).strong());
    ui.label(theme::muted(format!("From {}", letter.from)));
    if let Some(left) = mail::expires_in(&letter.expires_at, now) {
        let when = if letter.returned {
            format!("Deleted in {left}")
        } else {
            format!("Goes back in {left}")
        };
        ui.label(theme::muted(when));
    }
    if !letter.body.is_empty() {
        ui.add_space(4.0);
        ui.label(&letter.body);
    }
    ui.add_space(6.0);
    let unpaid = letter.cod > 0;
    if unpaid
        && ui
            .button(format!("Pay {}", mail::coin_words(letter.cod)))
            .clicked()
    {
        send.push(letter_do(letter.id, "pay"));
    }
    if letter.gold > 0
        && ui
            .button(format!("Take {}", mail::coin_words(letter.gold)))
            .clicked()
    {
        send.push(take(letter.id, "gold"));
    }
    for item in &letter.items {
        let name = if item.stack > 1 {
            format!("Take {} ×{}", item.name, item.stack)
        } else {
            format!("Take {}", item.name)
        };
        if ui.add_enabled(!unpaid, egui::Button::new(name)).clicked() {
            send.push(take(letter.id, &item.at));
        }
    }
    ui.horizontal(|ui| {
        if !mail::is_empty(letter) && ui.add_enabled(!unpaid, egui::Button::new("Take all")).clicked() {
            send.push(take(letter.id, "all"));
        }
        if !letter.from_npc && !letter.returned && ui.button("Return").clicked() {
            send.push(letter_do(letter.id, "return"));
        }
        if ui
            .add_enabled(mail::is_empty(letter), egui::Button::new("Delete"))
            .clicked()
        {
            send.push(letter_do(letter.id, "delete"));
        }
    });
}

/// A labelled one-line field.
fn field(ui: &mut egui::Ui, label: &str, text: &mut String, id: &str, width: f32) {
    ui.horizontal(|ui| {
        let label = ui.label(theme::muted(label));
        ui.add(egui::TextEdit::singleline(text).id_salt(id).desired_width(width))
            .labelled_by(label.id);
    });
}

fn letter_do(id: i64, what: &str) -> ClientMessage {
    ClientMessage::MailLetter(MailLetterFromClient {
        id,
        r#do: what.into(),
        ..Default::default()
    })
}

fn take(id: i64, what: &str) -> ClientMessage {
    ClientMessage::TakeMail(TakeMailFromClient {
        id,
        take: what.into(),
        ..Default::default()
    })
}

/// While you stand at a mailbox with your mail shut, a Check mail button over the view, saying
/// how many letters you haven't read. `at` is where you are.
pub fn check_mail(ctx: &egui::Context, mail: &Mail, at: [f64; 3]) -> Option<ClientMessage> {
    if mail.open {
        return None;
    }
    let mailbox = mail.mailbox_near(at)?;
    let mut asked = None;
    egui::Area::new(egui::Id::unique("check mail"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 150.0])
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let label = match mail.unread {
                    0 => "Check mail".to_string(),
                    1 => "Check mail (1 unread)".to_string(),
                    n => format!("Check mail ({n} unread)"),
                };
                if ui.button(label).clicked() {
                    asked = Some(ClientMessage::UseObject(UseObjectFromClient {
                        key: mailbox.key.clone(),
                    }));
                }
            });
        });
    asked
}
