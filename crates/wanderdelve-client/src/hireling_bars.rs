//! The leader's bar for each hireling, beside its party frame: Stop, Go there, Use that, Attack
//! that, CC that and, while it's dead, Revive. Stop and Go there light while they hold, Use that
//! while it waits by what it used, and Attack that while it has a target of its own; pressing a
//! lit one lets it go. Go there, Use that, Attack that and CC that arm a pick: the next click on
//! the ground, an object or a mob picks what it's for. Only the leader sees the bars.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use wanderdelve_protocol::messages::{ClientMessage, HirelingFromClient};

use crate::theme;

/// A button on a hireling's bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Stop,
    GoThere,
    Use,
    Attack,
    Cc,
    Revive,
}

/// The buttons a living hireling's bar has, in order, each with its letters and what it does.
pub const BUTTONS: [(Button, &str, &str); 5] = [
    (
        Button::Stop,
        "St",
        "Stop: it stands where it is and fights nothing, till you press again.",
    ),
    (
        Button::GoThere,
        "Go",
        "Go there: click the ground for it to go and wait, fighting from there. Press again to have it follow.",
    ),
    (
        Button::Use,
        "Use",
        "Use that: click a lever, door or switch for it to go and use. Press again to have it follow.",
    ),
    (
        Button::Attack,
        "Atk",
        "Attack that: click a mob for it to attack, whatever the marks say. Press again to call it off.",
    ),
    (
        Button::Cc,
        "CC",
        "CC that: click a mob to put its symbol over, for it to crowd-control.",
    ),
];

/// What a bar shows of its hireling.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BarView {
    pub id: i64,
    /// "stop", "goThere" or "use", or "" while it follows.
    pub order: String,
    /// The mob it's told to attack, or 0.
    pub attacking: i64,
    /// What reviving it costs, in copper, while it's dead; 0 while it's alive.
    pub revive_cost: i64,
    /// Its crowd-control symbol.
    pub holds: String,
}

/// What a pick armed on a bar is for, with the hireling's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Spot(i64),
    Use(i64),
    Attack(i64),
    Cc(i64),
}

impl Pick {
    /// What the pointer tells you while it's armed.
    pub fn prompt(self) -> &'static str {
        match self {
            Pick::Spot(_) => "Click the ground for your hireling to go to.",
            Pick::Use(_) => "Click the thing for your hireling to use.",
            Pick::Attack(_) => "Click the mob for your hireling to attack.",
            Pick::Cc(_) => "Click the mob for your hireling to crowd-control.",
        }
    }
}

/// What a press on a bar asks.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Send(ClientMessage),
    Pick(Pick),
}

/// Whether `button` is lit for the hireling `v`.
pub fn lit(button: Button, v: &BarView) -> bool {
    match button {
        Button::Stop => v.order == "stop",
        Button::GoThere => v.order == "goThere",
        Button::Use => v.order == "use",
        Button::Attack => v.attacking != 0,
        Button::Cc | Button::Revive => false,
    }
}

/// The order message for hireling `id`.
pub fn order(id: i64, order: &str) -> HirelingFromClient {
    HirelingFromClient {
        id,
        order: order.into(),
        ..HirelingFromClient::default()
    }
}

/// What pressing `button` on hireling `v`'s bar asks: a lit one lets it go.
pub fn press(button: Button, v: &BarView) -> Asked {
    let send = |m: HirelingFromClient| Asked::Send(ClientMessage::Hireling(m));
    let on = lit(button, v);
    match button {
        Button::Stop if on => send(order(v.id, "follow")),
        Button::Stop => send(order(v.id, "stop")),
        Button::GoThere | Button::Use if on => send(order(v.id, "follow")),
        Button::GoThere => Asked::Pick(Pick::Spot(v.id)),
        Button::Use => Asked::Pick(Pick::Use(v.id)),
        Button::Attack if on => send(order(v.id, "attack")),
        Button::Attack => Asked::Pick(Pick::Attack(v.id)),
        Button::Cc => Asked::Pick(Pick::Cc(v.id)),
        Button::Revive => send(order(v.id, "revive")),
    }
}

/// The message a pick sends, once it's picked: a spot on the ground for Go there, an object's key
/// and where it stands for Use that, a mob for Attack that and CC that.
pub fn picked(pick: Pick, spot: [f64; 3], key: &str, target: i64) -> ClientMessage {
    let m = match pick {
        Pick::Spot(id) => HirelingFromClient {
            spot,
            ..order(id, "goThere")
        },
        Pick::Use(id) => HirelingFromClient {
            spot,
            key: key.into(),
            ..order(id, "use")
        },
        Pick::Attack(id) => HirelingFromClient {
            target,
            ..order(id, "attack")
        },
        Pick::Cc(id) => HirelingFromClient {
            target,
            ..order(id, "cc")
        },
    };
    ClientMessage::Hireling(m)
}

/// A bar button's side, and the gap between them.
const BUTTON_PX: f32 = 22.0;
const GAP_PX: f32 = 2.0;
const FILL: Color32 = Color32::from_rgba_premultiplied(40, 37, 48, 235);

/// Draws hireling `v`'s bar beside its party frame `frame`, to its right, and gives each button
/// where it is and what it does: Revive alone while it's dead.
pub fn draw(painter: &Painter, frame: Rect, v: &BarView) -> Vec<(Rect, Button, String)> {
    let buttons: Vec<(Button, &str, String)> = if v.revive_cost > 0 {
        let words = format!("Revive it here for {}.", crate::mail::coin_words(v.revive_cost));
        vec![(Button::Revive, "Rev", words)]
    } else {
        BUTTONS.iter().map(|(b, l, w)| (*b, *l, w.to_string())).collect()
    };
    let mut at = pos2(frame.right() + 4.0, frame.top());
    let mut out = Vec::new();
    for (button, letters, words) in buttons {
        let rect = Rect::from_min_size(at, vec2(BUTTON_PX, BUTTON_PX));
        paint_button(painter, rect, button, letters, lit(button, v), &v.holds);
        out.push((rect, button, words));
        at.x += BUTTON_PX + GAP_PX;
    }
    out
}

/// One button: its letters, or the hireling's symbol on CC that, ringed while it's lit.
fn paint_button(painter: &Painter, rect: Rect, button: Button, letters: &str, on: bool, holds: &str) {
    painter.rect_filled(rect, CornerRadius::same(3), FILL);
    let center = rect.center();
    match button {
        Button::Cc if !holds.is_empty() => {
            crate::target_marks::paint(painter, center, BUTTON_PX * 0.32, holds)
        }
        Button::Attack => attack_glyph(painter, center, BUTTON_PX * 0.36, holds),
        _ => {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                letters,
                FontId::proportional(9.5),
                Color32::WHITE,
            );
        }
    }
    let rim = if on {
        theme::ACCENT
    } else {
        Color32::from_white_alpha(40)
    };
    let width = if on { 1.8 } else { 1.0 };
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(width, rim),
        StrokeKind::Outside,
    );
}

/// The arrow a hireling's own attack shows: the attack mark's arrow with a small copy of the
/// hireling's symbol at its tail, `r` round `center`.
pub fn attack_glyph(painter: &Painter, center: Pos2, r: f32, holds: &str) {
    crate::target_marks::paint(painter, center, r, crate::target_marks::ATTACK);
    if !holds.is_empty() {
        crate::target_marks::paint(painter, center + vec2(r * 0.75, -r * 0.7), r * 0.42, holds);
    }
}
