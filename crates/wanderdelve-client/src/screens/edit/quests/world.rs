//! Pick quest targets and place pool spots and map outlines in the Land view.
use super::{EditScreen, Editing, Obj, Picks, QUESTS, Questing, Tool, Value, form, json, text};
use crate::editor::{markers, picked::Picked, polygon::Polygon, view::View};
use crate::screens::edit::{Seen, pick::Pointer};
use wanderdelve_render::camera::Camera;

pub(super) enum Pick {
    Target(&'static str, Option<String>),
    Spot(String, Option<usize>),
    Outline(String, Polygon),
    /// A new area, for what's at this JSON pointer in the quest.
    Area(String, Polygon),
}

impl Questing {
    /// The outline being drawn, while one is.
    pub(in crate::screens::edit) fn drawing(&self) -> Option<&Polygon> {
        match &self.pick {
            Some(Pick::Outline(_, polygon) | Pick::Area(_, polygon)) => Some(polygon),
            _ => None,
        }
    }

    pub(super) fn giver_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Pick in view");
            for (label, k) in [
                ("Giver", "giver"),
                ("Object giver", "giverObject"),
                ("Turn-in NPC", "turnIn"),
                ("Turn-in object", "turnInObject"),
            ] {
                if ui.small_button(label).clicked() {
                    self.pick = Some(Pick::Target(k, None));
                }
            }
        });
    }
    /// What to do while a new area's drawn, and keeping it.
    pub(super) fn draw_area(&mut self, ui: &mut egui::Ui, e: &mut Editing) {
        let Some(Pick::Area(at, poly)) = &mut self.pick else {
            return;
        };
        ui.label("Click its corners on the ground. Drag a corner to move it.");
        if let Some(err) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, err);
        }
        let (mut keep, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            let ready = poly.ring().is_some();
            keep = ui.add_enabled(ready, egui::Button::new("Keep area")).clicked();
            let any = !poly.is_empty();
            if ui.add_enabled(any, egui::Button::new("Undo point")).clicked() {
                poly.take_last();
            }
            cancel = ui.button("Cancel").clicked();
        });
        if keep && let Some(ring) = poly.ring() {
            let at = at.clone();
            match keep_area(e, &self.selected, &at, &ring) {
                Ok(()) => self.refresh(),
                Err(err) => self.error = Some(err),
            }
        }
        if cancel {
            self.pick = None;
            self.error = None;
        }
    }

    pub(super) fn map_fields(&mut self, ui: &mut egui::Ui, id: &str, o: &mut Obj, p: &Picks) {
        for k in ["talk", "use"] {
            if o.contains_key(k) && ui.button("Pick in view").clicked() {
                self.pick = Some(Pick::Target(k, Some(id.into())));
            }
        }
        let mut entries = o
            .get("mapAreas")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut changed = false;
        let mut remove = None;
        for (n, entry) in entries.iter().enumerate() {
            let label = entry.as_str().unwrap_or("Drawn outline");
            let named = p.areas.iter().find(|(id, _)| id == label);
            let label = named.map_or(label, |(_, name)| name);
            ui.horizontal(|ui| {
                ui.label(label);
                if ui.small_button("Remove from map").clicked() {
                    remove = Some(n);
                }
            });
        }
        if let Some(i) = remove {
            entries.remove(i);
            changed = true;
        }
        egui::ComboBox::from_label("On the map")
            .selected_text("Add area or pool")
            .show_ui(ui, |ui| {
                for (k, label) in p.areas.iter().cloned().chain(
                    p.pools
                        .iter()
                        .map(|(k, n)| (format!("pool:{k}"), format!("Pool {n}"))),
                ) {
                    if !entries.contains(&json!(k)) && ui.selectable_label(false, label).clicked() {
                        entries.push(json!(k));
                        changed = true;
                    }
                }
            });
        if let Some(Pick::Outline(oid, poly)) = &mut self.pick
            && oid == id
        {
            if ui.button("Undo point").clicked() {
                poly.take_last();
            }
            if let Some(ring) = poly.ring()
                && ui.button("Keep outline").clicked()
            {
                entries.push(json!(ring));
                changed = true;
                self.pick = None;
            }
        } else if ui.button("Draw outline").clicked() {
            self.pick = Some(Pick::Outline(id.into(), Polygon::default()));
        }
        if changed {
            form::set_key(o, "mapAreas", Value::Array(entries));
        }
    }

    pub(super) fn pools(&mut self, ui: &mut egui::Ui, key: egui::Id, q: &mut Obj, p: &Picks) {
        let mut pools = q
            .get("objectPools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut remove = None;
        for (i, pool) in pools.iter_mut().enumerate() {
            let Some(row) = pool.as_object_mut() else { continue };
            ui.push_id(i, |ui| {
                form::draw(
                    ui,
                    key.with(i),
                    &[
                        form::text("id").label("Pool id"),
                        form::select("type", p.types.clone()),
                        form::whole("show").min(1.),
                    ],
                    row,
                );
                let id = row
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let mut gone = None;
                if let Some(spots) = row.get_mut("spots").and_then(Value::as_array_mut) {
                    for (j, spot) in spots.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("Spot {}", spot["at"]));
                            if ui.small_button("Move").clicked() {
                                self.pick = Some(Pick::Spot(id.to_owned(), Some(j)));
                            }
                            if ui.small_button("Remove spot").clicked() {
                                gone = Some(j);
                            }
                        });
                        if let Some(s) = spot.as_object_mut() {
                            form::draw(
                                ui,
                                key.with((i, j)),
                                &[form::number("y").label("Height"), form::number("scale").min(0.01)],
                                s,
                            );
                            faces(ui, s);
                        }
                    }
                    if let Some(j) = gone {
                        spots.remove(j);
                        self.pick = None;
                    }
                }
                if ui.button("Place spots").clicked() {
                    self.pick = Some(Pick::Spot(id.to_owned(), None));
                }
                if ui.button("Remove pool").clicked() {
                    remove = Some(i);
                }
                ui.separator();
            });
        }
        if let Some(i) = remove {
            pools.remove(i);
            self.pick = None;
        }
        if ui.button("Add pool").clicked() {
            let id = (1..)
                .map(|i| format!("p{i}"))
                .find(|k| !pools.iter().any(|r| text(r, "id") == k))
                .unwrap();
            pools.push(json!({"id":id,"spots":[]}));
        }
        if !pools.is_empty() || remove.is_some() {
            form::set_key(q, "objectPools", Value::Array(pools));
        }
    }
}

/// Adds an area round `ring` and names it at `at` in quest `id`, as one step.
fn keep_area(e: &mut Editing, id: &str, at: &str, ring: &[[f64; 2]]) -> Result<(), String> {
    let quest = e.land_rows(QUESTS).find(|(k, _)| *k == id);
    let mut quest = json!(quest.ok_or("that quest's gone")?.1);
    let (parent, key) = at.rsplit_once('/').ok_or("there's nowhere to put it")?;
    let holder = quest.pointer_mut(parent).and_then(Value::as_object_mut);
    let holder = holder.ok_or("what it was for is gone")?;
    let area = e.add_area(ring, None)?;
    holder.insert(key.into(), json!(area.id));
    let done = e.edit_quest(id, quest.as_object().cloned());
    e.end_stroke();
    done
}

impl EditScreen {
    pub(in crate::screens::edit) fn quest_input(&mut self, camera: &Camera, rect: egui::Rect, ptr: &Pointer) {
        if self.brush.tool != Tool::Quest || self.busy() {
            return;
        }
        let Some(e) = self.editing.as_ref() else { return };
        let Some(pos) = ptr.at else { return };
        let screen = [pos.x, pos.y];
        let ground = ptr.spot();
        let view = Seen::of(camera, rect, e);
        if let Some(Pick::Outline(_, poly) | Pick::Area(_, poly)) = &mut self.questing.pick {
            ptr.lay(poly, &view);
            return;
        }
        if !ptr.pressed {
            return;
        }
        let id = self.questing.selected.clone();
        let Some(mut q) = e
            .land_rows(QUESTS)
            .find(|(k, _)| *k == id)
            .map(|(_, r)| r.clone())
        else {
            return;
        };
        let mut again = false;
        match self.questing.pick.as_ref() {
            Some(Pick::Spot(pool, n)) => {
                let Some(at) = ground else { return };
                let Some(row) = q
                    .get_mut("objectPools")
                    .and_then(Value::as_array_mut)
                    .and_then(|a| a.iter_mut().find(|r| text(r, "id") == pool))
                else {
                    return;
                };
                if row.get("spots").is_none() {
                    row["spots"] = json!([]);
                }
                let Some(spots) = row["spots"].as_array_mut() else {
                    return;
                };
                if let Some(n) = n {
                    let Some(spot) = spots.get_mut(*n) else { return };
                    spot["at"] = json!(at);
                } else {
                    spots.push(json!({"at":at,"scale":1}));
                    again = true;
                }
            }
            Some(Pick::Target(key, oid)) => {
                let key = *key;
                let row = if let Some(oid) = oid {
                    let Some(obj) = q
                        .get_mut("objectives")
                        .and_then(Value::as_array_mut)
                        .and_then(|a| a.iter_mut().find(|r| text(r, "id") == oid))
                        .and_then(Value::as_object_mut)
                    else {
                        return;
                    };
                    if !obj.contains_key(key) {
                        return;
                    }
                    obj
                } else {
                    &mut q
                };
                let value = if matches!(key, "talk" | "giver" | "turnIn") {
                    let Some((npc, _)) = markers::under(&self.unit_markers(), screen, &view) else {
                        return;
                    };
                    if !e.unit(&npc).is_some_and(|u| u.is_npc()) {
                        return;
                    }
                    npc
                } else {
                    let Some(Picked::Object(obj)) = self.thing_under(camera, rect, pos, ptr.ground) else {
                        return;
                    };
                    match self.editing.as_mut().unwrap().quest_object_id(&obj) {
                        Ok(id) => id,
                        Err(err) => {
                            self.questing.error = Some(err);
                            return;
                        }
                    }
                };
                if key.starts_with("giver") {
                    row.remove("giver");
                    row.remove("giverObject");
                    row.remove("startItem");
                }
                if key.starts_with("turnIn") {
                    row.remove("turnIn");
                    row.remove("turnInObject");
                }
                row.insert(key.into(), json!(value));
            }
            _ => return,
        }
        let e = self.editing.as_mut().unwrap();
        self.questing.error = e.edit_quest(&id, Some(q)).err();
        e.end_stroke();
        if !again {
            self.questing.pick = None;
            self.questing.refs = None;
        }
    }

    pub(in crate::screens::edit) fn draw_quest(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        if self.brush.tool != Tool::Quest {
            return;
        }
        let Some(e) = self.editing.as_ref() else { return };
        let view = Seen::of(camera, rect, e);
        let color = egui::Color32::GOLD;
        if let Some(Pick::Outline(_, poly) | Pick::Area(_, poly)) = &self.questing.pick {
            poly.draw(painter, &view, pointer, color);
        }
        let Some((_, q)) = e.land_rows(QUESTS).find(|(k, _)| *k == self.questing.selected) else {
            return;
        };
        for pool in q
            .get("objectPools")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            for spot in pool["spots"].as_array().into_iter().flatten() {
                let Ok(at) = serde_json::from_value::<[f64; 2]>(spot["at"].clone()) else {
                    continue;
                };
                if let Some([x, y]) = view.screen(at, spot["y"].as_f64().unwrap_or_else(|| view.ground(at))) {
                    painter.circle_stroke(egui::pos2(x, y), 7., (2., color));
                    painter.text(
                        egui::pos2(x, y),
                        egui::Align2::LEFT_BOTTOM,
                        text(pool, "id"),
                        egui::FontId::default(),
                        color,
                    );
                }
            }
        }
        for o in q
            .get("objectives")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            for area in o["mapAreas"].as_array().into_iter().flatten() {
                let points = match area.as_str() {
                    Some(id) => e.area(id).ok().map(|a| a.points),
                    None => serde_json::from_value(area.clone()).ok(),
                };
                if let Some(points) = points {
                    let mut poly = Polygon::default();
                    poly.points = points;
                    poly.draw(painter, &view, None, color);
                }
            }
        }
    }
}

/// A spawn spot's facing, kept in radians counterclockwise from above, shown and taken in degrees
/// clockwise, as every other facing is.
pub(super) fn faces(ui: &mut egui::Ui, spot: &mut serde_json::Map<String, Value>) {
    ui.horizontal(|ui| {
        let label = ui
            .label("Faces")
            .on_hover_text("The way what's spawned faces, clockwise from above; 0 is south");
        let yaw = spot.get("yaw").and_then(Value::as_f64).unwrap_or(0.);
        let mut deg = crate::editor::placing::facing_shown(yaw);
        let drag = egui::DragValue::new(&mut deg).max_decimals(0).suffix("°");
        if ui.add(drag).labelled_by(label.id).changed() {
            let yaw = if deg == 0. { 0. } else { -deg.to_radians() };
            spot.insert("yaw".into(), Value::from(yaw));
        }
    });
}
