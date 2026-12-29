//! The Join caves tool on the screen: it places the pieces that join caves to each other and to
//! cellars, from the rock you point at or a cellar doorway's dot, and changes the one picked.

use std::sync::Arc;

use egui::{Slider, Stroke};
use serde_json::{Value, json};
use wanderdelve_edit::cave_joins::{HEIGHTS, Make, WIDTHS, buried_doorways};
use wanderdelve_ground::joins::{Into, Join, Style};
use wanderdelve_render::camera::Camera;

use super::caves::{OPENING, PICKED, REFUSED, dot, path};
use super::looks::pick_look;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::cave_tool::{Doors, JoinHover, Place, dot_at, join_dots, join_lines};

const STYLES: [(Style, &str); 3] = [
    (Style::Crack, "Crack"),
    (Style::Arch, "Arch"),
    (Style::Timbered, "Timbered"),
];
/// How far off rock can be aimed at, feet.
const REACH_FT: f64 = 400.0;
/// How far back from the rock aimed at a join starts, over the cave's floor, feet.
const BACK_FT: f64 = 3.0;
const AIM: &str = "point at a cave's rock from inside it, or at a cellar doorway's dot";

/// What an end's called: the cave it opens into, the building, or open air.
fn end_name(into: &Into) -> String {
    match into {
        Into::Net(net) => net.clone(),
        Into::Structure(id) => format!("building {id}"),
        Into::Open(_) => "open air".into(),
    }
}

impl EditScreen {
    /// The doorways that open into the ground, with their buildings' ids.
    fn doors(&self) -> Doors {
        self.caves
            .doors
            .as_ref()
            .map(|(_, doors)| doors.clone())
            .unwrap_or_default()
    }

    fn picked_join(&self) -> Option<Join> {
        let id = self.caves.join.as_ref()?;
        self.editing
            .as_ref()?
            .cave_joins()
            .into_iter()
            .find(|j| j.id == *id)
    }

    /// The operation that would place a join with the pointer at `at`: from a cellar doorway's dot,
    /// or the rock aimed at, going on the way the pointer does.
    fn join_aimed(&self, camera: &Camera, rect: egui::Rect, at: egui::Pos2) -> Option<Value> {
        let editing = self.editing.as_ref()?;
        let terrain = editing.terrain();
        let view = Seen::of(camera, rect, editing);
        let doors = self.doors();
        let dots: Vec<(String, Place)> = doors
            .iter()
            .enumerate()
            .map(|(k, (_, d))| (k.to_string(), d.at))
            .collect();
        let make = &self.caves.join_make;
        let mut op =
            json!({"op": "caveJoin", "width": make.width, "height": make.height, "style": make.style});
        if let Some(theme) = &make.theme {
            op["theme"] = json!(theme);
        }
        if let Some(k) = dot_at(&view, &dots, [at.x, at.y]).and_then(|k| k.parse::<usize>().ok()) {
            let (id, door) = &doors[k];
            (op["structure"], op["at"]) = (json!(id), json!(door.at));
            return Some(op);
        }
        let way = crate::editor::view::Shown { camera, rect }.ray(at);
        let way = way.to_array().map(f64::from);
        let hit = terrain.cave_hit(camera.at.to_array().map(f64::from), way, REACH_FT)?;
        let across = way[0].hypot(way[2]);
        if across < 0.05 {
            return None;
        }
        let back = |k: usize| hit.at[k] - way[k] / across * BACK_FT;
        let (x, z) = (back(0), back(2));
        // Down the wall to the floor under what's pointed at.
        let under = terrain.cave_air(x, z).into_iter().map(|[floor, _]| floor);
        let floor = under
            .filter(|floor| *floor <= hit.at[1] + 1.0)
            .fold(f64::NEG_INFINITY, f64::max);
        if !floor.is_finite() {
            return None;
        }
        op["net"] = json!(hit.net);
        op["at"] = json!([x, floor, z]);
        op["yaw"] = json!(way[0].atan2(way[2]).to_degrees());
        Some(op)
    }

    /// The tool's presses: one on a join's dot picks it, and one on rock or a doorway places one.
    pub(super) fn join_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let gone = |id: &String| editing.cave_joins().iter().all(|j| j.id != *id);
        if self.caves.join.as_ref().is_some_and(gone) {
            self.caves.join = None;
        }
        let edits = editing.terrain().edits();
        if self.caves.doors.as_ref().is_none_or(|(of, _)| *of != edits) {
            self.caves.doors = Some((edits, Arc::new(buried_doorways(editing.terrain(), None))));
        }
        let was = self.caves.join_hover.take();
        let Some(at) = pointer.at.filter(|_| pointer.hovered) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let over = dot_at(&view, &join_dots(&editing.terrain().cave_joins()), [at.x, at.y]);
        if over.is_none()
            && let Some(op) = self.join_aimed(camera, rect, at)
        {
            let same = |h: &JoinHover| h.op == op && h.edits == edits;
            self.caves.join_hover = was.filter(same).or_else(|| {
                let shown = editing.join_preview(&op);
                Some(JoinHover { op, edits, shown })
            });
        }
        if !pointer.pressed {
            return;
        }
        if over.is_some() {
            self.caves.join = over;
            return;
        }
        let Some(JoinHover { op, .. }) = self.caves.join_hover.clone() else {
            if self.caves.join.take().is_none() {
                self.caves.refuse(AIM);
            }
            return;
        };
        if let Some(done) = self.do_cave(&op) {
            self.caves.join = done["joined"].as_str().map(String::from);
        }
    }

    pub(super) fn delete_join(&mut self, id: &str) {
        if self.do_cave(&json!({"op": "caveRemove", "id": id})).is_some() {
            self.caves.join = None;
            self.caves.say("It's rock again between them.");
        }
    }

    /// The join picked's details, or the next one's.
    pub(super) fn join_details(&mut self, ui: &mut egui::Ui) {
        let picked = self.picked_join();
        let was = picked.as_ref().map_or_else(
            || self.caves.join_make.clone(),
            |j| Make {
                width: j.width,
                height: j.height,
                style: j.style,
                theme: j.theme.clone(),
            },
        );
        let mut now = was.clone();
        match &picked {
            Some(j) => {
                ui.strong(format!("Join {}", j.id));
                ui.label(format!(
                    "{} to {}",
                    end_name(&j.ends[0].into),
                    end_name(&j.ends[1].into)
                ));
            }
            None => {
                ui.strong("The next join");
            }
        }
        ui.horizontal(|ui| {
            for (style, name) in STYLES {
                ui.selectable_value(&mut now.style, style, name);
            }
        });
        // Changed as a slider's let go, not all along the way.
        for (key, label, range) in [
            ("join width", "Width (ft)", WIDTHS),
            ("join height", "Height (ft)", HEIGHTS),
        ] {
            let value = if key == "join width" {
                &mut now.width
            } else {
                &mut now.height
            };
            let held = egui::Id::unique(key);
            let mut shown = ui.data(|d| d.get_temp(held)).unwrap_or(*value);
            if ui
                .add(Slider::new(&mut shown, range).step_by(1.0).text(label))
                .dragged()
            {
                ui.data_mut(|d| d.insert_temp(held, shown));
            } else {
                ui.data_mut(|d| d.remove::<f64>(held));
                *value = shown;
            }
        }
        let [themes, _] = self.looks();
        if let Some(to) = pick_look(
            ui,
            "Theme",
            &themes,
            now.theme.as_deref(),
            "its style's own",
            false,
        ) {
            now.theme = to.map(|t| t.to_string());
        }
        let Some(j) = picked else {
            self.caves.join_make = now;
            return;
        };
        if now != was {
            let fields =
                json!({"style": now.style, "width": now.width, "height": now.height, "theme": now.theme});
            self.do_cave(&json!({"op": "caveJoinSet", "id": j.id, "fields": fields}));
        }
        if j.ends.iter().any(|e| matches!(e.into, Into::Open(_)))
            && ui
                .button("Dress its open end")
                .on_hover_text(
                    "Stands the stones or timbers round it that suit its style and the slope there",
                )
                .clicked()
            && let Some(done) = self.do_cave(&json!({"op": "caveDress", "join": j.id}))
        {
            let named = done["template"].as_str().unwrap_or_default();
            self.caves
                .say(format!("Dressed with {named}: {} objects.", done["objects"]));
        }
        if ui
            .button("Delete join")
            .on_hover_text("Puts the rock back between them")
            .clicked()
        {
            self.delete_join(&j.id);
        }
    }

    /// Draws each join as a dot, the one picked's block, the cellar doorways one can start from, and
    /// the join the pointer would place, red where it can't go.
    pub(super) fn draw_joins(&self, painter: &egui::Painter, view: &Seen, pointer: Option<egui::Pos2>) {
        let Some(editing) = &self.editing else { return };
        let joins = editing.terrain().cave_joins();
        let dots = join_dots(&joins);
        let over = pointer.and_then(|p| dot_at(view, &dots, [p.x, p.y]));
        for (j, (id, at)) in joins.iter().zip(&dots) {
            let picked = self.caves.join.as_ref() == Some(id) && self.brush.tool == Tool::Join;
            let colour = if picked { PICKED } else { OPENING };
            if picked || over.as_ref() == Some(id) {
                for line in join_lines(&j.piece.join) {
                    path(painter, view, &line, Stroke::new(1.5, colour.gamma_multiply(0.5)));
                }
            }
            dot(painter, view, *at, colour);
        }
        if self.brush.tool != Tool::Join {
            return;
        }
        for (_, door) in self.doors().iter() {
            dot(painter, view, door.at, OPENING.gamma_multiply(0.6));
        }
        if let Some(Ok((join, problem))) = self.caves.join_hover.as_ref().map(|h| &h.shown) {
            let colour = if problem.is_some() { REFUSED } else { OPENING };
            for line in join_lines(join) {
                path(painter, view, &line, Stroke::new(2.0, colour));
            }
        }
    }
}

#[cfg(test)]
mod tests;
