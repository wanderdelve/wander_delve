//! The play HUD over the world's view, as the old client's `play/combat.js` lays it out: unit
//! frames for you, your target and its target along the top left, each a name, a health bar with
//! its absorb, and the statuses shown on it; and under yours, a small frame for each other member of
//! your party, as `play/partyFrames.js` has them.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use wanderdelve_protocol::messages::{Character, PartyMember, PartyStatusFromServer};
use wanderdelve_rules::combat::Class;

use crate::scene::Scene;

/// A frame's width, its padding, and the gap between frames, in points.
const FRAME_W: f32 = 190.0;
const PAD: f32 = 6.0;
const GAP: f32 = 12.0;
/// A health bar's height, and a status tile's side.
const HEALTH_H: f32 = 16.0;
const STATUS_PX: f32 = 18.0;

const FRAME_FILL: Color32 = Color32::from_rgba_premultiplied(7, 6, 10, 178);
const FRAME_EDGE: Color32 = Color32::from_rgba_premultiplied(64, 64, 64, 64);
const HEALTH_BACK: Color32 = Color32::from_rgb(0x30, 0x18, 0x18);
const HEALTH_FILL: Color32 = Color32::from_rgb(0x3c, 0x9a, 0x48);
const ABSORB_FILL: Color32 = Color32::from_rgba_premultiplied(153, 153, 166, 166);
const STATUS_BACK: Color32 = Color32::from_rgb(0x14, 0x14, 0x1c);
const BUFF_EDGE: Color32 = Color32::from_rgb(0x4a, 0x90, 0xf0);
const DEBUFF_EDGE: Color32 = Color32::from_rgb(0xe0, 0x48, 0x48);
/// The sweep over a status as its time runs down.
const SWEEP: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 153);

/// How much higher than you a mob is before its name shows as dangerous.
const DANGER_GAP: i64 = 3;

/// What the HUD calls the world's abilities and statuses, from its classes.
#[derive(Debug, Default, Clone)]
pub struct Book {
    /// Each status's name and kind, by class and id.
    statuses: HashMap<(String, String), (String, String)>,
}

impl Book {
    pub fn of(classes: &[Arc<Class>]) -> Book {
        let mut statuses = HashMap::new();
        for class in classes {
            for s in &class.statuses {
                statuses.insert((class.id.clone(), s.id.clone()), (s.name.clone(), s.kind.clone()));
            }
        }
        Book { statuses }
    }

    /// A status's name and kind, by its class and id; its id, a buff, for one it hasn't got.
    pub fn status(&self, class: &str, id: &str) -> (String, String) {
        self.statuses
            .get(&(class.to_string(), id.to_string()))
            .cloned()
            .unwrap_or_else(|| (id.to_string(), "buff".into()))
    }
}

/// The letters a tile shows for something with no icon: the first of its first two words, or
/// the first two of its one.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let letters: String = match words.as_slice() {
        [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect(),
        [a] => a.chars().take(2).collect(),
        [] => "?".into(),
    };
    letters.to_uppercase()
}

/// The colour a unit's name shows in: players blue; mobs by how they take you, hostile ones
/// orange when they're well over your level.
pub fn name_color(unit: &Character, your_level: i64) -> Color32 {
    if !unit.npc {
        return Color32::from_rgb(0x4d, 0xb8, 0xff);
    }
    match unit.reaction.as_str() {
        "friendly" => Color32::from_rgb(0, 0xff, 0),
        "neutral" => Color32::from_rgb(0xff, 0xff, 0),
        _ if unit.level - your_level >= DANGER_GAP => Color32::from_rgb(0xff, 0x80, 0),
        _ => Color32::from_rgb(0xff, 0, 0),
    }
}

/// A status as its tile shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusView {
    pub letters: String,
    pub stacks: i64,
    pub debuff: bool,
    /// How much of its time has run, 0 to 1, for one that runs out.
    pub run: Option<f32>,
}

/// A unit's frame as it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameView {
    pub name: String,
    pub color: Color32,
    /// Its health and absorb, as shares of its most health.
    pub health: f32,
    pub absorb: f32,
    pub text: String,
    pub statuses: Vec<StatusView>,
}

/// Unit `unit`'s frame, `your_level` yours, its statuses' names from `book`.
pub fn frame_view(scene: &Scene, book: &Book, unit: &Character, your_level: i64) -> FrameView {
    let most = unit.max_health.max(0.0);
    let share = |v: f64| {
        if most > 0.0 {
            (v / most).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    };
    let name = if unit.level > 0 {
        format!("{} ({})", unit.name, unit.level)
    } else {
        unit.name.clone()
    };
    let statuses = unit
        .statuses
        .iter()
        .filter_map(|s| {
            let (name, kind) = book.status(&s.class, &s.status);
            if kind == "hidden" {
                return None;
            }
            let run = scene
                .left(unit.id, s)
                .map(|left| (1.0 - left / s.lasts.max(1e-9)).clamp(0.0, 1.0) as f32);
            Some(StatusView {
                letters: initials(&name),
                stacks: s.stacks,
                debuff: kind == "debuff",
                run,
            })
        })
        .collect();
    FrameView {
        name,
        color: name_color(unit, your_level),
        health: share(unit.health),
        absorb: share(unit.absorb),
        text: if most > 0.0 {
            format!("{} / {}", unit.health.round(), most.round())
        } else {
            String::new()
        },
        statuses,
    }
}

/// How tall a frame is with `statuses` statuses, rowed to its width.
fn frame_height(statuses: usize) -> f32 {
    let per_row = ((FRAME_W - 2.0 * PAD + 3.0) / (STATUS_PX + 3.0)).floor().max(1.0) as usize;
    let rows = statuses.div_ceil(per_row);
    PAD * 2.0 + 16.0 + 3.0 + HEALTH_H + rows as f32 * (STATUS_PX + 3.0) + if rows > 0 { 1.0 } else { 0.0 }
}

/// Draws a frame with its top left at `at`, and gives the rect it covers.
pub fn draw_frame(painter: &Painter, at: Pos2, view: &FrameView) -> Rect {
    let rect = Rect::from_min_size(at, vec2(FRAME_W, frame_height(view.statuses.len())));
    painter.rect(
        rect,
        CornerRadius::same(4),
        FRAME_FILL,
        Stroke::new(1.0, FRAME_EDGE),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(PAD);
    painter.text(
        inner.left_top(),
        Align2::LEFT_TOP,
        &view.name,
        FontId::proportional(14.0),
        view.color,
    );
    let bar = Rect::from_min_size(inner.left_top() + vec2(0.0, 19.0), vec2(inner.width(), HEALTH_H));
    painter.rect_filled(bar, CornerRadius::same(2), HEALTH_BACK);
    let fill = Rect::from_min_size(bar.min, vec2(bar.width() * view.health, bar.height()));
    painter.rect_filled(fill, CornerRadius::same(2), HEALTH_FILL);
    if view.absorb > 0.0 {
        let from = bar.min.x + bar.width() * view.health;
        let to = (from + bar.width() * view.absorb).min(bar.max.x);
        painter.rect_filled(Rect::from_x_y_ranges(from..=to, bar.y_range()), 0.0, ABSORB_FILL);
    }
    painter.text(
        bar.center(),
        Align2::CENTER_CENTER,
        &view.text,
        FontId::proportional(11.0),
        Color32::WHITE,
    );
    let mut spot = pos2(inner.left(), bar.bottom() + 4.0);
    for s in &view.statuses {
        if spot.x + STATUS_PX > inner.right() + 0.5 {
            spot = pos2(inner.left(), spot.y + STATUS_PX + 3.0);
        }
        draw_status(painter, Rect::from_min_size(spot, Vec2::splat(STATUS_PX)), s);
        spot.x += STATUS_PX + 3.0;
    }
    rect
}

/// A status's tile: its letters, a sweep over the share of its time that's run, and its stacks.
fn draw_status(painter: &Painter, tile: Rect, s: &StatusView) {
    painter.rect_filled(tile, CornerRadius::same(3), STATUS_BACK);
    painter.text(
        tile.center(),
        Align2::CENTER_CENTER,
        &s.letters,
        FontId::proportional(9.0),
        Color32::WHITE,
    );
    if let Some(run) = s.run.filter(|r| *r > 0.0) {
        sweep(painter, tile, run);
    }
    if s.stacks > 1 {
        painter.text(
            tile.right_bottom() + vec2(-1.0, 0.0),
            Align2::RIGHT_BOTTOM,
            s.stacks.to_string(),
            FontId::proportional(9.0),
            Color32::WHITE,
        );
    }
    let edge = if s.debuff { DEBUFF_EDGE } else { BUFF_EDGE };
    painter.rect_stroke(
        tile,
        CornerRadius::same(3),
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
}

/// Darkens the share `run` of a tile, clockwise from twelve o'clock, as a clock's hand sweeps.
pub fn sweep(painter: &Painter, tile: Rect, run: f32) {
    let c = tile.center();
    let r = tile.width().max(tile.height());
    let steps = (run * 32.0).ceil().max(1.0) as usize;
    let mut points = vec![c];
    for k in 0..=steps {
        let t = run * k as f32 / steps as f32 * std::f32::consts::TAU;
        points.push(pos2(c.x + t.sin() * r, c.y - t.cos() * r));
    }
    // Fanned out from the middle, clipped to the tile.
    let clipped = painter.with_clip_rect(tile.intersect(painter.clip_rect()));
    for pair in points[1..].windows(2) {
        clipped.add(egui::Shape::convex_polygon(
            vec![c, pair[0], pair[1]],
            SWEEP,
            Stroke::NONE,
        ));
    }
}

/// A party frame's width and its health bar's height.
const PARTY_W: f32 = 150.0;
const PARTY_HEALTH_H: f32 = 12.0;
const PARTY_FILL: Color32 = Color32::from_rgb(0x3f, 0xa3, 0x4d);
const PARTY_GREY: Color32 = Color32::from_rgb(0x77, 0x77, 0x77);

/// A party member's frame as it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PartyView {
    pub id: i64,
    pub name: String,
    /// "away", "dead", "ghost", or empty while they're online and alive.
    pub state: String,
    pub health: f32,
    pub text: String,
    /// Their main resource's share and colour, while they're online.
    pub resource: Option<(f32, Color32)>,
    /// Where they are when they're out of sight: "in <zone>" or "far off".
    pub place: String,
}

/// The colour of a resource's bar, by its kind.
fn resource_color(kind: &str) -> Color32 {
    match kind {
        "mana" => Color32::from_rgb(0x3b, 0x6f, 0xd8),
        "rage" => Color32::from_rgb(0xc0, 0x39, 0x2b),
        "energy" => Color32::from_rgb(0xe8, 0xc4, 0x3a),
        "focus" => Color32::from_rgb(0xd9, 0x8a, 0x2b),
        _ => Color32::from_rgb(0xcc, 0xcc, 0xdd),
    }
}

/// Member `member`'s frame, from their last status if any, `near` whether they're near you.
pub fn party_view(member: &PartyMember, status: Option<&PartyStatusFromServer>, near: bool) -> PartyView {
    let most = status.map_or(0.0, |s| s.max_health);
    let health = status.map_or(0.0, |s| s.health);
    let state = if !member.online {
        "away".to_string()
    } else {
        status.map_or(String::new(), |s| s.death.clone())
    };
    let text = match state.as_str() {
        "away" => "Away".to_string(),
        "dead" => "Dead".to_string(),
        "ghost" => "Ghost".to_string(),
        _ if most > 0.0 => format!("{} / {}", health.round(), most.round()),
        _ => String::new(),
    };
    let resource = status
        .and_then(|s| s.resource.as_ref())
        .filter(|_| member.online)
        .map(|r| {
            let share = if r.max > 0.0 {
                (r.have / r.max).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            (share, resource_color(&r.kind))
        });
    let place = match status {
        Some(s) if member.online && !near && s.zone.is_empty() => "far off".to_string(),
        Some(s) if member.online && !near => format!("in {}", s.zone),
        _ => String::new(),
    };
    PartyView {
        id: member.id,
        name: match status.filter(|s| s.level > 0) {
            Some(s) => format!("{} ({})", member.name, s.level),
            None => member.name.clone(),
        },
        state,
        health: if most > 0.0 {
            (health / most).clamp(0.0, 1.0) as f32
        } else {
            0.0
        },
        text,
        resource,
        place,
    }
}

/// Draws a party frame with its top left at `at`, and gives the rect it covers.
fn draw_party(painter: &Painter, at: Pos2, view: &PartyView) -> Rect {
    let h = 4.0 * 2.0
        + 15.0
        + 3.0
        + PARTY_HEALTH_H
        + if view.resource.is_some() { 6.0 } else { 0.0 }
        + if view.place.is_empty() { 0.0 } else { 14.0 };
    let rect = Rect::from_min_size(at, vec2(PARTY_W, h));
    let faded = !view.state.is_empty();
    let fade = |c: Color32| if faded { c.gamma_multiply(0.55) } else { c };
    painter.rect(
        rect,
        CornerRadius::same(4),
        fade(FRAME_FILL),
        Stroke::new(1.0, fade(FRAME_EDGE)),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(6.0, 4.0));
    painter.text(
        inner.left_top(),
        Align2::LEFT_TOP,
        &view.name,
        FontId::proportional(12.0),
        fade(Color32::from_gray(0xee)),
    );
    let bar = Rect::from_min_size(
        inner.left_top() + vec2(0.0, 18.0),
        vec2(inner.width(), PARTY_HEALTH_H),
    );
    painter.rect_filled(bar, CornerRadius::same(2), fade(Color32::from_white_alpha(26)));
    let fill = if matches!(view.state.as_str(), "away" | "ghost") {
        PARTY_GREY
    } else {
        PARTY_FILL
    };
    painter.rect_filled(
        Rect::from_min_size(bar.min, vec2(bar.width() * view.health, bar.height())),
        CornerRadius::same(2),
        fade(fill),
    );
    painter.text(
        bar.center(),
        Align2::CENTER_CENTER,
        &view.text,
        FontId::proportional(10.0),
        fade(Color32::WHITE),
    );
    let mut y = bar.bottom();
    if let Some((share, color)) = view.resource {
        let back = Rect::from_min_size(pos2(bar.left(), y + 2.0), vec2(bar.width(), 4.0));
        painter.rect_filled(back, CornerRadius::same(2), fade(Color32::from_white_alpha(26)));
        painter.rect_filled(
            Rect::from_min_size(back.min, vec2(back.width() * share, back.height())),
            CornerRadius::same(2),
            fade(color),
        );
        y = back.bottom();
    }
    if !view.place.is_empty() {
        painter.text(
            pos2(bar.left(), y + 2.0),
            Align2::LEFT_TOP,
            &view.place,
            FontId::proportional(10.0),
            fade(Color32::from_gray(0xaa)),
        );
    }
    rect
}

/// The frames along the top left of the view `view`: yours, then your target's and its
/// target's, each beside the last, and your party's under yours. Gives where each party frame
/// is, with its member's id, for a click to target them.
pub fn frames(painter: &Painter, view: Rect, scene: &Scene, book: &Book) -> Vec<(Rect, i64)> {
    let Some(you) = scene.you.as_ref() else {
        return Vec::new();
    };
    let mut at = view.left_top() + vec2(GAP, GAP);
    let mut shown = vec![you];
    if let Some(target) = scene.unit(you.target).filter(|_| you.target != 0) {
        shown.push(target);
        if target.target != 0
            && let Some(tot) = scene.unit(target.target)
        {
            shown.push(tot);
        }
    }
    let mut below = at.y;
    for (k, unit) in shown.into_iter().enumerate() {
        let rect = draw_frame(painter, at, &frame_view(scene, book, unit, you.level));
        if k == 0 {
            below = rect.bottom() + GAP;
        }
        at.x = rect.right() + GAP;
    }
    let mut party = Vec::new();
    let mut at = pos2(view.left() + GAP, below);
    for member in scene
        .party
        .iter()
        .flat_map(|p| &p.members)
        .filter(|m| m.id != you.id)
    {
        let near = scene.near.contains_key(&member.id);
        let rect = draw_party(
            painter,
            at,
            &party_view(member, scene.party_status.get(&member.id), near),
        );
        party.push((rect, member.id));
        at.y = rect.bottom() + 4.0;
    }
    party
}
