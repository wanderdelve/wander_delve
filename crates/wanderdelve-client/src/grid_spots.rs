//! The party grid's spots: the seven round each cell's edge, each showing a status you picked,
//! as a dot while you've put it on them or as its seconds left. The top left shows what you can
//! cure, so it isn't one. Only statuses your class puts on others can be picked, since a spot
//! shows only yours. The server keeps them on your character.

use std::collections::BTreeSet;

use egui::Color32;
use wanderdelve_protocol::messages::{GridSpot, ShownStatus};
use wanderdelve_rules::combat::Class;

/// The spots, by id, with what they're called, clockwise from the top.
pub const SPOTS: [(&str, &str); 7] = [
    ("top", "Top"),
    ("topRight", "Top right"),
    ("right", "Right"),
    ("bottomRight", "Bottom right"),
    ("bottom", "Bottom"),
    ("bottomLeft", "Bottom left"),
    ("left", "Left"),
];

/// The colours a status takes by its name, when it hasn't one of its own.
const STATUS_COLORS: [u32; 12] = [
    0xffd166, 0xffa94d, 0xff9e9e, 0xffa8d9, 0xe2a8ff, 0xb9b4ff, 0x9cc4ff, 0x74d7ff, 0x63e6d0, 0x8ce99a,
    0xc0eb75, 0xf2e07a,
];

/// A status's own colour, one of a dozen, by its name.
pub fn status_color(name: &str) -> Color32 {
    let mut hash: u32 = 0x811c9dc5;
    for unit in name.encode_utf16() {
        hash = (hash ^ u32::from(unit)).wrapping_mul(0x01000193);
    }
    hex(STATUS_COLORS[hash as usize % STATUS_COLORS.len()])
}

fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// A colour written `#rrggbb`, or None if it isn't one.
pub fn parse_color(text: &str) -> Option<Color32> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(hex)
}

/// A colour written `#rrggbb`.
pub fn color_text(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// The statuses a spot can show, as (id, name) by name: those your class's abilities put on
/// someone else, on allies round them or on the target of one aimed at an ally or anyone, but
/// the hidden.
pub fn spot_statuses(class: &Class) -> Vec<(String, String)> {
    let mut ids = BTreeSet::new();
    for a in &class.abilities {
        let on_target = matches!(a.target.as_str(), "ally" | "any");
        for e in &a.effects {
            if e.r#type == "status" && (e.affects == "allies" || (e.affects == "target" && on_target)) {
                ids.insert(e.status.as_str());
            }
        }
    }
    let mut out: Vec<(String, String)> = class
        .statuses
        .iter()
        .filter(|s| s.kind != "hidden" && ids.contains(s.id.as_str()))
        .map(|s| {
            let name = if s.name.is_empty() {
                s.id.clone()
            } else {
                s.name.clone()
            };
            (s.id.clone(), name)
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// What a spot shows on a cell: where, its colour, and its seconds left, or "" for a dot.
#[derive(Debug, Clone, PartialEq)]
pub struct SpotMark {
    pub spot: &'static str,
    pub color: Color32,
    pub text: String,
}

/// The spots a member's cell shows: each whose status you've put on them, from `held`, what they
/// hold, with `left` its seconds left, or None for one that never ends. `shown` is your
/// class's statuses a spot can show, as `spot_statuses` gives them; a spot whose status your
/// class no longer has shows nothing.
pub fn spots_on(
    held: &[ShownStatus],
    spots: &[GridSpot],
    shown: &[(String, String)],
    you: i64,
    left: impl Fn(&ShownStatus) -> Option<f64>,
) -> Vec<SpotMark> {
    let mut out = Vec::new();
    for (spot, _) in SPOTS {
        let Some(kept) = spots.iter().find(|s| s.spot == spot) else {
            continue;
        };
        let Some((_, name)) = shown.iter().find(|(id, _)| *id == kept.status) else {
            continue;
        };
        let Some(mine) = held.iter().find(|h| h.status == kept.status && h.from == you) else {
            continue;
        };
        let text = match (kept.show.as_str(), left(mine)) {
            // Counting up to the next whole second, so it's gone at 0.
            ("number", Some(left)) => format!("{}", left.max(0.0).ceil() as i64),
            _ => String::new(),
        };
        out.push(SpotMark {
            spot,
            color: parse_color(&kept.color).unwrap_or_else(|| status_color(name)),
            text,
        });
    }
    out
}

/// The spots with one changed: `status` "" empties it, and a colour that's the status's own is
/// left out, so it follows the status's.
pub fn with_spot(
    spots: &[GridSpot],
    spot: &str,
    status: &str,
    color: Option<Color32>,
    show: &str,
    shown: &[(String, String)],
) -> Vec<GridSpot> {
    let mut out: Vec<GridSpot> = spots.iter().filter(|s| s.spot != spot).cloned().collect();
    if status.is_empty() {
        return out;
    }
    let own = shown
        .iter()
        .find(|(id, _)| id == status)
        .map(|(_, name)| status_color(name));
    out.push(GridSpot {
        spot: spot.into(),
        status: status.into(),
        color: color
            .filter(|c| Some(*c) != own)
            .map(color_text)
            .unwrap_or_default(),
        show: if show == "number" { "number" } else { "dot" }.into(),
    });
    out
}
