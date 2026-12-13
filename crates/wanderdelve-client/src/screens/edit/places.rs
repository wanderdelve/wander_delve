//! The Places tool: the Land's hubs, dungeons and camps as markers over the view, and its zones'
//! routes from hub to hub. A click on the ground places one of the kind chosen, a click on one
//! picks it to name, sort, level, show on the map or take away, and dragging one moves it. A hub
//! picked joins or leaves its zone's route.

use egui::{Key, Modifiers};
use serde_json::{Map, Value, json};
use wanderdelve_edit::outlines::inside;
use wanderdelve_edit::sketch::{PINS, Pin, PinChange, pin_kind};
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::{Act, Marker, Markers};
use crate::editor::view::View;

const ROUTE: egui::Color32 = egui::Color32::from_rgb(120, 200, 255);

/// A kind's colour on the view.
fn colour_of(kind: &str) -> egui::Color32 {
    match kind {
        "hubs" => egui::Color32::from_rgb(255, 210, 90),
        "dungeons" => egui::Color32::from_rgb(210, 120, 255),
        _ => egui::Color32::from_rgb(140, 220, 140),
    }
}

/// One of a kind, as a word.
fn one(kind: &str) -> &str {
    kind.trim_end_matches('s')
}

/// The Places tool's state: the kind placed and its sort, and the markers' clicks.
pub(super) struct Placing {
    kind: &'static str,
    sort: Option<String>,
    pub(super) markers: Markers,
}

impl Default for Placing {
    fn default() -> Placing {
        Placing {
            kind: "hubs",
            sort: None,
            markers: Markers::default(),
        }
    }
}

/// The kind and id a marker's id holds.
fn split(id: &str) -> (&str, &str) {
    id.split_once('/').unwrap_or(("hubs", id))
}

impl EditScreen {
    /// Every hub, dungeon and camp as a marker, its id `<kind>/<id>`.
    fn place_markers(&self) -> Vec<Marker> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        PINS.iter()
            .flat_map(|k| {
                editing
                    .pins(k.kind)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| Marker {
                        id: format!("{}/{}", k.kind, p.id),
                        name: p.name,
                        at: p.at,
                        yaw: None,
                    })
            })
            .collect()
    }

    /// The pin picked, and its kind.
    fn place_picked(&self) -> Option<(&'static str, Pin)> {
        let id = self.placing.markers.picked.as_ref()?;
        let (kind, id) = split(id);
        let kind = pin_kind(kind).ok()?.kind;
        Some((kind, self.editing.as_ref()?.pin(kind, id).ok()?))
    }

    /// The tool's row: the kind a click places, and its sort.
    pub(super) fn place_tools(&mut self, ui: &mut egui::Ui) {
        let was = self.placing.kind;
        egui::ComboBox::from_label("Kind")
            .selected_text(self.placing.kind)
            .show_ui(ui, |ui| {
                for k in PINS {
                    ui.selectable_value(&mut self.placing.kind, k.kind, k.kind);
                }
            });
        if self.placing.kind != was {
            self.placing.sort = None;
        }
        if let Some((field, sorts)) = pin_kind(self.placing.kind).ok().and_then(|k| k.sort) {
            let sort = self.placing.sort.get_or_insert_with(|| sorts[0].to_string());
            egui::ComboBox::from_label(format!("Its {field}"))
                .selected_text(sort.as_str())
                .show_ui(ui, |ui| {
                    for s in sorts {
                        ui.selectable_value(sort, s.to_string(), *s);
                    }
                });
        }
        let n = self.place_markers().len();
        ui.label(match n {
            0 => "No places yet".to_string(),
            1 => "1 place".to_string(),
            n => format!("{n} places"),
        });
    }

    /// The window the place picked shows in, by the view's right edge.
    pub(super) fn place_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Place {
            return;
        }
        let (Some((kind, pin)), Some(view)) = (self.place_picked(), self.view_rect) else {
            return;
        };
        egui::Window::new("Place")
            .title_bar(false)
            .resizable(false)
            .constrain_to(view)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(view.right_top() + egui::vec2(-12.0, 12.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(view.height() - 60.0)
                    .show(ui, |ui| self.place_details(ui, kind, &pin));
            });
    }

    fn place_details(&mut self, ui: &mut egui::Ui, kind: &'static str, pin: &Pin) {
        ui.strong(format!("Picked {}", one(kind)));
        let mut change = PinChange::default();
        let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_string();
        egui::Grid::new("place fields").num_columns(2).show(ui, |ui| {
            if let Some(name) =
                self.zone_field(ui, egui::Id::unique(("place", "name")), "Name", &pin.name, "")
            {
                change.name = Some(name.trim().to_string());
            }
            ui.end_row();
            if let Some((field, sorts)) = pin_kind(kind).ok().and_then(|k| k.sort) {
                let now = text(pin.rest.get(field));
                let mut sort = now.clone();
                let label = ui.label(format!("Its {field}"));
                let list = egui::ComboBox::from_id_salt(("place sort", field))
                    .selected_text(&sort)
                    .show_ui(ui, |ui| {
                        for s in sorts {
                            ui.selectable_value(&mut sort, s.to_string(), *s);
                        }
                    });
                list.response.labelled_by(label.id);
                if sort != now {
                    change.fields.insert(field.into(), json!(sort));
                }
                ui.end_row();
            }
            if kind != "camps" {
                let now = match pin
                    .rest
                    .get("levels")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).collect::<Vec<_>>())
                {
                    Some(l) if l.len() == 2 && l[0] == l[1] => l[0].to_string(),
                    Some(l) if l.len() == 2 => format!("{}-{}", l[0], l[1]),
                    _ => String::new(),
                };
                if let Some(typed) =
                    self.zone_field(ui, egui::Id::unique(("place", "levels")), "Levels", &now, "")
                {
                    match super::zones::parse_levels(&typed) {
                        Ok(Some(l)) => {
                            change.fields.insert("levels".into(), json!(l));
                        }
                        Ok(None) => {
                            change.fields.insert("levels".into(), Value::Null);
                        }
                        Err(_) => self.problem = Some("levels are a number or two, such as 3-7".into()),
                    }
                }
                ui.end_row();
            }
            let words = match kind {
                "dungeons" => Some(("about", "About")),
                "camps" => Some(("theme", "Theme")),
                _ => None,
            };
            if let Some((field, label)) = words {
                let now = text(pin.rest.get(field));
                if let Some(typed) = self.zone_field(ui, egui::Id::unique(("place", field)), label, &now, "")
                {
                    let typed = typed.trim().to_string();
                    let value = if typed.is_empty() {
                        Value::Null
                    } else {
                        json!(typed)
                    };
                    change.fields.insert(field.into(), value);
                }
                ui.end_row();
            }
        });
        let Some(editing) = &self.editing else {
            return;
        };
        let mut shown = editing.pin_shown(kind, pin);
        if ui.checkbox(&mut shown, "Shows on the player's map").changed() {
            change.shown = Some(shown);
        }
        if change != PinChange::default()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_pin(kind, &pin.id, &change).map(drop);
            self.finish_place(done);
        }
        if kind == "hubs" {
            self.hub_route(ui, pin);
        }
        ui.separator();
        if ui.button("Remove").clicked() {
            self.remove_place(kind, &pin.id);
        }
    }

    /// A hub picked's zone's route, and joining or leaving it.
    fn hub_route(&mut self, ui: &mut egui::Ui, pin: &Pin) {
        let Some(editing) = &self.editing else {
            return;
        };
        let Some(zone) = editing.zones().into_iter().find(|z| inside(&z.points, pin.at)) else {
            ui.label(crate::theme::muted("In no zone, so on no route"));
            return;
        };
        let route = editing.routes().into_iter().find(|r| r.zone == zone.id);
        let hubs = route.as_ref().map(|r| r.hubs.clone()).unwrap_or_default();
        let legs = route.as_ref().map(|r| r.legs.clone()).unwrap_or_default();
        let names: Vec<String> = hubs
            .iter()
            .map(|h| {
                editing
                    .pin("hubs", h)
                    .ok()
                    .map(|p| if p.name.is_empty() { h.clone() } else { p.name })
                    .unwrap_or_else(|| h.clone())
            })
            .collect();
        ui.separator();
        let zone_name = if zone.name.is_empty() {
            "its zone"
        } else {
            zone.name.as_str()
        };
        ui.label(match names.is_empty() {
            true => format!("{zone_name} has no route"),
            false => format!("{zone_name}'s route: {}", names.join(" › ")),
        });
        let on = hubs.contains(&pin.id);
        let (text, hubs) = if on {
            (
                "Take it off the route",
                hubs.iter().filter(|h| **h != pin.id).cloned().collect::<Vec<_>>(),
            )
        } else {
            (
                "Add it to the route's end",
                hubs.iter().cloned().chain([pin.id.clone()]).collect(),
            )
        };
        if ui.button(text).clicked()
            && let Some(editing) = &mut self.editing
        {
            // Only the legs between hubs that still follow each other stay.
            let legs: Vec<_> = legs
                .into_iter()
                .filter(|l| hubs.windows(2).any(|w| w[0] == l.from && w[1] == l.to))
                .collect();
            let done = if hubs.is_empty() {
                editing.remove_route(&zone.id)
            } else {
                editing.set_route(&zone.id, &hubs, &legs).map(drop)
            };
            self.finish_place(done);
        }
    }

    fn remove_place(&mut self, kind: &str, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.remove_pins(kind, &[id.to_string()]);
        if done.is_ok() {
            self.placing.markers.picked = None;
        }
        self.finish_place(done);
    }

    /// Ends a change made, or says why it wasn't.
    fn finish_place(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => {
                if let Some(editing) = &mut self.editing {
                    editing.end_stroke();
                }
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The tool's keys: Delete, Backspace or X takes the place picked away.
    pub(super) fn place_keys(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let gone = ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            key(Key::Delete) | key(Key::Backspace) | key(Key::X)
        });
        if gone && let Some((kind, pin)) = self.place_picked() {
            self.remove_place(kind, &pin.id);
        }
    }

    /// The tool's presses and drags over the view.
    pub(super) fn place_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
        hovered: bool,
    ) {
        if self.brush.tool != Tool::Place || self.busy() {
            return;
        }
        let (Some(at), Some(editing)) = (pointer.at, self.editing.as_ref()) else {
            return;
        };
        let markers = self.place_markers();
        if self
            .placing
            .markers
            .picked
            .as_ref()
            .is_some_and(|id| !markers.iter().any(|m| &m.id == id))
        {
            self.placing.markers.picked = None;
        }
        let ground = pointer.ground.map(|g| [f64::from(g.x), f64::from(g.z)]);
        let p = [at.x, at.y];
        let act = {
            let view = Seen {
                camera,
                rect,
                editing,
            };
            if pointer.pressed && hovered {
                self.placing.markers.press(&markers, p, ground, &view)
            } else if pointer.down && self.placing.markers.holding() {
                self.placing.markers.drag(&markers, p, ground)
            } else if pointer.released {
                self.placing.markers.release()
            } else {
                None
            }
        };
        let Some(act) = act else {
            return;
        };
        let editing = self.editing.as_mut().expect("open");
        let done = match act {
            Act::Add(at) => {
                let kind = self.placing.kind;
                let mut fields = Map::new();
                if let (Some((field, _)), Some(sort)) =
                    (pin_kind(kind).ok().and_then(|k| k.sort), &self.placing.sort)
                {
                    fields.insert(field.into(), json!(sort));
                }
                editing.add_pin(kind, "", at, &fields).map(|p| {
                    self.placing.markers.picked = Some(format!("{kind}/{}", p.id));
                    editing.end_stroke();
                })
            }
            Act::Move(id, to) => {
                let (kind, id) = split(&id);
                let change = PinChange {
                    at: Some(to),
                    ..PinChange::default()
                };
                editing.change_pin(kind, id, &change).map(drop)
            }
            Act::Face(..) => Ok(()),
            Act::Done => {
                editing.end_stroke();
                Ok(())
            }
        };
        match done {
            Ok(()) => self.problem = None,
            Err(e) => self.problem = Some(e),
        }
    }

    /// The places over the view, each a ring with its name, those the map leaves out hollow, and
    /// the zones' routes.
    pub(super) fn draw_places(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        if self.brush.tool != Tool::Place {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let shown = |p: [f64; 2]| view.screen(p, view.ground(p)).map(|s| egui::pos2(s[0], s[1]));
        let hubs = editing.pins("hubs").unwrap_or_default();
        for route in editing.routes() {
            let mut points = Vec::new();
            for (k, h) in route.hubs.iter().enumerate() {
                if let Some(hub) = hubs.iter().find(|p| &p.id == h) {
                    if k > 0
                        && let Some(leg) = route
                            .legs
                            .iter()
                            .find(|l| l.to == *h && l.from == route.hubs[k - 1])
                    {
                        points.extend(leg.points.iter().copied());
                    }
                    points.push(hub.at);
                }
            }
            for w in points.windows(2) {
                if let (Some(a), Some(b)) = (shown(w[0]), shown(w[1])) {
                    painter.line_segment([a, b], egui::Stroke::new(2.5, ROUTE));
                }
            }
        }
        let picked = self.placing.markers.picked.as_deref();
        for k in PINS {
            for p in editing.pins(k.kind).unwrap_or_default() {
                let Some(at) = shown(p.at) else { continue };
                let id = format!("{}/{}", k.kind, p.id);
                let colour = if Some(id.as_str()) == picked {
                    egui::Color32::WHITE
                } else {
                    colour_of(k.kind)
                };
                painter.circle_stroke(at, 8.0, egui::Stroke::new(2.0, colour));
                if editing.pin_shown(k.kind, &p) {
                    painter.circle_filled(at, 4.0, colour);
                }
                let name = if p.name.is_empty() {
                    one(k.kind).to_string()
                } else {
                    p.name.clone()
                };
                painter.text(
                    at + egui::vec2(0.0, -12.0),
                    egui::Align2::CENTER_BOTTOM,
                    name,
                    egui::FontId::proportional(13.0),
                    colour,
                );
            }
        }
    }
}
