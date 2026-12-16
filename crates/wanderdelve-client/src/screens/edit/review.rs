//! The Review tool: a zone's review, a check at a time. Each check lists what's wrong in the zone and
//! what to do about it, and draws what it looked at over a darkened view: its hubs and what's in
//! them, its mobs by how their levels sit in its own, or its roads and caves. It's worked out on
//! another thread, again whenever a change to the Land settles. Professions read the whole World, so
//! they're worked out on a click.

use egui::{Align2, Color32, FontId, RichText, Stroke};
use wanderdelve_edit::checking::ZoneCheck;
use wanderdelve_edit::outlines::inside;
use wanderdelve_edit::ready::Found;
use wanderdelve_edit::review::{HubReview, MOB_OVER, MobReview};
use wanderdelve_edit::skilling::{Ease, From, SkillCell, Skilling};
use wanderdelve_render::camera::Camera;

use super::ready::{RED, draw_found, tip};
use super::{EditScreen, Seen, Tool};
use crate::editor::checked::Checked;
use crate::editor::view::{View, distance};
use crate::loading::Loading;

const INK: Color32 = Color32::from_rgb(244, 240, 230);
const GREEN: Color32 = Color32::from_rgb(63, 174, 90);
const YELLOW: Color32 = Color32::from_rgb(230, 200, 60);
const BLUE: Color32 = Color32::from_rgb(80, 140, 240);
const GREY: Color32 = Color32::from_rgb(150, 150, 150);
/// How dark the view is under a check's drawing.
const WASH: u8 = 110;
/// The colours professions' dots are, by their place among those trained in the zone.
const TRAINS: [Color32; 10] = [
    Color32::from_rgb(230, 159, 0),
    Color32::from_rgb(86, 180, 233),
    Color32::from_rgb(0, 200, 140),
    Color32::from_rgb(240, 228, 66),
    Color32::from_rgb(90, 130, 230),
    Color32::from_rgb(235, 110, 40),
    Color32::from_rgb(220, 130, 180),
    Color32::from_rgb(170, 120, 240),
    Color32::from_rgb(170, 200, 90),
    Color32::from_rgb(220, 220, 220),
];
/// How many levels past its zone's a mob is when its colour's as far as it goes.
const FULL_LEVELS: f32 = 5.0;

/// What's looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Check {
    #[default]
    Hubs,
    Mobs,
    Professions,
    Paths,
    Rewards,
    Secrets,
}

impl Check {
    const ALL: [Check; 6] = [
        Check::Hubs,
        Check::Mobs,
        Check::Professions,
        Check::Paths,
        Check::Rewards,
        Check::Secrets,
    ];

    fn name(self) -> &'static str {
        match self {
            Check::Hubs => "Hubs",
            Check::Mobs => "Mob levels",
            Check::Professions => "Professions",
            Check::Paths => "Paths",
            Check::Rewards => "Rewards",
            Check::Secrets => "Secrets",
        }
    }
}

/// The Land's edits, and the zone looked at.
type Of = ([u64; 2], String);

/// The tool's work: the zone and check chosen, its review, and its professions once asked for.
#[derive(Default)]
pub(super) struct Reviewing {
    pub(super) zone: Option<String>,
    pub(super) check: Check,
    zone_check: Checked<Of, ZoneCheck>,
    working: Option<(Of, Loading<Result<Skilling, String>>)>,
    pub(super) skilling: Option<(Of, Result<Skilling, String>)>,
}

impl Reviewing {
    /// Whether it draws something of its own that the not-ready marks would be in the way of.
    pub(super) fn hides_marks(&self) -> bool {
        self.zone.is_some() && self.check != Check::Paths
    }

    /// The zone's review, if it's been worked out.
    pub(super) fn zone_check(&self) -> Option<&ZoneCheck> {
        let of = self.zone.as_deref()?;
        let check = self.zone_check.have()?.as_ref().ok()?;
        (check.zone.id == of).then_some(check)
    }

    /// The zone's professions, whatever the Land's been changed to since.
    fn professions(&self) -> Option<(&Of, &Result<Skilling, String>)> {
        let zone = self.zone.as_deref()?;
        let (of, done) = self.skilling.as_ref()?;
        (of.1 == zone).then_some((of, done))
    }

    /// What `check` finds wrong, or None till it's been worked out.
    fn problems(&self, check: Check) -> Option<&[Found]> {
        if check == Check::Professions {
            let (_, done) = self.professions()?;
            return Some(done.as_ref().map_or(&[], |s| &s.problems));
        }
        let r = &self.zone_check()?.review;
        Some(match check {
            Check::Hubs => &r.hubs,
            Check::Mobs => &r.mobs,
            Check::Paths => &r.paths,
            Check::Rewards => &r.rewards,
            Check::Secrets | Check::Professions => &r.secrets,
        })
    }
}

/// How far `levels` are past a zone's: over its highest, less than 0 for under its lowest, or 0
/// within them.
fn past(levels: [i64; 2], zone: [i64; 2]) -> i64 {
    if levels[1] > zone[1] {
        levels[1] - zone[1]
    } else {
        (levels[1] - zone[0]).min(0)
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let of = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(of(a.r(), b.r()), of(a.g(), b.g()), of(a.b(), b.b()))
}

/// A mob's colour: green within its zone's levels, through yellow to red over them and to blue
/// under, or grey where the zone has none.
fn mob_colour(levels: [i64; 2], zone: Option<[i64; 2]>) -> Color32 {
    let Some(zone) = zone else { return GREY };
    let past = past(levels, zone) as f32 / FULL_LEVELS;
    if past < 0.0 {
        mix(GREEN, BLUE, -past)
    } else if past < 0.5 {
        mix(GREEN, YELLOW, past * 2.0)
    } else {
        mix(YELLOW, RED, past * 2.0 - 1.0)
    }
}

fn ease_colour(ease: Ease) -> Color32 {
    match ease {
        Ease::Green => GREEN,
        Ease::Yellow => YELLOW,
        Ease::Red => RED,
    }
}

fn levels(l: [i64; 2]) -> String {
    match l {
        [a, b] if a == b => format!("level {a}"),
        [a, b] => format!("levels {a} to {b}"),
    }
}

/// What gives a profession skill at `cell`, in words.
fn cell_says(name: &str, cell: &SkillCell) -> String {
    let by: Vec<String> = cell
        .by
        .iter()
        .map(|a| {
            let from = match a.from {
                From::Nodes => "nodes",
                From::Bodies => "skinnable mobs",
                From::Catches => "catches",
                From::Recipes => "recipes",
            };
            let ease = match a.ease {
                Ease::Green => "easy",
                Ease::Yellow => "slow",
                Ease::Red => "too few",
            };
            format!("{from} {ease}")
        })
        .collect();
    let by = match by.is_empty() {
        true => "nothing gives skill".into(),
        false => by.join(", "),
    };
    format!("{name} at {}: {by}", cell.skill)
}

/// A hub's marks for what it has: a square for each vendor, a diamond for each that repairs, and a
/// dot for each profession trained.
enum Mark {
    Vendor,
    Repair,
    Trains(Color32),
}

impl Mark {
    fn draw(&self, painter: &egui::Painter, at: egui::Pos2) {
        let edge = Stroke::new(1.0, Color32::BLACK);
        let r = 4.5;
        match self {
            Mark::Vendor => {
                let square = egui::Rect::from_center_size(at, egui::Vec2::splat(r * 2.0));
                painter.rect(square, 0.0, YELLOW, edge, egui::StrokeKind::Outside);
            }
            Mark::Repair => {
                let corners = [[0.0, -r], [r, 0.0], [0.0, r], [-r, 0.0]];
                let corners = corners.map(|[x, y]| at + egui::vec2(x, y) * 1.3).to_vec();
                painter.add(egui::Shape::convex_polygon(corners, BLUE, edge));
            }
            Mark::Trains(colour) => {
                painter.circle(at, r, *colour, edge);
            }
        }
    }

    /// Its row in the legend.
    fn legend(&self, ui: &mut egui::Ui, text: &str) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        self.draw(ui.painter(), rect.center());
        ui.label(text);
    }
}

/// The professions trained in `hubs`, in order, each with its dots' colour.
fn trained(hubs: &[HubReview]) -> Vec<(&str, Color32)> {
    let all: std::collections::BTreeSet<&str> = hubs
        .iter()
        .flat_map(|h| h.trains.iter().map(String::as_str))
        .collect();
    all.into_iter()
        .enumerate()
        .map(|(n, id)| (id, TRAINS[n % TRAINS.len()]))
        .collect()
}

fn legend(ui: &mut egui::Ui, check: Check, zone: &ZoneCheck) {
    ui.horizontal_wrapped(|ui| match check {
        Check::Hubs | Check::Professions => {
            Mark::Vendor.legend(ui, "a vendor");
            Mark::Repair.legend(ui, "one that repairs");
            for (id, colour) in trained(&zone.hubs) {
                let name = id.rsplit([':', '/']).next().unwrap_or(id);
                Mark::Trains(colour).legend(ui, &format!("trains {name}"));
            }
        }
        Check::Mobs => {
            let words = [
                (BLUE, "under the zone's levels"),
                (GREEN, "in them"),
                (YELLOW, "a little over"),
                (RED, "5 or more over"),
            ];
            for (colour, text) in words {
                Mark::Trains(colour).legend(ui, text);
            }
            ui.label(format!(
                "A red ring's more than {MOB_OVER} over, too high for the zone."
            ));
        }
        Check::Paths => {
            ui.label("Roads are pale, and red where they're in trouble. A red ring's a spot in a cave.");
        }
        Check::Rewards => {
            ui.label("The gear no quest in the zone gives.");
        }
        Check::Secrets => {
            ui.label("A red ring's a secret or readable that breaks its rules.");
        }
    });
}

/// How easily each profession levels through the zone: a row each, and a cell for each skill.
fn table(ui: &mut egui::Ui, s: &Skilling) {
    ui.horizontal_wrapped(|ui| {
        for (ease, text) in [
            (Ease::Green, "easy to level"),
            (Ease::Yellow, "slow"),
            (Ease::Red, "stuck"),
        ] {
            Mark::Trains(ease_colour(ease)).legend(ui, text);
        }
        ui.label(format!("Skills {} to {}", s.skills[0], s.skills[1]));
    });
    egui::Grid::new("skilling").num_columns(2).show(ui, |ui| {
        for row in &s.rows {
            ui.label(&row.name);
            let size = egui::vec2(230.0, 14.0);
            let (rect, cells) = ui.allocate_exact_size(size, egui::Sense::hover());
            let wide = rect.width() / row.cells.len().max(1) as f32;
            for (n, cell) in row.cells.iter().enumerate() {
                let left = rect.left() + n as f32 * wide;
                let at = egui::Rect::from_min_size(egui::pos2(left, rect.top()), egui::vec2(wide, size.y));
                ui.painter().rect_filled(at, 0.0, ease_colour(cell.ease));
            }
            let pointed = cells.hover_pos().and_then(|p| {
                let n = ((p.x - rect.left()) / wide) as usize;
                row.cells.get(n)
            });
            if let Some(cell) = pointed {
                cells.on_hover_text_at_pointer(cell_says(&row.name, cell));
            }
            ui.end_row();
        }
    });
}

impl EditScreen {
    /// Chooses the zone under the camera, or the first, where none's chosen or it's gone, and keeps
    /// its review up with the Land.
    fn keep_review(&mut self, ctx: &egui::Context) {
        let Some(editing) = &self.editing else { return };
        let r = &mut self.reviewing;
        if let Some((of, done)) = r
            .working
            .as_ref()
            .and_then(|(of, l)| l.take().map(|done| (of.clone(), done)))
        {
            r.working = None;
            r.skilling = Some((of, done));
        }
        let zones = editing.zones();
        if r.zone.as_ref().is_none_or(|id| zones.iter().all(|z| z.id != *id)) {
            let under = self.fly.map(|f| [f64::from(f.at.x), f64::from(f.at.z)]);
            let here = zones
                .iter()
                .find(|z| under.is_some_and(|at| inside(&z.points, at)));
            r.zone = here.or(zones.first()).map(|z| z.id.clone());
        }
        let Some(zone) = r.zone.clone() else { return };
        if self.stroking {
            return;
        }
        // Another zone's is wanted at once, rather than once it's settled.
        if r.zone_check().is_none()
            && !r.zone_check.working()
            && !r.zone_check.is_for(&(editing.edits(), zone.clone()))
        {
            r.zone_check.forget();
        }
        r.zone_check.keep_up(ctx, (editing.edits(), zone.clone()), || {
            let mut copy = editing.checking();
            Loading::start(ctx, move || copy.zone(&zone))
        });
    }

    /// The buttons that switch between the tools that look the Land over.
    pub(super) fn review_switch(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy();
        for (tool, name) in [
            (Tool::Review, "Zone checks"),
            (Tool::Finds, Tool::Finds.name()),
            (Tool::Way, Tool::Way.name()),
            (Tool::Measure, Tool::Measure.name()),
        ] {
            let button = egui::Button::selectable(self.brush.tool == tool, name);
            if ui.add_enabled(!busy, button).on_hover_text(tool.tip()).clicked() {
                self.brush.pick(tool);
            }
        }
        ui.separator();
    }

    pub(super) fn review_tools(&mut self, ui: &mut egui::Ui) {
        self.keep_review(ui.ctx());
        let Some(editing) = &self.editing else { return };
        let r = &mut self.reviewing;
        let zones = editing.zones();
        let Some(zone) = r.zone.clone() else {
            ui.label("Draw a zone with the Zones tool, then review it here.");
            return;
        };
        let named = |id: &str| {
            let z = zones.iter().find(|z| z.id == id);
            z.filter(|z| !z.name.is_empty())
                .map_or_else(|| id.to_string(), |z| z.name.clone())
        };
        egui::ComboBox::from_label("Zone")
            .selected_text(named(&zone))
            .show_ui(ui, |ui| {
                for z in &zones {
                    ui.selectable_value(&mut r.zone, Some(z.id.clone()), named(&z.id));
                }
            });
        if ui
            .button("Traps…")
            .on_hover_text("Where a character can get in and not out, with the Finds tool")
            .clicked()
        {
            self.finds.open_traps(zone);
            self.brush.pick(Tool::Finds);
        }
    }

    /// The pane listing what the check finds.
    pub(super) fn review_window(&mut self, ctx: &egui::Context) {
        let (Tool::Review, Some(view), Some(editing)) = (self.brush.tool, self.view_rect, &self.editing)
        else {
            return;
        };
        let r = &self.reviewing;
        let Some(zone) = &r.zone else { return };
        let now = (editing.edits(), zone.clone());
        let (mut to, mut work_out, mut chosen) = (None, false, r.check);
        egui::Window::new("Zone checks")
            .constrain_to(view)
            .default_pos(view.left_top() + egui::vec2(8.0, 8.0))
            .default_width(360.0)
            .show(ctx, |ui| {
                let check = r.check;
                if let Some(Err(e)) = r.zone_check.have() {
                    ui.colored_label(RED, e);
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    for check in Check::ALL {
                        let name = match r.problems(check).map_or(0, <[Found]>::len) {
                            0 => RichText::new(check.name()),
                            n => RichText::new(format!("{} ({n})", check.name())).color(RED),
                        };
                        ui.selectable_value(&mut chosen, check, name);
                    }
                });
                let Some(found) = r.zone_check() else {
                    ui.spinner();
                    ui.label("Reviewing the zone…");
                    return;
                };
                if let Some(problems) = r.problems(check) {
                    let heading = match problems.len() {
                        0 => format!("{}: nothing to fix", check.name()),
                        n => format!("{}: {n} to fix", check.name()),
                    };
                    ui.label(RichText::new(heading).strong().size(16.0));
                }
                if check == Check::Professions {
                    let have = r.professions();
                    if r.working.is_some() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Reading the World…");
                        });
                    } else if have.is_none_or(|(of, _)| *of != now) {
                        if have.is_some() {
                            ui.label("The Land's changed since this was worked out.");
                        }
                        work_out = ui
                            .button("Work out professions")
                            .on_hover_text("Whether each can level through the zone. It reads the whole World, as it was last saved but for this Land's records.")
                            .clicked();
                    }
                    match have {
                        Some((_, Ok(s))) => table(ui, s),
                        Some((_, Err(e))) => {
                            ui.colored_label(RED, e);
                        }
                        None => {}
                    }
                }
                legend(ui, check, found);
                egui::ScrollArea::vertical()
                    .max_height(view.height() * 0.45)
                    .show(ui, |ui| {
                        for f in r.problems(check).unwrap_or_default() {
                            ui.separator();
                            ui.label(RichText::new(super::ready::said(f)).strong());
                            for fix in &f.fixes {
                                ui.label(format!("• {fix}"));
                            }
                            if f.at.is_some() && ui.button("Go to").clicked() {
                                to = Some(f.clone());
                            }
                        }
                    });
            });
        if work_out {
            let copy = editing.checking();
            let id = zone.clone();
            let work = Loading::start(ctx, move || copy.skilling(&id));
            self.reviewing.working = Some((now, work));
        }
        self.reviewing.check = chosen;
        if let Some(f) = to {
            self.go_to(&f);
        }
    }

    /// What the check looked at, over a darkened view.
    pub(super) fn draw_review(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        let (Tool::Review, Some(editing), Some(zone)) =
            (self.brush.tool, &self.editing, self.reviewing.zone_check())
        else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        painter.rect_filled(rect, 0.0, Color32::from_black_alpha(WASH));
        let shown = |at: [f64; 2]| view.screen(at, view.ground(at)).map(|s| egui::pos2(s[0], s[1]));
        let line = |points: &mut dyn Iterator<Item = [f64; 2]>, stroke: Stroke| {
            let mut last = None;
            for at in points {
                let here = shown(at);
                if let (Some(a), Some(b)) = (last, here) {
                    painter.line_segment([a, b], stroke);
                }
                last = here;
            }
        };
        let points = &zone.zone.points;
        line(
            &mut points.iter().chain(points.first()).copied(),
            Stroke::new(2.0, INK),
        );
        let check = self.reviewing.check;
        match check {
            Check::Hubs | Check::Professions => {
                for hub in &zone.hubs {
                    draw_hub(painter, &view, hub, &trained(&zone.hubs));
                }
            }
            Check::Mobs => draw_mobs(painter, &view, &zone.mobs, zone.levels, pointer),
            Check::Paths => {
                for road in &zone.roads {
                    line(
                        &mut road.iter().copied(),
                        Stroke::new(2.0, INK.gamma_multiply(0.5)),
                    );
                }
            }
            Check::Rewards | Check::Secrets => {}
        }
        // The not-ready marks show what's wrong with its paths, and its mobs say it themselves.
        if !matches!(check, Check::Paths | Check::Mobs) {
            let problems = self.reviewing.problems(check).unwrap_or_default();
            draw_found(painter, &view, problems, false, pointer);
        }
    }
}

/// A hub: how far it reaches, what it's called, its quests against those it wants, and what's in it.
fn draw_hub(painter: &egui::Painter, view: &Seen, hub: &HubReview, trained: &[(&str, Color32)]) {
    let shown = |at: [f64; 2]| view.screen(at, view.ground(at)).map(|s| egui::pos2(s[0], s[1]));
    const DASHES: usize = 36;
    for n in 0..DASHES {
        let at = |half: f64| {
            let (sin, cos) = ((n as f64 + half) / DASHES as f64 * std::f64::consts::TAU).sin_cos();
            shown([hub.at[0] + cos * hub.reach, hub.at[1] + sin * hub.reach])
        };
        if let (Some(a), Some(b)) = (at(0.0), at(0.55)) {
            painter.line_segment([a, b], Stroke::new(2.0, INK));
        }
    }
    let Some(at) = shown(hub.at) else { return };
    painter.circle(at, 6.0, INK, Stroke::new(1.5, Color32::BLACK));
    let named = match hub.levels {
        Some(l) => format!("{}, {}", hub.name, levels(l)),
        None => format!("{}, no levels", hub.name),
    };
    let quests = match hub.wanted {
        Some(wanted) => format!("{} / {wanted} quests", hub.quests),
        None => format!("{} quests", hub.quests),
    };
    let text = |y: f32, text: String, size: f32| {
        let font = FontId::proportional(size);
        for (off, colour) in [(1.0, Color32::BLACK), (0.0, INK)] {
            let at = at + egui::vec2(off, y + off);
            painter.text(at, Align2::CENTER_TOP, &text, font.clone(), colour);
        }
    };
    text(10.0, named, 15.0);
    text(28.0, quests, 13.0);
    let repairs = (0..hub.repairs).map(|_| Mark::Repair);
    let dots = trained.iter().filter(|(id, _)| hub.trains.contains(*id));
    let marks: Vec<Mark> = (0..hub.vendors)
        .map(|_| Mark::Vendor)
        .chain(repairs)
        .chain(dots.map(|&(_, colour)| Mark::Trains(colour)))
        .collect();
    let left = at.x - (marks.len() as f32 - 1.0) * 7.0;
    for (n, mark) in marks.iter().enumerate() {
        mark.draw(painter, egui::pos2(left + n as f32 * 14.0, at.y + 54.0));
    }
}

/// The zone's mobs, coloured by their levels, and by the pointer which one it is.
fn draw_mobs(
    painter: &egui::Painter,
    view: &Seen,
    mobs: &[MobReview],
    zone: Option<[i64; 2]>,
    pointer: Option<egui::Pos2>,
) {
    let mut near = None;
    let mut best = 12.0;
    for mob in mobs {
        let y = view.ground(mob.at);
        let Some(s) = view.screen(mob.at, y) else { continue };
        let at = egui::pos2(s[0], s[1]);
        if !view.rect.contains(at) {
            continue;
        }
        painter.circle(
            at,
            5.0,
            mob_colour(mob.levels, zone),
            Stroke::new(1.0, Color32::BLACK),
        );
        if mob.over.is_some_and(|over| over > MOB_OVER) {
            painter.circle_stroke(at, 9.0, Stroke::new(2.5, RED));
        }
        if let Some(p) = pointer
            && distance([p.x, p.y], s) < best
        {
            best = distance([p.x, p.y], s);
            near = Some((p, mob));
        }
    }
    let Some((at, mob)) = near else { return };
    let sits = match zone.map(|z| past(mob.levels, z)) {
        None => "the zone has no levels".into(),
        Some(0) => "in the zone's levels".into(),
        Some(n) if n > 0 => format!("{n} over the zone's"),
        Some(n) => format!("{} under the zone's", -n),
    };
    tip(
        painter,
        at,
        &format!("{}, {}: {sits}", mob.name, levels(mob.levels)),
    );
}

#[cfg(test)]
mod tests;
