//! Weapons and off-hand items, as the old client's `weapons.js` makes them: low-poly and flat
//! colored like the body, from the look's colors. Each is built round its grip, at the origin,
//! along +y: the line through the fist, toward the business end. Edges, a bow's belly and a gun's
//! sights face +z or -z, and a shield faces +x. `hold` puts each on its bone, or where it's put
//! away.

use std::collections::HashMap;

use super::look::{Look, held_by};
use super::math::{V3, hex};
use super::mesh::{MeshOut, Paint, PathOpts, Ring, TubeOpts, Wear};
use super::quat::{Quat, frame, unit, unit_vectors};

/// Where a fist grips a weapon on its hand bone, in feet for a 6 ft body, in the bone's frame.
const IN_HAND: V3 = [0.0, -0.3, 0.02];
const DOWN_AHEAD: V3 = [0.0, -0.38, 0.92];

/// Where an item's grip sits on its bone, in feet for a 6 ft body: a blade's slid on through the
/// fist toward its tip so the guard clears the fingers, a fist weapon's handle across the fist,
/// and a shield strapped across the outside of the forearm.
pub fn grip_at(kind: &str) -> V3 {
    match kind {
        "sword" | "dagger" => {
            let length = DOWN_AHEAD.iter().map(|v| v * v).sum::<f64>().sqrt();
            [0, 1, 2].map(|i| IN_HAND[i] + DOWN_AHEAD[i] / length * 0.09)
        }
        "fist" => [0.0, -0.22, 0.0],
        "shield" => [0.17, -0.85, 0.0],
        _ => IN_HAND,
    }
}

/// Where an item is put away: across the back, or at a hip on a side ("l" or "r"), with the way
/// its +y points and its front.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheath {
    pub back: bool,
    pub side: &'static str,
    pub toward: V3,
    pub front: V3,
}

/// Where an item's put away: one-handed items at a hip, the side away from their hand for a cross
/// draw, and the rest across the back, blades hilt up and hafted weapons head up over the right
/// shoulder, all lying flat. None for no item.
pub fn sheath_of(kind: &str, offhand: bool) -> Option<Sheath> {
    let held = super::look::held(kind)?;
    const HILT_UP: (V3, V3) = ([0.5, -0.85, 0.0], [0.85, 0.5, 0.0]);
    const HEAD_UP: (V3, V3) = ([-0.45, 0.9, 0.0], [0.9, 0.45, 0.0]);
    let back = match kind {
        "greatsword" => Some(HILT_UP),
        "greataxe" | "maul" | "polearm" | "staff" => Some(HEAD_UP),
        "bow" => Some(([-0.5, 0.85, 0.0], [0.85, 0.5, 0.0])),
        "crossbow" | "gun" => Some(([-0.5, 0.85, 0.0], [0.0, 0.0, -1.0])),
        "shield" => Some(([0.0, 1.0, 0.0], [1.0, 0.0, 0.0])),
        _ => None,
    };
    if let Some((toward, front)) = back {
        return Some(Sheath {
            back: true,
            side: "",
            toward,
            front,
        });
    }
    let side = if offhand || held.bone == "hand_l" {
        "r"
    } else {
        "l"
    };
    let flip = if side == "r" { -1.0 } else { 1.0 };
    Some(Sheath {
        back: false,
        side,
        toward: [0.12 * flip, -0.8, -0.55],
        front: [0.0, -0.55, 0.8],
    })
}

/// An item's colors: steel, wood, metal and paint. They're the look's, unless the item has its own
/// [main, trim]: main its blade and a shield's paint or gem, trim its haft and fittings.
/// A look's main hand item's steel, wood, metal and paint colors.
pub fn weapon_mesh_colors(look: &Look) -> [V3; 4] {
    held_colors(look, false)
}

fn held_colors(look: &Look, offhand: bool) -> [V3; 4] {
    let color = |name: &str| {
        look.colors
            .iter()
            .find(|(n, _)| n == name)
            .map_or([0.5; 3], |(_, c)| hex(c))
    };
    let own = if offhand {
        &look.offhand_colors
    } else {
        &look.weapon_colors
    };
    match own {
        Some([main, trim]) => [hex(main), hex(trim), hex(trim), hex(main)],
        None => [color("steel"), color("wood"), color("metal"), color("primary")],
    }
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

/// An item someone holds: its corners and colors, in its own frame, and the bone it rides on with
/// the place and turn it rides at, in hand and put away.
#[derive(Debug, Clone)]
pub struct Item {
    pub positions: Vec<f64>,
    pub colors: Vec<f64>,
    pub in_hand: Place,
    pub away: Place,
}

/// Where an item rides: on a bone, at a place in the bone's frame, turned by a quaternion
/// (x, y, z, w).
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub bone: &'static str,
    pub at: V3,
    pub turn: Quat,
}

/// The items a humanoid look holds, its weapon's and its off hand's, each in hand and put away,
/// as characterMesh.js's hold and sheathe place them, built: what their models are made from.
pub fn items(look: &Look) -> Vec<Item> {
    held(look, None)
}

/// The items a humanoid look holds, as `items` gives them, each made from its model in `models`
/// (by `<kind>-<style>`). One with no model isn't held, and that's said once.
pub fn items_from(look: &Look, models: &HashMap<String, super::gltf::Model>) -> Vec<Item> {
    held(look, Some(models))
}

/// The items a look holds, from `models` if given, built otherwise.
fn held(look: &Look, models: Option<&HashMap<String, super::gltf::Model>>) -> Vec<Item> {
    [(look.weapon.as_str(), false), (look.offhand.as_str(), true)]
        .into_iter()
        .filter_map(|(kind, offhand)| hold(look, kind, offhand, models))
        .collect()
}

/// An item's corners and colors from its model, its steel, wood, metal and paint painted with
/// `colors`, and worn as its model says.
pub fn from_model(model: &super::gltf::Model, colors: [V3; 4]) -> (Vec<f64>, Vec<f64>) {
    let paints: Vec<Paint> = model.extras["paints"]
        .as_array()
        .into_iter()
        .flatten()
        .map(super::assemble::paint_of)
        .collect();
    let wears: Vec<Wear> = model.extras["wears"]
        .as_array()
        .into_iter()
        .flatten()
        .map(super::assemble::wear_of)
        .collect();
    let color_of = |area: &str| match area {
        "steel" => colors[0],
        "wood" => colors[1],
        "metal" => colors[2],
        _ => colors[3],
    };
    let (mut positions, mut rgb) = (Vec::new(), Vec::new());
    for part in &model.parts {
        for face in 0..part.positions.len() / 9 {
            let c0 = face * 3;
            // Snapped to a millionth of a foot, the builder's round numbers come back as it had them,
            // so dents hash as they did.
            let mut corners: [V3; 3] =
                [0, 1, 2].map(|k| [0, 1, 2].map(|j| super::mesh::unfloat(part.positions[(c0 + k) * 3 + j])));
            let mut color = match paints.get(part.paints[c0] as usize) {
                Some(Paint::Rgb(c)) => *c,
                Some(Paint::Area(a, tone)) => color_of(a).map(|v| v * tone),
                Some(Paint::Tinted(a, shares)) => {
                    let c = color_of(a);
                    [0, 1, 2].map(|i| c[i] * shares[i])
                }
                None => [0.5; 3],
            };
            if let Some(wear) = part
                .wears
                .get(c0)
                .and_then(|&w| wears.get((w as usize).checked_sub(1)?))
            {
                let mid = super::math::middle(&corners);
                color = super::mesh::worn(color, &wear.style, super::math::hash_at(&mid, wear.seed + 1));
                corners = super::mesh::dent(corners, wear);
            }
            for q in corners {
                positions.extend(q);
                rgb.extend(color);
            }
        }
    }
    (positions, rgb)
}

fn hold(
    look: &Look,
    kind: &str,
    offhand: bool,
    models: Option<&HashMap<String, super::gltf::Model>>,
) -> Option<Item> {
    let held = held_by(kind, offhand)?;
    let style = if offhand {
        &look.offhand_style
    } else {
        &look.weapon_style
    };
    let colors = held_colors(look, offhand);
    let id = format!("{kind}-{style}");
    let (mut positions, colors) = match models {
        None => weapon_mesh(kind, colors, style)?,
        Some(models) => match models.get(&id) {
            Some(model) => from_model(model, colors),
            None => {
                static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
                let mut said = SAID.lock().expect("the warnings' lock");
                if !said.contains(&id) {
                    tracing::warn!("no package has the weapon {id}, so it isn't held");
                    said.push(id);
                }
                return None;
            }
        },
    };
    let size = item_size(look.height);
    positions.iter_mut().for_each(|v| *v *= size);
    let s = look.height / 6.0;
    let in_hand = Place {
        bone: held.bone,
        at: grip_at(kind).map(|v| v * s),
        turn: unit_vectors([0.0, 1.0, 0.0], unit(held.toward)),
    };
    let away = sheathe(look, &sheath_of(kind, offhand)?, &positions);
    Some(Item {
        positions,
        colors,
        in_hand,
        away,
    })
}

/// How big an item is in the hands of someone `height` ft tall, against a 6 ft body's: it shrinks
/// and grows with them, but only partly, so a short person's greatsword is still a big weapon.
pub fn item_size(height: f64) -> f64 {
    (height / 6.0).sqrt()
}

/// Hangs an item at a hip, its grip just above the belt, or centered across the back, just clear
/// of the body as body.js sizes it.
fn sheathe(look: &Look, sheath: &Sheath, positions: &[f64]) -> Place {
    let s = look.height / 6.0;
    let thick = 0.85 + 0.4 * look.build;
    let y = unit(sheath.toward);
    let turn = frame(sheath.toward, sheath.front);
    if !sheath.back {
        let out = (0.64 * (1.0 + 0.4 * (look.hips - 0.5)) * thick + 0.05)
            * if sheath.side == "l" { 1.0 } else { -1.0 };
        return Place {
            bone: "pelvis",
            at: [out * s, 0.3 * s, 0.12 * s],
            turn,
        };
    }
    // The item's middle, along its length, goes to the middle of the back.
    let ys = positions.iter().skip(1).step_by(3);
    let low = ys.clone().fold(f64::INFINITY, |a, &b| a.min(b));
    let high = ys.fold(f64::NEG_INFINITY, |a, &b| a.max(b));
    let back = [0.0, -0.1 * s, -(0.43 * thick + 0.08) * s];
    let k = -(low + high) / 2.0;
    Place {
        bone: "spine_03",
        at: [back[0] + y[0] * k, back[1] + y[1] * k, back[2] + y[2] * k],
        turn,
    }
}
