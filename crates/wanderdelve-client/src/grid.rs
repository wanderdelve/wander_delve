//! The party grid: a compact grid of small cells, one for each member of your party, you
//! included, for scanning a group's health at a glance. Each cell fills with the member's health
//! in their class's colour and shows the first three letters of their name. It has a red border
//! while a mob attacks them and a white one while they're your target, and fades past `RANGE_FT`
//! or while they're away. Dots at its top left show the kinds of status on them you can cure. A
//! click targets them. The interface options turn it on, beside or in place of the party frames.

use std::collections::BTreeSet;

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use wanderdelve_protocol::messages::{Character, PartyMember, PartyStatusFromServer};
use wanderdelve_rules::combat::Class;

use crate::hud::Book;
use crate::looks::Looks;
use crate::scene::Scene;

/// How far you can help someone from, a first guess: past it their cell fades.
pub const RANGE_FT: f64 = 40.0;
pub const CELL_W: f32 = 64.0;
pub const CELL_H: f32 = 44.0;
const CELL_GAP: f32 = 3.0;
/// How many cells go in a row of the grid, or a column, before the next starts beside it.
pub const GROUP: usize = 5;
const NO_CLASS: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
const CELL_BACK: Color32 = Color32::from_rgba_premultiplied(17, 14, 19, 217);

/// The kinds of status a cure can take off someone, in the order their dots go, with their
/// colours.
pub const CURES: [(&str, Color32); 4] = [
    ("magic", Color32::from_rgb(0x4a, 0x9c, 0xff)),
    ("curse", Color32::from_rgb(0xb0, 0x5c, 0xe6)),
    ("poison", Color32::from_rgb(0x3c, 0xc2, 0x4a)),
    ("disease", Color32::from_rgb(0xc9, 0xa0, 0x3a)),
];

/// A cell's border: a mob attacking them comes before their being your target.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Border {
    #[default]
    None,
    Attacked,
    Targeted,
}

/// What a member's cell shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CellView {
    pub id: i64,
    pub name: String,
    /// Their health, as a share of their most.
    pub health: f32,
    pub color: Color32,
    /// "Away", "Dead" or "Ghost", or "" for none.
    pub text: String,
    /// away, dead, ghost, or "" for none.
    pub state: String,
    pub far: bool,
    pub border: Border,
    /// The kinds of status on them you can cure.
    pub cures: Vec<&'static str>,
    /// What the spots round its edge show.
    pub spots: Vec<crate::grid_spots::SpotMark>,
}

/// What's known of a member for their cell, beyond who they are.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen<'a> {
    /// Their last party status, if one's come.
    pub status: Option<&'a PartyStatusFromServer>,
    /// Them as drawn near you, or you yourself.
    pub drawn: Option<&'a Character>,
    pub you: bool,
    /// How far they are from you, None when they're not near.
    pub distance: Option<f64>,
    pub attacked: bool,
    pub targeted: bool,
    /// Their class's colour, once it's known.
    pub color: Option<Color32>,
    pub cures: &'a [&'static str],
    pub spots: &'a [crate::grid_spots::SpotMark],
}

/// A member's cell.
pub fn cell_view(member: &PartyMember, seen: Seen<'_>) -> CellView {
    let health = seen
        .drawn
        .map(|d| d.health)
        .or(seen.status.map(|s| s.health))
        .unwrap_or(0.0);
    let most = seen
        .drawn
        .map(|d| d.max_health)
        .or(seen.status.map(|s| s.max_health))
        .unwrap_or(0.0);
    let state = if !member.online {
        "away".to_string()
    } else if let Some(d) = seen.drawn {
        if d.ghost {
            "ghost".into()
        } else if d.dead {
            "dead".into()
        } else {
            String::new()
        }
    } else {
        seen.status.map_or(String::new(), |s| s.death.clone())
    };
    let gone = state == "dead" || state == "ghost";
    CellView {
        id: member.id,
        name: member.name.chars().take(3).collect(),
        health: if gone || most <= 0.0 {
            0.0
        } else {
            (health / most).clamp(0.0, 1.0) as f32
        },
        color: seen.color.unwrap_or(NO_CLASS),
        text: match state.as_str() {
            "away" => "Away",
            "dead" => "Dead",
            "ghost" => "Ghost",
            _ => "",
        }
        .to_string(),
        far: !seen.you && seen.distance.is_none_or(|d| d > RANGE_FT),
        border: if seen.attacked {
            Border::Attacked
        } else if seen.targeted {
            Border::Targeted
        } else {
            Border::None
        },
        cures: if gone { Vec::new() } else { seen.cures.to_vec() },
        spots: if gone { Vec::new() } else { seen.spots.to_vec() },
        state,
    }
}

/// The kinds of status your abilities can cure on someone else: those with a dispel that isn't
/// only on yourself, aimed at anyone but an enemy.
pub fn cure_kinds(class: &Class) -> BTreeSet<&'static str> {
    let mut kinds = BTreeSet::new();
    for a in class.abilities.iter().filter(|a| a.target != "enemy") {
        for e in a
            .effects
            .iter()
            .filter(|e| e.r#type == "dispel" && e.affects != "self")
        {
            for (kind, _) in CURES {
                if e.dispels.iter().any(|d| d == kind) {
                    kinds.insert(kind);
                }
            }
        }
    }
    kinds
}

/// The kinds among `kinds` that the statuses on `c` have, in `CURES` order, once each.
pub fn cures_held(c: &Character, book: &Book, kinds: &BTreeSet<&'static str>) -> Vec<&'static str> {
    let held: Vec<&str> = c
        .statuses
        .iter()
        .filter_map(|s| book.class(&s.class)?.status(&s.status))
        .map(|s| s.dispel.as_str())
        .collect();
    CURES
        .iter()
        .map(|(kind, _)| *kind)
        .filter(|kind| kinds.contains(kind) && held.contains(kind))
        .collect()
}

/// Every member's cell, in the party's order; none for a party of one or none.
pub fn cells(scene: &Scene, book: &Book, looks: &Looks) -> Vec<CellView> {
    let (Some(party), Some(you)) = (scene.party.as_ref(), scene.you.as_ref()) else {
        return Vec::new();
    };
    if party.members.len() < 2 {
        return Vec::new();
    }
    let kinds = book.class(&you.class).map(cure_kinds).unwrap_or_default();
    let shown = book
        .class(&you.class)
        .map(crate::grid_spots::spot_statuses)
        .unwrap_or_default();
    let here = scene.shown_at(you);
    party
        .members
        .iter()
        .map(|m| {
            let mine = m.id == you.id;
            let drawn = if mine { Some(you) } else { scene.near.get(&m.id) };
            let status = scene.party_status.get(&m.id);
            let class = drawn
                .map(|d| d.class.as_str())
                .or(status.map(|s| s.class.as_str()));
            let cures = drawn.map(|d| cures_held(d, book, &kinds)).unwrap_or_default();
            let spots = drawn
                .map(|d| {
                    crate::grid_spots::spots_on(&d.statuses, &scene.grid_spots, &shown, you.id, |s| {
                        scene.left(d.id, s)
                    })
                })
                .unwrap_or_default();
            cell_view(
                m,
                Seen {
                    status,
                    drawn,
                    you: mine,
                    distance: drawn.map(|d| {
                        let at = scene.shown_at(d);
                        crate::usable::distance(here, at)
                    }),
                    attacked: scene
                        .near
                        .values()
                        .any(|n| n.id < 0 && !n.dead && n.target == m.id),
                    targeted: you.target == m.id,
                    color: class.and_then(|c| looks.class_color(c)),
                    cures: &cures,
                    spots: &spots,
                },
            )
        })
        .collect()
}

/// Draws the cells from `at`, in a row or down a column, and gives where each is with its
/// member's id, for a click to target them.
pub fn draw(painter: &Painter, at: Pos2, cells: &[CellView], vertical: bool) -> Vec<(Rect, i64)> {
    let across = vec2(CELL_W + CELL_GAP, 0.0);
    let down = vec2(0.0, CELL_H + CELL_GAP);
    // A group of GROUP to a row, or to a column when it's vertical, and the next group beside.
    let (along, next) = if vertical { (down, across) } else { (across, down) };
    let mut out = Vec::new();
    for (k, c) in cells.iter().enumerate() {
        let spot = at + along * (k % GROUP) as f32 + next * (k / GROUP) as f32;
        let rect = Rect::from_min_size(spot, vec2(CELL_W, CELL_H));
        draw_cell(painter, rect, c);
        out.push((rect, c.id));
    }
    out
}

fn draw_cell(painter: &Painter, rect: Rect, c: &CellView) {
    let grey = matches!(c.state.as_str(), "away" | "dead" | "ghost");
    let faded = c.far || c.state == "away";
    let tone = |color: Color32| {
        let color = if grey {
            let [r, g, b, a] = color.to_array();
            let y = (0.3 * r as f32 + 0.59 * g as f32 + 0.11 * b as f32) as u8;
            Color32::from_rgba_premultiplied(y, y, y, a)
        } else {
            color
        };
        if faded { color.gamma_multiply(0.4) } else { color }
    };
    painter.rect_filled(rect, CornerRadius::same(3), tone(CELL_BACK));
    let fill = Rect::from_min_size(rect.min, vec2(rect.width() * c.health, rect.height()));
    painter.rect_filled(fill, CornerRadius::same(3), tone(c.color));
    let shadowed = |at: Pos2, text: &str, px: f32| {
        for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
            painter.text(
                at + d,
                Align2::CENTER_TOP,
                text,
                FontId::proportional(px),
                tone(Color32::from_black_alpha(200)),
            );
        }
        painter.text(
            at,
            Align2::CENTER_TOP,
            text,
            FontId::proportional(px),
            tone(Color32::WHITE),
        );
    };
    shadowed(pos2(rect.center().x, rect.top() + 12.0), &c.name, 12.0);
    if !c.text.is_empty() {
        shadowed(pos2(rect.center().x, rect.bottom() - 14.0), &c.text, 10.0);
    }
    for (k, kind) in c.cures.iter().enumerate() {
        let color = CURES
            .iter()
            .find(|(name, _)| name == kind)
            .map_or(Color32::WHITE, |(_, c)| *c);
        let center = rect.left_top() + vec2(3.0 + 3.5 + k as f32 * 9.0, 3.0 + 3.5);
        painter.circle(center, 3.5, tone(color), Stroke::new(1.0, Color32::BLACK));
    }
    for mark in &c.spots {
        draw_spot(painter, rect, mark, tone(mark.color));
    }
    let edge = match c.border {
        Border::Attacked => Stroke::new(2.0, Color32::from_rgb(0xe0, 0x3a, 0x30)),
        Border::Targeted => Stroke::new(2.0, Color32::WHITE),
        Border::None => Stroke::new(1.0, tone(Color32::from_white_alpha(51))),
    };
    painter.rect_stroke(rect, CornerRadius::same(3), edge, StrokeKind::Inside);
}

/// Where a spot sits on a cell: the middle of an edge or a corner, clockwise from the top.
pub fn spot_at(rect: Rect, spot: &str) -> Pos2 {
    let inset = 5.0;
    let (l, r) = (rect.left() + inset, rect.right() - inset);
    let (t, b) = (rect.top() + inset, rect.bottom() - inset);
    let (cx, cy) = (rect.center().x, rect.center().y);
    match spot {
        "top" => pos2(cx, t),
        "topRight" => pos2(r, t),
        "right" => pos2(r, cy),
        "bottomRight" => pos2(r, b),
        "bottom" => pos2(cx, b),
        "bottomLeft" => pos2(l, b),
        _ => pos2(l, cy),
    }
}

/// A spot's dot, or its seconds left in its colour.
fn draw_spot(painter: &Painter, rect: Rect, mark: &crate::grid_spots::SpotMark, color: Color32) {
    let at = spot_at(rect, mark.spot);
    if mark.text.is_empty() {
        painter.circle(at, 3.5, color, Stroke::new(1.0, Color32::BLACK));
        return;
    }
    let font = FontId::proportional(10.0);
    for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
        painter.text(
            at + d,
            Align2::CENTER_CENTER,
            &mark.text,
            font.clone(),
            Color32::BLACK,
        );
    }
    painter.text(at, Align2::CENTER_CENTER, &mark.text, font, color);
}
