//! The Social window, on the social key (O): Friends, Allies, Party and Ignored in tabs, each a
//! list to pick from and what you can do with the one picked. Opening Friends or Allies asks the
//! server how they are now. What it does goes to the server as commands, as if typed. Also the
//! prompt for a party invite.

use egui::RichText;
use wanderdelve_protocol::messages::{
    AlliesFromClient, ClientMessage, CommandFromClient, FriendsFromClient, PartyFromServer,
};

use crate::phone_windows::{OnPhone, Side};
use crate::social::{self, Social, Tab};
use crate::theme;

/// What the window asked for this frame.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    /// Messages for the server.
    pub send: Vec<ClientMessage>,
    /// Someone to whisper: the log opens a whisper to them.
    pub whisper: Option<String>,
}

impl Asked {
    fn command(&mut self, line: impl Into<String>) {
        self.send.push(command(line));
    }
}

/// A command for the server, as if typed.
pub fn command(line: impl Into<String>) -> ClientMessage {
    ClientMessage::Command(CommandFromClient { line: line.into() })
}

/// The Social window's state between frames.
#[derive(Debug, Default)]
pub struct SocialWindow {
    pub open: bool,
    tab: Tab,
    /// The friend, ally or ignored name picked, or the party member picked, by id.
    picked: Option<String>,
    member: Option<i64>,
    /// The name typed to add or invite, and the note typed for the ally picked.
    name: String,
    note: String,
}

impl SocialWindow {
    /// Opens it, asking how your friends or allies are now, or closes it.
    pub fn toggle(&mut self, asked: &mut Asked) {
        self.open = !self.open;
        if self.open {
            ask_for(self.tab, asked);
        }
    }

    /// Draws it while it's open. `party` is your party, `you` your id and `now` the time in
    /// seconds since 1970.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        social: &Social,
        party: Option<&PartyFromServer>,
        you: i64,
        now: f64,
    ) -> Asked {
        let mut asked = Asked::default();
        if !self.open {
            return asked;
        }
        let mut open = true;
        egui::Window::new("Social")
            .open(&mut open)
            .default_size([420.0, 420.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for tab in Tab::ALL {
                        if ui.selectable_label(self.tab == tab, tab.name()).clicked() && self.tab != tab {
                            self.tab = tab;
                            self.picked = None;
                            self.name.clear();
                            ask_for(tab, &mut asked);
                        }
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Friends => self.friends(ui, social, now, &mut asked),
                    Tab::Allies => self.allies(ui, social, &mut asked),
                    Tab::Party => self.party(ui, party, you, &mut asked),
                    Tab::Ignored => self.ignored(ui, social, &mut asked),
                }
            });
        self.open &= open;
        asked
    }

    fn friends(&mut self, ui: &mut egui::Ui, social: &Social, now: f64, asked: &mut Asked) {
        keep_picked(&mut self.picked, social.friends.iter().map(|f| f.handle.as_str()));
        let rows: Vec<_> = social
            .friends
            .iter()
            .map(|f| {
                (
                    f.handle.clone(),
                    social::friend_where(f, now),
                    f.note.clone(),
                    f.online,
                )
            })
            .collect();
        list(
            ui,
            &rows,
            &mut self.picked,
            "You have no friends yet. Friends are players, not characters: add someone by name below, and once they add you too, you'll see whichever character they play.",
        );
        ui.horizontal(|ui| {
            count(ui, social.friends.len(), social::MAX_FRIENDS);
            if social.friends.len() < social::MAX_FRIENDS {
                self.add_by_name(ui, "Add friend", "/friend", asked);
            }
        });
        let Some(picked) = social
            .friends
            .iter()
            .find(|f| Some(&f.handle) == self.picked.as_ref())
        else {
            return;
        };
        ui.horizontal(|ui| {
            if picked.online && ui.button(format!("Whisper {}", picked.character)).clicked() {
                asked.whisper = Some(picked.character.clone());
            }
            // Parties are per world, so you invite only those in yours.
            if picked.online && picked.here && ui.button("Invite").clicked() {
                asked.command(format!("/invite {}", picked.character));
            }
            if ui.button("Remove").clicked() {
                asked.command(format!("/unfriend {}", picked.handle));
            }
        });
    }

    fn allies(&mut self, ui: &mut egui::Ui, social: &Social, asked: &mut Asked) {
        let before = self.picked.clone();
        keep_picked(&mut self.picked, social.allies.iter().map(|a| a.name.as_str()));
        let rows: Vec<_> = social
            .allies
            .iter()
            .map(|a| (a.name.clone(), social::ally_where(a), a.note.clone(), a.online))
            .collect();
        list(
            ui,
            &rows,
            &mut self.picked,
            "You have no allies yet. Add someone by name below. You'll see when they're online, in any world.",
        );
        ui.horizontal(|ui| {
            count(ui, social.allies.len(), social::MAX_ALLIES);
            if social.allies.len() < social::MAX_ALLIES {
                self.add_by_name(ui, "Add ally", "/ally", asked);
            }
        });
        let Some(picked) = social
            .allies
            .iter()
            .find(|a| Some(&a.name) == self.picked.as_ref())
        else {
            return;
        };
        if self.picked != before {
            self.note = picked.note.clone();
        }
        ui.horizontal(|ui| {
            let label = ui.label(theme::muted("Note"));
            let note = ui
                .add(
                    egui::TextEdit::singleline(&mut self.note)
                        .id_salt("social note")
                        .char_limit(100)
                        .desired_width(200.0),
                )
                .labelled_by(label.id);
            let entered = note.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("Save note").clicked() || entered) && self.note.trim() != picked.note {
                asked.command(
                    format!("/allynote {} {}", picked.name, self.note.trim())
                        .trim_end()
                        .to_string(),
                );
            }
        });
        ui.horizontal(|ui| {
            if picked.online && ui.button("Whisper").clicked() {
                asked.whisper = Some(picked.name.clone());
            }
            if picked.here && ui.button("Invite").clicked() {
                asked.command(format!("/invite {}", picked.name));
            }
            if ui.button("Remove").clicked() {
                asked.command(format!("/unally {}", picked.name));
            }
        });
    }

    fn party(&mut self, ui: &mut egui::Ui, party: Option<&PartyFromServer>, you: i64, asked: &mut Asked) {
        let party = party.filter(|p| !p.members.is_empty());
        if let Some(p) = party {
            if !p.members.iter().any(|m| Some(m.id) == self.member) {
                self.member = None;
            }
            for member in &p.members {
                let line = social::member_line(p, member, you);
                if ui
                    .selectable_label(self.member == Some(member.id), line)
                    .clicked()
                {
                    self.member = (self.member != Some(member.id)).then_some(member.id);
                }
            }
            ui.add_space(6.0);
            ui.label(theme::muted(social::loot_words(p)));
            if p.leader == you {
                loot_choice(ui, p, asked);
            }
        } else {
            ui.label(theme::muted(
                "You aren't in a party. Invite someone by name below to start one with them.",
            ));
        }
        ui.add_space(6.0);
        if social::can_invite(party, you) {
            ui.horizontal(|ui| self.add_by_name(ui, "Invite", "/invite", asked));
        } else {
            ui.label(theme::muted("Only the leader invites."));
        }
        let picked = party.and_then(|p| {
            p.members
                .iter()
                .find(|m| Some(m.id) == self.member)
                .map(|m| (p, m))
        });
        if let Some((p, member)) = picked {
            ui.horizontal(|ui| {
                for (text, line) in social::member_actions(p, member, you) {
                    if ui.button(text).clicked() {
                        asked.command(line);
                    }
                }
                if let Some((text, message)) = social::dismissal(p, member, you)
                    && ui.button(text).clicked()
                {
                    asked.send.push(message);
                }
            });
        }
    }

    fn ignored(&mut self, ui: &mut egui::Ui, social: &Social, asked: &mut Asked) {
        keep_picked(&mut self.picked, social.ignored.iter().map(String::as_str));
        let rows: Vec<_> = social
            .ignored
            .iter()
            .map(|name| (name.clone(), String::new(), String::new(), true))
            .collect();
        list(
            ui,
            &rows,
            &mut self.picked,
            "You aren't ignoring anyone. To ignore someone, type /ignore and their name.",
        );
        ui.horizontal(|ui| {
            count(ui, social.ignored.len(), social::MAX_IGNORED);
            let label = match &self.picked {
                Some(name) => format!("Unignore {name}"),
                None => "Unignore".into(),
            };
            if ui
                .add_enabled(self.picked.is_some(), egui::Button::new(label))
                .clicked()
                && let Some(name) = &self.picked
            {
                asked.command(format!("/unignore {name}"));
            }
        });
    }

    /// A name field and a button that sends `command` with the name.
    fn add_by_name(&mut self, ui: &mut egui::Ui, button: &str, command: &str, asked: &mut Asked) {
        let label = ui.label(theme::muted("Name"));
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut self.name)
                    .id_salt("social name")
                    .char_limit(40)
                    .desired_width(160.0),
            )
            .labelled_by(label.id);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button(button).clicked() || entered) && !self.name.trim().is_empty() {
            asked.command(format!("{command} {}", self.name.trim()));
            self.name.clear();
        }
    }
}

/// Asks how friends or allies are now, as their tab opens.
fn ask_for(tab: Tab, asked: &mut Asked) {
    match tab {
        Tab::Friends => asked.send.push(ClientMessage::Friends(FriendsFromClient {})),
        Tab::Allies => asked.send.push(ClientMessage::Allies(AlliesFromClient {})),
        Tab::Party | Tab::Ignored => {}
    }
}

/// Lets go of the name picked once it's gone from the list.
fn keep_picked<'a>(picked: &mut Option<String>, names: impl IntoIterator<Item = &'a str>) {
    if let Some(name) = picked.as_deref()
        && !names.into_iter().any(|n| n == name)
    {
        *picked = None;
    }
}

/// People to pick from, each a name, where they are, a note and whether they're online, dimmed
/// while offline; a click picks one and another puts them down.
fn list(
    ui: &mut egui::Ui,
    rows: &[(String, String, String, bool)],
    picked: &mut Option<String>,
    empty: &str,
) {
    if rows.is_empty() {
        ui.label(theme::muted(empty));
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("social list")
        .max_height(240.0)
        .show(ui, |ui| {
            for (name, place, note, online) in rows {
                let mut text = name.clone();
                if !place.is_empty() {
                    text += &format!(" · {place}");
                }
                if !note.is_empty() {
                    text += &format!(" · {note}");
                }
                let text = if *online {
                    RichText::new(text)
                } else {
                    RichText::new(text).color(theme::MUTED)
                };
                let on = picked.as_ref() == Some(name);
                if ui.selectable_label(on, text).clicked() {
                    *picked = (!on).then(|| name.clone());
                }
            }
        });
}

fn count(ui: &mut egui::Ui, n: usize, max: usize) {
    ui.label(theme::muted(format!("{n} of {max}")));
}

/// The leader's choice of how the party shares loot.
fn loot_choice(ui: &mut egui::Ui, party: &PartyFromServer, asked: &mut Asked) {
    let mut rule = social::rule_of(party).to_string();
    let mut threshold = social::threshold_of(party).to_string();
    ui.horizontal(|ui| {
        let name = |id: &str| {
            social::LOOT_RULES
                .iter()
                .find(|(r, _)| *r == id)
                .map_or(id.to_string(), |(_, n)| n.to_string())
        };
        egui::ComboBox::from_id_salt("loot rule")
            .selected_text(name(&rule))
            .show_ui(ui, |ui| {
                for (id, text) in social::LOOT_RULES {
                    ui.selectable_value(&mut rule, id.to_string(), text);
                }
            });
        ui.add_enabled_ui(rule == "group", |ui| {
            egui::ComboBox::from_id_salt("loot threshold")
                .selected_text(threshold.clone())
                .show_ui(ui, |ui| {
                    for q in social::QUALITIES {
                        ui.selectable_value(&mut threshold, q.to_string(), q);
                    }
                });
        });
    });
    if rule != social::rule_of(party) || threshold != social::threshold_of(party) {
        asked.command(social::loot_command(&rule, &threshold));
    }
}

/// The prompt for a party invite, at the top of the view, or on a phone next down its `column`
/// of alerts: Accept or Decline, counting down till it runs out. `now` is the scene's time in
/// seconds.
pub fn invite_prompt(
    ctx: &egui::Context,
    social: &mut Social,
    now: f64,
    column: Option<&mut f32>,
) -> Option<ClientMessage> {
    let invite = social.invite_at(now)?.clone();
    let mut answer = None;
    let area = egui::Area::new(egui::Id::unique("party invite"));
    let screen = ctx.content_rect();
    let shown = crate::phone_hud::placed(area, screen, column.as_deref(), |a| {
        a.anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
    })
    .show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.label(social::invite_line(&invite.name, invite.until - now));
            ui.horizontal(|ui| {
                if ui.button("Accept").clicked() {
                    answer = Some("/accept");
                }
                if ui.button("Decline").clicked() {
                    answer = Some("/decline");
                }
            });
        });
    });
    crate::phone_hud::took(column, shown.response.rect);
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
    let answer = answer?;
    social.invite = None;
    Some(command(answer))
}
