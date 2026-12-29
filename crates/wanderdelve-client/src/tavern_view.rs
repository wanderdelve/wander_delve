//! A Tavern's window: the hirelings it offers, by role, each with its name, origin, class and
//! specialization, as the server sends them when you ask the Tavern who's looking for work.

use wanderdelve_protocol::messages::{ServerMessage, TavernFromServer, TavernHireling};

use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// The roles a roster has, as the window heads them, in order.
const ROLES: [(&str, &str); 3] = [("tank", "Tanks"), ("healer", "Healers"), ("damage", "Damage")];

/// The window's state between frames.
#[derive(Debug, Default)]
pub struct TavernWindow {
    pub open: bool,
    /// The roster the server last sent.
    shown: Option<TavernFromServer>,
}

impl TavernWindow {
    /// Opens the window on a roster the server sends.
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Welcome(_) => *self = TavernWindow::default(),
            ServerMessage::Tavern(m) => {
                self.shown = Some(m.clone());
                self.open = true;
            }
            _ => {}
        }
    }

    /// Draws the window if it's open.
    pub fn show(&mut self, ctx: &egui::Context) {
        let Some(shown) = self.shown.as_ref().filter(|_| self.open) else {
            return;
        };
        let mut open = true;
        let title = match shown.name.as_str() {
            "" => "Hirelings".to_string(),
            name => format!("Hirelings at {name}'s"),
        };
        egui::Window::new(title)
            .id(egui::Id::unique("tavern window"))
            .open(&mut open)
            .default_size([340.0, 380.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| list(ui, &shown.hirelings));
        self.open = open;
    }
}

fn list(ui: &mut egui::Ui, hirelings: &[TavernHireling]) {
    if hirelings.is_empty() {
        ui.label(theme::muted("No one's looking for work here."));
        return;
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (role, heading) in ROLES {
            let of_role: Vec<&TavernHireling> = hirelings.iter().filter(|h| h.role == role).collect();
            if of_role.is_empty() {
                continue;
            }
            ui.label(theme::heading(heading, 16.0));
            for h in of_role {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::heading(&h.name, 15.0));
                    ui.label(theme::muted(about(h)));
                });
            }
            ui.add_space(6.0);
        }
    });
}

/// What the window says of a hireling under its name: "Human Protector Warrior".
pub fn about(h: &TavernHireling) -> String {
    [h.origin.as_str(), h.specialization.as_str(), h.class.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
