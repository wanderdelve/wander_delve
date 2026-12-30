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

use crate::scene::{Answer, Scene};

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
    classes: Vec<Arc<Class>>,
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
        Book {
            classes: classes.to_vec(),
            statuses,
        }
    }

    /// Reads `class` as a character made as `origin` plays it, as the server does: with the
    /// origin's abilities, statuses and passives after the class's own.
    pub fn play_as(&mut self, class: &str, origin: Option<&wanderdelve_world::Origin>) {
        let Some(k) = self.classes.iter().position(|c| c.id == class) else {
            return;
        };
        let played = wanderdelve_world::class_as(&self.classes[k], origin);
        for s in &played.statuses {
            self.statuses
                .entry((played.id.clone(), s.id.clone()))
                .or_insert_with(|| (s.name.clone(), s.kind.clone()));
        }
        self.classes[k] = played;
    }

    /// A class, by id.
    pub fn class(&self, id: &str) -> Option<&Class> {
        self.classes.iter().find(|c| c.id == id).map(|c| c.as_ref())
    }

    /// An ability's name and its schools, by its class and id; a system action's name; or its
    /// id and none, for one it hasn't got.
    pub fn ability(&self, class: &str, id: &str) -> (String, Vec<String>) {
        if id == crate::bars::ATTACK {
            return ("Attack".into(), Vec::new());
        }
        if let Some(name) = crate::system_actions::name_of(id) {
            return (name.into(), Vec::new());
        }
        match self.class(class).and_then(|c| c.ability(id)) {
            Some(a) => {
                let mut schools = a.schools.clone();
                if !a.school.is_empty() && !schools.contains(&a.school) {
                    schools.push(a.school.clone());
                }
                (a.name.clone(), schools)
            }
            None => (id.to_string(), Vec::new()),
        }
    }

    /// What an ability or status is called, by its class and id: an ability's name, else a
    /// status's, else its id.
    pub fn name_of(&self, class: &str, id: &str) -> String {
        if let Some(a) = self.class(class).and_then(|c| c.ability(id)) {
            return a.name.clone();
        }
        self.status(class, id).0
    }

    /// The icon an ability shows, by its class and id, or a status's where it has no such ability,
    /// and the colours it's drawn in: its own, or white. None for one it hasn't got, which shows
    /// its initials.
    pub fn icon(&self, class: &str, id: &str) -> (String, crate::icons::Tint) {
        let c = self.class(class);
        let (icon, colors) = match (c.and_then(|c| c.ability(id)), c.and_then(|c| c.status(id))) {
            (Some(a), _) => (&a.icon, &a.icon_colors),
            (None, Some(s)) => (&s.icon, &s.icon_colors),
            (None, None) => return (String::new(), Color32::WHITE.into()),
        };
        let tint = crate::icons::Tint::of(colors).unwrap_or_else(|| Color32::WHITE.into());
        (icon.clone(), tint)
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
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatusView {
    /// Its class and id, its name, and the seconds it has left, if it runs out.
    pub class: String,
    pub id: String,
    pub name: String,
    pub left: Option<f64>,
    pub letters: String,
    /// The icon it shows in place of its letters, and the colours it's drawn in.
    pub icon: String,
    pub tint: crate::icons::Tint,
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
    /// A line under its bar, such as who it's fighting, "" for none.
    pub under: String,
    /// Its main resource's share and colour, under its health, for your own frame.
    pub resource: Option<(f32, Color32)>,
    /// The stars after its name, for a rare, elite or boss mob.
    pub marks: Vec<Mark>,
    /// The mark your party's put over it, if any, as a badge on its corner.
    pub target_mark: Option<String>,
}

/// A star after a mob's name and level, for how it ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A rare mob's: a star's outline.
    Rare,
    /// An elite mob's: a gold star.
    Elite,
    /// A boss's: a gold star in a ring.
    Boss,
}

/// The stars a unit's frame shows after its name: a rare's outline first, then an elite's or a
/// boss's.
pub fn marks_of(unit: &Character) -> Vec<Mark> {
    let mut marks = Vec::new();
    if unit.rare {
        marks.push(Mark::Rare);
    }
    match unit.classification.as_str() {
        "elite" => marks.push(Mark::Elite),
        "boss" => marks.push(Mark::Boss),
        _ => {}
    }
    marks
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
            let left = scene.left(unit.id, s);
            let run = left.map(|left| (1.0 - left / s.lasts.max(1e-9)).clamp(0.0, 1.0) as f32);
            let (icon, tint) = book.icon(&s.class, &s.status);
            Some(StatusView {
                icon,
                tint,
                class: s.class.clone(),
                id: s.status.clone(),
                left,
                letters: initials(&name),
                name,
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
        under: String::new(),
        resource: None,
        marks: marks_of(unit),
        target_mark: scene.marks.get(&unit.id).cloned(),
    }
}

/// Your main resource, the first of your class's that isn't points, as party frames show
/// others': how full it is and its colour.
pub fn your_resource(scene: &Scene, book: &Book) -> Option<(f32, Color32)> {
    let you = scene.you.as_ref()?;
    let class = book.class(&you.class)?;
    let main = class
        .resources_for(&scene.build.specialization)
        .into_iter()
        .find(|r| r.kind != "points")?;
    let have = scene.resources.get(&main.key).copied().unwrap_or_default();
    let most = scene.max_resources.get(&main.key).copied().unwrap_or_default();
    let share = if most > 0.0 {
        (have / most).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    Some((share, resource_color(&main.kind)))
}

/// How the unit frames look: boxed, with numbers on their bars, or minimal, with no box, smaller
/// text and thin bars, hiding less of the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameLook {
    pub boxed: bool,
    pub width: f32,
    pub pad: f32,
    pub name_px: f32,
    pub health_h: f32,
    pub party_width: f32,
    pub party_health_h: f32,
}

impl FrameLook {
    pub const FULL: FrameLook = FrameLook {
        boxed: true,
        width: FRAME_W,
        pad: PAD,
        name_px: 14.0,
        health_h: HEALTH_H,
        party_width: PARTY_W,
        party_health_h: PARTY_HEALTH_H,
    };
    pub const MINIMAL: FrameLook = FrameLook {
        boxed: false,
        width: 140.0,
        pad: 0.0,
        name_px: 11.0,
        health_h: 5.0,
        party_width: 110.0,
        party_health_h: 5.0,
    };

    /// The look for the minimal frames option.
    pub fn of(minimal: bool) -> FrameLook {
        if minimal {
            FrameLook::MINIMAL
        } else {
            FrameLook::FULL
        }
    }

    /// Draws a box behind a frame, if it has one, faded by `fade`.
    fn back(&self, painter: &Painter, rect: Rect, fade: impl Fn(Color32) -> Color32) {
        if self.boxed {
            painter.rect(
                rect,
                CornerRadius::same(4),
                fade(FRAME_FILL),
                Stroke::new(1.0, fade(FRAME_EDGE)),
                StrokeKind::Inside,
            );
        }
    }

    /// Writes `text`, with a dark shadow round it where there's no box behind it to read on.
    fn text(&self, painter: &Painter, at: Pos2, align: Align2, text: &str, px: f32, color: Color32) -> Rect {
        if !self.boxed {
            let shadow = Color32::from_black_alpha(color.a().min(220));
            for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
                painter.text(at + d, align, text, FontId::proportional(px), shadow);
            }
        }
        painter.text(at, align, text, FontId::proportional(px), color)
    }

    /// How far a frame's bar sits under its top: its name's line and a little more.
    fn name_h(&self) -> f32 {
        self.name_px + 5.0
    }

    /// How tall a frame's resource bar is: a third of its health's, or 4 at least.
    fn resource_h(&self) -> f32 {
        (self.health_h / 3.0).max(4.0)
    }
}

/// How far under a frame's bar the line under it sits, and its text's size.
const UNDER_PX: f32 = 10.0;
const UNDER_H: f32 = UNDER_PX + 4.0;

/// How tall `view`'s frame is, its statuses rowed to its width.
fn frame_height(view: &FrameView, look: &FrameLook) -> f32 {
    let statuses = view.statuses.len();
    let per_row = ((look.width - 2.0 * look.pad + 3.0) / (STATUS_PX + 3.0))
        .floor()
        .max(1.0) as usize;
    let rows = statuses.div_ceil(per_row);
    look.pad * 2.0
        + look.name_h()
        + look.health_h
        + rows as f32 * (STATUS_PX + 3.0)
        + if rows > 0 { 1.0 } else { 0.0 }
        + if view.under.is_empty() { 0.0 } else { UNDER_H }
        + if view.resource.is_some() {
            RESOURCE_GAP + look.resource_h()
        } else {
            0.0
        }
}

/// The gap between a frame's health and its resource under it.
const RESOURCE_GAP: f32 = 2.0;

/// Draws a frame with its top left at `at`, and gives the rect it covers and each of its
/// statuses' tiles.
pub fn draw_frame(painter: &Painter, at: Pos2, view: &FrameView, look: &FrameLook) -> (Rect, Vec<Rect>) {
    let rect = Rect::from_min_size(at, vec2(look.width, frame_height(view, look)));
    look.back(painter, rect, |c| c);
    crate::target_marks::badge(painter, rect, view.target_mark.as_ref());
    let inner = rect.shrink(look.pad);
    let name = look.text(
        painter,
        inner.left_top(),
        Align2::LEFT_TOP,
        &view.name,
        look.name_px,
        view.color,
    );
    let size = look.name_px;
    for (k, mark) in view.marks.iter().enumerate() {
        let center = pos2(
            name.right() + 3.0 + size * (k as f32 + 0.5) + 2.0 * k as f32,
            name.center().y,
        );
        draw_mark(painter, center, size * 0.5, *mark);
    }
    let bar = Rect::from_min_size(
        inner.left_top() + vec2(0.0, look.name_h()),
        vec2(inner.width(), look.health_h),
    );
    painter.rect_filled(bar, CornerRadius::same(2), HEALTH_BACK);
    let fill = Rect::from_min_size(bar.min, vec2(bar.width() * view.health, bar.height()));
    painter.rect_filled(fill, CornerRadius::same(2), HEALTH_FILL);
    if view.absorb > 0.0 {
        let from = bar.min.x + bar.width() * view.health;
        let to = (from + bar.width() * view.absorb).min(bar.max.x);
        painter.rect_filled(Rect::from_x_y_ranges(from..=to, bar.y_range()), 0.0, ABSORB_FILL);
    }
    if look.boxed {
        painter.text(
            bar.center(),
            Align2::CENTER_CENTER,
            &view.text,
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }
    let mut top = bar.bottom();
    if let Some((share, color)) = view.resource {
        let back = Rect::from_min_size(
            pos2(bar.left(), top + RESOURCE_GAP),
            vec2(bar.width(), look.resource_h()),
        );
        painter.rect_filled(back, CornerRadius::same(2), HEALTH_BACK);
        let fill = Rect::from_min_size(back.min, vec2(back.width() * share, back.height()));
        painter.rect_filled(fill, CornerRadius::same(2), color);
        top = back.bottom();
    }
    if !view.under.is_empty() {
        let at = pos2(inner.left(), top + 2.0);
        let grey = Color32::from_gray(0xc8);
        look.text(painter, at, Align2::LEFT_TOP, &view.under, UNDER_PX, grey);
        top += UNDER_H;
    }
    let mut spot = pos2(inner.left(), top + 4.0);
    let mut tiles = Vec::new();
    for s in &view.statuses {
        if spot.x + STATUS_PX > inner.right() + 0.5 {
            spot = pos2(inner.left(), spot.y + STATUS_PX + 3.0);
        }
        let tile = Rect::from_min_size(spot, Vec2::splat(STATUS_PX));
        draw_status(painter, tile, s);
        tiles.push(tile);
        spot.x += STATUS_PX + 3.0;
    }
    (rect, tiles)
}

/// The gold of an elite's or a boss's star, and the silver of a rare's outline.
const STAR_GOLD: Color32 = Color32::from_rgb(0xff, 0xd2, 0x4a);
const STAR_SILVER: Color32 = Color32::from_rgb(0xd8, 0xe0, 0xe8);

/// A five-pointed star's points round `center`, `r` to its tips, point up.
pub fn star_points(center: Pos2, r: f32) -> Vec<Pos2> {
    (0..10)
        .map(|k| {
            let reach = if k % 2 == 0 { r } else { r * 0.42 };
            let a = std::f32::consts::PI * (k as f32 / 5.0 - 0.5);
            center + vec2(a.cos(), a.sin()) * reach
        })
        .collect()
}

/// Draws a mark `r` round `center`: a filled star for an elite, in a ring for a boss, or just a
/// star's outline for a rare. Each has a dark edge, to read on the world behind it.
fn draw_mark(painter: &Painter, center: Pos2, r: f32, mark: Mark) {
    let dark = Stroke::new(2.5, Color32::from_black_alpha(200));
    let star_r = if mark == Mark::Boss { r * 0.72 } else { r };
    let points = star_points(center, star_r);
    if mark == Mark::Rare {
        painter.add(egui::Shape::closed_line(points.clone(), dark));
        painter.add(egui::Shape::closed_line(points, Stroke::new(1.2, STAR_SILVER)));
        return;
    }
    if mark == Mark::Boss {
        painter.circle_stroke(center, r, dark);
        painter.circle_stroke(center, r, Stroke::new(1.2, STAR_GOLD));
    }
    // A star isn't convex, so it's filled as a fan of triangles from its middle.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, STAR_GOLD);
    for p in &points {
        mesh.colored_vertex(*p, STAR_GOLD);
    }
    for k in 0..10u32 {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % 10);
    }
    painter.add(egui::Shape::closed_line(
        points,
        Stroke::new(1.5, Color32::from_black_alpha(200)),
    ));
    painter.add(egui::Shape::mesh(mesh));
}

/// What the frames show that's under the pointer: each frame a click on targets, with its
/// unit's id, and each status's tile, for its tooltip.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    pub targets: Vec<(Rect, i64)>,
    pub statuses: Vec<(Rect, StatusView)>,
    /// Where the party grid is, while it shows.
    pub grid: Option<Rect>,
    /// The target frame's mark button, with its target's id, while it shows.
    pub mark_button: Option<(Rect, i64)>,
    /// The buttons of your hirelings' bars, while you lead them: where each is, the hireling as
    /// its bar shows it, the button, and what it does.
    pub hireling_buttons: Vec<(
        Rect,
        crate::hireling_bars::BarView,
        crate::hireling_bars::Button,
        String,
    )>,
}

/// The status whose tile is under `pointer`, if any.
pub fn status_under(shown: &Shown, pointer: Pos2) -> Option<&StatusView> {
    shown
        .statuses
        .iter()
        .find(|(r, _)| r.contains(pointer))
        .map(|(_, s)| s)
}

/// A status's tile: its letters, a sweep over the share of its time that's run, and its stacks.
fn draw_status(painter: &Painter, tile: Rect, s: &StatusView) {
    painter.rect_filled(tile, CornerRadius::same(3), STATUS_BACK);
    let font = FontId::proportional(9.0);
    crate::icons::paint_or_letters(painter, tile, &s.icon, s.tint, &s.letters, font, Color32::WHITE);
    if let Some(run) = s.run.filter(|r| *r > 0.0) {
        sweep(painter, tile, 0.0, run);
        edge(painter, tile, run);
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

/// Where a clock's hand from the middle of `tile` points at share `t` of the way round, from
/// twelve o'clock, reaching past its corners.
fn hand(tile: Rect, t: f32) -> Pos2 {
    let c = tile.center();
    let r = tile.width().max(tile.height());
    let a = t * std::f32::consts::TAU;
    pos2(c.x + a.sin() * r, c.y - a.cos() * r)
}

/// A thin light line where a status's sweep has got to, as the old client marks it.
fn edge(painter: &Painter, tile: Rect, t: f32) {
    let clipped = painter.with_clip_rect(tile.intersect(painter.clip_rect()));
    clipped.line_segment(
        [tile.center(), hand(tile, t)],
        Stroke::new(1.0, Color32::from_white_alpha(200)),
    );
}

/// Darkens a tile from share `from` to share `to` of the way round, clockwise from twelve
/// o'clock, as a clock's hand sweeps.
pub fn sweep(painter: &Painter, tile: Rect, from: f32, to: f32) {
    let c = tile.center();
    let steps = ((to - from) * 32.0).ceil().max(1.0) as usize;
    let mut points = vec![c];
    for k in 0..=steps {
        points.push(hand(tile, from + (to - from) * k as f32 / steps as f32));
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
    /// The symbol mark a hireling keeps crowd-controlled, drawn after its name, or "".
    pub holds: String,
}

/// Draws your breath and fatigue bars near the top middle of the view, under the notices and
/// the frames there, or on a phone next down its `column` of alerts, while either isn't full.
pub fn breath_bars(painter: &Painter, view: Rect, scene: &Scene, mut column: Option<&mut f32>) {
    let top = column.as_deref().copied().unwrap_or(view.top() + 168.0);
    for (k, (kind, full)) in scene.breath_bars().into_iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(view.center().x - 110.0, top + k as f32 * 24.0),
            vec2(220.0, 16.0),
        );
        crate::phone_hud::took(column.as_deref_mut(), rect);
        let (name, color) = match kind {
            "fatigue" => ("Fatigue", Color32::from_rgb(0xd8, 0x9a, 0x3a)),
            _ => ("Breath", Color32::from_rgb(0x4a, 0x9c, 0xe8)),
        };
        painter.rect_filled(rect, CornerRadius::same(3), Color32::from_black_alpha(170));
        let fill = Rect::from_min_size(rect.min, vec2(rect.width() * full, rect.height()));
        painter.rect_filled(fill, CornerRadius::same(3), color);
        painter.rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0, Color32::from_white_alpha(60)),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }
}

/// The experience bar's colours: what you've earned this level, and your rested experience past
/// it.
const XP_FILL: Color32 = Color32::from_rgb(0x9a, 0x5c, 0xe0);
const RESTED_FILL: Color32 = Color32::from_rgb(0x4a, 0x7c, 0xd8);
/// Its height under the bottom bars, and how far up from the view's bottom.
const XP_H: f32 = 6.0;
const XP_UP: f32 = 3.0;

/// How far into your level `xp` is, and how far your rested experience reaches past it, as
/// shares of the level, or None at the level cap.
pub fn xp_shares(xp: &wanderdelve_protocol::messages::XpFromServer) -> Option<(f32, f32)> {
    if xp.next <= 0 {
        return None;
    }
    let share = |v: i64| (v as f32 / xp.next as f32).clamp(0.0, 1.0);
    Some((share(xp.xp), share(xp.xp + xp.rested)))
}

/// Where the experience bar goes on a desktop: under the bottom bars, as wide.
pub fn xp_rect(view: Rect) -> Rect {
    let width = crate::keys::BAR_SLOTS as f32 * (SLOT_PX + SLOT_GAP) - SLOT_GAP;
    let bottom = view.bottom() - XP_UP;
    Rect::from_min_max(
        pos2(view.center().x - width / 2.0, bottom - XP_H),
        pos2(view.center().x + width / 2.0, bottom),
    )
}

/// Draws your experience bar in `rect`, while you're short of the level cap.
pub fn xp_bar(painter: &Painter, rect: Rect, scene: &Scene) {
    let Some((earned, rested)) = scene.xp.as_ref().and_then(xp_shares) else {
        return;
    };
    painter.rect_filled(rect, CornerRadius::same(2), Color32::from_black_alpha(170));
    let upto = |share: f32| Rect::from_min_size(rect.min, vec2(rect.width() * share, rect.height()));
    painter.rect_filled(
        upto(rested),
        CornerRadius::same(2),
        RESTED_FILL.gamma_multiply(0.6),
    );
    painter.rect_filled(upto(earned), CornerRadius::same(2), XP_FILL);
    painter.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0, Color32::from_white_alpha(50)),
        StrokeKind::Inside,
    );
}

/// Where the pet bar's bottom goes: over the cast bar, which sits over the bottom bars.
pub fn pet_bar_bottom(view: Rect, slots: &[SlotView]) -> f32 {
    let top = bottom_bars(view, slots).1.min(view.bottom() - 12.0);
    top - 16.0 - CAST_H - 8.0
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
/// Your pet's frame: its name and its health as it's drawn near you.
pub fn pet_view(scene: &Scene, pet: &wanderdelve_protocol::messages::ShownPet) -> PartyView {
    let unit = scene.near.get(&pet.id);
    let (health, most) = unit.map_or((0.0, 0.0), |u| (u.health, u.max_health));
    let dead = unit.is_some_and(|u| u.dead);
    PartyView {
        id: pet.id,
        name: pet.name.clone(),
        state: if dead { "dead".into() } else { String::new() },
        health: if most > 0.0 && !dead {
            (health / most).clamp(0.0, 1.0) as f32
        } else {
            0.0
        },
        text: if dead {
            "Dead".into()
        } else if most > 0.0 {
            format!("{} / {}", health.round(), most.round())
        } else {
            String::new()
        },
        resource: None,
        place: String::new(),
        holds: String::new(),
    }
}

/// What a party member's frame shows, from what the server last said of them, and whether
/// they're near enough to see.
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
        // A hireling has a body only inside dungeons.
        Some(s) if member.hireling && s.continent.is_empty() => "waits for a dungeon".to_string(),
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
        holds: member.holds.clone(),
    }
}

/// How tall `view`'s party frame is.
fn party_height(view: &PartyView, look: &FrameLook) -> f32 {
    let pad_y = if look.boxed { 4.0 } else { 0.0 };
    let name_px = if look.boxed { 12.0 } else { 10.0 };
    pad_y * 2.0
        + name_px
        + 6.0
        + look.party_health_h
        + if view.resource.is_some() { 6.0 } else { 0.0 }
        + if view.place.is_empty() { 0.0 } else { 14.0 }
}

/// Draws a party frame with its top left at `at`, and gives the rect it covers.
fn draw_party(painter: &Painter, at: Pos2, view: &PartyView, look: &FrameLook) -> Rect {
    let pad = if look.boxed { vec2(6.0, 4.0) } else { Vec2::ZERO };
    let name_px = if look.boxed { 12.0 } else { 10.0 };
    let rect = Rect::from_min_size(at, vec2(look.party_width, party_height(view, look)));
    let faded = !view.state.is_empty();
    let fade = |c: Color32| if faded { c.gamma_multiply(0.55) } else { c };
    look.back(painter, rect, fade);
    let inner = rect.shrink2(pad);
    look.text(
        painter,
        inner.left_top(),
        Align2::LEFT_TOP,
        &view.name,
        name_px,
        fade(Color32::from_gray(0xee)),
    );
    if !view.holds.is_empty() {
        let r = name_px * 0.5;
        let center = pos2(inner.right() - r, inner.top() + r);
        crate::target_marks::paint(painter, center, r, &view.holds);
    }
    let bar = Rect::from_min_size(
        inner.left_top() + vec2(0.0, name_px + 6.0),
        vec2(inner.width(), look.party_health_h),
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
    if look.boxed {
        painter.text(
            bar.center(),
            Align2::CENTER_CENTER,
            &view.text,
            FontId::proportional(10.0),
            fade(Color32::WHITE),
        );
    }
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
        look.text(
            painter,
            pos2(bar.left(), y + 2.0),
            Align2::LEFT_TOP,
            &view.place,
            10.0,
            fade(Color32::from_gray(0xaa)),
        );
    }
    rect
}

/// The frames along the top left of the view `view`: yours, then your target's and its
/// target's, each beside the last, your focus's under where your target's goes, and your
/// party's under yours, then the party grid, as `interface` has them. On a phone your target's
/// target has no frame, your target's saying who it's fighting, and your focus's goes beside
/// your target's where it fits, clear of the registers; your statuses run along the bottom and
/// your target's along the top, as `phone_hud` places them. Gives where each party frame, grid cell
/// and your focus's is, with its unit's id, for a click to target them, and every status's
/// tile.
pub fn frames(
    painter: &Painter,
    view: Rect,
    scene: &Scene,
    book: &Book,
    looks: &crate::looks::Looks,
    interface: &crate::options::Interface,
) -> Shown {
    let look = &FrameLook::of(interface.minimal_frames);
    let phone = interface.phone_mode();
    let mut out = Shown::default();
    let Some(you) = scene.you.as_ref() else {
        return out;
    };
    // On a phone, clear of the swipe back from its side, and of its camera.
    let left = if phone {
        crate::cutouts::across(painter.ctx(), view, view.top(), view.center().y).min
    } else {
        view.left() + GAP
    };
    let mut at = pos2(left, view.top() + GAP);
    let mut yours = frame_view(scene, book, you, you.level);
    yours.resource = your_resource(scene, book);
    let mut shown = vec![yours];
    if let Some(target) = scene.unit(you.target).filter(|_| you.target != 0) {
        let mut view = frame_view(scene, book, target, you.level);
        let tot = scene.unit(target.target).filter(|_| target.target != 0);
        match tot {
            Some(tot) if phone => view.under = format!("fighting {}", tot.name),
            Some(tot) => shown.push(frame_view(scene, book, tot, you.level)),
            None => {}
        }
        shown.insert(1, view);
    }
    // On a phone your statuses and your target's go in rows of their own.
    let mut strips: [Vec<StatusView>; 2] = Default::default();
    if phone {
        for (strip, view) in strips.iter_mut().zip(shown.iter_mut()) {
            *strip = std::mem::take(&mut view.statuses);
        }
    }
    let mut below = at.y;
    let mut row_bottom = at.y;
    let mut beside = at.x;
    // A frame drawn, its statuses' tiles kept for their tooltips.
    let draw = |at: Pos2, view: FrameView, out: &mut Shown| {
        let (rect, tiles) = draw_frame(painter, at, &view, look);
        out.statuses.extend(tiles.into_iter().zip(view.statuses));
        rect
    };
    let target = scene.unit(you.target).filter(|_| you.target != 0).map(|t| t.id);
    for (k, view) in shown.into_iter().enumerate() {
        let rect = draw(at, view, &mut out);
        // Your target's frame, for a held touch on it.
        if let (1, Some(id)) = (k, target) {
            out.targets.push((rect, id));
            out.mark_button = Some((crate::target_marks::button_of(rect), id));
            if !scene.marks.contains_key(&id) {
                crate::target_marks::empty_badge(painter, rect);
            }
        }
        if k == 0 {
            below = rect.bottom() + GAP;
            beside = rect.right() + GAP;
        }
        row_bottom = row_bottom.max(rect.bottom());
        at.x = rect.right() + GAP;
    }
    // Where a frame beside the first row goes, and how far right one can reach on a phone.
    let (row_end, clear) = (at, view.right() - PHONE_CLEAR_RIGHT);
    let mut top_right = row_end.x - GAP;
    let mut at = pos2(left, below);
    // Your pet, under you, a click targeting it.
    if let Some(pet) = scene.pets.first() {
        let rect = draw_party(painter, at, &pet_view(scene, pet), look);
        out.targets.push((rect, pet.id));
        at.y = rect.bottom() + if look.boxed { 4.0 } else { 8.0 };
    }
    // A party too big for one column of frames goes on in another beside it.
    let leading = scene.party.as_ref().is_some_and(|p| p.leader == you.id);
    let column_top = at.y;
    let mut column_x = at.x;
    let mut lowest = at.y;
    for member in scene
        .party
        .iter()
        .flat_map(|p| &p.members)
        .filter(|m| m.id != you.id && !interface.hide_party_frames)
    {
        let near = scene.near.contains_key(&member.id);
        let shown = party_view(member, scene.party_status.get(&member.id), near);
        if at.y > column_top && at.y + party_height(&shown, look) > view.bottom() {
            column_x += look.party_width + GAP;
            at = pos2(column_x, column_top);
        }
        let rect = draw_party(painter, at, &shown, look);
        crate::target_marks::badge(painter, rect, scene.marks.get(&member.id));
        out.targets.push((rect, member.id));
        if member.hireling && leading {
            let bar = crate::hireling_bars::BarView {
                id: member.id,
                order: member.order.clone(),
                attacking: member.attacking,
                revive_cost: member.revive_cost,
                holds: member.holds.clone(),
            };
            for (r, button, words) in crate::hireling_bars::draw(painter, rect, &bar) {
                out.hireling_buttons.push((r, bar.clone(), button, words));
            }
        }
        at.y = rect.bottom() + if look.boxed { 4.0 } else { 8.0 };
        lowest = lowest.max(at.y);
    }
    at = pos2(left, lowest);
    if interface.grid_frames {
        let cells = crate::grid::cells(scene, book, looks);
        // Room for the ring round a cell you flick, and what it'd cast.
        if phone && interface.grid_flicks {
            at += vec2(45.0, 28.0) / painter.ctx().zoom_factor();
        }
        let drawn = crate::grid::draw(painter, at, &cells, interface.grid_vertical);
        out.grid = drawn.iter().map(|(r, _)| *r).reduce(|a, b| a.union(b));
        out.targets.extend(drawn);
    }
    // Your focus's frame goes under your target's, or on a phone beside it where it fits, and
    // further down past any party frame or grid cell it would cover.
    if let Some(focus) = scene.unit(scene.focus).filter(|_| scene.focus != 0) {
        let view = frame_view(scene, book, focus, you.level);
        let size = vec2(look.width, frame_height(&view, look));
        let mut spot = if phone && row_end.x + size.x <= clear {
            row_end
        } else {
            pos2(beside, row_bottom + GAP)
        };
        while let Some(under) = out
            .targets
            .iter()
            .map(|(r, _)| *r)
            .find(|r| r.intersects(Rect::from_min_size(spot, size).expand(GAP / 2.0 - 0.5)))
        {
            spot.y = under.bottom() + GAP;
        }
        let rect = draw(spot, view, &mut out);
        out.targets.push((rect, focus.id));
        if rect.top() == row_end.y {
            top_right = top_right.max(rect.right());
        }
    }
    if phone {
        let [yours, theirs] = strips;
        let (from, right) = crate::phone_hud::target_strip(view, top_right);
        status_strip(painter, from, right, theirs, &mut out);
        let (from, right) = crate::phone_hud::your_strip(view);
        status_strip(painter, from, right, yours, &mut out);
    }
    out
}

/// Draws `statuses` in a row from `from` as far right as `right`, cutting off what doesn't
/// fit, their tiles kept in `out` for a tap or the pointer to read.
fn status_strip(painter: &Painter, from: Pos2, right: f32, statuses: Vec<StatusView>, out: &mut Shown) {
    let mut x = from.x;
    for s in statuses {
        if x + STATUS_PX > right {
            break;
        }
        let tile = Rect::from_min_size(pos2(x, from.y), Vec2::splat(STATUS_PX));
        draw_status(painter, tile, &s);
        out.statuses.push((tile, s));
        x += STATUS_PX + 3.0;
    }
}

/// How much of a phone's screen on the right the frames along the top keep clear, for the
/// registers and what goes beside them.
pub const PHONE_CLEAR_RIGHT: f32 = 290.0;

/// An action slot's side, and the gap between slots, along the bottom and down the right.
const SLOT_PX: f32 = 40.0;
const RIGHT_SLOT_PX: f32 = 34.0;
/// How far down the view the right bars start: below the minimap at the top right.
pub const RIGHT_BARS_TOP: f32 = 240.0;
const SLOT_GAP: f32 = 4.0;
const SLOT_FILL: Color32 = Color32::from_rgba_premultiplied(58, 53, 68, 235);
/// What a slot's lit with: as it goes off, as it's refused, and while you cast it.
const WENT: Color32 = Color32::from_rgb(0xff, 0xf2, 0xc0);
const REFUSED: Color32 = Color32::from_rgb(0xff, 0x30, 0x28);
const CASTING: Color32 = Color32::from_rgb(0x8c, 0xc8, 0xff);
const SLOT_EDGE: Color32 = Color32::from_rgba_premultiplied(89, 89, 89, 89);
const KEY_TEXT: Color32 = Color32::from_rgb(0xff, 0xd0, 0x70);
const LOCKED_EDGE: Color32 = Color32::from_rgb(0xc0, 0x40, 0x40);

/// An action slot as it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotView {
    /// Its bar and slot, from 0, and the ability in it, "" for none.
    pub bar: usize,
    pub slot: usize,
    pub ability: String,
    pub letters: String,
    /// The icon it shows in place of its letters, if any: an item's, and the colours it's drawn in.
    pub icon: String,
    pub tint: crate::icons::Tint,
    pub key: String,
    /// How much of its wait is still to go, 0 to 1, and its own cooldown's seconds as text.
    pub to_go: f32,
    pub count: String,
    /// Whether a lockout on one of its schools holds it.
    pub locked: bool,
    /// Why it can't be used now, if it can't.
    pub off: crate::usable::Off,
    /// Whether it glows, for a window its needs ask for being open.
    pub glow: bool,
    /// Whether it's waiting to fire as soon as it can.
    pub queued: bool,
    /// For Attack while you're auto-attacking, how far its border's dashes have marched, in px.
    pub attacking: Option<f32>,
    /// What became of it since you pressed it, and how much of showing that's left, 1 to 0.
    pub answer: Option<(Answer, f32)>,
    /// Whether you're casting or channelling it.
    pub casting: bool,
    /// For an item, how many you carry.
    pub carried: Option<i64>,
}

/// Fills in the slots holding items from what you carry: the item's icon and initials, how many
/// you carry, and shaded dark when you carry none.
pub fn with_items(views: &mut [SlotView], inventory: &crate::items::Inventory) {
    for v in views.iter_mut().filter(|v| crate::items::is_item_use(&v.ability)) {
        let (name, icon, count) = match inventory.of_use(&v.ability) {
            Some((item, count)) => {
                v.tint = crate::items::icon_tint(item);
                (item.name.clone(), item.icon.clone(), count)
            }
            // With none left, it's named by its id: `item:stock-gameplay:oat-cake` as Oat Cake.
            None => {
                let id = v.ability.rsplit(['/', ':']).next().unwrap_or_default();
                (id.replace('-', " "), String::new(), 0)
            }
        };
        v.letters = initials(&name);
        v.icon = icon;
        v.carried = Some(count);
        if count == 0 {
            v.off = crate::usable::Off::Blocked;
        }
    }
}

/// Your bars as they are: as you've set them, or else what you know.
pub fn your_bars(scene: &Scene, book: &Book) -> Vec<Vec<String>> {
    let known = your_known(scene, book);
    let mut bars = crate::bars::bars_for(scene.bars.as_ref(), &known);
    swap_replaced(scene, book, &mut bars, &known);
    bars
}

/// Your phone's bars as they are: as it's set them, or else what you know.
pub fn your_phone_bars(scene: &Scene, book: &Book) -> Vec<Vec<String>> {
    let known = your_known(scene, book);
    let mut bars = crate::bars::phone_bars_for(scene.phone_bars.as_ref(), &known);
    swap_replaced(scene, book, &mut bars, &known);
    bars
}

/// Your bars with each ability you've outgrown swapped for the one you know in its place.
fn swap_replaced(scene: &Scene, book: &Book, bars: &mut [Vec<String>], known: &[&str]) {
    if let Some(class) = scene.you.as_ref().and_then(|you| book.class(&you.class)) {
        crate::bars::swap_replaced(bars, class, known);
    }
}

/// What you know, Attack first, as the bars start filled with.
fn your_known<'a>(scene: &Scene, book: &'a Book) -> Vec<&'a str> {
    let known = scene
        .you
        .as_ref()
        .and_then(|you| Some((you, book.class(&you.class)?)))
        .map(|(you, c)| crate::bars::known(c, you.level, &scene.build, scene.learned.as_ref()))
        .unwrap_or_default();
    std::iter::once(crate::bars::ATTACK).chain(known).collect()
}

/// Your bars' slots as they show: bar 1's every slot, and the others' only those that hold
/// something, or every one with `every`, while you carry an ability to put on them.
/// `label(bar, slot)` names the key that uses a slot.
pub fn slot_views(
    scene: &Scene,
    book: &Book,
    every: bool,
    label: impl Fn(usize, usize) -> String,
) -> Vec<SlotView> {
    let Some(you) = scene.you.as_ref() else {
        return Vec::new();
    };
    let bars = your_bars(scene, book);
    let now = scene.now();
    let facts = crate::usable::facts(scene, book);
    let controls = crate::usable::controls_on(you, book);
    let class = book.class(&you.class);
    let mut out = Vec::new();
    for (b, bar) in bars.iter().enumerate() {
        for (s, id) in bar.iter().enumerate() {
            if b > 0 && id.is_empty() && !every {
                continue;
            }
            let (name, schools) = book.ability(&you.class, id);
            let ability = class.and_then(|c| c.ability(id));
            let own = scene.cooldowns.get(id).copied().unwrap_or_default();
            let locked = crate::bars::later(schools.iter().filter_map(|s| scene.lockouts.get(s).copied()));
            // Attack waits on no global cooldown.
            let gcd = if id == crate::bars::ATTACK {
                Default::default()
            } else {
                scene.gcd
            };
            let wait = crate::bars::later([own, locked, gcd]);
            let (icon, tint) = book.icon(&you.class, id);
            out.push(SlotView {
                bar: b,
                slot: s,
                ability: id.clone(),
                letters: if id.is_empty() {
                    String::new()
                } else {
                    initials(&name)
                },
                icon,
                tint,
                key: label(b, s),
                to_go: if id.is_empty() {
                    0.0
                } else {
                    crate::bars::to_go(wait, now)
                },
                count: crate::bars::cooldown_text(own.1 - now),
                locked: locked.1 > now,
                off: ability.map_or(crate::usable::Off::No, |a| {
                    crate::usable::off(scene, a, &facts, &controls)
                }),
                glow: ability.is_some_and(|a| crate::usable::glows(a, &facts)),
                queued: !id.is_empty() && *id == scene.queued,
                attacking: (id == crate::bars::ATTACK && scene.attacking != 0)
                    .then(|| ((now * MARCH_PX_S) % (2.0 * DASH_PX as f64)) as f32),
                answer: scene.answer_to(id),
                casting: scene.casting_now(id),
                carried: None,
            });
        }
    }
    out
}

/// Where a slot sits in the view `view`: the bottom bars centred along its foot, bar 1 lowest,
/// and the right ones down its right side, the first furthest right.
pub fn slot_rect(view: Rect, bar: usize, slot: usize) -> Rect {
    use crate::bars::BOTTOM_BARS;
    use crate::keys::BAR_SLOTS;
    if bar < BOTTOM_BARS {
        let width = BAR_SLOTS as f32 * (SLOT_PX + SLOT_GAP) - SLOT_GAP;
        let left = view.center().x - width / 2.0 + slot as f32 * (SLOT_PX + SLOT_GAP);
        let bottom = view.bottom() - 12.0 - bar as f32 * (SLOT_PX + SLOT_GAP);
        Rect::from_min_size(pos2(left, bottom - SLOT_PX), Vec2::splat(SLOT_PX))
    } else {
        let right = view.right() - 8.0 - (bar - BOTTOM_BARS) as f32 * (RIGHT_SLOT_PX + SLOT_GAP);
        let top = view.top() + RIGHT_BARS_TOP + slot as f32 * (RIGHT_SLOT_PX + SLOT_GAP);
        Rect::from_min_size(pos2(right - RIGHT_SLOT_PX, top), Vec2::splat(RIGHT_SLOT_PX))
    }
}

/// The slot under `pos`, as bar and slot, of those showing.
pub fn slot_under(view: Rect, slots: &[SlotView], pos: Pos2) -> Option<(usize, usize)> {
    slots
        .iter()
        .find(|v| slot_rect(view, v.bar, v.slot).contains(pos))
        .map(|v| (v.bar, v.slot))
}

/// An ability's tile as you carry it, under the pointer.
pub fn carried(painter: &Painter, at: Pos2, icon: &str, tint: crate::icons::Tint, letters: &str) {
    let tile = Rect::from_center_size(at, Vec2::splat(SLOT_PX));
    painter.rect_filled(tile, CornerRadius::same(4), SLOT_FILL);
    let font = FontId::proportional(14.0);
    let color = Color32::from_gray(0xee);
    crate::icons::paint_or_letters(painter, tile, icon, tint, letters, font, color);
    painter.rect_stroke(
        tile,
        CornerRadius::same(4),
        Stroke::new(2.0, KEY_TEXT),
        StrokeKind::Inside,
    );
}

/// Draws your action bars over the view `view`, and gives where each slot with an ability is,
/// with it, for a click to use it.
pub fn bars(painter: &Painter, view: Rect, slots: &[SlotView]) -> Vec<(Rect, String)> {
    let mut out = Vec::new();
    for v in slots {
        let place = slot_rect(view, v.bar, v.slot);
        // A slot just pressed sits in a little.
        let tile = match v.answer {
            Some((Answer::Pressed, _)) => place.shrink(2.0),
            _ => place,
        };
        painter.rect_filled(tile, CornerRadius::same(4), SLOT_FILL);
        if v.casting {
            painter.rect_filled(tile, CornerRadius::same(4), CASTING.gamma_multiply(0.35));
        }
        let font = FontId::proportional(14.0);
        let color = Color32::from_gray(0xee);
        crate::icons::paint_or_letters(painter, tile, &v.icon, v.tint, &v.letters, font, color);
        // A slot you can't use now is shaded: red when your target's out of reach, blue when
        // you're short of its cost, and dark when something stops it.
        let shade = match v.off {
            crate::usable::Off::No => None,
            crate::usable::Off::Far => Some(Color32::from_rgba_unmultiplied(200, 30, 30, 110)),
            crate::usable::Off::Short => Some(Color32::from_rgba_unmultiplied(40, 70, 220, 120)),
            crate::usable::Off::Blocked => Some(Color32::from_black_alpha(150)),
        };
        if let Some(shade) = shade {
            painter.rect_filled(tile.shrink(1.0), CornerRadius::same(3), shade);
        }
        if v.to_go > 0.0 {
            sweep(painter, tile, 1.0 - v.to_go, 1.0);
            edge(painter, tile, 1.0 - v.to_go);
        }
        // A flash as it goes off, or a red one as it's refused, over whatever else it shows.
        let flash = match v.answer {
            Some((Answer::Went, left)) => Some((WENT, left)),
            Some((Answer::Refused, left)) => Some((REFUSED, left)),
            _ => None,
        };
        if let Some((color, left)) = flash {
            painter.rect_filled(tile, CornerRadius::same(4), color.gamma_multiply(left * 0.75));
        }
        if !v.count.is_empty() {
            painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                &v.count,
                FontId::proportional(16.0),
                Color32::WHITE,
            );
        }
        if let Some(carried) = v.carried {
            painter.text(
                tile.right_bottom() - vec2(3.0, 2.0),
                Align2::RIGHT_BOTTOM,
                carried.to_string(),
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
        if !v.key.is_empty() {
            painter.text(
                tile.left_top() + vec2(3.0, 2.0),
                Align2::LEFT_TOP,
                &v.key,
                FontId::proportional(10.0),
                if v.off == crate::usable::Off::Far {
                    FAR_KEY
                } else {
                    KEY_TEXT
                },
            );
        }
        let edge = if let Some((color, _)) = flash {
            Stroke::new(2.0, color)
        } else if v.glow {
            // A soft gold light round it, and a gold edge.
            for (grow, alpha) in [(5.0, 40), (3.0, 80), (1.5, 140)] {
                painter.rect_stroke(
                    tile.expand(grow),
                    CornerRadius::same(6),
                    Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 210, 90, alpha)),
                    StrokeKind::Inside,
                );
            }
            Stroke::new(2.0, GLOW_EDGE)
        } else if v.casting {
            Stroke::new(2.0, CASTING)
        } else if v.locked {
            Stroke::new(2.0, LOCKED_EDGE)
        } else {
            Stroke::new(1.0, SLOT_EDGE)
        };
        painter.rect_stroke(tile, CornerRadius::same(4), edge, StrokeKind::Inside);
        if let Some(march) = v.attacking {
            marching(painter, tile.shrink(1.5), march);
        }
        if v.queued {
            painter.rect_stroke(
                tile.expand(2.0),
                CornerRadius::same(5),
                Stroke::new(2.0, QUEUED_EDGE),
                StrokeKind::Inside,
            );
        }
        if !v.ability.is_empty() {
            out.push((place, v.ability.clone()));
        }
    }
    out
}

/// Attack's dashes while you auto-attack: how long each is, and how fast they march round.
const DASH_PX: f32 = 4.0;
const MARCH_PX_S: f64 = 16.0;
const ATTACKING: Color32 = Color32::from_rgb(0xff, 0xe0, 0x60);

/// A dashed yellow border round `r`, its dashes `march` px along clockwise.
fn marching(painter: &Painter, r: Rect, march: f32) {
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    let stroke = Stroke::new(2.5, ATTACKING);
    // How far round the border each side starts, with the march added: dashes lie where that's
    // within the first half of each two dash lengths.
    let mut from = march;
    for side in corners.windows(2) {
        let (a, b) = (side[0], side[1]);
        let length = (b - a).length();
        let dir = (b - a) / length;
        let phase = from.rem_euclid(2.0 * DASH_PX);
        if phase < DASH_PX {
            painter.line_segment([a, a + dir * (DASH_PX - phase).min(length)], stroke);
        }
        let mut t = 2.0 * DASH_PX - phase;
        while t < length {
            painter.line_segment([a + dir * t, a + dir * (t + DASH_PX).min(length)], stroke);
            t += 2.0 * DASH_PX;
        }
        from += length;
    }
}

/// A queued slot's outline.
const QUEUED_EDGE: Color32 = Color32::from_gray(0xf0);

/// A glowing slot's edge.
const GLOW_EDGE: Color32 = Color32::from_rgb(0xff, 0xd2, 0x5a);

/// A slot's key, when your target's out of its reach.
const FAR_KEY: Color32 = Color32::from_rgb(0xff, 0x50, 0x50);

const CAST_W: f32 = 280.0;
const CAST_H: f32 = 18.0;
const CAST_FILL: Color32 = Color32::from_rgb(0xe0, 0xaa, 0x40);

/// Your cast bar, over the bottom bars that show in `slots`: gold, filling as you cast and
/// draining as you channel, with the ability's name on it.
pub fn cast_bar(painter: &Painter, view: Rect, scene: &Scene, book: &Book, slots: &[SlotView]) {
    let top = bottom_bars(view, slots).1.min(view.bottom() - 12.0);
    cast_bar_over(painter, pos2(view.center().x, top - 16.0), scene, book);
}

/// Your cast bar, its bottom middle at `at`.
pub fn cast_bar_over(painter: &Painter, at: Pos2, scene: &Scene, book: &Book) {
    let (Some(share), Some(cast)) = (scene.cast_share(), scene.casting.as_ref()) else {
        return;
    };
    let rect = Rect::from_center_size(at - vec2(0.0, CAST_H / 2.0), vec2(CAST_W, CAST_H));
    painter.rect_filled(
        rect,
        CornerRadius::same(3),
        Color32::from_rgba_premultiplied(8, 6, 11, 204),
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width() * share, rect.height())),
        CornerRadius::same(3),
        CAST_FILL,
    );
    let (name, _) = book.ability(&cast.class, &cast.ability);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, Color32::from_white_alpha(77)),
        StrokeKind::Inside,
    );
}

/// Nameplates show out to this far from the camera, and stand this far over a unit's feet: a
/// body's height and a little, while bodies aren't drawn.
pub(crate) const PLATE_FT: f32 = 180.0;
pub(crate) const PLATE_OVER_FT: f32 = 6.6;
/// Nearer than this, plates are full size; further than PLATE_FAR_FT, smallest, at
/// PLATE_SMALLEST of it. Your target's is larger, and doesn't shrink.
const PLATE_NEAR_FT: f32 = 20.0;
const PLATE_FAR_FT: f32 = 150.0;
const PLATE_SMALLEST: f32 = 0.75;
const PLATE_TARGET: f32 = 1.25;
/// The name's size up close as a share of the view's height, and the least it gets.
pub(crate) const NAME_SCREEN: f32 = 0.00926;
pub(crate) const NAME_MIN_PX: f32 = 10.0;

/// How big a nameplate draws, as a share of full size, `feet` from the camera.
pub fn plate_scale(feet: f32, targeted: bool) -> f32 {
    if targeted {
        return PLATE_TARGET;
    }
    let t = ((feet - PLATE_NEAR_FT) / (PLATE_FAR_FT - PLATE_NEAR_FT)).clamp(0.0, 1.0);
    1.0 - t * (1.0 - PLATE_SMALLEST)
}

/// Where a point in the world shows in the view `view`, in points, or None behind the camera.
pub(crate) fn on_view(camera: &wanderdelve_render::Camera, view: Rect, p: glam::Vec3) -> Option<Pos2> {
    let s = camera.to_screen(p)?;
    Some(pos2(
        view.left() + (s.x + 1.0) / 2.0 * view.width(),
        view.top() + (1.0 - s.y) / 2.0 * view.height(),
    ))
}

pub(crate) fn feet_of(scene: &Scene, c: &Character) -> glam::Vec3 {
    let at = scene.shown_at(c);
    glam::Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32)
}

/// Everyone near you's nameplate over their head: their name, and a health bar in the colour
/// their name takes (`shows_bar`), the furthest drawn first, but those walls `hidden`
/// (`plate_sight`).
pub fn plates(
    painter: &Painter,
    view: Rect,
    scene: &Scene,
    camera: &wanderdelve_render::Camera,
    hidden: &std::collections::BTreeSet<i64>,
) {
    let Some(you) = scene.you.as_ref() else {
        return;
    };
    let mut shown: Vec<(f32, &Character)> = scene
        .near
        .values()
        .filter(|c| !hidden.contains(&c.id))
        .map(|c| (feet_of(scene, c).distance(camera.at), c))
        .filter(|(d, _)| *d <= PLATE_FT)
        .collect();
    shown.sort_by(|a, b| b.0.total_cmp(&a.0));
    let name_px = (NAME_SCREEN * view.height()).max(NAME_MIN_PX);
    for (feet, c) in shown {
        let Some(at) = on_view(camera, view, feet_of(scene, c) + glam::Vec3::Y * PLATE_OVER_FT) else {
            continue;
        };
        let size = name_px * plate_scale(feet, c.id == you.target);
        let alpha = if c.dead { 0.5 } else { 1.0 };
        let (bar_w, bar_h) = (size * 7.6, (size * 0.6).max(3.0));
        let bar = Rect::from_min_size(pos2(at.x - bar_w / 2.0, at.y - bar_h), vec2(bar_w, bar_h));
        let mut name_at = bar.center_top() - vec2(0.0, 2.0);
        let share = if c.max_health > 0.0 {
            (c.health / c.max_health).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if shows_bar(c, you.target) {
            painter.rect_filled(bar.expand(1.0), 0.0, Color32::from_black_alpha(217));
            painter.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(40, 40, 40, 230));
            painter.rect_filled(
                Rect::from_min_size(bar.min, vec2(bar.width() * share, bar.height())),
                0.0,
                name_color(c, you.level),
            );
        } else {
            name_at = bar.center_bottom();
        }
        let color = if c.dead {
            Color32::from_gray(0x9a)
        } else {
            Color32::WHITE
        };
        name_over(painter, name_at, &c.name, size, color, alpha);
        let seer = shows_seer_mark(c, you);
        if seer {
            seer_mark(painter, name_at - vec2(0.0, size * 2.0), size);
        }
        let mark = scene.marks.get(&c.id);
        let over = crate::target_marks::over_name(name_at, size, seer);
        if let Some(mark) = mark {
            crate::target_marks::paint(painter, over, size * 1.1, mark);
        }
        // Each of your party's hirelings told to attack it, an arrow with its symbol, beside.
        let attackers = scene
            .party
            .iter()
            .flat_map(|p| &p.members)
            .filter(|m| m.hireling && m.attacking == c.id && c.id != 0);
        let step = size * 2.4;
        let mut x = if mark.is_some() { step } else { 0.0 };
        for m in attackers {
            crate::hireling_bars::attack_glyph(painter, over + vec2(x, 0.0), size * 1.0, &m.holds);
            x += step;
        }
    }
}

/// Whether `unit` shows the mark of a mob that sees through stealth over its name: a living one,
/// while `you` are stealthed.
pub fn shows_seer_mark(unit: &Character, you: &Character) -> bool {
    unit.sees_stealth && !unit.dead && !you.stealth.is_empty()
}

/// A glowing ball, its middle at `at`, as wide as a name `size` high: pale blue-white, haloed.
fn seer_mark(painter: &Painter, at: Pos2, size: f32) {
    let r = size * 0.45;
    for (k, a) in [(2.4, 30), (1.7, 60), (1.25, 110)] {
        painter.circle_filled(at, r * k, Color32::from_rgba_unmultiplied(120, 190, 255, a));
    }
    painter.circle_filled(at, r, Color32::from_rgb(215, 240, 255));
}

/// Whether `unit`'s nameplate has a health bar: one that's alive and has health, but a friendly
/// NPC at full health only while it's `target`, so a town isn't strewn with bars.
pub fn shows_bar(unit: &Character, target: i64) -> bool {
    let unhurt_friend = unit.npc && unit.reaction == "friendly" && unit.health >= unit.max_health;
    !unit.dead && unit.max_health > 0.0 && (!unhurt_friend || unit.id == target)
}

/// Draws a name `size` points high over the world, its foot at `at`, outlined to show on anything.
pub(crate) fn name_over(painter: &Painter, at: Pos2, name: &str, size: f32, color: Color32, alpha: f32) {
    let font = FontId::proportional(size);
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
        painter.text(
            at + d,
            Align2::CENTER_BOTTOM,
            name,
            font.clone(),
            Color32::from_black_alpha((217.0 * alpha) as u8),
        );
    }
    painter.text(at, Align2::CENTER_BOTTOM, name, font, color.gamma_multiply(alpha));
}

/// The left edge of the action bars down the right side that show in `slots`, in the view `view`:
/// its right edge with none.
pub fn right_bars(view: Rect, slots: &[SlotView]) -> f32 {
    slots
        .iter()
        .filter(|v| v.bar >= crate::bars::BOTTOM_BARS)
        .map(|v| slot_rect(view, v.bar, v.slot).left())
        .fold(view.right(), f32::min)
}

/// The left edge and top of the bottom action bars that show in `slots`, in the view `view`.
pub fn bottom_bars(view: Rect, slots: &[SlotView]) -> (f32, f32) {
    slots
        .iter()
        .filter(|v| v.bar < crate::bars::BOTTOM_BARS)
        .map(|v| slot_rect(view, v.bar, v.slot))
        .fold((view.right(), view.bottom()), |(l, t), r| {
            (l.min(r.left()), t.min(r.top()))
        })
}
