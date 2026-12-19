//! Keeping what you type in over a phone's keyboard, which covers most of a screen held sideways.

use egui::emath::TSTransform;
use egui::{Context, LayerId, vec2};

/// How far from the top of the screen the field goes.
const GAP: f32 = 8.0;

/// How long to wait before looking again for a keyboard that's still opening.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

/// Slides `layer` up the screen while the keyboard, whose top is `top` pixels down, would cover
/// the field you're typing in. The field goes to the top, so what's after it shows too.
pub fn clear(ctx: &Context, layer: LayerId, top: Option<f32>) {
    let top = top.map(|top| top / ctx.pixels_per_point());
    let field = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
        .filter(|field| field.layer_id == layer);
    let up = match (top, field) {
        (Some(top), Some(field)) if field.rect.bottom() > top => field.rect.top() - GAP,
        _ => 0.0,
    };
    ctx.set_transform_layer(layer, TSTransform::from_translation(vec2(0.0, -up)));
    if ctx.egui_wants_keyboard_input() {
        ctx.request_repaint_after(LOOK_EVERY);
    }
}
