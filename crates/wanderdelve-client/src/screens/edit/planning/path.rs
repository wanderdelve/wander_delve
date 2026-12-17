//! The Adventure path tool: a zone's hubs in the order players come to them, and how near each
//! one's quests come to its goal. Dragging from a hub to another puts that one next, and a press on
//! the path bends it. A hub picked takes its levels, its goal, and the quests that count toward it.

use std::collections::BTreeSet;

use egui::{Align2, Color32, Painter, Pos2, Stroke};
use serde_json::{Value, json};
use wanderdelve_edit::catalog_quests::{QUESTS, quest_pay};
use wanderdelve_edit::json::text;
use wanderdelve_edit::review::HubReview;
use wanderdelve_edit::sketch::PinChange;
use wanderdelve_render::camera::Camera;

use super::{
    DRAG_PX, INK, LOOK_FROM_FT, PICKED, SHORT, arrow_tip, hub_name, listing, nearest, on_line, write,
};

use crate::editor::view::distance;
use crate::screens::edit::overlay::{details, take_away};
use crate::screens::edit::pick::Pointer;
use crate::screens::edit::places::ROUTE;
use crate::screens::edit::zones::{parse_levels, span};
use crate::screens::edit::{EditScreen, Seen};
use crate::screens::widgets;
use crate::theme;

/// A bend in the path: the hub its leg runs from, and which of the leg's bends it is.
type Bend = (String, usize);

/// What's held, from where on the screen it was pressed, and whether it's been dragged.
struct Hold {
    from: [f32; 2],
    moved: bool,
}

/// The tool's state: the hub or bend picked, and what of it is held, and the quests ticked to link.
#[derive(Default)]
pub(in crate::screens::edit) struct Pathing {
    pub(in crate::screens::edit) hub: Option<String>,
    bend: Option<Bend>,
    hold: Option<Hold>,
    ticked: BTreeSet<String>,
}

impl Pathing {
    pub(in crate::screens::edit) fn escape(&mut self) -> bool {
        self.ticked.clear();
        self.hold = None;
        let had = self.bend.take().is_some();
        self.hub.take().is_some() || had
    }

    fn pick_hub(&mut self, id: &str) {
        self.bend = None;
        if self.hub.as_deref() != Some(id) {
            self.ticked.clear();
        }
        self.hub = Some(id.to_string());
    }

    /// Lets go of the bend picked and whatever's held, which an undo may have changed.
    pub(super) fn let_go(&mut self) {
        self.bend = None;
        self.hold = None;
    }
}

/// What's done to the path from its list.
enum Act {
    Pick(String),
    /// Puts a hub after another, or first.
    After(String, Option<String>),
    Off(String),
}

/// A quest as it's listed to link: its id, its name with its level, and the hub it counts toward.
struct Listed {
    id: String,
    says: String,
    hub: String,
}

/// What a hub's quests come to against its goal.
fn against_goal(hub: &HubReview) -> String {
    let quests = widgets::count(hub.quests, "quest");
    match (hub.goal, hub.wanted) {
        (Some(goal), Some(wanted)) => format!("{} / {goal} XP, {} / {wanted} quests", hub.xp, hub.quests),
        (Some(goal), None) => format!("{} / {goal} XP, {quests}", hub.xp),
        _ => format!("{} XP, {quests}, no goal", hub.xp),
    }
}

impl EditScreen {
    /// The ids of the hubs on the zone's path, in order.
    fn path_hubs(&self) -> Vec<String> {
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return Vec::new();
        };
        let route = editing.routes().into_iter().find(|r| r.zone == *zone);
        route.map(|r| r.hubs).unwrap_or_default()
    }

    /// The windows: the path's hubs in order and those off it, and the hub or bend picked.
    pub(super) fn path_window(&mut self, ctx: &egui::Context) {
        let Some(view) = self.view_rect else { return };
        let (hubs, on) = (self.planning_hubs(), self.path_hubs());
        let picked = self.planning.path.hub.clone();
        let mut act = None;
        listing(ctx, "Adventure path", view, |ui| {
            let named = |id: &str| match hubs.iter().find(|h| h.id == id) {
                Some(h) => hub_name(h).to_string(),
                None => format!("{id}, outside the zone"),
            };
            if hubs.is_empty() {
                ui.label("No hubs in this zone yet: place some with the Places tool.");
            } else if on.is_empty() {
                ui.label("No path yet: drag from one hub to another, or add the first here.");
            }
            for (n, id) in on.iter().enumerate() {
                ui.horizontal(|ui| {
                    let row = format!("{}. {}", n + 1, named(id));
                    if ui.selectable_label(picked.as_ref() == Some(id), row).clicked() {
                        act = Some(Act::Pick(id.clone()));
                    }
                    if n > 0 && ui.small_button("Up").on_hover_text("Come to it sooner").clicked() {
                        act = Some(Act::After(id.clone(), n.checked_sub(2).map(|n| on[n].clone())));
                    }
                    if ui
                        .small_button("Off")
                        .on_hover_text("Take it off the path")
                        .clicked()
                    {
                        act = Some(Act::Off(id.clone()));
                    }
                });
            }
            let rest: Vec<_> = hubs.iter().filter(|h| !on.contains(&h.id)).collect();
            if !rest.is_empty() {
                ui.separator();
                ui.label(theme::muted("Not on the path"));
            }
            for hub in rest {
                ui.horizontal(|ui| {
                    let lit = picked.as_ref() == Some(&hub.id);
                    if ui.selectable_label(lit, hub_name(hub)).clicked() {
                        act = Some(Act::Pick(hub.id.clone()));
                    }
                    if ui
                        .small_button("Add")
                        .on_hover_text("Put it at the path's end")
                        .clicked()
                    {
                        act = Some(Act::After(hub.id.clone(), on.last().cloned()));
                    }
                });
            }
        });
        self.path_act(act, &hubs);
        if self.planning.path.bend.is_some() {
            details(ctx, "Path bend", view, |ui| {
                ui.strong("Picked bend");
                ui.label("Drag it to move it");
                if ui.button("Remove bend (Delete)").clicked() {
                    self.remove_bend();
                }
            });
        } else if let Some(hub) = hubs.iter().find(|h| Some(&h.id) == picked.as_ref()) {
            details(ctx, "Path hub", view, |ui| {
                ui.set_width(300.0);
                self.hub_goal(ui, hub);
                ui.separator();
                self.hub_quests(ui, hub);
            });
        }
    }

    fn path_act(&mut self, act: Option<Act>, hubs: &[HubReview]) {
        let (Some(act), Some(zone)) = (act, self.planning.zone.clone()) else {
            return;
        };
        let Some(editing) = &mut self.editing else { return };
        let done = match act {
            Act::Pick(id) => {
                self.planning.path.pick_hub(&id);
                if let Some(hub) = hubs.iter().find(|h| h.id == id) {
                    self.look_near(hub.at, LOOK_FROM_FT);
                }
                return;
            }
            Act::After(hub, after) => editing.route_after(&zone, &hub, after.as_deref()),
            Act::Off(hub) => editing.unroute(&zone, &hub),
        };
        self.planning.path.bend = None;
        self.keep(done);
    }

    /// A hub's levels and goal, and what its quests come to.
    fn hub_goal(&mut self, ui: &mut egui::Ui, hub: &HubReview) {
        ui.strong(hub_name(hub));
        let pin = self.editing.as_ref().and_then(|e| e.pin("hubs", &hub.id).ok());
        let number = |key: &str| {
            let value = pin.as_ref().and_then(|p| p.rest.get(key)).and_then(Value::as_f64);
            value.map(|v| v.to_string()).unwrap_or_default()
        };
        let mut change = PinChange::default();
        egui::Grid::new(("hub goal", &hub.id))
            .num_columns(2)
            .show(ui, |ui| {
                let id = |key: &str| egui::Id::unique(("hub goal", &hub.id, key));
                let now = hub.levels.map(span).unwrap_or_default();
                if let Some(typed) = self.zone_field(ui, id("levels"), "Levels", &now, "such as 3-7") {
                    match parse_levels(&typed) {
                        Ok(levels) => drop(change.fields.insert("levels".into(), json!(levels))),
                        Err(_) => self.problem = Some("levels are a number or two, such as 3-7".into()),
                    }
                }
                ui.end_row();
                for (key, label, hint) in [
                    ("goal", "Goal (levels)", "such as 1.5"),
                    ("reach", "Reach (ft)", "400"),
                ] {
                    if let Some(typed) = self.zone_field(ui, id(key), label, &number(key), hint) {
                        let typed = typed.trim();
                        // A reach is whole feet.
                        let value = match typed.parse::<f64>() {
                            _ if typed.is_empty() => Some(Value::Null),
                            Ok(v) if v.fract() == 0.0 && v >= 1.0 => Some(json!(v as u64)),
                            Ok(v) if v.is_finite() => Some(json!(v)),
                            _ => None,
                        };
                        match value {
                            Some(value) => drop(change.fields.insert(key.into(), value)),
                            None => self.problem = Some(format!("a hub's {key} is a number")),
                        }
                    }
                    ui.end_row();
                }
            });
        if change != PinChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_pin("hubs", &hub.id, &change);
            self.keep(done);
        }
        ui.label(against_goal(hub));
        if let Some(more) = hub.short() {
            let more = widgets::count(more, "more quest");
            ui.colored_label(SHORT, format!("Short of its goal: it wants about {more}"));
        }
    }

    /// The quests that count toward a hub's goal, and linking others to it.
    fn hub_quests(&mut self, ui: &mut egui::Ui, hub: &HubReview) {
        let Some(editing) = &self.editing else { return };
        let mut quests: Vec<(i64, Listed)> = editing
            .land_rows(QUESTS)
            .map(|(id, q)| {
                let level = q.get("level").and_then(Value::as_i64).unwrap_or(1);
                let name = Some(text(q, "name")).filter(|n| !n.is_empty()).unwrap_or(id);
                let xp = quest_pay(&Value::Object(q.clone())).xp;
                let listed = Listed {
                    id: id.to_string(),
                    says: format!("{level}  {name}, {xp} XP"),
                    hub: text(q, "hub").to_string(),
                };
                (level, listed)
            })
            .collect();
        quests.sort_by(|a, b| (a.0, &a.1.says).cmp(&(b.0, &b.1.says)));
        let (here, others): (Vec<_>, Vec<_>) =
            quests.into_iter().map(|(_, q)| q).partition(|q| q.hub == hub.id);
        let names: Vec<(String, String)> = editing
            .pins("hubs")
            .unwrap_or_default()
            .into_iter()
            .map(|h| (h.id, h.name))
            .collect();
        let mut unlink = None;
        ui.label(match here.is_empty() {
            true => "No quests count toward its goal yet",
            false => "Quests that count toward its goal",
        });
        for q in &here {
            ui.horizontal(|ui| {
                ui.label(&q.says);
                if ui.small_button("Unlink").clicked() {
                    unlink = Some(q.id.clone());
                }
            });
        }
        let ticked = &mut self.planning.path.ticked;
        ticked.retain(|id| others.iter().any(|q| q.id == *id));
        let (mut link, mut near) = (false, false);
        if !others.is_empty() {
            ui.separator();
            ui.label("Link others to it");
            egui::ScrollArea::vertical()
                .id_salt("link quests")
                .max_height(180.0)
                .show(ui, |ui| {
                    for q in &others {
                        let mut on = ticked.contains(&q.id);
                        let toward = names.iter().find(|(id, _)| *id == q.hub);
                        let says = match toward {
                            Some((_, name)) => format!("{}, at {name}", q.says),
                            None => q.says.clone(),
                        };
                        if ui.checkbox(&mut on, says).changed() {
                            if on {
                                ticked.insert(q.id.clone());
                            } else {
                                ticked.remove(&q.id);
                            }
                        }
                    }
                });
            ui.horizontal(|ui| {
                near = ui
                    .button("Tick those near")
                    .on_hover_text("Those whose givers are in its reach")
                    .clicked();
                let n = ticked.len();
                let button = egui::Button::new(format!("Link ticked ({n})"));
                link = ui.add_enabled(n > 0, button).clicked();
            });
        }
        let Some(editing) = &mut self.editing else { return };
        if near {
            match editing.quests_near_hub(&hub.id) {
                Ok(found) => self.planning.path.ticked.extend(found),
                Err(e) => self.problem = Some(e),
            }
        } else if let Some(id) = unlink {
            let done = editing.link_quests(&[id], None);
            self.keep(done);
        } else if link {
            let ids: Vec<String> = std::mem::take(&mut self.planning.path.ticked)
                .into_iter()
                .collect();
            let done = editing.link_quests(&ids, Some(&hub.id));
            self.keep(done);
        }
    }

    /// The bends of the path's leg from hub `from`.
    fn bends(&self, from: &str) -> Vec<[f64; 2]> {
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return Vec::new();
        };
        let legs = editing.route_legs(zone);
        let leg = legs.into_iter().find(|l| l.from == from);
        leg.map(|l| l.points[1..l.points.len() - 1].to_vec())
            .unwrap_or_default()
    }

    /// Changes the bends of the leg from hub `from`, within the change being made.
    fn bend(&mut self, from: &str, points: &[[f64; 2]]) -> bool {
        let (Some(editing), Some(zone)) = (&mut self.editing, &self.planning.zone) else {
            return false;
        };
        self.problem = editing.bend_route(zone, from, points).err();
        self.problem.is_none()
    }

    fn remove_bend(&mut self) {
        let Some((from, n)) = self.planning.path.bend.take() else {
            return;
        };
        let mut points = self.bends(&from);
        if n < points.len() {
            points.remove(n);
            if self.bend(&from, &points) {
                self.keep(Ok(()));
            }
        }
    }

    /// The tool's keys: Delete, Backspace or X takes the bend picked away.
    pub(in crate::screens::edit) fn path_keys(&mut self, ui: &egui::Ui) {
        if ui.input_mut(take_away) {
            self.remove_bend();
        }
    }

    /// Whether a press at `at` on the screen takes a hub, a bend or the path itself to drag.
    pub(in crate::screens::edit) fn path_grabs(&self, at: [f32; 2], view: &Seen) -> bool {
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return false;
        };
        let legs = editing.route_legs(zone);
        let bends = legs.iter().flat_map(|l| &l.points[1..l.points.len() - 1]);
        let hubs = self.planning_hubs();
        let hubs = hubs.iter().map(|h| ((), h.at));
        let held = bends.map(|&p| ((), p)).chain(hubs);
        nearest(held, at, view).is_some() || leg_under(&legs, at, view).is_some()
    }

    pub(super) fn path_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        let hubs = self.planning_hubs();
        let (Some(editing), Some(zone)) = (&self.editing, self.planning.zone.clone()) else {
            return;
        };
        // One an undo took away is let go.
        if let Some((from, n)) = &self.planning.path.bend
            && *n >= self.bends(from).len()
        {
            self.planning.path.bend = None;
            self.planning.path.hold = None;
        }
        let Some(at) = pointer.at.map(|p| [p.x, p.y]) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let hub = nearest(hubs.iter().map(|h| (h.id.clone(), h.at)), at, &view);
        if pointer.pressed {
            let legs = editing.route_legs(&zone);
            let bends = legs.iter().flat_map(|l| {
                let inner = &l.points[1..l.points.len() - 1];
                inner.iter().enumerate().map(|(n, &p)| ((l.from.clone(), n), p))
            });
            let bend = nearest(bends, at, &view);
            let on_leg = || leg_under(&legs, at, &view);
            let hold = Hold {
                from: at,
                moved: false,
            };
            match (hub.clone(), bend) {
                (Some((id, d)), bend) if bend.as_ref().is_none_or(|(_, b)| d <= *b) => {
                    let path = &mut self.planning.path;
                    path.pick_hub(&id);
                    path.hold = Some(hold);
                }
                (_, Some((bend, _))) => {
                    let path = &mut self.planning.path;
                    (path.hub, path.bend, path.hold) = (None, Some(bend), Some(hold));
                }
                _ => match (on_leg(), pointer.spot()) {
                    (Some((from, n)), Some(spot)) => {
                        let mut points = self.bends(&from);
                        points.insert(n, spot);
                        if self.bend(&from, &points) {
                            let path = &mut self.planning.path;
                            (path.hub, path.bend, path.hold) = (None, Some((from, n)), Some(hold));
                        }
                    }
                    _ => drop(self.planning.path.escape()),
                },
            }
            // A quick tap lets go in the same frame.
            if !pointer.released {
                return;
            }
        }
        let path = &mut self.planning.path;
        let Some(hold) = &mut path.hold else { return };
        hold.moved |= distance(hold.from, at) >= DRAG_PX;
        if pointer.released || !pointer.down {
            let moved = hold.moved;
            path.hold = None;
            let (picked, to) = (path.hub.clone(), hub);
            if path.bend.is_some() {
                self.keep(Ok(()));
            } else if let (true, Some(from), Some((to, _))) = (moved, picked, to)
                && from != to
            {
                self.connect(&zone, &from, &to);
            }
        } else if hold.moved
            && let (Some((from, n)), Some(spot)) = (path.bend.clone(), pointer.spot())
        {
            let mut points = self.bends(&from);
            if let Some(p) = points.get_mut(n) {
                *p = spot;
                self.bend(&from, &points);
            }
        }
    }

    /// Puts hub `to` right after `from` on the zone's path, starting it with the two where there's
    /// none.
    fn connect(&mut self, zone: &str, from: &str, to: &str) {
        let on = self.path_hubs();
        let Some(editing) = &mut self.editing else { return };
        let done = if on.is_empty() {
            editing.reroute(zone, &[from.to_string(), to.to_string()])
        } else if on.iter().any(|h| h == from) {
            editing.route_after(zone, to, Some(from))
        } else {
            Err("drag from a hub that's on the path, or add this one to it first".into())
        };
        self.keep(done);
    }

    pub(super) fn draw_path(
        &self,
        painter: &Painter,
        view: &Seen,
        hubs: &[HubReview],
        pointer: Option<Pos2>,
    ) {
        let Some(zone) = &self.planning.zone else { return };
        let path = &self.planning.path;
        for leg in view.editing.route_legs(zone) {
            view.line(painter, &leg.points, false, Stroke::new(3.0, ROUTE));
            for pair in leg.points.windows(2) {
                arrowhead(painter, view, pair[0], pair[1], ROUTE);
            }
            for (n, &p) in leg.points[1..leg.points.len() - 1].iter().enumerate() {
                if let Some(at) = view.spot(p) {
                    let held = path.bend.as_ref() == Some(&(leg.from.clone(), n));
                    let fill = if held { PICKED } else { ROUTE };
                    painter.circle(at, 5.0, fill, Stroke::new(1.5, Color32::BLACK));
                }
            }
        }
        let on = self.path_hubs();
        for hub in hubs {
            let Some(at) = view.spot(hub.at) else { continue };
            let picked = path.hub.as_ref() == Some(&hub.id);
            let short = hub.short().is_some() || hub.levels.is_none();
            let fill = if short { SHORT } else { INK };
            painter.circle(at, 7.0, fill, Stroke::new(1.5, Color32::BLACK));
            if picked {
                painter.circle_stroke(at, 12.0, Stroke::new(2.5, PICKED));
            }
            let place = on.iter().position(|h| *h == hub.id);
            let place = place.map(|n| format!("{}. ", n + 1)).unwrap_or_default();
            let levels = match hub.levels {
                Some(l) => format!("levels {}", span(l)),
                None => "no levels".into(),
            };
            let named = format!("{place}{}, {levels}", hub_name(hub));
            let below = |y: f32| at + egui::vec2(0.0, y);
            write(painter, below(12.0), Align2::CENTER_TOP, &named, 15.0, INK);
            write(
                painter,
                below(30.0),
                Align2::CENTER_TOP,
                &against_goal(hub),
                13.0,
                fill,
            );
        }
        // What's dragged from a hub goes to the pointer.
        let dragged = path.hold.as_ref().is_some_and(|h| h.moved) && path.bend.is_none();
        let from = hubs.iter().find(|h| Some(&h.id) == path.hub.as_ref());
        if let (true, Some(hub), Some(_)) = (dragged, from, pointer) {
            view.to_pointer(painter, &[hub.at], pointer);
        }
    }
}

/// The leg of `legs` under `pointer` on the screen, by the hub it runs from, and which of its bends
/// one added there would be.
fn leg_under(legs: &[wanderdelve_edit::sketch::Leg], pointer: [f32; 2], view: &Seen) -> Option<Bend> {
    let on = legs.iter().filter_map(|leg| {
        let (far, n) = on_line(&leg.points, pointer, view)?;
        Some((far, (leg.from.clone(), n)))
    });
    on.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, bend)| bend)
}

/// An arrowhead halfway from `a` to `b`, the way it runs.
fn arrowhead(painter: &Painter, view: &Seen, a: [f64; 2], b: [f64; 2], colour: Color32) {
    let (Some(a), Some(b)) = (view.spot(a), view.spot(b)) else {
        return;
    };
    if a.distance(b) > 24.0 {
        let (at, way) = (a + (b - a) * 0.5, (b - a).normalized());
        arrow_tip(painter, at + way * 6.0, way, 12.0, colour);
    }
}

#[cfg(test)]
mod tests;
