//! The Groups tool, in the flow worked in: its groups as rings on its masses' floors, and its
//! patrols as paths. Placing groups, a click in a mass places one and a click on one picks it to
//! name, tag and rate, and dragging one moves it. Drawing a patrol, each click adds where it walks
//! to, and Finish patrol places it.

use egui::{Color32, Pos2, Stroke};
use wanderdelve_edit::groups::{Difficulty, Group, GroupChange};
use wanderdelve_render::camera::Camera;

use super::overlay::{details, take_away};
use super::tool_panel::next_row;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;

/// How far a press moves before it drags, ft.
const DRAG_FT: f64 = 2.0;
/// How near a group's middle, on the screen, a press takes it, points.
const GRAB_PX: f32 = 12.0;
/// How many sides a ring's drawn with.
const RING_SIDES: usize = 32;

/// What a click does: places groups or draws a patrol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Doing {
    #[default]
    Groups,
    Patrols,
}

/// The Groups tool's state.
#[derive(Default)]
pub(super) struct Grouping {
    pub doing: Doing,
    pub difficulty: Difficulty,
    pub picked: Option<String>,
    /// A group held to drag: its id, where the press was, and where it stood.
    held: Option<(String, [f64; 2], [f64; 3], bool)>,
    /// A patrol being drawn: where it starts, then where it walks to.
    pub drawing: Vec<[f64; 3]>,
    /// The tag picked to add to the group picked.
    adding: String,
}

impl Grouping {
    /// Takes back the patrol point clicked last, then lets go of what's picked. False when there
    /// was nothing.
    pub fn escape(&mut self) -> bool {
        if self.drawing.pop().is_some() {
            return true;
        }
        self.held = None;
        self.picked.take().is_some()
    }
}

/// A difficulty's colour on the view.
fn colour_of(d: Difficulty) -> Color32 {
    match d {
        Difficulty::Easy => Color32::from_rgb(140, 220, 140),
        Difficulty::Normal => Color32::from_rgb(255, 210, 90),
        Difficulty::Hard => Color32::from_rgb(255, 140, 70),
        Difficulty::Deadly => Color32::from_rgb(240, 70, 70),
    }
}

impl EditScreen {
    /// The flow worked in's groups and patrols, none where no flow's picked.
    fn groups_here(&self) -> Vec<Group> {
        match &self.editing {
            Some(e) if e.flow().is_some() => e.groups().unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Where a group goes for a click on the ground at `ground`: on the floor of the mass there, or
    /// on the ground in an unlifted surface mass or none.
    fn group_spot(&self, ground: glam::Vec3) -> [f64; 3] {
        let (x, y, z) = (f64::from(ground.x), f64::from(ground.y), f64::from(ground.z));
        match self.mass_under([x, z]) {
            Some(m) if !m.is_surface() || m.lifted => [x, m.at[1], z],
            _ => [x, y, z],
        }
    }

    /// The group whose middle is nearest screen point `p`, within GRAB_PX.
    fn group_under(&self, p: Pos2, view: &Seen) -> Option<Group> {
        self.groups_here()
            .into_iter()
            .filter_map(|g| Some((view.spot_at([g.at[0], g.at[2]], g.at[1])?.distance(p), g)))
            .filter(|(d, _)| *d <= GRAB_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, g)| g)
    }

    /// Whether a press works the tool rather than the camera: on a group, to drag it.
    pub(super) fn group_takes(&self, px: [f32; 2], view: &Seen) -> bool {
        self.grouping.doing == Doing::Groups && self.group_under(Pos2::new(px[0], px[1]), view).is_some()
    }

    /// The tool's row: the flow worked in, what a click does, a new group's difficulty, and the
    /// patrol being drawn.
    pub(super) fn group_tools(&mut self, ui: &mut egui::Ui) {
        self.flow_picker(ui);
        if self.flow_picked().is_none() {
            return;
        }
        next_row(ui);
        let g = &mut self.grouping;
        let was = g.doing;
        ui.selectable_value(&mut g.doing, Doing::Groups, "Place groups");
        ui.selectable_value(&mut g.doing, Doing::Patrols, "Draw patrols");
        if g.doing != was {
            g.drawing.clear();
            g.held = None;
        }
        next_row(ui);
        egui::ComboBox::from_label("New difficulty")
            .selected_text(g.difficulty.name())
            .show_ui(ui, |ui| {
                for d in Difficulty::ALL {
                    ui.selectable_value(&mut g.difficulty, d, d.name());
                }
            });
        if g.doing == Doing::Patrols {
            next_row(ui);
            let n = g.drawing.len();
            ui.label(match n {
                0 => "Click where it starts".to_string(),
                1 => "Click where it walks to".to_string(),
                n => format!("{} stops", n - 1),
            });
            if ui
                .add_enabled(n >= 2, egui::Button::new("Finish patrol"))
                .clicked()
            {
                self.finish_patrol();
            }
        }
        self.size_row(ui);
        let groups = self.groups_here();
        let patrols = groups.iter().filter(|g| g.is_patrol()).count();
        next_row(ui);
        ui.label(format!(
            "{} group{}, {patrols} patrol{}",
            groups.len() - patrols,
            if groups.len() - patrols == 1 { "" } else { "s" },
            if patrols == 1 { "" } else { "s" },
        ));
    }

    /// Places the patrol drawn.
    fn finish_patrol(&mut self) {
        let points = std::mem::take(&mut self.grouping.drawing);
        let Some((&at, path)) = points.split_first() else {
            return;
        };
        let change = GroupChange {
            difficulty: Some(self.grouping.difficulty),
            path: Some(path.to_vec()),
            ..GroupChange::default()
        };
        let Some(editing) = &mut self.editing else { return };
        let done = editing.add_group(at, &change).map(|g| {
            self.grouping.picked = Some(g.id);
        });
        editing.end_stroke();
        self.keep(done);
    }

    /// The tool's presses, drags and clicks over the view.
    pub(super) fn group_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        if self.brush.tool != Tool::Groups || self.busy() || self.flow_picked().is_none() {
            return;
        }
        let editing = self.editing.as_ref().expect("open");
        let view = Seen::of(camera, rect, editing);
        if self.grouping.doing == Doing::Patrols {
            if pointer.pressed
                && let Some(g) = pointer.ground
            {
                let at = self.group_spot(g);
                self.grouping.drawing.push(at);
            }
            return;
        }
        if pointer.pressed {
            let Some(p) = pointer.at else { return };
            if let Some(g) = self.group_under(p, &view) {
                let from = pointer.spot().unwrap_or([g.at[0], g.at[2]]);
                self.grouping.picked = Some(g.id.clone());
                self.grouping.held = Some((g.id, from, g.at, false));
                return;
            }
            let Some(ground) = pointer.ground else { return };
            let at = self.group_spot(ground);
            let change = GroupChange {
                difficulty: Some(self.grouping.difficulty),
                ..GroupChange::default()
            };
            let editing = self.editing.as_mut().expect("open");
            let done = editing.add_group(at, &change).map(|g| {
                self.grouping.picked = Some(g.id);
            });
            editing.end_stroke();
            self.keep(done);
            return;
        }
        if pointer.down
            && let (Some((id, from, was, moved)), Some(to)) = (&mut self.grouping.held, pointer.spot())
        {
            let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
            if !*moved && dx.hypot(dz) < DRAG_FT {
                return;
            }
            *moved = true;
            let id = id.clone();
            let mut at = [was[0] + dx, was[1], was[2] + dz];
            if let Some(g) = pointer.ground {
                // It stands on whatever floor it's dragged over.
                let spot = self.group_spot(glam::Vec3::new(at[0] as f32, g.y, at[2] as f32));
                at[1] = spot[1];
            }
            let change = GroupChange {
                at: Some(at),
                ..GroupChange::default()
            };
            let editing = self.editing.as_mut().expect("open");
            match editing.change_group(&id, &change) {
                Ok(_) => self.problem = None,
                Err(e) => self.problem = Some(e),
            }
            return;
        }
        if pointer.released
            && let Some((_, _, _, moved)) = self.grouping.held.take()
            && moved
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
    }

    /// The tool's keys: Delete, Backspace or X takes the group picked away.
    pub(super) fn group_keys(&mut self, ui: &egui::Ui) {
        if ui.input_mut(take_away)
            && let Some(id) = self.grouping.picked.clone()
        {
            self.remove_flow_group(&id);
        }
    }

    fn remove_flow_group(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else { return };
        let done = editing.remove_group(id);
        editing.end_stroke();
        if done.is_ok() {
            self.grouping.picked = None;
        }
        self.keep(done);
    }

    /// The window the group picked shows in, by the view's right edge.
    pub(super) fn group_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Groups {
            return;
        }
        let (Some(id), Some(view)) = (self.grouping.picked.clone(), self.view_rect) else {
            return;
        };
        match self.groups_here().into_iter().find(|g| g.id == id) {
            Some(g) => details(ctx, "Group", view, |ui| self.group_details(ui, &g)),
            None => self.grouping.picked = None,
        }
    }

    fn group_details(&mut self, ui: &mut egui::Ui, g: &Group) {
        ui.set_max_width(280.0);
        let what = if g.is_patrol() { "patrol" } else { "group" };
        ui.strong(format!("Picked {what} {}", g.id));
        if !g.masses.is_empty() {
            ui.label(format!("In {}", g.masses.join(", ")));
        }
        self.group_tuning_line(ui, g);
        let mut change = GroupChange::default();
        egui::Grid::new("group fields").num_columns(2).show(ui, |ui| {
            change.name = self.zone_field(ui, egui::Id::unique(("group", "name")), "Name", &g.name, "");
            ui.end_row();
            let label = ui.label("Difficulty");
            let mut d = g.difficulty;
            egui::ComboBox::from_id_salt("group difficulty")
                .selected_text(d.name())
                .show_ui(ui, |ui| {
                    for each in Difficulty::ALL {
                        ui.selectable_value(&mut d, each, each.name());
                    }
                })
                .response
                .labelled_by(label.id);
            if d != g.difficulty {
                change.difficulty = Some(d);
            }
            ui.end_row();
            let label = ui.label("Radius");
            let mut r = g.radius;
            let drag = egui::DragValue::new(&mut r)
                .range(1.0..=200.0)
                .speed(0.5)
                .suffix(" ft");
            if ui.add(drag).labelled_by(label.id).changed() {
                change.radius = Some(r);
            }
            ui.end_row();
            let now = g.note.clone().unwrap_or_default();
            change.note = self.zone_field(ui, egui::Id::unique(("group", "note")), "Note", &now, "");
            ui.end_row();
        });
        ui.label("Tags");
        ui.horizontal_wrapped(|ui| {
            for t in &g.tags {
                if ui
                    .small_button(format!("{t} ×"))
                    .on_hover_text("Take this tag off")
                    .clicked()
                {
                    change.tags = Some(g.tags.iter().filter(|o| *o != t).cloned().collect());
                }
            }
        });
        let known = self.editing.as_mut().map(|e| e.group_tags()).unwrap_or_default();
        ui.horizontal(|ui| {
            let adding = &mut self.grouping.adding;
            let label = ui.label("Tag to add");
            egui::ComboBox::from_id_salt("group tag to add")
                .selected_text(if adding.is_empty() {
                    "pick one"
                } else {
                    adding.as_str()
                })
                .show_ui(ui, |ui| {
                    for t in known.iter().filter(|t| !g.tags.contains(t)) {
                        ui.selectable_value(adding, t.clone(), t);
                    }
                })
                .response
                .labelled_by(label.id);
            if ui
                .add_enabled(!adding.is_empty(), egui::Button::new("Add tag"))
                .clicked()
            {
                let mut tags = g.tags.clone();
                tags.push(std::mem::take(adding));
                change.tags = Some(tags);
            }
        });
        if change != GroupChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_group(&g.id, &change).map(drop);
            editing.end_stroke();
            self.keep(done);
        }
        ui.separator();
        if ui.button("Remove").clicked() {
            self.remove_flow_group(&g.id);
        }
    }

    /// The groups over the view: each a ring as wide as its radius on its floor, in its
    /// difficulty's colour with its name, a patrol's path as a line through its stops, the picked
    /// one white; and the patrol being drawn.
    pub(super) fn draw_groups(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        // Units are placed in their rings.
        if !matches!(self.brush.tool, Tool::Groups | Tool::Unit) {
            return;
        }
        let Some(editing) = &self.editing else { return };
        let view = Seen::of(camera, rect, editing);
        let spot = |p: [f64; 3]| view.spot_at([p[0], p[2]], p[1]);
        let line = |points: &[[f64; 3]], stroke: Stroke| {
            for w in points.windows(2) {
                if let (Some(a), Some(b)) = (spot(w[0]), spot(w[1])) {
                    painter.line_segment([a, b], stroke);
                }
            }
        };
        for g in self.groups_here() {
            let colour = match self.grouping.picked.as_deref() == Some(g.id.as_str()) {
                true => Color32::WHITE,
                false => colour_of(g.difficulty),
            };
            let step = std::f64::consts::TAU / RING_SIDES as f64;
            let ring: Vec<[f64; 3]> = (0..=RING_SIDES)
                .map(|i| {
                    let a = step * i as f64;
                    [
                        g.at[0] + g.radius * a.cos(),
                        g.at[1],
                        g.at[2] + g.radius * a.sin(),
                    ]
                })
                .collect();
            line(&ring, Stroke::new(1.5, colour));
            line(&g.points(), Stroke::new(2.5, colour));
            if let Some(p) = spot(g.at) {
                painter.circle_filled(p, 4.0, colour);
                painter.text(
                    p + egui::vec2(0.0, -8.0),
                    egui::Align2::CENTER_BOTTOM,
                    &g.name,
                    egui::FontId::proportional(13.0),
                    colour,
                );
            }
        }
        let drawing = &self.grouping.drawing;
        let colour = colour_of(self.grouping.difficulty);
        line(drawing, Stroke::new(2.5, colour));
        for &p in drawing {
            if let Some(p) = spot(p) {
                painter.circle_stroke(p, 5.0, Stroke::new(2.0, colour));
            }
        }
    }
}
