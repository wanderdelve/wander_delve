//! The pet frame and pet bar, a port of the old client's `pets.js`: the summons that obey you, as
//! the server's `pets` says, and buttons that tell the first of them what to do with `pet`.

use egui::RichText;
use wanderdelve_protocol::messages::{ClientMessage, PetFromClient, ShownPet};

use crate::theme;

/// A pet's orders: (id, name, what it does).
pub const ORDERS: [(&str, &str, &str); 3] = [
    ("attack", "Attack", "Send your pet at your target."),
    ("follow", "Follow", "Your pet follows you, leaving its fight."),
    ("stay", "Stay", "Your pet stays where it is."),
];

/// A pet's stances: (id, name, what it does).
pub const STANCES: [(&str, &str, &str); 3] = [
    (
        "assist",
        "Assist",
        "Your pet fights what you fight, and what fights you.",
    ),
    (
        "defensive",
        "Defensive",
        "Your pet fights only what fights it or you.",
    ),
    ("passive", "Passive", "Your pet fights only when you tell it to."),
];

/// What a pet button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Order(&'static str),
    Stance(&'static str),
    Dismiss,
}

/// The `pet` message a button sends: Attack at `target`, your target's id or 0.
pub fn message(button: Button, target: i64) -> ClientMessage {
    let order = |order: &str| PetFromClient {
        order: order.into(),
        ..Default::default()
    };
    ClientMessage::Pet(match button {
        Button::Order("attack") => PetFromClient {
            target,
            ..order("attack")
        },
        Button::Order(id) => order(id),
        Button::Stance(id) => PetFromClient {
            stance: id.into(),
            ..order("stance")
        },
        Button::Dismiss => order("dismiss"),
    })
}

/// Shows a press on the bar at once, as the server will: a new order or stance. Attack sends it
/// at your target and leaves its order as it was.
pub fn pressed(pet: &mut ShownPet, button: Button) {
    match button {
        Button::Order("attack") | Button::Dismiss => {}
        Button::Order(id) => pet.order = id.into(),
        Button::Stance(id) => pet.stance = id.into(),
    }
}

/// Draws the pet bar in `ui` for the first of `pets`, the summons that obey you: a button for each
/// order and stance with the pet's lit, and Dismiss. Gives what a press asks the server, with
/// `target` your target's id or 0.
pub fn bar(ui: &mut egui::Ui, pets: &mut [ShownPet], target: i64) -> Vec<ClientMessage> {
    let mut sent = Vec::new();
    let Some(pet) = pets.first_mut() else {
        return sent;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(&pet.name).color(theme::MUTED).small());
        let mut buttons: Vec<(Button, &str, &str, bool)> = Vec::new();
        for (id, name, what) in ORDERS {
            buttons.push((Button::Order(id), name, what, id == pet.order));
        }
        for (id, name, what) in STANCES {
            buttons.push((Button::Stance(id), name, what, id == pet.stance));
        }
        buttons.push((Button::Dismiss, "Dismiss", "Send your pet away.", false));
        for (button, name, what, on) in buttons {
            if ui.selectable_label(on, name).on_hover_text(what).clicked() {
                sent.push(message(button, target));
                pressed(pet, button);
            }
        }
    });
    sent
}
