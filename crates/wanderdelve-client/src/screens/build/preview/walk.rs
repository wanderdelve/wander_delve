//! Check headroom and the route through a plan at character height.
use super::{Color32, Face, Vec2, Vec3};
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

    pub fn draw(&mut self, ui: &mut egui::Ui, r: &egui::Response, faces: &[Face]) {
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
        let rot = glam::Mat3::from_rotation_x(-self.tilt) * turn.transpose();
        let eye = self.pos + Vec3::Y * EYE;
        let mut triangles = vec![];
        for f in faces {
            let p = f.at.map(|p| rot * (p - eye));
            if p.iter().all(|v| v.z >= -0.1) {
                continue;
            }
            let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let light = 0.32 + 0.68 * normal.dot(Vec3::new(-0.4, 0.75, 0.5)).abs();
            let [red, g, b] = (f.rgb * light).to_array().map(|x| (x.sqrt() * 255.) as u8);
            triangles.push((
                p.iter().map(|p| p.z).sum::<f32>(),
                p,
                Color32::from_rgb(red, g, b),
            ));
        }
        triangles.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut mesh = egui::Mesh::default();
        for (_, p, color) in triangles {
            let i = mesh.vertices.len() as u32;
            for v in clipped(p) {
                let xy = Vec2::new(v.x, -v.y) * r.rect.height() * 0.75 / -v.z;
                mesh.colored_vertex(r.rect.center() + xy, color);
            }
            for k in i + 2..mesh.vertices.len() as u32 {
                mesh.add_triangle(i, k - 1, k);
            }
        }
        ui.painter_at(r.rect).add(mesh);
        ui.label("WASD to walk. Drag to look around.");
        ui.label(format!("Floor height {:.1} ft", self.pos.y));
    }
}

/// Keep the part of a triangle in front of the camera's near plane.
fn clipped(tri: [Vec3; 3]) -> Vec<Vec3> {
    let mut poly = Vec::with_capacity(4);
    let mut a = tri[2];
    for b in tri {
        if (a.z < -0.1) != (b.z < -0.1) {
            poly.push(a.lerp(b, (-0.1 - a.z) / (b.z - a.z)));
        }
        if b.z < -0.1 {
            poly.push(b);
        }
        a = b;
    }
    poly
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
