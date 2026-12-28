//! The aggro rings over the view: where each placed mob notices players, light red, or blue for
//! one that sees through stealth, with a faint ring inside a plain one where it spots a stealthed
//! player of its own level (`wanderdelve_edit::aggro_rings`).

use egui::{Color32, Shape, Stroke};
use wanderdelve_edit::aggro_rings::{AGGRO_RED, Ring, SEER_BLUE};
use wanderdelve_render::Camera;

use super::EditScreen;
use super::overlay::Seen;

/// Whether the rings show, and those worked out for the Land as its edits stood.
#[derive(Default)]
pub(super) struct Aggro {
    pub on: bool,
    rings: Option<([u64; 2], Vec<Ring>)>,
}

/// A ring's colour at `alpha`.
fn colour(r: &Ring, alpha: u8) -> Color32 {
    let [red, green, blue] = if r.seer { SEER_BLUE } else { AGGRO_RED };
    Color32::from_rgba_unmultiplied(red, green, blue, alpha)
}

impl EditScreen {
    /// The tick box for the aggro rings.
    pub(super) fn aggro_box(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.aggro.on, "Show aggro").on_hover_text(
            "Rings each mob where it notices players: light red, or blue for one that sees through \
             stealth, and inside, faintly, where it spots someone stealthed",
        );
    }

    /// The rings over the view, while they're on.
    pub(super) fn draw_aggro(&mut self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        if !self.aggro.on {
            return;
        }
        let Some(editing) = &mut self.editing else { return };
        let edits = editing.edits();
        if self.aggro.rings.as_ref().is_none_or(|(at, _)| *at != edits) {
            self.aggro.rings = Some((edits, editing.aggro_rings()));
        }
        let Some((_, rings)) = &self.aggro.rings else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        for r in rings {
            let edge = r.aggro_edge();
            let spots: Option<Vec<_>> = edge[..edge.len() - 1].iter().map(|&p| view.spot(p)).collect();
            if let Some(spots) = spots {
                painter.add(Shape::convex_polygon(spots, colour(r, 40), Stroke::NONE));
            }
            view.line(painter, &edge, false, Stroke::new(1.5, colour(r, 230)));
            if let Some(inner) = r.spotting_edge() {
                view.line(painter, &inner, false, Stroke::new(1.0, colour(r, 130)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;

    use crate::screens::edit::caves::tests::{press, window};

    #[test]
    fn the_aggro_rings_are_worked_out_only_while_ticked_and_again_after_an_edit() {
        let (_dir, mut h) = window(Harness::builder());
        h.run();
        assert!(h.state().0.aggro.rings.is_none(), "worked out while hidden");
        press(&mut h, "Show aggro");
        let edits = |h: &crate::screens::edit::caves::tests::Window| {
            h.state().0.aggro.rings.as_ref().map(|(e, _)| *e)
        };
        let was = edits(&h);
        assert!(was.is_some(), "not worked out once ticked");
        let editing = h.state_mut().0.editing.as_mut().unwrap();
        let p = wanderdelve_source::placements::Placement::new("hills:none", 700.0, 700.0);
        let _ = editing.place_object(p);
        editing.end_stroke();
        h.run();
        assert_ne!(edits(&h), was, "not worked out again after an edit");
        press(&mut h, "Show aggro");
        assert!(!h.state().0.aggro.on);
    }
}
