//! The Pick tool's window of settings for what's picked: for one object its id, size, label, the
//! text read by clicking it, how it blocks, whether its light shines only at night and whether it
//! keeps its height; for several, how they block. Each change is one to undo, a run of typing or
//! a slider's drag as one.

use wanderdelve_edit::placing::{Change, OwnOr};
use wanderdelve_source::placements::Blocking;

use super::EditScreen;
use crate::editor::brush::Tool;
use crate::editor::object_settings::{LOOKS, Readable, night, night_change};
use crate::editor::object_tool::SIZES;

/// The readable fields being typed in, for the object standing where it does.
pub(super) struct Draft {
    at: (String, Vec<f64>),
    readable: Readable,
}

/// What a blocking's called, or its kind's.
fn blocking_name(blocking: Option<Blocking>) -> &'static str {
    match blocking {
        None => "As its kind",
        Some(Blocking::None) => "Not at all",
        Some(Blocking::Low) => "Near the ground",
        Some(Blocking::Full) => "Fully",
    }
}

impl EditScreen {
    /// Makes `change` to what's picked, kept as one change to undo once `done`.
    fn change_picked(&mut self, change: &Change, done: bool) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match editing.change_objects(&self.pick.picked, change) {
            Ok(after) => {
                self.pick.picked = after;
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
        if done {
            editing.end_stroke();
        }
    }

    /// The window of settings for what's picked, while anything is.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Pick || self.pick.is_empty() || self.pasting.is_some() {
            // Typing cut off as the window goes is still one change to undo.
            if self.draft.take().is_some()
                && let Some(editing) = &mut self.editing
            {
                editing.end_stroke();
            }
            return;
        }
        let title = match self.pick.picked.len() {
            1 => "Picked object".to_string(),
            n => format!("{n} objects picked"),
        };
        egui::Window::new("Picked")
            .title_bar(false)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 160.0))
            .resizable(false)
            .show(ctx, |ui| {
                ui.strong(title);
                if self.pick.picked.len() == 1 {
                    self.one_settings(ui);
                }
                self.blocking_setting(ui);
            });
    }

    /// How what's picked blocks: as its kind, not at all, near the ground or fully.
    fn blocking_setting(&mut self, ui: &mut egui::Ui) {
        let first = self.pick.picked[0].blocking;
        let same = self.pick.picked.iter().all(|p| p.blocking == first);
        let shown = if same { blocking_name(first) } else { "Mixed" };
        let mut chosen = None;
        egui::ComboBox::from_label("Blocks")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for b in [
                    None,
                    Some(Blocking::None),
                    Some(Blocking::Low),
                    Some(Blocking::Full),
                ] {
                    if ui
                        .selectable_label(same && first == b, blocking_name(b))
                        .clicked()
                    {
                        chosen = Some(b);
                    }
                }
            });
        if let Some(b) = chosen {
            let blocking = Some(b.map_or(OwnOr::AsKind, OwnOr::Own));
            self.change_picked(
                &Change {
                    blocking,
                    ..Change::default()
                },
                true,
            );
        }
    }

    /// One object's settings.
    fn one_settings(&mut self, ui: &mut egui::Ui) {
        let p = self.pick.picked[0].clone();
        let slug = self
            .editing
            .as_ref()
            .map(|e| e.slug().to_string())
            .unwrap_or_default();
        let (s, id) = wanderdelve_source::names::split(&slug, &p.kind);
        let kind = format!("{s}:{id}");
        let known = self.objects.as_ref().and_then(|o| o.reach(&kind, 1.0)).is_some();
        let name = self
            .objects
            .as_ref()
            .map_or(kind.clone(), |o| o.name(&kind).to_string());
        ui.label(name);
        if !known {
            ui.label("Its kind isn't in any package, so it's drawn as a pink box");
            return;
        }
        if let Some(id) = &p.id {
            ui.label(format!("Id {id}"));
        }
        let mut scale = p.scale;
        let size = ui.add(
            egui::Slider::new(&mut scale, SIZES.0..=SIZES.1)
                .logarithmic(true)
                .prefix("×")
                .fixed_decimals(2)
                .text("Size"),
        );
        if size.changed() {
            let change = Change {
                scale: Some(scale),
                ..Change::default()
            };
            self.change_picked(&change, !size.dragged());
        } else if size.drag_stopped()
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
        self.readable_settings(ui, &p);
        let kinds_night = self
            .catalogue
            .as_ref()
            .and_then(|c| c.recipes.get(&kind))
            .and_then(|r| r.light.as_ref())
            .map(|l| l.night);
        if let Some(kinds) = kinds_night {
            let mut on = night(p.settings.as_ref(), kinds);
            if ui.checkbox(&mut on, "Only at night").changed() {
                let change = Change {
                    night: Some(night_change(on, kinds)),
                    ..Change::default()
                };
                self.change_picked(&change, true);
            }
        }
        let mut kept = p.y().is_some();
        if ui
            .checkbox(&mut kept, "Keep its height")
            .on_hover_text("Stay at its height as the ground changes under it")
            .changed()
        {
            let change = Change {
                keep_height: Some(kept),
                ..Change::default()
            };
            self.change_picked(&change, true);
        }
    }

    /// One object's label and the text read by clicking it, typed in a draft kept while it's
    /// typed, each run of typing one change to undo.
    fn readable_settings(&mut self, ui: &mut egui::Ui, p: &wanderdelve_source::placements::Placement) {
        let at = (p.kind.clone(), p.at.clone());
        if self.draft.as_ref().is_none_or(|d| d.at != at) {
            self.draft = Some(Draft {
                at,
                readable: Readable::of(p.settings.as_ref()),
            });
        }
        let draft = &mut self.draft.as_mut().expect("just made").readable;
        let (mut changed, mut done) = (false, false);
        let mut typed = |r: egui::Response| {
            changed |= r.changed();
            done |= r.lost_focus();
        };
        ui.horizontal(|ui| {
            let label = ui.label("Label");
            typed(
                ui.add(egui::TextEdit::singleline(&mut draft.label).hint_text("none"))
                    .labelled_by(label.id),
            );
        });
        let text = ui.label("Text to read, by clicking it");
        typed(
            ui.add(
                egui::TextEdit::multiline(&mut draft.text)
                    .desired_rows(4)
                    .hint_text("# heading, *emphasis*, a blank line between paragraphs, --- between pages"),
            )
            .labelled_by(text.id),
        );
        let mut picked = false;
        ui.horizontal(|ui| {
            egui::ComboBox::from_label("Look")
                .selected_text(draft.look.clone())
                .show_ui(ui, |ui| {
                    for look in LOOKS {
                        picked |= ui
                            .selectable_value(&mut draft.look, look.to_string(), look)
                            .clicked();
                    }
                });
            picked |= ui
                .checkbox(&mut draft.in_library, "Keep in the Library")
                .changed();
        });
        ui.horizontal(|ui| {
            let set = ui.label("Set");
            typed(
                ui.add(egui::TextEdit::singleline(&mut draft.set).hint_text("none"))
                    .labelled_by(set.id),
            );
        });
        if changed || picked {
            let change = Change {
                settings: Some(draft.settings()),
                ..Change::default()
            };
            self.change_picked(&change, picked);
        }
        if done
            && !picked
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
    }
}
