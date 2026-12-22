//! Ways through a structure: a search over its navmesh's pieces, crossing only links and pieces
//! wide enough for the walker, then the way pulled tight round the corners it passes, kept the
//! walker's radius off them. A port of the Go server's navsearch.go.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::navmesh::{NAV_SHARE_FT, NavLink, NavMesh, NavPiece, turn};
use crate::structures::NAV_OUT_FT;
use crate::{Ground, Result, STEP_FT};

/// The most pieces a search through a structure looks at before it gives up.
const NAV_MOST_WORK: usize = 20000;

/// A piece a search has come to.
struct NavNode {
    piece: i32,
    /// Where it came into the piece.
    at: [f64; 2],
    cost: f64,
    /// The node it came from, by its place in the search's list.
    from: Option<usize>,
    /// The link it came in by.
    via: NavLink,
}

/// A node waiting in a search's queue, lowest rank first.
pub(crate) struct Ranked {
    pub(crate) rank: f64,
    pub(crate) node: usize,
}

impl PartialEq for Ranked {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Ranked {}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> Ordering {
        other.rank.total_cmp(&self.rank)
    }
}

/// A walker's way through a structure: the places it goes through, ending at where it's going, or
/// None where there's none.
pub type Way = Option<Vec<[f64; 3]>>;

impl Ground {
    /// The way a walker of the radius goes from `from` to `to` through the structure they both stand
    /// in: the places it goes through, ending at `to`, and true. It's false where they don't both
    /// stand in one structure, and the way is None where they do but it's got no way there. It goes
    /// round the things standing in the structure (navfurniture.rs).
    pub fn way_inside(&self, from: [f64; 3], to: [f64; 3], radius: f64) -> Result<(Way, bool)> {
        for ps in self.structures_near(from[0], from[2], 0.0)? {
            let a = ps.piece_at(from);
            if a < 0 {
                continue;
            }
            let b = ps.piece_at(to);
            if b < 0 {
                continue;
            }
            return Ok((self.furnished_way(&ps, a, b, from, to, radius)?, true));
        }
        Ok((None, false))
    }

    /// The entrances of the structures placed within `by` of continent (x, z), each structure's all
    /// together: those whose floor is a step or less off what's outside to stand on, the ground or a
    /// slab, such as a deck it opens onto. A doorway furniture's closed (navfurniture.rs) is still
    /// one, since a narrower walker may fit it.
    pub fn entrances_near(&self, x: f64, z: f64, by: f64) -> Result<Vec<Entrance>> {
        let mut out = Vec::new();
        for ps in self.structures_near(x, z, by)? {
            let m = ps.mesh();
            for d in &m.doors {
                let pc = &m.pieces[d.piece as usize];
                let mid = [(d.right[0] + d.left[0]) / 2.0, (d.right[1] + d.left[1]) / 2.0];
                let c = pc.corners;
                let middle = [
                    (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                    (c[0][1] + c[1][1] + c[2][1]) / 3.0,
                ];
                let inside = [
                    mid[0] + (middle[0] - mid[0]) * 0.01,
                    mid[1] + (middle[1] - mid[1]) * 0.01,
                ];
                let (ox, oz) = ps.world(mid[0] + d.out[0] * NAV_OUT_FT, mid[1] + d.out[1] * NAV_OUT_FT);
                let floor = pc.floor.at(inside[0], inside[1]) + ps.at()[1];
                let s = self.at(ox, oz)?;
                if !self.found_at(ox, oz)? {
                    continue;
                }
                let Some(stand) = s.stand(floor, STEP_FT) else {
                    continue;
                };
                if (stand.at - floor).abs() > STEP_FT {
                    continue;
                }
                let (ix, iz) = ps.world(inside[0], inside[1]);
                out.push(Entrance {
                    structure: ps.id.clone(),
                    outside: [ox, stand.at, oz],
                    inside: [ix, floor, iz],
                    width: nav_gap(d.right, d.left),
                });
            }
        }
        Ok(out)
    }

    /// Whether at found the ground at (x, z): a tile, and no structure's footprint over it.
    fn found_at(&self, x: f64, z: f64) -> Result<bool> {
        if self.face_at(x, z)?.is_none() {
            return Ok(false);
        }
        Ok(!self
            .structures_near(x, z, 0.0)?
            .iter()
            .any(|st| st.in_footprint(x, z)))
    }

    /// Whether continent (x, z) is inside the footprint of a structure placed there.
    pub fn in_structure(&self, x: f64, z: f64) -> Result<bool> {
        Ok(self
            .structures_near(x, z, 0.0)?
            .iter()
            .any(|ps| ps.in_footprint(x, z)))
    }
}

/// A room of a placed structure: somewhere to stand in it, walked all over without going through a
/// doorway.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    /// The placement's id.
    pub structure: String,
    /// How much floor it has, square feet.
    pub area: f64,
    /// Places in it to stand, in the middles of its biggest pieces, the biggest first.
    pub spots: Vec<[f64; 3]>,
    /// It's on the top of a flat roof, outside.
    pub roof: bool,
}

/// A room's pieces, each's area and middle, and whether they're all on a flat roof.
type RoomPieces = (Vec<(f64, [f64; 3])>, bool);

impl Ground {
    /// The rooms of the structures placed within `by` of continent (x, z), each with as many as
    /// `most` spots.
    pub fn rooms_near(&self, x: f64, z: f64, by: f64, most: usize) -> Result<Vec<Room>> {
        let mut out = Vec::new();
        for ps in self.structures_near(x, z, by)? {
            let mut rooms: std::collections::BTreeMap<i32, RoomPieces> = Default::default();
            let prepared = ps.prepared();
            for piece in ps.mesh().pieces.iter().filter(|p| !p.doorway) {
                let [a, b, c] = piece.corners;
                let area = crate::navmesh::turn(a, b, c).abs() / 2.0;
                let [x, y, z] = piece.middle();
                let room = rooms.entry(piece.room).or_insert((Vec::new(), true));
                room.0.push((area, [x, y, z]));
                room.1 &= prepared.on_roof(x, y, z);
            }
            for (mut pieces, roof) in rooms.into_values() {
                pieces.sort_by(|a, b| b.0.total_cmp(&a.0));
                let spot = |&(_, [x, y, z]): &(f64, [f64; 3])| {
                    let at = ps.world(x, z);
                    [at.0, y + ps.at()[1], at.1]
                };
                out.push(Room {
                    structure: ps.id.clone(),
                    area: pieces.iter().map(|p| p.0).sum(),
                    spots: pieces.iter().take(most).map(spot).collect(),
                    roof,
                });
            }
        }
        Ok(out)
    }
}

/// A way into a placed structure off the ground: where to stand on the ground outside it, where
/// that steps in to on its floor, and how wide it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Entrance {
    /// The placement's id.
    pub structure: String,
    pub outside: [f64; 3],
    pub inside: [f64; 3],
    pub width: f64,
}

impl NavMesh {
    /// The places a walker of the radius goes through from piece a at `from` to piece b at `to`, all
    /// in the structure's own feet, ending at `to`, or None for none. It doesn't go into a piece
    /// `shut` says is shut, where it's given.
    pub(crate) fn way(
        &self,
        a: i32,
        b: i32,
        from: [f64; 3],
        to: [f64; 3],
        radius: f64,
        shut: Option<&dyn Fn(i32) -> bool>,
    ) -> Way {
        let start_at = [from[0], from[2]];
        let goal = [to[0], to[2]];
        let mut nodes = vec![NavNode {
            piece: a,
            at: start_at,
            cost: 0.0,
            from: None,
            via: NavLink::default(),
        }];
        let mut best: HashMap<i32, usize> = HashMap::from([(a, 0)]);
        let mut open = BinaryHeap::from([Ranked {
            rank: nav_gap(start_at, goal),
            node: 0,
        }]);
        let mut work = 0;
        while work < NAV_MOST_WORK {
            let Some(Ranked { node: n, .. }) = open.pop() else {
                break;
            };
            work += 1;
            let node = &nodes[n];
            if node.piece == b {
                return Some(self.pulled(&nodes, n, from, to, radius));
            }
            if node.cost > nodes[best[&node.piece]].cost {
                continue;
            }
            let (piece, at, cost, came, via) = (node.piece, node.at, node.cost, node.from, node.via);
            for &l in &self.pieces[piece as usize].links {
                if l.width < 2.0 * radius
                    || (came.is_some() && self.through(piece, via, l) < 2.0 * radius)
                    || shut.is_some_and(|shut| shut(l.to))
                {
                    continue;
                }
                let next_at = nav_nearest(at, l.right, l.left, radius);
                let next_cost = cost + nav_gap(at, next_at);
                if let Some(&seen) = best.get(&l.to)
                    && nodes[seen].cost <= next_cost
                {
                    continue;
                }
                nodes.push(NavNode {
                    piece: l.to,
                    at: next_at,
                    cost: next_cost,
                    from: Some(n),
                    via: l,
                });
                best.insert(l.to, nodes.len() - 1);
                open.push(Ranked {
                    rank: next_cost + nav_gap(next_at, goal),
                    node: nodes.len() - 1,
                });
            }
        }
        None
    }

    /// How wide the way across piece p is, coming in by link `in` and going out by `out`: where the
    /// edge it doesn't cross is a wall, no wider than the corner the two share is from it.
    fn through(&self, p: i32, into: NavLink, out: NavLink) -> f64 {
        let pc = &self.pieces[p as usize];
        let (e, f) = (pc.edge_along(&into), pc.edge_along(&out));
        if e < 0 || f < 0 || e == f {
            return f64::INFINITY;
        }
        let k = (3 - e - f) as usize; // the edge it doesn't cross
        let (a, b) = (pc.corners[k], pc.corners[(k + 1) % 3]);
        for l in &pc.links {
            if pc.edge_along(l) == k as i32 {
                return f64::INFINITY; // open: the way may be wider than the piece
            }
        }
        nav_segment_gap(pc.corners[(k + 2) % 3], a, b)
    }

    /// The way a search found to node n, pulled tight: the corners it turns round, each the walker's
    /// radius off what it turns round, then `to`.
    fn pulled(
        &self,
        nodes: &[NavNode],
        n: usize,
        from: [f64; 3],
        to: [f64; 3],
        radius: f64,
    ) -> Vec<[f64; 3]> {
        let mut portals = Vec::new();
        let mut at = n;
        while let Some(came) = nodes[at].from {
            let (l, floor) = (nodes[at].via, self.pieces[nodes[came].piece as usize].floor);
            portals.push(narrowed(
                l.right,
                l.left,
                floor.at(l.right[0], l.right[1]),
                floor.at(l.left[0], l.left[1]),
                radius,
            ));
            at = came;
        }
        portals.reverse();
        pull_taut_portals(from, portals, to)
    }
}

impl NavPiece {
    /// Which of the piece's edges a link out of or into it lies along, or -1.
    pub(crate) fn edge_along(&self, l: &NavLink) -> i32 {
        let mid = [(l.right[0] + l.left[0]) / 2.0, (l.right[1] + l.left[1]) / 2.0];
        for k in 0..3 {
            if nav_segment_gap(mid, self.corners[k], self.corners[(k + 1) % 3]) < NAV_SHARE_FT {
                return k as i32;
            }
        }
        -1
    }
}

pub(crate) fn nav_gap(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The point on the stretch from right to left nearest p, kept `inset` off its ends.
fn nav_nearest(p: [f64; 2], right: [f64; 2], left: [f64; 2], inset: f64) -> [f64; 2] {
    let length = nav_gap(right, left);
    if length <= 2.0 * inset {
        return [(right[0] + left[0]) / 2.0, (right[1] + left[1]) / 2.0];
    }
    let d = [(left[0] - right[0]) / length, (left[1] - right[1]) / length];
    let u = inset.max((length - inset).min((p[0] - right[0]) * d[0] + (p[1] - right[1]) * d[1]));
    [right[0] + d[0] * u, right[1] + d[1] * u]
}

/// How far p is from the stretch from a to b.
fn nav_segment_gap(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let mut u = 0.0;
    let lsq = d[0] * d[0] + d[1] * d[1];
    if lsq > 0.0 {
        u = 0f64.max(1f64.min(((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / lsq));
    }
    nav_gap(p, [a[0] + d[0] * u, a[1] + d[1] * u])
}

/// A link a way crosses, narrowed by the walker's radius at each end, and the heights of the floor
/// it's crossed from at each end.
#[derive(Debug, Clone, Copy)]
struct NavPortal {
    right: [f64; 2],
    left: [f64; 2],
    right_y: f64,
    left_y: f64,
}

/// The portal from right to left, each end the walker's radius in, or both its middle where it's
/// narrower than the walker, at heights along it from right_y to left_y.
fn narrowed(right: [f64; 2], left: [f64; 2], right_y: f64, left_y: f64, radius: f64) -> NavPortal {
    let length = nav_gap(right, left);
    if length == 0.0 {
        return NavPortal {
            right,
            left,
            right_y,
            left_y,
        };
    }
    let inset = radius.min(length / 2.0) / length;
    let at = |u: f64| {
        [
            right[0] + (left[0] - right[0]) * u,
            right[1] + (left[1] - right[1]) * u,
        ]
    };
    NavPortal {
        right: at(inset),
        left: at(1.0 - inset),
        right_y: right_y + (left_y - right_y) * inset,
        left_y: right_y + (left_y - right_y) * (1.0 - inset),
    }
}

/// The way a walker of the radius goes from `from` across each stretch in turn, from its right end
/// to its left as MeshStep has them, to `to`, pulled tight: the corners it turns round, each the
/// radius in from the stretch's end, then `to`.
pub fn pull_taut(from: [f64; 3], stretches: &[[[f64; 3]; 2]], to: [f64; 3], radius: f64) -> Vec<[f64; 3]> {
    let portals = stretches
        .iter()
        .map(|s| narrowed([s[0][0], s[0][2]], [s[1][0], s[1][2]], s[0][1], s[1][1], radius))
        .collect();
    pull_taut_portals(from, portals, to)
}

/// The way from `from` through the portals in turn to `to`, pulled tight: the corners it turns
/// round, then `to`.
fn pull_taut_portals(from: [f64; 3], mut portals: Vec<NavPortal>, to: [f64; 3]) -> Vec<[f64; 3]> {
    let goal = [to[0], to[2]];
    portals.push(NavPortal {
        right: goal,
        left: goal,
        right_y: to[1],
        left_y: to[1],
    });
    let mut corners = nav_funnel([from[0], from[2]], &portals);
    // the funnel can close on the end itself
    while let Some(last) = corners.last()
        && nav_gap([last[0], last[2]], goal) < 1e-9
    {
        corners.pop();
    }
    corners.push(to);
    corners
}

/// The corners of the shortest way from `from` through the portals in turn, to the last, which is a
/// point, leaving that last out. Each corner is a portal's end, on its floor.
fn nav_funnel(from: [f64; 2], portals: &[NavPortal]) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    let (mut apex, mut right, mut left) = (from, from, from);
    let mut apex_at: isize;
    let (mut right_at, mut left_at): (isize, isize) = (-1, -1);
    let mut i: isize = 0;
    while (i as usize) < portals.len() {
        let (r, l) = (portals[i as usize].right, portals[i as usize].left);
        if turn(apex, right, r) >= 0.0 {
            // the right side swings in, or holds
            if apex == right || turn(apex, left, r) < 0.0 {
                (right, right_at) = (r, i);
            } else {
                // past the left side: it turns round the left side's end
                out.push([left[0], portals[left_at as usize].left_y, left[1]]);
                (apex, apex_at) = (left, left_at);
                (right, left, right_at, left_at) = (apex, apex, apex_at, apex_at);
                i = apex_at + 1;
                continue;
            }
        }
        if turn(apex, left, l) <= 0.0 {
            // the left side swings in, or holds
            if apex == left || turn(apex, right, l) > 0.0 {
                (left, left_at) = (l, i);
            } else {
                // past the right side: it turns round the right side's end
                out.push([right[0], portals[right_at as usize].right_y, right[1]]);
                (apex, apex_at) = (right, right_at);
                (right, left, right_at, left_at) = (apex, apex, apex_at, apex_at);
                i = apex_at + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
pub(crate) mod tests;
