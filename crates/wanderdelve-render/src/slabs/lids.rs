//! Lids (the old client's `hullLids.js`): flat covers drawn only into depth where water would
//! show inside a boat, so the water and the sea are hidden behind them from above and below and
//! what's inside still shows, having been drawn first. A hull slab's lid is the part of its top
//! face under the water over its middle; a placed ship's is its hull's section at the water over
//! its anchor. Each is laid a little over the water's surface and again a little under it.

use std::collections::HashMap;

use wanderdelve_ground::{Placement, Slab, Structure, hull_facets};

type Vec3 = [f64; 3];

/// How far over and under the water's surface a lid's two layers are.
const LID_GAP_FT: f64 = 0.2;

/// The part of flat polygon `points` lower than `level`, cut where it crosses it, or none.
pub fn under(points: &[Vec3], level: f64) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (k, p) in points.iter().enumerate() {
        let q = points[(k + 1) % points.len()];
        let (pin, qin) = (p[1] < level, q[1] < level);
        if pin {
            out.push(*p);
        }
        if pin != qin {
            let t = (level - p[1]) / (q[1] - p[1]);
            out.push([p[0] + (q[0] - p[0]) * t, level, p[2] + (q[2] - p[2]) * t]);
        }
    }
    if out.len() >= 3 { out } else { Vec::new() }
}

fn key(p: [f64; 2]) -> [i64; 2] {
    p.map(|v| (v * 1e4).round() as i64)
}

/// Where triangles `facets` cross height `y`, as rings of [x, z]: their cuts chained end to end.
pub fn section(facets: &[[Vec3; 3]], y: f64) -> Vec<Vec<[f64; 2]>> {
    // Off any corner's height, so the plane never runs through one.
    let at = y + 1e-7;
    let mut segments = Vec::new();
    for tri in facets {
        let mut cut = Vec::new();
        for i in 0..3 {
            let (p, q) = (tri[i], tri[(i + 1) % 3]);
            if (p[1] < at) != (q[1] < at) {
                let t = (at - p[1]) / (q[1] - p[1]);
                cut.push([p[0] + (q[0] - p[0]) * t, p[2] + (q[2] - p[2]) * t]);
            }
        }
        if let [a, b] = cut[..]
            && key(a) != key(b)
        {
            segments.push([a, b]);
        }
    }
    let mut ends: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    for (k, s) in segments.iter().enumerate() {
        for p in s {
            ends.entry(key(*p)).or_default().push(k);
        }
    }
    let mut used = vec![false; segments.len()];
    let mut rings = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut ring = vec![segments[start][0]];
        let mut tip = segments[start][1];
        while key(tip) != key(ring[0]) {
            ring.push(tip);
            let Some(&next) = ends[&key(tip)].iter().find(|&&j| !used[j]) else {
                break;
            };
            used[next] = true;
            let [a, b] = segments[next];
            tip = if key(a) == key(tip) { b } else { a };
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    rings
}

/// A lid's two layers over and under `level`, across ring `points` of [x, z], as triangles' corners.
fn lid(points: &[[f64; 2]], level: f64, out: &mut Vec<[f32; 3]>) {
    let coords: Vec<f64> = points.iter().flat_map(|p| [p[0], p[1]]).collect();
    let tris = earcutr::earcut(&coords, &[], 2).unwrap_or_default();
    for y in [level + LID_GAP_FT, level - LID_GAP_FT] {
        for &k in &tris {
            let [x, z] = points[k];
            out.push([x as f32, y as f32, z as f32]);
        }
    }
}

/// Hull slab `slab`'s lid, with `water_at` the water's level at a point, or None where it's dry.
pub fn slab_lid(slab: &Slab, water_at: &dyn Fn(f64, f64) -> Option<f64>, out: &mut Vec<[f32; 3]>) {
    if !slab.hull {
        return;
    }
    let top = slab.face(&slab.outline);
    let n = top.len() as f64;
    let middle = top
        .iter()
        .fold([0.0, 0.0], |s, p| [s[0] + p[0] / n, s[1] + p[2] / n]);
    let Some(level) = water_at(middle[0], middle[1]) else {
        return;
    };
    let cut: Vec<[f64; 2]> = under(&top, level).iter().map(|p| [p[0], p[2]]).collect();
    if !cut.is_empty() {
        lid(&cut, level, out);
    }
}

/// A placed ship's lid, its hull cut at the water's level over its anchor, turned and moved where
/// it's placed.
pub fn ship_lid(
    placement: &Placement,
    plan: &Structure,
    water_at: &dyn Fn(f64, f64) -> Option<f64>,
    out: &mut Vec<[f32; 3]>,
) {
    let Some(hull) = plan.hull.as_ref().filter(|_| plan.kind == "ship") else {
        return;
    };
    let at = placement.at;
    let Some(level) = water_at(at[0], at[2]) else {
        return;
    };
    let (s, c) = placement.turn.to_radians().sin_cos();
    for ring in section(&hull_facets(hull), level - at[1]) {
        let placed: Vec<[f64; 2]> = ring
            .iter()
            .map(|&[x, z]| [at[0] + x * c - z * s, at[2] + x * s + z * c])
            .collect();
        lid(&placed, level, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_a_polygon_at_a_level() {
        let square = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 10.0],
            [0.0, 10.0, 10.0],
        ];
        let cut = under(&square, 5.0);
        assert_eq!(
            cut,
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 5.0, 5.0],
                [0.0, 5.0, 5.0]
            ]
        );
        assert!(under(&square, -1.0).is_empty());
    }

    #[test]
    fn a_hull_slab_under_the_water_has_a_lid_over_and_under_it() {
        let slab: Slab = Slab::read(serde_json::json!({
            "at": [0, -3, 0], "turn": [0, 0, 0], "outline": [[0, 0], [10, 0], [10, 20], [0, 20]],
            "thickness": 1, "hull": true
        }))
        .unwrap();
        let mut out = Vec::new();
        slab_lid(&slab, &|_, _| Some(0.0), &mut out);
        assert_eq!(out.len(), 12);
        assert!(out[..6].iter().all(|p| p[1] == 0.2) && out[6..].iter().all(|p| p[1] == -0.2));
        out.clear();
        slab_lid(&slab, &|_, _| None, &mut out);
        let mut over = slab.clone();
        over.at[1] = 3.0;
        slab_lid(&over, &|_, _| Some(0.0), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn a_ships_lid_is_its_hull_at_the_waterline_where_its_placed() {
        let plan: Structure = serde_json::from_value(serde_json::json!({
            "id": "s", "kind": "ship", "hull": {"shape": "carrack", "scale": 1},
            "floors": []
        }))
        .unwrap();
        let plan = crate::structures::themes::stock_worn(plan);
        let placement = Placement {
            at: [100.0, 5.0, 50.0],
            turn: 90.0,
            ..Default::default()
        };
        let mut out = Vec::new();
        ship_lid(&placement, &plan, &|_, _| Some(5.0), &mut out);
        assert!(!out.is_empty());
        let xs: Vec<f32> = out.iter().map(|p| p[0]).collect();
        let zs: Vec<f32> = out.iter().map(|p| p[2]).collect();
        let spread = |v: &[f32]| {
            v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
        };
        // Turned a quarter, its length runs along z.
        assert!(spread(&zs) > spread(&xs) * 2.0, "{} {}", spread(&xs), spread(&zs));
        assert!(
            out.iter()
                .all(|p| (p[1] - 5.2).abs() < 1e-4 || (p[1] - 4.8).abs() < 1e-4)
        );
        out.clear();
        ship_lid(&placement, &plan, &|_, _| None, &mut out);
        assert!(out.is_empty());
    }
}
