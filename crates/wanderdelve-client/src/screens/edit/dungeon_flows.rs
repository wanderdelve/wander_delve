//! The Flows tool: the Land's flows as markers on the ground, each a dungeon's design
//! stages tied to a point. A click on the ground adds one, a click on one picks it to work in, and
//! dragging one moves it while it holds only a graph. The flow picked is the one the Graph tool and
//! the other stages work in, and the panel picks it too.

use wanderdelve_edit::flows::Flow;
use wanderdelve_render::camera::Camera;

use super::overlay::{details, take_away};
use super::tool_panel::next_row;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::{Act, Marker, Markers};
use crate::theme;

/// A flow's colour on the view.
const FLOW: egui::Color32 = egui::Color32::from_rgb(230, 150, 90);

/// The Flows tool's state: the markers' clicks.
#[derive(Default)]
pub(super) struct Flowing {
    pub(super) markers: Markers,
}

/// The name a new flow takes: the first "Flow N" none has.
pub(super) fn next_name(flows: &[Flow]) -> String {
    (1..)
        .map(|n| format!("Flow {n}"))
        .find(|name| !flows.iter().any(|f| &f.name == name))
        .expect("there's always a name free")
}

impl EditScreen {
    /// The Land's flows, none in a dungeon.
    fn flows(&self) -> Vec<Flow> {
        match &self.editing {
            Some(e) if e.dungeon().is_none() => e.flows(),
            _ => Vec::new(),
        }
    }

    /// The flow worked in, if one's picked and there.
    pub(super) fn flow_picked(&self) -> Option<Flow> {
        let id = self.editing.as_ref()?.flow()?;
        self.flows().into_iter().find(|f| f.id == id)
    }

    /// Works in flow `id`, or in none, picking its marker too.
    pub(super) fn work_in(&mut self, id: Option<&str>) {
        let Some(editing) = &mut self.editing else { return };
        match editing.pick_flow(id) {
            Ok(()) => self.dungeon_flows.markers.picked = id.map(str::to_string),
            Err(e) => self.problem = Some(e),
        }
    }

    /// Every flow as a marker, at its point.
    pub(super) fn flow_markers(&self) -> Vec<Marker> {
        self.flows()
            .into_iter()
            .map(|f| Marker {
                id: f.id,
                name: f.name,
                at: [f.at[0], f.at[2]],
                y: Some(f.at[1]),
                yaw: None,
            })
            .collect()
    }

    /// Picks the flow to work in from a list, for any of the flow's stages' panels. Says so where
    /// the Land has none yet.
    pub(super) fn flow_picker(&mut self, ui: &mut egui::Ui) {
        let flows = self.flows();
        if flows.is_empty() {
            ui.label(theme::muted("No flows yet: add one with the Flows tool"));
            return;
        }
        let picked = self.flow_picked();
        let mut now = picked.as_ref().map(|f| f.id.clone());
        let shown = picked.map_or_else(|| "none".to_string(), |f| f.name);
        let label = ui.label("Working in");
        egui::ComboBox::from_id_salt("flow worked in")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut now, None, "none");
                for f in &flows {
                    ui.selectable_value(&mut now, Some(f.id.clone()), &f.name);
                }
            })
            .response
            .labelled_by(label.id);
        if now.as_deref() != self.editing.as_ref().and_then(|e| e.flow()) {
            self.work_in(now.as_deref());
        }
    }

    /// The tool's row: the flow worked in, how many there are, and the flow worked in's stages.
    pub(super) fn dungeon_flow_tools(&mut self, ui: &mut egui::Ui) {
        self.flow_picker(ui);
        let n = self.flows().len();
        if n > 0 {
            ui.label(match n {
                1 => "1 flow".to_string(),
                n => format!("{n} flows"),
            });
        }
        self.flow_stages(ui);
    }

    /// The flow worked in's design stages, a line each as `dungeon stages` gives them, those with
    /// anything not ready a link to the list of what isn't.
    fn flow_stages(&mut self, ui: &mut egui::Ui) {
        if self.flow_picked().is_none() {
            return;
        }
        let found = match self.ready.found.have() {
            Some(Ok(found)) => found.clone(),
            _ => Vec::new(),
        };
        let Some(editing) = &mut self.editing else { return };
        let noted = editing.noted();
        let Ok(rows) = editing.dungeon_stages(&found, &noted) else {
            return;
        };
        next_row(ui);
        ui.label(theme::section("Its stages"));
        for r in rows {
            next_row(ui);
            match r.not_ready {
                0 => {
                    ui.label(r.line());
                }
                _ => {
                    if ui
                        .link(r.line())
                        .on_hover_text("Lists what isn't ready")
                        .clicked()
                    {
                        self.ready.open = true;
                    }
                }
            }
        }
    }

    /// The window the flow picked shows in, by the view's right edge.
    pub(super) fn flow_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Flows {
            return;
        }
        let (Some(flow), Some(view)) = (self.flow_picked(), self.view_rect) else {
            return;
        };
        details(ctx, "Flow", view, |ui| self.flow_details(ui, &flow));
    }

    fn flow_details(&mut self, ui: &mut egui::Ui, flow: &Flow) {
        // Its notes wrap to this, not to the whole view.
        ui.set_max_width(260.0);
        ui.strong("Working in this flow");
        let mut name = None;
        let mut note = None;
        egui::Grid::new("flow fields").num_columns(2).show(ui, |ui| {
            name = self.zone_field(ui, egui::Id::unique(("flow", "name")), "Name", &flow.name, "");
            ui.end_row();
            let now = flow.note.clone().unwrap_or_default();
            note = self.zone_field(ui, egui::Id::unique(("flow", "note")), "Note", &now, "");
            ui.end_row();
        });
        if (name.is_some() || note.is_some())
            && let Some(editing) = &mut self.editing
        {
            let done = editing
                .change_flow(&flow.id, name.as_deref(), note.as_deref())
                .map(drop);
            self.keep(done);
        }
        ui.add(
            egui::Label::new(theme::muted(
                "The Graph, Masses and Groups tools edit its stages while it's picked.",
            ))
            .wrap(),
        );
        ui.add(egui::Label::new(theme::muted("Drag it to move it while it holds only a graph.")).wrap());
        ui.separator();
        if ui
            .button("Remove")
            .on_hover_text("Only a flow holding nothing can go")
            .clicked()
        {
            self.remove_flow(&flow.id);
        }
    }

    fn remove_flow(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else { return };
        let done = editing.remove_flow(id);
        if done.is_ok() {
            self.dungeon_flows.markers.picked = None;
        }
        self.keep(done);
    }

    /// The tool's keys: Delete, Backspace or X takes the flow picked away, if it holds nothing.
    pub(super) fn flow_keys(&mut self, ui: &egui::Ui) {
        if ui.input_mut(take_away)
            && let Some(flow) = self.flow_picked()
        {
            self.remove_flow(&flow.id);
        }
    }

    /// The tool's presses and drags over the view.
    pub(super) fn flow_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        if self.brush.tool != Tool::Flows || self.busy() {
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        if editing.dungeon().is_some() {
            return;
        }
        let markers = self.flow_markers();
        self.dungeon_flows.markers.picked = editing.flow().map(str::to_string);
        let view = Seen::of(camera, rect, editing);
        let Some(act) = pointer.mark(&mut self.dungeon_flows.markers, &markers, &view) else {
            // A click on a flow picks it to work in.
            let picked = self.dungeon_flows.markers.picked.clone();
            if picked.as_deref() != self.editing.as_ref().and_then(|e| e.flow()) {
                self.work_in(picked.as_deref());
            }
            return;
        };
        let name = next_name(&self.flows());
        let editing = self.editing.as_mut().expect("open");
        let done = match act {
            Act::Add(at) => editing.add_flow(&name, &at).and_then(|f| {
                editing.end_stroke();
                editing.pick_flow(Some(&f.id))
            }),
            Act::Move(id, to) => editing.move_flow(&id, &to).map(drop),
            Act::Face(..) => Ok(()),
            Act::Done => {
                editing.end_stroke();
                Ok(())
            }
        };
        self.dungeon_flows.markers.picked = editing.flow().map(str::to_string);
        match done {
            Ok(()) => self.problem = None,
            Err(e) => self.problem = Some(e),
        }
    }

    /// The flows over the view, each a diamond with its name, the one worked in white.
    pub(super) fn draw_flows(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        if !matches!(
            self.brush.tool,
            Tool::Flows | Tool::Graph | Tool::Masses | Tool::Groups
        ) {
            return;
        }
        let Some(editing) = &self.editing else { return };
        let view = Seen::of(camera, rect, editing);
        let picked = editing.flow();
        for f in self.flows() {
            let Some(at) = view.spot_at([f.at[0], f.at[2]], f.at[1]) else {
                continue;
            };
            let colour = match picked == Some(f.id.as_str()) {
                true => egui::Color32::WHITE,
                false => FLOW,
            };
            let r = 9.0;
            let corners = [
                at + egui::vec2(0.0, -r),
                at + egui::vec2(r, 0.0),
                at + egui::vec2(0.0, r),
                at + egui::vec2(-r, 0.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                corners.to_vec(),
                colour.gamma_multiply(0.35),
                egui::Stroke::new(2.0, colour),
            ));
            painter.text(
                at + egui::vec2(0.0, -13.0),
                egui::Align2::CENTER_BOTTOM,
                &f.name,
                egui::FontId::proportional(13.0),
                colour,
            );
        }
    }
}
