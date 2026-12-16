//! The Land's placed lights: showing the view at night, to judge them by, and the lights near that
//! look like another, as too many kinds meet where they are. Each of those is ringed in red over the
//! view, whatever tool's chosen, and a line says how many there are. They're found on another
//! thread, again once the Land's changed or the view's moved a good way.

use std::f64::consts::TAU;

use egui::Stroke;
use wanderdelve_render::camera::Camera;
use wanderdelve_render::day_night::{MIDNIGHT, sky_at};
use wanderdelve_render::lighting::channels::CHANNELS;
use wanderdelve_render::lighting::crowding::{Crowded, crowded};
use wanderdelve_render::lighting::window::ACTIVE_FT;
use wanderdelve_render::sky::Sky;

use super::ready::{RED, tip};
use super::{EditScreen, Seen};
use crate::editor::checked::Checked;
use crate::editor::view::View;
use crate::loading::Loading;

/// How far the view goes before the lights are looked at again, feet.
const LOOK_EVERY_FT: f64 = 256.0;
/// How big the rings are, feet, and the least they show as, points.
const RING_FT: f64 = 3.0;
const RING_PX: f64 = 8.0;
/// The straight pieces a ring's drawn in.
const PIECES: usize = 32;

/// What lights were looked for in: the Land's edits, its caves as they were, and the square of
/// `LOOK_EVERY_FT` the camera was in.
type LookedAt = ([u64; 2], u64, [i64; 2]);

/// The lights near that look like another, and whether it's night in the view.
#[derive(Default)]
pub(super) struct Lights {
    pub night: bool,
    pub(super) found: Checked<LookedAt, Vec<Crowded>>,
}

/// How many lights look like another, and why. None when none do.
fn says(count: usize) -> Option<String> {
    let who = match count {
        0 => return None,
        1 => "1 light ringed in red looks like another".into(),
        n => format!("{n} lights ringed in red look like others"),
    };
    let there = if count == 1 { "its" } else { "their" };
    Some(format!(
        "{who}: more than {CHANNELS} different lights reach {there} area"
    ))
}

/// The points of a ring of `radius` ft round `at`: level, or upright.
fn ring(at: [f64; 3], radius: f64, upright: bool) -> impl Iterator<Item = [f64; 3]> {
    (0..=PIECES).map(move |i| {
        let (sin, cos) = (i as f64 / PIECES as f64 * TAU).sin_cos();
        let [x, y, z] = at;
        match upright {
            true => [x + cos * radius, y + sin * radius, z],
            false => [x + cos * radius, y, z + sin * radius],
        }
    })
}

/// How big the ring round a light at `at` is in `view`, feet.
fn ring_ft(view: &Seen, at: [f64; 3]) -> f64 {
    RING_FT.max(RING_PX * view.feet_per_point([at[0], at[2]], at[1]))
}

impl EditScreen {
    /// What's looked for lights in now.
    pub(super) fn lit_round(&self) -> Option<LookedAt> {
        let (editing, fly) = (self.editing.as_ref()?, self.fly.as_ref()?);
        let square = |v: f32| (f64::from(v) / LOOK_EVERY_FT).floor() as i64;
        Some((
            editing.edits(),
            editing.terrain().caves_version(),
            [square(fly.at.x), square(fly.at.z)],
        ))
    }

    /// Looks for the lights near that look like another, on another thread, once what's there has
    /// settled.
    pub(super) fn keep_lights(&mut self, ctx: &egui::Context) {
        let (Some(round), Some(tiles)) = (self.lit_round(), &self.tiles) else {
            return;
        };
        if self.stroking || self.busy() {
            return;
        }
        let [x, z] = round.2.map(|n| (n as f64 + 0.5) * LOOK_EVERY_FT);
        self.lights.found.keep_up(ctx, round, || {
            let tiles = tiles.clone();
            Loading::start(ctx, move || Ok(crowded(&*tiles, x, z, ACTIVE_FT).0))
        });
    }

    fn crowded_lights(&self) -> &[Crowded] {
        match self.lights.found.have() {
            Some(Ok(found)) => found,
            _ => &[],
        }
    }

    /// The tick box for night.
    pub(super) fn night_box(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.lights.night, "Show night")
            .on_hover_text("Draws the Land at midnight, to judge its lights by");
    }

    /// How many lights look like another, if any do.
    pub(super) fn lights_note(&self) -> Option<String> {
        says(self.crowded_lights().len())
    }

    /// The sky the view's drawn under.
    pub(super) fn sky(&self) -> Sky {
        match self.lights.night {
            true => Sky::at(&sky_at(MIDNIGHT)),
            false => Sky::day(),
        }
    }

    /// Rings the lights that look like another, through whatever's before them, and says why by the
    /// pointer.
    pub(super) fn draw_lights(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        let Some(editing) = &self.editing else { return };
        let view = Seen::of(camera, rect, editing);
        for light in self.crowded_lights() {
            let radius = ring_ft(&view, light.source.at);
            for upright in [false, true] {
                let spots: Vec<_> = ring(light.source.at, radius, upright)
                    .map(|[x, y, z]| view.spot_at([x, z], y))
                    .collect();
                for ends in spots.windows(2) {
                    if let [Some(a), Some(b)] = ends {
                        painter.line_segment([*a, *b], Stroke::new(2.0, RED));
                    }
                }
            }
        }
        if let Some(at) = pointer
            && let Some(kinds) = self.light_at(&view, at)
        {
            let said = format!(
                "This light looks like another: {kinds} different lights reach its area, and only {CHANNELS} can look like themselves"
            );
            tip(painter, at, &said);
        }
    }

    /// How many kinds of light meet at the one ringed at `p` in `view`.
    fn light_at(&self, view: &Seen, p: egui::Pos2) -> Option<usize> {
        let on = |light: &&Crowded| {
            let [x, y, z] = light.source.at;
            let reach = ring_ft(view, light.source.at) / view.feet_per_point([x, z], y);
            view.spot_at([x, z], y)
                .is_some_and(|middle| f64::from(middle.distance(p)) <= reach)
        };
        self.crowded_lights().iter().find(on).map(|light| light.kinds)
    }
}

#[cfg(test)]
mod tests;
