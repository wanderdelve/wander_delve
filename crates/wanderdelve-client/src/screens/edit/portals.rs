//! The Portals tool: the ends of portals on the Land or in the dungeon that's open, each drawn as it
//! looks in play. A click adds one, a click on one picks it, dragging moves it and its handle turns
//! it, and the one picked is joined, sized and given its light here.

use crate::editor::placing::facing_shown;
use wanderdelve_edit::portals::{PortalChange, Seen as End};
use wanderdelve_render::camera::Camera;
use wanderdelve_render::shapes::Shape;
use wanderdelve_world::dungeons::{End as Opening, Pattern};

use super::overlay::{PICKED, RED, take_away};
use super::tool_panel::next_row;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::{Act, Marker, Markers, facing_end};
use crate::editor::view::View as _;

/// The sizes an end can be, ft.
const SIZES_FT: std::ops::RangeInclusive<f64> = 1.0..=60.0;

#[derive(Default)]
pub(super) struct Portaling {
    pub markers: Markers,
    /// The name being typed for the one picked.
    naming: Option<String>,
    /// A field's being dragged, so what it changes is one change to undo once it's let go.
    changing: bool,
}

/// A pattern's or holder's `name` as people read it: `ink-veins` as Ink veins.
pub(super) fn words_of(name: &str) -> String {
    let words = name.replace('-', " ");
    let (first, rest) = words.split_at(1);
    first.to_uppercase() + rest
}

/// Where an end goes, in a few words.
fn goes(end: &End) -> String {
    match &end.joined {
        Some(other) => format!("{} · to {}", end.portal.name, other.place()),
        None => format!("{} · joined to nothing", end.portal.name),
    }
}

/// Marker `m` over the view at `at`: a ring with its name, and a handle the way it faces.
pub(super) fn draw_mark(
    painter: &egui::Painter,
    view: &Seen<'_>,
    m: &Marker,
    at: egui::Pos2,
    color: egui::Color32,
) {
    let y = m.height(view);
    if let Some(end) = facing_end(m, y, view).and_then(|e| view.screen(e, y)) {
        let end = egui::Pos2::from(end);
        painter.line_segment([at, end], egui::Stroke::new(2.0, color));
        painter.circle_filled(end, 5.0, color);
    }
    painter.circle_stroke(at, 8.0, egui::Stroke::new(2.0, color));
    painter.circle_filled(at, 3.0, color);
    painter.text(
        at + egui::vec2(0.0, 12.0),
        egui::Align2::CENTER_TOP,
        &m.name,
        egui::FontId::proportional(13.0),
        color,
    );
}

impl EditScreen {
    fn portal_ends(&self) -> Vec<End> {
        let editing = self.editing.as_ref();
        editing.map(|e| e.portals_seen()).unwrap_or_default()
    }

    pub(super) fn portal_markers(&self) -> Vec<Marker> {
        let marker = |end: End| Marker {
            name: goes(&end),
            at: [end.portal.at[0], end.portal.at[2]],
            y: Some(end.portal.at[1]),
            yaw: Some(end.portal.yaw),
            id: end.portal.id,
        };
        self.portal_ends().into_iter().map(marker).collect()
    }

    /// The tool's settings: every end, and those of the one picked.
    pub(super) fn portal_tools(&mut self, ui: &mut egui::Ui) {
        let ends = self.portal_ends();
        let id = self.portaling.markers.picked.clone();
        let picked = ends.iter().find(|e| Some(&e.portal.id) == id.as_ref());
        ui.label(match ends.len() {
            0 => "No portals yet".to_string(),
            1 => "1 portal".to_string(),
            n => format!("{n} portals"),
        });
        egui::ComboBox::from_label("Picked")
            .selected_text(picked.map_or("none".to_string(), goes))
            .show_ui(ui, |ui| {
                for e in &ends {
                    let picked = &mut self.portaling.markers.picked;
                    ui.selectable_value(picked, Some(e.portal.id.clone()), goes(e));
                }
            });
        if let Some(end) = picked {
            self.end_settings(ui, end);
        }
        if self.portaling.changing && !ui.input(|i| i.pointer.any_down()) {
            self.portaling.changing = false;
            if let Some(editing) = &mut self.editing {
                editing.end_stroke();
            }
        }
    }

    /// The settings of `end`, the one picked.
    fn end_settings(&mut self, ui: &mut egui::Ui, end: &End) {
        let p = &end.portal;
        next_row(ui);
        let label = ui.label("Name").on_hover_text(
            "Its other end has the same one, on a Land for a dungeon's and in a dungeon for a Land's",
        );
        let mut name = self.portaling.naming.take().unwrap_or_else(|| p.name.clone());
        let field = ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(140.0))
            .labelled_by(label.id);
        let mut change = PortalChange::default();
        if field.lost_focus() && name != p.name {
            change.name = Some(name);
        } else if field.has_focus() {
            self.portaling.naming = Some(name);
        }
        let others = self.editing.as_ref().map(|e| e.joinable_portals());
        let others = others.unwrap_or_default();
        next_row(ui);
        match &end.joined {
            Some(other) => {
                ui.label(format!("Goes to {}", other.place()));
            }
            None => {
                ui.colored_label(RED, "Joined to nothing");
            }
        }
        if end.joined.is_none() && !others.is_empty() {
            egui::ComboBox::from_label("Join to")
                .selected_text("choose an end")
                .show_ui(ui, |ui| {
                    for o in &others {
                        let words = format!("{} in {}", o.portal.name, o.place());
                        if ui.selectable_label(false, words).clicked() {
                            change.name = Some(o.portal.name.clone());
                        }
                    }
                });
        }
        next_row(ui);
        let mut size = [p.width, p.height];
        for (side, words) in size.iter_mut().zip(["Width", "Height"]) {
            let label = ui.label(words);
            let drag = egui::DragValue::new(side)
                .range(SIZES_FT)
                .speed(0.1)
                .suffix(" ft");
            ui.add(drag).labelled_by(label.id);
        }
        if size != [p.width, p.height] {
            change.size = Some(size);
        }
        next_row(ui);
        let label = ui.label("Foot's height");
        let mut y = p.at[1];
        let drag = egui::DragValue::new(&mut y).speed(0.1).suffix(" ft");
        if ui.add(drag).labelled_by(label.id).changed() {
            change.y = Some(y);
        }
        let label = ui
            .label("Faces")
            .on_hover_text("The way you come out of it, clockwise from above; 0 is south");
        let mut deg = facing_shown(p.yaw);
        let drag = egui::DragValue::new(&mut deg).max_decimals(0).suffix("°");
        if ui.add(drag).labelled_by(label.id).changed() {
            change.yaw = Some(-deg.to_radians());
        }
        next_row(ui);
        let named = |p: Pattern| Pattern::ALL.iter().find(|(q, _)| *q == p).map_or("", |(_, n)| n);
        egui::ComboBox::from_label("Pattern")
            .selected_text(words_of(named(end.pattern)))
            .show_ui(ui, |ui| {
                for (pattern, name) in Pattern::ALL {
                    let now = pattern == end.pattern;
                    if ui.selectable_label(now, words_of(name)).clicked() && !now {
                        change.pattern = Some(name.into());
                    }
                }
            });
        next_row(ui);
        let label = ui.label("Color");
        let mut rgb = end.color.0;
        if ui
            .color_edit_button_srgb(&mut rgb)
            .labelled_by(label.id)
            .changed()
        {
            let [r, g, b] = rgb;
            change.color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
        }
        let own = p.pattern.is_some() || p.color.is_some();
        let usual = ui.add_enabled(own, egui::Button::new("Usual look"));
        if usual
            .on_hover_text(
                "Its other end's pattern and color, or else the usual ones for how many the dungeon's for",
            )
            .clicked()
        {
            (change.pattern, change.color) = (Some(String::new()), Some(String::new()));
        }
        if change != PortalChange::default() {
            let id = p.id.clone();
            let done = self.editing.as_mut().map(|e| e.change_portal(&id, &change));
            self.problem = done.and_then(Result::err);
            self.portaling.changing = true;
        }
        if ui.button("Remove").clicked() {
            self.remove_end(&p.id);
        }
    }

    /// Takes end `id` away, as one change to undo.
    fn remove_end(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.remove_portal(id);
        if done.is_ok() {
            self.portaling.markers.picked = None;
        }
        self.keep(done);
    }

    /// The tool's keys: Delete, Backspace or X takes away the one picked.
    pub(super) fn portal_keys(&mut self, ui: &egui::Ui) {
        let gone = ui.input_mut(take_away);
        if let (true, Some(id)) = (gone, self.portaling.markers.picked.clone()) {
            self.remove_end(&id);
        }
    }

    /// A name no end in the package has.
    fn new_end_name(&self) -> String {
        let all = self.editing.as_ref().map(|e| e.package_portals());
        let all = all.unwrap_or_default();
        let free = |name: &String| !all.iter().any(|e| &e.portal.name == name);
        let mut names = (1..).map(|n| format!("portal-{n}"));
        names.find(free).expect("there's always another")
    }

    /// The tool's presses and drags over the view.
    pub(super) fn portal_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        if self.brush.tool != Tool::Portal || self.busy() {
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let markers = self.portal_markers();
        let view = Seen::of(camera, rect, editing);
        let Some(act) = pointer.mark(&mut self.portaling.markers, &markers, &view) else {
            return;
        };
        let (floor, name) = (self.floor_under(), self.new_end_name());
        let editing = self.editing.as_mut().expect("open");
        let done = match act {
            Act::Add(at) => {
                // It faces you as you place it, to the degree.
                let way = camera.forward();
                let facing = f64::from((-way.x).atan2(-way.z)).to_degrees().round();
                let set = PortalChange {
                    y: floor,
                    yaw: Some(facing.to_radians()),
                    ..Default::default()
                };
                editing.add_portal(&name, at, &set).map(|p| {
                    self.portaling.markers.picked = Some(p.id);
                    editing.end_stroke();
                })
            }
            Act::Move(id, to) => {
                let change = PortalChange {
                    at: Some(to),
                    y: floor,
                    ..Default::default()
                };
                editing.change_portal(&id, &change).map(drop)
            }
            Act::Face(id, yaw) => {
                let change = PortalChange {
                    yaw: Some(yaw),
                    ..Default::default()
                };
                editing.change_portal(&id, &change).map(drop)
            }
            Act::Done => {
                editing.end_stroke();
                Ok(())
            }
        };
        self.problem = done.err();
    }

    /// The light in each end, as it moves in play, whichever tool's chosen.
    pub(super) fn portal_shapes(&self, ctx: &egui::Context) -> Vec<Shape> {
        let ends = self.portal_ends();
        if !ends.is_empty() {
            ctx.request_repaint();
        }
        let clock = ctx.input(|i| i.time);
        let light = |e: End| {
            let opening = Opening {
                at: e.portal.at,
                yaw: e.portal.yaw,
                width: e.portal.width,
                height: e.portal.height,
            };
            crate::portals::end_light(opening, (e.pattern, e.color), self.indoors(), clock)
        };
        ends.into_iter().map(light).collect()
    }

    /// The ends over the view while the tool's chosen: each a ring with its name and where it goes,
    /// the one picked lit, red where it's joined to nothing, and a handle the way it faces.
    pub(super) fn draw_ends(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        let (Tool::Portal, Some(editing)) = (self.brush.tool, &self.editing) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        for (m, end) in self.portal_markers().into_iter().zip(self.portal_ends()) {
            let y = m.height(&view);
            let Some(at) = view.screen(m.at, y).map(egui::Pos2::from) else {
                continue;
            };
            let color = match (self.portaling.markers.picked.as_ref() == Some(&m.id), &end.joined) {
                (true, _) => PICKED,
                (false, Some(_)) => egui::Color32::from_rgb(220, 220, 255),
                (false, None) => RED,
            };
            draw_mark(painter, &view, &m, at, color);
        }
    }
}
