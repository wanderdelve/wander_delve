//! What a hit reads as, as the old client's `play/combat.js` words it (`hitWords`, `note`): over
//! who it lands on, and as a line in the combat log.

use wanderdelve_protocol::messages::HitFromServer;

use egui::{Align2, Color32, FontId, Painter, Rect, pos2};

use crate::hud::Book;
use crate::scene::Scene;

/// What a hit reads as over who it lands on, and its kind, for its colour: miss, status, damage
/// or heal. None for nothing, as a heal that restored nothing.
pub fn hit_words(hit: &HitFromServer, book: &Book) -> Option<(String, &'static str)> {
    if hit.missed {
        let text = if hit.avoided.is_empty() {
            "miss"
        } else {
            hit.avoided.as_str()
        };
        return Some((text.into(), "miss"));
    }
    if !hit.removed.is_empty() {
        return Some((
            format!("{} removed", book.status(&hit.class, &hit.removed).0),
            "status",
        ));
    }
    if !hit.stopped.is_empty() {
        return Some((
            format!("{} interrupted", book.ability(&hit.class, &hit.stopped).0),
            "status",
        ));
    }
    let mut extra = String::new();
    if hit.crit {
        extra.push('!');
    }
    if hit.blocked {
        extra.push_str(" blocked");
    }
    if hit.absorbed > 0.0 {
        extra.push_str(&format!(" ({} absorbed)", hit.absorbed.round()));
    }
    match hit.effect.as_str() {
        "damage" => Some((format!("{}{extra}", hit.amount.round()), "damage")),
        "heal" => {
            let restored = hit.amount - hit.overhealed;
            (restored > 0.0).then(|| (format!("+{}{extra}", restored.round()), "heal"))
        }
        "status" => Some((book.status(&hit.class, &hit.status).0, "status")),
        _ => None,
    }
}

/// What a unit is called in the log: "you" for you, its name, or "someone" for one not near.
fn name_of(scene: &Scene, id: i64) -> String {
    if scene.you.as_ref().is_some_and(|you| you.id == id) {
        return "you".into();
    }
    scene
        .unit(id)
        .map_or_else(|| "someone".into(), |c| c.name.clone())
}

/// A hit's line in the log, and its type: who used what on whom and what it did, a status's
/// tick, or the harm the world did you. None for a hit that reads as nothing.
pub fn hit_line(hit: &HitFromServer, scene: &Scene, book: &Book) -> Option<(String, &'static str)> {
    let (text, _) = hit_words(hit, book)?;
    let (from, on) = (name_of(scene, hit.from), name_of(scene, hit.on));
    if !hit.ticked.is_empty() {
        let status = book.status(&hit.class, &hit.ticked).0;
        return Some((format!("{from}: {status} ticks on {on}: {text}"), "combat"));
    }
    match hit.environment.as_str() {
        "drowning" => {
            return Some((
                format!("You're drowning, and take {} damage.", hit.amount.round()),
                "status",
            ));
        }
        "fatigue" => {
            return Some((
                format!("You're exhausted, and take {} damage.", hit.amount.round()),
                "status",
            ));
        }
        "falling" => {
            return Some((
                format!("You fall, and take {} damage.", hit.amount.round()),
                "status",
            ));
        }
        "lava" => {
            return Some((
                format!("The lava burns you for {} damage.", hit.amount.round()),
                "status",
            ));
        }
        _ => {}
    }
    let what = if hit.ability.is_empty() {
        "attack".to_string()
    } else {
        book.name_of(&hit.class, &hit.ability)
    };
    Some((format!("{from}: {what} on {on}: {text}"), "combat"))
}

/// How long a float lasts, in seconds, how far it rises over that, and how high over a unit's
/// feet it starts, and how far apart those landing together sit.
const FLOAT_S: f64 = 1.2;
const RISE_FT: f32 = 3.0;
const OVER_FT: f32 = 6.0;
const SHIFT_PX: f32 = 18.0;

/// Words floating up over who a hit landed on.
#[derive(Debug, Clone, PartialEq)]
pub struct Float {
    pub on: i64,
    pub text: String,
    pub kind: &'static str,
    /// A status's tick, which floats smaller.
    pub tick: bool,
    /// When it began, in the scene's seconds, and how far down it sits from the others.
    pub at: f64,
    pub shift: usize,
}

/// The words floating now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Floats {
    pub floats: Vec<Float>,
}

impl Floats {
    /// A float for a hit, if it reads as anything, at `now`.
    pub fn hit(&mut self, hit: &HitFromServer, book: &Book, now: f64) {
        if !hit.environment.is_empty() && hit.environment != "falling" {
            return; // drowning and tiring say so in the log; a fall floats as any hit does
        }
        if let Some((text, kind)) = hit_words(hit, book) {
            let shift = self.floats.len() % 3;
            self.floats.push(Float {
                on: hit.on,
                text,
                kind,
                tick: !hit.ticked.is_empty(),
                at: now,
                shift,
            });
        }
    }

    /// Lets go of those whose time is up at `now`.
    pub fn age(&mut self, now: f64) {
        self.floats.retain(|f| now - f.at < FLOAT_S);
    }
}

/// A float's colour, by its kind.
fn color_of(kind: &str) -> Color32 {
    match kind {
        "miss" => Color32::from_rgb(0xc0, 0xc0, 0xc0),
        "heal" => Color32::from_rgb(0x70, 0xf0, 0x70),
        "status" => Color32::from_rgb(0xc0, 0xe0, 0xff),
        _ => Color32::from_rgb(0xff, 0xe0, 0x60),
    }
}

/// Draws the floats over who they landed on, rising and fading over their time, in the view
/// `view` from `camera`.
pub fn draw(
    painter: &Painter,
    view: Rect,
    scene: &Scene,
    camera: &wanderdelve_render::Camera,
    floats: &Floats,
) {
    let now = scene.now();
    for f in &floats.floats {
        let Some(unit) = scene.unit(f.on) else {
            continue;
        };
        let u = ((now - f.at) / FLOAT_S).clamp(0.0, 1.0) as f32;
        let feet = scene.shown_at(unit);
        let p = glam::Vec3::new(
            feet[0] as f32,
            feet[1] as f32 + OVER_FT + u * RISE_FT,
            feet[2] as f32,
        );
        let Some(s) = camera.to_screen(p) else {
            continue;
        };
        let at = pos2(
            view.left() + (s.x + 1.0) / 2.0 * view.width(),
            view.top() + (1.0 - s.y) / 2.0 * view.height() + f.shift as f32 * SHIFT_PX,
        );
        let alpha = 1.0 - u * u;
        let (size, alpha) = if f.tick {
            (13.0, alpha * 0.85)
        } else {
            (16.0, alpha)
        };
        let font = FontId::new(size, egui::FontFamily::Name(crate::theme::STRONG_FAMILY.into()));
        for d in [egui::vec2(1.0, 1.0), egui::vec2(-1.0, 0.0), egui::vec2(1.0, -1.0)] {
            painter.text(
                at + d,
                Align2::CENTER_CENTER,
                &f.text,
                font.clone(),
                Color32::from_black_alpha((200.0 * alpha) as u8),
            );
        }
        painter.text(
            at,
            Align2::CENTER_CENTER,
            &f.text,
            font,
            color_of(f.kind).gamma_multiply(alpha),
        );
    }
}
