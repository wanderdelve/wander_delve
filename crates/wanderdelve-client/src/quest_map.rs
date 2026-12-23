//! What the map shows of your quests, as the old client's `questMap.js` has it: the quests the
//! tracker shows and the one picked in the open quest log. For each, the areas its quest drew,
//! smoothed, or with none, a grey ? where it's handed in; once it's ready, only a yellow ? there,
//! as the marks over NPCs' heads have it. Only what's on your continent shows. What's off the map
//! gets an arrow at its edge pointing to it, and hovering a quest's mark or area names it.

use egui::{Pos2, Rect};
use wanderdelve_protocol::messages::QuestEntry;

/// How many times an area's corners are cut.
const SMOOTH_PASSES: usize = 3;
/// How far in from the map's edge its arrows sit, in points.
pub const EDGE_PX: f32 = 26.0;
/// How near a mark's middle the pointer has to be to be over it, in points.
const SPOT_PX: f32 = 14.0;

/// A quest as the map draws it: its name, its areas' loops and its hand-in spots, [x, z] in feet,
/// each spot ready or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub areas: Vec<Vec<[f64; 2]>>,
    pub spots: Vec<([f64; 2], bool)>,
}

/// A closed loop with its corners cut, a quarter and three quarters along each side, `passes`
/// times over.
pub fn smooth_loop(points: &[[f64; 2]], passes: usize) -> Vec<[f64; 2]> {
    let mut out = points.to_vec();
    for _ in 0..passes {
        out = (0..out.len())
            .flat_map(|k| {
                let ([x, z], [nx, nz]) = (out[k], out[(k + 1) % out.len()]);
                [
                    [x * 0.75 + nx * 0.25, z * 0.75 + nz * 0.25],
                    [x * 0.25 + nx * 0.75, z * 0.25 + nz * 0.75],
                ]
            })
            .collect();
    }
    out
}

/// What the map draws of quest `q` on `continent`, or None with nothing to draw.
pub fn shown(q: &QuestEntry, continent: &str) -> Option<Shown> {
    let hand_ins = |ready: bool| -> Vec<([f64; 2], bool)> {
        q.map
            .spots
            .iter()
            .filter(|s| s.continent == continent && s.kind == "turnIn" && s.at.len() >= 2)
            .map(|s| ([s.at[0], s.at[1]], ready))
            .collect()
    };
    let (areas, spots) = if q.ready {
        (Vec::new(), hand_ins(true))
    } else {
        let areas: Vec<Vec<[f64; 2]>> = q
            .map
            .areas
            .iter()
            .filter(|a| a.continent == continent && a.points.len() >= 3)
            .map(|a| {
                let points: Vec<[f64; 2]> = a
                    .points
                    .iter()
                    .filter(|p| p.len() >= 2)
                    .map(|p| [p[0], p[1]])
                    .collect();
                smooth_loop(&points, SMOOTH_PASSES)
            })
            .collect();
        let spots = if areas.is_empty() {
            hand_ins(false)
        } else {
            Vec::new()
        };
        (areas, spots)
    };
    (!areas.is_empty() || !spots.is_empty()).then(|| Shown {
        id: q.id.clone(),
        name: q.name.clone(),
        areas,
        spots,
    })
}

/// The quests the map shows on `continent`: the first `tracked` of `log`, as the tracker has
/// them, and `picked`.
pub fn on_map(log: &[QuestEntry], tracked: usize, picked: Option<&str>, continent: &str) -> Vec<Shown> {
    log.iter()
        .enumerate()
        .filter(|(k, q)| *k < tracked || Some(q.id.as_str()) == picked)
        .filter_map(|(_, q)| shown(q, continent))
        .collect()
}

/// Where an arrow at the edge of `rect` points to `p`, along the line from its middle: where it
/// sits and its angle, or None when `p`'s inside.
pub fn edge_arrow(rect: Rect, p: Pos2) -> Option<(Pos2, f32)> {
    if rect.contains(p) {
        return None;
    }
    let d = p - rect.center();
    let t = ((rect.width() / 2.0 - EDGE_PX) / d.x.abs()).min((rect.height() / 2.0 - EDGE_PX) / d.y.abs());
    Some((rect.center() + d * t, d.y.atan2(d.x)))
}

/// Whether `p` is inside a closed loop of points.
pub fn inside(points: &[Pos2], p: Pos2) -> bool {
    let mut within = false;
    let mut m = points.len().wrapping_sub(1);
    for (k, a) in points.iter().enumerate() {
        let b = points[m];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            within = !within;
        }
        m = k;
    }
    within
}

/// The names of the quests whose marks or areas are under `p`, marks first, `to_screen` giving
/// a place in feet on the map.
pub fn under(quests: &[Shown], p: Pos2, to_screen: impl Fn([f64; 2]) -> Pos2) -> Vec<String> {
    let on_spot = |q: &Shown| {
        q.spots
            .iter()
            .any(|(at, _)| to_screen(*at).distance(p + egui::vec2(0.0, 8.0)) < SPOT_PX)
    };
    let in_area = |q: &Shown| {
        q.areas
            .iter()
            .any(|a| inside(&a.iter().map(|at| to_screen(*at)).collect::<Vec<_>>(), p))
    };
    let spots = quests.iter().filter(|q| on_spot(q));
    let areas = quests.iter().filter(|q| !on_spot(q) && in_area(q));
    spots.chain(areas).map(|q| q.name.clone()).collect()
}
