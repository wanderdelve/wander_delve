//! Groups and patrols drawn on a scene page: each group a disc on its floor as wide as its aggro
//! radius, coloured by its difficulty and labelled, and each patrol its path with a faint band as
//! wide as its radius along it.

use std::f64::consts::TAU;

use crate::groups::{Difficulty, Group};
use crate::scene_page::{Face, Key, Label, Line, Scene};

/// How many sides a group's disc has.
const DISC_SIDES: usize = 32;
/// How far over its floor a group is drawn, ft, so it shows on the floor.
const LIFT_FT: f64 = 0.3;

/// A difficulty's colour, as a hue in degrees: green for easy to red for deadly.
pub fn difficulty_hue(d: Difficulty) -> f64 {
    match d {
        Difficulty::Easy => 125.0,
        Difficulty::Normal => 55.0,
        Difficulty::Hard => 28.0,
        Difficulty::Deadly => 0.0,
    }
}

/// A ring of `radius` round `at`, lifted LIFT_FT.
fn disc(at: [f64; 3], radius: f64) -> Vec<[f64; 3]> {
    (0..DISC_SIDES)
        .map(|i| {
            let a = TAU * i as f64 / DISC_SIDES as f64;
            [
                at[0] + radius * a.cos(),
                at[1] + LIFT_FT,
                at[2] + radius * a.sin(),
            ]
        })
        .collect()
}

/// Adds `groups` to `scene`, with a legend of the difficulties. `mass_name` names a mass by its id.
pub fn add_groups(scene: &mut Scene, groups: &[Group], mass_name: impl Fn(&str) -> String) {
    if groups.is_empty() {
        return;
    }
    for g in groups {
        let h = difficulty_hue(g.difficulty);
        let n = scene.labels.len();
        let patrol = g.is_patrol();
        let (a, on) = if patrol { (0.07, 0.25) } else { (0.3, 0.6) };
        let face = |pts: Vec<[f64; 3]>| Face {
            pts,
            fill: Some(format!("hsla({h:.0},80%,50%,{a})")),
            fill_on: Some(format!("hsla({h:.0},85%,55%,{on})")),
            edge: (!patrol).then(|| format!("hsla({h:.0},90%,65%,0.85)")),
            edge_on: Some(format!("hsla({h:.0},95%,80%,0.95)")),
            label: Some(n),
        };
        let points = g.points();
        for &p in &points {
            scene.faces.push(face(disc(p, g.radius)));
        }
        for leg in points.windows(2) {
            let [a, b] = [leg[0], leg[1]];
            let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
            let long = dx.hypot(dz);
            if long < 1e-6 {
                continue;
            }
            let (sx, sz) = (-dz / long * g.radius, dx / long * g.radius);
            let side = |p: [f64; 3], s: f64| [p[0] + sx * s, p[1] + LIFT_FT, p[2] + sz * s];
            scene.faces.push(face(vec![
                side(a, 1.0),
                side(b, 1.0),
                side(b, -1.0),
                side(a, -1.0),
            ]));
            let lift = |p: [f64; 3]| [p[0], p[1] + LIFT_FT, p[2]];
            scene.lines.push(Line {
                a: lift(a),
                b: lift(b),
                color: format!("hsl({h:.0},90%,65%)"),
                width: 2.0,
            });
        }
        let mut info = vec![
            format!("{}, aggro radius {} ft", g.difficulty.name(), g.radius),
            match g.masses.as_slice() {
                [] => "in no mass".to_string(),
                masses => {
                    let names: Vec<String> = masses.iter().map(|m| mass_name(m)).collect();
                    format!("in {}", names.join(", "))
                }
            },
        ];
        if !g.tags.is_empty() {
            info.push(format!("tags: {}", g.tags.join(", ")));
        }
        if let Some(note) = &g.note {
            info.push(note.clone());
        }
        let mut focus = Vec::new();
        for &p in &points {
            focus.extend(disc(p, g.radius));
        }
        scene.labels.push(Label {
            name: g.name.clone(),
            at: [g.at[0], g.at[1] + 2.0, g.at[2]],
            color: format!("hsl({h:.0},85%,75%)"),
            swatch: format!("hsl({h:.0},80%,50%)"),
            info,
            focus,
            note: match patrol {
                true => format!("patrol, {}", g.difficulty.name()),
                false => g.difficulty.name().to_string(),
            },
            order: g.at[1],
            hover: true,
        });
    }
    for d in Difficulty::ALL {
        scene.legend.push(Key {
            name: format!("{} group", d.name()),
            color: format!("hsl({:.0},80%,50%)", difficulty_hue(d)),
        });
    }
}
