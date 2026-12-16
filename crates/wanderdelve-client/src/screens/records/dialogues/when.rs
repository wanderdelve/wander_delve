//! What a choice or an opening asks of your quests, as a row for each: the quest, picked from a
//! list you can search, and what has to be so of it.

use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{Id, PopupCloseBehavior};
use serde_json::{Map, Value};
use wanderdelve_edit::catalog_dialogues::{WHEN, when_of, when_rows};

use crate::screens::records::red;

/// Quests by id, and what to call each.
pub(super) type Quests = [(String, String)];
type When = Option<Map<String, Value>>;

/// A button called `words` that opens the quests to pick from. Gives the one picked.
fn pick_quest(ui: &mut egui::Ui, words: egui::RichText, quests: &Quests) -> Option<String> {
    if quests.is_empty() {
        ui.add_enabled(false, egui::Button::new(words).small())
            .on_disabled_hover_text("This package's Lands have no quests yet");
        return None;
    }
    let mut picked = None;
    let config = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    MenuButton::from_button(egui::Button::new(words).small())
        .config(config)
        .ui(ui, |ui| {
            let typing = ui.scope_id().with("find");
            let mut find: String = ui.data(|d| d.get_temp(typing)).unwrap_or_default();
            let label = ui.label("Find a quest");
            // A menu draws its widgets without edges, so this has one of its own.
            let edge = ui.visuals().window_stroke();
            let field = egui::TextEdit::singleline(&mut find)
                .hint_text("Part of its name")
                .desired_width(240.0);
            let field = ui.add(field).labelled_by(label.id);
            ui.painter()
                .rect_stroke(field.rect, 4.0, edge, egui::StrokeKind::Inside);
            let needle = find.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (id, name) in quests {
                    let found = name.to_lowercase().contains(&needle) || id.contains(&needle);
                    if found && ui.selectable_label(false, name).on_hover_text(id).clicked() {
                        picked = Some(id.clone());
                        find.clear();
                        ui.close();
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(typing, find));
        });
    picked
}

/// A button called `words` for a `when` where there's none: it asks that the quest picked is
/// finished.
pub(super) fn new_when(ui: &mut egui::Ui, words: &str, quests: &Quests) -> Option<When> {
    let id = pick_quest(ui, words.into(), quests)?;
    Some(when_of(&[(WHEN[0].0.into(), id)]))
}

/// The rows of `when`, and a button to ask for more. Gives it as changed, None within once its last
/// row's gone. `id` keeps its lists apart from others'.
pub(super) fn when_editor(ui: &mut egui::Ui, id: Id, when: &Value, quests: &Quests) -> Option<When> {
    let mut rows = when_rows(when);
    let was = rows.clone();
    let mut gone = None;
    for (n, (asks, quest)) in rows.iter_mut().enumerate() {
        ui.push_id(id.with(n), |ui| {
            let known = quests.iter().find(|(q, _)| q == quest);
            let name = match known {
                Some((_, name)) => egui::RichText::new(name),
                None => red(format!("{quest} (no such quest)")),
            };
            if let Some(picked) = pick_quest(ui, name, quests) {
                *quest = picked;
            }
            ui.horizontal(|ui| {
                let label = ui.label("is");
                let words = WHEN.iter().find(|(k, _)| k == asks).map_or("", |(_, w)| *w);
                egui::ComboBox::from_id_salt("asks")
                    .selected_text(words)
                    .show_ui(ui, |ui| {
                        for (key, words) in WHEN {
                            ui.selectable_value(asks, key.to_string(), words);
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if ui.small_button("Don't ask this").clicked() {
                    gone = Some(n);
                }
            });
        });
    }
    if let Some(n) = gone {
        rows.remove(n);
    }
    if let Some(quest) = ui
        .push_id(id.with("more"), |ui| pick_quest(ui, "And also…".into(), quests))
        .inner
    {
        rows.push((WHEN[0].0.into(), quest));
    }
    (rows != was).then(|| when_of(&rows))
}
