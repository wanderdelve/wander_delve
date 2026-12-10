//! The Mail window, open while your mail is: an inbox of your letters, newest first, and a letter
//! to write. Opening a letter marks it read and shows what's on it, to take one thing at a time or
//! all at once; one that asks to be paid for its items, cash on delivery, is paid first. A letter
//! can be sent back, unless an NPC sent it, and deleted once it's empty. A letter you write takes
//! copper and up to 12 items from your bags, with postage for each, and with items it can
//! ask its copper on delivery instead. Also the Check mail prompt
//! while you stand at a mailbox.

use egui::RichText;
use wanderdelve_protocol::messages::{
    ClientMessage, CloseMailFromClient, MailLetter, MailLetterFromClient, SendMailFromClient,
    TakeMailFromClient, UseObjectFromClient,
};

use crate::items::Inventory;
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
    /// The bag slots of the items on it, in order.
    items: Vec<String>,
    /// Whether its copper is asked of the recipient on delivery, rather than sent.
    cod: bool,
}

/// The most items a letter takes.
pub const MOST_ITEMS: usize = 12;

/// The Mail window's state between frames.
#[derive(Debug, Default)]
pub struct MailWindow {
    tab: Tab,
    /// The letter open, by id.
    reading: Option<i64>,
    draft: Draft,
}

impl MailWindow {
    /// Whether you're writing a letter, so a bag's item can go on it.
    pub fn writing(&self, mail: &Mail) -> bool {
        mail.open && self.tab == Tab::Send
    }

    /// Puts the item at bag slot `place` on the letter you're writing, if there's room and it
    /// isn't on it already.
    pub fn attach(&mut self, place: &str) {
        let items = &mut self.draft.items;
        if place.starts_with("bag:") && !items.iter().any(|p| p == place) && items.len() < MOST_ITEMS {
            items.push(place.into());
        }
        self.tab = Tab::Send;
    }

    /// Draws it while your mail's open, giving what to send the server. `now` is the time in
    /// seconds since 1970, and `inventory` what you carry, to put on a letter.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        mail: &mut Mail,
        inventory: &Inventory,
        now: f64,
    ) -> Vec<ClientMessage> {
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
                    Tab::Send => self.write(ui, inventory, &mut send),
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

    fn write(&mut self, ui: &mut egui::Ui, inventory: &Inventory, send: &mut Vec<ClientMessage>) {
        let d = &mut self.draft;
        // An item that's left its slot is off the letter.
        d.items.retain(|place| inventory.at(place).is_some());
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
        // Asking copper on delivery needs items to pay for.
        if d.items.is_empty() {
            d.cod = false;
        }
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.cod, false, "Send copper");
            ui.add_enabled_ui(!d.items.is_empty(), |ui| {
                ui.radio_value(&mut d.cod, true, "Ask on delivery")
                    .on_hover_text("The recipient pays this to take the items.")
                    .on_disabled_hover_text("Put items on the letter to ask for copper on delivery.");
            });
        });
        ui.horizontal(|ui| {
            field(ui, "Gold", &mut d.gold, "mail gold", 50.0);
            field(ui, "Silver", &mut d.silver, "mail silver", 40.0);
            field(ui, "Copper", &mut d.copper, "mail copper", 40.0);
        });
        self.items(ui, inventory);
        let d = &mut self.draft;
        ui.label(theme::muted(format!(
            "Postage: {}",
            mail::coin_words(mail::postage_for(d.items.len()))
        )));
        let ready = !d.to.trim().is_empty();
        let copper = mail::copper_of(&d.gold, &d.silver, &d.copper);
        if ui.add_enabled(ready, egui::Button::new("Send")).clicked() {
            send.push(ClientMessage::SendMail(SendMailFromClient {
                to: d.to.trim().into(),
                subject: d.subject.trim().into(),
                body: d.body.trim().into(),
                gold: if d.cod { 0 } else { copper },
                cod: if d.cod { copper } else { 0 },
                items: d.items.clone(),
                ..Default::default()
            }));
        }
    }
}

impl MailWindow {
    /// The items on the letter, each taken off by a click, and a place to drop more from your
    /// bags.
    fn items(&mut self, ui: &mut egui::Ui, inventory: &Inventory) {
        let items = &mut self.draft.items;
        let hint = if items.is_empty() {
            "Drag items here from your bags, or pick one there and Attach it."
        } else {
            "Click an item to take it off."
        };
        let frame = egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_min_width(400.0);
            ui.label(theme::muted(format!("Items ({}/{MOST_ITEMS})", items.len())));
            ui.horizontal_wrapped(|ui| {
                let mut off = None;
                for (k, place) in items.iter().enumerate() {
                    let Some(item) = inventory.at(place) else {
                        continue;
                    };
                    let name = if item.count > 1 {
                        format!("{} ×{}", item.name, item.count)
                    } else {
                        item.name.clone()
                    };
                    let color = crate::items::quality_color(&item.quality);
                    if ui.button(RichText::new(name).color(color)).clicked() {
                        off = Some(k);
                    }
                }
                if let Some(k) = off {
                    items.remove(k);
                }
            });
            ui.label(theme::muted(hint));
        });
        if let Some(place) = frame.response.dnd_release_payload::<String>() {
            self.attach(&place);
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
        let name = if item.count > 1 {
            format!("Take {} ×{}", item.name, item.count)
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

/// A note over the menu's button in the bottom right of `screen` while `unread` letters wait.
pub fn unread_note(ctx: &egui::Context, screen: egui::Rect, unread: i64) {
    let text = match unread {
        ..=0 => return,
        1 => "1 unread letter".to_string(),
        n => format!("{n} unread letters"),
    };
    egui::Area::new(egui::Id::unique("unread mail"))
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(screen.right_bottom() + egui::vec2(-12.0, -48.0))
        .interactable(false)
        .show(ctx, |ui| {
            ui.label(theme::muted(text));
        });
}
