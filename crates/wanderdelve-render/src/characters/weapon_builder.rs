//! Weapons and off-hand items, as the old client's `weapons.js` builds them, for their models:
//! low-poly and flat colored like the body, from the look's colors. Each is built round its grip,
//! at the origin, along +y: the line through the fist, toward the business end. Edges, a bow's
//! belly and a gun's sights face +z or -z, and a shield faces +x.

use std::collections::HashMap;

use super::look::Look;
use super::math::V3;
use super::mesh::{MeshOut, Paint, PathOpts, Ring, TubeOpts, Wear};
use wanderdelve_models::held::{Item, items_with};

/// The items a humanoid look holds, built, each placed as the game places them.
pub fn items(look: &Look) -> Vec<Item> {
    items_with(look, &weapon_mesh)
}

/// A bow's string, and a crossbow's.
const STRING: V3 = [0.86, 0.84, 0.78];

/// An item's corners and colors, three numbers to each, or None for no item. Blades are steel,
/// hafts and staves wood, fittings metal; a shield is painted and an orb or wand gem glows in
/// the paint color. `style` is fine, crude (dented and rusted) or savage (cruder still, with bone
/// spikes down its back).
pub fn weapon_mesh(kind: &str, colors: [V3; 4], style: &str) -> Option<(Vec<f64>, Vec<f64>)> {
    let out = painted_weapon(kind, colors.map(Paint::Rgb), style, false)?;
    Some((out.positions, out.colors))
}

/// An item's mesh as `weapon_mesh` makes it, its steel, wood, metal and paint painted with
/// `colors`; built `steady`, its wear is noted, not put on.
pub fn painted_weapon(kind: &str, colors: [Paint; 4], style: &str, steady: bool) -> Option<MeshOut> {
    super::look::held(kind)?;
    let [steel, wood, metal, paint] = colors;
    let grip = wood.shade(0.6);
    let mut out = MeshOut::new(HashMap::from([("weapon".to_string(), 0)]));
    out.steady = steady;
    let seed = kind.chars().fold(7i64, |h, ch| h * 31 + ch as i64);
    if style == "crude" || style == "savage" {
        out.wear = Some(Wear {
            style: style.into(),
            seed,
            jitter: if style == "savage" { 0.014 } else { 0.009 },
            holes: 0.0,
            spikes: 0.0,
            only: None,
        });
    }
    let bones = vec![("weapon".to_string(), 1.0)];
    let up = [0.0, 1.0, 0.0];
    let ring = |y: f64, rx: f64, rz: f64, z: f64| Ring::new([0.0, y, z], up, rx, rz, bones.clone());
    let capped = TubeOpts::default();
    let solid = |c: &Paint| {
        let c = c.clone();
        move |_: usize, _: f64| c.clone()
    };
    // A straight rod of `sides` from y0 to y1, radius r, its far end r1 round.
    let rod = |out: &mut MeshOut, y0: f64, y1: f64, r: f64, sides: usize, color: &Paint, r1: f64| {
        out.tube(
            &[ring(y0, r, r, 0.0), ring(y1, r1, r1, 0.0)],
            sides,
            &solid(color),
            &capped,
        );
    };
    // A flat plate `thick` across x, outlined by convex [z, y] points, centered `x` across.
    let plate = |out: &mut MeshOut, outline: &[[f64; 2]], thick: f64, color: &Paint, x: f64| {
        let side = |dx: f64| outline.iter().map(|&[z, y]| [x + dx, y, z]).collect::<Vec<V3>>();
        let (left, right) = (side(-thick / 2.0), side(thick / 2.0));
        let n = outline.len() as f64;
        let middle = [
            x,
            outline.iter().map(|p| p[1]).sum::<f64>() / n,
            outline.iter().map(|p| p[0]).sum::<f64>() / n,
        ];
        let paint = color.clone();
        for k in 1..outline.len() - 1 {
            out.face(
                [left[0], left[k], left[k + 1]],
                &paint,
                &bones,
                middle,
                None,
                false,
            );
            out.face(
                [right[0], right[k], right[k + 1]],
                &paint,
                &bones,
                middle,
                None,
                false,
            );
        }
        for k in 0..outline.len() {
            let k1 = (k + 1) % outline.len();
            out.face(
                [left[k], left[k1], right[k1]],
                &paint,
                &bones,
                middle,
                None,
                false,
            );
            out.face(
                [left[k], right[k1], right[k]],
                &paint,
                &bones,
                middle,
                None,
                false,
            );
        }
    };
    // A box from y0 to y1, `depth` front to back (z) and `width` across (x), centered at z.
    let cube = |out: &mut MeshOut, y0: f64, y1: f64, depth: f64, width: f64, color: &Paint, z: f64| {
        let outline = [
            [z - depth / 2.0, y0],
            [z + depth / 2.0, y0],
            [z + depth / 2.0, y1],
            [z - depth / 2.0, y1],
        ];
        plate(out, &outline, width, color, 0.0);
    };
    // A blade from y0 to a point at `tip`: diamond in section, its edges front and back.
    let blade = |out: &mut MeshOut, y0: f64, y1: f64, tip: f64, width: f64, thick: f64| {
        let rings = [
            ring(y0, thick, width, 0.0),
            ring(y1, thick * 0.8, width * 0.85, 0.0),
            ring(tip, 0.004, 0.004, 0.0),
        ];
        out.tube(&rings, 4, &solid(&steel), &capped);
    };
    // A crossguard reaching along the edges.
    let guard =
        |out: &mut MeshOut, y: f64, reach: f64| cube(out, y, y + 0.08, 2.0 * reach, 0.09, &metal, 0.0);
    // An axe blade ahead of a haft at y (behind it when `back`), `size` across, its edge curved.
    let axe_head = |out: &mut MeshOut, y: f64, size: f64, back: bool| {
        let mut outline = vec![
            [0.05, y + 0.1 * size],
            [0.05, y - 0.15 * size],
            [0.4 * size, y - 0.45 * size],
            [0.6 * size, y - 0.1 * size],
            [0.42 * size, y + 0.35 * size],
        ];
        if back {
            outline = outline.into_iter().map(|[z, yy]| [-z, yy]).rev().collect();
        }
        plate(out, &outline, 0.05, &steel, 0.0);
    };
    let o = &mut out;
    match kind {
        "sword" => {
            rod(o, -0.32, 0.1, 0.055, 6, &grip, 0.055);
            o.gem([0.0, -0.38, 0.0], 0.07, &metal, &bones);
            guard(o, 0.1, 0.26);
            blade(o, 0.18, 2.4, 2.75, 0.09, 0.03);
        }
        "greatsword" => {
            // A long grip for two hands, a broad guard and a blade nearly as long as a man is
            // tall.
            rod(o, -0.75, 0.12, 0.06, 6, &grip, 0.06);
            o.gem([0.0, -0.83, 0.0], 0.09, &metal, &bones);
            guard(o, 0.12, 0.4);
            blade(o, 0.2, 3.7, 4.3, 0.13, 0.035);
        }
        "axe" => {
            rod(o, -0.35, 1.95, 0.045, 6, &wood, 0.045);
            rod(o, 1.55, 1.95, 0.065, 6, &steel, 0.065);
            axe_head(o, 1.78, 0.9, false);
        }
        "greataxe" => {
            // Gripped low on a long haft, with a blade either side of the head.
            rod(o, -0.6, 3.7, 0.06, 6, &wood, 0.06);
            rod(o, 3.0, 3.6, 0.085, 6, &steel, 0.085);
            axe_head(o, 3.3, 1.25, false);
            axe_head(o, 3.3, 0.9, true);
            o.gem([0.0, 3.75, 0.0], 0.07, &metal, &bones);
        }
        "mace" => {
            // A flanged head: a ball with four fins.
            rod(o, -0.35, 1.6, 0.045, 6, &wood, 0.045);
            o.gem([0.0, -0.42, 0.0], 0.06, &metal, &bones);
            let rings = [
                ring(1.45, 0.06, 0.06, 0.0),
                ring(1.65, 0.16, 0.16, 0.0),
                ring(1.9, 0.16, 0.16, 0.0),
                ring(2.05, 0.05, 0.05, 0.0),
            ];
            o.tube(&rings, 6, &solid(&steel), &capped);
            cube(o, 1.52, 1.98, 0.5, 0.06, &steel, 0.0);
            cube(o, 1.52, 1.98, 0.06, 0.5, &steel, 0.0);
        }
        "maul" => {
            // A long haft and a heavy block of a head, its faces front and back.
            rod(o, -0.7, 3.4, 0.06, 6, &wood, 0.06);
            cube(o, 3.15, 3.65, 0.9, 0.42, &steel, 0.0);
            cube(o, 3.1, 3.7, 0.12, 0.46, &metal, 0.4);
            cube(o, 3.1, 3.7, 0.12, 0.46, &metal, -0.4);
        }
        "dagger" => {
            rod(o, -0.26, 0.06, 0.045, 6, &grip, 0.045);
            o.gem([0.0, -0.31, 0.0], 0.05, &metal, &bones);
            guard(o, 0.06, 0.13);
            blade(o, 0.14, 0.95, 1.15, 0.065, 0.022);
        }
        "fist" => {
            // A handle across the fist, in a frame whose crossbar carries three claws out past
            // the knuckles.
            let across = [0.0, 0.0, 1.0];
            let rings = [
                Ring::new([0.0, 0.0, -0.22], across, 0.04, 0.04, bones.clone()),
                Ring::new([0.0, 0.0, 0.22], across, 0.04, 0.04, bones.clone()),
            ];
            o.tube(&rings, 6, &solid(&grip), &capped);
            for z in [-0.23, 0.23] {
                cube(o, -0.06, 0.24, 0.04, 0.1, &metal, z);
            }
            cube(o, 0.2, 0.28, 0.5, 0.1, &metal, 0.0);
            for z in [-0.14, 0.0, 0.14] {
                let claw = [[z - 0.04, 0.26], [z + 0.04, 0.26], [z + 0.02, 0.85], [z, 1.05]];
                plate(o, &claw, 0.025, &steel, 0.0);
            }
        }
        "polearm" => {
            // A halberd: a spear point, an axe blade ahead and a hook behind.
            rod(o, -1.8, 4.5, 0.055, 6, &wood, 0.055);
            rod(o, 4.0, 4.55, 0.07, 6, &steel, 0.07);
            blade(o, 4.55, 4.9, 5.4, 0.08, 0.03);
            axe_head(o, 4.25, 1.0, false);
            plate(o, &[[-0.05, 4.2], [-0.05, 4.4], [-0.4, 4.15]], 0.04, &steel, 0.0);
        }
        "staff" => {
            let top = 3.6;
            rod(o, -2.4, top, 0.065, 6, &wood, 0.065);
            rod(o, -0.2, 0.2, 0.08, 6, &grip, 0.08);
            let rings = [
                ring(top - 0.05, 0.07, 0.07, 0.0),
                ring(top + 0.12, 0.12, 0.12, 0.0),
                ring(top + 0.25, 0.06, 0.06, 0.0),
            ];
            o.tube(&rings, 6, &solid(&metal), &capped);
            o.gem([0.0, top + 0.32, 0.0], 0.11, &steel, &bones);
        }
        "bow" => {
            // A curved stave, the grip foremost and the tips swept back. It has no string: a
            // still one would stay straight while the hand draws it back.
            let half = 2.0;
            let (mut points, mut radii) = (Vec::new(), Vec::new());
            for i in 0..=12 {
                let y = -half + (2.0 * half * f64::from(i)) / 12.0;
                let t = y / half;
                points.push([0.0, y, -0.4 * t * t]);
                radii.push(0.07 - 0.035 * t.abs());
            }
            let color = |band: usize, _: f64| {
                if band == 5 || band == 6 {
                    metal.clone()
                } else {
                    wood.clone()
                }
            };
            o.path(
                &points,
                &radii,
                5,
                &color,
                &|_| bones.clone(),
                &PathOpts::capped(),
            );
        }
        "crossbow" => {
            // A stock gripped behind the trigger, and a short steel bow across its front, strung
            // back.
            cube(o, -0.7, 1.7, 0.14, 0.12, &wood, 0.0);
            cube(o, -0.7, -0.2, 0.3, 0.13, &wood, 0.06);
            cube(o, 0.25, 0.4, 0.12, 0.05, &metal, 0.12);
            let (mut arms, mut radii) = (Vec::new(), Vec::new());
            for i in 0..=8 {
                let x = -0.85 + (1.7 * f64::from(i)) / 8.0;
                arms.push([x, 1.55 - 0.25 * (x / 0.85).powi(2), -0.05]);
                radii.push(0.05 - 0.02 * (x / 0.85).abs());
            }
            o.path(
                &arms,
                &radii,
                4,
                &solid(&steel),
                &|_| bones.clone(),
                &PathOpts::capped(),
            );
            for x in [-0.85, 0.85] {
                let points = [[x, 1.3, -0.05], [0.0, 0.9, -0.05]];
                o.path(
                    &points,
                    &[0.01, 0.01],
                    3,
                    &solid(&Paint::Rgb(STRING)),
                    &|_| bones.clone(),
                    &PathOpts::capped(),
                );
            }
        }
        "gun" => {
            // A blunderbuss: a steel barrel flaring at the muzzle, along a wooden stock.
            let rings = [
                ring(-0.05, 0.05, 0.05, -0.06),
                ring(1.9, 0.05, 0.05, -0.06),
                ring(2.2, 0.1, 0.1, -0.06),
                ring(2.25, 0.11, 0.11, -0.06),
            ];
            o.tube(&rings, 6, &solid(&steel), &capped);
            cube(o, -0.1, 1.6, 0.1, 0.1, &wood, 0.02);
            plate(
                o,
                &[[-0.02, 0.1], [0.12, 0.1], [0.3, -0.85], [-0.02, -0.85]],
                0.12,
                &wood,
                0.0,
            );
            cube(o, 1.0, 1.08, 0.13, 0.12, &metal, -0.02);
            cube(o, 0.25, 0.4, 0.1, 0.04, &metal, 0.1);
        }
        "wand" => {
            rod(o, -0.15, 0.95, 0.03, 5, &wood, 0.022);
            rod(o, -0.05, 0.05, 0.04, 5, &metal, 0.04);
            o.gem([0.0, 1.05, 0.0], 0.07, &paint, &bones);
        }
        "thrown" => {
            // A small throwing axe.
            rod(o, -0.2, 0.95, 0.035, 5, &wood, 0.035);
            axe_head(o, 0.82, 0.6, false);
        }
        "shield" => {
            // A heater shield painted on a metal backing, with a steel boss.
            let outline = |k: f64| {
                [
                    [-0.72, 0.85],
                    [-0.72, 0.15],
                    [-0.5, -0.5],
                    [0.0, -1.05],
                    [0.5, -0.5],
                    [0.72, 0.15],
                    [0.72, 0.85],
                ]
                .map(|[z, y]: [f64; 2]| [z * k, y * k])
            };
            plate(o, &outline(1.0), 0.06, &metal, 0.02);
            plate(o, &outline(0.88), 0.06, &paint, 0.05);
            o.gem([0.1, 0.05, 0.0], 0.13, &steel, &bones);
        }
        "orb" => {
            // A glowing orb in a metal cup.
            rod(o, -0.1, 0.2, 0.04, 5, &metal, 0.04);
            o.tube(
                &[ring(0.2, 0.05, 0.05, 0.0), ring(0.35, 0.14, 0.14, 0.0)],
                6,
                &solid(&metal),
                &capped,
            );
            let rings = [
                ring(0.3, 0.01, 0.01, 0.0),
                ring(0.36, 0.13, 0.13, 0.0),
                ring(0.5, 0.18, 0.18, 0.0),
                ring(0.64, 0.13, 0.13, 0.0),
                ring(0.7, 0.01, 0.01, 0.0),
            ];
            o.tube(&rings, 6, &solid(&paint), &capped);
        }
        _ => {}
    }
    if style == "savage" {
        spikes(&mut out, &bones);
    }
    Some(out)
}

/// Bone spikes out of the back of the far part of an item, its length running along +y.
fn spikes(out: &mut MeshOut, bones: &super::mesh::Bones) {
    out.wear = None;
    let points: Vec<V3> = out.positions.chunks(3).map(|p| [p[0], p[1], p[2]]).collect();
    let low = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let high = points.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    for t in [0.9, 0.76, 0.62] {
        let y = low + (high - low) * t;
        let near: Vec<&V3> = points
            .iter()
            .filter(|p| (p[1] - y).abs() < 0.06 * (high - low) + 0.02)
            .collect();
        if near.is_empty() {
            continue;
        }
        let back = near.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let length = 0.12 + 0.03 * (high - low);
        let path = [[0.0, y, back + 0.03], [0.0, y + length * 0.4, back - length]];
        let bone = |_: usize, _: f64| Paint::Rgb([0.85, 0.8, 0.64]);
        out.path(
            &path,
            &[length * 0.22, length * 0.02],
            5,
            &bone,
            &|_| bones.clone(),
            &PathOpts::capped(),
        );
    }
}
