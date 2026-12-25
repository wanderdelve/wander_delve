//! The Cavern and Passage tools on the screen, which lay out a cave's draft (`editor::cave_draft`)
//! and carve it.

use egui::{Color32, Slider, Stroke};
use std::sync::Arc;
use wanderdelve_edit::cave_caverns::{KINDS, SIZE_FT};
use wanderdelve_edit::cave_route::Style;
use wanderdelve_render::camera::Camera;

use super::caves::{OPENING, PICKED, REFUSED, dot, path, said};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::cave_draft::{COVER_FT, Into, Link, Made, Placed, line_at, shown_name, style_name};
use crate::editor::cave_tool::{PICK_PX, Place, dot_at};
use crate::editor::view::View;
use crate::loading::Loading;

const CAVERN: Color32 = Color32::from_rgb(224, 160, 255);
const PASSAGE: Color32 = Color32::from_rgb(255, 178, 115);

impl EditScreen {
    /// What a plan of the draft as it is would be made from.
    fn draft_made(&self) -> Option<Made> {
        let terrain = self.editing.as_ref()?.terrain();
        let description = self.caves.draft.description();
        Some((description, terrain.edits(), terrain.caves_version()))
    }

    /// Keeps the draft's plan up with it, on a thread of its own.
    fn plan_draft(&mut self, ctx: &egui::Context) {
        let (Some(made), Some(editing)) = (self.draft_made(), &self.editing) else {
            return;
        };
        let terrain = editing.terrain();
        self.caves
            .draft
            .check(terrain.edits(), |x, z| terrain.height_at(x, z));
        self.caves.draft.keep_planned(made, |made| {
            let plan = editing.plan_rough(&made.0);
            Loading::start(ctx, move || (made, plan.and_then(|work| work())))
        });
    }

    /// The draft's row: carving it, clearing it and how it stands.
    pub(super) fn draft_tools(&mut self, ui: &mut egui::Ui) {
        self.plan_draft(ui.ctx());
        let Some(made) = self.draft_made() else { return };
        let (says, ready) = self.caves.draft.says(&made);
        if ui
            .add_enabled(ready, egui::Button::new("Carve"))
            .on_hover_text("Digs the draft as it's drawn, as one change to undo, and clears it")
            .clicked()
        {
            self.carve_draft(&made);
        }
        let laid = !self.caves.draft.is_empty();
        if ui.add_enabled(laid, egui::Button::new("Clear draft")).clicked() {
            self.caves.draft.clear();
            self.caves.picked = None;
        }
        ui.label(says);
    }

    fn carve_draft(&mut self, made: &Made) {
        let (Some(plan), Some(editing)) = (self.caves.draft.take_plan(made), self.editing.as_mut()) else {
            return;
        };
        let net = self.caves.draft.net.clone();
        let done = plan.and_then(|rough| editing.carve_rough(&net, rough));
        editing.end_stroke();
        match done {
            Ok(done) => {
                self.caves.say(said(&done["warnings"]));
                self.caves.current = Some(net);
                self.caves.draft.clear();
                self.caves.picked = None;
            }
            Err(why) => self.caves.refuse(why),
        }
    }

    /// The panel: the cavern or passage picked's details, or the next one's, and the draft's own.
    pub(super) fn draft_panel(&mut self, ui: &mut egui::Ui) {
        match self.brush.tool {
            Tool::Cavern => self.cavern_details(ui),
            _ => self.passage_details(ui),
        }
        ui.separator();
        ui.strong("The draft");
        self.draft_into(ui);
        let draft = &mut self.caves.draft;
        ui.add(
            Slider::new(&mut draft.density, 0.0..=1.0)
                .step_by(0.05)
                .text("Side pockets"),
        )
        .on_hover_text("How many side pockets and dead ends its passages get");
        if ui
            .button("Re-roll")
            .on_hover_text("Bends its passages and roughens its caverns another way")
            .clicked()
        {
            draft.seed += 1;
        }
    }

    fn cavern_details(&mut self, ui: &mut egui::Ui) {
        let terrain = self.editing.as_ref().expect("open").terrain().clone();
        let draft = &mut self.caves.draft;
        let picked = self.caves.picked.clone().filter(|id| draft.cavern(id).is_some());
        let was = picked
            .as_ref()
            .and_then(|id| draft.cavern(id))
            .unwrap_or(&draft.next);
        let mut now = was.clone();
        ui.strong(match &picked {
            Some(id) => format!("Cavern {id}"),
            None => "The next cavern".into(),
        });
        let mut shape = now.cavern.shape.clone();
        egui::ComboBox::from_label("Shape")
            .selected_text(shown_name(&shape))
            .show_ui(ui, |ui| {
                for kind in &KINDS {
                    ui.selectable_value(&mut shape, kind.name.into(), shown_name(kind.name))
                        .on_hover_text(kind.title);
                }
            });
        if shape != now.cavern.shape {
            now.take_shape(&shape);
        }
        if let Some(kind) = KINDS.iter().find(|k| k.name == shape) {
            ui.label(crate::theme::muted(kind.title));
        }
        let [least, most] = SIZE_FT;
        for (n, label) in ["Wide (ft)", "High (ft)", "Deep (ft)"].into_iter().enumerate() {
            ui.add(
                Slider::new(&mut now.cavern.size[n], least..=most)
                    .step_by(4.0)
                    .text(label),
            );
        }
        ui.add(
            Slider::new(&mut now.cover, COVER_FT[0]..=COVER_FT[1])
                .step_by(4.0)
                .text("Rock over it (ft)"),
        );
        let mut shown = crate::editor::placing::turn_shown(now.cavern.yaw);
        let turned = ui.add(Slider::new(&mut shown, 0.0..=355.0).step_by(5.0).text("Turn (°)"));
        if turned
            .on_hover_text("Clockwise from above; 0 faces south")
            .changed()
        {
            now.cavern.yaw = crate::editor::placing::turn_shown(shown);
        }
        ui.checkbox(&mut now.cavern.mirror, "Mirror it");
        if now != *was {
            match picked.as_ref().and_then(|id| draft.cavern_mut(id)) {
                Some(placed) => {
                    let [x, _, z] = now.cavern.at;
                    if let Some(ground) = terrain.height_at(x, z) {
                        now.put([x, z], ground);
                    }
                    *placed = now;
                }
                None => draft.next = now,
            }
        }
        if let Some(id) = picked
            && ui.button("Delete cavern").clicked()
        {
            self.delete_drafted(&id);
        }
    }

    fn passage_details(&mut self, ui: &mut egui::Ui) {
        let draft = &mut self.caves.draft;
        let picked = self.caves.picked.clone();
        let link = picked.as_ref().and_then(|id| draft.link(id)).cloned();
        let mut style = link.as_ref().map_or(draft.style, |l| l.to_carve.style);
        match &link {
            Some(l) => ui.strong(format!("Passage from {} to {}", l.to_carve.from, l.to_carve.to)),
            None => ui.strong("The next passage"),
        };
        ui.horizontal_wrapped(|ui| {
            for each in Style::ALL {
                let (name, like) = style_name(each);
                ui.selectable_value(&mut style, each, name).on_hover_text(like);
            }
        });
        ui.label(crate::theme::muted(style_name(style).1));
        draft.style = style;
        if let Some(l) = link {
            let found = draft.links.iter_mut().find(|k| k.id == l.id);
            found.expect("just looked up").to_carve.style = style;
            if ui.button("Delete passage").clicked() {
                self.delete_drafted(&l.id);
            }
        }
    }

    /// Which cave the draft's carved into.
    fn draft_into(&mut self, ui: &mut egui::Ui) {
        let Some(place) = self.draft_place() else { return };
        let near = self.editing.as_ref().expect("open").caves_near(place);
        let draft = &mut self.caves.draft;
        let was = draft.into.clone();
        let shown = match (&draft.into, draft.is_empty()) {
            (_, false) => draft.net.clone(),
            (Into::Nearest, _) => "the nearest cave".into(),
            (Into::New, _) => "a new cave".into(),
            (Into::Cave(net), _) => net.clone(),
        };
        egui::ComboBox::from_label("Carved into")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut draft.into, Into::Nearest, "the nearest cave");
                ui.selectable_value(&mut draft.into, Into::New, "a new cave");
                for net in near {
                    ui.selectable_value(&mut draft.into, Into::Cave(net.clone()), net);
                }
            });
        if was != draft.into && !draft.is_empty() {
            self.caves.draft.net = self.net_for(place);
        }
    }

    /// Where the draft is, by its first cavern, or where you are, x and z.
    fn draft_place(&self) -> Option<[f64; 2]> {
        let first = self.caves.draft.caverns.first().map(|p| p.cavern.at);
        let here = self.here();
        first.or(here).map(|[x, _, z]| [x, z])
    }

    /// The cave a draft at `place` is carved into: the one picked while it's near, or a new one.
    fn net_for(&self, place: [f64; 2]) -> String {
        let editing = self.editing.as_ref().expect("open");
        let mut near = editing.caves_near(place).into_iter();
        let found = match &self.caves.draft.into {
            Into::Nearest => near.next(),
            Into::New => None,
            Into::Cave(net) => near.find(|n| n == net),
        };
        found.unwrap_or_else(|| editing.new_cave_name(place))
    }

    /// Takes away cavern or passage `id` of the draft. False where it has neither.
    pub(super) fn delete_drafted(&mut self, id: &str) -> bool {
        let gone = self.caves.draft.remove(id);
        if gone {
            self.caves.picked = None;
        }
        gone
    }

    /// Turns the cavern picked, or the next one, by `by` degrees.
    pub(super) fn turn_cavern(&mut self, by: f64) {
        let draft = &mut self.caves.draft;
        let picked = self.caves.picked.as_ref().filter(|id| draft.cavern(id).is_some());
        let placed = match picked.cloned() {
            Some(id) => draft.cavern_mut(&id).expect("just looked up"),
            None => &mut draft.next,
        };
        placed.cavern.yaw = (placed.cavern.yaw + by).rem_euclid(360.0);
    }

    /// Where a passage to `id` ends: a cavern's floor, an entrance's far end or a point.
    fn spot_of(&self, id: &str) -> Option<Place> {
        if let Some(p) = self.caves.draft.cavern(id) {
            return Some(p.cavern.at);
        }
        self.drawn_caves().iter().find_map(|c| {
            let entrance = c.laid.iter().find(|l| l.id == id).map(|l| l.entrance.end());
            entrance.or_else(|| c.points.iter().find(|(p, _)| p == id).map(|(_, at)| *at))
        })
    }

    /// The places passages can join, by id: the draft's caverns, and the caves' entrances and
    /// points.
    fn ends(&self) -> Vec<(String, Place)> {
        let caverns = self.caves.draft.caverns.iter();
        let mut out: Vec<_> = caverns.map(|p| (p.cavern.id.clone(), p.cavern.at)).collect();
        for c in self.drawn_caves().iter() {
            out.extend(c.laid.iter().map(|l| (l.id.clone(), l.entrance.mouth)));
            out.extend(c.points.iter().cloned());
        }
        out
    }

    /// The line passage `link` is picked by: its floor's middle as it's planned, or straight.
    fn link_line(&self, link: &Link) -> Vec<Place> {
        let planned = self
            .caves
            .draft
            .planned(link)
            .and_then(|p| p.lines.first().cloned());
        planned.unwrap_or_else(|| {
            let ends = [&link.to_carve.from, &link.to_carve.to];
            ends.into_iter().filter_map(|id| self.spot_of(id)).collect()
        })
    }

    /// Whether a drafted cavern's dot is at `at` on the screen.
    pub(super) fn drafted_under(&self, at: [f32; 2], view: &Seen) -> bool {
        let dots = self.caves.draft.caverns.iter();
        let dots: Vec<_> = dots.map(|p| (p.cavern.id.clone(), p.cavern.at)).collect();
        dot_at(view, &dots, at).is_some()
    }

    /// Whether the dot of something a passage can join is.
    pub(super) fn end_under(&self, at: [f32; 2], view: &Seen) -> bool {
        dot_at(view, &self.ends(), at).is_some()
    }

    /// The tools' presses and drags over the view.
    pub(super) fn draft_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        self.caves.draft_hover = None;
        let Some(at) = pointer.at.map(|p| [p.x, p.y]) else {
            return;
        };
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let pressed = pointer.pressed;
        if self.brush.tool == Tool::Passage {
            let over = dot_at(&view, &self.ends(), at);
            if pressed {
                let lines = self
                    .caves
                    .draft
                    .links
                    .iter()
                    .map(|l| (l.id.clone(), self.link_line(l)));
                let screen = |p: &Place| view.screen([p[0], p[2]], p[1]);
                let link = line_at(lines, screen, at, PICK_PX);
                match over {
                    Some(id) => self.caves.draft.linking = Some(id),
                    None => self.caves.picked = link,
                }
            } else if !pointer.down
                && let Some(from) = self.caves.draft.linking.take()
                && let Some(to) = over.filter(|to| *to != from)
            {
                self.join(&from, &to);
            }
            return;
        }
        let ground = pointer.ground.map(|g| g.to_array().map(f64::from));
        if !pointer.down {
            self.caves.draft.dragging = None;
        }
        if let Some(id) = self.caves.draft.dragging.clone() {
            if let (Some([x, y, z]), Some(p)) = (ground, self.caves.draft.cavern_mut(&id)) {
                p.put([x, z], y);
            }
            return;
        }
        let dots = self.caves.draft.caverns.iter();
        let dots: Vec<_> = dots.map(|p| (p.cavern.id.clone(), p.cavern.at)).collect();
        if let Some(id) = dot_at(&view, &dots, at).filter(|_| pointer.hovered) {
            if pressed {
                self.caves.picked = Some(id.clone());
                self.caves.draft.dragging = Some(id);
            }
            return;
        }
        let Some([x, y, z]) = ground.filter(|_| pointer.hovered) else {
            return;
        };
        let mut next = self.caves.draft.next.clone();
        next.put([x, z], y);
        if pressed {
            if let Some(why) = next.cavern.problem(|x, z| editing.terrain().height_at(x, z)) {
                return self.caves.refuse(why);
            }
            if self.caves.draft.is_empty() {
                self.caves.draft.net = self.net_for([x, z]);
            }
            let taken = self.ends();
            let id = self
                .caves
                .draft
                .add(next, |id| taken.iter().any(|(t, _)| t == id));
            self.caves.say("");
            self.caves.picked = Some(id);
        } else {
            self.caves.draft_hover = Some(next);
        }
    }

    /// Joins places `from` and `to` in the draft. An entrance or point has to be in the cave the
    /// draft's carved into, which it starts the draft for.
    fn join(&mut self, from: &str, to: &str) {
        let caves = self.drawn_caves();
        let net_of = |id: &str| {
            let holds = |c: &&Arc<wanderdelve_edit::drawn_caves::DrawnCave>| {
                c.laid.iter().any(|l| l.id == id) || c.points.iter().any(|(p, _)| p == id)
            };
            caves.iter().find(holds).map(|c| c.slug.clone())
        };
        let mut nets = [from, to].into_iter().filter_map(net_of);
        let draft = &mut self.caves.draft;
        if let Some(net) = nets.next() {
            if nets.next().is_some_and(|other| other != net) {
                return self
                    .caves
                    .refuse("those are in different caves, and a passage joins places in one");
            }
            // With nothing but caverns in it, it's carved into whichever cave it's joined to.
            let joined = [&draft.links[..]].concat();
            let held = joined.iter().any(|l| {
                net_of(&l.to_carve.from)
                    .or_else(|| net_of(&l.to_carve.to))
                    .is_some()
            });
            if held && net != draft.net {
                let why = format!("that's in {net}, and the draft's joined to {}", draft.net);
                return self.caves.refuse(why);
            }
            draft.net = net;
        }
        match draft.join(from, to) {
            Some(id) => {
                self.caves.say("");
                self.caves.picked = Some(id);
            }
            None => self.caves.refuse("those two are joined already"),
        }
    }

    /// Draws the draft over the view: its caverns' outlines and dots, its passages as they'll be
    /// carved, or straight till that's worked out, and what the pointer would add, red where it
    /// can't go.
    pub(super) fn draw_draft(&self, painter: &egui::Painter, view: &Seen, pointer: Option<egui::Pos2>) {
        let draft = &self.caves.draft;
        let picked = |id: &str| self.caves.picked.as_deref() == Some(id);
        for link in &draft.links {
            let planned = draft.planned(link);
            let colour = match planned {
                _ if picked(&link.id) => PICKED,
                Some(p) if !p.passage.found => REFUSED,
                _ => PASSAGE,
            };
            match planned.filter(|p| p.passage.found) {
                Some(p) => {
                    for line in &p.lines {
                        path(painter, view, line, Stroke::new(2.0, colour));
                    }
                }
                None => path(painter, view, &self.link_line(link), Stroke::new(1.5, colour)),
            }
        }
        let outline = |p: &Placed, colour| {
            for line in p.cavern.lines() {
                path(painter, view, &line, Stroke::new(2.0, colour));
            }
        };
        for p in &draft.caverns {
            let colour = match draft.problem(&p.cavern.id) {
                Some(_) => REFUSED,
                None if picked(&p.cavern.id) => PICKED,
                None => CAVERN,
            };
            outline(p, colour);
            dot(painter, view, p.cavern.at, colour);
        }
        if self.brush.tool == Tool::Passage {
            for c in self.drawn_caves().iter() {
                for (_, at) in &c.points {
                    dot(painter, view, *at, OPENING);
                }
            }
        }
        if let Some(p) = &self.caves.draft_hover {
            let terrain = view.editing.terrain();
            let problem = p.cavern.problem(|x, z| terrain.height_at(x, z));
            outline(p, if problem.is_some() { REFUSED } else { CAVERN });
        }
        if let (Some(from), Some(to)) = (draft.linking.as_ref(), pointer)
            && let Some(at) = self.ends().iter().find(|(id, _)| id == from).map(|(_, at)| *at)
            && let Some([x, y]) = view.screen([at[0], at[2]], at[1])
        {
            painter.line_segment([egui::pos2(x, y), to], Stroke::new(2.0, PASSAGE));
        }
    }
}

#[cfg(test)]
mod tests;
