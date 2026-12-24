//! The Graph tool, in a dungeon: its graph drawn in place of the 3D view, laid out as `delvedit
//! graph picture` lays it out. A click in a section adds a space to it, and a click on a space picks
//! it. The panel lists the sections, adds them, and sets what's picked.

use egui::{Color32, Id, Pos2, Rect, Stroke, vec2};
use wanderdelve_edit::graph::{Graph, SectionChange, SpaceChange, SpaceKind};
use wanderdelve_edit::graph_picture::{Laid, layout};

use super::super::widgets::Typing;
use super::EditScreen;
use super::overlay::PICKED;
use super::tool_panel::next_row;
use crate::theme;

/// What's picked in the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Picked {
    Section(String),
    Space(String),
}

#[derive(Default)]
pub(super) struct Graphing {
    pub picked: Option<Picked>,
    /// What's typed in a field, kept till it's left.
    typing: Typing,
    /// The name typed for a new section.
    new_section: String,
}

impl Graphing {
    /// Lets go of what's picked. False when nothing was.
    pub fn escape(&mut self) -> bool {
        self.typing.clear();
        self.picked.take().is_some()
    }
}

const SECTION_FILLS: [Color32; 2] = [
    Color32::from_rgb(0x2a, 0x2f, 0x37),
    Color32::from_rgb(0x26, 0x2e, 0x34),
];
const LINE: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xa8);
const BOX_LINE: Color32 = Color32::from_rgb(0x0e, 0x10, 0x14);

/// A kind's fill.
fn fill(kind: SpaceKind) -> Color32 {
    match kind {
        SpaceKind::Plain => Color32::from_rgb(0x3a, 0x40, 0x4a),
        SpaceKind::Boss => Color32::from_rgb(0x7a, 0x3a, 0x36),
        SpaceKind::Rest => Color32::from_rgb(0x36, 0x5e, 0x3e),
        SpaceKind::Event => Color32::from_rgb(0x74, 0x60, 0x2c),
    }
}

/// How the graph's laid out pixels sit in the view: scaled down to fit, and in the middle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fit {
    origin: Pos2,
    scale: f32,
}

impl Fit {
    pub fn of(laid: &Laid, rect: Rect) -> Fit {
        let (w, h) = (laid.width.max(1) as f32, laid.height.max(1) as f32);
        let scale = (rect.width() / w).min(rect.height() / h).min(1.0);
        let used = vec2(w, h) * scale;
        Fit {
            origin: rect.center() - used / 2.0,
            scale,
        }
    }

    pub fn screen(&self, [x, y]: [f32; 2]) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    pub fn graph(&self, p: Pos2) -> [f32; 2] {
        let d = (p - self.origin) / self.scale;
        [d.x, d.y]
    }

    fn rect(&self, [l, t, r, b]: [f32; 4]) -> Rect {
        Rect::from_min_max(self.screen([l, t]), self.screen([r, b]))
    }
}

/// Whether `[x, y]` is in the box `[left, top, right, bottom]`.
fn inside([x, y]: [f32; 2], [l, t, r, b]: [f32; 4]) -> bool {
    x >= l && x <= r && y >= t && y <= b
}

/// The space whose box `at` is in.
pub(super) fn space_at(graph: &Graph, laid: &Laid, at: [f32; 2]) -> Option<String> {
    let hit = graph
        .spaces
        .iter()
        .find(|s| laid.space_box(&s.id).is_some_and(|b| inside(at, b)));
    hit.map(|s| s.id.clone())
}

/// The section whose box `at` is in.
pub(super) fn section_at(graph: &Graph, laid: &Laid, at: [f32; 2]) -> Option<String> {
    let hit = graph
        .sections
        .iter()
        .zip(&laid.sections)
        .find(|(_, b)| inside(at, **b));
    hit.map(|(s, _)| s.id.clone())
}

impl EditScreen {
    /// The open dungeon's graph and its layout, or None on a Land.
    fn graph_laid(&self) -> Option<(Graph, Laid)> {
        let graph = self.editing.as_ref()?.graph().ok()?;
        let laid = layout(&graph);
        Some((graph, laid))
    }

    /// The graph, filling what's left of the screen in place of the 3D view, and what a click there
    /// does.
    pub(super) fn graph_view(&mut self, ui: &mut egui::Ui) {
        let Some((graph, laid)) = self.graph_laid() else {
            return;
        };
        let rect = ui.available_rect_before_wrap();
        self.view_rect = Some(rect);
        let response = ui.allocate_rect(rect, egui::Sense::click());
        let fit = Fit::of(&laid, rect);
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.graph_click(&graph, &laid, fit.graph(p));
        }
        let Some((graph, laid)) = self.graph_laid() else {
            return;
        };
        let fit = Fit::of(&laid, rect);
        ui.shrink_clip_rect(rect);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, theme::BACKGROUND);
        if graph.sections.is_empty() {
            let say = "No sections yet: add one in the panel, then click in it to add spaces";
            ui.put(rect, egui::Label::new(theme::muted(say)));
            return;
        }
        self.draw_graph(painter, &graph, &laid, fit);
    }

    fn draw_graph(&self, painter: &egui::Painter, graph: &Graph, laid: &Laid, fit: Fit) {
        let picked = self.graphing.picked.as_ref();
        let size = |px: f32| (px * fit.scale).max(9.0);
        for (i, (s, b)) in graph.sections.iter().zip(&laid.sections).enumerate() {
            let r = fit.rect(*b);
            painter.rect_filled(r, 4.0, SECTION_FILLS[i % 2]);
            let edge = match picked == Some(&Picked::Section(s.id.clone())) {
                true => Stroke::new(2.0, PICKED),
                false => Stroke::new(1.0, LINE.gamma_multiply(0.5)),
            };
            painter.rect_stroke(r, 4.0, edge, egui::StrokeKind::Inside);
            let title = format!("{}. {}", s.order, s.name);
            let at = r.left_top() + vec2(18.0, 12.0) * fit.scale.max(0.5);
            painter.text(
                at,
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::proportional(size(17.0)),
                theme::TEXT,
            );
        }
        for p in &graph.paths {
            let (Some(a), Some(b)) = (laid.spaces.get(&p.between[0]), laid.spaces.get(&p.between[1])) else {
                continue;
            };
            let line = [fit.screen(*a), fit.screen(*b)];
            match p.gate {
                true => painter.extend(egui::Shape::dashed_line(&line, Stroke::new(2.0, LINE), 7.0, 6.0)),
                false => {
                    painter.line_segment(line, Stroke::new(2.0, LINE));
                }
            }
        }
        for s in &graph.spaces {
            let Some(b) = laid.space_box(&s.id) else { continue };
            let r = fit.rect(b);
            painter.rect_filled(r, 3.0, fill(s.kind));
            let edge = match picked == Some(&Picked::Space(s.id.clone())) {
                true => Stroke::new(3.0, PICKED),
                false => Stroke::new(1.5, BOX_LINE),
            };
            painter.rect_stroke(r, 3.0, edge, egui::StrokeKind::Inside);
            let pad = 8.0 * fit.scale;
            let font = egui::FontId::proportional(size(15.0));
            let name = painter.layout(s.name.clone(), font, theme::TEXT, r.width() - 2.0 * pad);
            painter.galley(r.left_top() + vec2(pad, 6.0 * fit.scale), name, theme::TEXT);
            let mut under = s.kind.name().to_string();
            match s.encounters {
                0 => {}
                1 => under.push_str(" · 1 encounter"),
                n => under.push_str(&format!(" · {n} encounters")),
            }
            let font = egui::FontId::proportional(size(12.0));
            let at = r.left_bottom() + vec2(pad, -6.0 * fit.scale);
            painter.text(
                at,
                egui::Align2::LEFT_BOTTOM,
                under,
                font,
                theme::TEXT.gamma_multiply(0.7),
            );
        }
    }

    /// A click at `at` in the graph: on a space picks it, elsewhere in a section adds a space there,
    /// and outside them lets go of what's picked.
    fn graph_click(&mut self, graph: &Graph, laid: &Laid, at: [f32; 2]) {
        self.graphing.typing.clear();
        if let Some(space) = space_at(graph, laid, at) {
            self.graphing.picked = Some(Picked::Space(space));
            return;
        }
        let Some(section) = section_at(graph, laid, at) else {
            self.graphing.picked = None;
            return;
        };
        let Some(editing) = &mut self.editing else { return };
        let added = editing.add_graph_space(&section, "New space", &SpaceChange::default());
        if let Ok(space) = &added {
            self.graphing.picked = Some(Picked::Space(space.id.clone()));
        }
        self.keep(added);
    }

    /// The tool's settings: the sections, a new one, and what's picked.
    pub(super) fn graph_tools(&mut self, ui: &mut egui::Ui) {
        let Some((graph, _)) = self.graph_laid() else {
            return;
        };
        next_row(ui);
        ui.label(theme::section("Sections"));
        for s in &graph.sections {
            next_row(ui);
            let picked = Some(Picked::Section(s.id.clone()));
            let now = self.graphing.picked == picked;
            let name = format!("{}. {}", s.order, s.name);
            if ui.selectable_label(now, name).clicked() {
                self.graphing.typing.clear();
                self.graphing.picked = picked;
            }
        }
        next_row(ui);
        let field = egui::TextEdit::singleline(&mut self.graphing.new_section)
            .hint_text("a new section's name")
            .desired_width(180.0);
        ui.add(field);
        let named = !self.graphing.new_section.trim().is_empty();
        if ui.add_enabled(named, egui::Button::new("Add section")).clicked() {
            let name = std::mem::take(&mut self.graphing.new_section);
            let added = self
                .editing
                .as_mut()
                .map(|e| e.add_graph_section(&name, &SectionChange::default()));
            if let Some(Ok(s)) = &added {
                self.graphing.picked = Some(Picked::Section(s.id.clone()));
            }
            if let Some(added) = added {
                self.keep(added);
            }
        }
        match self.graphing.picked.clone() {
            Some(Picked::Section(id)) => self.section_settings(ui, &graph, &id),
            Some(Picked::Space(id)) => self.space_settings(ui, &graph, &id),
            None => {}
        }
    }

    /// Section `id`'s name, note and place, and taking it away.
    fn section_settings(&mut self, ui: &mut egui::Ui, graph: &Graph, id: &str) {
        // One just added isn't in the graph read before it was.
        let Some(s) = graph.sections.iter().find(|s| s.id == id) else {
            return;
        };
        next_row(ui);
        ui.separator();
        next_row(ui);
        ui.label(theme::section("Section"));
        let mut change = SectionChange::default();
        next_row(ui);
        let typing = &mut self.graphing.typing;
        change.name = typing.field(
            ui,
            Id::unique(("section name", id)),
            "Name",
            &s.name,
            "",
            (200.0, 1),
        );
        next_row(ui);
        let note = s.note.clone().unwrap_or_default();
        change.note = typing.field(
            ui,
            Id::unique(("section note", id)),
            "Note",
            &note,
            "what it's for",
            (300.0, 3),
        );
        next_row(ui);
        let last = graph.sections.len() as u32;
        if ui
            .add_enabled(s.order > 1, egui::Button::new("Earlier"))
            .clicked()
        {
            change.order = Some(s.order - 1);
        }
        if ui
            .add_enabled(s.order < last, egui::Button::new("Later"))
            .clicked()
        {
            change.order = Some(s.order + 1);
        }
        if ui
            .button("Remove")
            .on_hover_text("Only a section with no spaces")
            .clicked()
        {
            let done = self.editing.as_mut().map(|e| e.remove_graph_section(id));
            if let Some(done) = done
                && self.keep(done)
            {
                self.graphing.picked = None;
            }
            return;
        }
        if change != SectionChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_graph_section(id, &change);
            self.keep(done);
        }
    }

    /// Space `id`'s name, kind, encounters, note and section, and taking it away.
    fn space_settings(&mut self, ui: &mut egui::Ui, graph: &Graph, id: &str) {
        let Some(s) = graph.space(id).cloned() else {
            return;
        };
        next_row(ui);
        ui.separator();
        next_row(ui);
        ui.label(theme::section("Space"));
        let mut change = SpaceChange::default();
        next_row(ui);
        let typing = &mut self.graphing.typing;
        change.name = typing.field(
            ui,
            Id::unique(("space name", id)),
            "Name",
            &s.name,
            "",
            (200.0, 1),
        );
        next_row(ui);
        let label = ui.label("Kind").on_hover_text("What it's for in the run");
        let mut kind = s.kind;
        egui::ComboBox::from_id_salt(("space kind", id))
            .selected_text(kind.name())
            .show_ui(ui, |ui| {
                for (k, name) in SpaceKind::ALL {
                    ui.selectable_value(&mut kind, k, name);
                }
            })
            .response
            .labelled_by(label.id);
        if kind != s.kind {
            change.kind = Some(kind);
        }
        let label = ui
            .label("Encounters")
            .on_hover_text("How many groups it's to hold");
        let mut encounters = s.encounters;
        let drag = egui::DragValue::new(&mut encounters).range(0..=99);
        if ui.add(drag).labelled_by(label.id).changed() {
            change.encounters = Some(encounters);
        }
        next_row(ui);
        let note = s.note.clone().unwrap_or_default();
        let typing = &mut self.graphing.typing;
        change.note = typing.field(ui, Id::unique(("space note", id)), "Note", &note, "", (300.0, 3));
        next_row(ui);
        let home = graph.section_of(id).map(|s| s.id.clone());
        let mut to = home.clone();
        let label = ui.label("Section");
        let shown = |id: &Option<String>| {
            let s = graph.sections.iter().find(|s| Some(&s.id) == id.as_ref());
            s.map_or("none".to_string(), |s| s.name.clone())
        };
        egui::ComboBox::from_id_salt(("space section", id))
            .selected_text(shown(&to))
            .show_ui(ui, |ui| {
                for s in &graph.sections {
                    ui.selectable_value(&mut to, Some(s.id.clone()), &s.name);
                }
            })
            .response
            .labelled_by(label.id);
        if to != home {
            change.section = to;
        }
        next_row(ui);
        let removes = ui
            .button("Remove")
            .on_hover_text("With its paths, and out of any routes");
        if removes.clicked() {
            let done = self.editing.as_mut().map(|e| e.remove_graph_space(id));
            if let Some(done) = done
                && self.keep(done)
            {
                self.graphing.picked = None;
            }
            return;
        }
        if change != SpaceChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_graph_space(id, &change);
            self.keep(done);
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
