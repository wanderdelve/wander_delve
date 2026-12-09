//! What a hit reads as, as the old client's `play/combat.js` words it (`hitWords`, `note`): over
//! who it lands on, and as a line in the combat log.

use wanderdelve_protocol::messages::HitFromServer;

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
        _ => {}
    }
    let what = if hit.ability.is_empty() {
        "attack".to_string()
    } else {
        book.name_of(&hit.class, &hit.ability)
    };
    Some((format!("{from}: {what} on {on}: {text}"), "combat"))
}
