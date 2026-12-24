//! A structure's navmesh (.agents/architecture.md): where in it a walker can stand, built from its
//! prepared plan (crate::navmesh). Its floors are cut where walls would stop a walker, but for the
//! doorways one walks through. Furniture isn't cut out of it (navfurniture.rs). A port of the Go
//! server's navmesh.go.

use std::collections::HashMap;

use super::edges::{PlanEdge, PlanRing};
use super::foundations::ARC_STEP_FT;
use super::{PlacedStructure, PlanWall, PreparedStructure, STRUCTURE_EPS, STRUCTURE_THICKNESS_FT, strip};
use crate::navmesh::{
    NAV_DROP_FT, NAV_SCALE, NAV_SHARE_FT, NAV_TOUCH_FT, NavDoor, NavEdge, NavFloor, NavLink, NavMesh,
    NavPiece, NavSlope, alongside, cells_over, nav_box, nav_cut, nav_difference, nav_intersection, nav_near,
    nav_path, nav_triangulate, open_stretches,
};
use crate::{BODY_HEIGHTS, STEP_FT};
use solidmesh_clipper::clipper6::Paths;

/// How far outside a structure's entrance the ground is stood on to go in by it.
pub(crate) const NAV_OUT_FT: f64 = 1.0;

/// One height's flat floors, or a slope, and what's cut from them.
struct NavSurface {
    floor: NavFloor,
    areas: Paths,
}

impl PreparedStructure {
    /// Its navmesh, built the first time anyone asks for it, as a building's takes a while.
    pub(crate) fn mesh(&self) -> &NavMesh {
        self.nav.get_or_init(|| build_nav_mesh(self))
    }

    /// Whether (x, z) is on the edge of the structure's footprint or a courtyard in it.
    pub(crate) fn on_footprint_edge(&self, x: f64, z: f64) -> bool {
        [&self.footprint, &self.courts]
            .iter()
            .any(|rings| rings.iter().any(|r| r.gap(x, z) < NAV_TOUCH_FT))
    }
}

impl PlacedStructure {
    /// The navmesh of the structure it stands, in its own feet.
    pub(crate) fn mesh(&self) -> &NavMesh {
        self.prepared().mesh()
    }

    /// The piece of its navmesh someone with their feet at continent pt stands on, or -1.
    pub(crate) fn piece_at(&self, pt: [f64; 3]) -> i32 {
        let l = self.local3(pt);
        self.mesh().piece_at(l[0], l[1], l[2])
    }
}

/// Builds a prepared structure's navmesh.
pub(crate) fn build_nav_mesh(p: &PreparedStructure) -> NavMesh {
    let mut m = NavMesh::new(STEP_FT, STEP_FT);
    for s in nav_surfaces(p) {
        let (mut cuts, mut doors);
        if let Some(sl) = s.floor.slope {
            cuts = slope_wall_cuts(&p.walls, &sl);
            doors = Paths::new();
        } else {
            (cuts, doors) = nav_wall_cuts(&p.walls, s.floor.top);
            cuts.extend(nav_raised(p, s.floor.top));
        }
        let b = nav_box(&s.areas);
        (cuts, doors) = (nav_near(&cuts, b), nav_near(&doors, b));
        let mut all = cuts.clone();
        all.extend(doors.iter().cloned());
        let rooms = nav_cut(&s.areas, &all);
        let ways = nav_cut(&nav_intersection(&s.areas, &doors), &cuts);
        for (k, tree) in [rooms, ways].iter().enumerate() {
            for t in nav_triangulate(tree, false) {
                m.pieces.push(NavPiece {
                    corners: t,
                    floor: s.floor,
                    doorway: k == 1,
                    ..Default::default()
                });
            }
        }
    }
    m.link();
    m.index();
    link_drops(&mut m, &p.drops);
    m.room();
    m.doors = nav_doors(p, &m);
    m
}

/// A structure's slabs, gathered by their tops, each without its holes, and its slopes.
fn nav_surfaces(p: &PreparedStructure) -> Vec<NavSurface> {
    let mut out: Vec<NavSurface> = Vec::new();
    let mut by_top: HashMap<i64, usize> = HashMap::new();
    for s in &p.slabs {
        let top = (s.top * NAV_SCALE).round() as i64;
        let k = *by_top.entry(top).or_insert_with(|| {
            out.push(NavSurface {
                floor: NavFloor {
                    top: s.top,
                    ..Default::default()
                },
                areas: Paths::new(),
            });
            out.len() - 1
        });
        let mut area = vec![nav_path(&ring_points(&s.edges))];
        if !s.holes.is_empty() {
            let holes: Paths = s.holes.iter().map(|h| nav_path(&ring_points(h))).collect();
            area = nav_difference(&area, &holes);
        }
        out[k].areas.extend(area);
    }
    for sl in &p.slopes {
        out.push(NavSurface {
            floor: NavFloor {
                top: sl.low,
                slope: Some(NavSlope {
                    foot: sl.foot,
                    way: sl.way,
                    run: sl.run,
                    low: sl.low,
                    rise: sl.rise,
                }),
                plane: None,
            },
            areas: vec![nav_path(&ring_points(&sl.edges))],
        });
    }
    out
}

/// What of the slabs and slopes over y a walker standing there can't be in: what they'd step up
/// onto, and what reaches their body, as gap_up has it. A flight's stretch from its foot is cut out
/// of the floor it stands on, so the two meet along its foot.
fn nav_raised(p: &PreparedStructure, y: f64) -> Paths {
    let top = y + BODY_HEIGHTS[BODY_HEIGHTS.len() - 1];
    let mut out = Paths::new();
    for s in &p.slabs {
        if s.top <= y + NAV_TOUCH_FT || s.bottom >= top {
            continue;
        }
        let area = vec![nav_path(&ring_points(&s.edges))];
        let holes: Paths = s.holes.iter().map(|h| nav_path(&ring_points(h))).collect();
        out.extend(nav_difference(&area, &holes));
    }
    for sl in &p.slopes {
        // Along it from where it's over y to where its underside clears their head.
        let from = 0f64.max((y - sl.low) / sl.rise * sl.run);
        let to = sl
            .run
            .min((top + STRUCTURE_THICKNESS_FT - sl.low) / sl.rise * sl.run);
        if to - from <= NAV_TOUCH_FT {
            continue;
        }
        let at = |u: f64| [sl.foot[0] + sl.way[0] * u, sl.foot[1] + sl.way[1] * u];
        out.push(nav_path(&ring_points(&PlanRing::new(&strip(
            at(from),
            at(to),
            2.0 * sl.half,
        )))));
    }
    out
}

/// A ring's corners, with its arcs as straight runs about a foot long.
fn ring_points(r: &PlanRing) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for e in &r.0 {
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

/// The parts of the walls that stop a walker standing at y, as Ground::enters has it: those that
/// reach their body, but for the doorways that clear it. The doorways come apart, so each is its
/// own pieces and what crosses one crosses its own width.
fn nav_wall_cuts(walls: &[PlanWall], y: f64) -> (Paths, Paths) {
    let (mut out, mut doors) = (Paths::new(), Paths::new());
    for w in walls {
        let low = (y + BODY_HEIGHTS[0]).max(w.bottom);
        let high = (y + BODY_HEIGHTS[BODY_HEIGHTS.len() - 1]).min(w.top);
        if low > high {
            continue;
        }
        let mut open = Vec::new();
        for o in &w.openings {
            if !o.glass && o.low <= low + STRUCTURE_EPS && o.high >= high - STRUCTURE_EPS {
                open.push([o.from.max(0.0), o.to.min(w.edge.length)]);
            }
        }
        let solid = solid_stretches(w.edge.length, &mut open);
        for s in &solid {
            out.push(nav_path(&wall_outline(w, s[0], s[1])));
        }
        for s in open_stretches(w.edge.length, &solid) {
            doors.push(nav_path(&wall_outline(w, s[0], s[1])));
        }
    }
    (out, doors)
}

/// The parts of the walls that stop a walker on a flight or ramp, and no doorways of its own: each
/// wall as it stops one at either end, but only along the stretch of it where the walker's body, at
/// the slope's height there, reaches the wall. A rail round the stairwell in the floor above, over
/// its foot, is far over the head of one starting up it.
fn slope_wall_cuts(walls: &[PlanWall], sl: &NavSlope) -> Paths {
    let body = [BODY_HEIGHTS[0], BODY_HEIGHTS[BODY_HEIGHTS.len() - 1]];
    // How far along it the walker stands at height y.
    let along = |y: f64| (y - sl.low) / sl.rise * sl.run;
    let at = |u: f64| [sl.foot[0] + sl.way[0] * u, sl.foot[1] + sl.way[1] * u];
    let mut out = Paths::new();
    for w in walls {
        let from = 0f64.max(along(w.bottom - body[1]));
        let to = sl.run.min(along(w.top - body[0]));
        if to - from <= NAV_TOUCH_FT {
            continue;
        }
        let one = std::slice::from_ref(w);
        let (mut cut, _) = nav_wall_cuts(one, sl.low);
        cut.extend(nav_wall_cuts(one, sl.low + sl.rise).0);
        if cut.is_empty() {
            continue;
        }
        // Past the stretch's ends by a wall's thickness, and wide enough for any wall beside it.
        let reach = w.half + NAV_TOUCH_FT;
        let (a, b) = (
            if from <= 0.0 { from - reach } else { from },
            if to >= sl.run { to + reach } else { to },
        );
        let span = vec![nav_path(&ring_points(&PlanRing::new(&strip(
            at(a),
            at(b),
            SLOPE_SPAN_FT,
        ))))];
        out.extend(nav_intersection(&cut, &span));
    }
    out
}

/// How wide the stretch along a slope a wall's cut is kept in is: far wider than any flight.
const SLOPE_SPAN_FT: f64 = 400.0;

/// The stretches along something `length` long that none of the open ones cover.
fn solid_stretches(length: f64, open: &mut [[f64; 2]]) -> Vec<[f64; 2]> {
    open.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out = Vec::new();
    let mut at = 0.0f64;
    for o in open.iter() {
        if o[0] > at + STRUCTURE_EPS {
            out.push([at, o[0]]);
        }
        at = at.max(o[1]);
    }
    if at < length - STRUCTURE_EPS || out.is_empty() && open.is_empty() {
        out.push([at, length]);
    }
    out
}

/// The outline from above of a wall from `from` to `to` along it, its ends squared off: run on half
/// its thickness past the wall's own ends, and cut straight across at a doorway's side, as solid_at
/// has them.
fn wall_outline(w: &PlanWall, from: f64, to: f64) -> Vec<[f64; 2]> {
    let e = &w.edge;
    let mut n = 1;
    if e.arc {
        n = 1f64.max(((to - from) / ARC_STEP_FT).ceil()) as i64;
    }
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for k in 0..=n {
        let along = from + (to - from) * k as f64 / n as f64;
        let mut share = 0.0;
        if e.length > STRUCTURE_EPS {
            share = along / e.length;
        }
        let (mut pt, way) = (e.point_at(share), e.way_at(share));
        if k == 0 && along <= STRUCTURE_EPS {
            pt = [pt[0] - way[0] * w.half, pt[1] - way[1] * w.half];
        }
        if k == n && along >= e.length - STRUCTURE_EPS {
            pt = [pt[0] + way[0] * w.half, pt[1] + way[1] * w.half];
        }
        let side = [-way[1] * w.half, way[0] * w.half];
        left.push([pt[0] + side[0], pt[1] + side[1]]);
        right.push([pt[0] - side[0], pt[1] - side[1]]);
    }
    right.reverse();
    left.extend(right);
    left
}

impl PlanEdge {
    /// The way along the edge, share of the way along it, as a unit vector: +x for an edge of no
    /// length.
    fn way_at(&self, share: f64) -> [f64; 2] {
        if self.arc {
            let a = self.start + self.sweep * share;
            let way = 1f64.copysign(self.sweep);
            return [-a.sin() * way, a.cos() * way];
        }
        if self.length <= STRUCTURE_EPS {
            return [1.0, 0.0];
        }
        [
            (self.to[0] - self.from[0]) / self.length,
            (self.to[1] - self.from[1]) / self.length,
        ]
    }
}

/// Leads the pieces along a drop's edge down into those under it, one way only: what's fallen
/// through can't climb back.
fn link_drops(m: &mut NavMesh, drops: &[PlanRing]) {
    for ring in drops {
        let points = ring_points(ring);
        for (n, &c) in points.iter().enumerate() {
            let d = points[(n + 1) % points.len()];
            let mut seen = std::collections::HashSet::new();
            for cell in cells_over(c[0].min(d[0]), c[1].min(d[1]), c[0].max(d[0]), c[1].max(d[1])) {
                let pieces = m.cells.get(&cell).cloned().unwrap_or_default();
                for i in pieces {
                    if !seen.insert(i) {
                        continue;
                    }
                    for k in 0..3 {
                        link_drop(m, NavEdge { piece: i, k }, ring, c, d);
                    }
                }
            }
        }
    }
}

/// Leads a piece down from its edge, if the edge lies along c to d, a drop's edge, with the drop
/// past it.
fn link_drop(m: &mut NavMesh, e: NavEdge, ring: &PlanRing, c: [f64; 2], d: [f64; 2]) {
    let (a, b) = m.edge(e);
    let Some((right, left)) = alongside(a, b, c, d) else {
        return;
    };
    let width = (left[0] - right[0]).hypot(left[1] - right[1]);
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let out = [(b[1] - a[1]) / l, -(b[0] - a[0]) / l];
    let past = [
        (right[0] + left[0]) / 2.0 + out[0] * NAV_DROP_FT,
        (right[1] + left[1]) / 2.0 + out[1] * NAV_DROP_FT,
    ];
    if !ring.inside(past[0], past[1]) {
        return;
    }
    let floor = m.pieces[e.piece as usize].floor.at(past[0], past[1]);
    let under = m.piece_at(past[0], floor - 2.0 * STEP_FT - NAV_TOUCH_FT, past[1]);
    if under < 0 {
        return;
    }
    m.pieces[e.piece as usize].links.push(NavLink {
        to: under,
        right,
        left,
        width,
        mob_only: false,
    });
}

/// The edges of the pieces that lead nowhere in the structure but out of its footprint, onto the
/// ground round it or into a courtyard.
fn nav_doors(p: &PreparedStructure, m: &NavMesh) -> Vec<NavDoor> {
    let mut out = Vec::new();
    for (i, pc) in m.pieces.iter().enumerate() {
        let mut linked = [false; 3];
        for l in &pc.links {
            let k = pc.edge_along(l);
            if k >= 0 {
                linked[k as usize] = true;
            }
        }
        for k in 0..3 {
            let (a, b) = (pc.corners[k], pc.corners[(k + 1) % 3]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            if linked[k] || length < NAV_SHARE_FT {
                continue;
            }
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            if !p.on_footprint_edge(mid[0], mid[1]) {
                continue;
            }
            // to the right of a to b, out of the piece
            let way = [(b[1] - a[1]) / length, -(b[0] - a[0]) / length];
            if p.in_footprint(mid[0] + way[0] * NAV_OUT_FT, mid[1] + way[1] * NAV_OUT_FT) {
                continue;
            }
            out.push(NavDoor {
                piece: i as i32,
                right: a,
                left: b,
                out: way,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
