//! Marks over targets, as a party sets them (#715): the numbers 1 to 9, white on a dark shield,
//! for a kill order; the leader's attack order, a red arrow pointing down; and six symbols, each
//! in its own colour. Every one is drawn in flat shapes with a dark edge, to read on anything,
//! over nameplates and on frames.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// Each mark's id, as the server has them, and its name.
pub const MARKS: [(&str, &str); 16] = [
    ("1", "1"),
    ("2", "2"),
    ("3", "3"),
    ("4", "4"),
    ("5", "5"),
    ("6", "6"),
    ("7", "7"),
    ("8", "8"),
    ("9", "9"),
    ("attack", "Attack"),
    ("skull", "Skull"),
    ("cross", "Cross"),
    ("star", "Star"),
    ("ring", "Ring"),
    ("moon", "Moon"),
    ("flame", "Flame"),
];

/// The symbols, in the order their keys take them.
pub const SYMBOLS: [&str; 6] = ["skull", "cross", "star", "ring", "moon", "flame"];

/// The mark only a party's leader can set.
pub const ATTACK: &str = "attack";

/// What a marking key asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAsk {
    /// Opens the marker menu on your target.
    Menu,
    /// Puts this mark over your target.
    Set(&'static str),
    /// Clears your target's mark.
    Clear,
    /// Clears every mark.
    ClearAll,
}

/// The marking keys' actions, as key settings list them: the menu, each mark, then clearing.
/// Ctrl and a digit set the numbers, Ctrl, Shift and a digit the symbols, and Ctrl and the key
/// left of 1 opens the menu. The attack order and clearing have no keys till you give them some.
pub fn key_actions() -> Vec<(String, String, String)> {
    let mut out = vec![("markMenu".into(), "Marker menu".into(), "Ctrl+Backquote".into())];
    for (id, name) in MARKS {
        let (label, key) = match SYMBOLS.iter().position(|s| *s == id) {
            Some(k) => (
                format!("Mark {}", name.to_lowercase()),
                format!("Ctrl+Shift+Digit{}", k + 1),
            ),
            None if id == ATTACK => ("Order an attack".into(), String::new()),
            None => (format!("Mark {name}"), format!("Ctrl+Digit{id}")),
        };
        out.push((format!("mark.{id}"), label, key));
    }
    out.push(("markClear".into(), "Clear target's mark".into(), String::new()));
    out.push(("markClearAll".into(), "Clear all marks".into(), String::new()));
    out
}

/// What key action `action` asks of marks, if it's a marking key's.
pub fn key_ask(action: &str) -> Option<KeyAsk> {
    match action {
        "markMenu" => Some(KeyAsk::Menu),
        "markClear" => Some(KeyAsk::Clear),
        "markClearAll" => Some(KeyAsk::ClearAll),
        _ => {
            let id = action.strip_prefix("mark.")?;
            MARKS.iter().find(|m| m.0 == id).map(|m| KeyAsk::Set(m.0))
        }
    }
}

/// Mark `id`'s name, if it's one.
pub fn name_of(id: &str) -> Option<&'static str> {
    MARKS.iter().find(|m| m.0 == id).map(|m| m.1)
}

const EDGE: Color32 = Color32::from_black_alpha(210);
const SHIELD: Color32 = Color32::from_rgb(0x2a, 0x2f, 0x3a);
const SHIELD_RIM: Color32 = Color32::from_rgb(0xd9, 0xb8, 0x5c);
const ATTACK_RED: Color32 = Color32::from_rgb(0xe8, 0x3a, 0x2e);
const BONE: Color32 = Color32::from_rgb(0xee, 0xe8, 0xda);
const CROSS_RED: Color32 = Color32::from_rgb(0xd8, 0x2c, 0x3c);
const STAR_YELLOW: Color32 = Color32::from_rgb(0xff, 0xdc, 0x3a);
const RING_GREEN: Color32 = Color32::from_rgb(0x4c, 0xd0, 0x5a);
const MOON_BLUE: Color32 = Color32::from_rgb(0x9c, 0xc8, 0xff);
const FLAME_ORANGE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x1e);
const FLAME_CORE: Color32 = Color32::from_rgb(0xff, 0xe0, 0x6a);

/// Draws mark `id` `r` round `center`. An id that isn't a mark draws nothing.
pub fn paint(painter: &Painter, center: Pos2, r: f32, id: &str) {
    let edge = Stroke::new((r * 0.18).max(1.5), EDGE);
    match id {
        ATTACK => arrow(painter, center, r, edge),
        "skull" => skull(painter, center, r, edge),
        "cross" => cross(painter, center, r),
        "star" => {
            let points = crate::hud::star_points(center, r);
            filled(painter, center, &points, STAR_YELLOW, edge);
        }
        "ring" => {
            painter.circle_stroke(center, r * 0.75, Stroke::new(r * 0.5, EDGE));
            painter.circle_stroke(center, r * 0.75, Stroke::new(r * 0.32, RING_GREEN));
        }
        "moon" => moon(painter, center, r, edge),
        "flame" => {
            let outer = flame_points(center, r);
            painter.add(Shape::convex_polygon(outer, FLAME_ORANGE, edge));
            let inner = flame_points(center + vec2(0.0, r * 0.3), r * 0.5);
            painter.add(Shape::convex_polygon(inner, FLAME_CORE, Stroke::NONE));
        }
        n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && n != "0" => number(painter, center, r, n),
        _ => {}
    }
}

/// A frame's mark, as a badge over its top right corner.
pub fn badge(painter: &Painter, frame: Rect, id: Option<&String>) {
    if let Some(id) = id {
        paint(painter, badge_at(frame), BADGE_R, id);
    }
}

/// How big a frame's badge is round its middle, and how big the button over it, for a finger.
const BADGE_R: f32 = 9.0;
const BUTTON: f32 = 28.0;

fn badge_at(frame: Rect) -> Pos2 {
    frame.right_top() + vec2(-4.0, 4.0)
}

/// The target frame's mark button, over its badge: a click on it opens the marker menu.
pub fn button_of(frame: Rect) -> Rect {
    Rect::from_center_size(badge_at(frame), vec2(BUTTON, BUTTON))
}

/// Where a frame with no mark has its badge, a faint empty shield, to show where to click.
pub fn empty_badge(painter: &Painter, frame: Rect) {
    let (center, r) = (badge_at(frame), BADGE_R);
    let points = vec![
        center + vec2(-r * 0.85, -r * 0.9),
        center + vec2(r * 0.85, -r * 0.9),
        center + vec2(r * 0.85, r * 0.15),
        center + vec2(0.0, r),
        center + vec2(-r * 0.85, r * 0.15),
    ];
    painter.add(Shape::convex_polygon(
        points.clone(),
        Color32::from_black_alpha(90),
        Stroke::new(2.5, EDGE),
    ));
    painter.add(Shape::closed_line(
        points,
        Stroke::new(1.0, Color32::from_white_alpha(110)),
    ));
}

/// A number, white and bold on a dark shield with a gold rim.
fn number(painter: &Painter, center: Pos2, r: f32, n: &str) {
    let points = vec![
        center + vec2(-r * 0.85, -r * 0.9),
        center + vec2(r * 0.85, -r * 0.9),
        center + vec2(r * 0.85, r * 0.15),
        center + vec2(0.0, r),
        center + vec2(-r * 0.85, r * 0.15),
    ];
    painter.add(Shape::convex_polygon(
        points.clone(),
        SHIELD,
        Stroke::new(r * 0.3, EDGE),
    ));
    painter.add(Shape::closed_line(
        points,
        Stroke::new((r * 0.12).max(1.0), SHIELD_RIM),
    ));
    let font = FontId::proportional(r * 1.45);
    let at = center + vec2(0.0, -r * 0.05);
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
        painter.text(at + d * (r * 0.08), Align2::CENTER_CENTER, n, font.clone(), EDGE);
    }
    painter.text(at, Align2::CENTER_CENTER, n, font, Color32::WHITE);
}

/// An arrow pointing down at its target, as a shaft over a head.
fn arrow(painter: &Painter, center: Pos2, r: f32, edge: Stroke) {
    let outline = vec![
        center + vec2(-r * 0.32, -r),
        center + vec2(r * 0.32, -r),
        center + vec2(r * 0.32, 0.0),
        center + vec2(r * 0.85, 0.0),
        center + vec2(0.0, r),
        center + vec2(-r * 0.85, 0.0),
        center + vec2(-r * 0.32, 0.0),
    ];
    painter.add(Shape::closed_line(outline, edge));
    let shaft = Rect::from_min_max(center + vec2(-r * 0.32, -r), center + vec2(r * 0.32, r * 0.05));
    painter.rect_filled(shaft, 0.0, ATTACK_RED);
    let head = vec![
        center + vec2(r * 0.85, 0.0),
        center + vec2(0.0, r),
        center + vec2(-r * 0.85, 0.0),
    ];
    painter.add(Shape::convex_polygon(head, ATTACK_RED, Stroke::NONE));
}

/// A skull: a round crown over a jaw, with dark eyes and a nose.
fn skull(painter: &Painter, center: Pos2, r: f32, edge: Stroke) {
    let crown = center + vec2(0.0, -r * 0.18);
    let jaw = Rect::from_center_size(center + vec2(0.0, r * 0.55), vec2(r * 1.0, r * 0.6));
    painter.circle(crown, r * 0.8, BONE, edge);
    painter.rect(jaw, r * 0.15, BONE, edge, egui::StrokeKind::Outside);
    painter.circle_filled(crown, r * 0.8 - edge.width * 0.5, BONE);
    // Filled again without their edges, so the jaw joins the crown with no line between.
    painter.rect_filled(jaw, r * 0.15, BONE);
    for x in [-0.33, 0.33] {
        painter.circle_filled(crown + vec2(r * x, r * 0.05), r * 0.24, EDGE);
    }
    let nose = vec![
        center + vec2(0.0, r * 0.12),
        center + vec2(r * 0.12, r * 0.36),
        center + vec2(-r * 0.12, r * 0.36),
    ];
    painter.add(Shape::convex_polygon(nose, EDGE, Stroke::NONE));
    for x in [-0.25, 0.0, 0.25] {
        let a = center + vec2(r * x, r * 0.62);
        painter.line_segment(
            [a, a + vec2(0.0, r * 0.22)],
            Stroke::new((r * 0.08).max(1.0), EDGE),
        );
    }
}

/// A cross, two thick bars corner to corner.
fn cross(painter: &Painter, center: Pos2, r: f32) {
    let d = r * 0.72;
    let bars = [
        [center + vec2(-d, -d), center + vec2(d, d)],
        [center + vec2(d, -d), center + vec2(-d, d)],
    ];
    for bar in bars {
        painter.line_segment(bar, Stroke::new(r * 0.6, EDGE));
    }
    for bar in bars {
        painter.line_segment(bar, Stroke::new(r * 0.38, CROSS_RED));
    }
}

/// A crescent opening right: the edge of a circle of radius `r` round `center` where a circle
/// bitten out of its right side hasn't taken it, and the bite's edge inside it. Gives the outer
/// arc and the inner, each from the top horn to the bottom one, as many points in each.
pub fn crescent(center: Pos2, r: f32) -> (Vec<Pos2>, Vec<Pos2>) {
    let (bite, bite_r) = (center + vec2(r * 0.5, 0.0), r * 0.78);
    // Where the circles cross: along the line between their middles, and either side of it.
    let d = bite.x - center.x;
    let along = (d * d + r * r - bite_r * bite_r) / (2.0 * d);
    let half = (r * r - along * along).max(0.0).sqrt();
    let (top, bottom) = (center + vec2(along, -half), center + vec2(along, half));
    let angle = |from: Pos2, p: Pos2| (p.y - from.y).atan2(p.x - from.x);
    let arc = |from: Pos2, radius: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=STEPS)
            .map(|k| {
                let a = a0 + (a1 - a0) * k as f32 / STEPS as f32;
                from + vec2(a.cos(), a.sin()) * radius
            })
            .collect()
    };
    let tau = std::f32::consts::TAU;
    // The outer arc goes the long way round, by the left; the inner the short way, by the bite's left.
    let (o0, o1) = (angle(center, top), angle(center, bottom));
    let outer = arc(center, r, o0, o1 - tau);
    let (i0, i1) = (angle(bite, top), angle(bite, bottom));
    let inner = arc(bite, bite_r, i0, if i1 > i0 { i1 - tau } else { i1 });
    (outer, inner)
}

/// How many steps each of a crescent's arcs takes.
const STEPS: usize = 16;

/// Fills a crescent, as a strip between its arcs, with an edge round it.
fn moon(painter: &Painter, center: Pos2, r: f32, edge: Stroke) {
    let (outer, inner) = crescent(center, r);
    let mut ring: Vec<Pos2> = outer.clone();
    ring.extend(inner.iter().rev());
    painter.add(Shape::closed_line(ring, edge));
    let mut mesh = egui::Mesh::default();
    for (o, i) in outer.iter().zip(&inner) {
        mesh.colored_vertex(*o, MOON_BLUE);
        mesh.colored_vertex(*i, MOON_BLUE);
    }
    for k in 0..STEPS as u32 {
        let (a, b, c, d) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
        mesh.add_triangle(a, b, c);
        mesh.add_triangle(b, d, c);
    }
    painter.add(Shape::mesh(mesh));
}

/// A flame: a drop, round at the bottom and pointed at the top.
fn flame_points(center: Pos2, r: f32) -> Vec<Pos2> {
    let base = center + vec2(0.0, r * 0.3);
    let mut out = vec![center + vec2(0.0, -r)];
    for k in 0..=12 {
        let a = std::f32::consts::PI * (-0.15 + 1.3 * k as f32 / 12.0);
        out.push(base + vec2(a.cos(), a.sin()) * (r * 0.68));
    }
    out
}

/// Fills a shape that needn't be convex as a fan from `middle`, with an edge round it.
fn filled(painter: &Painter, middle: Pos2, points: &[Pos2], color: Color32, edge: Stroke) {
    painter.add(Shape::closed_line(points.to_vec(), edge));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(middle, color);
    for p in points {
        mesh.colored_vertex(*p, color);
    }
    let n = points.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// Where a nameplate's mark goes: over its name, clear of anything else drawn over it.
pub fn over_name(name_at: Pos2, size: f32, raised: bool) -> Pos2 {
    let up = if raised { 4.2 } else { 2.2 };
    pos2(name_at.x, name_at.y - size * up)
}

#[cfg(test)]
#[path = "target_marks_tests.rs"]
mod tests;
