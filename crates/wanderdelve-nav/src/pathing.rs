//! Pathing: the way around what a walker can't walk straight through, over the ground, caves and
//! slabs, and through structures by their navmeshes, in and out by their entrances (pathdoors.rs).
//! Each step between cells goes as stopping_at says, so it checks the climb, the slabs in the way
//! and the edge of the land as a forced move does. A way counts swimming as longer by as much as
//! swimming's slower, so a walker takes a dry way, like a dock, where it's not much longer. A port of
//! the Go server's pathing.go.

use std::collections::{HashMap, HashSet};

use wanderdelve_ground::{MOB_STEP_FT, mob_climb};

use crate::ground::{NavGround, Wrap};
use crate::heap::GoHeap;
use crate::moves::{
    RISER_FT, RUN_FT, SLOPE_RISE, SWIM_FT, distance, horizontal, hypot, standing_on, swims_at, wading,
};
use crate::pathchunks::places_of;
use crate::pathcoarse::{PATH_CHUNKS_MOST_BUILT, coarse_reaches};
use crate::pathdoors::{Aim, doors_of};
use crate::pathguide::{PathGuide, coarse_guide};
use crate::pathmeshes::{meshes_of, trail};
use crate::pathsteps::{step_to, steps_of};

/// The grid a path is found on, finer than the ground's cells, so a way finds gaps narrower than
/// one.
pub const PATH_CELL_FT: f64 = 4.0;
/// The most cells a search looks at before it gives up.
pub const PATH_MOST_WORK: f64 = 1500.0;
/// How far apart in height two places on the same cell count as different.
pub const PATH_LEVEL_FT: f64 = 3.0;
/// How closely a straight way is looked along.
pub const PATH_LOOK_FT: f64 = 0.25;
/// How often it looks for slabs, rock and things in the way.
pub const PATH_BLOCK_FT: f64 = 2.0;
/// How much more a search makes of getting nearer than of the way so far: quicker, if not the
/// shortest.
pub const PATH_EAGER: f64 = 1.5;
/// How far from where it is a walker looks for a way somewhere (the Go server's mobMinds.go).
pub const PATH_FAR_FT: f64 = 200.0;

/// How far a walker strides, as a share of its body's reach: a person-sized one steps across 3 ft,
/// a tyrant nearly 10. Its body reaches half as far each side of where it stands as it strides
/// (RADIUS_SHARE): a person-sized one's 1.5 ft.
pub const STRIDE_SHARE: f64 = 2.0 / 3.0;
pub const RADIUS_SHARE: f64 = 1.0 / 3.0;

/// How far a walker on this ground strides across dips, 0 for one that doesn't.
pub(crate) fn stride_of(g: &dyn NavGround) -> f64 {
    match g.wraps() {
        Some((_, Wrap::Stride { stride, .. })) => stride,
        _ => 0.0,
    }
}

/// How steep the ground a walker on this ground walks up is, rise over run, and how high it steps up
/// at once: a mob's, or else a character's.
pub(crate) fn climb_of(g: &dyn NavGround) -> (f64, f64) {
    if climbs_as_mob(g) {
        return (mob_climb(), MOB_STEP_FT);
    }
    (SLOPE_RISE, RISER_FT)
}

/// Whether a walker on this ground climbs as a mob does (wanderdelve_ground::mob_climb): up ground as steep
/// as 70°, onto faces as steep, and 4 ft steps, steeper and higher than a character, so what a
/// character climbs onto, a mob chasing it can.
pub(crate) fn climbs_as_mob(g: &dyn NavGround) -> bool {
    matches!(g.wraps(), Some((_, Wrap::Stride { mob: true, .. })))
}

/// A cell on the grid, and which level of it: the ground, a cave's floor or a slab; or, where door
/// isn't 0, the place outside a structure's entrance (pathdoors.rs), or the end, -1; or, where piece
/// isn't 0, a piece of a cave's or slab's mesh (pathmeshes.rs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PathKey {
    pub(crate) x: i64,
    pub(crate) z: i64,
    pub(crate) y: i64,
    pub(crate) door: i64,
    pub(crate) piece: i64,
}

/// A place a search has come to.
#[derive(Debug, Clone, Default)]
pub(crate) struct PathNode {
    pub(crate) key: PathKey,
    pub(crate) at: [f64; 3],
    /// What it took to get here, and that and what's left as the crow flies.
    pub(crate) cost: f64,
    pub(crate) rank: f64,
    /// The node it came from, by its place in the search's list.
    pub(crate) from: Option<usize>,
    /// The places between from and here, through a structure.
    pub(crate) via: Vec<[f64; 3]>,
    /// The stretch of a piece's edge it came across, from the piece it was on (pathmeshes.rs).
    pub(crate) across: Option<[[f64; 3]; 2]>,
}

/// Where a search goes on from: its key, where, and whether it's the start, with no node before.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Here {
    pub(crate) key: PathKey,
    pub(crate) at: [f64; 3],
    pub(crate) first: bool,
}

/// What puts a place on a search's queue, as find_path's push does, from the place it's going on
/// from: the place's key, where, the leg there, the places it went through in a structure, and the
/// stretch of a piece's edge it crossed to get there.
pub(crate) type PathPush<'p> = dyn FnMut(PathKey, [f64; 3], f64, Vec<[f64; 3]>, Option<[[f64; 3]; 2]>) + 'p;

pub(crate) fn key_of(at: [f64; 3]) -> PathKey {
    PathKey {
        x: cell_of(at[0]),
        z: cell_of(at[2]),
        y: (at[1] / PATH_LEVEL_FT).round() as i64,
        ..Default::default()
    }
}

pub(crate) fn cell_of(v: f64) -> i64 {
    (v / PATH_CELL_FT).floor() as i64
}

pub(crate) fn cell_middle(n: i64) -> f64 {
    (n as f64 + 0.5) * PATH_CELL_FT
}

/// Whether a walker gets from a to b in a straight line, ending on b's level.
pub fn reaches(g: &dyn NavGround, a: [f64; 3], b: [f64; 3]) -> bool {
    line_cost(g, a, b).1
}

/// Whether a walker gets from a to b in a straight line, on b's level, with no swimming unless it's
/// swimming already.
pub fn goes_straight(g: &dyn NavGround, a: [f64; 3], b: [f64; 3]) -> bool {
    let (cost, ok) = line_cost(g, a, b);
    ok && (cost <= distance(a, b) + 1e-6 || swims_at(g, a))
}

/// How long the straight way from a to b counts as, as walk_line says, and whether a walker gets
/// there on b's level.
pub(crate) fn line_cost(g: &dyn NavGround, a: [f64; 3], b: [f64; 3]) -> (f64, bool) {
    let (end, ok, cost) = walk_line(g, a, b);
    (cost, ok && same_level(g, end[1], b))
}

/// Whether feet at `feet` over b's spot stand on what b stands on there: the same floor, cave floor
/// or ground, not one over or under it.
pub fn same_level(g: &dyn NavGround, feet: f64, b: [f64; 3]) -> bool {
    let Ok(Some(s)) = g.at(b[0], b[2]) else {
        return true;
    };
    (standing_on(g, &s, feet) - standing_on(g, &s, b[1])).abs() < 0.5
}

/// Where a walker gets to from a toward b in a straight line, whether that's b, and how long the way
/// counts as: its length, with what it swims counted as many times longer as swimming's slower than
/// running. It looks at the ground as finely as a move does, so it climbs what a move climbs, and
/// for what's in the way less often.
pub fn walk_line(g: &dyn NavGround, a: [f64; 3], b: [f64; 3]) -> ([f64; 3], bool, f64) {
    let (end, ok, wet) = wading(g, a, b, false, PATH_LOOK_FT, PATH_BLOCK_FT);
    (end, ok, distance(a, end) + wet * (RUN_FT / SWIM_FT - 1.0))
}

/// The places a walker goes through from `from` to within `short` of `to`, ending there, or None if
/// it can't find a way within `far` of where it starts. A straight walk that gets there is one
/// place.
pub fn find_path(
    g: &dyn NavGround,
    from: [f64; 3],
    to: [f64; 3],
    short: f64,
    far: f64,
) -> Option<Vec<[f64; 3]>> {
    if goes_straight(g, from, toward(from, to, short)) {
        return Some(vec![to]); // a dry straight way, or already swimming
    }
    let doors = doors_of(g);
    if let Some(way) = doors.inside(from, to) {
        return Some(way); // through a structure, by its navmesh, however far
    }
    // In a structure, but by no entrance the walker fits, there's none.
    let aim = doors.aim(to)?;
    if !coarse_reaches(g, from, to, short, far) {
        return None; // no way there by the chunks' components, so none by its own steps
    }
    let (way, ran_out) = search_path(g, from, to, short, far, &aim, None);
    if way.is_some() || !ran_out {
        return way;
    }
    let guide = coarse_guide(g, from, to, short, far, PATH_CHUNKS_MOST_BUILT)?;
    search_path(g, from, to, short, far, &aim, Some(&guide)).0
}

/// find_path's search by its own steps, ranking each place by what it took to get there and what it
/// has yet to go, by `aim` or the guide where there's one; and whether it ran out of looking before
/// it found a way.
pub(crate) fn search_path(
    g: &dyn NavGround,
    from: [f64; 3],
    to: [f64; 3],
    short: f64,
    far: f64,
    aim: &Aim,
    guide: Option<&PathGuide>,
) -> (Option<Vec<[f64; 3]>>, bool) {
    let doors = doors_of(g);
    let meshes = meshes_of(g);
    let places = places_of(&meshes, &doors);
    let left = |k: PathKey, at: [f64; 3]| -> f64 {
        match guide {
            Some(gd) => gd.left(&places, k, at),
            None => aim.of(at),
        }
    };
    let goal = key_of(to);
    let goal_spot = meshes.spot(to);
    let (steps, step) = steps_of(g);
    let start_key = meshes.key(from);
    let mut nodes = vec![PathNode {
        key: start_key,
        at: from,
        rank: left(start_key, from),
        ..Default::default()
    }];
    let mut best: HashMap<PathKey, usize> = HashMap::from([(start_key, 0)]);
    // Gone on from once, and not again: weighted, a search can find a cheaper way to one later, but
    // not by more than PATH_EAGER makes it.
    let mut done: HashSet<PathKey> = HashSet::new();
    let less = |a: &(f64, usize), b: &(f64, usize)| a.0 < b.0;
    let mut open = GoHeap::new();
    open.push((nodes[0].rank, 0), less);
    let mut work = 0.0;
    while open.len() > 0 && work < PATH_MOST_WORK {
        let Some((_, ni)) = open.pop(less) else { break };
        let n = nodes[ni].clone();
        work += 1.0;
        if n.key.piece > 0 {
            work -= 1.0 - crate::pathmeshes::PATH_MESH_WORK;
        }
        if n.cost > nodes[best[&n.key]].cost || done.contains(&n.key) {
            continue;
        }
        done.insert(n.key);
        if n.key.door < 0 {
            return (Some(smooth(g, from, trail(&nodes, ni, None))), false); // through the structure it ends in
        }
        let left_now = horizontal(n.at, to);
        let mut on_goal = goal_spot.is_none()
            && n.key.piece == 0
            && n.key.x == goal.x
            && n.key.z == goal.z
            && same_level(g, n.at[1], to);
        if n.key.piece > 0 {
            on_goal = goal_spot.is_some() && Some(meshes.known(n.key.piece)) == goal_spot;
        }
        if on_goal || left_now <= short.max(PATH_CELL_FT) && reaches(g, n.at, toward(n.at, to, short)) {
            if n.key.piece > 0 && on_goal {
                return (Some(smooth(g, from, trail(&nodes, ni, Some(to)))), false);
            }
            let mut way = trail(&nodes, ni, None);
            way.push(to);
            return (Some(smooth(g, from, way)), false);
        }
        let here = Here {
            key: n.key,
            at: n.at,
            first: n.from.is_none(),
        };
        let mut push =
            |k: PathKey, at: [f64; 3], leg: f64, via: Vec<[f64; 3]>, across: Option<[[f64; 3]; 2]>| {
                let cost = n.cost + leg;
                if done.contains(&k) || best.get(&k).is_some_and(|&seen| nodes[seen].cost <= cost) {
                    return;
                }
                let mut rank = cost; // the end, through a structure
                if k.door >= 0 {
                    rank += PATH_EAGER * left(k, at);
                }
                let next = nodes.len();
                nodes.push(PathNode {
                    key: k,
                    at,
                    cost,
                    rank,
                    from: Some(ni),
                    via,
                    across,
                });
                best.insert(k, next);
                open.push((rank, next), less);
            };
        doors.from(here, from, to, &mut push);
        if n.key.piece > 0 {
            meshes.from(here, from, far, &mut push);
            continue; // off a piece by its edges, not the grid
        }
        meshes.onto(here, &mut push);
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let (x, z) = (cell_middle(n.key.x + dx), cell_middle(n.key.z + dz));
                if hypot(x - from[0], z - from[2]) > far || doors.covers(x, z) {
                    continue;
                }
                let (end, ok, leg) = step_to(g, steps.as_deref(), step, n.at, x, z);
                if ok {
                    push(meshes.key(end), end, leg, Vec::new(), None);
                }
            }
        }
    }
    (None, work >= PATH_MOST_WORK)
}

/// The point `short` of `to` on the way from `from`.
pub(crate) fn toward(from: [f64; 3], to: [f64; 3], short: f64) -> [f64; 3] {
    let gap = horizontal(from, to);
    if gap <= short || gap == 0.0 {
        return [from[0], to[1], from[2]]; // here, but on to's level
    }
    let share = (gap - short) / gap;
    [
        from[0] + (to[0] - from[0]) * share,
        to[1],
        from[2] + (to[2] - from[2]) * share,
    ]
}

/// Leaves out each place the walker can go straight past, from where it is, where going straight
/// counts as no longer than the way round.
pub(crate) fn smooth(g: &dyn NavGround, from: [f64; 3], path: Vec<[f64; 3]>) -> Vec<[f64; 3]> {
    let mut up_to = vec![0.0; path.len() + 1]; // how long the way round counts as, from `from` to each place
    let mut prev = from;
    for (k, &p) in path.iter().enumerate() {
        let (_, _, leg) = walk_line(g, prev, p);
        (up_to[k + 1], prev) = (up_to[k] + leg, p);
    }
    let mut out = Vec::new();
    let (mut at, mut at_k) = (from, 0); // where it is, and how far along the way round, in places
    let mut i = 0;
    while i < path.len() {
        let mut next = i;
        for j in (i + 1..path.len()).rev() {
            let (straight, ok) = line_cost(g, at, path[j]);
            if ok && straight <= up_to[j + 1] - up_to[at_k] + 1e-6 {
                next = j;
                break;
            }
        }
        out.push(path[next]);
        (at, at_k) = (path[next], next + 1);
        i = next + 1;
    }
    out
}

#[cfg(test)]
mod tests;
