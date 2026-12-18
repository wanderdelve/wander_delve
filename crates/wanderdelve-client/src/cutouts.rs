//! The parts of a phone's screen its camera takes, which the controls keep clear of. The game
//! still draws under them: only what you touch moves aside.

use egui::{Context, Id, Rangef, Rect, Vec2, pos2};

/// How far a control keeps from a cutout.
const GAP: f32 = 4.0;

fn id() -> Id {
    Id::unique("cutouts")
}

/// Keeps `pixels`, the cutouts' rectangles in the screen's own pixels as left, top, right and
/// bottom, as `ctx`'s, in its points.
pub fn set(ctx: &Context, pixels: &[[f32; 4]]) {
    let k = ctx.pixels_per_point();
    let rects: Vec<Rect> = pixels
        .iter()
        .map(|[l, t, r, b]| Rect::from_min_max(pos2(l / k, t / k), pos2(r / k, b / k)))
        .collect();
    ctx.data_mut(|d| d.insert_temp(id(), rects));
}

/// `ctx`'s cutouts, in its points.
pub fn of(ctx: &Context) -> Vec<Rect> {
    ctx.data(|d| d.get_temp(id())).unwrap_or_default()
}

/// How far `rect` moves to be clear of `cutouts` on `screen`: always along the screen's long
/// side, away from the end each cutout it meets is nearer.
pub fn clearing(cutouts: &[Rect], screen: Rect, rect: Rect) -> Vec2 {
    let mut by = Vec2::ZERO;
    let across = screen.width() >= screen.height();
    for cut in cutouts {
        let r = rect.translate(by);
        if !r.intersects(cut.expand(GAP)) {
            continue;
        }
        match (
            across,
            cut.center().x <= screen.center().x,
            cut.center().y <= screen.center().y,
        ) {
            (true, true, _) => by.x += cut.right() + GAP - r.left(),
            (true, false, _) => by.x -= r.right() - (cut.left() - GAP),
            (false, _, true) => by.y += cut.bottom() + GAP - r.top(),
            (false, _, false) => by.y -= r.bottom() - (cut.top() - GAP),
        }
    }
    by
}

/// How far `rect` moves to be clear of `ctx`'s cutouts.
pub fn clear(ctx: &Context, rect: Rect) -> Vec2 {
    clearing(&of(ctx), ctx.content_rect(), rect)
}

/// How far across `screen`, a phone's, what's touched between `top` and `bottom` down it can
/// reach: clear of the back swipe from each side, and of the cutouts there.
pub fn across(ctx: &Context, screen: Rect, top: f32, bottom: f32) -> Rangef {
    clear_across(&of(ctx), 1.0 / ctx.zoom_factor(), screen, top, bottom)
}

/// As `across`, of `cutouts`, with `scale` of `screen`'s points to one of the phone's own.
fn clear_across(cutouts: &[Rect], scale: f32, screen: Rect, top: f32, bottom: f32) -> Rangef {
    let side = crate::touch::SIDE * scale;
    let mut clear = Rangef::new(screen.left() + side, screen.right() - side);
    for cut in cutouts.iter().map(|cut| cut.expand(GAP)) {
        if cut.bottom() < top || cut.top() > bottom {
            continue;
        }
        if cut.center().x <= screen.center().x {
            clear.min = clear.min.max(cut.right());
        } else {
            clear.max = clear.max.min(cut.left());
        }
    }
    clear
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};

    use super::*;

    const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(900.0, 400.0));

    #[test]
    fn a_control_steps_out_of_a_cutout_away_from_its_side() {
        let corner = Rect::from_min_max(pos2(0.0, 345.0), pos2(52.0, 400.0));
        let button = Rect::from_min_size(pos2(4.0, 362.0), vec2(34.0, 34.0));
        assert_eq!(clearing(&[corner], SCREEN, button), vec2(52.0, 0.0));
        let right = Rect::from_min_max(pos2(848.0, 0.0), pos2(900.0, 55.0));
        let chat = Rect::from_min_size(pos2(820.0, 8.0), vec2(44.0, 22.0));
        assert_eq!(clearing(&[right], SCREEN, chat), vec2(-20.0, 0.0));
        // A notch in the top's middle still moves what it meets along, not down.
        let top = Rect::from_min_max(pos2(400.0, 0.0), pos2(460.0, 30.0));
        let under = Rect::from_min_size(pos2(410.0, 10.0), vec2(20.0, 20.0));
        assert_eq!(clearing(&[top], SCREEN, under), vec2(54.0, 0.0));
        // Held upright, the long side runs down.
        let tall = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 900.0));
        let notch = Rect::from_min_max(pos2(170.0, 0.0), pos2(230.0, 30.0));
        let below = Rect::from_min_size(pos2(180.0, 10.0), vec2(20.0, 20.0));
        assert_eq!(clearing(&[notch], tall, below), vec2(0.0, 24.0));
        let clear = Rect::from_min_size(pos2(400.0, 200.0), vec2(40.0, 40.0));
        assert_eq!(clearing(&[corner, right], SCREEN, clear), Vec2::ZERO);
    }

    #[test]
    fn whats_touched_along_the_top_reaches_between_the_back_swipes_and_the_cutouts() {
        let corner = Rect::from_min_max(pos2(0.0, 0.0), pos2(60.0, 55.0));
        let across = |cutouts: &[Rect], scale| clear_across(cutouts, scale, SCREEN, 8.0, 200.0);
        assert_eq!(across(&[], 1.0), Rangef::new(48.0, 852.0));
        assert_eq!(across(&[], 0.5), Rangef::new(24.0, 876.0));
        assert_eq!(across(&[corner], 1.0), Rangef::new(64.0, 852.0));
        let right = corner.translate(vec2(840.0, 0.0));
        assert_eq!(across(&[right], 1.0), Rangef::new(48.0, 836.0));
        let low = corner.translate(vec2(0.0, 345.0));
        assert_eq!(across(&[low], 1.0), Rangef::new(48.0, 852.0), "it's further down");
    }

    #[test]
    fn cutouts_are_kept_in_points() {
        let ctx = Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(2.0);
        let mut out = ctx.run_ui(input, |ui| set(ui.ctx(), &[[0.0, 0.0, 100.0, 50.0]]));
        out.textures_delta.clear();
        assert_eq!(of(&ctx), [Rect::from_min_max(pos2(0.0, 0.0), pos2(50.0, 25.0))]);
    }
}
