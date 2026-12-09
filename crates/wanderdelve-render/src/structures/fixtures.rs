//! A structure's light fixtures (the old client's `fixtureFaces`, with `world/structures/fixtures.js`
//! for where each one's light sits), each as a few small iron shapes round its light: a sconce's
//! bracket on its wall, a chandelier's ring on a chain from the walls' top, a brazier's bowl on its
//! stand, a candle, and a lamp on its chain. Their light waits for the renderer's lights.

use serde_json::Value;
use wanderdelve_ground::{Structure, StructureFloor, StructureLight};

use crate::structures::faces::Faces;
use crate::structures::shapes::prism;

/// What fixtures are made of, and a candle.
const METAL: &str = "ironPlate";
const WAX: &str = "plaster";
/// Half a chain's or a stand's width.
const CHAIN_FT: f64 = 0.12;

/// Where on each kind its light sits over its `up`, and how far out from its wall: a sconce's
/// flame stands out from its wall, a brazier's over its bowl, a candle's over its wick.
fn rise_and_out(kind: &str) -> (f64, f64) {
    match kind {
        "sconce" => (0.6, 0.7),
        "brazier" => (3.2, 0.0),
        "candle" => (0.4, 0.0),
        _ => (0.0, 0.0),
    }
}

/// Where a fixture's light sits, [x, y, z] in the structure's feet.
pub fn fixture_point(fixture: &StructureLight, floor: &StructureFloor) -> [f64; 3] {
    let (rise, out) = rise_and_out(&fixture.kind);
    let yaw = fixture.yaw.to_radians();
    [
        fixture.at[0] + yaw.sin() * out,
        floor.y + fixture.up + rise,
        fixture.at[1] + yaw.cos() * out,
    ]
}

/// A box `half` ft either side of [x, z], from `bottom` up to `top`.
fn post(faces: &mut Faces, surface: &Value, [x, z]: [f64; 2], half: f64, bottom: f64, top: f64) {
    let ring = vec![
        [x - half, z - half],
        [x + half, z - half],
        [x + half, z + half],
        [x - half, z + half],
    ];
    prism(faces, surface, &[vec![ring]], top, top - bottom);
}

/// A ring of `sides` sides `r` ft round [x, z], from `bottom` up to `top`.
fn drum(faces: &mut Faces, surface: &Value, [x, z]: [f64; 2], r: f64, bottom: f64, top: f64, sides: usize) {
    let ring = (0..sides)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / sides as f64;
            [x + r * t.cos(), z + r * t.sin()]
        })
        .collect();
    prism(faces, surface, &[vec![ring]], top, top - bottom);
}

/// Every fixture's shapes in a structure.
pub fn fixture_faces(faces: &mut Faces, structure: &Structure) {
    let (metal, wax) = (Value::from(METAL), Value::from(WAX));
    for floor in &structure.floors {
        let top = floor.y + floor.height;
        for fixture in &floor.lights {
            let [x, y, z] = fixture_point(fixture, floor);
            match fixture.kind.as_str() {
                "sconce" => {
                    let yaw = fixture.yaw.to_radians();
                    let back = [x - yaw.sin() * 0.6, z - yaw.cos() * 0.6];
                    post(faces, &metal, back, 0.15, y - 0.9, y - 0.3);
                    let mid = [(x + back[0]) / 2.0, (z + back[1]) / 2.0];
                    post(faces, &metal, mid, 0.1, y - 0.5, y - 0.35);
                    drum(faces, &metal, [x, z], 0.2, y - 0.5, y - 0.3, 6);
                }
                "chandelier" => {
                    post(faces, &metal, [x, z], CHAIN_FT, y + 0.2, top);
                    drum(faces, &metal, [x, z], 1.6, y - 0.1, y + 0.1, 12);
                    drum(faces, &metal, [x, z], 0.4, y - 0.3, y + 0.2, 8);
                }
                "brazier" => {
                    post(faces, &metal, [x, z], CHAIN_FT * 1.5, floor.y, y - 0.8);
                    drum(faces, &metal, [x, z], 1.0, y - 0.8, y - 0.2, 8);
                }
                "candle" => drum(faces, &wax, [x, z], 0.12, y - 0.5, y - 0.1, 6),
                "lamp" => {
                    post(faces, &metal, [x, z], CHAIN_FT, y + 0.4, top);
                    post(faces, &metal, [x, z], 0.35, y - 0.4, y + 0.4);
                }
                _ => {}
            }
        }
    }
}
