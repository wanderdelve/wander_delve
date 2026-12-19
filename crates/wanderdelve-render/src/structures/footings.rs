//! What a placed structure stands on (the old client's `foundationFaces`, `kerbFaces`,
//! `plinthFaces` and `stiltFaces`), made for each placement, as the ground under each differs: on a
//! solid foundation, a band along its ground floors' edges from their undersides down past the
//! lowest ground along them, a kerb holding the ground back where it stands over a floor, and its
//! plinth; on stilts, its posts down into the ground.

use serde_json::Value;
use wanderdelve_ground::{
    LowerWay, PLINTH_EDGE_FT, Structure, ground_top, grown_points, lower_ways, outline_points, plinth_parts,
    stands_on_ground, stilt_posts,
};

use crate::structures::edges::rail_surface;
use crate::structures::faces::Faces;
use crate::structures::shapes::{Polygon, difference, intersection, prism, rings};
use crate::structures::themes::theme_in;

/// How far either side of its floor's edge a foundation reaches.
const FOUNDATION_HALF_FT: f64 = 0.5;
/// How far under the lowest ground along its outer face a foundation reaches, out of sight, so no
/// gap shows under it where the ground's drawn coarser than it's read.
const FOUNDATION_DEEP_FT: f64 = 4.0;
/// How far apart the ground's looked at along a foundation's outer face.
const GROUND_STEP_FT: f64 = 1.0;
/// How far either side of its floor's edge a kerb reaches, inside the thinnest wall.
const KERB_HALF_FT: f64 = 0.25;
/// How far over the ground a kerb reaches, so no sliver shows between them.
const KERB_OVER_FT: f64 = 0.1;

/// A ring's corners with points every GROUND_STEP_FT along its edges between them.
fn stepped(ring: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for (n, &a) in ring.iter().enumerate() {
        let b = ring[(n + 1) % ring.len()];
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / GROUND_STEP_FT)
            .ceil()
            .max(1.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// Whether any of an outline's corners is on a ring's edges.
fn touches(ring: &[[f64; 2]], outline: &[[f64; 2]]) -> bool {
    outline.iter().any(|&[x, z]| {
        ring.iter().enumerate().any(|(n, &a)| {
            let b = ring[(n + 1) % ring.len()];
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dz * dz;
            let t = if l2 > 0.0 {
                (((x - a[0]) * dx + (z - a[1]) * dz) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (x - a[0] - dx * t).hypot(z - a[1] - dz * t) < 0.6
        })
    })
}

/// What's under a structure's ground floors, which its foundation keeps out of: its lower floors'
/// outlines, such as a cellar's, and their heights, and the ways out of them.
struct Under {
    floors: Vec<(Vec<[f64; 2]>, f64)>,
    ways: Vec<LowerWay>,
}

impl Under {
    /// Draws `band` from `top` down to `bottom`, but for what's in the lower floors or their ways
    /// out.
    fn prism(&self, faces: &mut Faces, surface: &Value, band: &[Polygon], top: f64, bottom: f64) {
        let floors = self.floors.iter().filter(|f| f.1 < top).map(|f| f.0.clone());
        let ways: Vec<&LowerWay> = self
            .ways
            .iter()
            .filter(|w| w.low < top && bottom < w.high)
            .collect();
        let floors: Vec<_> = floors.collect();
        let mut cuts = floors.clone();
        cuts.extend(ways.iter().map(|w| w.outline.clone()));
        if cuts.is_empty() {
            return prism(faces, surface, band, top, top - bottom);
        }
        let solid = difference(&rings(band), &cuts);
        prism(faces, surface, &solid, top, top - bottom);
        // Over and under each way out.
        let outside = rings(&difference(&rings(band), &floors));
        for way in ways {
            let here = intersection(&outside, std::slice::from_ref(&way.outline));
            for (high, low) in [(top, way.high), (way.low, bottom)] {
                if high - low > 0.01 {
                    prism(faces, surface, &here, high, high - low);
                }
            }
        }
    }
}

/// What structure `s` stands on, in its own feet, `height_at(x, z)` the ground's height under a
/// point of it over its anchor, or None for none.
pub fn footing_faces(faces: &mut Faces, s: &Structure, height_at: &dyn Fn(f64, f64) -> Option<f64>) {
    let outside = theme_in(s.looks, &s.theme);
    if let Some(stilts) = stilt_posts(s) {
        let surface = rail_surface(outside);
        let h = stilts.half;
        for &[x, z] in &stilts.posts {
            let corners = vec![[x - h, z - h], [x + h, z - h], [x + h, z + h], [x - h, z + h]];
            let lowest = corners
                .iter()
                .filter_map(|&[px, pz]| height_at(px, pz))
                .fold(None, |low: Option<f64>, h| Some(low.map_or(h, |l| l.min(h))))
                .map_or(0.0, |h| h - FOUNDATION_DEEP_FT);
            if lowest < stilts.top - 1e-9 {
                prism(faces, &surface, &[vec![corners]], stilts.top, stilts.top - lowest);
            }
        }
    }
    if !stands_on_ground(s) {
        return;
    }
    let surface = &outside.foundation;
    let top_y = ground_top(s);
    let plinth = plinth_parts(s);
    let past = plinth.as_ref().map_or(0.0, |(out, _)| *out) + FOUNDATION_HALF_FT;
    let under = Under {
        floors: s
            .floors
            .iter()
            .filter(|f| f.y < top_y)
            .flat_map(|f| f.areas.iter().map(|a| (outline_points(a), f.y)))
            .collect(),
        ways: lower_ways(s, past),
    };
    for floor in s.floors.iter().filter(|f| f.y == top_y && !f.areas.is_empty()) {
        let top = floor.y - s.floor_thickness(floor);
        for area in &floor.areas {
            let ring = outline_points(area);
            let outer = grown_points(&ring, FOUNDATION_HALF_FT);
            let Some(lowest) = stepped(&outer)
                .iter()
                .filter_map(|&[x, z]| height_at(x, z))
                .min_by(f64::total_cmp)
            else {
                continue;
            };
            let bottom = lowest - FOUNDATION_DEEP_FT;
            if lowest < top - 0.05 {
                let band = difference(
                    std::slice::from_ref(&outer),
                    &[grown_points(&ring, -FOUNDATION_HALF_FT)],
                );
                under.prism(faces, surface, &band, top, bottom);
            }
            kerb_faces(faces, surface, &ring, floor.y, top, height_at);
            if let Some((out, steps)) = &plinth {
                let band = difference(
                    &[grown_points(&ring, *out)],
                    &[grown_points(&ring, -PLINTH_EDGE_FT)],
                );
                under.prism(faces, surface, &band, floor.y, bottom);
                for step in steps {
                    if step.top <= lowest || !touches(&ring, &step.outline) {
                        continue;
                    }
                    prism(
                        faces,
                        surface,
                        &[vec![step.outline.clone()]],
                        step.top,
                        step.top - bottom,
                    );
                }
            }
        }
    }
}

/// Where the ground along a floor's edge stands over the floor, a kerb up from the floor to it,
/// down to `under`, so the edge of the hole the ground has inside the footprint doesn't show.
fn kerb_faces(
    faces: &mut Faces,
    surface: &Value,
    ring: &[[f64; 2]],
    floor_y: f64,
    under: f64,
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
) {
    let (inner, outer) = (
        grown_points(ring, -KERB_HALF_FT),
        grown_points(ring, KERB_HALF_FT),
    );
    for n in 0..ring.len() {
        let m = (n + 1) % ring.len();
        let steps = ((ring[m][0] - ring[n][0]).hypot(ring[m][1] - ring[n][1]) / GROUND_STEP_FT)
            .ceil()
            .max(1.0) as usize;
        let at = |line: &[[f64; 2]], k: usize| {
            let t = k as f64 / steps as f64;
            [
                line[n][0] + (line[m][0] - line[n][0]) * t,
                line[n][1] + (line[m][1] - line[n][1]) * t,
            ]
        };
        let tops: Vec<f64> = (0..=steps)
            .map(|k| {
                let [x, z] = at(ring, k);
                height_at(x, z).unwrap_or(f64::NEG_INFINITY) + KERB_OVER_FT
            })
            .collect();
        for k in 0..steps {
            if tops[k].max(tops[k + 1]) <= floor_y + KERB_OVER_FT + 0.05 {
                continue;
            }
            let (y0, y1) = (tops[k].max(floor_y), tops[k + 1].max(floor_y));
            let (i0, i1, o0, o1) = (at(&inner, k), at(&inner, k + 1), at(&outer, k), at(&outer, k + 1));
            let length = (i1[0] - i0[0]).hypot(i1[1] - i0[1]);
            let out = [o0[0] - i0[0], 0.0, o0[1] - i0[1]];
            let along = [i1[0] - i0[0], 0.0, i1[1] - i0[1]];
            let sides = [
                (o0, y0, o1, y1, out),
                (i0, y0, i1, y1, out.map(|v| -v)),
                (i0, y0, o0, y0, along.map(|v| -v)),
                (i1, y1, o1, y1, along),
            ];
            for (a, ya, b, yb, facing) in sides {
                let width = (b[0] - a[0]).hypot(b[1] - a[1]);
                faces.quad(
                    surface,
                    [
                        [a[0], ya, a[1]],
                        [b[0], yb, b[1]],
                        [b[0], under, b[1]],
                        [a[0], under, a[1]],
                    ],
                    [[0.0, 0.0], [width, 0.0], [width, under - yb], [0.0, under - ya]],
                    facing,
                );
            }
            faces.quad(
                surface,
                [
                    [i0[0], y0, i0[1]],
                    [i1[0], y1, i1[1]],
                    [o1[0], y1, o1[1]],
                    [o0[0], y0, o0[1]],
                ],
                [
                    [0.0, 0.0],
                    [length, 0.0],
                    [length, 2.0 * KERB_HALF_FT],
                    [0.0, 2.0 * KERB_HALF_FT],
                ],
                [0.0, 1.0, 0.0],
            );
        }
    }
}
