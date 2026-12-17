//! Play's interface size.

use crate::ui_scale::{SHARES, apply, scale_for, usual_for};

#[test]
fn plays_interface_scales_with_the_windows_height_times_your_share() {
    assert_eq!(scale_for(1080.0, 1.0), 1.0);
    assert_eq!(scale_for(1620.0, 1.0), 1.5);
    assert_eq!(scale_for(1080.0, 9.0), SHARES[1], "kept in range");
    assert_eq!(scale_for(0.0, 1.0), 1.0);
}

#[test]
fn a_screen_without_a_share_keeps_the_usual_size() {
    let ctx = egui::Context::default();
    let size = |ctx: &egui::Context, share: Option<f32>| {
        // The zoom takes from the next frame.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    // A window keeps its pixels, so its points shrink as it zooms in.
                    egui::vec2(1000.0, 648.0) / ctx.zoom_factor(),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| apply(ui.ctx(), share));
            out.textures_delta.clear();
        }
        ctx.zoom_factor()
    };
    assert_eq!(size(&ctx, Some(1.0)), 0.6);
    assert_eq!(size(&ctx, Some(1.0)), 0.6, "it's steady");
    assert_eq!(size(&ctx, None), 1.0);
}

#[test]
fn only_a_window_too_short_for_the_screens_shrinks_them() {
    assert_eq!(usual_for(1200.0), 1.0);
    assert_eq!(usual_for(600.0), 1.0);
    assert_eq!(usual_for(420.0), 0.7);
    assert_eq!(usual_for(0.0), 1.0);
}
