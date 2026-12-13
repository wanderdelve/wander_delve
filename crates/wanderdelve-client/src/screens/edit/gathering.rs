//! The Gathering tool: the Land's gathering points, where the nodes of professions that gather
//! from nodes spawn. A click on the ground places a point of the profession picked, spawning the
//! kind of node picked or any that suit its zone; a click on a point takes it away. Fill fills the
//! zone in the middle of the view with the profession picked on another thread, keeping points
//! placed by hand, and warns of skill bands left short; Clear asks whether to take away all that
//! profession's points there or only those a fill placed. The panel shows how that zone's covered.

use std::sync::Arc;

use wanderdelve_edit::Editing;
use wanderdelve_edit::gathering::{FillDone, GatherPoint, NodeProfession};
use wanderdelve_edit::outlines::inside;
use wanderdelve_edit::zones::Zone;
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::view::View as _;
use crate::loading::Loading;

/// How near a click has to be to a point to take it away, ft.
const PICK_FT: f64 = 10.0;
/// A point's dot across, points.
const DOT_PX: f32 = 3.0;
/// The dots' colours, by the profession's place in the list.
const COLOURS: [egui::Color32; 5] = [
    egui::Color32::from_rgb(122, 208, 90),
    egui::Color32::from_rgb(208, 164, 90),
    egui::Color32::from_rgb(90, 176, 208),
    egui::Color32::from_rgb(208, 90, 154),
    egui::Color32::from_rgb(200, 200, 90),
];
const NONE: &str = "The world has no profession that gathers from nodes.";

/// The tool's state.
#[derive(Default)]
pub(super) struct Gathering {
    /// The World's professions that gather from nodes, read when the tool's first chosen, or why
    /// they couldn't be.
    professions: Option<Result<Arc<Vec<NodeProfession>>, String>>,
    profession: Option<String>,
    /// The kind of node a point placed spawns, or None for any that suit its zone.
    node: Option<String>,
    /// The ground in the middle of the view, [x, z].
    pub(super) middle: Option<[f64; 2]>,
    /// The fill working, and what it fills, as said.
    filling: Option<(Loading<FillDone>, String)>,
    /// The zone and profession Clear's asking about, and its filled and hand-placed points.
    clearing: Option<Clearing>,
    /// The fills made, each with a seed of its own.
    seed: u64,
}

struct Clearing {
    zone: String,
    profession: String,
    what: String,
    filled: usize,
    hand: usize,
}

impl Gathering {
    /// Whether a fill's working.
    pub(super) fn busy(&self) -> bool {
        self.filling.is_some()
    }
}

/// The zone with levels at `at`, of the Land's.
fn zone_at(editing: &Editing, at: [f64; 2]) -> Option<Zone> {
    editing
        .zones()
        .into_iter()
        .find(|z| z.levels.is_some() && inside(&z.points, at))
}

/// `row`, red where it's short.
fn short_or_not(row: String, short: bool) -> egui::RichText {
    match short {
        true => egui::RichText::new(row).color(egui::Color32::from_rgb(230, 110, 100)),
        false => egui::RichText::new(row),
    }
}

fn zone_name(z: &Zone) -> &str {
    if z.name.is_empty() { &z.id } else { &z.name }
}

impl EditScreen {
    /// The professions, read once, and the one picked.
    fn gather_profession(&mut self) -> Option<NodeProfession> {
        let g = &mut self.gathering;
        if g.professions.is_none()
            && let Some(editing) = &mut self.editing
        {
            g.professions = Some(editing.node_professions());
        }
        let all = g.professions.as_ref()?.as_ref().ok()?;
        let picked = g
            .profession
            .as_ref()
            .and_then(|id| all.iter().find(|p| &p.id == id))
            .or_else(|| all.first())?
            .clone();
        g.profession = Some(picked.id.clone());
        Some(picked)
    }

    /// The tool's settings: the profession and node a point takes, Fill and Clear for the zone in
    /// the middle of the view, and how that zone's covered.
    pub(super) fn gather_tools(&mut self, ui: &mut egui::Ui) {
        self.take_fill();
        let Some(picked) = self.gather_profession() else {
            let why = match &self.gathering.professions {
                Some(Err(e)) => e.clone(),
                _ => NONE.to_string(),
            };
            ui.label(why);
            return;
        };
        let all = self
            .gathering
            .professions
            .as_ref()
            .and_then(|p| p.as_ref().ok())
            .cloned()
            .unwrap_or_default();
        let was = self.gathering.profession.clone();
        egui::ComboBox::from_label("Profession")
            .selected_text(&picked.name)
            .show_ui(ui, |ui| {
                for p in all.iter() {
                    ui.selectable_value(&mut self.gathering.profession, Some(p.id.clone()), &p.name);
                }
            });
        if self.gathering.profession != was {
            self.gathering.node = None;
        }
        let shown = |n: &wanderdelve_world::professions::Node| format!("{} (level {})", n.name, n.level);
        egui::ComboBox::from_label("Node")
            .selected_text(
                self.gathering
                    .node
                    .as_ref()
                    .and_then(|id| picked.nodes.iter().find(|n| &n.id == id))
                    .map_or("any that suit its zone".to_string(), shown),
            )
            .height(480.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.gathering.node, None, "any that suit its zone");
                for n in &picked.nodes {
                    ui.selectable_value(&mut self.gathering.node, Some(n.id.clone()), shown(n));
                }
            });
        ui.separator();
        if let Some((_, what)) = &self.gathering.filling {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Filling {what}…"));
            });
            return;
        }
        let zone = self
            .gathering
            .middle
            .zip(self.editing.as_ref())
            .and_then(|(at, e)| zone_at(e, at));
        let Some(zone) = zone else {
            ui.label("Look at a zone with levels to fill it and see how it's covered.");
            return;
        };
        let what = format!("{} with {}", zone_name(&zone), picked.name);
        ui.horizontal(|ui| {
            if ui
                .button("Fill")
                .on_hover_text("Fill the zone in the middle of the view, keeping points placed by hand")
                .clicked()
            {
                self.fill_zone(ui.ctx(), &picked.id, &zone.id, what.clone());
            }
            if ui.button("Clear…").clicked() {
                self.ask_clear(&picked, &zone);
            }
        });
    }

    /// The window by the view showing how the zone in the middle of it's covered.
    pub(super) fn coverage_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Gather || self.gathering.filling.is_some() {
            return;
        }
        let Some(view) = self.view_rect else {
            return;
        };
        let Some(picked) = self.gather_profession() else {
            return;
        };
        let zone = self
            .gathering
            .middle
            .zip(self.editing.as_ref())
            .and_then(|(at, e)| zone_at(e, at));
        let Some(zone) = zone else {
            return;
        };
        egui::Window::new("Coverage")
            .title_bar(false)
            .resizable(false)
            .constrain_to(view)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(view.right_top() + egui::vec2(-12.0, 12.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(view.height() - 60.0)
                    .show(ui, |ui| self.coverage(ui, &picked, &zone));
            });
    }

    /// How `zone`'s covered for `profession`: a row for each skill band, with the points it wants
    /// and has, and under it a row for each kind it needs.
    fn coverage(&mut self, ui: &mut egui::Ui, profession: &NodeProfession, zone: &Zone) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let c = match editing.gather_coverage(&profession.id, &zone.id) {
            Ok(c) => c,
            Err(e) => {
                ui.label(e);
                return;
            }
        };
        let by_hand = |hand: usize| match hand {
            0 => String::new(),
            n => format!(", {n} by hand"),
        };
        let nodes = if c.target == 1 { "node" } else { "nodes" };
        ui.label(format!(
            "{}, {}: {} {nodes} up, {} of {} points{}",
            zone_name(zone),
            profession.name,
            c.target,
            c.points,
            c.wanted,
            by_hand(c.hand)
        ));
        egui::Grid::new("coverage").striped(true).show(ui, |ui| {
            for band in &c.bands {
                let short = band.points < band.wanted;
                let row = format!("{} of {}{}", band.points, band.wanted, by_hand(band.hand));
                ui.strong(format!("skill {}-{}", band.skills[0], band.skills[1]));
                ui.label(short_or_not(row, short));
                ui.end_row();
                for kind in &band.kinds {
                    let row = format!("{}{}", kind.points, by_hand(kind.hand));
                    ui.label(format!("   {}", kind.name));
                    ui.label(short_or_not(row, kind.points == 0));
                    ui.end_row();
                }
            }
        });
    }

    /// Starts filling `zone` with `profession` on another thread.
    fn fill_zone(&mut self, ctx: &egui::Context, profession: &str, zone: &str, what: String) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        self.gathering.seed += 1;
        match editing.filling(profession, zone, self.gathering.seed) {
            Ok(filling) => {
                let loading = Loading::start(ctx, move || filling.work());
                self.gathering.filling = Some((loading, what));
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Places the fill once it's worked out, as one change to undo, and says what it did.
    pub(super) fn take_fill(&mut self) {
        let Some(done) = self.gathering.filling.as_ref().and_then(|(l, _)| l.take()) else {
            return;
        };
        let (_, what) = self.gathering.filling.take().expect("filling");
        let Some(editing) = &mut self.editing else {
            return;
        };
        match editing.fill_with(done) {
            Ok(report) => {
                editing.end_stroke();
                let short: Vec<String> = report.bands.iter().filter_map(|b| b.advice.clone()).collect();
                self.problem = Some(match short.is_empty() {
                    true => format!("Filled {what}."),
                    false => format!(
                        "Filled {what}, but some skill bands have nothing to gather: {}.",
                        short.join("; ")
                    ),
                });
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Asks whether to clear `profession`'s points from `zone`, all of them or only those a fill
    /// placed.
    fn ask_clear(&mut self, profession: &NodeProfession, zone: &Zone) {
        let mine: Vec<GatherPoint> = self
            .editing
            .as_ref()
            .map(Editing::gather_points)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.profession == profession.id && inside(&zone.points, p.at))
            .collect();
        if mine.is_empty() {
            self.problem = Some(format!("{} has no {} points.", zone_name(zone), profession.name));
            return;
        }
        let hand = mine.iter().filter(|p| !p.filled).count();
        self.gathering.clearing = Some(Clearing {
            zone: zone.id.clone(),
            profession: profession.id.clone(),
            what: format!("{} from {}", profession.name, zone_name(zone)),
            filled: mine.len() - hand,
            hand,
        });
    }

    /// The window Clear asks in.
    pub(super) fn clear_window(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.gathering.clearing else {
            return;
        };
        let mut answer = None;
        egui::Window::new("Clear gathering points")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Clear {}?", c.what));
                let s = |n: usize| if n == 1 { "" } else { "s" };
                ui.label(format!(
                    "{} filled point{} and {} placed by hand.",
                    c.filled,
                    s(c.filled),
                    c.hand
                ));
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(c.filled > 0, egui::Button::new("Only filled ones"))
                        .clicked()
                    {
                        answer = Some(Some(true));
                    }
                    if ui.button("All of them").clicked() {
                        answer = Some(Some(false));
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(None);
                    }
                });
            });
        let Some(answer) = answer else {
            return;
        };
        let c = self.gathering.clearing.take().expect("clearing");
        let (Some(only_filled), Some(editing)) = (answer, &mut self.editing) else {
            return;
        };
        match editing.clear_gathering(&c.profession, &c.zone, only_filled) {
            Ok(gone) => {
                editing.end_stroke();
                let filled = if only_filled { "filled " } else { "" };
                let s = if gone == 1 { "" } else { "s" };
                self.problem = Some(format!("Took {gone} {filled}point{s} of {} away.", c.what));
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// A click over the view: takes away the point by it, or places one there.
    pub(super) fn gather_input(&mut self, pointer: &super::pick::Pointer, hovered: bool) {
        if self.brush.tool != Tool::Gather || self.busy() || !(pointer.pressed && hovered) {
            return;
        }
        let Some(g) = pointer.ground else {
            return;
        };
        let at = [f64::from(g.x), f64::from(g.z)];
        let Some(profession) = self.gather_profession() else {
            self.problem = Some(NONE.into());
            return;
        };
        let node = self.gathering.node.clone();
        let Some(editing) = &mut self.editing else {
            return;
        };
        let near = editing
            .gather_points()
            .into_iter()
            .find(|p| (p.at[0] - at[0]).hypot(p.at[1] - at[1]) <= PICK_FT);
        let done = match near {
            Some(p) => editing.remove_gather_points(&[p.id]),
            None => editing
                .add_gather_point(&profession.id, at, node.as_slice())
                .map(drop),
        };
        match done {
            Ok(()) => {
                editing.end_stroke();
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The points over the view while the tool's chosen: a dot each, coloured by profession,
    /// those placed by hand ringed.
    pub(super) fn draw_gathering(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        if self.brush.tool != Tool::Gather {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let professions = self.gathering.professions.as_ref().and_then(|p| p.as_ref().ok());
        let view = Seen {
            camera,
            rect,
            editing,
        };
        for p in editing.gather_points() {
            let y = p.y.unwrap_or_else(|| view.ground(p.at));
            let Some([x, sy]) = view.screen(p.at, y) else {
                continue;
            };
            let place = professions
                .and_then(|all| all.iter().position(|pr| pr.id == p.profession))
                .unwrap_or(0);
            let at = egui::pos2(x, sy);
            painter.circle_filled(at, DOT_PX, COLOURS[place % COLOURS.len()]);
            if !p.filled {
                painter.circle_stroke(at, DOT_PX, egui::Stroke::new(1.5, egui::Color32::WHITE));
            }
        }
    }
}
