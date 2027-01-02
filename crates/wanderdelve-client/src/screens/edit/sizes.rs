//! A dungeon's sizes in the editor: which one's shown, whose units alone are drawn, listed and
//! placed into, adding one copied from the size shown, and how each group likely weighs in it.

use wanderdelve_edit::Editing;
use wanderdelve_edit::groups::Group;
use wanderdelve_edit::units::Unit;

use super::EditScreen;

/// The size shown, and the size typed to add.
#[derive(Debug, Default)]
pub(super) struct Sizing {
    shown: Option<i64>,
    adding: i64,
}

/// The size of `editing`'s dungeon to show of `wanted`: it where the dungeon comes in it, or else
/// the smallest; None for a Land that isn't a dungeon or comes in one size, whose units all show.
pub(super) fn shown_in(editing: &Editing, wanted: Option<i64>) -> Option<i64> {
    let sizes = editing.sizes();
    if !editing.in_copies() || sizes.len() < 2 {
        return None;
    }
    wanted.filter(|n| sizes.contains(n)).or(sizes.first().copied())
}

/// Whether unit `u` shows where size `shown` is shown.
pub(super) fn shows(editing: &Editing, shown: Option<i64>, u: &Unit) -> bool {
    shown.is_none_or(|n| editing.size_of(u) == n)
}

/// The size shown of the dungeon `editing` has open, as `uniting` picks it.
pub(super) fn shown_in_screen(editing: Option<&Editing>, uniting: &super::units::Uniting) -> Option<i64> {
    shown_in(editing?, uniting.sizing.shown)
}

impl EditScreen {
    /// The size of the dungeon shown, None where all its units show.
    pub(super) fn shown_size(&self) -> Option<i64> {
        shown_in_screen(self.editing.as_ref(), &self.uniting)
    }

    /// The row picking the size shown, and adding one copied from it, for a dungeon.
    pub(super) fn size_row(&mut self, ui: &mut egui::Ui) {
        let Some(editing) = &self.editing else {
            return;
        };
        if !editing.in_copies() {
            return;
        }
        let sizes = editing.sizes();
        let shown = self.shown_size().unwrap_or(sizes[0]);
        super::tool_panel::next_row(ui);
        let mut picked = shown;
        egui::ComboBox::from_label("Size")
            .selected_text(for_players(shown))
            .show_ui(ui, |ui| {
                for n in &sizes {
                    ui.selectable_value(&mut picked, *n, for_players(*n));
                }
            });
        self.uniting.sizing.shown = Some(picked);
        let sizing = &mut self.uniting.sizing;
        if sizing.adding < 1 || sizes.contains(&sizing.adding) {
            sizing.adding = (1..).find(|n| !sizes.contains(n)).unwrap_or(1);
        }
        let label = ui.label("New size");
        ui.add(egui::DragValue::new(&mut sizing.adding).range(1..=40))
            .labelled_by(label.id);
        let adding = sizing.adding;
        let add = ui
            .button(format!("Add, copied from {shown}"))
            .on_hover_text("Adds the size with a copy of each unit in the size shown, to rework for it");
        if add.clicked()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.add_size(adding, shown).map(drop);
            editing.end_stroke();
            if self.keep(done) {
                self.uniting.sizing.shown = Some(adding);
            }
        }
    }

    /// How group `g` likely weighs in the size shown, where it's a dungeon's and isn't a boss's.
    pub(super) fn group_tuning_line(&mut self, ui: &mut egui::Ui, g: &Group) {
        let size = self.shown_size();
        let Some(editing) = &mut self.editing else {
            return;
        };
        if !editing.in_copies() {
            return;
        }
        let size = size.or(editing.sizes().first().copied());
        let rows = editing.group_tuning(size).unwrap_or_default();
        let Some(row) = rows.iter().find(|r| r.group == g.id) else {
            return;
        };
        let text = format!(
            "Weighs about {:.1} elites against {:.1} {}: {}",
            row.weight,
            row.target,
            for_players(row.size),
            match row.verdict {
                "under" => "likely under-tuned",
                "over" => "likely over-tuned",
                _ => "about right",
            }
        );
        match row.verdict {
            "fine" => ui.label(text),
            _ => ui.colored_label(ui.visuals().warn_fg_color, text),
        };
    }
}

/// A size as words: "for 1", "for 3".
fn for_players(n: i64) -> String {
    format!("for {n}")
}
