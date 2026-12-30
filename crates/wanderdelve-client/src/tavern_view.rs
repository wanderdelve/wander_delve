//! A Tavern's window: the hirelings it offers, by role, each with its name, origin, class and
//! specialization, as the server sends them when you ask the Tavern who's looking for work, and
//! a button to hire each into your party, or into one you start with it.

use wanderdelve_protocol::messages::{
    ClientMessage, HireFromClient, PartyFromServer, ServerMessage, TavernFromServer, TavernHireling,
};

use crate::phone_windows::{OnPhone, Side};
use crate::theme;
use wanderdelve_rules::combat::SPEC_LEVEL;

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

    /// Draws the window if it's open, for you, `you`, at level `level`, in `party`, and gives
    /// what you ask. None hire below SPEC_LEVEL.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        party: Option<&PartyFromServer>,
        you: i64,
        level: i64,
    ) -> Option<ClientMessage> {
        let shown = self.shown.as_ref().filter(|_| self.open)?;
        let why_not = if level < SPEC_LEVEL {
            Some(format!("You can hire from level {SPEC_LEVEL}."))
        } else if !crate::social::can_invite(party, you) {
            Some("Only your party's leader can hire.".to_string())
        } else {
            None
        };
        let mut asked = None;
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
            .show(ctx, |ui| {
                if let Some(place) = list(ui, &shown.hirelings, why_not.as_deref()) {
                    asked = Some(ClientMessage::Hire(HireFromClient {
                        npc: shown.npc,
                        place,
                    }));
                }
            });
        self.open = open;
        asked
    }
}

/// Lists the hirelings, giving the place of one whose Hire you click, which is off for
/// `why_not` when there's a reason you can't.
fn list(ui: &mut egui::Ui, hirelings: &[TavernHireling], why_not: Option<&str>) -> Option<i64> {
    let mut hired = None;
    if hirelings.is_empty() {
        ui.label(theme::muted("No one's looking for work here."));
        return None;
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
                    ui.horizontal(|ui| {
                        ui.label(theme::heading(&h.name, 15.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let hire = ui.add_enabled(why_not.is_none(), egui::Button::new("Hire"));
                            if hire.on_disabled_hover_text(why_not.unwrap_or_default()).clicked() {
                                hired = Some(h.place);
                            }
                        });
                    });
                    ui.label(theme::muted(about(h)));
                });
            }
            ui.add_space(6.0);
        }
    });
    hired
}

/// What the window says of a hireling under its name: "Human Protector Warrior".
pub fn about(h: &TavernHireling) -> String {
    [h.origin.as_str(), h.specialization.as_str(), h.class.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
