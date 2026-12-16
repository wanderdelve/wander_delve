//! Marks on a floor's walls: put there, dragged, changed and drawn.
use super::panel::{feet, pick, pick_named};
use super::{DRAWN, Drag, Drawing, Lists, PICKED, Part, Point, Value, json, number_at, remove_at};
use egui::{Color32, Painter};
use wanderdelve_edit::{
    plan_marks::{MARKS, Spot, dragged, fitted, line_of, marks_at, marks_on, new_mark, put, spot_near},
    plan_tools::WallAt,
    plan_walls::number,
};

const MARKED: Color32 = Color32::from_rgb(0xb0, 0x7a, 0xd6);
/// How near where it's drawn a mark has to be to pick it, feet.
const NEAR_FT: f64 = 0.4;
const NO_WALL: &str = "A mark goes on one of this floor's walls.";

impl Drawing {
    /// Puts a mark on the wall by `p`.
    pub(super) fn put_mark(&mut self, plan: &mut Value, n: usize, p: Point) {
        let spot = spot_near(plan, n, p, self.looks);
        let Some((at, m)) = spot.and_then(|s| Some((s.at, new_mark(plan, s, self.arming.mark)?))) else {
            self.note = Some(NO_WALL.into());
            return;
        };
        let mut k = 0;
        let added = self.change(plan, |plan, _| {
            k = put(plan, at, m)?;
            Ok(())
        });
        if added {
            self.picked = Some(Part::Mark(at, k));
        }
    }

    /// The marks at `p`, the latest first.
    pub(super) fn marks_under(&self, plan: &Value, n: usize, p: Point) -> Vec<Part> {
        let reach = NEAR_FT.max(self.reach() / 2.);
        let all = marks_at(plan, n, p, reach, self.looks);
        all.into_iter().map(|(at, k)| Part::Mark(at, k)).collect()
    }

    /// Puts a dragged mark down by `p`.
    pub(super) fn move_mark(&mut self, plan: &mut Value, n: usize, held: (WallAt, usize, Spot), p: Point) {
        let (at, k, from) = held;
        let Some(to) = spot_near(plan, n, p, self.looks) else {
            self.note = Some(NO_WALL.into());
            return;
        };
        let Some(m) = at.of(plan).and_then(|w| w["marks"].get(k)).filter(|_| to != from) else {
            return;
        };
        let m = dragged(plan, m, from, to);
        let mut now = k;
        let moved = self.change(plan, |plan, _| {
            if to.at == at {
                at.of_mut(plan).ok_or("no wall there")?["marks"][k] = m;
                return Ok(());
            }
            remove_at(at.of_mut(plan).ok_or("no wall there")?, "marks", k);
            now = put(plan, to.at, m)?;
            Ok(())
        });
        if moved {
            self.picked = Some(Part::Mark(to.at, now));
        }
    }

    /// The kind of mark to put down.
    pub(super) fn mark_choices(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for m in &MARKS {
                ui.selectable_value(&mut self.arming.mark, m.id, m.name);
            }
        });
    }

    pub(super) fn mark_panel(
        &mut self,
        ui: &mut egui::Ui,
        plan: &mut Value,
        (at, k): (WallAt, usize),
        lists: &Lists,
    ) {
        let Some(was) = at.of(plan).and_then(|w| w["marks"].get(k)).cloned() else {
            return;
        };
        let mut m = was.clone();
        ui.strong("Picked mark");
        let kinds: Vec<_> = MARKS
            .iter()
            .map(|m| (m.id.to_owned(), m.name.to_owned()))
            .collect();
        if let Some(kind) = pick(ui, "Kind of mark", m["kind"].as_str().unwrap_or_default(), &kinds) {
            m["kind"] = json!(kind);
        }
        for (key, label) in [
            ("along", "Along the wall"),
            ("up", "Up off the floor"),
            ("width", "Wide"),
            ("height", "High"),
        ] {
            if let Some(to) = feet(ui, label, number_at(&m, key), 0.0..=200.) {
                m[key] = number(to);
            }
        }
        if ui.button("Other side of the wall").clicked() {
            m["side"] = json!(if m["side"] == "left" { "right" } else { "left" });
        }
        pick_named(ui, "Shows", &mut m, "image", "Its kind's own look", &lists.images);
        if m != was {
            let m = fitted(plan, at, &m);
            if let Some(w) = at.of_mut(plan) {
                w["marks"][k] = m;
            }
        }
    }

    /// Draws the marks on a floor's walls, and the one being put there or dragged.
    pub(super) fn paint_marks(&self, painter: &Painter, plan: &Value, n: usize) {
        let spot = self.pointer.and_then(|(p, _)| spot_near(plan, n, p, self.looks));
        let held = match self.drag {
            Some(Drag::Mark(at, k, from)) => Some((at, k, from)),
            _ => None,
        };
        let draw = |at: WallAt, m: &Value, tint: Color32| {
            if let Some(line) = line_of(plan, at, m, self.looks) {
                self.line(painter, &line, (4., tint));
            }
        };
        for (at, k, m) in marks_on(plan, n) {
            if held.is_some_and(|h| (h.0, h.1) == (at, k)) {
                if let (Some((_, _, from)), Some(to)) = (held, spot) {
                    draw(to.at, &dragged(plan, m, from, to), PICKED);
                }
                continue;
            }
            let here = self.picked == Some(Part::Mark(at, k));
            draw(at, m, if here { PICKED } else { MARKED });
        }
        if self.tool == super::Tool::Mark
            && let Some(spot) = spot
            && let Some(m) = new_mark(plan, spot, self.arming.mark)
        {
            draw(spot.at, &m, DRAWN);
        }
    }
}
