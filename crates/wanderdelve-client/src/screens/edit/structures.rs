//! The editor's Structure tool on the screen: the strip of structures used last, the library of
//! every structure by collection, the ghost under the pointer, red where it would overlap another,
//! and a click placing one.

use egui::{Key, Modifiers};
use wanderdelve_edit::building::StructurePlacement;
use wanderdelve_edit::growing::Shelf;
use wanderdelve_render::ground::tiles::GhostStructure;

use super::EditScreen;
use crate::editor::brush::Tool;
use crate::editor::structure_tool::{Chosen, StructureTool, chosen_of};

/// The ghost shown last: its structure, where it stands and how it's turned, and whether it
/// clashes, kept so the clash is worked out only as it moves.
#[derive(Clone, PartialEq)]
pub(super) struct Shown {
    kind: String,
    at: [f64; 3],
    turn: f64,
    clash: bool,
}

impl EditScreen {
    /// The structures there are to place, listed the first time they're asked for.
    fn shelves(&mut self) -> Option<Vec<Shelf>> {
        if self.shelves.is_none() {
            self.shelves = self.editing.as_mut()?.structure_library().ok();
        }
        self.shelves.clone()
    }

    /// The strip of structures used last, along the top of the view, whose rectangle is `view`.
    pub(super) fn structure_strip(&mut self, ctx: &egui::Context, view: egui::Rect) {
        if self.brush.tool != Tool::Structure {
            return;
        }
        egui::Area::new(egui::Id::unique("recent structures"))
            .fixed_pos(view.left_top() + egui::vec2(8.0, 8.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.structure.recent.is_empty() {
                        ui.label(egui::RichText::new("None used yet").weak());
                    }
                    for chosen in self.structure.recent.clone() {
                        let lit = self.structure.chosen.as_ref() == Some(&chosen);
                        if ui.add(egui::Button::selectable(lit, &chosen.name)).clicked() {
                            self.structure.arm(&chosen);
                        }
                    }
                });
            });
    }

    /// The Structure tool's settings: the library, what's chosen, and how C and V turn it.
    pub(super) fn structure_tools(&mut self, ui: &mut egui::Ui) {
        let Some(shelves) = self.shelves() else {
            ui.label("The packages' structures couldn't be read, so there's nothing to place");
            return;
        };
        if shelves.is_empty() {
            ui.label("No package has structures to place");
            return;
        }
        ui.toggle_value(&mut self.structure.library_open, "Library…")
            .on_hover_text("Every structure the packages have, by collection");
        ui.label(match self.structure.name() {
            Some(name) => format!("Placing {name}"),
            None => "Choose a structure to place".to_string(),
        });
        ui.separator();
        self.turn_tools(ui);
    }

    /// The library: each package's collections, each structure or variant set a button; choosing
    /// one closes it.
    pub(super) fn structure_window(&mut self, ctx: &egui::Context) {
        if !(self.structure.library_open && self.brush.tool == Tool::Structure) {
            return;
        }
        let Some(shelves) = self.shelves() else {
            return;
        };
        let mut open = true;
        let mut chosen: Option<Chosen> = None;
        egui::Window::new("Structures")
            .open(&mut open)
            .default_size([480.0, 420.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for shelf in &shelves {
                        let title = format!("{}: {}", shelf.package, shelf.name);
                        egui::CollapsingHeader::new(title).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for tile in chosen_of(std::slice::from_ref(shelf)) {
                                    let armed = self.structure.chosen.as_ref() == Some(&tile);
                                    let hint = match tile.kinds.len() {
                                        1 => tile.kinds[0].clone(),
                                        n => format!("{n} variants, one placed after another"),
                                    };
                                    let button = ui
                                        .add(egui::Button::selectable(armed, &tile.name))
                                        .on_hover_text(hint);
                                    if button.clicked() {
                                        chosen = Some(tile);
                                    }
                                }
                            });
                        });
                    }
                });
            });
        self.structure.library_open = open;
        if let Some(chosen) = chosen {
            self.structure.arm(&chosen);
            self.structure.library_open = false;
        }
    }

    /// The Structure tool's keys: C and V turn the next one.
    pub(super) fn structure_keys(&mut self, ui: &egui::Ui) {
        let (c, v) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::C),
                i.consume_key(Modifiers::NONE, Key::V),
            )
        });
        // A structure's turn goes the other way round from an object's, so C and V turn it the
        // way they turn objects.
        let step = self.turn_step();
        if c {
            self.structure.turn_by(-step);
        }
        if v {
            self.structure.turn_by(step);
        }
    }

    /// Shows the ghost of what the Structure tool would place over the ground at `hit`, red where
    /// it would overlap another, and places it on a `click` there. Other tools show none.
    pub(super) fn place_structure(&mut self, hit: Option<[f64; 2]>, click: bool) {
        let usable = self.brush.tool == Tool::Structure && !self.busy();
        let (Some(at), Some(kind), true, Some(editing)) =
            (hit, self.structure.kind.clone(), usable, self.editing.as_mut())
        else {
            self.structure_ghost = None;
            if let Some(tiles) = &self.tiles {
                tiles.set_ghost_structures(Vec::new());
            }
            return;
        };
        let [x, z] = StructureTool::anchor(at);
        let turn = self.structure.turn;
        let ghost = editing.plan(&kind).ok().and_then(|plan| {
            let y = editing.structure_ground(&plan, x, z)?;
            Some((plan, [x, y, z]))
        });
        let Some((plan, at)) = ghost else {
            self.structure_ghost = None;
            if let Some(tiles) = &self.tiles {
                tiles.set_ghost_structures(Vec::new());
            }
            return;
        };
        let moved = self
            .structure_ghost
            .as_ref()
            .is_none_or(|s| s.kind != kind || s.at != at || s.turn != turn);
        if moved {
            let p = StructurePlacement {
                id: "~ghost".into(),
                structure: kind.clone(),
                at,
                turn,
                template: None,
            };
            let clash = editing.clash(&[p], &[]).is_err();
            self.structure_ghost = Some(Shown {
                kind: kind.clone(),
                at,
                turn,
                clash,
            });
        }
        let clash = self.structure_ghost.as_ref().is_some_and(|s| s.clash);
        if let Some(tiles) = &self.tiles {
            tiles.set_ghost_structures(vec![GhostStructure {
                placement: wanderdelve_ground::Placement {
                    id: String::new(),
                    structure: kind.clone(),
                    at,
                    turn,
                    tiles: Vec::new(),
                },
                plan,
                clash,
            }]);
        }
        if !click {
            return;
        }
        match editing.place_structure(&kind, &[x, z], turn) {
            Ok(_) => {
                editing.end_stroke();
                self.structure.placed();
                self.structure_ghost = None;
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }
}
