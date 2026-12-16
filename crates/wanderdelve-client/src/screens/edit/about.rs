//! Walking about the Land being edited, at eye height and as play has it: the same speeds, jumps,
//! swimming and steep ground, over the ground, slabs, structures and caves, and stopped by trees
//! and objects, as they stand. The tools go on working. It stops when you fly or go somewhere else.

use egui::Key;
use glam::Vec3;

use super::EditScreen;
use crate::editor::footing::Footing;
use crate::walker::{Controls, WalkGround, Walker};

/// What the view tells you of walking about it.
pub const HINT: &str =
    "W S to walk  ·  A D or a right drag to turn  ·  Q E to sidestep  ·  Space jumps  ·  Escape stops";
/// How high your eyes are over your feet, feet.
const EYES_FT: f64 = 5.5;
/// The longest it moves you in one step, seconds, so a slow frame doesn't carry you through a wall.
const STEP_S: f64 = 1.0 / 30.0;

/// You, walking about.
pub(super) struct Walking {
    walker: Walker,
    footing: Footing,
    /// Where it last put the camera.
    put: Vec3,
}

fn eyes(at: [f64; 3]) -> Vec3 {
    Vec3::new(at[0] as f32, (at[1] + EYES_FT) as f32, at[2] as f32)
}

impl EditScreen {
    /// The button that starts and stops walking about.
    pub(super) fn walk_button(&mut self, ui: &mut egui::Ui) {
        let on = self.walking.is_some();
        if ui
            .add(egui::Button::selectable(on, "Walk about"))
            .on_hover_text("Walk over the Land from under the camera, as in play")
            .clicked()
        {
            self.walking = None;
            if !on {
                self.walk_from_here();
            }
        }
    }

    /// Stands you under the camera, or on the floor of the cave it's in.
    fn walk_from_here(&mut self) {
        let (Some(editing), Some(fly)) = (&mut self.editing, &mut self.fly) else {
            return;
        };
        let at = [fly.at.x, fly.at.y, fly.at.z].map(f64::from);
        let objects = editing.objects().ok();
        let mut footing = Footing::new(editing.terrain().clone(), objects, editing.slug());
        footing.look_round(at[0], at[2]);
        if footing.sample(at[0], at[2]).is_none() {
            self.problem = Some("There's no ground under the camera to walk on.".into());
            return;
        }
        self.problem = None;
        let walker = Walker::new(at, f64::from(fly.heading.to_radians()), &footing);
        fly.tilt = fly.tilt.max(-10.0);
        fly.at = eyes(walker.at);
        self.walking = Some(Walking {
            walker,
            footing,
            put: fly.at,
        });
    }

    /// Walks on for `dt` seconds by the keys held, taking the camera along. Gives whether you're
    /// walking about.
    pub(super) fn walk_on(&mut self, ui: &egui::Ui, dt: f64) -> bool {
        let (Some(w), Some(fly)) = (&mut self.walking, &mut self.fly) else {
            return false;
        };
        if fly.at != w.put {
            self.walking = None;
            return false;
        }
        let controls = match ui.ctx().egui_wants_keyboard_input() {
            true => Controls::default(),
            false => ui.input(|i| {
                let down = |keys: &[Key]| keys.iter().any(|&k| i.key_down(k));
                Controls {
                    forward: down(&[Key::W, Key::ArrowUp]),
                    back: down(&[Key::S, Key::ArrowDown]),
                    turn_left: down(&[Key::A, Key::ArrowLeft]),
                    turn_right: down(&[Key::D, Key::ArrowRight]),
                    strafe_left: down(&[Key::Q]),
                    strafe_right: down(&[Key::E]),
                    jump: down(&[Key::Space]),
                    down: false,
                    swim_pitch: f64::from(-fly.tilt.to_radians()),
                }
            }),
        };
        w.walker.yaw = f64::from(fly.heading.to_radians());
        w.footing.look_round(w.walker.at[0], w.walker.at[2]);
        let was = w.walker.at;
        let mut left = dt;
        while left > 0.0 {
            w.walker.step(left.min(STEP_S), &controls, &w.footing);
            left -= STEP_S;
        }
        fly.heading = (w.walker.yaw.to_degrees() as f32).rem_euclid(360.0);
        fly.at = eyes(w.walker.at);
        w.put = fly.at;
        let held = Controls {
            swim_pitch: 0.0,
            ..controls
        };
        if held != Controls::default() || w.walker.at != was {
            ui.ctx().request_repaint();
        }
        true
    }
}
