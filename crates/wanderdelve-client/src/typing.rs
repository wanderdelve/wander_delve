//! Keeps what's typed in an editor's field whatever ends the typing. A field keeps its text once
//! it's left, if it's still drawn then. A click elsewhere, Escape or saving can take the field away
//! or be acted on first, so they wait while the field is left and the screen drawn with what it
//! keeps. Screens ask for it (`Screen::keeps_typing`).

use egui::{Context, Event, Key, RawInput};

/// The frames what ended the typing waits: one the field is left in, and one drawn with what it
/// keeps, as a Save button is enabled by it.
const WAIT: u8 = 2;

#[derive(Default)]
pub struct KeepTyping {
    on: bool,
    /// What ended the typing and all that came after it, in order.
    held: Vec<Event>,
    wait: u8,
}

/// Has `ctx` keep what's typed, or not, from the next frame.
pub fn keep(ctx: &Context, on: bool) {
    ctx.plugin_or_default::<KeepTyping>().lock().on = on;
}

/// Whether `event` ends typing in the field `id`.
fn ends(ctx: &Context, id: egui::Id, event: &Event) -> bool {
    match event {
        Event::PointerButton {
            pos, pressed: true, ..
        } => !ctx.read_response(id).is_some_and(|r| {
            r.interact_rect.contains(*pos) && ctx.layer_id_at(*pos).is_none_or(|at| at == r.layer_id)
        }),
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => *key == Key::Escape || *key == Key::S && modifiers.command,
        _ => false,
    }
}

impl egui::Plugin for KeepTyping {
    fn debug_name(&self) -> &'static str {
        "keep typing"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if self.wait > 0 {
            self.wait -= 1;
            self.held.append(&mut input.events);
            if self.wait == 0 {
                input.events = std::mem::take(&mut self.held);
            }
            return;
        }
        if !self.on || !ctx.text_edit_focused() {
            return;
        }
        let Some(id) = ctx.memory(|m| m.focused()) else {
            return;
        };
        if let Some(n) = input.events.iter().position(|e| ends(ctx, id, e)) {
            self.held = input.events.split_off(n);
            self.wait = WAIT;
        }
    }

    fn on_begin_pass(&mut self, ui: &mut egui::Ui) {
        if self.wait == 0 {
            return;
        }
        // Leaving it inside the frame is what tells the field it was left.
        if self.wait == WAIT
            && let Some(id) = ui.ctx().memory(|m| m.focused())
        {
            ui.ctx().memory_mut(|m| m.surrender_focus(id));
        }
        ui.ctx().request_repaint();
    }
}
