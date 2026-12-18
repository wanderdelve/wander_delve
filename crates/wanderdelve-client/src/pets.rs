//! The pet frame and pet bar, a port of the old client's `pets.js`: the summons that obey you, as
//! the server's `pets` says, and buttons that tell the first of them what to do with `pet`.

use egui::RichText;
use wanderdelve_protocol::messages::{ClientMessage, PetFromClient, ShownPet};

use crate::theme;

/// A pet's orders: (id, name, what it does).
pub const ORDERS: [(&str, &str, &str); 4] = [
    ("attack", "Attack", "Send your pet at your target."),
    ("follow", "Follow", "Your pet follows you, leaving its fight."),
    ("stay", "Stay", "Your pet stays where it is."),
    (
        "moveTo",
        "Move To",
        "Click the ground for your pet to go there and stay.",
    ),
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Button {
    Order(&'static str),
    Stance(&'static str),
    /// One of its abilities, by id, aimed at your target when `aimed`.
    Ability {
        id: String,
        aimed: bool,
    },
    Dismiss,
}

/// What a press on the bar asks.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Send(ClientMessage),
    /// Move To: your next click on the ground picks where.
    PickSpot,
}

/// The `pet` message a button sends: Attack, and abilities aimed at someone, at `target`, your
/// target's id or 0. Move To waits for a spot, so it sends none.
pub fn message(button: &Button, target: i64) -> Option<ClientMessage> {
    let order = |order: &str| PetFromClient {
        order: order.into(),
        ..Default::default()
    };
    Some(ClientMessage::Pet(match button {
        Button::Order("moveTo") => return None,
        Button::Order("attack") => PetFromClient {
            target,
            ..order("attack")
        },
        Button::Order(id) => order(id),
        Button::Stance(id) => PetFromClient {
            stance: (*id).into(),
            ..order("stance")
        },
        Button::Ability { id, aimed } => PetFromClient {
            ability: id.clone(),
            target: if *aimed { target } else { 0 },
            ..order("use")
        },
        Button::Dismiss => order("dismiss"),
    }))
}

/// The message sending your pet to `spot`.
pub fn move_to(spot: [f64; 3]) -> ClientMessage {
    ClientMessage::Pet(PetFromClient {
        order: "moveTo".into(),
        spot: Some(spot),
        ..Default::default()
    })
}

/// The message turning your pet's use of `ability` on its own `on` or off.
pub fn autocast(ability: &str, on: bool) -> ClientMessage {
    ClientMessage::Pet(PetFromClient {
        order: "autocast".into(),
        ability: ability.into(),
        on,
        ..Default::default()
    })
}

/// Shows a press on the bar at once, as the server will: a new order or stance. Attack sends it
/// at your target and leaves its order as it was.
pub fn pressed(pet: &mut ShownPet, button: &Button) {
    match button {
        Button::Order("attack") | Button::Order("moveTo") | Button::Ability { .. } | Button::Dismiss => {}
        Button::Order(id) => pet.order = (*id).into(),
        Button::Stance(id) => pet.stance = (*id).into(),
    }
}

/// Draws the pet bar in `ui` for the first of `pets`, the summons that obey you: a button for each
/// order and stance with the pet's lit, its abilities, named by `book` for your `class`, and
/// Dismiss. A right-click on an ability turns using it on its own on or off, which a ring shows.
/// Gives what the presses ask, with `target` your target's id or 0.
pub fn bar(
    ui: &mut egui::Ui,
    pets: &mut [ShownPet],
    book: &crate::hud::Book,
    class: &str,
    target: i64,
) -> Vec<Asked> {
    let mut asked = Vec::new();
    let Some(pet) = pets.first_mut() else {
        return asked;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&pet.name).color(theme::MUTED).small());
        let mut buttons: Vec<(Button, String, String, bool)> = Vec::new();
        for (id, name, what) in ORDERS {
            buttons.push((Button::Order(id), name.into(), what.into(), id == pet.order));
        }
        for (id, name, what) in STANCES {
            buttons.push((Button::Stance(id), name.into(), what.into(), id == pet.stance));
        }
        for id in &pet.abilities {
            let (name, _) = book.ability(class, id);
            let made = book.class(class).and_then(|c| c.ability(id));
            let aimed = made.is_some_and(|a| matches!(a.target.as_str(), "enemy" | "ally" | "any"));
            let name = if name.is_empty() { id.clone() } else { name };
            buttons.push((
                Button::Ability {
                    id: id.clone(),
                    aimed,
                },
                name,
                "Right-click or hold to have your pet use it on its own, or stop.".into(),
                false,
            ));
        }
        buttons.push((
            Button::Dismiss,
            "Dismiss".into(),
            "Send your pet away.".into(),
            false,
        ));
        for (button, name, what, on) in buttons {
            let shown = ui.selectable_label(on, &name).on_hover_text(what);
            if let Button::Ability { id, .. } = &button {
                let auto = pet.autocast.contains(id);
                if auto {
                    // A ring round an ability it uses on its own.
                    ui.painter().rect_stroke(
                        shown.rect.expand(1.0),
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(1.5, theme::ACCENT),
                        egui::StrokeKind::Outside,
                    );
                }
                if shown.secondary_clicked() {
                    asked.push(Asked::Send(autocast(id, !auto)));
                    if auto {
                        pet.autocast.retain(|a| a != id);
                    } else {
                        pet.autocast.push(id.clone());
                    }
                }
            }
            if shown.clicked() {
                match message(&button, target) {
                    Some(m) => asked.push(Asked::Send(m)),
                    None => asked.push(Asked::PickSpot),
                }
                pressed(pet, &button);
            }
        }
    });
    asked
}
