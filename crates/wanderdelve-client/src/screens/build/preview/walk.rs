//! Check headroom and the route through a plan at character height.
use super::{Camera, Vec3, WALK_FOV};
use wanderdelve_ground::PlacedStructure;

const EYE: f32 = 5.5;
const STEP: f64 = 1.5;
pub(super) struct Walk {
    pub ground: PlacedStructure,
    pos: Vec3,
    yaw: f32,
    tilt: f32,
}

impl Walk {
    pub fn new(ground: PlacedStructure) -> Self {
        let mut z = 6.;
        while z < 60. && !ground.footholds(0., z, f64::INFINITY).is_empty() {
            z += 2.;
        }
        Self {
            ground,
            pos: Vec3::new(0., 0., z as f32),
            yaw: 0.,
            tilt: 0.,
        }
    }
    fn step(&mut self, delta: Vec3) {
        let p = self.pos + delta;
        let (x, z) = (p.x as f64, p.z as f64);
        let y = self.pos.y as f64;
        if self.ground.hits_trunk(x, z, 0.8, y + STEP, y + EYE as f64) {
            return;
        }
        let mut heights = self.ground.footholds(x, z, 50f64.to_radians().tan());
        if !self.ground.in_footprint(x, z) {
            heights.push(0.);
        }
        if let Some(h) = heights
            .into_iter()
            .filter(|h| *h <= y + STEP)
            .max_by(f64::total_cmp)
        {
            self.pos = Vec3::new(p.x, h as f32, p.z);
        }
    }

    /// Walks and looks about as the keys and the pointer say. Gives what's seen.
    pub fn draw(&mut self, ui: &mut egui::Ui, r: &egui::Response) -> Camera {
        use egui::Key;
        self.yaw -= r.drag_delta().x * 0.008;
        self.tilt = (self.tilt - r.drag_delta().y * 0.008).clamp(-1.4, 1.4);
        let turn = glam::Mat3::from_rotation_y(self.yaw);
        if !ui.ctx().egui_wants_keyboard_input() {
            let delta = ui.input(|i| {
                let key = |k| if i.key_down(k) { 1. } else { 0. };
                Vec3::new(key(Key::D) - key(Key::A), 0., key(Key::S) - key(Key::W)).normalize_or_zero()
                    * i.stable_dt.min(0.05)
                    * 10.
            });
            if delta != Vec3::ZERO {
                self.step(turn * delta);
                ui.ctx().request_repaint();
            }
        }
        ui.label("WASD to walk. Drag to look around.");
        ui.label(format!("Floor height {:.1} ft", self.pos.y));
        self.camera()
    }

    /// What's seen from where it stands.
    pub(super) fn camera(&self) -> Camera {
        Camera {
            at: self.pos + Vec3::Y * EYE,
            heading: self.yaw.to_degrees() - 180.,
            tilt: self.tilt.to_degrees(),
            fov: WALK_FOV,
            aspect: 1.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_edit::catalog_structures::{read_plan, starter_plan};
    #[test]
    fn walkthrough_crosses_the_door_but_stops_at_the_wall() {
        let plan = read_plan(starter_plan().as_object().unwrap()).unwrap();
        let ground = wanderdelve_ground::place(
            std::sync::Arc::new(wanderdelve_ground::prepare(&plan)),
            [0.; 3],
            0.,
        );
        let mut w = Walk::new(ground);
        for _ in 0..20 {
            w.step(-Vec3::Z * 0.5);
        }
        assert!(w.pos.z < 0.);
        for _ in 0..32 {
            w.step(Vec3::X * 0.5);
        }
        assert!(w.pos.x < 10.);
    }
}
