//! The editor's Template tool on the screen: the strip of templates used last, the library of
//! every template by collection, the ghost under the pointer, its structures red where they'd
//! overlap others, and a click stamping it. Pasting what was copied shows and stamps the same way.

use egui::{Key, Modifiers};
use wanderdelve_edit::templates::{Stamped, Template};
use wanderdelve_render::ground::tiles::{GhostSlab, GhostStructure};

use super::EditScreen;
use crate::editor::brush::Tool;
use crate::editor::template_tool::{Chosen, TemplateTool, shelves};

/// The ghost shown last: what it's of, where its anchor is and how it's turned, where its pieces
/// go, and whether its structures clash, kept so it's worked out again only as it moves.
pub(super) struct Shown {
    of: String,
    anchor: [f64; 2],
    turn: f64,
    laid: Stamped,
    clash: bool,
}

impl EditScreen {
    /// The Template tool's settings: the library, what's chosen, and how C and V turn it.
    pub(super) fn template_tools(&mut self, ui: &mut egui::Ui) {
        ui.toggle_value(&mut self.template.library_open, "Library…")
            .on_hover_text("Every template the packages have, by collection");
        ui.label(match &self.template.chosen {
            Some(c) => format!("Stamping {}", c.name),
            None => "Choose a template to stamp".to_string(),
        });
        ui.separator();
        self.turn_tools(ui);
    }

    /// The strip of templates used last, along the top of the view, whose rectangle is `view`.
    pub(super) fn template_strip(&mut self, ctx: &egui::Context, view: egui::Rect) {
        if self.brush.tool != Tool::Template {
            return;
        }
        let mut chosen = None;
        egui::Area::new(egui::Id::unique("recent templates"))
            .fixed_pos(view.left_top() + egui::vec2(8.0, 8.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.template.recent.is_empty() {
                        ui.label(egui::RichText::new("None used yet").weak());
                    }
                    for c in &self.template.recent {
                        let lit = self.template.chosen.as_ref() == Some(c);
                        if ui.add(egui::Button::selectable(lit, &c.name)).clicked() {
                            chosen = Some(c.clone());
                        }
                    }
                });
            });
        if let Some(c) = chosen {
            self.arm_template(c);
        }
    }

    /// Chooses template `c` to stamp, reading it.
    fn arm_template(&mut self, c: Chosen) {
        let Some(editing) = &self.editing else {
            return;
        };
        match editing.template(&c.id) {
            Ok(t) => {
                self.template.arm(c, t);
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The library: each package's collections, each template a button; choosing one closes it.
    pub(super) fn template_window(&mut self, ctx: &egui::Context) {
        if !(self.template.library_open && self.brush.tool == Tool::Template) {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let listed = editing.templates();
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Templates")
            .open(&mut open)
            .default_size([480.0, 420.0])
            .show(ctx, |ui| {
                let listed = match &listed {
                    Ok(listed) => listed,
                    Err(e) => {
                        ui.label(format!("The templates couldn't be read: {e}"));
                        return;
                    }
                };
                if listed.is_empty() {
                    ui.label("No package has templates to stamp");
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (shelf, list) in shelves(listed) {
                        egui::CollapsingHeader::new(shelf).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for c in list {
                                    let armed = self.template.chosen.as_ref() == Some(&c);
                                    if ui.add(egui::Button::selectable(armed, &c.name)).clicked() {
                                        chosen = Some(c);
                                    }
                                }
                            });
                        });
                    }
                });
            });
        self.template.library_open = open;
        if let Some(c) = chosen {
            self.arm_template(c);
            self.template.library_open = false;
        }
    }

    /// The Template tool's keys: C and V turn the next one.
    pub(super) fn template_keys(&mut self, ui: &egui::Ui) {
        let (c, v) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::C),
                i.consume_key(Modifiers::NONE, Key::V),
            )
        });
        let step = self.turn_step();
        let turn = step * (f64::from(u8::from(c)) - f64::from(u8::from(v)));
        self.template.turn_by(turn);
    }

    /// Shows the ghost of the Template tool's template over the ground at `hit`, and stamps it on
    /// a `click` there. Other tools show none, unless pasting.
    pub(super) fn place_template(&mut self, hit: Option<[f64; 2]>, click: bool) {
        if self.brush.tool != Tool::Template || self.busy() {
            if self.pasting.is_none() {
                self.template_ghost = None;
            }
            return;
        }
        let (Some(t), Some(c)) = (self.template.template.clone(), self.template.chosen.clone()) else {
            self.ghost_template(None, hit, 0.0);
            return;
        };
        let turn = self.template.turn;
        if self.ghost_template(Some((&c.id, &t)), hit, turn) && click && self.stamp_ghost(&t) {
            self.template.stamped();
        }
    }

    /// Shows template `t`, known as `of`, as a ghost with its anchor on the grid at `hit`, turned
    /// `turn`, or none. Gives whether it shows.
    pub(super) fn ghost_template(
        &mut self,
        t: Option<(&str, &Template)>,
        hit: Option<[f64; 2]>,
        turn: f64,
    ) -> bool {
        let (Some((of, t)), Some(at), Some(editing)) = (t, hit, self.editing.as_mut()) else {
            self.template_ghost = None;
            return false;
        };
        let anchor = TemplateTool::anchor(at);
        let same = self
            .template_ghost
            .as_ref()
            .is_some_and(|s| s.of == of && s.anchor == anchor && s.turn == turn);
        if !same {
            self.template_ghost = editing.preview(t, &anchor, turn).ok().map(|laid| {
                let clash = editing.clash(&laid.structures, &[]).is_err();
                Shown {
                    of: of.to_string(),
                    anchor,
                    turn,
                    laid,
                    clash,
                }
            });
        }
        let Some(shown) = &self.template_ghost else {
            return false;
        };
        let structures: Vec<GhostStructure> = shown
            .laid
            .structures
            .iter()
            .filter_map(|s| {
                let plan = editing.plan(&s.structure).ok()?;
                Some(GhostStructure {
                    placement: wanderdelve_ground::Placement {
                        id: String::new(),
                        structure: s.structure.clone(),
                        at: s.at,
                        turn: s.turn,
                        tiles: Vec::new(),
                    },
                    plan,
                    clash: shown.clash,
                })
            })
            .collect();
        let slabs = shown.laid.slabs.iter().filter_map(|s| {
            let slab = wanderdelve_ground::Slab::read(serde_json::Value::Object(s.clone())).ok()?;
            Some(GhostSlab { slab, wrong: false })
        });
        self.ghost_slabs.extend(slabs);
        self.ghosts.extend(shown.laid.objects.iter().cloned());
        self.ghost_structures.extend(structures);
        true
    }

    /// Stamps template `t` where its ghost shows, as one change to undo. Gives whether it did.
    pub(super) fn stamp_ghost(&mut self, t: &Template) -> bool {
        let (Some(shown), Some(editing)) = (&self.template_ghost, self.editing.as_mut()) else {
            return false;
        };
        match editing.stamp(t, &shown.anchor, shown.turn) {
            Ok(_) => {
                editing.end_stroke();
                self.template_ghost = None;
                self.problem = None;
                true
            }
            Err(e) => {
                self.problem = Some(e);
                false
            }
        }
    }
}
