//! Structures, walked on as their plans are (.agents/formats.md#structures): what you stand on,
//! what stops you and what blocks sight, worked out from floors, walls, stairs, ramps, roofs
//! (roofs.rs) and a ship's hull (hulls.rs), as client/src/world/structures/walk.js has it. A port
//! of the Go server's structures.go; both run game-server/internal/worlds/testdata/structures.json.

mod edges;
mod foundations;
mod ground;
mod hulls;
mod looks;
mod navmesh;
mod overlap;
mod placed;
mod plan;
mod roofs;
mod slopes;

pub use edges::PlanEdge;
pub use foundations::{
    LowerWay, PLINTH_EDGE_FT, PlinthStep, StiltPosts, footprint_areas, footprint_holes, ground_top,
    lower_ways, outline_points, plinth_parts, stands_on_ground, stilt_posts,
};
pub use hulls::{HullSize, StructureHull, hull_facets, hull_keel, hull_thickness};
pub use looks::StructureLooks;
pub use overlap::{Cover, OVERLAP_SQFT, cover, overlap};
pub use placed::{Doorway, PlacedStructure, Placement, place};
pub use plan::{
    Footprint, OpeningDoor, Plinth, Stilts, Structure, StructureConnection, StructureFloor, StructureLight,
    StructureMark, StructureObject, StructureOpening, StructureRoof, StructureRoom, StructureWall, Thing,
    WallPaint, convex_hull,
};
pub use roofs::{
    BalconyEdge, RoofEnd, RoofFace, RoofShape, balcony_edges, falls_flat, grown_points, height_on,
    shape_of as roof_shape, slope_rails,
};
pub use slopes::{STAIR_STEP_FT, SlopeFlight, SlopeShape, SlopeStep, slope_parts};

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::sync::OnceLock;

use edges::PlanRing;
use foundations::{plinth_slabs, stilt_walls};
use hulls::PlanFacet;
use roofs::{EDGE_FT, holds, nearest_on, shape_of};

pub(crate) use navmesh::NAV_OUT_FT;
pub(crate) use roofs::plane_through;

/// How deep stairs and ramps are under their slope, as plan.js's THICKNESS_FT. Walls', floors' and
/// roofs' thicknesses come from their themes (plan.rs).
pub const STRUCTURE_THICKNESS_FT: f64 = 1.0;

/// How finely a line of sight is looked along a structure, or finer for thin solids.
const STRUCTURE_SIGHT_STEP_FT: f64 = 0.25;

const STRUCTURE_EPS: f64 = 1e-9;

/// The side of the squares the plan's solids are kept by, so a question about a spot looks only at
/// those near it, as walk.js's CELL_FT.
const STRUCTURE_CELL_FT: f64 = 16.0;
/// A floor, a landing, a step or a flat roof: level from bottom to top inside its edges, but its
/// holes, and `out` feet past them.
#[derive(Debug, Clone, Default)]
struct PlanSlab {
    top: f64,
    bottom: f64,
    out: f64,
    edges: PlanRing,
    holes: Vec<PlanRing>,
    /// A flat roof's: its top is outside, over the structure.
    roof: bool,
}

impl PlanSlab {
    fn in_outline(&self, x: f64, z: f64) -> bool {
        self.edges.inside(x, z) || (self.out > 0.0 && self.edges.gap(x, z) <= self.out)
    }

    fn on(&self, x: f64, z: f64) -> bool {
        self.in_outline(x, z) && !self.holes.iter().any(|h| h.inside(x, z))
    }
}

/// An opening through a wall, from and to along it, low to high up.
#[derive(Debug, Clone)]
struct PlanOpening {
    from: f64,
    to: f64,
    low: f64,
    high: f64,
    glass: bool,
    /// Its glass lets no sight through.
    translucent: bool,
}

impl PlanOpening {
    fn lets(&self, through: Through) -> bool {
        match through {
            Through::Walking => !self.glass,
            Through::Sight => !self.translucent,
            Through::Light => true,
        }
    }
}

/// A wall, a rail or a stilt: half its thickness either side of its edge, from bottom to top.
#[derive(Debug, Clone)]
struct PlanWall {
    edge: PlanEdge,
    half: f64,
    bottom: f64,
    top: f64,
    openings: Vec<PlanOpening>,
    /// An end wall's top along it, following its roof's underside.
    profile: Option<Vec<[f64; 2]>>,
}

impl PlanWall {
    /// The wall's top along it.
    fn top_at(&self, along: f64) -> f64 {
        let Some(profile) = &self.profile else {
            return self.top;
        };
        let mut k = 0;
        while k < profile.len() && profile[k][0] < along {
            k += 1;
        }
        if k == 0 {
            return profile[0][1];
        }
        if k == profile.len() {
            return profile[k - 1][1];
        }
        let (a, b) = (profile[k - 1], profile[k]);
        a[1] + (b[1] - a[1]) * (along - a[0]) / (b[0] - a[0]).max(STRUCTURE_EPS)
    }

    /// The opening that leaves the part of the wall from low to high up at along open, if one does.
    fn opening(&self, along: f64, low: f64, high: f64, through: Through) -> Option<&PlanOpening> {
        self.openings.iter().find(|o| {
            along >= o.from
                && along <= o.to
                && low >= o.low - STRUCTURE_EPS
                && high <= o.high + STRUCTURE_EPS
                && o.lets(through)
        })
    }
}

/// What goes through a structure's openings: someone walking only through those with no glass, sight
/// through clear glass too, and light through any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    Walking,
    Sight,
    Light,
}

/// A face of a sloped roof, from its underside up its thickness.
#[derive(Debug, Clone)]
struct PlanRoof {
    face: RoofFace,
    thickness: f64,
    slope: f64,
}

/// A flight of stairs or a ramp: rising from low at its foot by rise over run along way, half wide
/// either side.
#[derive(Debug, Clone)]
struct PlanSlope {
    foot: [f64; 2],
    way: [f64; 2],
    run: f64,
    half: f64,
    low: f64,
    rise: f64,
    /// Its outline, from above.
    edges: PlanRing,
}

impl PlanSlope {
    fn frame(&self, x: f64, z: f64) -> (f64, f64) {
        let (dx, dz) = (x - self.foot[0], z - self.foot[1]);
        (
            dx * self.way[0] + dz * self.way[1],
            -dx * self.way[1] + dz * self.way[0],
        )
    }

    fn at(&self, x: f64, z: f64) -> Option<f64> {
        let (u, n) = self.frame(x, z);
        if u < 0.0 || u > self.run || n.abs() > self.half {
            return None;
        }
        Some(self.low + self.rise * u / self.run)
    }
}

/// Which solids reach one square, by their place in the prepared lists.
#[derive(Debug, Clone, Default)]
struct PlanCell {
    slabs: Vec<usize>,
    walls: Vec<usize>,
    slopes: Vec<usize>,
    roofs: Vec<usize>,
    hulls: Vec<usize>,
}

/// A structure read for walking on, in its own feet.
#[derive(Debug, Clone)]
pub struct PreparedStructure {
    slabs: Vec<PlanSlab>,
    walls: Vec<PlanWall>,
    slopes: Vec<PlanSlope>,
    /// Holes that a walker falls through.
    drops: Vec<PlanRing>,
    roofs: Vec<PlanRoof>,
    /// A ship's hull's facets (hulls.rs).
    hulls: Vec<PlanFacet>,
    /// x0, y0, z0, x1, y1, z1.
    box_: [f64; 6],
    thinnest: f64,
    /// Where the ground isn't drawn or stood on,
    footprint: Vec<PlanRing>,
    /// but for these holes in it, a courtyard's or a stairwell's.
    courts: Vec<PlanRing>,
    cells: HashMap<(i64, i64), PlanCell>,
    /// Its floors' objects, in its own feet, y their bottoms.
    objects: Vec<Thing>,
    /// Its navmesh (navmesh.rs), built the first time anyone asks for it, as a building's takes a
    /// while.
    nav: OnceLock<crate::navmesh::NavMesh>,
}

/// How tall a wall stands over its floor: its own height, a rail's, or its floor's, as themes.js has
/// it.
pub fn wall_height(f: &StructureFloor, w: &StructureWall) -> f64 {
    if let Some(h) = w.height {
        return h;
    }
    if w.rail {
        return EDGE_FT;
    }
    f.height
}

/// The rectangle from the middle of one end to the middle of the other, width across.
fn strip(foot: [f64; 2], head: [f64; 2], width: f64) -> Vec<Vec<f64>> {
    let length = (head[0] - foot[0]).hypot(head[1] - foot[1]);
    let (lx, lz) = (
        (head[1] - foot[1]) / length * width / 2.0,
        -(head[0] - foot[0]) / length * width / 2.0,
    );
    vec![
        vec![foot[0] - lx, foot[1] - lz],
        vec![head[0] - lx, head[1] - lz],
        vec![head[0] + lx, head[1] + lz],
        vec![foot[0] + lx, foot[1] + lz],
    ]
}

/// A polygon's corners as edges of no length, for boxing them.
fn point_edges(points: &[[f64; 2]]) -> Vec<PlanEdge> {
    points
        .iter()
        .map(|&pt| PlanEdge {
            from: pt,
            to: pt,
            ..Default::default()
        })
        .collect()
}

/// The points that bound an edge from above: its ends, or an arc's whole circle's corners.
fn edge_bounds(e: &PlanEdge) -> [[f64; 2]; 2] {
    if e.arc {
        return [
            [e.centre[0] - e.radius, e.centre[1] - e.radius],
            [e.centre[0] + e.radius, e.centre[1] + e.radius],
        ];
    }
    [e.from, e.to]
}

fn edges_box(edges: &[PlanEdge], pad: f64) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for e in edges {
        for pt in edge_bounds(e) {
            b[0] = b[0].min(pt[0] - pad);
            b[1] = b[1].min(pt[1] - pad);
            b[2] = b[2].max(pt[0] + pad);
            b[3] = b[3].max(pt[1] + pad);
        }
    }
    b
}

/// Reads a structure's plan for walking on.
pub fn prepare(s: &Structure) -> PreparedStructure {
    let mut p = PreparedStructure {
        slabs: Vec::new(),
        walls: Vec::new(),
        slopes: Vec::new(),
        drops: Vec::new(),
        roofs: Vec::new(),
        hulls: Vec::new(),
        box_: [0.0; 6],
        thinnest: 0.0,
        footprint: Vec::new(),
        courts: Vec::new(),
        cells: HashMap::new(),
        objects: Vec::new(),
        nav: OnceLock::new(),
    };
    for f in &s.floors {
        // Doors' leaves stand in the way as objects do, written out with their footprints.
        for o in f.objects.iter().chain(&f.doors) {
            let (Some(footprint), Some(height)) = (&o.footprint, o.height) else {
                continue;
            };
            // Its footprint and height are its kind's, unscaled: it stands in the way at its
            // scale, as one placed on a Land does, and a tilted one's solid is scaled where it stands.
            let solid = crate::fill::tilted_footprint(o.tilt, footprint, height);
            p.objects.push(
                Thing {
                    kind: o.kind.clone(),
                    x: o.at[0],
                    z: o.at[1],
                    yaw: o.yaw,
                    tilt: o.tilt,
                    spin: o.spin,
                    scale: o.scale,
                    y: f.y + o.up,
                    footprint: footprint.scaled(o.scale),
                    height: height * o.scale,
                    solid,
                    ..Default::default()
                }
                .upright_spin_in_yaw(),
            );
        }
    }
    let mut floors: HashMap<&str, &StructureFloor> = HashMap::new();
    let mut holes: HashMap<&str, Vec<PlanRing>> = HashMap::new();
    for f in &s.floors {
        floors.insert(&f.id, f);
        for h in &f.holes {
            holes.entry(&f.id).or_default().push(PlanRing::new(h));
        }
    }
    for c in &s.connections {
        if c.kind == "drop" {
            holes.entry(&c.floor).or_default().push(PlanRing::new(&c.outline));
            p.drops.push(PlanRing::new(&c.outline));
            continue;
        }
        let (Some(lower), Some(upper)) = (floors.get(c.lower.as_str()), floors.get(c.upper.as_str())) else {
            continue;
        };
        // Its flights are slopes, and its landing or steps floors (slopes.rs).
        let parts = slope_parts(c, lower, upper);
        holes
            .entry(&c.upper)
            .or_default()
            .push(PlanRing::new(&parts.footprint));
        for f in &parts.flights {
            let run = (f.head[0] - f.foot[0]).hypot(f.head[1] - f.foot[1]);
            p.slopes.push(PlanSlope {
                foot: f.foot,
                way: [(f.head[0] - f.foot[0]) / run, (f.head[1] - f.foot[1]) / run],
                run,
                half: f.width / 2.0,
                low: f.low,
                rise: f.rise,
                edges: PlanRing::new(&strip(f.foot, f.head, f.width)),
            });
        }
        for st in &parts.steps {
            p.slabs.push(PlanSlab {
                top: st.top,
                bottom: st.bottom,
                edges: PlanRing::new(&st.outline),
                ..Default::default()
            });
        }
    }
    for f in &s.floors {
        for area in &f.areas {
            p.slabs.push(PlanSlab {
                top: f.y,
                bottom: f.y - s.floor_thickness(f),
                out: 0.0,
                edges: PlanRing::new(area),
                holes: holes.get(f.id.as_str()).cloned().unwrap_or_default(),
                roof: false,
            });
        }
    }
    p.slabs.extend(plinth_slabs(s));
    let mut roof_walls = Vec::new(); // end walls and balconies' edges, walked as walls
    for r in &s.roofs {
        let shape = shape_of(r, s);
        if shape.flat {
            p.slabs.push(PlanSlab {
                top: r.y + shape.thickness,
                bottom: r.y,
                out: r.overhang,
                edges: PlanRing::new(&r.outline),
                holes: Vec::new(),
                roof: true,
            });
        }
        for f in &shape.faces {
            p.roofs.push(PlanRoof {
                face: f.clone(),
                thickness: shape.thickness,
                slope: f.plane[0].hypot(f.plane[1]),
            });
        }
        for e in &shape.ends {
            let mut top = f64::NEG_INFINITY;
            for pt in &e.profile {
                top = top.max(pt[1]);
            }
            roof_walls.push(PlanWall {
                edge: PlanEdge::new(e.from, e.to, 0.0),
                half: shape.thickness / 2.0,
                bottom: r.y,
                top,
                openings: Vec::new(),
                profile: Some(e.profile.clone()),
            });
        }
        for e in balcony_edges(r, s) {
            let mut w = PlanWall {
                edge: PlanEdge::new(e.from, e.to, 0.0),
                half: e.half,
                bottom: e.bottom,
                top: e.top,
                openings: Vec::new(),
                profile: None,
            };
            if e.rail {
                w.openings = vec![PlanOpening {
                    from: 0.0,
                    to: w.edge.length,
                    low: e.bottom,
                    high: e.top,
                    glass: true,
                    translucent: false,
                }];
            }
            roof_walls.push(w);
        }
    }
    // Stairwells' rails, as balconies' are.
    for c in &s.connections {
        for e in slope_rails(c, s) {
            let edge = PlanEdge::new(e.from, e.to, 0.0);
            roof_walls.push(PlanWall {
                edge,
                half: e.half,
                bottom: e.bottom,
                top: e.top,
                openings: vec![PlanOpening {
                    from: 0.0,
                    to: edge.length,
                    low: e.bottom,
                    high: e.top,
                    glass: true,
                    translucent: false,
                }],
                profile: None,
            });
        }
    }
    for f in &s.floors {
        for w in &f.walls {
            let height = wall_height(f, w);
            let mut wall = PlanWall {
                edge: PlanEdge::new(w.from, w.to, w.arc),
                half: s.wall_thickness(w) / 2.0,
                bottom: f.y,
                top: f.y + height,
                openings: Vec::new(),
                profile: None,
            };
            if w.rail {
                // A rail stops walkers but not sight, as glass does.
                wall.openings = vec![PlanOpening {
                    from: 0.0,
                    to: wall.edge.length,
                    low: f.y,
                    high: f.y + height,
                    glass: true,
                    translucent: false,
                }];
                p.walls.push(wall);
                continue;
            }
            for o in &w.openings {
                let mut base = f.y;
                if !o.floor.is_empty()
                    && let Some(onto) = floors.get(o.floor.as_str())
                {
                    base = onto.y;
                }
                wall.openings.push(PlanOpening {
                    from: o.along,
                    to: o.along + o.width,
                    low: base + o.sill,
                    high: base + o.sill + o.height,
                    glass: o.glass || o.translucent,
                    translucent: o.translucent,
                });
            }
            p.walls.push(wall);
        }
    }
    p.walls.extend(roof_walls);
    p.walls.extend(stilt_walls(s));
    for area in footprint_areas(s) {
        p.footprint.push(PlanRing::new(&area));
    }
    for h in footprint_holes(s) {
        p.courts.push(PlanRing::new(&h));
    }
    if let Some(hull) = &s.hull
        && s.kind == "ship"
    {
        let thickness = hull_thickness(hull);
        for tri in hull_facets(hull) {
            p.hulls.push(PlanFacet::new(tri, thickness));
        }
    }
    p.box_ = [
        f64::INFINITY,
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let take = |b: &mut [f64; 6], edges: &[PlanEdge], pad: f64, low: f64, high: f64| {
        for e in edges {
            for pt in edge_bounds(e) {
                b[0] = b[0].min(pt[0] - pad);
                b[2] = b[2].min(pt[1] - pad);
                b[3] = b[3].max(pt[0] + pad);
                b[5] = b[5].max(pt[1] + pad);
            }
        }
        b[1] = b[1].min(low);
        b[4] = b[4].max(high);
    };
    p.thinnest = STRUCTURE_THICKNESS_FT;
    for sl in &p.slabs {
        take(&mut p.box_, &sl.edges.0, sl.out, sl.bottom, sl.top);
        p.thinnest = p.thinnest.min(sl.top - sl.bottom);
    }
    for sl in &p.slopes {
        take(
            &mut p.box_,
            &sl.edges.0,
            0.0,
            sl.low - STRUCTURE_THICKNESS_FT,
            sl.low + sl.rise,
        );
    }
    for w in &p.walls {
        take(&mut p.box_, &[w.edge], w.half, w.bottom, w.top);
        p.thinnest = p.thinnest.min(w.half * 2.0);
    }
    for f in &p.roofs {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for pt in &f.face.points {
            let h = height_on(f.face.plane, pt[0], pt[1]);
            low = low.min(h);
            high = high.max(h + f.thickness);
        }
        take(&mut p.box_, &point_edges(&f.face.points), 0.0, low, high);
        p.thinnest = p.thinnest.min(f.thickness);
    }
    for f in &p.hulls {
        let edge = PlanEdge {
            from: [f.box_[0], f.box_[2]],
            to: [f.box_[3], f.box_[5]],
            ..Default::default()
        };
        take(&mut p.box_, &[edge], 0.0, f.box_[1], f.box_[4]);
        p.thinnest = p.thinnest.min(f.half * 2.0);
    }
    p.index();
    p
}

/// The cells from a to b along one way.
fn cell_span(a: f64, b: f64) -> std::ops::RangeInclusive<i64> {
    (a / STRUCTURE_CELL_FT).floor() as i64..=(b / STRUCTURE_CELL_FT).floor() as i64
}

impl PreparedStructure {
    /// Whether (x, z) at height y, in the structure's own feet, is on the top of one of its flat
    /// roofs rather than a floor.
    pub(crate) fn on_roof(&self, x: f64, y: f64, z: f64) -> bool {
        let at = |s: &&PlanSlab| (s.top - y).abs() < 0.01 && s.on(x, z);
        self.slabs.iter().filter(at).all(|s| s.roof) && self.slabs.iter().any(|s| s.roof && at(&s))
    }
}

impl PreparedStructure {
    fn index(&mut self) {
        let mut cells: HashMap<(i64, i64), PlanCell> = HashMap::new();
        let mut put = |b: [f64; 4], add: &dyn Fn(&mut PlanCell)| {
            for cz in cell_span(b[1], b[3]) {
                for cx in cell_span(b[0], b[2]) {
                    add(cells.entry((cx, cz)).or_default());
                }
            }
        };
        for (k, sl) in self.slabs.iter().enumerate() {
            put(edges_box(&sl.edges.0, sl.out), &|c| c.slabs.push(k));
        }
        for (k, w) in self.walls.iter().enumerate() {
            put(edges_box(&[w.edge], w.half), &|c| c.walls.push(k));
        }
        for (k, sl) in self.slopes.iter().enumerate() {
            put(edges_box(&sl.edges.0, 0.0), &|c| c.slopes.push(k));
        }
        for (k, f) in self.roofs.iter().enumerate() {
            put(edges_box(&point_edges(&f.face.points), 0.0), &|c| c.roofs.push(k));
        }
        for (k, f) in self.hulls.iter().enumerate() {
            let b = f.box_;
            put([b[0], b[2], b[3], b[5]], &|c| c.hulls.push(k));
        }
        self.cells = cells;
    }

    /// The solids reaching the squares within reach of (x, z), each once, by their place in the
    /// prepared lists.
    fn near(&self, x: f64, z: f64, reach: f64) -> Cow<'_, PlanCell> {
        let (xs, zs) = (cell_span(x - reach, x + reach), cell_span(z - reach, z + reach));
        if xs.start() == xs.end() && zs.start() == zs.end() {
            return match self.cells.get(&(*xs.start(), *zs.start())) {
                Some(c) => Cow::Borrowed(c),
                None => Cow::Owned(PlanCell::default()),
            };
        }
        let mut out = PlanCell::default();
        let mut seen: HashSet<(u8, usize)> = HashSet::new(); // [kind, index]
        for cz in zs {
            for cx in xs.clone() {
                let Some(c) = self.cells.get(&(cx, cz)) else {
                    continue;
                };
                for (kind, from, to) in [
                    (0, &c.slabs, &mut out.slabs),
                    (1, &c.walls, &mut out.walls),
                    (2, &c.slopes, &mut out.slopes),
                    (3, &c.roofs, &mut out.roofs),
                    (4, &c.hulls, &mut out.hulls),
                ] {
                    for &k in from {
                        if seen.insert((kind, k)) {
                            to.push(k);
                        }
                    }
                }
            }
        }
        Cow::Owned(out)
    }

    /// The box round everything solid in it, x0, y0, z0, x1, y1, z1, all infinite for a structure
    /// with nothing in it.
    pub fn bounds(&self) -> [f64; 6] {
        self.box_
    }

    /// The top of the highest floor, flat roof or sloped roof over (x, z), or -infinity: what's
    /// over a spot for the day, as walls' tops and stairs don't cover much.
    pub fn cover_at(&self, x: f64, z: f64) -> f64 {
        let here = self.near(x, z, 0.0);
        let mut top = f64::NEG_INFINITY;
        for s in here.slabs.iter().map(|&k| &self.slabs[k]) {
            if s.top > top && s.on(x, z) {
                top = s.top;
            }
        }
        for f in here.roofs.iter().map(|&k| &self.roofs[k]) {
            if holds(&f.face.points, x, z) {
                top = top.max(height_on(f.face.plane, x, z) + f.thickness);
            }
        }
        top
    }

    /// Its floors' objects, in its own feet, y their bottoms.
    pub fn objects(&self) -> &[Thing] {
        &self.objects
    }

    /// Whether (x, z) is in the structure as seen from above: over one of its floors, or in a
    /// courtyard.
    pub(crate) fn within(&self, x: f64, z: f64) -> bool {
        self.footprint
            .iter()
            .chain(&self.courts)
            .chain(self.slabs.iter().map(|s| &s.edges))
            .any(|r| r.inside(x, z))
    }

    /// Whether (x, z) is inside the structure's footprint, where the ground isn't drawn or stood
    /// on: in an area of it, and not in a hole in one.
    pub fn in_footprint(&self, x: f64, z: f64) -> bool {
        if self.courts.iter().any(|r| r.inside(x, z)) {
            return false;
        }
        self.footprint.iter().any(|r| r.inside(x, z))
    }

    /// The heights you could stand on along the upright line through (x, z), lowest first: floors'
    /// and flat roofs' tops, walls' tops, and stairs, ramps, sloped roofs and a hull's facets no
    /// steeper than steepest (rise over run).
    pub fn footholds(&self, x: f64, z: f64, steepest: f64) -> Vec<f64> {
        self.foothold_slopes(x, z, steepest).0
    }

    /// footholds, and how steep each one's face is, rise over run.
    pub fn foothold_slopes(&self, x: f64, z: f64, steepest: f64) -> (Vec<f64>, Vec<f64>) {
        // Each a height and its slope.
        let mut found: Vec<(f64, f64)> = Vec::new();
        let here = self.near(x, z, 0.0);
        for s in here.slabs.iter().map(|&k| &self.slabs[k]) {
            if s.on(x, z) {
                found.push((s.top, 0.0));
            }
        }
        for s in here.slopes.iter().map(|&k| &self.slopes[k]) {
            if let Some(y) = s.at(x, z)
                && s.rise / s.run <= steepest + STRUCTURE_EPS
            {
                found.push((y, s.rise / s.run));
            }
        }
        for w in here.walls.iter().map(|&k| &self.walls[k]) {
            if w.profile.is_some() {
                continue; // under its roof
            }
            let (gap, along) = w.edge.near(x, z);
            if gap <= w.half
                && along > 0.0
                && along < w.edge.length
                && w.opening(along, w.top, w.top, Through::Walking).is_none()
            {
                found.push((w.top, 0.0));
            }
        }
        // A roof's faces meet along its ridges and hips, so a point there is on two at one height,
        // and a hull's facets meet along their edges as a roof's faces do: one foothold, the
        // gentler.
        let mut roof_tops: Vec<(f64, f64)> = Vec::new();
        let mut add_roof = |y: f64, slope: f64| {
            for t in roof_tops.iter_mut() {
                if (t.0 - y).abs() < 1e-6 {
                    t.1 = t.1.min(slope);
                    return;
                }
            }
            roof_tops.push((y, slope));
        };
        for f in here.roofs.iter().map(|&k| &self.roofs[k]) {
            if f.slope > steepest + STRUCTURE_EPS || !holds(&f.face.points, x, z) {
                continue;
            }
            add_roof(height_on(f.face.plane, x, z) + f.thickness, f.slope);
        }
        for f in here.hulls.iter().map(|&k| &self.hulls[k]) {
            if let Some(y) = f.top(x, z, steepest) {
                add_roof(y, f.n[0].hypot(f.n[2]) / f.n[1].abs());
            }
        }
        found.extend(roof_tops);
        found.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        found.into_iter().unzip()
    }

    /// The lowest face of a ship's hull over (x, z), its inside, or None where there's no hull:
    /// over it the water's kept out.
    pub fn hull_floor(&self, x: f64, z: f64) -> Option<f64> {
        let here = self.near(x, z, 0.0);
        here.hulls
            .iter()
            .filter_map(|&k| self.hulls[k].top(x, z, f64::INFINITY))
            .reduce(f64::min)
    }

    /// How near the solids come to the upright line at (x, z) from ground to top, in feet across: 0
    /// inside one, to what's going `through`.
    fn gap_up(&self, x: f64, z: f64, ground: f64, top: f64, reach: f64, through: Through) -> f64 {
        let mut best = f64::INFINITY;
        let by = self.near(x, z, reach);
        for s in by.slabs.iter().map(|&k| &self.slabs[k]) {
            if s.top < ground || s.bottom > top {
                continue;
            }
            // A hole only counts inside the slab: a stairway's past the floor's edge is open air.
            let inside = s.in_outline(x, z);
            let hole = s.holes.iter().find(|h| inside && h.inside(x, z));
            if let Some(hole) = hole {
                best = best.min(hole.gap(x, z));
            } else if inside {
                best = 0.0;
            } else {
                best = best.min(s.edges.gap(x, z) - s.out);
            }
        }
        for s in by.slopes.iter().map(|&k| &self.slopes[k]) {
            let (u, n) = s.frame(x, z);
            let cu = 0f64.max(s.run.min(u));
            let y = s.low + s.rise * cu / s.run;
            if y < ground || y - STRUCTURE_THICKNESS_FT > top {
                continue;
            }
            best = best.min((u - cu).hypot(0f64.max(n.abs() - s.half)));
        }
        for f in by.roofs.iter().map(|&k| &self.roofs[k]) {
            // The face's solid nearest the line, at the height it's there.
            let (mut gap, mut at) = (0.0, [x, z]);
            if !holds(&f.face.points, x, z) {
                (gap, at) = nearest_on(&f.face.points, x, z);
            }
            let y = height_on(f.face.plane, at[0], at[1]);
            if y <= top && y + f.thickness >= ground {
                best = best.min(gap);
            }
        }
        for f in by.hulls.iter().map(|&k| &self.hulls[k]) {
            if let Some(gap) = f.gap(x, z, ground, top) {
                best = best.min(gap);
            }
        }
        for w in by.walls.iter().map(|&k| &self.walls[k]) {
            if w.bottom > top {
                continue;
            }
            let (gap, along) = w.edge.near(x, z);
            let (low, high) = (ground.max(w.bottom), top.min(w.top_at(along)));
            if low > high {
                continue;
            }
            if along > 0.0
                && along < w.edge.length
                && let Some(o) = w.opening(along, low, high, through)
            {
                let jamb = (along - o.from).min(o.to - along);
                best = best.min(0f64.max(gap - w.half).hypot(jamb));
                continue;
            }
            best = best.min(0f64.max(gap - w.half));
        }
        best
    }

    /// Whether the structure runs into an upright cylinder at (x, z), radius round, from ground to
    /// top.
    pub fn hits_trunk(&self, x: f64, z: f64, radius: f64, ground: f64, top: f64) -> bool {
        self.gap_up(x, z, ground, top, radius, Through::Walking) < radius
    }

    /// Whether a point is inside one of the structure's solids, to what's going `through`.
    pub fn solid_at(&self, pt: [f64; 3], through: Through) -> bool {
        let [x, y, z] = pt;
        let here = self.near(x, z, 0.0);
        for s in here.slabs.iter().map(|&k| &self.slabs[k]) {
            if y <= s.top && y >= s.bottom && s.on(x, z) {
                return true;
            }
        }
        for s in here.slopes.iter().map(|&k| &self.slopes[k]) {
            if let Some(top) = s.at(x, z)
                && y <= top
                && y >= top - STRUCTURE_THICKNESS_FT
            {
                return true;
            }
        }
        for f in here.roofs.iter().map(|&k| &self.roofs[k]) {
            if !holds(&f.face.points, x, z) {
                continue;
            }
            let under = height_on(f.face.plane, x, z);
            if y >= under && y <= under + f.thickness {
                return true;
            }
        }
        for f in here.hulls.iter().map(|&k| &self.hulls[k]) {
            if f.holds(pt) {
                return true;
            }
        }
        for w in here.walls.iter().map(|&k| &self.walls[k]) {
            if y < w.bottom || y > w.top {
                continue;
            }
            let (gap, along) = w.edge.near(x, z);
            if gap <= w.half && y <= w.top_at(along) && w.opening(along, y, y, through).is_none() {
                return true;
            }
        }
        false
    }

    /// The share of the way from a to b that's inside the box, from and to, or None for none.
    fn clipped(&self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        let (mut from, mut to) = (0.0f64, 1.0f64);
        for k in 0..3 {
            let d = b[k] - a[k];
            if d.abs() < STRUCTURE_EPS {
                if a[k] < self.box_[k] || a[k] > self.box_[k + 3] {
                    return None;
                }
                continue;
            }
            let (s, t) = ((self.box_[k] - a[k]) / d, (self.box_[k + 3] - a[k]) / d);
            from = from.max(s.min(t));
            to = to.min(s.max(t));
            if from > to {
                return None;
            }
        }
        Some((from, to))
    }

    /// Whether the straight line from a to b goes into the structure: into a solid past its start
    /// that the start isn't already in, to what's going `through`.
    pub fn enters(&self, a: [f64; 3], b: [f64; 3], through: Through) -> bool {
        let Some((from, to)) = self.clipped(a, b) else {
            return false;
        };
        let length = (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2]);
        let step = STRUCTURE_SIGHT_STEP_FT.min(self.thinnest / 2.0) / length.max(STRUCTURE_EPS);
        let mut free = !self.solid_at(a, through);
        let mut t = from.max(step);
        while t <= to + step / 2.0 {
            let u = t.min(1.0);
            let inside = self.solid_at(
                [
                    a[0] + (b[0] - a[0]) * u,
                    a[1] + (b[1] - a[1]) * u,
                    a[2] + (b[2] - a[2]) * u,
                ],
                through,
            );
            if inside && free {
                return true;
            }
            if !inside {
                free = true;
            }
            t += step;
        }
        false
    }
}

/// Degrees in radians, as the Go server works them out.
fn radians(deg: f64) -> f64 {
    deg * PI / 180.0
}

#[cfg(test)]
mod tests;
