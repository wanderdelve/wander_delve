//! How big play's interface is drawn: it scales with the window's height, from its sizes at 1080
//! points, times a share you pick in Options; on a phone it's drawn at its own size, a point to the
//! phone's own, as its controls are placed, and so are the other screens laid out for one. The rest
//! keep the app's usual size, unless the window's too short for them.

/// The window height play's sizes are made for, in points.
pub const HEIGHT: f32 = 1080.0;
/// The least window height the other screens are made for, in points.
pub const LEAST_HEIGHT: f32 = 600.0;
/// The least and most share you can pick.
pub const SHARES: [f32; 2] = [0.67, 1.5];

/// The zoom for a window `height` points high at the usual size, with `share` picked.
pub fn scale_for(height: f32, share: f32) -> f32 {
    if height > 0.0 {
        height / HEIGHT * share.clamp(SHARES[0], SHARES[1])
    } else {
        1.0
    }
}

/// The zoom for a screen at the app's usual size in a window `height` points high: smaller only
/// where the window's too short for it.
pub fn usual_for(height: f32) -> f32 {
    if height > 0.0 {
        (height / LEAST_HEIGHT).min(1.0)
    } else {
        1.0
    }
}

/// How big a screen's drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// The app's usual size, smaller in a window too short for it.
    Usual,
    /// Play's, scaling with the window, times the share picked.
    Play(f32),
    /// Play on a phone, or a screen laid out for one: a point to the screen's own, unzoomed.
    Phone,
}

/// Zooms the app for a screen drawn at `size`. The zoom takes from the next frame.
pub fn apply(ctx: &egui::Context, size: Size) {
    let now = ctx.zoom_factor();
    let height = ctx.content_rect().height() * now;
    let want = match size {
        Size::Usual => usual_for(height),
        Size::Play(share) => scale_for(height, share).clamp(0.4, 3.0),
        Size::Phone => 1.0,
    };
    if (want - now).abs() > 0.005 {
        ctx.set_zoom_factor(want);
    }
}
