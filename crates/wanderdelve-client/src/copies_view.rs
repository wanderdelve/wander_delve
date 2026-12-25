//! The Dungeons window: your copies of dungeons, yours or your party's, each with how long till it
//! expires once no one's in it, and Reset by those whose dungeons let you, to have a fresh one the
//! next time you go in. It asks the server for them as it opens, and counts their timers down
//! from what the server last said.

use wanderdelve_protocol::messages::{
    ClientMessage, CopiesFromClient, ResetCopyFromClient, ServerMessage, ShownCopy,
};

use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// The window's state between frames.
#[derive(Debug, Default)]
pub struct CopiesWindow {
    pub open: bool,
    /// The copies as the server last said, and when, in the scene's seconds.
    told: Option<(Vec<ShownCopy>, f64)>,
}

/// How long till something, as the window says it: "2 h 5 min", "12 min" or "under a minute".
pub fn left_for(secs: f64) -> String {
    let minutes = (secs / 60.0).floor() as i64;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "under a minute".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl CopiesWindow {
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Welcome(_) => *self = CopiesWindow::default(),
            ServerMessage::Copies(m) => self.told = Some((m.copies.clone(), now)),
            _ => {}
        }
    }

    /// Opens or closes the window, asking for the copies as it opens.
    pub fn toggle(&mut self) -> Option<ClientMessage> {
        self.open = !self.open;
        self.open.then(|| {
            self.told = None;
            ClientMessage::Copies(CopiesFromClient {})
        })
    }

    /// Draws the window if it's open, at `now` in the scene's seconds, giving what to send.
    pub fn show(&mut self, ctx: &egui::Context, now: f64) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if !self.open {
            return send;
        }
        let mut open = true;
        egui::Window::new("Dungeons")
            .open(&mut open)
            .default_size([360.0, 300.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| self.list(ui, now, &mut send));
        self.open = open;
        send
    }

    fn list(&self, ui: &mut egui::Ui, now: f64, send: &mut Vec<ClientMessage>) {
        let Some((copies, at)) = &self.told else {
            ui.label(theme::muted("Asking…"));
            return;
        };
        if copies.is_empty() {
            ui.label(theme::muted(
                "You have no copies of dungeons. Going into one makes your copy, kept till 3 hours after everyone's left it.",
            ));
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for copy in copies {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(theme::heading(&copy.name, 16.0));
                            let when = if copy.occupied {
                                "Someone's in it".to_string()
                            } else {
                                let left = (copy.expires - (now - at)).max(0.0);
                                format!("Expires in {}", left_for(left))
                            };
                            ui.label(theme::muted(when));
                        });
                        if !copy.resettable {
                            return;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let reset = ui.add_enabled(!copy.occupied, egui::Button::new("Reset"));
                            if reset.clicked() {
                                send.push(ClientMessage::ResetCopy(ResetCopyFromClient {
                                    dungeon: copy.dungeon.clone(),
                                }));
                            }
                            reset.on_disabled_hover_text("It can be reset once everyone's out of it.");
                        });
                    });
                });
            }
        });
    }
}
