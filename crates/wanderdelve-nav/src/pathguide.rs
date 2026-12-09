//! A search that runs out of looking before it finds a way, where the chunks' components say there's
//! one, as round the end of a long wall, searches again guided by them: from each place, the least it
//! has yet to go, as straight lines from one exit of the components to the next and on to the goal,
//! which is more than the straight line where the way goes round. The components within reach of its
//! start are looked over once, from the goal back, so it costs a few milliseconds, and only searches
//! that would otherwise give up pay it. A port of the Go server's pathguide.go.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ground::NavGround;
use crate::heap::GoHeap;
use crate::moves::horizontal;
use crate::pathchunks::{PathPlace, Places};
use crate::pathcoarse::{CoarseLinks, CoarseNode, CoarseSearch, chunk_gap, chunks_of};
use crate::pathdoors::doors_of;
use crate::pathing::{PATH_CELL_FT, PathKey};

/// A step out of one component into another, at `at`.
#[derive(Debug, Clone, Copy)]
struct GuideExit {
    from: CoarseNode,
    to: CoarseNode,
    at: [f64; 3],
}

/// How far a search has yet to go from an exit: its `at`, and the least from there on.
#[derive(Debug, Clone, Copy)]
struct GuideLeft {
    at: [f64; 3],
    left: f64,
}

/// What a search has yet to go from each component within reach of its start.
pub(crate) struct PathGuide<'a> {
    s: RefCell<CoarseSearch<'a>>,
    to: [f64; 3],
    /// The components that get to a goal by their links.
    goal: HashSet<CoarseNode>,
    /// The exits from each, and the ones its links get to, with what's left from them.
    out: HashMap<CoarseNode, Vec<GuideLeft>>,
}

/// Stands for the places a chunk doesn't know, as where a step off a cave's piece lands beside a
/// cell whose middle is in the rock: a guide counts each as getting to the goal by the straight line
/// from where it's stepped to, as a coarse look takes it as one that might (flood), so what's left is
/// never more than it is.
const UNKNOWN_COMP: i32 = -2;

/// A guide for a search from `from` to within `short` of `to`, within `far`, or None where the
/// chunks within reach can't all be told about, building at most `most` of them.
pub(crate) fn coarse_guide<'a>(
    g: &'a dyn NavGround,
    from: [f64; 3],
    to: [f64; 3],
    short: f64,
    far: f64,
    most: usize,
) -> Option<PathGuide<'a>> {
    let (chunks, walker) = chunks_of(g);
    let doors = doors_of(g);
    let chunks = chunks?;
    if doors.covers(from[0], from[2]) || doors.covers(to[0], to[2]) {
        return None; // in a structure, where the aim is for its entrances
    }
    let mut s = CoarseSearch::new(g, chunks, walker, most);
    let mut goals = s.goals(to, short.max(PATH_CELL_FT))?;
    let starts = s.starts(from, to, far)?;
    let (nodes, exits, ends) = collect(&mut s, &starts, from, far)?;
    goals.extend(ends);
    s.most = s.built; // it looks up the chunks it's built, and no more
    let mut gd = PathGuide {
        s: RefCell::new(s),
        to,
        goal: HashSet::new(),
        out: HashMap::new(),
    };
    gd.fill(&nodes, &exits, &goals);
    Some(gd)
}

/// The components a search from `starts` gets to within `far` of `from`, each with the ones its
/// links get to, and the exits between them; the places it steps to that their chunks don't know,
/// each its chunk's UNKNOWN_COMP; or None where they couldn't all be told about.
fn collect(
    s: &mut CoarseSearch,
    starts: &[CoarseNode],
    from: [f64; 3],
    far: f64,
) -> Option<(CoarseLinks, Vec<GuideExit>, HashSet<CoarseNode>)> {
    let mut nodes: CoarseLinks = HashMap::new();
    let mut ends = HashSet::new();
    let mut exits = Vec::new();
    let mut open: Vec<CoarseNode> = Vec::new();
    let add = |nodes: &mut CoarseLinks, open: &mut Vec<CoarseNode>, n: CoarseNode| {
        if let std::collections::hash_map::Entry::Vacant(e) = nodes.entry(n) {
            e.insert(Vec::new());
            open.push(n);
        }
    };
    for &n in starts {
        add(&mut nodes, &mut open, n);
    }
    while let Some(n) = open.pop() {
        if n.comp == UNKNOWN_COMP {
            continue;
        }
        let c = s.chunk(n.chunk)?;
        for l in c.links(n.comp) {
            if !l.mark.lets(s.walker) {
                continue;
            }
            let to = CoarseNode {
                chunk: c.key,
                comp: l.to as i32,
            };
            nodes.entry(n).or_default().push(to);
            add(&mut nodes, &mut open, to);
        }
        for e in c.outs() {
            if e.from != n.comp
                || !e.mark.lets(s.walker)
                || !matches!(e.to, PathPlace::Door(_)) && chunk_gap(e.chunk, from) > far
            {
                continue;
            }
            let to = match s.node(&e.to, e.chunk) {
                Some(to) => to,
                None => {
                    s.chunk(e.chunk)?;
                    let to = CoarseNode {
                        chunk: e.chunk,
                        comp: UNKNOWN_COMP,
                    };
                    ends.insert(to);
                    to
                }
            };
            exits.push(GuideExit {
                from: n,
                to,
                at: e.at,
            });
            add(&mut nodes, &mut open, to);
        }
    }
    Some((nodes, exits, ends))
}

impl PathGuide<'_> {
    /// Works out what's left from each exit, from the goals back (Dijkstra's, over the exits), and so
    /// from each component.
    fn fill(&mut self, nodes: &CoarseLinks, exits: &[GuideExit], goals: &HashSet<CoarseNode>) {
        let mut back: HashMap<CoarseNode, Vec<CoarseNode>> = HashMap::new(); // the components whose links get to each
        let mut into: HashMap<CoarseNode, Vec<usize>> = HashMap::new(); // the exits into each
        let mut from: HashMap<CoarseNode, Vec<usize>> = HashMap::new(); // and out of each
        for (&n, links) in nodes {
            for &l in links {
                back.entry(l).or_default().push(n);
            }
        }
        for (i, e) in exits.iter().enumerate() {
            into.entry(e.to).or_default().push(i);
            from.entry(e.from).or_default().push(i);
        }
        // The components that get to n by their links, n among them.
        let behind = |n: CoarseNode| -> Vec<CoarseNode> {
            let mut out = vec![n];
            let mut seen = HashSet::from([n]);
            let mut i = 0;
            while i < out.len() {
                for &b in back.get(&out[i]).map_or(&[][..], |v| v) {
                    if seen.insert(b) {
                        out.push(b);
                    }
                }
                i += 1;
            }
            out
        };
        let mut left = vec![f64::INFINITY; exits.len()];
        let mut open = GoHeap::new();
        let less = |a: &(usize, f64), b: &(usize, f64)| a.1 < b.1;
        let settle = |left: &mut Vec<f64>, open: &mut GoHeap<(usize, f64)>, i: usize, l: f64| {
            if l < left[i] {
                left[i] = l;
                open.push((i, l), less);
            }
        };
        for &g in goals {
            if !nodes.contains_key(&g) {
                continue;
            }
            for n in behind(g) {
                self.goal.insert(n);
                for &i in into.get(&n).map_or(&[][..], |v| v) {
                    settle(&mut left, &mut open, i, horizontal(exits[i].at, self.to));
                }
            }
        }
        let mut done = vec![false; exits.len()];
        while let Some((exit, l)) = open.pop(less) {
            if done[exit] {
                continue;
            }
            done[exit] = true;
            let f = exits[exit];
            for n in behind(f.from) {
                for &i in into.get(&n).map_or(&[][..], |v| v) {
                    settle(&mut left, &mut open, i, horizontal(exits[i].at, f.at) + l);
                }
            }
        }
        for &n in nodes.keys() {
            let mut out = Vec::new();
            for b in ahead(n, nodes) {
                for &i in from.get(&b).map_or(&[][..], |v| v) {
                    if left[i] != f64::INFINITY {
                        out.push(GuideLeft {
                            at: exits[i].at,
                            left: left[i],
                        });
                    }
                }
            }
            self.out.insert(n, out);
        }
    }

    /// The least a search at `at`, at its key k (whose places `places` tells), has yet to go: never
    /// less than the straight line to the goal, that where its place isn't one the guide knows, and
    /// infinite where its component can't get to the goal.
    pub(crate) fn left(&self, places: &Places, k: PathKey, at: [f64; 3]) -> f64 {
        let line = horizontal(at, self.to);
        let p = places.place_of(k);
        let Some(chunk) = places.chunk_of(&p) else {
            return line;
        };
        let Some(n) = self.s.borrow_mut().node(&p, chunk) else {
            return line;
        };
        let Some(out) = self.out.get(&n) else {
            return line;
        };
        let mut least = f64::INFINITY;
        if self.goal.contains(&n) {
            least = line;
        }
        for o in out {
            least = least.min(horizontal(at, o.at) + o.left);
        }
        least.max(line)
    }
}

/// The components n's links get to, n among them.
fn ahead(n: CoarseNode, nodes: &CoarseLinks) -> Vec<CoarseNode> {
    let mut out = vec![n];
    let mut seen = HashSet::from([n]);
    let mut i = 0;
    while i < out.len() {
        for &l in nodes.get(&out[i]).map_or(&[][..], |v| v) {
            if seen.insert(l) {
                out.push(l);
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests;
