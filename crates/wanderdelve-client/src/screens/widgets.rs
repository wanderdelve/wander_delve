//! Small controls the editors' screens share.

use egui::Id;

/// Words in the red problems show in.
pub(super) fn red(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(egui::Color32::from_rgb(230, 90, 80))
}

/// `n` of a thing, as "1 object" or "3 objects".
pub(super) fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// The field being typed in, and what's typed, kept till it's left.
#[derive(Default)]
pub(super) struct Typing(Option<(Id, String)>);

impl Typing {
    /// Forgets what's typed, as when what the field's of changes.
    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// A field labelled `label`, `wide` and with as many `rows` as it starts with, more than one
    /// taking line breaks. It shows `now` till it's typed in, and gives what's typed when it's left
    /// changed.
    pub fn field(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        now: &str,
        hint: &str,
        (wide, rows): (f32, usize),
    ) -> Option<String> {
        let mut text = match &self.0 {
            Some((typing, text)) if *typing == id => text.clone(),
            _ => now.to_string(),
        };
        let shown = ui.label(label);
        let edit = if rows > 1 {
            egui::TextEdit::multiline(&mut text).desired_rows(rows)
        } else {
            egui::TextEdit::singleline(&mut text)
        };
        let field = ui
            .add(edit.id(id).hint_text(hint).desired_width(wide))
            .labelled_by(shown.id);
        if field.has_focus() {
            self.0 = Some((id, text));
            None
        } else if field.lost_focus() {
            self.0 = None;
            (text != now).then_some(text)
        } else {
            None
        }
    }
}

/// A window in the middle of the screen called `title`, asking something.
fn asking(ctx: &egui::Context, title: &str, show: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, show);
}

/// Asks in a window called `title` whether to go on, saying `why` not to: whether it's to, on a
/// button that says `yes`, once it's answered.
pub(super) fn ask(
    ctx: &egui::Context,
    title: &str,
    why: impl Into<egui::WidgetText>,
    yes: &str,
) -> Option<bool> {
    let mut answer = None;
    asking(ctx, title, |ui| {
        ui.label(why);
        ui.horizontal(|ui| {
            if ui.button(yes).clicked() {
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(false);
            }
        });
    });
    answer
}

/// What to do with changes not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leaving {
    Save,
    Discard,
    Stay,
}

/// Asks whether to leave with changes not saved, saying `what` has them.
pub(super) fn ask_to_leave(ctx: &egui::Context, what: &str) -> Option<Leaving> {
    let mut answer = None;
    asking(ctx, "Leave without saving?", |ui| {
        ui.label(what);
        ui.horizontal(|ui| {
            for (words, leaving) in [
                ("Save and leave", Leaving::Save),
                ("Leave without saving", Leaving::Discard),
                ("Stay", Leaving::Stay),
            ] {
                if ui.button(words).clicked() {
                    answer = Some(leaving);
                }
            }
        });
    });
    answer
}

/// A field for a new thing's name, labelled `label`, and its button, `add`. Gives the field, and
/// whether the button's clicked.
pub(super) fn new_named(
    ui: &mut egui::Ui,
    label: &str,
    add: &str,
    name: &mut String,
    wide: f32,
) -> (egui::Response, bool) {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        let edit = egui::TextEdit::singleline(name)
            .hint_text("its name")
            .desired_width(wide);
        let field = ui.add(edit).labelled_by(label.id);
        let clicked = ui
            .add_enabled(!name.trim().is_empty(), egui::Button::new(add))
            .clicked();
        (field, clicked)
    })
    .inner
}

/// A line of a list to pick from: `id`'s, saying `line`. True when it's clicked, which picks it.
pub(super) fn pick(ui: &mut egui::Ui, picked: &mut Option<String>, id: &str, line: &str) -> bool {
    let clicked = ui.selectable_label(picked.as_deref() == Some(id), line).clicked();
    if clicked {
        *picked = Some(id.to_string());
    }
    clicked
}
