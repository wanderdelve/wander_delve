//! Ways over caves' floors and slabs, for a path search: each plate's mesh (wanderdelve_ground::MeshSpot)
//! has a piece for each triangle of somewhere to stand, and a search goes from piece to piece by
//! their links, and off their edges by the walker's own steps. A grid step that ends on a piece's
//! floor is on that piece from then on, and from each cell a walker steps onto the pieces whose open
//! edges are near, at the place nearest it, so the grid joins a mesh wherever a walker steps onto it.
//! A port of the Go server's pathmeshes.go.

use std::cell::RefCell;
use std::collections::HashMap;

use wanderdelve_ground::{MeshSpot, pull_taut};

use crate::ground::{MeshGround, NavGround};
use crate::moves::{distance, horizontal};
use crate::pathing::{
    Here, PATH_CELL_FT, PATH_LEVEL_FT, PathKey, PathNode, PathPush, climbs_as_mob, key_of, walk_line,
};

/// How near a piece's floor feet are to be on it.
pub(crate) const PATH_ON_MESH_FT: f64 = 0.5;
/// How much of a cell's work a piece counts as: a piece costs no ground reads, but caves' are small.
pub(crate) const PATH_MESH_WORK: f64 = 0.25;
/// How far in from the ends of the stretches it crosses a way over pieces turns: not the walker's
/// radius, since a stretch's end needn't be a wall's, and a cave's pieces are so small that keeping a
/// radius off each end would pinch the way to each stretch's middle.
pub(crate) const PATH_MESH_INSET_FT: f64 = 0.25;
/// How far apart along a piece's open edge it's tried to step onto.
pub(crate) const PATH_ONTO_EVERY_FT: f64 = 1.0;
/// How far off a piece's open edge a walker that can't get on from where it is tries from.
pub(crate) const PATH_ONTO_OUT_FT: f64 = 1.0;
/// How far over a cell's place a piece's edge is looked at to step onto.
pub(crate) const PATH_ONTO_UP_FT: f64 = 2.0 * PATH_LEVEL_FT;

/// The pieces a search has come across, each its own place (PathKey's piece, less one). Where the
/// ground has no meshes, it has none.
pub(crate) struct PathMeshes<'a> {
    /// The ground as the walker walks it.
    ground: &'a dyn NavGround,
    pub(crate) g: Option<&'a dyn MeshGround>,
    known: RefCell<Vec<MeshSpot>>,
    index: RefCell<HashMap<MeshSpot, i64>>,
}

/// The meshes on ground, or none for ground that has none.
pub(crate) fn meshes_of(ground: &dyn NavGround) -> PathMeshes<'_> {
    let mut g = ground;
    while let Some((inner, _)) = g.wraps() {
        g = inner;
    }
    PathMeshes {
        ground,
        g: g.meshes(),
        known: RefCell::default(),
        index: RefCell::default(),
    }
}

impl PathMeshes<'_> {
    /// The piece a search's piece key stands for.
    pub(crate) fn known(&self, piece: i64) -> MeshSpot {
        self.known.borrow()[piece as usize - 1]
    }

    /// The piece feet at `at` stand on, or None where they don't.
    pub(crate) fn spot(&self, at: [f64; 3]) -> Option<MeshSpot> {
        let g = self.g?;
        let s = g.mesh_at(at[0], at[1], at[2]).ok().flatten()?;
        let floor = g.mesh_floor(s, at[0], at[2]).ok()?;
        ((floor - at[1]).abs() <= PATH_ON_MESH_FT).then_some(s)
    }

    /// The place feet at `at` are in: the piece they're on, or the grid's cell.
    pub(crate) fn key(&self, at: [f64; 3]) -> PathKey {
        match self.spot(at) {
            Some(s) => self.piece(s),
            None => key_of(at),
        }
    }

    /// The key of a piece, which the search knows from then on.
    pub(crate) fn piece(&self, s: MeshSpot) -> PathKey {
        let found = self.index.borrow().get(&s).copied();
        let k = match found {
            Some(k) => k,
            None => {
                let mut known = self.known.borrow_mut();
                known.push(s);
                let k = known.len() as i64;
                self.index.borrow_mut().insert(s, k);
                k
            }
        };
        PathKey {
            piece: k,
            ..Default::default()
        }
    }

    /// Pushes the places a search goes on to from `here`, on a piece: into each piece it leads to,
    /// where that's within `far` of the start, and wherever the walker gets to off each of its
    /// edges. The meshes are a mob's: a character takes only the steps marked for it.
    pub(crate) fn from(&self, here: Here, start: [f64; 3], far: f64, push: &mut PathPush<'_>) {
        let Some(g) = self.g else { return };
        let Ok(steps) = g.mesh_steps(self.known(here.key.piece)) else {
            return;
        };
        let mob = climbs_as_mob(self.ground);
        for s in steps {
            if horizontal(s.at, start) > far || (!mob && !s.character_walkable) {
                continue;
            }
            if !s.off {
                push(
                    self.piece(s.to),
                    s.at,
                    distance(here.at, s.at),
                    Vec::new(),
                    Some([s.right, s.left]),
                );
                continue;
            }
            let (end, ok, leg) = walk_line(self.ground, here.at, s.past);
            if ok {
                push(self.key(end), end, leg, Vec::new(), None);
            }
        }
    }

    /// Pushes the pieces a search steps onto from `here`, on the grid: by the open edges within a
    /// cell of it, wherever along one the walker gets just inside it from here, as walk_line walks
    /// it, or by a place a little off it, where the ground beside the edge is higher than here's.
    pub(crate) fn onto(&self, here: Here, push: &mut PathPush<'_>) {
        let Some(g) = self.g else { return };
        let Ok(entries) = g.mesh_entries(
            here.at[0],
            here.at[2],
            PATH_CELL_FT,
            PATH_ONTO_EVERY_FT,
            PATH_MESH_INSET_FT,
        ) else {
            return;
        };
        let mob = climbs_as_mob(self.ground);
        for e in entries {
            if (e.at[1] - here.at[1]).abs() > PATH_ONTO_UP_FT || (!mob && !e.character_walkable) {
                continue;
            }
            let (end, ok, leg) = walk_line(self.ground, here.at, e.at);
            if ok {
                let k = self.key(end);
                if k.piece > 0 {
                    push(k, end, leg, Vec::new(), None);
                }
                continue;
            }
            let out = [
                e.at[0] - e.inward[0] * PATH_ONTO_OUT_FT,
                here.at[1],
                e.at[2] - e.inward[1] * PATH_ONTO_OUT_FT,
            ];
            let (by, ok, first) = walk_line(self.ground, here.at, out);
            if ok {
                let (end, ok, leg) = walk_line(self.ground, by, e.at);
                if ok {
                    let k = self.key(end);
                    if k.piece > 0 {
                        push(k, end, first + leg, vec![by], None);
                    }
                }
            }
        }
    }
}

/// The places a search went through to get to node n, from the first after its start, with the
/// places it went through in structures, and each run of pieces it went across pulled taut
/// (wanderdelve_ground::pull_taut), to the place it ended that run at; then `to`, if it's given, which is
/// on n's piece, so the last run's pulled to it.
pub(crate) fn trail(nodes: &[PathNode], n: usize, to: Option<[f64; 3]>) -> Vec<[f64; 3]> {
    let mut chain = Vec::new();
    let mut at = Some(n);
    while let Some(i) = at {
        chain.push(&nodes[i]);
        at = nodes[i].from;
    }
    chain.reverse();
    let mut to = to;
    let mut out = Vec::new();
    let mut i = 1;
    while i < chain.len() {
        let Some(_) = chain[i].across else {
            out.extend_from_slice(&chain[i].via);
            out.push(chain[i].at);
            i += 1;
            continue;
        };
        let mut end = i;
        while end < chain.len() && chain[end].across.is_some() {
            end += 1;
        }
        let mut stretches: Vec<[[f64; 3]; 2]> = chain[i..end].iter().filter_map(|m| m.across).collect();
        let mut goal = chain[end - 1].at;
        match to {
            Some(t) if end == chain.len() => (goal, to) = (t, None),
            _ => {
                stretches.pop(); // it ends on the last one
            }
        }
        out.extend(pull_taut(chain[i - 1].at, &stretches, goal, PATH_MESH_INSET_FT));
        i = end;
    }
    if let Some(t) = to {
        out.push(t);
    }
    out
}

#[cfg(test)]
mod tests;
