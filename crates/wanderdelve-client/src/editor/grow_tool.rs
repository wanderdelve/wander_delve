//! The Grow tool: fills an area laid as a polygon, or the region of the biome clicked, with what
//! its biomes grow, on another thread with a progress bar, and grows the last one again another
//! way.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use wanderdelve_edit::Editing;
use wanderdelve_edit::growing::{Grow, Grown};

use super::polygon::Polygon;
use crate::loading::Loading;

/// Where it grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// Inside a polygon laid on the ground.
    Area,
    /// Over the region of the biome clicked.
    Region,
}

impl Over {
    pub const ALL: [Over; 2] = [Over::Area, Over::Region];

    pub fn name(self) -> &'static str {
        match self {
            Over::Area => "Area",
            Over::Region => "Biome's region",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Over::Area => "Click points round the ground, then Grow",
            Over::Region => "Click a biome to grow over its region",
        }
    }
}

/// Growing under way: how far it's got, in millionths, and the work.
struct Working {
    progress: Arc<AtomicU32>,
    loading: Loading<Grown>,
}

/// The Grow tool's state.
pub struct GrowTool {
    pub over: Over,
    /// The area it grows, laid as a polygon.
    pub area: Polygon,
    /// What it grew last and from which seed, to grow again another way.
    last: Option<(Grow, i32)>,
    working: Option<Working>,
    /// What the last finished growing did: how many it cleared and placed.
    pub done: Option<(usize, usize)>,
}

impl Default for GrowTool {
    fn default() -> GrowTool {
        GrowTool {
            over: Over::Area,
            area: Polygon::default(),
            last: None,
            working: None,
            done: None,
        }
    }
}

impl GrowTool {
    /// Whether it's growing, and how far it's got, 0 to 1.
    pub fn progress(&self) -> Option<f64> {
        self.working
            .as_ref()
            .map(|w| f64::from(w.progress.load(Ordering::Relaxed)) / 1e6)
    }

    pub fn can_regrow(&self) -> bool {
        self.last.is_some() && self.working.is_none()
    }

    /// Starts growing over `grow` from `seed`.
    pub fn start(
        &mut self,
        ctx: &egui::Context,
        editing: &mut Editing,
        grow: Grow,
        seed: i32,
    ) -> Result<(), String> {
        if self.working.is_some() {
            return Ok(());
        }
        let planting = editing.planting(&grow, seed)?;
        let progress = Arc::new(AtomicU32::new(0));
        let said = progress.clone();
        let wake = ctx.clone();
        let loading = Loading::start(ctx, move || {
            planting.work(&mut |p| {
                let now = (p.clamp(0.0, 1.0) * 1e6) as u32;
                // Asks for a frame each percent, to move the bar.
                if now / 10_000 != said.swap(now, Ordering::Relaxed) / 10_000 {
                    wake.request_repaint();
                }
            })
        });
        self.last = Some((grow, seed));
        self.done = None;
        self.working = Some(Working { progress, loading });
        Ok(())
    }

    /// Grows over the area laid.
    pub fn grow_area(&mut self, ctx: &egui::Context, editing: &mut Editing) -> Result<(), String> {
        let Some(ring) = self.area.ring() else {
            return Ok(());
        };
        let seed = self.last.as_ref().map_or(1, |l| l.1);
        self.start(ctx, editing, Grow::Outline(ring), seed)
    }

    /// Grows the last area again another way.
    pub fn regrow(&mut self, ctx: &egui::Context, editing: &mut Editing) -> Result<(), String> {
        let Some((grow, seed)) = self.last.clone() else {
            return Ok(());
        };
        self.start(ctx, editing, grow, seed.wrapping_add(1))
    }

    /// Places what was grown once it's done, as one change to undo.
    pub fn take(&mut self, editing: &mut Editing) {
        let Some(grown) = self.working.as_ref().and_then(|w| w.loading.take()) else {
            return;
        };
        self.working = None;
        self.done = Some(editing.plant(grown));
        editing.end_stroke();
    }
}
