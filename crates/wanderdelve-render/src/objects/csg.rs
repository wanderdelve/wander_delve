//! Holes: a piece with others' cut out of it, by constructive solid geometry over BSP trees, as
//! Evan Wallace's csg.js does it. Each corner carries its colour and edge paint, which splitting a
//! face shares out along the cut. The old client cuts with three-bvh-csg, so the triangles differ,
//! but the holes are the same.

use glam::DVec3;

const EPSILON: f64 = 1e-5;

/// A corner: where it is, and what it carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: DVec3,
    pub color: DVec3,
    pub edge_dist: [f64; 4],
    pub edge_on: f64,
    /// Its own normal, or zero for its face's.
    pub normal: DVec3,
}

impl Corner {
    fn lerp(&self, other: &Corner, t: f64) -> Corner {
        let mut edge_dist = self.edge_dist;
        for (k, d) in edge_dist.iter_mut().enumerate() {
            *d += (other.edge_dist[k] - *d) * t;
        }
        Corner {
            at: self.at.lerp(other.at, t),
            color: self.color.lerp(other.color, t),
            edge_dist,
            edge_on: self.edge_on + (other.edge_on - self.edge_on) * t,
            normal: self.normal.lerp(other.normal, t),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Plane {
    normal: DVec3,
    w: f64,
}

impl Plane {
    fn through(a: DVec3, b: DVec3, c: DVec3) -> Plane {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        Plane {
            normal,
            w: normal.dot(a),
        }
    }

    fn flip(&mut self) {
        self.normal = -self.normal;
        self.w = -self.w;
    }

    /// Splits `polygon` by the plane into those lying in it, facing as it does or not, and those
    /// in front of it and behind it.
    fn split(
        &self,
        polygon: &Polygon,
        same: &mut Vec<Polygon>,
        opposite: &mut Vec<Polygon>,
        front: &mut Vec<Polygon>,
        back: &mut Vec<Polygon>,
    ) {
        const COPLANAR: u8 = 0;
        const FRONT: u8 = 1;
        const BACK: u8 = 2;
        let mut kind = COPLANAR;
        let kinds: Vec<u8> = polygon
            .corners
            .iter()
            .map(|c| {
                let t = self.normal.dot(c.at) - self.w;
                let k = if t < -EPSILON {
                    BACK
                } else if t > EPSILON {
                    FRONT
                } else {
                    COPLANAR
                };
                kind |= k;
                k
            })
            .collect();
        match kind {
            COPLANAR => {
                if self.normal.dot(polygon.plane.normal) > 0.0 {
                    same.push(polygon.clone());
                } else {
                    opposite.push(polygon.clone());
                }
            }
            FRONT => front.push(polygon.clone()),
            BACK => back.push(polygon.clone()),
            _ => {
                let (mut f, mut b) = (Vec::new(), Vec::new());
                let n = polygon.corners.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let (ti, tj) = (kinds[i], kinds[j]);
                    let (vi, vj) = (&polygon.corners[i], &polygon.corners[j]);
                    if ti != BACK {
                        f.push(*vi);
                    }
                    if ti != FRONT {
                        b.push(*vi);
                    }
                    if (ti | tj) == (FRONT | BACK) {
                        let t = (self.w - self.normal.dot(vi.at)) / self.normal.dot(vj.at - vi.at);
                        let v = vi.lerp(vj, t);
                        f.push(v);
                        b.push(v);
                    }
                }
                if f.len() >= 3 {
                    front.push(Polygon::with_plane(f, polygon.plane));
                }
                if b.len() >= 3 {
                    back.push(Polygon::with_plane(b, polygon.plane));
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Polygon {
    corners: Vec<Corner>,
    plane: Plane,
}

impl Polygon {
    fn new(corners: Vec<Corner>) -> Polygon {
        let plane = Plane::through(corners[0].at, corners[1].at, corners[2].at);
        Polygon { corners, plane }
    }

    fn with_plane(corners: Vec<Corner>, plane: Plane) -> Polygon {
        Polygon { corners, plane }
    }

    fn flip(&mut self) {
        self.corners.reverse();
        self.plane.flip();
    }
}

#[derive(Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<Box<Node>>,
    back: Option<Box<Node>>,
    polygons: Vec<Polygon>,
}

impl Node {
    fn of(polygons: Vec<Polygon>) -> Node {
        let mut node = Node::default();
        node.build(polygons);
        node
    }

    fn invert(&mut self) {
        for p in &mut self.polygons {
            p.flip();
        }
        if let Some(plane) = &mut self.plane {
            plane.flip();
        }
        if let Some(f) = &mut self.front {
            f.invert();
        }
        if let Some(b) = &mut self.back {
            b.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let Some(plane) = self.plane else {
            return polygons;
        };
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for p in &polygons {
            let (mut same, mut opposite) = (Vec::new(), Vec::new());
            plane.split(p, &mut same, &mut opposite, &mut front, &mut back);
            front.extend(same);
            back.extend(opposite);
        }
        let mut front = match &self.front {
            Some(f) => f.clip_polygons(front),
            None => front,
        };
        let back = match &self.back {
            Some(b) => b.clip_polygons(back),
            None => Vec::new(),
        };
        front.extend(back);
        front
    }

    fn clip_to(&mut self, other: &Node) {
        self.polygons = other.clip_polygons(std::mem::take(&mut self.polygons));
        if let Some(f) = &mut self.front {
            f.clip_to(other);
        }
        if let Some(b) = &mut self.back {
            b.clip_to(other);
        }
    }

    fn all_polygons(&self) -> Vec<Polygon> {
        let mut out = self.polygons.clone();
        if let Some(f) = &self.front {
            out.extend(f.all_polygons());
        }
        if let Some(b) = &self.back {
            out.extend(b.all_polygons());
        }
        out
    }

    fn build(&mut self, polygons: Vec<Polygon>) {
        if polygons.is_empty() {
            return;
        }
        let plane = *self.plane.get_or_insert(polygons[0].plane);
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for p in &polygons {
            let (mut same, mut opposite) = (Vec::new(), Vec::new());
            plane.split(p, &mut same, &mut opposite, &mut front, &mut back);
            self.polygons.extend(same);
            self.polygons.extend(opposite);
        }
        if !front.is_empty() {
            self.front.get_or_insert_with(Box::default).build(front);
        }
        if !back.is_empty() {
            self.back.get_or_insert_with(Box::default).build(back);
        }
    }
}

fn polygons(triangles: &[[Corner; 3]]) -> Vec<Polygon> {
    triangles
        .iter()
        .filter(|t| (t[1].at - t[0].at).cross(t[2].at - t[0].at).length_squared() > 1e-18)
        .map(|t| Polygon::new(t.to_vec()))
        .collect()
}

/// `solid` with `hole` taken out of it, both closed triangle meshes, as triangles.
pub fn subtract(solid: &[[Corner; 3]], hole: &[[Corner; 3]]) -> Vec<[Corner; 3]> {
    let mut a = Node::of(polygons(solid));
    let mut b = Node::of(polygons(hole));
    a.invert();
    a.clip_to(&b);
    b.clip_to(&a);
    b.invert();
    b.clip_to(&a);
    b.invert();
    a.build(b.all_polygons());
    a.invert();
    let mut out = Vec::new();
    for p in a.all_polygons() {
        for k in 1..p.corners.len() - 1 {
            out.push([p.corners[0], p.corners[k], p.corners[k + 1]]);
        }
    }
    out
}
