//! Who a press of the left button over the view is for. Where the tool chosen works by dragging, or
//! the press is on something it can drag, the tool has it. Anywhere else a drag turns the camera,
//! and the tool gets a click once the button's let go without one.

use wanderdelve_render::camera::Camera;

use super::pick::Pointer;
use super::units::Adding;
use super::{EditScreen, Seen};
use crate::editor::biome_tool::How;
use crate::editor::brush::Tool;
use crate::editor::cave_hands::Tip;
use crate::editor::grow_tool::Over;
use crate::editor::markers;
use crate::editor::slab_tool::Mode;

/// What a drag from where the pointer is does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Takes {
    /// Turns the camera.
    Nothing,
    /// Works the tool.
    Tool,
    /// Drags the thing there.
    Thing,
}

/// What the left button's doing, since it was pressed over the view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Press {
    #[default]
    None,
    /// The tool has it.
    Tool,
    /// The camera has it, pressed there, unless it's let go without having moved: that's a click.
    Camera { from: egui::Pos2, moved: bool },
    /// The tool's just been given a click, whose release comes next.
    Clicked,
}

/// How far the pointer goes before a press is a drag, points.
const DRAG_PX: f32 = 6.0;

/// `Takes::Thing` where there's something.
fn thing(there: bool) -> Takes {
    if there { Takes::Thing } else { Takes::Nothing }
}

impl EditScreen {
    /// What a drag from `pointer` does with the tool chosen.
    pub(super) fn takes_drag(&self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) -> Takes {
        let (Some(editing), Some(at), false) = (&self.editing, pointer.at, self.busy()) else {
            return Takes::Nothing;
        };
        let view = Seen::of(camera, rect, editing);
        let px = [at.x, at.y];
        let hit = pointer.spot();
        // Strokes over the ground need some under them.
        let strokes = if hit.is_some() {
            Takes::Tool
        } else {
            Takes::Nothing
        };
        match self.brush.tool {
            Tool::Raise | Tool::Lower | Tool::Smooth | Tool::Flatten | Tool::LevelRoad => strokes,
            Tool::Touch | Tool::Paint | Tool::Measure => strokes,
            Tool::Biome => match self.biome.how {
                How::Brush => strokes,
                How::Area => thing(self.biome.area.grabs(&view, px)),
                How::Fill => Takes::Nothing,
            },
            Tool::Climate => thing(self.climate_area.grabs(&view, px)),
            Tool::Grow => thing(self.grow.over == Over::Area && self.grow.area.grabs(&view, px)),
            Tool::Valleys | Tool::Erode => thing(!self.whole && self.area.grabs(&view, px)),
            Tool::Lake | Tool::River | Tool::Channel | Tool::Shallows => {
                thing(!self.water.picking && self.water.shape.grabs(&view, px))
            }
            Tool::Ridge => thing(self.ridge.grabs(&view, px)),
            // A slab's floor, ramp and stairs are drawn by dragging, a polygon by clicks.
            Tool::Slab if self.slab.mode == Mode::Polygon => Takes::Nothing,
            Tool::Slab => Takes::Tool,
            Tool::Graveyard | Tool::Arrival => thing(markers::under(&self.markers(), px, &view).is_some()),
            Tool::Portal => thing(markers::under(&self.portal_markers(), px, &view).is_some()),
            Tool::Linkstone => thing(markers::under(&self.linkstone_markers(), px, &view).is_some()),
            Tool::Place => thing(markers::under(&self.place_markers(), px, &view).is_some()),
            Tool::Unit if self.switching.setting.is_some() => thing(match &self.switching.setting {
                Some(super::switches::Setting::Area(_, polygon)) => polygon.grabs(&view, px),
                _ => false,
            }),
            Tool::Flows => thing(markers::under(&self.flow_markers(), px, &view).is_some()),
            Tool::Masses if self.mass_takes(hit.is_some()) => Takes::Tool,
            Tool::Groups => thing(self.group_takes(px, &view)),
            Tool::Unit => thing(match &self.uniting.adding {
                Some(Adding::Rest(polygon) | Adding::Leash(polygon)) => polygon.grabs(&view, px),
                Some(Adding::Patrol | Adding::Spot(_)) => false,
                None => {
                    markers::under(&self.unit_markers(), px, &view).is_some()
                        || self.boss_spot_under(px, &view)
                }
            }),
            Tool::Zone => thing(self.zoning.grabs(&self.outlines(), px, hit, &view)),
            Tool::Location => {
                let outlines = self.location_outlines();
                thing(
                    self.locating.grabs(&outlines, px, hit, &view)
                        || self.region_point_at(px, &view).is_some(),
                )
            }
            Tool::Road => thing(self.roading.grabs(&self.road_lines(), px, hit, &view)),
            Tool::Area | Tool::Worn => {
                let state = if self.brush.tool == Tool::Worn {
                    &self.wearing
                } else {
                    &self.areas
                };
                thing(state.drawing.as_ref().is_some_and(|(p, _)| p.grabs(&view, px)))
            }
            Tool::SpawnArea => {
                let drawing = self.spawning.drawing.as_ref();
                thing(drawing.is_some_and(|(p, _)| p.grabs(&view, px)))
            }
            Tool::Quest => thing(self.questing.drawing().is_some_and(|p| p.grabs(&view, px))),
            Tool::Path => thing(self.path_grabs(px, &view)),
            Tool::Forces => self.force_takes(px, hit.is_some(), &view),
            Tool::Cavern => thing(self.drafted_under(px, &view)),
            Tool::Passage => thing(self.end_under(px, &view)),
            // They work the rock aimed at, and Box by clicks.
            Tool::Sculpt if self.caves.hands.tip == Tip::Box => Takes::Nothing,
            Tool::Sculpt | Tool::SmoothRock | Tool::FlattenRock => match self.caves.aimed {
                Some(_) => Takes::Tool,
                None => Takes::Nothing,
            },
            // A drag over the ground draws a box round what it picks.
            Tool::Pick if self.pasting.is_none() => Takes::Tool,
            _ => Takes::Nothing,
        }
    }

    /// Gives the tool's share of what `pointer` did, where a drag from there does what `takes` says.
    pub(super) fn share_press(&mut self, ctx: &egui::Context, mut pointer: Pointer, takes: Takes) -> Pointer {
        // The release of the click given last frame.
        if self.press == Press::Clicked {
            (pointer.pressed, pointer.down, pointer.released) = (false, false, true);
            self.press = Press::None;
            return pointer;
        }
        if pointer.pressed {
            self.press = match takes {
                Takes::Nothing => Press::Camera {
                    from: pointer.at.unwrap_or_default(),
                    moved: false,
                },
                _ => Press::Tool,
            };
        }
        let ended = pointer.released || !pointer.down;
        if let Press::Camera { from, moved } = &mut self.press {
            *moved |= pointer.at.is_none_or(|at| at.distance(*from) > DRAG_PX);
            let click = ended && pointer.hovered && !*moved;
            (pointer.pressed, pointer.down, pointer.released) = (click, click, false);
            if click {
                self.press = Press::Clicked;
                ctx.request_repaint();
                return pointer;
            }
        }
        if ended {
            self.press = Press::None;
        }
        pointer
    }
}
