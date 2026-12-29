//! The Masses tool, in the flow worked in: its masses drawn over the view, each a box of lines from
//! its floor to its ceiling, or an outline on the ground for a surface mass. A drag over the ground
//! draws a new one, a box corner to corner or a round from its middle out; a click on one picks it to
//! set its name, type, space, size and the rest, and dragging one picked moves it. Marking, a click
//! in one mass and then in another marks a way between them of the kind chosen.

use egui::{Color32, Pos2, Stroke};
use wanderdelve_edit::masses::{Cut, Mark, MarkChange, MarkEnd, MarkKind, Mass, MassChange, MassType, Shape};
use wanderdelve_edit::outlines::inside;
use wanderdelve_render::camera::Camera;

use super::overlay::{details, take_away};
use super::tool_panel::next_row;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::theme;

/// How far a press moves before it draws or drags, ft.
const DRAG_FT: f64 = 2.0;
/// How near a marking's line a click picks it, points.
const MARK_PX: f32 = 8.0;
/// How far off what's gone to is looked at from, ft.
const LOOK_FROM_FT: f32 = 200.0;
/// The height a new structure or cave mass takes, ft.
pub(super) const NEW_HEIGHT_FT: f64 = 16.0;

/// What a click does: draws masses or marks ways between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Doing {
    #[default]
    Masses,
    Marks,
}

/// What's picked: a mass or a marking, by id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Picked {
    Mass(String),
    Mark(String),
}

/// A drag under way: drawing a new mass from a point, or moving the mass picked from where its
/// middle was.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    Drawing {
        from: [f64; 2],
        to: [f64; 2],
    },
    Moving {
        id: String,
        from: [f64; 2],
        middle: [f64; 3],
        moved: bool,
    },
}

/// The Masses tool's state.
pub(super) struct Massing {
    pub doing: Doing,
    pub shape: Shape,
    pub kind: MassType,
    pub height: f64,
    pub mark_kind: MarkKind,
    pub picked: Option<Picked>,
    held: Option<Held>,
    /// A marking's first end, while its second's to be clicked.
    from: Option<MarkEnd>,
}

impl Default for Massing {
    fn default() -> Massing {
        Massing {
            doing: Doing::Masses,
            shape: Shape::Box,
            kind: MassType::Structure,
            height: NEW_HEIGHT_FT,
            mark_kind: MarkKind::Door,
            picked: None,
            held: None,
            from: None,
        }
    }
}

impl Massing {
    /// Lets go of what's being drawn or marked, then of what's picked. False when there was
    /// nothing.
    pub fn escape(&mut self) -> bool {
        if self.held.take().is_some() || self.from.take().is_some() {
            return true;
        }
        self.picked.take().is_some()
    }
}

/// A type's colour on the view.
fn colour_of(kind: MassType) -> Color32 {
    match kind {
        MassType::Structure => Color32::from_rgb(120, 180, 255),
        MassType::Cave => Color32::from_rgb(200, 140, 90),
        MassType::Surface => Color32::from_rgb(140, 220, 120),
    }
}

/// A marking kind's colour on the view, as `mass picture` draws it.
fn mark_colour(kind: MarkKind) -> Color32 {
    match kind {
        MarkKind::Door => Color32::from_rgb(255, 220, 90),
        MarkKind::Stairs => Color32::from_rgb(255, 140, 90),
        MarkKind::Ladder => Color32::from_rgb(184, 115, 242),
        MarkKind::Hole => Color32::from_rgb(240, 90, 90),
        MarkKind::Gap => Color32::from_rgb(90, 230, 230),
    }
}

/// The mass a new one's drag draws: a box from corner `from` to `to`, or a round from its middle
/// `from` out to `to`.
pub(super) fn drawn(shape: Shape, from: [f64; 2], to: [f64; 2]) -> MassChange {
    match shape {
        Shape::Box => MassChange {
            at: Some(vec![(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0]),
            size: Some([(to[0] - from[0]).abs(), (to[1] - from[1]).abs()]),
            ..MassChange::default()
        },
        Shape::Round => MassChange {
            at: Some(from.to_vec()),
            radius: Some((to[0] - from[0]).hypot(to[1] - from[1])),
            ..MassChange::default()
        },
    }
}

/// How far `p` is from the segment `a` to `b`, on the screen.
fn off_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

impl EditScreen {
    /// The flow worked in's masses and markings, none where no flow's picked.
    fn masses_here(&self) -> (Vec<Mass>, Vec<Mark>) {
        let Some(e) = &self.editing else {
            return (Vec::new(), Vec::new());
        };
        if e.flow().is_none() {
            return (Vec::new(), Vec::new());
        }
        (e.masses().unwrap_or_default(), e.marks().unwrap_or_default())
    }

    /// The mass under point (x, z) on the ground, the smallest where several are.
    pub(super) fn mass_under(&self, at: [f64; 2]) -> Option<Mass> {
        let (masses, _) = self.masses_here();
        masses
            .into_iter()
            .filter(|m| inside(&m.outline(), at))
            .min_by(|a, b| a.floor_area().total_cmp(&b.floor_area()))
    }

    /// The marking whose line passes nearest screen point `p`, within MARK_PX.
    fn mark_under(&self, p: Pos2, view: &Seen) -> Option<Mark> {
        let (_, marks) = self.masses_here();
        marks
            .into_iter()
            .filter_map(|k| {
                let a = view.spot_at([k.from.at[0], k.from.at[2]], k.from.at[1])?;
                let b = view.spot_at([k.to.at[0], k.to.at[2]], k.to.at[1])?;
                Some((off_segment(p, a, b), k))
            })
            .filter(|(d, _)| *d <= MARK_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, k)| k)
    }

    /// Whether a press at `pointer` works the tool: anywhere over the ground once a flow's picked,
    /// drawing masses.
    pub(super) fn mass_takes(&self, ground: bool) -> bool {
        self.massing.doing == Doing::Masses && ground && self.flow_picked().is_some()
    }

    /// The tool's row: the flow worked in, what a click does, and what a new mass or marking is.
    pub(super) fn mass_tools(&mut self, ui: &mut egui::Ui) {
        self.flow_picker(ui);
        if self.flow_picked().is_none() {
            return;
        }
        next_row(ui);
        let m = &mut self.massing;
        let was = m.doing;
        ui.selectable_value(&mut m.doing, Doing::Masses, "Draw masses");
        ui.selectable_value(&mut m.doing, Doing::Marks, "Mark ways");
        if m.doing != was {
            m.held = None;
            m.from = None;
        }
        next_row(ui);
        match m.doing {
            Doing::Masses => {
                egui::ComboBox::from_label("New type")
                    .selected_text(m.kind.name())
                    .show_ui(ui, |ui| {
                        for (k, _) in MassType::ALL {
                            ui.selectable_value(&mut m.kind, k, k.name());
                        }
                    });
                ui.selectable_value(&mut m.shape, Shape::Box, "Box");
                ui.selectable_value(&mut m.shape, Shape::Round, "Round");
                if m.kind != MassType::Surface {
                    let label = ui.label("Height");
                    let drag = egui::DragValue::new(&mut m.height)
                        .range(1.0..=400.0)
                        .speed(0.5)
                        .suffix(" ft");
                    ui.add(drag).labelled_by(label.id);
                }
            }
            Doing::Marks => {
                egui::ComboBox::from_label("New kind")
                    .selected_text(m.mark_kind.name())
                    .show_ui(ui, |ui| {
                        for (k, _) in MarkKind::ALL {
                            ui.selectable_value(&mut m.mark_kind, k, k.name());
                        }
                    });
                if let Some(from) = &m.from {
                    next_row(ui);
                    ui.label(format!("From {}: click where it goes to", from.mass));
                }
            }
        }
        let (masses, marks) = self.masses_here();
        next_row(ui);
        ui.label(format!(
            "{} mass{}, {} marking{}",
            masses.len(),
            if masses.len() == 1 { "" } else { "es" },
            marks.len(),
            if marks.len() == 1 { "" } else { "s" },
        ));
        self.draft_row(ui);
    }

    /// What the draft couldn't settle, in the flow worked in: an id it's about and what it says.
    fn unsettled(&self) -> Vec<(String, String)> {
        let Some(e) = &self.editing else { return Vec::new() };
        let mut out = Vec::new();
        for (_, plan) in e.drafted_plans() {
            let list = plan.get("draft").and_then(|d| d.get("unsettled"));
            for u in list.and_then(serde_json::Value::as_array).into_iter().flatten() {
                let text = |k: &str| {
                    u.get(k)
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string()
                };
                out.push((text("id"), text("say")));
            }
        }
        out
    }

    /// The flow's structures: drafting them from its structure masses, or again, and what the draft
    /// couldn't settle, each a link to go to and a button to mark it seen to.
    fn draft_row(&mut self, ui: &mut egui::Ui) {
        let (masses, marks) = self.masses_here();
        if !masses.iter().any(|m| m.kind == MassType::Structure) {
            return;
        }
        next_row(ui);
        let drafted = self
            .editing
            .as_ref()
            .is_some_and(|e| !e.drafted_plans().is_empty());
        let text = if drafted {
            "Draft again"
        } else {
            "Draft structures"
        };
        let tip = match drafted {
            true => {
                "Saves the Land, then drafts its structure masses again over the plans drafted before, losing what's changed in them since"
            }
            false => {
                "Saves the Land, then drafts its structure masses into structure plans standing where they are"
            }
        };
        if ui.button(text).on_hover_text(tip).clicked() {
            self.draft_structures(drafted);
        }
        for (id, say) in self.unsettled() {
            next_row(ui);
            let at = masses
                .iter()
                .find(|m| m.id == id)
                .map(|m| [m.at[0], m.at[2]])
                .or_else(|| {
                    marks
                        .iter()
                        .find(|k| k.id == id)
                        .map(|k| [k.from.at[0], k.from.at[2]])
                });
            if ui.link(format!("{id}: {say}")).clicked()
                && let Some(at) = at
            {
                self.look_near(at, LOOK_FROM_FT);
            }
            if ui
                .small_button("Settled")
                .on_hover_text("Seen to by hand")
                .clicked()
            {
                self.settle(&id);
            }
        }
    }

    /// Saves the Land, drafts the flow's structure masses on it as saved, and reads it again. Plans
    /// drafted before are drafted again where `replace`.
    fn draft_structures(&mut self, replace: bool) {
        self.save();
        let Some(e) = &self.editing else { return };
        if self.problem.is_some() {
            return;
        }
        let (folder, land, flow) = (
            e.folder().to_path_buf(),
            e.land().to_string(),
            e.flow().map(str::to_string),
        );
        let open = || {
            let mut e = wanderdelve_edit::Editing::open(&folder, Some(&land))?;
            e.pick_flow(flow.as_deref())?;
            Ok(e)
        };
        match wanderdelve_edit::drafting::draft(&folder, &open, replace) {
            Ok(_) => self.read_again(),
            Err(e) => self.problem = Some(e),
        }
    }

    /// Saves the Land, marks what the draft couldn't settle about `id` as seen to, and reads it
    /// again.
    fn settle(&mut self, id: &str) {
        self.save();
        let Some(e) = &self.editing else { return };
        let (Some(owner), None) = (e.draft_owner(), &self.problem) else {
            return;
        };
        match wanderdelve_edit::drafting::settled(e.folder(), &owner, id) {
            Ok(_) => self.read_again(),
            Err(e) => self.problem = Some(e),
        }
    }

    /// The tool's presses, drags and clicks over the view.
    pub(super) fn mass_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        if self.brush.tool != Tool::Masses || self.busy() || self.flow_picked().is_none() {
            return;
        }
        match self.massing.doing {
            Doing::Masses => self.draw_or_move(pointer),
            Doing::Marks => self.mark_click(camera, rect, pointer),
        }
    }

    /// Masses: a press on one picks it to drag, a press elsewhere starts drawing one, and letting go
    /// adds it, or picks nothing where the drag was too short.
    fn draw_or_move(&mut self, pointer: &super::pick::Pointer) {
        let spot = pointer.spot();
        if pointer.pressed
            && let Some(at) = spot
        {
            self.massing.held = Some(match self.mass_under(at) {
                Some(m) => {
                    self.massing.picked = Some(Picked::Mass(m.id.clone()));
                    Held::Moving {
                        id: m.id,
                        from: at,
                        middle: m.at,
                        moved: false,
                    }
                }
                None => Held::Drawing { from: at, to: at },
            });
            return;
        }
        if pointer.down {
            let Some(to) = spot else { return };
            match &mut self.massing.held {
                Some(Held::Drawing { to: end, .. }) => *end = to,
                Some(Held::Moving {
                    id,
                    from,
                    middle,
                    moved,
                }) => {
                    let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
                    if !*moved && dx.hypot(dz) < DRAG_FT {
                        return;
                    }
                    *moved = true;
                    let at = [middle[0] + dx, middle[2] + dz];
                    let id = id.clone();
                    let editing = self.editing.as_mut().expect("open");
                    let change = MassChange {
                        at: Some(at.to_vec()),
                        ..MassChange::default()
                    };
                    let done = editing.change_mass(&id, &change).map(drop);
                    self.keep_quiet(done);
                }
                None => {}
            }
            return;
        }
        if !pointer.released {
            return;
        }
        match self.massing.held.take() {
            Some(Held::Drawing { from, to }) => {
                if (to[0] - from[0]).hypot(to[1] - from[1]) < DRAG_FT {
                    self.massing.picked = None;
                    return;
                }
                let m = &self.massing;
                let change = MassChange {
                    kind: Some(m.kind),
                    height: (m.kind != MassType::Surface).then_some(m.height),
                    ..drawn(m.shape, from, to)
                };
                let editing = self.editing.as_mut().expect("open");
                let name = format!("Mass {}", editing.masses().map_or(0, |m| m.len()) + 1);
                let done = editing.add_mass(&name, &change).map(|m| {
                    self.massing.picked = Some(Picked::Mass(m.id));
                });
                editing.end_stroke();
                self.keep(done);
            }
            Some(Held::Moving { moved: true, .. }) => {
                if let Some(editing) = &mut self.editing {
                    editing.end_stroke();
                }
            }
            _ => {}
        }
    }

    /// Marks: a click in a mass starts a marking there, and a click in another ends it; a click on
    /// a marking's line picks it.
    fn mark_click(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        // A press the camera didn't take is a click.
        let (true, Some(p)) = (pointer.pressed, pointer.at) else {
            return;
        };
        let editing = self.editing.as_ref().expect("open");
        let view = Seen::of(camera, rect, editing);
        if self.massing.from.is_none()
            && let Some(k) = self.mark_under(p, &view)
        {
            self.massing.picked = Some(Picked::Mark(k.id));
            return;
        }
        let Some(at) = pointer.spot() else { return };
        let Some(m) = self.mass_under(at) else {
            self.massing.from = None;
            self.problem = Some("a marking's ends go in masses".into());
            return;
        };
        // An end stands on its mass's floor, or on the ground in a surface mass.
        let y = match (m.is_surface() && !m.lifted, pointer.ground) {
            (true, Some(g)) => f64::from(g.y),
            _ => m.at[1],
        };
        let end = MarkEnd {
            mass: m.id.clone(),
            at: [at[0], y, at[1]],
        };
        let Some(from) = self.massing.from.take() else {
            self.massing.from = Some(end);
            return;
        };
        let change = MarkChange {
            kind: Some(self.massing.mark_kind),
            ..MarkChange::default()
        };
        let editing = self.editing.as_mut().expect("open");
        let done = editing.add_mark(from, end, &change).map(|k| {
            self.massing.picked = Some(Picked::Mark(k.id));
        });
        editing.end_stroke();
        self.keep(done);
    }

    /// Keeps a change made partway through a drag, saying why one's refused.
    fn keep_quiet(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => self.problem = None,
            Err(e) => self.problem = Some(e),
        }
    }

    /// The tool's keys: Delete, Backspace or X takes what's picked away.
    pub(super) fn mass_keys(&mut self, ui: &egui::Ui) {
        if ui.input_mut(take_away)
            && let Some(picked) = self.massing.picked.clone()
        {
            self.remove_massed(&picked);
        }
    }

    fn remove_massed(&mut self, picked: &Picked) {
        let Some(editing) = &mut self.editing else { return };
        let done = match picked {
            Picked::Mass(id) => editing.remove_mass(id),
            Picked::Mark(id) => editing.remove_mark(id),
        };
        editing.end_stroke();
        if done.is_ok() {
            self.massing.picked = None;
        }
        self.keep(done);
    }

    /// The window what's picked shows in, by the view's right edge.
    pub(super) fn mass_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Masses {
            return;
        }
        let Some(view) = self.view_rect else { return };
        let (masses, marks) = self.masses_here();
        match self.massing.picked.clone() {
            Some(Picked::Mass(id)) => match masses.into_iter().find(|m| m.id == id) {
                Some(m) => details(ctx, "Mass", view, |ui| self.mass_details(ui, &m)),
                None => self.massing.picked = None,
            },
            Some(Picked::Mark(id)) => match marks.into_iter().find(|k| k.id == id) {
                Some(k) => details(ctx, "Marking", view, |ui| self.mark_details(ui, &k)),
                None => self.massing.picked = None,
            },
            None => {}
        }
    }

    fn mass_details(&mut self, ui: &mut egui::Ui, m: &Mass) {
        ui.set_max_width(280.0);
        ui.strong(format!("Picked mass {}", m.id));
        let mut change = MassChange::default();
        let spaces = self
            .editing
            .as_ref()
            .and_then(|e| e.graph().ok())
            .map(|g| g.spaces)
            .unwrap_or_default();
        egui::Grid::new("mass fields").num_columns(2).show(ui, |ui| {
            change.name = self.zone_field(ui, egui::Id::unique(("mass", "name")), "Name", &m.name, "");
            ui.end_row();
            let label = ui.label("Type");
            let mut kind = m.kind;
            egui::ComboBox::from_id_salt("mass type")
                .selected_text(kind.name())
                .show_ui(ui, |ui| {
                    for (k, _) in MassType::ALL {
                        ui.selectable_value(&mut kind, k, k.name());
                    }
                })
                .response
                .labelled_by(label.id);
            if kind != m.kind {
                change.kind = Some(kind);
                change.height = Some(match kind {
                    MassType::Surface => 0.0,
                    _ if m.height > 0.0 => m.height,
                    _ => NEW_HEIGHT_FT,
                });
            }
            ui.end_row();
            let label = ui.label("Space");
            let mut space = m.space.clone().unwrap_or_default();
            let shown = spaces
                .iter()
                .find(|s| s.id == space)
                .map_or("none".to_string(), |s| s.name.clone());
            egui::ComboBox::from_id_salt("mass space")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut space, String::new(), "none");
                    for s in &spaces {
                        ui.selectable_value(&mut space, s.id.clone(), &s.name);
                    }
                })
                .response
                .labelled_by(label.id);
            if space != m.space.clone().unwrap_or_default() {
                change.space = Some(space);
            }
            ui.end_row();
            if m.kind == MassType::Structure {
                let now = m.structure.clone().unwrap_or_default();
                change.structure = self.zone_field(
                    ui,
                    egui::Id::unique(("mass", "structure")),
                    "Structure",
                    &now,
                    "its own",
                );
                ui.end_row();
            }
            if m.kind != MassType::Surface {
                let label = ui.label("Height");
                let mut height = m.height;
                let drag = egui::DragValue::new(&mut height)
                    .range(1.0..=400.0)
                    .speed(0.5)
                    .suffix(" ft");
                if ui.add(drag).labelled_by(label.id).changed() {
                    change.height = Some(height);
                }
                ui.end_row();
            }
            match m.shape {
                Shape::Box => {
                    let [mut w, mut d] = m.size.unwrap_or([0.0, 0.0]);
                    ui.label("Size");
                    let changed = ui
                        .horizontal(|ui| {
                            let a = ui.add(egui::DragValue::new(&mut w).range(1.0..=4000.0).suffix(" ft"));
                            ui.label("×");
                            let b = ui.add(egui::DragValue::new(&mut d).range(1.0..=4000.0).suffix(" ft"));
                            a.changed() || b.changed()
                        })
                        .inner;
                    if changed {
                        change.size = Some([w, d]);
                    }
                    ui.end_row();
                    let label = ui.label("Turn");
                    let mut turn = m.turn;
                    let drag = egui::DragValue::new(&mut turn).range(-180.0..=180.0).suffix("°");
                    if ui.add(drag).labelled_by(label.id).changed() {
                        change.turn = Some(turn);
                    }
                    ui.end_row();
                }
                Shape::Round => {
                    let label = ui.label("Radius");
                    let mut r = m.radius.unwrap_or(0.0);
                    let drag = egui::DragValue::new(&mut r).range(1.0..=2000.0).suffix(" ft");
                    if ui.add(drag).labelled_by(label.id).changed() {
                        change.radius = Some(r);
                    }
                    ui.end_row();
                }
            }
            if m.is_surface() {
                let label = ui.label("Lifted to");
                let mut lifted = m.lifted;
                let mut y = m.at[1];
                ui.horizontal(|ui| {
                    let on = ui.checkbox(&mut lifted, "").labelled_by(label.id).changed();
                    let drag = egui::DragValue::new(&mut y).speed(0.5).suffix(" ft");
                    let moved = ui.add_enabled(lifted, drag).changed();
                    if on && !lifted {
                        change.at = Some(vec![m.at[0], m.at[2]]);
                    } else if (on && lifted) || moved {
                        change.at = Some(vec![m.at[0], y, m.at[2]]);
                    }
                });
                ui.end_row();
            }
            let label = ui.label("Cut");
            let mut cut = m.cut;
            ui.horizontal(|ui| {
                let mut on = cut.is_some();
                if ui.checkbox(&mut on, "").labelled_by(label.id).changed() {
                    change.cut = Some(on.then_some(Cut { toward: 0.0, at: 0.0 }));
                }
                if let Some(c) = &mut cut {
                    let a = ui.add(
                        egui::DragValue::new(&mut c.toward)
                            .range(-180.0..=180.0)
                            .suffix("°"),
                    );
                    let b = ui.add(egui::DragValue::new(&mut c.at).speed(0.5).suffix(" ft"));
                    if a.changed() || b.changed() {
                        change.cut = Some(Some(*c));
                    }
                }
            });
            ui.end_row();
            let now = m.note.clone().unwrap_or_default();
            change.note = self.zone_field(ui, egui::Id::unique(("mass", "note")), "Note", &now, "");
            ui.end_row();
        });
        if change != MassChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_mass(&m.id, &change).map(drop);
            editing.end_stroke();
            self.keep(done);
        }
        ui.separator();
        if ui.button("Remove").clicked() {
            self.remove_massed(&Picked::Mass(m.id.clone()));
        }
    }

    fn mark_details(&mut self, ui: &mut egui::Ui, k: &Mark) {
        ui.set_max_width(280.0);
        ui.strong(format!("Picked marking {}", k.id));
        ui.label(format!("From {} to {}", k.from.mass, k.to.mass));
        let mut change = MarkChange::default();
        let paths = self
            .editing
            .as_ref()
            .and_then(|e| e.graph().ok())
            .map(|g| g.paths)
            .unwrap_or_default();
        egui::Grid::new("mark fields").num_columns(2).show(ui, |ui| {
            let label = ui.label("Kind");
            let mut kind = k.kind;
            egui::ComboBox::from_id_salt("mark kind")
                .selected_text(kind.name())
                .show_ui(ui, |ui| {
                    for (each, _) in MarkKind::ALL {
                        ui.selectable_value(&mut kind, each, each.name());
                    }
                })
                .response
                .labelled_by(label.id);
            if kind != k.kind {
                change.kind = Some(kind);
            }
            ui.end_row();
            let label = ui.label("Path");
            let mut path = k.path.clone().unwrap_or_default();
            let shown = if path.is_empty() {
                "none".to_string()
            } else {
                path.clone()
            };
            egui::ComboBox::from_id_salt("mark path")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut path, String::new(), "none");
                    for p in &paths {
                        let [a, b] = &p.between;
                        ui.selectable_value(&mut path, p.id.clone(), format!("{} ({a} – {b})", p.id));
                    }
                })
                .response
                .labelled_by(label.id);
            if path != k.path.clone().unwrap_or_default() {
                change.path = Some(path);
            }
            ui.end_row();
            let now = k.note.clone().unwrap_or_default();
            change.note = self.zone_field(ui, egui::Id::unique(("mark", "note")), "Note", &now, "");
            ui.end_row();
        });
        if change != MarkChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_mark(&k.id, &change).map(drop);
            editing.end_stroke();
            self.keep(done);
        }
        ui.separator();
        if ui.button("Remove").clicked() {
            self.remove_massed(&Picked::Mark(k.id.clone()));
        }
    }

    /// The masses over the view: a structure or cave mass as its floor's outline, its ceiling's
    /// and lines up its corners, a surface mass as its outline alone, each in its type's colour
    /// with its name, the picked one white; the markings as lines between their ends; and what's
    /// being drawn.
    pub(super) fn draw_masses(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        // The later stages stand in them.
        if !matches!(self.brush.tool, Tool::Masses | Tool::Groups | Tool::Unit) {
            return;
        }
        let Some(editing) = &self.editing else { return };
        let view = Seen::of(camera, rect, editing);
        let (masses, marks) = self.masses_here();
        let picked = self.massing.picked.as_ref();
        for m in &masses {
            let colour = match picked == Some(&Picked::Mass(m.id.clone())) {
                true => Color32::WHITE,
                false => colour_of(m.kind),
            };
            let stroke = Stroke::new(2.0, colour);
            let outline = m.outline();
            let floor = m.at[1];
            // An unlifted surface mass lies on the ground, wherever it is.
            let at = |p: [f64; 2], y: f64| match m.is_surface() && !m.lifted {
                true => view.spot(p),
                false => view.spot_at(p, y),
            };
            let ring = |y: f64| -> Vec<Option<Pos2>> { outline.iter().map(|&p| at(p, y)).collect() };
            let mut rings = vec![ring(floor)];
            if !m.is_surface() {
                rings.push(ring(floor + m.height));
                // Its corners' lines up, a box's four or a round's every fourth.
                let every = if m.shape == Shape::Round { 4 } else { 1 };
                for i in (0..outline.len()).step_by(every) {
                    if let (Some(a), Some(b)) = (rings[0][i], rings[1][i]) {
                        painter.line_segment([a, b], stroke);
                    }
                }
            }
            for r in &rings {
                for i in 0..r.len() {
                    if let (Some(a), Some(b)) = (r[i], r[(i + 1) % r.len()]) {
                        painter.line_segment([a, b], stroke);
                    }
                }
            }
            let top = if m.is_surface() { floor } else { floor + m.height };
            if let Some(p) = at([m.at[0], m.at[2]], top) {
                painter.text(
                    p,
                    egui::Align2::CENTER_BOTTOM,
                    &m.name,
                    egui::FontId::proportional(13.0),
                    colour,
                );
            }
        }
        for k in &marks {
            let colour = match picked == Some(&Picked::Mark(k.id.clone())) {
                true => Color32::WHITE,
                false => mark_colour(k.kind),
            };
            let a = view.spot_at([k.from.at[0], k.from.at[2]], k.from.at[1]);
            let b = view.spot_at([k.to.at[0], k.to.at[2]], k.to.at[1]);
            if let (Some(a), Some(b)) = (a, b) {
                painter.line_segment([a, b], Stroke::new(3.0, colour));
                painter.circle_filled(a, 4.0, colour);
                painter.circle_filled(b, 4.0, colour);
            }
        }
        if let Some(from) = &self.massing.from
            && let Some(a) = view.spot_at([from.at[0], from.at[2]], from.at[1])
        {
            painter.circle_stroke(a, 7.0, Stroke::new(2.0, mark_colour(self.massing.mark_kind)));
        }
        if let Some(Held::Drawing { from, to }) = &self.massing.held {
            let m = &self.massing;
            let change = drawn(m.shape, *from, *to);
            let ghost = Mass {
                id: String::new(),
                name: String::new(),
                kind: m.kind,
                space: None,
                structure: None,
                cavern: None,
                shape: m.shape,
                at: change.at.as_ref().map_or([0.0; 3], |a| [a[0], 0.0, a[1]]),
                lifted: false,
                size: change.size,
                radius: change.radius,
                height: 0.0,
                turn: 0.0,
                cut: None,
                note: None,
                rest: serde_json::Map::new(),
            };
            let points = ghost.outline();
            view.line(painter, &points, true, Stroke::new(2.0, theme::MUTED));
        }
    }
}

#[cfg(test)]
mod tests;
