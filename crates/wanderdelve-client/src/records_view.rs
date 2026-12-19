//! The Achievements window (Y), with this character's, the account's or recent achievements and
//! the title you pick; the Secrets found window it opens; the Reputation window (U), a bar for
//! each faction you've met, to set at war, inactive or watched; the toast as you earn an
//! achievement; and the notice as the server's about to restart.

use egui::{Color32, RichText};
use wanderdelve_protocol::messages::{
    AchievementsFromClient, ClientMessage, FoundSecretsFromClient, KeepStandingFromClient, ShownStanding,
    TitleFromClient,
};

use crate::phone_windows::{OnPhone, Side};
use crate::records::{self, Records};
use crate::theme;

const VIEWS: [(&str, &str); 3] = [
    ("character", "Character"),
    ("account", "Account"),
    ("recent", "Recent"),
];

/// The windows' state between frames.
#[derive(Debug, Default)]
pub struct RecordWindows {
    pub achievements_open: bool,
    pub reputation_open: bool,
    pub secrets_open: bool,
    /// The view asked for, and the faction picked in the Reputation window.
    view: String,
    picked: Option<String>,
}

fn ask(view: &str) -> ClientMessage {
    ClientMessage::Achievements(AchievementsFromClient { view: view.into() })
}

impl RecordWindows {
    /// Opens or closes the Achievements window, asking for this character's as it opens.
    pub fn toggle_achievements(&mut self) -> Vec<ClientMessage> {
        self.achievements_open = !self.achievements_open;
        if !self.achievements_open {
            return Vec::new();
        }
        self.view = "character".into();
        vec![ask("character")]
    }

    /// Draws the windows that are open, giving what to send.
    pub fn show(&mut self, ctx: &egui::Context, records: &Records) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if self.achievements_open {
            let mut open = true;
            egui::Window::new("Achievements")
                .open(&mut open)
                .default_size([460.0, 480.0])
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| self.achievements(ui, records, &mut send));
            self.achievements_open = open;
        }
        if self.secrets_open {
            let mut open = true;
            egui::Window::new("Secrets found")
                .open(&mut open)
                .default_size([380.0, 400.0])
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| secrets(ui, records));
            self.secrets_open = open;
        }
        if self.reputation_open {
            let mut open = true;
            egui::Window::new("Reputation")
                .open(&mut open)
                .default_size([400.0, 440.0])
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| self.reputation(ui, &records.standings, &mut send));
            self.reputation_open = open;
        }
        send
    }

    fn achievements(&mut self, ui: &mut egui::Ui, records: &Records, send: &mut Vec<ClientMessage>) {
        ui.horizontal(|ui| {
            for (view, label) in VIEWS {
                if ui.selectable_label(self.view == view, label).clicked() && self.view != view {
                    self.view = view.into();
                    send.push(ask(view));
                }
            }
            if ui.button("Secrets found").clicked() {
                self.secrets_open = true;
                send.push(ClientMessage::FoundSecrets(FoundSecretsFromClient {}));
            }
        });
        let Some(got) = records.achievements.as_ref().filter(|a| a.view == self.view) else {
            ui.label(theme::muted("Asking…"));
            return;
        };
        if got.view == "character" {
            let titles = records::titles(&got.achievements);
            if !titles.is_empty() {
                let chosen = titles
                    .iter()
                    .find(|(id, _)| *id == got.title)
                    .map_or("None", |(_, t)| t.as_str());
                egui::ComboBox::from_label("Title")
                    .selected_text(chosen)
                    .show_ui(ui, |ui| {
                        let mut pick = |id: &str, title: &str| {
                            if ui.selectable_label(got.title == id, title).clicked() && got.title != id {
                                send.push(ClientMessage::Title(TitleFromClient {
                                    achievement: id.into(),
                                }));
                            }
                        };
                        pick("", "None");
                        for (id, title) in &titles {
                            pick(id, title);
                        }
                    });
            }
        }
        ui.separator();
        if got.achievements.is_empty() {
            ui.label(theme::muted(if got.view == "recent" {
                "No achievements earned yet."
            } else {
                "This world has no achievements."
            }));
            return;
        }
        let account = got.view == "account";
        egui::ScrollArea::vertical().show(ui, |ui| {
            if got.view == "recent" {
                for a in &got.achievements {
                    row(ui, a, true);
                }
                return;
            }
            for (category, earned, list) in records::categories(&got.achievements) {
                egui::CollapsingHeader::new(format!("{category} ({earned} / {})", list.len()))
                    .id_salt(("achievements", category.as_str()))
                    .default_open(true)
                    .show(ui, |ui| {
                        for a in list {
                            row(ui, a, account);
                        }
                    });
            }
        });
    }

    fn reputation(&mut self, ui: &mut egui::Ui, standings: &[ShownStanding], send: &mut Vec<ClientMessage>) {
        if standings.is_empty() {
            ui.label(theme::muted("You haven't met any factions yet."));
            return;
        }
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            for (heading, list) in records::grouped(standings) {
                egui::CollapsingHeader::new(&heading)
                    .id_salt(("reputation", heading.as_str()))
                    .default_open(heading != "Inactive")
                    .show(ui, |ui| {
                        for s in list {
                            let (_, into, of) = records::progress_of(s.points);
                            let picked = self.picked.as_ref() == Some(&s.id);
                            ui.horizontal(|ui| {
                                if ui.selectable_label(picked, &s.name).clicked() {
                                    self.picked = Some(s.id.clone());
                                }
                                ui.add(
                                    egui::ProgressBar::new(into as f32 / of.max(1) as f32)
                                        .fill(records::standing_color(&s.standing))
                                        .text(records::bar_words(s.points))
                                        .desired_width(200.0),
                                );
                            });
                        }
                    });
            }
        });
        let Some(s) = standings.iter().find(|s| Some(&s.id) == self.picked.as_ref()) else {
            return;
        };
        ui.separator();
        ui.label(RichText::new(&s.name).strong());
        if !s.text.is_empty() {
            ui.label(&s.text);
        }
        let mut keep = |ui: &mut egui::Ui, flag: &str, label: &str, on: bool, enabled: bool| {
            let mut now = on;
            if ui
                .add_enabled(enabled, egui::Checkbox::new(&mut now, label))
                .changed()
            {
                send.push(ClientMessage::KeepStanding(KeepStandingFromClient {
                    faction: s.id.clone(),
                    flag: flag.into(),
                    on: now,
                }));
            }
        };
        // At Hostile or worse you're always at war.
        let hostile = matches!(s.standing.as_str(), "hated" | "hostile");
        keep(ui, "atWar", "At war", s.at_war, !s.peaceful && !hostile);
        keep(ui, "inactive", "Inactive", s.inactive, true);
        keep(ui, "watched", "Show as experience bar", s.watched, true);
    }
}

fn row(ui: &mut egui::Ui, a: &wanderdelve_protocol::messages::ShownAchievement, account: bool) {
    let earned = !a.earned_at.is_empty();
    let color = if earned { theme::ACCENT } else { theme::TEXT };
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(280.0);
            ui.label(RichText::new(&a.name).strong().color(color));
            if !a.text.is_empty() {
                ui.label(theme::muted(&a.text));
            }
            if !a.title.is_empty() {
                ui.label(theme::muted(format!("Title: {}", a.title)));
            }
        });
        ui.label(records::progress_words(a, account));
    });
    ui.add_space(4.0);
}

fn secrets(ui: &mut egui::Ui, records: &Records) {
    let Some(found) = &records.found else {
        ui.label(theme::muted("Asking…"));
        return;
    };
    if found.zones.is_empty() {
        ui.label(theme::muted("You haven't found any secrets yet."));
        return;
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for z in &found.zones {
            let name = if z.zone.is_empty() { "Elsewhere" } else { &z.zone };
            let heading = if z.of > 0 {
                format!("{name}: found {} of {}", z.found, z.of)
            } else {
                name.to_string()
            };
            ui.label(RichText::new(&heading).strong().color(theme::ACCENT));
            for s in &z.secrets {
                let label = if s.name.is_empty() {
                    crate::records::kind_words(&s.kind)
                } else {
                    s.name.clone()
                };
                ui.label(RichText::new(label).strong());
                for item in &s.items {
                    let words = if item.count > 1 {
                        format!("  {} ×{}", item.name, item.count)
                    } else {
                        format!("  {}", item.name)
                    };
                    ui.label(RichText::new(words).color(crate::items::quality_color(&item.quality)));
                }
                if let Some(text) = &s.readable {
                    egui::CollapsingHeader::new("Read it")
                        .id_salt(("secret text", s.secret.as_str()))
                        .show(ui, |ui| ui.label(&text.text));
                }
            }
            ui.add_space(6.0);
        }
    });
}

/// The toast for the achievement just earned, near the top of `screen`, or on a phone next down
/// its `column` of alerts.
pub fn toast(
    ctx: &egui::Context,
    screen: egui::Rect,
    records: &mut Records,
    now: f64,
    column: Option<&mut f32>,
) {
    let Some(t) = records.toast_at(now).cloned() else {
        return;
    };
    let area = egui::Area::new(egui::Id::unique("achievement toast")).interactable(false);
    let shown = crate::phone_hud::placed(area, screen, column.as_deref(), |a| {
        a.fixed_pos(screen.center_top() + egui::vec2(-160.0, 70.0))
    })
    .show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(320.0);
            ui.vertical_centered(|ui| {
                ui.label(theme::muted("Achievement earned"));
                ui.label(RichText::new(&t.name).strong().color(theme::ACCENT).size(16.0));
                if !t.text.is_empty() {
                    ui.label(&t.text);
                }
            });
        });
    });
    crate::phone_hud::took(column, shown.response.rect);
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}

/// The notice that the server's about to restart, at the top of `screen`, or on a phone next
/// down its `column` of alerts.
pub fn restart_notice(
    ctx: &egui::Context,
    screen: egui::Rect,
    records: &Records,
    now: f64,
    column: Option<&mut f32>,
) {
    let Some(seconds) = records.restarts_in(now) else {
        return;
    };
    notice(
        ctx,
        screen,
        ("restart notice", 36.0),
        &records::restart_words(seconds),
        column,
    );
}

/// Why you can't do what you just tried, such as go into a shut portal, near the top of `screen`,
/// or on a phone next down its `column` of alerts.
pub fn alert(ctx: &egui::Context, screen: egui::Rect, words: &str, column: Option<&mut f32>) {
    notice(ctx, screen, ("alert", 84.0), words, column);
}

/// Words in red in the middle near the top of `screen`, as far down as `place` says by its name, or
/// on a phone next down its `column` of alerts.
fn notice(
    ctx: &egui::Context,
    screen: egui::Rect,
    (id, down): (&str, f32),
    words: &str,
    column: Option<&mut f32>,
) {
    let area = egui::Area::new(egui::Id::unique(id)).interactable(false);
    let shown = crate::phone_hud::placed(area, screen, column.as_deref(), |a| {
        a.fixed_pos(screen.center_top() + egui::vec2(-160.0, down))
    })
    .show(ctx, |ui| {
        ui.set_width(320.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(words)
                    .strong()
                    .color(Color32::from_rgb(0xff, 0x70, 0x50))
                    .size(16.0),
            );
        });
    });
    crate::phone_hud::took(column, shown.response.rect);
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}
