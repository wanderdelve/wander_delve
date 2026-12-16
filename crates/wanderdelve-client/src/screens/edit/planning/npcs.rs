//! The NPC plans tool: who a zone has and who it still needs, with the hub each belongs to, what
//! they're like and how they talk. One planned is placed with the Mobs and NPCs tool, as the next
//! NPC put down.

use std::sync::Arc;

use egui::{Align2, Color32, Painter, Pos2, Stroke};
use serde_json::{Value, json};
use wanderdelve_edit::questing::NpcPlan;
use wanderdelve_render::camera::Camera;

use super::{Fields, GRAB_PX, INK, Kept, MARK_PX, NoteBox, PICKED, dashed, fanned, hub_name, listing, write};
use crate::editor::brush::Tool;
use crate::screens::edit::overlay::details;
use crate::screens::edit::pick::Pointer;
use crate::screens::edit::{EditScreen, Seen};
use crate::theme;

const NPC: Color32 = Color32::from_rgb(110, 180, 255);

const NAME: NoteBox = NoteBox::new("name", "Name", "", 1);
const LIKE: [NoteBox; 3] = [
    NoteBox {
        words: true,
        ..NoteBox::new("traits", "Traits", "what they're like, with commas between", 1)
    },
    NoteBox::new("voice", "Voice", "how they talk", 2),
    NoteBox::new("notes", "Notes", "anything else", 3),
];

/// The tool's state: the zone's NPCs, the one picked, and the next one's name.
#[derive(Default)]
pub(in crate::screens::edit) struct Casting {
    all: Kept<Vec<NpcPlan>>,
    picked: Option<String>,
    name: String,
}

impl Casting {
    pub(in crate::screens::edit) fn escape(&mut self) -> bool {
        self.picked.take().is_some()
    }

    pub(super) fn draw(&self, painter: &Painter, view: &Seen, all: &[NpcPlan], pointer: Option<Pos2>) {
        let marks = marks(all, view);
        let over = pointer.and_then(|p| nearest_mark(&marks, p));
        for (npc, at) in &marks {
            if npc.placed {
                painter.circle(*at, 5.0, NPC, Stroke::new(1.5, Color32::BLACK));
            } else {
                painter.circle_filled(*at, MARK_PX, Color32::from_black_alpha(190));
                dashed(painter, *at, MARK_PX, Stroke::new(2.5, NPC));
                let letter: String = npc.name.chars().take(1).flat_map(char::to_uppercase).collect();
                write(painter, *at, Align2::CENTER_CENTER, &letter, 12.0, INK);
            }
            let picked = self.picked.as_ref() == Some(&npc.id);
            if picked {
                painter.circle_stroke(*at, MARK_PX + 4.0, Stroke::new(2.0, PICKED));
            }
            if picked || over == Some(npc.id.as_str()) {
                let above = *at - egui::vec2(0.0, MARK_PX + 5.0);
                write(painter, above, Align2::CENTER_BOTTOM, &npc.name, 14.0, INK);
            }
        }
    }
}

/// Where each NPC that has somewhere to be shows: where it stands, or if it's only planned, over
/// its hub.
fn marks<'a>(all: &'a [NpcPlan], view: &Seen) -> Vec<(&'a NpcPlan, Pos2)> {
    let planned = all.iter().filter(|n| !n.placed);
    let mut out = fanned(planned.filter_map(|n| Some((n, n.at?))), view);
    let placed = all.iter().filter(|n| n.placed);
    out.extend(placed.filter_map(|n| Some((n, view.spot(n.at?)?))));
    out
}

fn nearest_mark<'a>(marks: &[(&'a NpcPlan, Pos2)], pointer: Pos2) -> Option<&'a str> {
    let near = marks.iter().map(|(n, at)| (at.distance(pointer), n.id.as_str()));
    let near = near.filter(|(d, _)| *d <= GRAB_PX);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

impl EditScreen {
    /// The zone's NPCs, planned and placed.
    pub(super) fn npc_plans(&mut self) -> Arc<Vec<NpcPlan>> {
        let (Some(editing), Some(zone)) = (&mut self.editing, &self.planning.zone) else {
            return Arc::default();
        };
        let edits = editing.edits();
        let read = || editing.npc_plans(zone);
        self.planning.npcs.all.get(edits, zone, read)
    }

    /// The windows: who's planned and who's placed, and the one picked.
    pub(super) fn cast_window(&mut self, ctx: &egui::Context) {
        let (Some(view), Some(zone)) = (self.view_rect, self.planning.zone.clone()) else {
            return;
        };
        let (all, hubs) = (self.npc_plans(), self.planning_hubs());
        let state = &mut self.planning.npcs;
        // One an undo took away is let go.
        if state
            .picked
            .as_ref()
            .is_some_and(|p| all.iter().all(|n| n.id != *p))
        {
            state.picked = None;
        }
        let mut add = false;
        listing(ctx, "NPC plans", view, |ui| {
            let lists = [
                (false, "Planned", "None: add one for each NPC the zone needs"),
                (true, "Placed", "None in this zone"),
            ];
            for (placed, title, none) in lists {
                ui.label(theme::muted(title));
                let mut any = false;
                for npc in all.iter().filter(|n| n.placed == placed) {
                    any = true;
                    ui.horizontal(|ui| {
                        let lit = state.picked.as_ref() == Some(&npc.id);
                        if ui.selectable_label(lit, &npc.name).clicked() {
                            state.picked = Some(npc.id.clone());
                        }
                        if let Some(hub) = hubs.iter().find(|h| Some(&h.id) == npc.hub.as_ref()) {
                            ui.weak(hub_name(hub));
                        }
                    });
                }
                if !any {
                    ui.label(none);
                }
                ui.separator();
            }
            ui.horizontal(|ui| {
                let label = ui.label("New NPC");
                ui.add(egui::TextEdit::singleline(&mut state.name).desired_width(130.0))
                    .labelled_by(label.id);
                let named = !state.name.trim().is_empty();
                add = ui.add_enabled(named, egui::Button::new("Add NPC")).clicked();
            });
        });
        let picked = all.iter().find(|n| Some(&n.id) == state.picked.as_ref());
        if add && let Some(editing) = &mut self.editing {
            let done = editing.add_npc_plan(&zone, state.name.trim());
            if let Ok(id) = &done {
                state.name.clear();
                state.picked = Some(id.clone());
            }
            self.keep(done);
        } else if let Some(npc) = picked {
            details(ctx, "NPC plan", view, |ui| self.npc_details(ui, npc));
        }
    }

    fn npc_details(&mut self, ui: &mut egui::Ui, npc: &NpcPlan) {
        let note = format!("npcs/{}", npc.id);
        if npc.placed {
            ui.strong(&npc.name);
            let go = ui
                .button("Go to them")
                .on_hover_text("With the Mobs and NPCs tool, which names and sets them up");
            if go.clicked() {
                self.uniting.markers.picked = Some(npc.id.clone());
                self.pick_units_tool(npc.at);
            }
        } else {
            ui.strong("Planned, not placed yet");
            let place = ui.button("Place them").on_hover_text(
                "Fly to their hub with the Mobs and NPCs tool: the next NPC you put down is this one",
            );
            if place.clicked() {
                self.uniting.place_planned(&npc.id, &npc.name);
                self.pick_units_tool(npc.at);
            }
            self.note_boxes(ui, &note, &npc.note, &[NAME]);
        }
        let hubs = self.planning_hubs();
        let named = |id: &Option<String>| match hubs.iter().find(|h| Some(&h.id) == id.as_ref()) {
            Some(hub) => hub_name(hub).to_string(),
            None => id.clone().unwrap_or_else(|| "None".into()),
        };
        let mut hub = npc.hub.clone();
        egui::ComboBox::from_label("Hub")
            .selected_text(named(&hub))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut hub, None, "None");
                for h in hubs.iter() {
                    ui.selectable_value(&mut hub, Some(h.id.clone()), hub_name(h));
                }
            });
        if hub != npc.hub {
            let hub = hub.map_or(Value::Null, |h| json!(h));
            self.note_change(&note, Fields::from_iter([("hub".into(), hub)]));
        }
        self.note_boxes(ui, &note, &npc.note, &LIKE);
        if !npc.placed {
            ui.separator();
            if ui.button("Remove plan").clicked() {
                let done = self.editing.as_mut().map(|e| e.change_note(&note, None));
                done.map(|done| self.keep(done));
            }
        }
    }

    /// Turns to the Mobs and NPCs tool, looking at `at`.
    fn pick_units_tool(&mut self, at: Option<[f64; 2]>) {
        if let Some(at) = at {
            self.look_near(at);
        }
        self.harden();
        self.brush.pick(Tool::Unit);
    }

    /// The tool's presses over the view: a click on an NPC picks it.
    pub(super) fn cast_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        let (true, Some(at)) = (pointer.pressed, pointer.at) else {
            return;
        };
        let all = self.npc_plans();
        let Some(editing) = &self.editing else { return };
        let view = Seen::of(camera, rect, editing);
        self.planning.npcs.picked = nearest_mark(&marks(&all, &view), at).map(String::from);
    }
}

#[cfg(test)]
mod tests;
