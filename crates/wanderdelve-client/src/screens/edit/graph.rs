//! The Graph tool, in an old dungeon or the flow worked in on a Land: its graph drawn in place of the 3D view, laid out as `delvedit
//! graph picture` lays it out. A click in a section adds a space to it, a click on a space or a path
//! picks it, and a drag from one space to another joins them by a path. A drag from anywhere
//! else pans the graph, and the wheel zooms it. A route is drawn by clicking
//! its spaces in order. The panel lists the sections and routes, adds them, and sets what's picked.

use egui::{Color32, Id, Pos2, Rect, Stroke, vec2};
use wanderdelve_edit::graph::{Graph, PathChange, RouteChange, SectionChange, SpaceChange, SpaceKind};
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
    Path(String),
    Route(String),
}

#[derive(Default)]
pub(super) struct Graphing {
    pub picked: Option<Picked>,
    /// What's typed in a field, kept till it's left.
    typing: Typing,
    /// The name typed for a new section.
    new_section: String,
    /// The space a drag to join it to another started on.
    pub from: Option<String>,
    /// A route being drawn: its spaces so far, and the name typed for it.
    pub drawing: Option<Vec<String>>,
    pub new_route: String,
    /// How the graph's zoomed and panned.
    pub look: Look,
}

/// How far the graph is zoomed from fitting the view, and panned from its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub zoom: f32,
    pub pan: egui::Vec2,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
        }
    }
}

/// How much a point of wheel zooms.
const WHEEL_ZOOM: f32 = 1.002;
/// The nearest and farthest it zooms, from fitting the view.
const ZOOMS: (f32, f32) = (0.5, 8.0);

impl Graphing {
    /// Stops drawing a route, or lets go of what's picked. False when there was neither.
    pub fn escape(&mut self) -> bool {
        self.typing.clear();
        self.from = None;
        if self.drawing.take().is_some() {
            return true;
        }
        self.picked.take().is_some()
    }
}

/// Each route's colour, in turn, as the picture has them.
const ROUTES: [Color32; 6] = [
    Color32::from_rgb(70, 150, 230),
    Color32::from_rgb(230, 130, 60),
    Color32::from_rgb(80, 190, 120),
    Color32::from_rgb(180, 110, 210),
    Color32::from_rgb(225, 80, 110),
    Color32::from_rgb(50, 190, 200),
];

/// How near a path's line a click picks it, in points.
const NEAR_LINE: f32 = 6.0;

/// How far `p` is from the segment `a`-`b`.
fn off_segment(p: Pos2, [a, b]: [Pos2; 2]) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The path whose line passes within a few points of `p`, on screen.
pub(super) fn path_at(graph: &Graph, laid: &Laid, fit: Fit, p: Pos2) -> Option<String> {
    let line = |id: &String| laid.spaces.get(id).map(|at| fit.screen(*at));
    let near = graph.paths.iter().filter_map(|path| {
        let ends = [line(&path.between[0])?, line(&path.between[1])?];
        Some((off_segment(p, ends), path))
    });
    let best = near
        .filter(|(d, _)| *d <= NEAR_LINE)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|(_, p)| p.id.clone())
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
    /// The graph fit into `rect`, scaled down to fit but not up, then zoomed and panned by `look`.
    pub fn of(laid: &Laid, rect: Rect, look: Look) -> Fit {
        let size = vec2(laid.width.max(1) as f32, laid.height.max(1) as f32);
        let scale = (rect.width() / size.x).min(rect.height() / size.y).min(1.0) * look.zoom;
        Fit {
            origin: rect.center() - size * scale / 2.0 + look.pan,
            scale,
        }
    }

    /// `look` zoomed by `by` round the point at `p` on screen, so what's under it stays there.
    pub fn zoom_at(laid: &Laid, rect: Rect, look: Look, p: Pos2, by: f32) -> Look {
        let zoom = (look.zoom * by).clamp(ZOOMS.0, ZOOMS.1);
        let before = Fit::of(laid, rect, look);
        let at = before.graph(p);
        let after = Fit::of(laid, rect, Look { zoom, ..look });
        Look {
            zoom,
            pan: look.pan + (p - after.screen(at)),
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
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let fit = Fit::of(&laid, rect, self.graphing.look);
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            self.graphing.from = space_at(&graph, &laid, fit.graph(p));
        }
        if response.dragged() && self.graphing.from.is_none() {
            self.graphing.look.pan += response.drag_delta();
        }
        if let Some(p) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let by = WHEEL_ZOOM.powf(scroll) * pinch;
            if by != 1.0 {
                self.graphing.look = Fit::zoom_at(&laid, rect, self.graphing.look, p, by);
            }
        }
        if response.drag_stopped()
            && let Some(from) = self.graphing.from.take()
            && let Some(p) = response.interact_pointer_pos()
            && let Some(to) = space_at(&graph, &laid, fit.graph(p)).filter(|to| *to != from)
            && let Some(editing) = &mut self.editing
        {
            let added = editing.add_graph_path(&from, &to, &PathChange::default());
            if let Ok(path) = &added {
                self.graphing.picked = Some(Picked::Path(path.id.clone()));
            }
            self.keep(added);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.graph_click(&graph, &laid, fit, p);
        }
        let Some((graph, laid)) = self.graph_laid() else {
            return;
        };
        let fit = Fit::of(&laid, rect, self.graphing.look);
        ui.shrink_clip_rect(rect);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, theme::BACKGROUND);
        if graph.sections.is_empty() {
            let say = "No sections yet: add one in the panel, then click in it to add spaces";
            ui.put(rect, egui::Label::new(theme::muted(say)));
            return;
        }
        self.draw_graph(painter, &graph, &laid, fit);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        if let (Some(from), Some(to)) = (self.graphing.from.as_ref(), pointer)
            && let Some(at) = laid.spaces.get(from)
        {
            painter.line_segment([fit.screen(*at), to], Stroke::new(2.0, PICKED));
        }
        if self.graphing.look != Look::default() {
            let corner = Rect::from_min_size(rect.right_top() + vec2(-80.0, 10.0), vec2(70.0, 24.0));
            let fits = ui.put(corner, egui::Button::new("Fit"));
            if fits.on_hover_text("Show the whole graph").clicked() {
                self.graphing.look = Look::default();
            }
        }
    }

    /// How the graph's laid out pixels sit in the view now.
    #[cfg(test)]
    pub(super) fn graph_fit(&self, laid: &Laid) -> Option<Fit> {
        Some(Fit::of(laid, self.view_rect?, self.graphing.look))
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
            let stroke = match picked == Some(&Picked::Path(p.id.clone())) {
                true => Stroke::new(4.0, PICKED),
                false => Stroke::new(2.0, LINE),
            };
            match p.gate {
                true => painter.extend(egui::Shape::dashed_line(&line, stroke, 7.0, 6.0)),
                false => {
                    painter.line_segment(line, stroke);
                }
            }
        }
        let count = graph.routes.len() as f32;
        let drawn = self.graphing.drawing.as_ref().map(|spaces| (None, spaces));
        let routes = graph
            .routes
            .iter()
            .enumerate()
            .map(|(i, r)| (Some((i, r)), &r.spaces));
        for (route, spaces) in routes.chain(drawn) {
            let (color, shift, wide) = match route {
                Some((i, r)) => {
                    let wide = picked == Some(&Picked::Route(r.id.clone()));
                    let shift = (i as f32 - (count - 1.0) / 2.0) * 5.0;
                    (ROUTES[i % ROUTES.len()], shift, if wide { 6.0 } else { 3.0 })
                }
                None => (PICKED, 0.0, 4.0),
            };
            let points: Vec<Pos2> = spaces
                .iter()
                .filter_map(|id| laid.spaces.get(id))
                .map(|at| fit.screen(*at) + vec2(shift, shift))
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(wide, color)));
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

    /// A click at `p` on the view. While a route's drawn, one on a space adds it to the route.
    /// Otherwise one on a space or a path picks it, one elsewhere in a section adds a space there,
    /// and one outside them lets go of what's picked.
    fn graph_click(&mut self, graph: &Graph, laid: &Laid, fit: Fit, p: Pos2) {
        self.graphing.typing.clear();
        let at = fit.graph(p);
        let space = space_at(graph, laid, at);
        if let Some(drawing) = &mut self.graphing.drawing {
            let Some(space) = space else { return };
            let last = drawing.last().cloned();
            let joined = |l: &String| graph.paths.iter().any(|p| p.joins(l, &space));
            match last {
                Some(l) if l == space => {}
                Some(l) if !joined(&l) => {
                    self.problem = Some(format!("There's no path from {l} to {space}."))
                }
                _ => {
                    drawing.push(space);
                    self.problem = None;
                }
            }
            return;
        }
        if let Some(space) = space {
            self.graphing.picked = Some(Picked::Space(space));
            return;
        }
        if let Some(path) = path_at(graph, laid, fit, p) {
            self.graphing.picked = Some(Picked::Path(path));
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
        if !self.indoors() {
            let was = self.editing.as_ref().and_then(|e| e.flow().map(str::to_string));
            self.flow_picker(ui);
            if self.editing.as_ref().and_then(|e| e.flow()) != was.as_deref() {
                // Another flow's graph: nothing of the last one's still picked.
                self.graphing = Graphing::default();
            }
        }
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
        self.route_list(ui, &graph);
        match self.graphing.picked.clone() {
            Some(Picked::Section(id)) => self.section_settings(ui, &graph, &id),
            Some(Picked::Space(id)) => self.space_settings(ui, &graph, &id),
            Some(Picked::Path(id)) => self.path_settings(ui, &graph, &id),
            Some(Picked::Route(id)) => self.route_settings(ui, &graph, &id),
            None => {}
        }
    }

    /// The routes, and drawing a new one.
    fn route_list(&mut self, ui: &mut egui::Ui, graph: &Graph) {
        next_row(ui);
        ui.separator();
        next_row(ui);
        ui.label(theme::section("Routes"));
        for r in &graph.routes {
            next_row(ui);
            let picked = Some(Picked::Route(r.id.clone()));
            let now = self.graphing.picked == picked;
            if ui.selectable_label(now, &r.name).clicked() {
                self.graphing.typing.clear();
                self.graphing.picked = picked;
            }
        }
        next_row(ui);
        let Some(drawing) = self.graphing.drawing.clone() else {
            let draws = ui
                .button("Draw a route")
                .on_hover_text("Then click its spaces in order");
            if draws.clicked() {
                self.graphing.drawing = Some(Vec::new());
                self.graphing.picked = None;
            }
            return;
        };
        let names: Vec<&str> = drawing
            .iter()
            .map(|id| graph.space(id).map_or(id.as_str(), |s| s.name.as_str()))
            .collect();
        ui.label(match names.is_empty() {
            true => "Click the route's first space".to_string(),
            false => names.join(" > "),
        });
        next_row(ui);
        let field = egui::TextEdit::singleline(&mut self.graphing.new_route)
            .hint_text("the route's name")
            .desired_width(180.0);
        ui.add(field);
        let ready = drawing.len() >= 2 && !self.graphing.new_route.trim().is_empty();
        next_row(ui);
        if ui.add_enabled(ready, egui::Button::new("Add route")).clicked() {
            let name = std::mem::take(&mut self.graphing.new_route);
            let added = self
                .editing
                .as_mut()
                .map(|e| e.add_graph_route(&name, &drawing, &RouteChange::default()));
            if let Some(added) = added {
                if let Ok(r) = &added {
                    self.graphing.picked = Some(Picked::Route(r.id.clone()));
                }
                if self.keep(added) {
                    self.graphing.drawing = None;
                }
            }
        }
        if ui.button("Cancel").clicked() {
            self.graphing.drawing = None;
        }
    }

    /// Path `id`'s ends, gate and note, and taking it away.
    fn path_settings(&mut self, ui: &mut egui::Ui, graph: &Graph, id: &str) {
        let Some(p) = graph.paths.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let name = |s: &String| graph.space(s).map_or(s.clone(), |s| s.name.clone());
        next_row(ui);
        ui.separator();
        next_row(ui);
        ui.label(theme::section("Path"));
        next_row(ui);
        ui.label(format!(
            "Between {} and {}",
            name(&p.between[0]),
            name(&p.between[1])
        ));
        let mut change = PathChange::default();
        next_row(ui);
        let mut gate = p.gate;
        let check = ui.checkbox(&mut gate, "Gated");
        if check
            .on_hover_text("It starts out not traversable, as behind a portcullis or a locked door")
            .changed()
        {
            change.gate = Some(gate);
        }
        next_row(ui);
        let note = p.note.clone().unwrap_or_default();
        let typing = &mut self.graphing.typing;
        change.note = typing.field(ui, Id::unique(("path note", id)), "Note", &note, "", (300.0, 3));
        next_row(ui);
        if ui
            .button("Remove")
            .on_hover_text("A route that goes by it is left broken there")
            .clicked()
        {
            let done = self.editing.as_mut().map(|e| e.remove_graph_path(id));
            if let Some(done) = done
                && self.keep(done)
            {
                self.graphing.picked = None;
            }
            return;
        }
        if change != PathChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_graph_path(id, &change);
            self.keep(done);
        }
    }

    /// Route `id`'s name, note and spaces, where it's broken, and taking it away.
    fn route_settings(&mut self, ui: &mut egui::Ui, graph: &Graph, id: &str) {
        let Some(r) = graph.routes.iter().find(|r| r.id == id).cloned() else {
            return;
        };
        next_row(ui);
        ui.separator();
        next_row(ui);
        ui.label(theme::section("Route"));
        let mut change = RouteChange::default();
        next_row(ui);
        let typing = &mut self.graphing.typing;
        change.name = typing.field(
            ui,
            Id::unique(("route name", id)),
            "Name",
            &r.name,
            "",
            (200.0, 1),
        );
        next_row(ui);
        let note = r.note.clone().unwrap_or_default();
        change.note = typing.field(ui, Id::unique(("route note", id)), "Note", &note, "", (300.0, 3));
        next_row(ui);
        let names: Vec<String> = r
            .spaces
            .iter()
            .map(|s| graph.space(s).map_or(s.clone(), |s| s.name.clone()))
            .collect();
        ui.label(names.join(" > "));
        for [a, b] in graph.breaks(&r) {
            next_row(ui);
            ui.label(theme::muted(format!("Broken: no path from {a} to {b}")));
        }
        next_row(ui);
        if ui.button("Remove").clicked() {
            let done = self.editing.as_mut().map(|e| e.remove_graph_route(id));
            if let Some(done) = done
                && self.keep(done)
            {
                self.graphing.picked = None;
            }
            return;
        }
        if change != RouteChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_graph_route(id, &change);
            self.keep(done);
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
