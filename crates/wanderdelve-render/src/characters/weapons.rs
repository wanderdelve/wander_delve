//! Weapons and off-hand items as someone holds them: each made from its model, painted with the
//! look's colors, and put on its bone, or where it's put away. Each is made round its grip, at the
//! origin, along +y: the line through the fist, toward the business end. `weapon_builder` builds
//! them, for their models.

use std::collections::HashMap;

use super::look::{Look, held_by};
use super::math::{V3, hex};
use super::mesh::{Paint, Wear};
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
/// as characterMesh.js's hold and sheathe place them, each made from its model in `models` (by
/// `<kind>-<style>`). One with no model isn't held, and that's said once.
pub fn items_from(look: &Look, models: &HashMap<String, super::gltf::Model>) -> Vec<Item> {
    let made = |kind: &str, colors: [V3; 4], style: &str| {
        let id = format!("{kind}-{style}");
        match models.get(&id) {
            Some(model) => Some(from_model(model, colors)),
            None => {
                static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
                let mut said = SAID.lock().expect("the warnings' lock");
                if !said.contains(&id) {
                    tracing::warn!("no package has the weapon {id}, so it isn't held");
                    said.push(id);
                }
                None
            }
        }
    };
    items_with(look, &made)
}

/// The items a look holds, placed as `items_from` places them, each item's corners and colors
/// made by `made` from its kind, its steel, wood, metal and paint colors, and its style.
pub fn items_with(look: &Look, made: &Made) -> Vec<Item> {
    [(look.weapon.as_str(), false), (look.offhand.as_str(), true)]
        .into_iter()
        .filter_map(|(kind, offhand)| hold(look, kind, offhand, made))
        .collect()
}

/// What makes an item's corners and colors, three numbers to each, from its kind, colors and
/// style: None for none.
pub type Made<'a> = dyn Fn(&str, [V3; 4], &str) -> Option<(Vec<f64>, Vec<f64>)> + 'a;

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

fn hold(look: &Look, kind: &str, offhand: bool, made: &Made) -> Option<Item> {
    let held = held_by(kind, offhand)?;
    let style = if offhand {
        &look.offhand_style
    } else {
        &look.weapon_style
    };
    let colors = held_colors(look, offhand);
    let (mut positions, colors) = made(kind, colors, style)?;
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
