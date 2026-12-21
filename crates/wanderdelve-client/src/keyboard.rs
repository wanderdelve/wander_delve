//! Keeping what you type in over a phone's keyboard, which covers most of a screen held sideways.

use egui::emath::TSTransform;
use egui::{Context, LayerId, vec2};

/// How far from the top of the screen the field goes.
const GAP: f32 = 8.0;

/// How long to wait before looking again for a keyboard that's still opening.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

/// Slides the layer holding the field you're typing in up the screen while the keyboard, whose
/// top is `top` pixels down, would cover it: a screen, or a window of its own. The field goes to
/// the top, so what's after it shows too, or for a field too tall for what the keyboard leaves,
/// its bottom goes just over the keyboard, where you type its last lines. A layer slid before
/// goes back once its field's done or the keyboard's gone.
pub fn clear(ctx: &Context, top: Option<f32>) {
    let top = top.map(|top| top / ctx.pixels_per_point());
    let field = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id));
    let slid = match (top, field) {
        (Some(top), Some(field)) if field.rect.bottom() > top => {
            let up = if field.rect.height() + 2.0 * GAP > top {
                field.rect.bottom() - top + GAP
            } else {
                field.rect.top() - GAP
            };
            Some((field.layer_id, up))
        }
        _ => None,
    };
    let was: Option<LayerId> = ctx.data(|d| d.get_temp(slid_id()));
    if let Some(was) = was
        && slid.is_none_or(|(layer, _)| layer != was)
    {
        ctx.set_transform_layer(was, TSTransform::IDENTITY);
    }
    match slid {
        Some((layer, up)) => {
            ctx.set_transform_layer(layer, TSTransform::from_translation(vec2(0.0, -up)));
            ctx.data_mut(|d| d.insert_temp(slid_id(), layer));
        }
        None => ctx.data_mut(|d| d.remove::<LayerId>(slid_id())),
    }
    if ctx.egui_wants_keyboard_input() {
        ctx.request_repaint_after(LOOK_EVERY);
    }
}

/// Where the layer last slid is kept.
fn slid_id() -> egui::Id {
    egui::Id::unique("keyboard slid layer")
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod tests;
