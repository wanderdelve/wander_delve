//! The play menu, logging off and Escape, as the old client's `cornerMenu.js`, `leaving.js` and
//! `escape.js` have them.
//!
//! The menu opens from its button in the bottom right corner, or Escape: each entry opens a
//! window as its key does, with the key beside it, and beside them what play adds, such as the
//! volumes. Those scroll in a window too short for them, with Log off and Leave now always under
//! them. Logging off asks the server, which makes you wait out of combat, standing still, and says when you're done; Stay
//! or Escape calls it off. Leave now goes at once, and a server keeps your character in the world a
//! while. Escape closes the windows that are open, or with none, lets go of your target, or with no
//! target either, opens the menu. A text field that has the keys takes Escape itself.

use egui::RichText;
use wanderdelve_protocol::messages::{
    CancelLogOffFromClient, ClientMessage, LogOffFromClient, ServerMessage,
};

use crate::theme;

/// The menu's entries: what each says, and the action it runs, as its key does.
pub const ENTRIES: [(&str, &str); 13] = [
    ("Quest log", "quests"),
    ("Social", "social"),
    ("Reputation", "reputation"),
    ("Achievements", "achievements"),
    ("Library", "library"),
    ("Secrets found", "secretsFound"),
    ("Map", "map"),
    ("Character", "character"),
    ("Bags", "bags"),
    ("Spellbook", "spellbook"),
    ("Professions", "professions"),
    ("Key settings", "keySettings"),
    ("Report a problem…", "reportProblem"),
];

/// How wide each of the menu's two columns is.
const COLUMN_PX: f32 = 270.0;
/// How much of the screen's height its title, Log off and Leave now, and a little room take.
const ROUND_PX: f32 = 112.0;

/// What Escape does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    /// Something that takes Escape itself has it.
    Nothing,
    /// Calls off logging off.
    Stay,
    /// Closes the windows that are open.
    Close,
    /// Lets go of your target.
    Untarget,
    /// Opens the menu, or closes it when it's open.
    Menu,
}

/// What Escape does: nothing while a text field has the keys, calls off logging off, closes the
/// windows, lets go of your target, or opens the menu, the first that applies.
pub fn escape(taken: bool, logging_off: bool, windows: bool, targeting: bool) -> Escape {
    if taken {
        Escape::Nothing
    } else if logging_off {
        Escape::Stay
    } else if windows {
        Escape::Close
    } else if targeting {
        Escape::Untarget
    } else {
        Escape::Menu
    }
}

/// What the countdown shows with `seconds` to go.
pub fn seconds_left(seconds: f64) -> i64 {
    seconds.max(0.0).ceil() as i64
}

#[derive(Debug, Default)]
pub struct Menu {
    pub open: bool,
    /// When logging off ends, in the scene's seconds, while you're logging off.
    pub logging_off: Option<f64>,
    /// You've logged off, or chosen to leave now: play leaves.
    pub leave: bool,
    /// The actions picked from the menu this frame, run as if their keys were pressed.
    picked: Vec<&'static str>,
}

impl Menu {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::LoggingOff(m) => self.logging_off = Some(now + m.seconds),
            ServerMessage::LogOffStopped(_) => self.logging_off = None,
            ServerMessage::LoggedOff(_) => {
                self.logging_off = None;
                self.leave = true;
            }
            _ => {}
        }
    }

    /// The actions picked since last asked.
    pub fn take_picked(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.picked)
    }

    /// Draws the menu's button in the bottom right of `screen`, the menu while it's open, and the
    /// countdown while you log off, at `now`. `key_of(action)` is the label of its key. `more`
    /// draws what play adds to the menu, beside its windows. Gives what to send.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        now: f64,
        key_of: impl Fn(&str) -> String,
        more: impl FnOnce(&mut egui::Ui),
    ) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        egui::Area::new(egui::Id::unique("menu button"))
            .fixed_pos(screen.right_bottom() + egui::vec2(-70.0, -40.0))
            .show(ctx, |ui| {
                if ui.button("Menu").clicked() {
                    self.open = !self.open;
                }
            });
        if self.open {
            let mut open = true;
            egui::Window::new("Menu")
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    // As tall as it needs at once, so nothing moves as it opens.
                    let most = (screen.height() - ROUND_PX).max(60.0);
                    egui::ScrollArea::vertical()
                        .max_height(most)
                        .min_scrolled_height(most)
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(COLUMN_PX);
                                    for (label, action) in ENTRIES {
                                        ui.horizontal(|ui| {
                                            if ui.button(label).clicked() {
                                                self.picked.push(action);
                                                self.open = false;
                                            }
                                            let key = key_of(action);
                                            if !key.is_empty() {
                                                ui.label(theme::muted(key));
                                            }
                                        });
                                    }
                                });
                                ui.add_space(12.0);
                                ui.vertical(|ui| {
                                    ui.set_width(COLUMN_PX);
                                    more(ui);
                                });
                            });
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Log off").clicked() {
                            send.push(ClientMessage::LogOff(LogOffFromClient {}));
                            self.open = false;
                        }
                        if ui.button("Leave now").clicked() {
                            self.leave = true;
                        }
                    });
                });
            self.open &= open;
        }
        if let Some(ends) = self.logging_off {
            egui::Area::new(egui::Id::unique("logging off"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, -120.0])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Logging off in {}", seconds_left(ends - now))).strong(),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Stay").clicked() {
                                send.push(stay());
                            }
                            if ui.button("Leave now").clicked() {
                                self.leave = true;
                            }
                        });
                    });
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        send
    }
}

/// While the character has no class, a window in the middle to pick one from `classes`. Gives
/// the one picked.
pub fn pick_a_class(ctx: &egui::Context, classes: &[String]) -> Option<String> {
    if classes.is_empty() {
        return None;
    }
    let mut picked = None;
    egui::Window::new("Pick a class")
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            for class in classes {
                if ui.button(class).clicked() {
                    picked = Some(class.clone());
                }
            }
        });
    picked
}

/// Calls off logging off.
pub fn stay() -> ClientMessage {
    ClientMessage::CancelLogOff(CancelLogOffFromClient {})
}
