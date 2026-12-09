//! A search looks first over the chunks' components (pathchunks.rs) for a way from its start's to
//! its goal's, by their links and exits, and gives up where there's none, which costs a few hundred
//! lookups where its own steps would take a thousand and more. It only gives up where its own steps
//! couldn't get there: where it can't tell, as for a chunk not built yet, it goes on and searches. A
//! port of the Go server's pathcoarse.go.

use std::collections::{HashMap, HashSet};
use std::f64::consts::SQRT_2;
use std::sync::Arc;

use crate::ground::{NavGround, Wrap};
use crate::heap::GoHeap;
use crate::moves::{horizontal, hypot};
use crate::pathchunks::{
    PATH_CHUNK_FT, PathChunk, PathChunkKey, PathPlace, PathWalker, build_chunk, chunk_at, places_of,
};
use crate::pathdoors::doors_of;
use crate::pathing::{Here, PATH_CELL_FT, PATH_LEVEL_FT, PathKey, cell_middle};
use crate::pathkept::{KEPT_CHUNKS, PathChunks};
use crate::pathmeshes::meshes_of;
use crate::pathsteps::{step_to, steps_of};

/// How many chunks one search builds, of the ones not built yet: none, since a cold chunk takes
/// 15-150 ms, and a search runs in the tick. The builder (pathahead.rs) builds them, and a search
/// goes by its own steps where they aren't built.
pub(crate) const PATH_CHUNKS_MOST_BUILT: usize = 0;
/// More than any walker rises in a step and the slope it can walk: a place lower than the goal by
/// more than this and a slope's rise over the way between can't reach it. Mobs climb highest
/// (wanderdelve_ground::MOB_STEP_FT, wanderdelve_ground::mob_climb), and the chunks are built for them.
const PATH_CLIMB_FT: f64 = 4.5;
/// tan 70°, the slope mobs walk, rounded up.
const PATH_SLOPE: f64 = 2.8;

/// The chunks kept for the ground under g's walker, and the walker; or None where the ground isn't
/// one that keeps them, or the chunks don't tell about a walker so big.
pub(crate) fn chunks_of(g: &dyn NavGround) -> (Option<Arc<PathChunks>>, PathWalker) {
    let mut w = PathWalker::default();
    let mut g = g;
    loop {
        match g.wraps() {
            Some((inner, Wrap::Stride { stride, radius, .. })) => {
                (w.stride, w.radius, g) = (stride, radius, inner);
            }
            Some((inner, Wrap::Kept { .. })) => g = inner,
            Some((_, Wrap::DipWatch(_))) => return (None, w),
            None => {
                let Some(k) = g.keeper() else { return (None, w) };
                if !w.told() {
                    return (None, w);
                }
                let kept = k.keep("pathChunks", &mut || Arc::new(KEPT_CHUNKS.chunks()));
                return (kept.downcast::<PathChunks>().ok(), w);
            }
        }
    }
}

/// A component of a chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CoarseNode {
    pub(crate) chunk: PathChunkKey,
    pub(crate) comp: i32,
}

/// A look over the chunks' components for one search.
pub(crate) struct CoarseSearch<'a> {
    pub(crate) g: &'a dyn NavGround,
    chunks: Arc<PathChunks>,
    pub(crate) walker: PathWalker,
    pub(crate) built: usize,
    /// How many it may build.
    pub(crate) most: usize,
}

impl<'a> CoarseSearch<'a> {
    pub(crate) fn new(
        g: &'a dyn NavGround,
        chunks: Arc<PathChunks>,
        walker: PathWalker,
        most: usize,
    ) -> Self {
        CoarseSearch {
            g,
            chunks,
            walker,
            built: 0,
            most,
        }
    }

    /// The chunk, built now if it must be, or None once the search has built as many as it may.
    pub(crate) fn chunk(&mut self, k: PathChunkKey) -> Option<Arc<PathChunk>> {
        if let Some(c) = self.chunks.get(k) {
            return Some(c);
        }
        if self.built >= self.most {
            return None;
        }
        self.built += 1;
        let c = Arc::new(build_chunk(self.g, k));
        self.chunks.put(c.clone());
        Some(c)
    }

    /// The component a place in chunk k is in, or None where that's not known.
    pub(crate) fn node(&mut self, p: &PathPlace, k: PathChunkKey) -> Option<CoarseNode> {
        let c = self.chunk(k)?;
        let comp = c.component(p)?;
        Some(CoarseNode { chunk: k, comp })
    }

    /// The components of the places a search's steps end at, within reach of `to`: each cell's level
    /// near enough to get up to it, the ground outside each entrance near it, and each piece that
    /// might reach near it; or None where they're not all known.
    pub(crate) fn goals(&mut self, to: [f64; 3], reach: f64) -> Option<HashSet<CoarseNode>> {
        let reach = reach + PATH_CELL_FT * SQRT_2; // from anywhere in a cell
        let mut goals = HashSet::new();
        let (lo, hi) = (
            chunk_at(to[0] - reach, to[2] - reach),
            chunk_at(to[0] + reach, to[2] + reach),
        );
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                let c = self.chunk(PathChunkKey { x, z })?;
                for (p, comp) in c.places() {
                    if goal_place(&p, to, reach) {
                        goals.insert(CoarseNode { chunk: c.key, comp });
                    }
                }
            }
        }
        let meshes = meshes_of(self.g);
        let Some(mg) = meshes.g else {
            return Some(goals);
        };
        let pieces = mg
            .mesh_pieces_over(to[0] - reach, to[2] - reach, to[0] + reach, to[2] + reach)
            .ok()?;
        for p in pieces {
            let n = self.node(&PathPlace::Piece(p.spot), chunk_at(p.middle[0], p.middle[2]))?;
            goals.insert(n);
        }
        Some(goals)
    }

    /// The components of the places a search from `from` steps to first, as find_path steps; or None
    /// where they're not all known.
    pub(crate) fn starts(&mut self, from: [f64; 3], to: [f64; 3], far: f64) -> Option<Vec<CoarseNode>> {
        let g = self.g;
        let (meshes, doors) = (meshes_of(g), doors_of(g));
        let b = places_of(&meshes, &doors);
        let (steps, step) = steps_of(g);
        let here = Here {
            key: meshes.key(from),
            at: from,
            first: true,
        };
        let mut places = Vec::new();
        let mut inside = false;
        let mut push = |k: PathKey, _: [f64; 3], _: f64, _: Vec<[f64; 3]>, _: Option<[[f64; 3]; 2]>| {
            if k.door < 0 {
                inside = true;
            } else {
                places.push(b.place_of(k));
            }
        };
        doors.from(here, from, to, &mut push);
        if here.key.piece > 0 {
            push(here.key, from, 0.0, Vec::new(), None);
            meshes.from(here, from, far, &mut push);
        } else {
            meshes.onto(here, &mut push);
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let (x, z) = (cell_middle(here.key.x + dx), cell_middle(here.key.z + dz));
                    if dx == 0 && dz == 0 || hypot(x - from[0], z - from[2]) > far || doors.covers(x, z) {
                        continue;
                    }
                    let (end, ok, _) = step_to(g, steps.as_deref(), step, from, x, z);
                    if ok {
                        push(meshes.key(end), end, 0.0, Vec::new(), None);
                    }
                }
            }
        }
        if inside {
            return None;
        }
        let mut out = Vec::with_capacity(places.len());
        for p in &places {
            let k = b.chunk_of(p)?;
            out.push(self.node(p, k)?);
        }
        Some(out)
    }

    /// Whether the components from `starts` get to one of `goals` by their links and exits, nearest
    /// `to` first, leaving out the chunks too far from `from` for a search to step into; or true where
    /// it meets a place it can't tell about.
    fn flood(
        &mut self,
        starts: &[CoarseNode],
        goals: &HashSet<CoarseNode>,
        from: [f64; 3],
        to: [f64; 3],
        far: f64,
    ) -> bool {
        let mut seen: HashSet<CoarseNode> = HashSet::new();
        let mut open = GoHeap::new();
        let less = |a: &(CoarseNode, f64), b: &(CoarseNode, f64)| a.1 < b.1;
        let add = |seen: &mut HashSet<CoarseNode>,
                   open: &mut GoHeap<(CoarseNode, f64)>,
                   n: CoarseNode,
                   rank: f64| {
            if seen.insert(n) {
                open.push((n, rank), less);
            }
        };
        for &n in starts {
            add(&mut seen, &mut open, n, horizontal(from, to));
        }
        while let Some((node, rank)) = open.pop(less) {
            if goals.contains(&node) {
                return true;
            }
            let Some(c) = self.chunk(node.chunk) else {
                return true; // forgotten since, and not to be built again: it can't tell
            };
            for l in c.links(node.comp) {
                if l.mark.lets(self.walker) {
                    let n = CoarseNode {
                        chunk: c.key,
                        comp: l.to as i32,
                    };
                    add(&mut seen, &mut open, n, rank);
                }
            }
            for e in c.outs() {
                let whole = CoarseNode {
                    chunk: e.chunk,
                    comp: -1,
                };
                if e.from != node.comp || !e.mark.lets(self.walker) || seen.contains(&whole) {
                    continue;
                }
                if !matches!(e.to, PathPlace::Door(_)) && chunk_gap(e.chunk, from) > far {
                    seen.insert(whole); // the whole chunk's beyond reach
                    continue;
                }
                let Some(n) = self.node(&e.to, e.chunk) else {
                    return true;
                };
                add(&mut seen, &mut open, n, horizontal(e.at, to));
            }
        }
        false
    }
}

/// Whether a search from `from` might get within `short` of `to`, within `far`: false only where the
/// chunks' components say its own steps can't.
pub(crate) fn coarse_reaches(g: &dyn NavGround, from: [f64; 3], to: [f64; 3], short: f64, far: f64) -> bool {
    coarse_look(g, from, to, short, far, PATH_CHUNKS_MOST_BUILT)
}

/// coarse_reaches, building at most `most` chunks.
pub(crate) fn coarse_look(
    g: &dyn NavGround,
    from: [f64; 3],
    to: [f64; 3],
    short: f64,
    far: f64,
    most: usize,
) -> bool {
    let (chunks, walker) = chunks_of(g);
    let doors = doors_of(g);
    let Some(chunks) = chunks else {
        return true; // ground that keeps no chunks
    };
    if doors.covers(from[0], from[2]) || doors.covers(to[0], to[2]) {
        return true; // in a structure, which the chunks leave to the ways through it
    }
    if horizontal(from, to) <= PATH_CHUNK_FT {
        return true; // so near that a search finds out as soon
    }
    let mut s = CoarseSearch::new(g, chunks, walker, most);
    let Some(goals) = s.goals(to, short.max(PATH_CELL_FT)) else {
        return true;
    };
    let Some(starts) = s.starts(from, to, far) else {
        return true;
    };
    s.flood(&starts, &goals, from, to, far)
}

/// Whether a search's step might end at a place, a cell's level or the ground outside an entrance,
/// within reach of `to`: near enough, and not so low that it can't get up to it.
pub(crate) fn goal_place(p: &PathPlace, to: [f64; 3], reach: f64) -> bool {
    match p {
        PathPlace::Cell(k) => {
            let gap = hypot(cell_middle(k.x) - to[0], cell_middle(k.z) - to[2]);
            let top = (k.y as f64 + 0.5) * PATH_LEVEL_FT; // as high as the level goes
            gap <= reach && top + PATH_CLIMB_FT + PATH_SLOPE * gap >= to[1]
        }
        PathPlace::Door(e) => horizontal(e.outside, to) <= reach,
        PathPlace::Piece(_) => false,
    }
}

/// How far the nearest of a chunk's ground is from (x, z).
pub(crate) fn chunk_gap(k: PathChunkKey, at: [f64; 3]) -> f64 {
    let (x0, z0) = (k.x as f64 * PATH_CHUNK_FT, k.z as f64 * PATH_CHUNK_FT);
    let dx = (x0 - at[0]).max(0.0).max(at[0] - (x0 + PATH_CHUNK_FT));
    let dz = (z0 - at[2]).max(0.0).max(at[2] - (z0 + PATH_CHUNK_FT));
    hypot(dx, dz)
}

/// The components a search's guide knows, each with the ones its links get to (pathguide.rs).
pub(crate) type CoarseLinks = HashMap<CoarseNode, Vec<CoarseNode>>;

#[cfg(test)]
mod tests;
