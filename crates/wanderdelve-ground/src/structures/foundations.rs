//! What a structure stands on: the footprint it keeps the ground out of, the posts of one on stilts,
//! and a plinth round one on a solid foundation, as client/src/world/structures/plan.js has them.

use super::edges::{PlanEdge, PlanRing};
use super::plan::{Structure, StructureFloor};
use super::roofs::grown_points;
use super::{PlanSlab, PlanWall};

/// How wide a stilt is, as plan.js's STILT_FT.
const STILT_FT: f64 = 1.0;
/// How far apart stilts are along the ground floor's edges, at most.
const STILT_GAP_FT: f64 = 8.0;
/// How far a stilt reaches down for walking.
const STILT_DEEP: f64 = 1000.0;
/// As plan.js's ARC_STEP_FT.
pub(super) const ARC_STEP_FT: f64 = 1.0;

/// How far in from its floor's edge a plinth reaches, as plan.js's PLINTH_EDGE_FT.
pub const PLINTH_EDGE_FT: f64 = 0.5;
/// How far down each of its steps is from the one over it.
const PLINTH_STEP_FT: f64 = 0.75;
/// How many steps it has at each door, at most.
const PLINTH_STEPS: i64 = 8;
/// How far it reaches down for walking, being drawn to the ground.
const PLINTH_DEEP: f64 = 1000.0;

/// Whether a structure stands on the ground: only a solid foundation does; on stilts or none it's
/// drawn and walked under it.
pub fn stands_on_ground(s: &Structure) -> bool {
    !((!s.foundation.is_empty() && s.foundation != "solid") || (s.foundation.is_empty() && s.kind == "ship"))
}

/// The outlines a structure stands over the ground with: the areas of its lowest floors at or over
/// its anchor, every one at that height, and of every floor under them, as
/// client/src/world/structures/plan.js has them.
pub fn footprint_areas(s: &Structure) -> Vec<Vec<Vec<f64>>> {
    if !stands_on_ground(s) {
        return Vec::new();
    }
    let top = ground_top(s);
    let mut out = Vec::new();
    for f in s.floors.iter().filter(|f| f.y <= top) {
        out.extend(f.areas.iter().cloned());
    }
    out
}

/// The holes in the floors footprint_areas takes, as plan.js has them.
pub fn footprint_holes(s: &Structure) -> Vec<Vec<Vec<f64>>> {
    let top = ground_top(s);
    let mut out = Vec::new();
    for f in s.floors.iter().filter(|f| f.y <= top && !f.areas.is_empty()) {
        out.extend(f.holes.iter().cloned());
    }
    out
}

/// How far under the ground a structure's ground floor has to stand for it to be buried: standing
/// in a cave under the ground rather than on it, so the ground over it stays.
pub const BURIED_FT: f64 = 8.0;

/// Whether a structure is buried, its ground floor `ground_floor` ft over its anchor at height
/// `at_y`, the ground at its anchor being at `ground`: standing BURIED_FT or more under it, as in a
/// cavern, so it doesn't take the ground over it away.
pub fn buried(ground_floor: f64, at_y: f64, ground: Option<f64>) -> bool {
    ground.is_some_and(|g| at_y + ground_floor <= g - BURIED_FT)
}

/// The height of a structure's ground floor, its lowest at or over its anchor with areas, or 0 with
/// none.
pub fn ground_top(s: &Structure) -> f64 {
    let (mut top, mut found) = (0.0, false);
    for f in &s.floors {
        if f.y >= 0.0 && !f.areas.is_empty() && (!found || f.y < top) {
            (top, found) = (f.y, true);
        }
    }
    top
}

/// An outline's corners with its arcs as straight runs about a foot long, as plan.js's
/// outlinePoints.
pub fn outline_points(outline: &[Vec<f64>]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for e in &PlanRing::new(outline).0 {
        out.push(e.from);
        if !e.arc {
            continue;
        }
        let n = 4f64.max((e.length / ARC_STEP_FT).ceil()) as i64;
        for k in 1..n {
            out.push(e.point_at(k as f64 / n as f64));
        }
    }
    out
}

/// A structure on stilts' posts, as plan.js's stiltPosts places them: their middles at its ground
/// floor's corners and every so far along its edges, half as wide as each is, from its underside
/// `top` down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StiltPosts {
    pub posts: Vec<[f64; 2]>,
    pub half: f64,
    pub top: f64,
}

/// A structure's stilts, or None for one not on stilts.
pub fn stilt_posts(s: &Structure) -> Option<StiltPosts> {
    if s.foundation != "stilts" {
        return None;
    }
    let mut ground: Option<&StructureFloor> = None;
    for f in &s.floors {
        if f.y >= 0.0 && !f.areas.is_empty() && ground.is_none_or(|g| f.y < g.y) {
            ground = Some(f);
        }
    }
    let ground = ground?;
    let width = s.stilts.width.unwrap_or(STILT_FT);
    let gap = s.stilts.spacing.unwrap_or(STILT_GAP_FT);
    let mut seen = std::collections::HashSet::new();
    let mut posts = Vec::new();
    for area in &ground.areas {
        let ring = outline_points(area);
        for (n, &a) in ring.iter().enumerate() {
            let b = ring[(n + 1) % ring.len()];
            let steps = 1f64.max(((b[0] - a[0]).hypot(b[1] - a[1]) / gap).ceil()) as i64;
            for k in 0..steps {
                let share = k as f64 / steps as f64;
                let p = [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share];
                let key = ((p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64);
                if seen.insert(key) {
                    posts.push(p);
                }
            }
        }
    }
    Some(StiltPosts {
        posts,
        half: width / 2.0,
        top: ground.y - s.floor_thickness(ground),
    })
}

/// A structure on stilts' posts for walking, each a wall of no length from under the floor down
/// past the ground.
pub(super) fn stilt_walls(s: &Structure) -> Vec<PlanWall> {
    let Some(stilts) = stilt_posts(s) else {
        return Vec::new();
    };
    stilts
        .posts
        .iter()
        .map(|&p| PlanWall {
            edge: PlanEdge::new(p, p, 0.0),
            half: stilts.half,
            bottom: stilts.top - STILT_DEEP,
            top: stilts.top,
            openings: Vec::new(),
            profile: None,
        })
        .collect()
}

/// One of a plinth's steps down from a doorway: its outline, and its top.
#[derive(Debug, Clone, PartialEq)]
pub struct PlinthStep {
    pub outline: Vec<[f64; 2]>,
    pub top: f64,
}

/// A structure's plinth, as plan.js's plinthParts has it: how far it reaches past its ground
/// floors' edges, and at each doorway in their walls PLINTH_STEPS steps down, each PLINTH_STEP_FT
/// under the one before and Tread ft further out from the wall's face. None but on a solid
/// foundation with a plinth.
pub fn plinth_parts(s: &Structure) -> Option<(f64, Vec<PlinthStep>)> {
    let plinth = s.plinth.as_ref()?;
    if !stands_on_ground(s) {
        return None;
    }
    let out = plinth.out.unwrap_or(1.0);
    let tread = plinth.tread.unwrap_or(1.2);
    let top = ground_top(s);
    let mut steps = Vec::new();
    for f in s.floors.iter().filter(|f| f.y == top && !f.areas.is_empty()) {
        let mut middle = [0.0, 0.0];
        let mut count = 0;
        for area in &f.areas {
            for p in outline_points(area) {
                middle[0] += p[0];
                middle[1] += p[1];
                count += 1;
            }
        }
        middle = [middle[0] / count as f64, middle[1] / count as f64];
        for w in &f.walls {
            let length = (w.to[0] - w.from[0]).hypot(w.to[1] - w.from[1]);
            if w.arc != 0.0 || length < 1e-6 {
                continue;
            }
            let way = [(w.to[0] - w.from[0]) / length, (w.to[1] - w.from[1]) / length];
            let mut outward = [-way[1], way[0]];
            if (w.from[0] - middle[0]) * outward[0] + (w.from[1] - middle[1]) * outward[1] < 0.0 {
                outward = [-outward[0], -outward[1]];
            }
            let face = s.wall_thickness(w) / 2.0;
            let at = |a: f64, d: f64| {
                [
                    w.from[0] + way[0] * a + outward[0] * d,
                    w.from[1] + way[1] * a + outward[1] * d,
                ]
            };
            for o in &w.openings {
                if (o.kind != "doorway" && o.kind != "archway") || o.sill > 0.5 {
                    continue;
                }
                let (a, b) = (o.along - 0.5, o.along + o.width + 0.5);
                for k in 1..=PLINTH_STEPS {
                    let reach = out + k as f64 * tread;
                    steps.push(PlinthStep {
                        outline: vec![at(a, face), at(b, face), at(b, reach), at(a, reach)],
                        top: f.y - k as f64 * PLINTH_STEP_FT,
                    });
                }
            }
        }
    }
    Some((out, steps))
}

/// A way out of a floor under a structure's ground floors, such as a cellar's doorway: its outline,
/// through its wall and `reach` past it to each side, and its bottom and top.
#[derive(Debug, Clone, PartialEq)]
pub struct LowerWay {
    pub outline: Vec<[f64; 2]>,
    pub low: f64,
    pub high: f64,
}

/// The ways out of the floors under a structure's ground floors, through their straight walls.
pub fn lower_ways(s: &Structure, reach: f64) -> Vec<LowerWay> {
    let top = ground_top(s);
    let mut out = Vec::new();
    for f in s.floors.iter().filter(|f| f.y < top) {
        for w in &f.walls {
            let length = (w.to[0] - w.from[0]).hypot(w.to[1] - w.from[1]);
            if w.arc != 0.0 || length < 1e-6 {
                continue;
            }
            let way = [(w.to[0] - w.from[0]) / length, (w.to[1] - w.from[1]) / length];
            let side = s.wall_thickness(w) / 2.0 + reach;
            let at = |a: f64, d: f64| {
                [
                    w.from[0] + way[0] * a - way[1] * d,
                    w.from[1] + way[1] * a + way[0] * d,
                ]
            };
            let ways = ["doorway", "archway", "gap"];
            for o in w.openings.iter().filter(|o| ways.contains(&o.kind.as_str())) {
                let (a, b) = (o.along, o.along + o.width);
                let low = f.y + o.sill;
                out.push(LowerWay {
                    outline: vec![at(a, -side), at(b, -side), at(b, side), at(a, side)],
                    low,
                    high: low + o.height,
                });
            }
        }
    }
    out
}

/// A structure's plinth for walking: a band round each ground floor from PLINTH_EDGE_FT in from its
/// edge to its reach past it, level with its top, and its steps, all reaching down past the ground,
/// or only to the top of the ways out of the floors under it, so it doesn't stand in them.
pub(super) fn plinth_slabs(s: &Structure) -> Vec<PlanSlab> {
    let Some((out, steps)) = plinth_parts(s) else {
        return Vec::new();
    };
    let top = ground_top(s);
    let ways = lower_ways(s, 0.0);
    let clear = ways.iter().map(|w| w.high).fold(f64::NEG_INFINITY, f64::max);
    let mut slabs = Vec::new();
    for f in s.floors.iter().filter(|f| f.y == top && !f.areas.is_empty()) {
        for area in &f.areas {
            let inner = grown_points(&outline_points(area), -PLINTH_EDGE_FT);
            let hole: Vec<Vec<f64>> = inner.iter().map(|p| vec![p[0], p[1]]).collect();
            slabs.push(PlanSlab {
                top: f.y,
                bottom: (f.y - PLINTH_DEEP).max(clear).min(f.y),
                out,
                edges: PlanRing::new(area),
                holes: vec![PlanRing::new(&hole)],
                roof: false,
            });
        }
    }
    for step in steps {
        let outline: Vec<Vec<f64>> = step.outline.iter().map(|p| vec![p[0], p[1]]).collect();
        slabs.push(PlanSlab {
            top: step.top,
            bottom: (step.top - PLINTH_DEEP).max(clear).min(step.top),
            out: 0.0,
            edges: PlanRing::new(&outline),
            holes: Vec::new(),
            roof: false,
        });
    }
    slabs
}
