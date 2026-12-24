//! Navmeshes (.agents/architecture.md): where a walker can stand, as triangles that lead into each
//! other across the stretches of edge they share. A structure's is built from its prepared plan
//! (structures/navmesh.rs); a plate's from its caves, slabs and objects (platemesh.rs). A port of
//! the Go server's navmesh.go, cutting outlines with Clipper 6 and triangulating them with
//! poly2tri, as it does.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use poly2tri_rs::{Point, SweeperBuilder};
use solidmesh_clipper::clipper6::{
    ClipType, Clipper, ClipperOffset, EndType, IntPoint, JoinType, Path, Paths, PolyFillType, PolyTree,
    PolyType, orientation,
};

/// Clipper's whole units in a foot.
pub(crate) const NAV_SCALE: f64 = 1000.0;
/// The side of the squares pieces and edges are found by.
pub(crate) const NAV_CELL_FT: f64 = 8.0;
/// How near two edges come to count as on one line.
pub(crate) const NAV_TOUCH_FT: f64 = 0.05;
/// How far in an outline the triangulation can't take is drawn.
const NAV_INSET_FT: f64 = 0.01;
/// How much of an edge two pieces share, at least, to lead into each other.
pub(crate) const NAV_SHARE_FT: f64 = 0.01;
/// How far past a drop's edge what's under it is looked for.
pub(crate) const NAV_DROP_FT: f64 = 0.5;

/// As structures' STRUCTURE_EPS.
const NAV_EPS: f64 = 1e-9;

/// A navmesh, in its own feet: a structure's, or a plate's in continent feet.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct NavMesh {
    pub(crate) pieces: Vec<NavPiece>,
    pub(crate) cells: HashMap<(i64, i64), Vec<i32>>,
    pub(crate) doors: Vec<NavDoor>,
    /// How many rooms and doorways its pieces make.
    pub(crate) rooms: i32,
    /// How far up a link between pieces goes at most,
    pub(crate) climb: f64,
    /// and how far down.
    pub(crate) fall: f64,
    /// Where it isn't 0, how far up a link a character takes goes: the mesh is built for mobs
    /// (mob_climb, MOB_STEP_FT), and marks its pieces too steep for a character to stand on, and its
    /// links a character doesn't take, mob_only. Where it's 0 a character goes everywhere a mob
    /// does.
    pub(crate) character_climb: f64,
}

/// A triangle of somewhere to stand.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct NavPiece {
    /// Counter-clockwise in x-z.
    pub(crate) corners: [[f64; 2]; 3],
    pub(crate) floor: NavFloor,
    pub(crate) links: Vec<NavLink>,
    /// In a doorway, through a wall.
    pub(crate) doorway: bool,
    /// The room or doorway it's in: the pieces it joins without crossing into a doorway, or out of
    /// one.
    pub(crate) room: i32,
    /// Too steep for a character to stand on (NavMesh::character_climb).
    pub(crate) mob_only: bool,
}

/// A structure's flight of stairs or ramp, as a floor: rising from low at its foot by rise over run
/// along way.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct NavSlope {
    pub(crate) foot: [f64; 2],
    pub(crate) way: [f64; 2],
    pub(crate) run: f64,
    pub(crate) low: f64,
    pub(crate) rise: f64,
}

impl NavSlope {
    /// How far along it and across it (x, z) is.
    fn frame(&self, x: f64, z: f64) -> (f64, f64) {
        let (dx, dz) = (x - self.foot[0], z - self.foot[1]);
        (
            dx * self.way[0] + dz * self.way[1],
            -dx * self.way[1] + dz * self.way[0],
        )
    }
}

/// What a piece stands on: a flat top, a structure's slope, or a plane, y = a x + b z + c, as a
/// slab's face or a cave's floor is.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct NavFloor {
    pub(crate) top: f64,
    pub(crate) slope: Option<NavSlope>,
    pub(crate) plane: Option<[f64; 3]>,
}

impl NavFloor {
    /// The floor's height at (x, z).
    pub(crate) fn at(&self, x: f64, z: f64) -> f64 {
        if let Some(p) = self.plane {
            return p[0] * x + p[1] * z + p[2];
        }
        let Some(sl) = self.slope else {
            return self.top;
        };
        let (u, _) = sl.frame(x, z);
        sl.low + sl.rise * 0f64.max(sl.run.min(u)) / sl.run
    }
}

/// A way from one piece into another, across the stretch of edge from right to left, as someone
/// crossing it out of the piece has them.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct NavLink {
    pub(crate) to: i32,
    pub(crate) right: [f64; 2],
    pub(crate) left: [f64; 2],
    pub(crate) width: f64,
    /// A character doesn't take it (NavMesh::character_climb).
    pub(crate) mob_only: bool,
}

/// An edge of a piece on the edge of a structure's footprint, where a walker steps in off the
/// ground: from right to left as one going out has them, and the way out.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) struct NavDoor {
    pub(crate) piece: i32,
    pub(crate) right: [f64; 2],
    pub(crate) left: [f64; 2],
    pub(crate) out: [f64; 2],
}

/// A piece's edge, the kth from its kth corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NavEdge {
    pub(crate) piece: i32,
    pub(crate) k: usize,
}

/// The box round the paths, as x0, z0, x1, z1 in Clipper's units.
pub(crate) fn nav_box(paths: &[Path]) -> [i64; 4] {
    let mut b = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for path in paths {
        for pt in path {
            b = [b[0].min(pt.x), b[1].min(pt.y), b[2].max(pt.x), b[3].max(pt.y)];
        }
    }
    b
}

/// The paths whose boxes reach the box, since a cut costs what every path in it does.
pub(crate) fn nav_near(paths: &[Path], b: [i64; 4]) -> Paths {
    let mut out = Paths::new();
    for path in paths {
        let p = nav_box(std::slice::from_ref(path));
        if p[0] <= b[2] && p[2] >= b[0] && p[1] <= b[3] && p[3] >= b[1] {
            out.push(path.clone());
        }
    }
    out
}

/// A clipper keeping its outlines strictly simple, with the subject and clip paths in it.
fn nav_clipper(subject: &[Path], clip: &[Path]) -> Clipper {
    let mut c = Clipper::new();
    c.strictly_simple = true;
    // As Go's, a path Clipper can't take is left out.
    let _ = c.add_paths(subject, PolyType::Subject, true);
    let _ = c.add_paths(clip, PolyType::Clip, true);
    c
}

/// What of the subject paths the clip paths don't cover, each taken as filled.
pub(crate) fn nav_difference(subject: &[Path], clip: &[Path]) -> Paths {
    let mut out = Paths::new();
    let _ = nav_clipper(subject, clip).execute(
        ClipType::Difference,
        &mut out,
        PolyFillType::NonZero,
        PolyFillType::NonZero,
    );
    out
}

/// What of the subject paths the clip paths cover.
pub(crate) fn nav_intersection(subject: &[Path], clip: &[Path]) -> Paths {
    let mut out = Paths::new();
    let _ = nav_clipper(subject, clip).execute(
        ClipType::Intersection,
        &mut out,
        PolyFillType::NonZero,
        PolyFillType::NonZero,
    );
    out
}

/// The paths put together.
pub(crate) fn nav_union(paths: &[Path]) -> Paths {
    let mut out = Paths::new();
    let _ = nav_clipper(paths, &[]).execute(
        ClipType::Union,
        &mut out,
        PolyFillType::NonZero,
        PolyFillType::NonZero,
    );
    out
}

/// What of the areas the cuts don't cover, as outlines and their holes.
pub(crate) fn nav_cut(areas: &[Path], cuts: &[Path]) -> PolyTree {
    let mut tree = PolyTree::new();
    let _ = nav_clipper(areas, cuts).execute_tree(
        ClipType::Difference,
        &mut tree,
        PolyFillType::NonZero,
        PolyFillType::NonZero,
    );
    tree
}

/// Points as a Clipper path, wound counter-clockwise so paths that overlap add up.
pub(crate) fn nav_path(points: &[[f64; 2]]) -> Path {
    let mut path: Path = points
        .iter()
        .map(|pt| {
            IntPoint::new(
                (pt[0] * NAV_SCALE).round() as i64,
                (pt[1] * NAV_SCALE).round() as i64,
            )
        })
        .collect();
    if !orientation(&path) {
        path.reverse();
    }
    path
}

/// The outlines and holes `paths` are, as a tree, each drawn `by` Clipper units further out (in for
/// less than 0), its corners mitred, as Clipper's ClipperOffset's Execute into a PolyTree.
fn nav_offset(paths: &[Path], by: f64) -> PolyTree {
    let mut co = ClipperOffset::new(2.0, 0.25);
    co.add_paths(paths, JoinType::Miter, EndType::ClosedPolygon);
    let mut out = Paths::new();
    let _ = co.execute(&mut out, by);
    let mut tree = PolyTree::new();
    let mut c = Clipper::new();
    let _ = c.add_paths(&out, PolyType::Subject, true);
    let _ = c.execute_tree(
        ClipType::Union,
        &mut tree,
        PolyFillType::NonZero,
        PolyFillType::NonZero,
    );
    tree
}

/// Cuts the outlines and their holes into triangles, counter-clockwise, in feet. One whose holes
/// touch it or each other, which the triangulation can't take, is drawn in a hair first.
pub(crate) fn nav_triangulate(tree: &PolyTree, inset: bool) -> Vec<[[f64; 2]; 3]> {
    fn outline(tree: &PolyTree, node: usize, inset: bool, out: &mut Vec<[[f64; 2]; 3]>) {
        let mut paths: Paths = vec![tree.contour(node).clone()];
        let mut holes = Vec::new();
        for &h in tree.childs(node) {
            paths.push(tree.contour(h).clone());
            holes.push(nav_points(tree.contour(h)));
            for &island in tree.childs(h) {
                outline(tree, island, inset, out);
            }
        }
        if let Some(tris) = triangulate(nav_points(tree.contour(node)), holes) {
            out.extend(tris);
        } else if !inset {
            out.extend(nav_triangulate(
                &nav_offset(&paths, -NAV_INSET_FT * NAV_SCALE),
                true,
            ));
        }
    }
    let mut out = Vec::new();
    for &node in tree.childs(PolyTree::ROOT) {
        outline(tree, node, inset, &mut out);
    }
    out
}

/// A Clipper path as poly2tri's points, in feet.
fn nav_points(path: &Path) -> Vec<Point> {
    path.iter()
        .map(|pt| Point::new(pt.x as f64 / NAV_SCALE, pt.y as f64 / NAV_SCALE))
        .collect()
}

/// Cuts an outline with holes into triangles, or says it can't: None where poly2tri gives up, as
/// it does on holes that touch.
pub(crate) fn triangulate(outline: Vec<Point>, holes: Vec<Vec<Point>>) -> Option<Vec<[[f64; 2]; 3]>> {
    if outline.len() < 3 {
        return Some(Vec::new());
    }
    let tris = catch_unwind(AssertUnwindSafe(|| {
        SweeperBuilder::new(outline)
            .add_holes(holes)
            .build()
            .triangulate()
            .collect::<Vec<_>>()
    }))
    .ok()?;
    let mut out = Vec::with_capacity(tris.len());
    for t in tris {
        let mut tri = [[0.0; 2]; 3];
        for (k, c) in tri.iter_mut().enumerate() {
            *c = [t.points[k].x, t.points[k].y];
        }
        if turn(tri[0], tri[1], tri[2]) < 0.0 {
            tri.swap(1, 2);
        }
        out.push(tri);
    }
    Some(out)
}

/// Twice the signed area of the triangle a, b, c: over 0 counter-clockwise.
pub(crate) fn turn(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// The stretches along something `length` long between the solid ones.
pub(crate) fn open_stretches(length: f64, solid: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for s in solid {
        if s[0] > at + NAV_EPS {
            out.push([at, s[0]]);
        }
        at = s[1];
    }
    if at < length - NAV_EPS {
        out.push([at, length]);
    }
    out
}

/// The squares a box from (x0, z0) to (x1, z1) reaches.
pub(crate) fn cells_over(x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for cx in (x0 / NAV_CELL_FT).floor() as i64..=(x1 / NAV_CELL_FT).floor() as i64 {
        for cz in (z0 / NAV_CELL_FT).floor() as i64..=(z1 / NAV_CELL_FT).floor() as i64 {
            out.push((cx, cz));
        }
    }
    out
}

/// The stretch of a to b that c to d lies along, either way round, from the end nearer a to the
/// end nearer b: None unless they're on one line and share some of it.
pub(crate) fn alongside(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    if length < NAV_SHARE_FT {
        return None;
    }
    if turn(a, b, c).abs() / length > NAV_TOUCH_FT || turn(a, b, d).abs() / length > NAV_TOUCH_FT {
        return None;
    }
    let way = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let along = |p: [f64; 2]| (p[0] - a[0]) * way[0] + (p[1] - a[1]) * way[1];
    let lo = 0f64.max(along(c).min(along(d)));
    let hi = length.min(along(c).max(along(d)));
    if hi - lo < NAV_SHARE_FT {
        return None;
    }
    Some((
        [a[0] + way[0] * lo, a[1] + way[1] * lo],
        [a[0] + way[0] * hi, a[1] + way[1] * hi],
    ))
}

impl NavPiece {
    /// Whether (x, z) is in the piece, or on its edge.
    pub(crate) fn holds(&self, x: f64, z: f64) -> bool {
        let pt = [x, z];
        for k in 0..3 {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 3]);
            if turn(a, b, pt) < -NAV_TOUCH_FT * (b[0] - a[0]).hypot(b[1] - a[1]) {
                return false;
            }
        }
        true
    }

    /// The piece's middle, on its floor.
    pub(crate) fn middle(&self) -> [f64; 3] {
        let c = self.corners;
        let (x, z) = (
            (c[0][0] + c[1][0] + c[2][0]) / 3.0,
            (c[0][1] + c[1][1] + c[2][1]) / 3.0,
        );
        [x, self.floor.at(x, z), z]
    }
}

impl NavMesh {
    /// An empty mesh linking pieces within `climb` up and `fall` down.
    pub(crate) fn new(climb: f64, fall: f64) -> NavMesh {
        NavMesh {
            climb,
            fall,
            ..Default::default()
        }
    }

    /// Where a piece's edge runs, from and to.
    pub(crate) fn edge(&self, e: NavEdge) -> ([f64; 2], [f64; 2]) {
        let c = self.pieces[e.piece as usize].corners;
        (c[e.k], c[(e.k + 1) % 3])
    }

    /// Joins the pieces whose edges lie along each other, the other way round, as join says: first
    /// those that share an edge end to end, as the triangles of one outline do, then the rest, as a
    /// flight's foot and the floor it stands on do.
    pub(crate) fn link(&mut self) {
        let key = |p: [f64; 2]| {
            (
                (p[0] * NAV_SCALE).round() as i64,
                (p[1] * NAV_SCALE).round() as i64,
            )
        };
        // by where each edge runs from and to, in Clipper's units
        let mut ends: HashMap<[(i64, i64); 2], Vec<NavEdge>> = HashMap::new();
        for i in 0..self.pieces.len() {
            for k in 0..3 {
                let e = NavEdge { piece: i as i32, k };
                let (a, b) = self.edge(e);
                ends.entry([key(a), key(b)]).or_default().push(e);
            }
        }
        // By their squares in order, so the links come out the same each time.
        let mut cells: BTreeMap<(i64, i64), Vec<NavEdge>> = BTreeMap::new();
        for i in 0..self.pieces.len() {
            for k in 0..3 {
                let e = NavEdge { piece: i as i32, k };
                let (a, b) = self.edge(e);
                if let Some(matches) = ends.get(&[key(b), key(a)])
                    && !matches.is_empty()
                {
                    for &f in matches {
                        if e.piece < f.piece {
                            self.join(e, f);
                        }
                    }
                    continue;
                }
                for c in cells_over(a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])) {
                    cells.entry(c).or_default().push(e);
                }
            }
        }
        let mut seen: HashSet<(NavEdge, NavEdge)> = HashSet::new();
        for edges in cells.values() {
            for (x, &e) in edges.iter().enumerate() {
                for &f in &edges[x + 1..] {
                    if e.piece == f.piece || !seen.insert((e, f)) {
                        continue;
                    }
                    self.join(e, f);
                }
            }
        }
    }

    /// Numbers the rooms and doorways the pieces are in: those linked to each other, both in a
    /// doorway or both not, are in the same one.
    pub(crate) fn room(&mut self) {
        for p in &mut self.pieces {
            p.room = -1;
        }
        for i in 0..self.pieces.len() {
            if self.pieces[i].room >= 0 {
                continue;
            }
            let (inside, mut next) = (self.pieces[i].doorway, vec![i as i32]);
            self.pieces[i].room = self.rooms;
            while let Some(p) = next.pop() {
                for l in 0..self.pieces[p as usize].links.len() {
                    let to = self.pieces[p as usize].links[l].to;
                    let piece = &mut self.pieces[to as usize];
                    if piece.room < 0 && piece.doorway == inside {
                        piece.room = self.rooms;
                        next.push(to);
                    }
                }
            }
            self.rooms += 1;
        }
    }

    /// Links two pieces through two of their edges, if they lie along each other the other way round
    /// and share enough of their length: each way that climbs no more than the mesh's climb, and
    /// falls no more than its fall.
    pub(crate) fn join(&mut self, e: NavEdge, f: NavEdge) {
        let (a, b) = self.edge(e);
        let (c, d) = self.edge(f);
        if (d[0] - c[0]) * (b[0] - a[0]) + (d[1] - c[1]) * (b[1] - a[1]) >= 0.0 {
            return;
        }
        let Some((right, left)) = alongside(a, b, c, d) else {
            return;
        };
        let (pe, pf) = (&self.pieces[e.piece as usize], &self.pieces[f.piece as usize]);
        // the most f's floor is over e's, and under it, along the stretch
        let (mut up, mut down) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for pt in [right, left] {
            let rise = pf.floor.at(pt[0], pt[1]) - pe.floor.at(pt[0], pt[1]);
            up = up.max(rise);
            down = down.max(-rise);
        }
        let width = (left[0] - right[0]).hypot(left[1] - right[1]);
        let mob_only = |climb: f64| {
            pe.mob_only || pf.mob_only || (self.character_climb > 0.0 && climb > self.character_climb)
        };
        let (into_f, into_e) = (mob_only(up), mob_only(down));
        if up <= self.climb && down <= self.fall {
            self.pieces[e.piece as usize].links.push(NavLink {
                to: f.piece,
                right,
                left,
                width,
                mob_only: into_f,
            });
        }
        if down <= self.climb && up <= self.fall {
            self.pieces[f.piece as usize].links.push(NavLink {
                to: e.piece,
                right: left,
                left: right,
                width,
                mob_only: into_e,
            });
        }
    }

    /// Keeps which pieces reach each square, to find them by.
    pub(crate) fn index(&mut self) {
        for (i, p) in self.pieces.iter().enumerate() {
            let c = p.corners;
            let (x0, z0) = (
                c[0][0].min(c[1][0].min(c[2][0])),
                c[0][1].min(c[1][1].min(c[2][1])),
            );
            let (x1, z1) = (
                c[0][0].max(c[1][0].max(c[2][0])),
                c[0][1].max(c[1][1].max(c[2][1])),
            );
            for cell in cells_over(x0, z0, x1, z1) {
                self.cells.entry(cell).or_default().push(i as i32);
            }
        }
    }

    /// The piece someone with their feet at (x, y, z) stands on: the highest under them a step over
    /// their feet or lower, or -1 for none.
    pub(crate) fn piece_at(&self, x: f64, y: f64, z: f64) -> i32 {
        self.piece_under(x, z, y + crate::STEP_FT)
    }

    /// The highest piece at (x, z) whose floor's no higher than top, or -1 for none.
    pub(crate) fn piece_under(&self, x: f64, z: f64, top: f64) -> i32 {
        let (mut best, mut best_y) = (-1, f64::NEG_INFINITY);
        let cell = ((x / NAV_CELL_FT).floor() as i64, (z / NAV_CELL_FT).floor() as i64);
        for &i in self.cells.get(&cell).map_or(&[][..], |v| v) {
            let p = &self.pieces[i as usize];
            if !p.holds(x, z) {
                continue;
            }
            let h = p.floor.at(x, z);
            if h <= top && h > best_y {
                best = i;
                best_y = h;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_plane() {
        let f = NavFloor {
            top: 99.0,
            plane: Some([0.5, -0.25, 3.0]),
            ..Default::default()
        };
        assert!((f.at(4.0, 8.0) - 3.0).abs() < 1e-9, "{}", f.at(4.0, 8.0));
        assert!((f.at(2.0, 0.0) - 4.0).abs() < 1e-9, "{}", f.at(2.0, 0.0));
    }

    /// Two squares side by side, the right one higher, link both ways within the mesh's climb, and
    /// only down past it, as far as its fall.
    #[test]
    fn climb_and_fall() {
        let linked = |rise: f64, climb: f64, fall: f64| {
            let mut m = NavMesh::new(climb, fall);
            let (low, high) = (
                NavFloor {
                    top: 0.0,
                    ..Default::default()
                },
                NavFloor {
                    top: rise,
                    ..Default::default()
                },
            );
            let piece = |corners, floor| NavPiece {
                corners,
                floor,
                ..Default::default()
            };
            m.pieces = vec![
                piece([[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]], low),
                piece([[0.0, 0.0], [4.0, 4.0], [0.0, 4.0]], low),
                piece([[4.0, 0.0], [8.0, 0.0], [8.0, 4.0]], high),
                piece([[4.0, 0.0], [8.0, 4.0], [4.0, 4.0]], high),
            ];
            m.link();
            let (mut up, mut down) = (false, false);
            for (i, p) in m.pieces.iter().enumerate() {
                for l in &p.links {
                    up = up || i < 2 && l.to >= 2;
                    down = down || i >= 2 && l.to < 2;
                }
            }
            (up, down)
        };
        let inf = f64::INFINITY;
        for (rise, climb, fall, up, down) in [
            (0.8, 1.0, inf, true, true),
            (3.0, 1.0, inf, false, true),
            (3.0, 1.0, 2.0, false, false),
            (-3.0, 1.0, inf, true, false),
        ] {
            assert_eq!(
                linked(rise, climb, fall),
                (up, down),
                "a {rise} ft step, climbing {climb} and falling {fall}"
            );
        }
    }
}
