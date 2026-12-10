//! The key settings: every action with its key, to change by pressing another, clear or reset.
//! Options edits the keys every character plays with by default, and play a character's own.

use egui::RichText;

use crate::keys::{ACTIONS, Bound, KeyBindings, combo_of, is_modifier, label_of};
use crate::theme;

/// The key settings' state between frames.
#[derive(Debug, Default)]
pub struct KeysEditor {
    /// The action waiting for a key, while one is.
    rebinding: Option<&'static str>,
    /// What the last change to the keys did, to tell you.
    note: Option<String>,
}

impl KeysEditor {
    /// Stops waiting for a key.
    pub fn stop(&mut self) {
        self.rebinding = None;
    }

    /// Draws every action with its key, to change, clear or reset, and says what a change did.
    pub fn ui(&mut self, ui: &mut egui::Ui, keys: &mut KeyBindings) {
        if let Some(id) = self.rebinding {
            let pressed = ui.input_mut(|input| {
                let mut found = None;
                input.events.retain(|event| match event {
                    egui::Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        modifiers,
                        ..
                    } if found.is_none() && !is_modifier(physical_key.unwrap_or(*key)) => {
                        // A modifier on its own waits for the key it's held with.
                        found = Some(match physical_key.unwrap_or(*key) {
                            egui::Key::Escape => None,
                            key => combo_of(key, *modifiers),
                        });
                        false
                    }
                    _ => true,
                });
                found
            });
            match pressed {
                Some(Some(combo)) => {
                    self.note = match keys.bind(id, &combo) {
                        Bound::Bound {
                            moved_from: Some(other),
                        } => Some(format!(
                            "{} was {}'s key, so {} has none now.",
                            label_of(&combo),
                            other.label,
                            other.label
                        )),
                        _ => None,
                    };
                    self.rebinding = None;
                }
                // Escape, or a key we can't bind: stop waiting.
                Some(None) => self.rebinding = None,
                None => {}
            }
        }

        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !keys.changes().is_empty(),
                    egui::Button::new("Reset all to defaults"),
                )
                .clicked()
            {
                keys.reset_all();
                self.note = None;
            }
            match (self.rebinding, &self.note) {
                (Some(_), _) => {
                    ui.label(theme::muted("Press a key, or Escape to stop."));
                }
                (None, Some(note)) => {
                    ui.label(RichText::new(note).color(theme::ACCENT));
                }
                (None, None) => {}
            }
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut group = "";
                for action in ACTIONS.iter() {
                    if action.group != group {
                        group = &action.group;
                        ui.add_space(8.0);
                        ui.label(theme::section(group));
                    }
                    ui.horizontal(|ui| {
                        fixed_label(ui, 240.0, RichText::new(&action.label));
                        let waiting = self.rebinding == Some(action.id.as_str());
                        let shown = if waiting {
                            "Press a key…".to_owned()
                        } else {
                            match label_of(keys.key_of(&action.id)) {
                                none if none.is_empty() => "None".to_owned(),
                                label => label,
                            }
                        };
                        let mut button = egui::Button::new(shown).min_size(egui::vec2(140.0, 0.0));
                        if waiting {
                            button = button
                                .fill(theme::SELECTED)
                                .stroke(egui::Stroke::new(1.0, theme::ACCENT));
                        }
                        if ui
                            .add(button)
                            .on_hover_text(format!("Change {}'s key", action.label))
                            .clicked()
                        {
                            self.rebinding = Some(action.id.as_str());
                            self.note = None;
                        }
                        if !keys.key_of(&action.id).is_empty()
                            && ui
                                .small_button("Clear")
                                .on_hover_text(format!("Leave {} with no key", action.label))
                                .clicked()
                        {
                            keys.clear(&action.id);
                        }
                        if !keys.is_default(&action.id)
                            && ui
                                .small_button("Reset")
                                .on_hover_text(format!(
                                    "Put {} back on {}",
                                    action.label,
                                    match label_of(&action.default) {
                                        none if none.is_empty() => "no key".to_owned(),
                                        label => label,
                                    }
                                ))
                                .clicked()
                        {
                            keys.reset(&action.id);
                        }
                    });
                }
            });
    }
}

/// A label `width` wide, its text at the left.
fn fixed_label(ui: &mut egui::Ui, width: f32, text: RichText) -> egui::Response {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(egui::vec2(width, height));
            ui.add(egui::Label::new(text).truncate())
        },
    )
    .inner
}
