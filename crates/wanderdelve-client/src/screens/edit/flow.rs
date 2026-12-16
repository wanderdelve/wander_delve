//! The Flow tool: where water runs over the Land, worked out on a thread of its own.

use std::sync::Arc;

use wanderdelve_edit::erosion::flow::Flow;
use wanderdelve_render::shapes::Shape;

use super::EditScreen;
use crate::editor::flow;
use crate::loading::Loading;

/// The Flow tool's overlay, where it was made round and the edits of the flow it shows.
pub(super) struct FlowShown {
    shapes: Vec<Shape>,
    around: [f64; 2],
    edits: u64,
}

impl EditScreen {
    /// The Flow tool's overlay round `around`: where water runs is worked out again on a thread
    /// of its own whenever the ground's changed, and the overlay's made again as it changes or
    /// the view moves on.
    pub(super) fn flow_overlay(
        &mut self,
        ctx: &egui::Context,
        terrain: &Arc<wanderdelve_edit::terrain::Terrain>,
        around: [f64; 2],
    ) -> Vec<Shape> {
        if let Some((edits, flow)) = self.flowing.as_ref().and_then(Loading::take) {
            self.flowing = None;
            self.flow = flow.map(|f| (edits, Arc::new(f)));
            self.flow_shown = None;
        }
        let edits = terrain.edits();
        let stale = self.flow.as_ref().is_none_or(|(e, _)| *e != edits);
        if stale && self.flowing.is_none() && !self.stroking && !self.busy() {
            let terrain = terrain.clone();
            self.flowing = Some(Loading::start(ctx, move || (edits, terrain.read(Flow::of))));
        }
        let Some((flow_edits, flow)) = &self.flow else {
            return Vec::new();
        };
        let remake = self.flow_shown.as_ref().is_none_or(|s| {
            let moved = (s.around[0] - around[0]).hypot(s.around[1] - around[1]) > flow::REACH_FT / 4.0;
            moved || s.edits != *flow_edits
        });
        if remake {
            self.flow_shown = Some(FlowShown {
                shapes: flow::overlay(flow, terrain, around[0], around[1]),
                around,
                edits: *flow_edits,
            });
        }
        self.flow_shown
            .as_ref()
            .map(|s| s.shapes.clone())
            .unwrap_or_default()
    }

    /// The tool's row: what it found, and what else the view shows.
    pub(super) fn flow_tools(&mut self, ui: &mut egui::Ui) {
        if self.flowing.is_some() {
            ui.spinner();
            ui.label("Working out where water runs…");
        } else if let Some((_, flow)) = &self.flow {
            ui.label(format!(
                "{} basins · {} pits 4 ft deep or more",
                flow.basins,
                flow.pits.len()
            ));
        }
        self.ground_checks(ui);
    }
}
