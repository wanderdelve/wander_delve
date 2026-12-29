//! Coarse connectivity for path searches: the ground is cut into chunks of PATH_CHUNK_CELLS cells a
//! side, and the places a walker goes in each, a cell's level, a piece of a mesh or the ground
//! outside a structure's entrance, into components: the places it gets from each to each other by
//! the steps a search takes, there and back, as off a ledge and up its ramp. A step it can't take
//! back, as off a ledge with no way up, links one component to another, and one out of the chunk,
//! onto the ground or through a structure, is an exit. A search that can't get from its start's
//! component to its goal's by links and exits can't get there by its own steps either. A port of the
//! Go server's pathchunks.go.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};

use wanderdelve_ground::{Entrance, MeshSpot, SWIM_DEPTH, Sample};

use crate::ground::{DipWatch, NavGround, StrideGround, Wrap};
use crate::pathdoors::{EntranceKey, PathDoors, doors_of};
use crate::pathing::{Here, PATH_CELL_FT, PathKey, cell_middle, key_of};
use crate::pathmeshes::{PathMeshes, meshes_of};
use crate::pathsteps::{PathStep, PathSteps, step_to, steps_of};

/// How many of the path grid's cells across a chunk is, and how many feet.
pub(crate) const PATH_CHUNK_CELLS: i64 = 8;
pub(crate) const PATH_CHUNK_FT: f64 = PATH_CHUNK_CELLS as f64 * PATH_CELL_FT;
const CHUNK_CELLS: usize = (PATH_CHUNK_CELLS * PATH_CHUNK_CELLS) as usize;

/// Which chunk: the cells from x * PATH_CHUNK_CELLS across, and z the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PathChunkKey {
    pub(crate) x: i64,
    pub(crate) z: i64,
}

/// The chunk continent (x, z) is in.
pub(crate) fn chunk_at(x: f64, z: f64) -> PathChunkKey {
    PathChunkKey {
        x: (x / PATH_CHUNK_FT).floor() as i64,
        z: (z / PATH_CHUNK_FT).floor() as i64,
    }
}

/// Somewhere a search goes, as a chunk keeps it: a cell's level (PathKey, with no door or piece), a
/// piece of a mesh, or the ground outside an entrance.
#[derive(Debug, Clone)]
pub(crate) enum PathPlace {
    Cell(PathKey),
    Piece(MeshSpot),
    Door(Entrance),
}

impl PartialEq for PathPlace {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (PathPlace::Cell(a), PathPlace::Cell(b)) => a == b,
            (PathPlace::Piece(a), PathPlace::Piece(b)) => a == b,
            (PathPlace::Door(a), PathPlace::Door(b)) => EntranceKey::of(a) == EntranceKey::of(b),
            _ => false,
        }
    }
}

impl Eq for PathPlace {}

impl Hash for PathPlace {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            PathPlace::Cell(k) => (0u8, k).hash(state),
            PathPlace::Piece(s) => (1u8, s).hash(state),
            PathPlace::Door(e) => (2u8, EntranceKey::of(e)).hash(state),
        }
    }
}

pub(crate) fn cell_chunk(k: PathKey) -> PathChunkKey {
    PathChunkKey {
        x: k.x.div_euclid(PATH_CHUNK_CELLS),
        z: k.z.div_euclid(PATH_CHUNK_CELLS),
    }
}

/// A chunk's components, for a walker: which one each place in it is in, the ones each gets to by a
/// step it can't take back, and the steps out of it, from each, to the places of the chunks round
/// it. It's kept small, since a server keeps many thousands: each cell's levels in one list, and
/// each exit by where it goes from the chunk's corner.
#[derive(Debug, Clone)]
pub(crate) struct PathChunk {
    pub(crate) key: PathChunkKey,
    /// Where each cell's levels start in levels, x by z.
    cell_start: [u16; CHUNK_CELLS + 1],
    levels: Vec<ChunkLevel>,
    pieces: Vec<ChunkPiece>,
    doors: Vec<ChunkDoor>,
    /// Where each component's links start in link_to.
    link_start: Vec<u16>,
    pub(crate) link_to: Vec<ChunkLink>,
    exits: Vec<ChunkExit>,
    /// The places exits go to that aren't cells near the chunk.
    far: Vec<ChunkFar>,
}

impl PathChunk {
    /// A chunk with nothing in it, for tests of keeping chunks.
    #[cfg(test)]
    pub(crate) fn empty(key: PathChunkKey) -> PathChunk {
        PathChunk {
            key,
            cell_start: [0; CHUNK_CELLS + 1],
            levels: Vec::new(),
            pieces: Vec::new(),
            doors: Vec::new(),
            link_start: vec![0],
            link_to: Vec::new(),
            exits: Vec::new(),
            far: Vec::new(),
        }
    }
}

/// A link to a component, for the walkers its mark lets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkLink {
    pub(crate) to: u16,
    pub(crate) mark: StepMark,
}

/// A level of a cell, and its component.
#[derive(Debug, Clone, Copy)]
struct ChunkLevel {
    y: i16,
    comp: u16,
}

/// A piece of a mesh with its middle in the chunk, and its component.
#[derive(Debug, Clone, Copy)]
struct ChunkPiece {
    spot: MeshSpot,
    comp: u16,
}

/// The ground outside an entrance in the chunk, and its component.
#[derive(Debug, Clone)]
struct ChunkDoor {
    door: Entrance,
    comp: u16,
}

/// A step out of a chunk from a component: to the level y of the cell x, z from the chunk's corner,
/// or where far isn't 0, to the place far - 1 of the chunk's far.
#[derive(Debug, Clone, Copy)]
struct ChunkExit {
    from: u16,
    far: u16,
    x: i16,
    z: i16,
    y: i16,
    mark: StepMark,
}

/// A place an exit goes to that a ChunkExit can't hold, and where it gets to it.
#[derive(Debug, Clone)]
struct ChunkFar {
    to: PathPlace,
    chunk: PathChunkKey,
    at: [f64; 3],
}

/// A step out of a chunk, from one of its components to a place in another chunk, that it gets to
/// at `at`: for a cell, its middle on its level.
#[derive(Debug, Clone)]
pub(crate) struct PathExit {
    pub(crate) from: i32,
    pub(crate) to: PathPlace,
    /// to's chunk.
    pub(crate) chunk: PathChunkKey,
    pub(crate) at: [f64; 3],
    pub(crate) mark: StepMark,
}

impl PathChunk {
    /// The component a place in the chunk is in, or None where it's not one of the chunk's.
    pub(crate) fn component(&self, p: &PathPlace) -> Option<i32> {
        match p {
            PathPlace::Cell(k) => {
                let (i, z) = (
                    k.x - self.key.x * PATH_CHUNK_CELLS,
                    k.z - self.key.z * PATH_CHUNK_CELLS,
                );
                if !(0..PATH_CHUNK_CELLS).contains(&i) || !(0..PATH_CHUNK_CELLS).contains(&z) {
                    return None;
                }
                let i = (i * PATH_CHUNK_CELLS + z) as usize;
                // its level, or else one a level from it: a sloped floor's level at a cell's edge,
                // where a step off a piece lands, can be the next from the one at its middle
                let start = self.cell_start[i] as usize;
                let mut near = None;
                for (n, l) in self.levels[start..self.cell_start[i + 1] as usize]
                    .iter()
                    .enumerate()
                {
                    if l.y as i64 == k.y {
                        return Some(l.comp as i32);
                    }
                    if l.y as i64 == k.y - 1 || l.y as i64 == k.y + 1 {
                        near = Some(start + n);
                    }
                }
                near.map(|n| self.levels[n].comp as i32)
            }
            PathPlace::Piece(s) => self.pieces.iter().find(|q| q.spot == *s).map(|q| q.comp as i32),
            PathPlace::Door(e) => self.doors.iter().find(|d| d.door == *e).map(|d| d.comp as i32),
        }
    }

    /// Each of the chunk's places, with its component.
    pub(crate) fn places(&self) -> impl Iterator<Item = (PathPlace, i32)> + '_ {
        let cells = (0..CHUNK_CELLS).flat_map(move |i| {
            let x = self.key.x * PATH_CHUNK_CELLS + i as i64 / PATH_CHUNK_CELLS;
            let z = self.key.z * PATH_CHUNK_CELLS + i as i64 % PATH_CHUNK_CELLS;
            self.levels[self.cell_start[i] as usize..self.cell_start[i + 1] as usize]
                .iter()
                .map(move |l| {
                    let k = PathKey {
                        x,
                        z,
                        y: l.y as i64,
                        ..Default::default()
                    };
                    (PathPlace::Cell(k), l.comp as i32)
                })
        });
        let pieces = self
            .pieces
            .iter()
            .map(|q| (PathPlace::Piece(q.spot), q.comp as i32));
        let doors = self
            .doors
            .iter()
            .map(|d| (PathPlace::Door(d.door.clone()), d.comp as i32));
        cells.chain(pieces).chain(doors)
    }

    /// The components a component gets to by a step it can't take back, or that only some walkers
    /// take.
    pub(crate) fn links(&self, comp: i32) -> &[ChunkLink] {
        let c = comp as usize;
        &self.link_to[self.link_start[c] as usize..self.link_start[c + 1] as usize]
    }

    /// The chunk's exits.
    pub(crate) fn outs(&self) -> impl Iterator<Item = PathExit> + '_ {
        self.exits.iter().map(|e| {
            if e.far > 0 {
                let f = &self.far[e.far as usize - 1];
                return PathExit {
                    from: e.from as i32,
                    to: f.to.clone(),
                    chunk: f.chunk,
                    at: f.at,
                    mark: e.mark,
                };
            }
            let k = PathKey {
                x: self.key.x * PATH_CHUNK_CELLS + e.x as i64,
                z: self.key.z * PATH_CHUNK_CELLS + e.z as i64,
                y: e.y as i64,
                ..Default::default()
            };
            PathExit {
                from: e.from as i32,
                to: PathPlace::Cell(k),
                chunk: cell_chunk(k),
                at: [
                    cell_middle(k.x),
                    k.y as f64 * crate::pathing::PATH_LEVEL_FT,
                    cell_middle(k.z),
                ],
                mark: e.mark,
            }
        })
    }
}

// A chunk's components are for every walker the chunks tell about, of any stride up to the most and
// any radius up to half that: its places get to each other by the steps every one of them takes. A
// step only some take, as across a dip only a long stride crosses or through a narrow entrance, is a
// link or an exit marked with the walkers that take it, and a search goes by the ones its walker
// does.

/// The strides a chunk tells steps apart by: a step only a walker with a stride over one of them
/// takes is marked with the next.
pub(crate) const PATH_STRIDES: [f64; 7] = [0.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0];

/// The widest walker the chunks tell about.
pub(crate) const PATH_RADIUS_MOST: f64 = 6.0;

/// The walker a search is for, as its chunks' marks tell walkers apart: how far it strides, and how
/// wide it is for doors. The chunks are for walkers that take to water any way.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct PathWalker {
    pub(crate) stride: f64,
    pub(crate) radius: f64,
}

impl PathWalker {
    /// Whether the chunks tell about a walker.
    pub(crate) fn told(&self) -> bool {
        self.stride <= PATH_STRIDES[PATH_STRIDES.len() - 1] && self.radius <= PATH_RADIUS_MOST
    }
}

/// The walkers that take a step: those with a stride over PATH_STRIDES[over-1], or any where over
/// is 0, and a radius of at most wide sixteenths of a foot, or any where it's 255.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct StepMark {
    pub(crate) over: u8,
    pub(crate) wide: u8,
}

/// A StepMark's wide for walkers of radius up to r, rounded up.
pub(crate) fn wide_mark(r: f64) -> u8 {
    (r * 16.0).ceil().min(u8::MAX as f64) as u8
}

impl StepMark {
    /// Whether the walker takes a step so marked.
    pub(crate) fn lets(&self, w: PathWalker) -> bool {
        (self.over == 0 || w.stride > PATH_STRIDES[self.over as usize - 1])
            && (self.wide == u8::MAX || w.radius * 16.0 <= self.wide as f64)
    }

    /// Whether every walker the chunks tell about takes a step so marked.
    pub(crate) fn free(&self) -> bool {
        self.over == 0 && self.wide as f64 >= PATH_RADIUS_MOST * 16.0
    }

    /// Whether every walker that takes a step marked o takes one marked self.
    pub(crate) fn covers(&self, o: &StepMark) -> bool {
        self.over <= o.over && self.wide >= o.wide
    }
}

/// Puts m among marks, leaving out those it covers, unless one covers it.
pub(crate) fn add_mark(marks: &mut Vec<StepMark>, m: StepMark) {
    if marks.iter().any(|o| o.covers(&m)) {
        return;
    }
    marks.retain(|o| !m.covers(o));
    marks.push(m);
}

/// A search's places, as its meshes and doors tell them by its keys.
pub(crate) struct Places<'a> {
    pub(crate) meshes: &'a PathMeshes<'a>,
    pub(crate) doors: &'a PathDoors<'a>,
}

/// The places of a search's keys, by its meshes and doors.
pub(crate) fn places_of<'a>(meshes: &'a PathMeshes<'a>, doors: &'a PathDoors<'a>) -> Places<'a> {
    Places { meshes, doors }
}

impl Places<'_> {
    /// The place feet at `at` are in.
    pub(crate) fn place(&self, at: [f64; 3]) -> PathPlace {
        self.place_of(self.meshes.key(at))
    }

    /// The place a search's key is.
    pub(crate) fn place_of(&self, k: PathKey) -> PathPlace {
        if k.piece > 0 {
            return PathPlace::Piece(self.meshes.known(k.piece));
        }
        if k.door > 0 {
            return PathPlace::Door(self.doors.known(k.door));
        }
        PathPlace::Cell(k)
    }

    /// The chunk a place is in, or None where it's not known: a piece's is where its middle is.
    pub(crate) fn chunk_of(&self, p: &PathPlace) -> Option<PathChunkKey> {
        match p {
            PathPlace::Piece(s) => {
                let mid = self.meshes.g?.mesh_middle(*s).ok()?;
                Some(chunk_at(mid[0], mid[2]))
            }
            PathPlace::Door(e) => Some(chunk_at(e.outside[0], e.outside[2])),
            PathPlace::Cell(k) => Some(cell_chunk(*k)),
        }
    }
}

/// A chunk's places as build_chunk finds them, and the steps between them.
struct ChunkBuild<'a> {
    key: PathChunkKey,
    places: Places<'a>,
    list: Vec<PathPlace>,
    at: Vec<[f64; 3]>,
    index: HashMap<PathPlace, usize>,
    /// The places each one steps to.
    next: Vec<Vec<ChunkNext>>,
    /// From a place's index, until they're components'.
    exits: Vec<PathExit>,
    /// The cells' levels one of the chunk's pieces stands for, where it's under a cell's middle.
    covered: Vec<CoveredLevel>,
}

/// A cell's level that piece stands for, so a step from another chunk that lands off the piece but in
/// that cell, at that level, is in the piece's component.
struct CoveredLevel {
    cell: PathKey,
    piece: PathPlace,
}

/// A step to the place at index to, for the walkers its mark lets.
#[derive(Clone, Copy)]
struct ChunkNext {
    to: usize,
    mark: StepMark,
}

/// How a walker of one stride steps, and the meshes and structures it steps by, whose keys are its
/// own.
struct ChunkWalk<'a> {
    g: &'a dyn NavGround,
    meshes: PathMeshes<'a>,
    doors: PathDoors<'a>,
    steps: Option<std::sync::Arc<PathSteps>>,
    step: PathStep,
}

impl ChunkWalk<'_> {
    /// The place w's key is.
    fn place_of(&self, k: PathKey) -> PathPlace {
        places_of(&self.meshes, &self.doors).place_of(k)
    }
}

/// How a walker steps on g, as g says, as thin as the thinnest (StrideGround with no radius).
fn walk_on(g: &dyn NavGround) -> ChunkWalk<'_> {
    let (steps, step) = steps_of(g);
    ChunkWalk {
        g,
        meshes: meshes_of(g),
        doors: doors_of(g),
        steps,
        step,
    }
}

/// walk_on, for ground watched for dips, walking each step afresh rather than by the kept steps,
/// which don't say whether it did.
fn watched_walk_on(g: &dyn NavGround) -> ChunkWalk<'_> {
    let (_, step) = steps_of(g);
    ChunkWalk {
        g,
        meshes: meshes_of(g),
        doors: doors_of(g),
        steps: None,
        step,
    }
}

/// The ground under a walker's: without its stride or how it takes to water.
fn ground_under(g: &dyn NavGround) -> &dyn NavGround {
    let mut g = g;
    while let Some((inner, Wrap::Stride { .. } | Wrap::Kept { .. })) = g.wraps() {
        g = inner;
    }
    g
}

/// A step a build finds: the place it goes to, where, and the walkers that take it.
struct ChunkStep {
    to: PathPlace,
    at: [f64; 3],
    mark: StepMark,
}

/// Finds a chunk's components on g, for every walker the chunks tell about: from each cell's middle
/// at each height there to stand, each piece with its middle in the chunk, and the ground outside
/// each entrance in it, the steps a search takes, kept as exits where they go out of it, each marked
/// with the walkers that take it (StepMark).
pub(crate) fn build_chunk(g: &dyn NavGround, key: PathChunkKey) -> PathChunk {
    let g = ground_under(g);
    let strides: Vec<StrideGround<&dyn NavGround>> = PATH_STRIDES
        .iter()
        .map(|&stride| StrideGround {
            ground: g,
            stride,
            radius: 0.0,
            mob: true,
        })
        .collect();
    let mut walks: Vec<Option<ChunkWalk>> = (0..PATH_STRIDES.len()).map(|_| None).collect();
    let dips = AtomicBool::new(false);
    let watched = StrideGround {
        ground: DipWatch {
            ground: g,
            dips: &dips,
        },
        stride: PATH_STRIDES[PATH_STRIDES.len() - 1],
        radius: 0.0,
        mob: true,
    };
    let top = watched_walk_on(&watched);
    let mut b = ChunkBuild {
        key,
        places: places_of(&top.meshes, &top.doors),
        list: Vec::new(),
        at: Vec::new(),
        index: HashMap::new(),
        next: Vec::new(),
        exits: Vec::new(),
        covered: Vec::new(),
    };
    let (x0, z0) = (key.x as f64 * PATH_CHUNK_FT, key.z as f64 * PATH_CHUNK_FT);
    if let Some(mg) = top.meshes.g
        && let Ok(pieces) = mg.mesh_pieces(x0, z0, x0 + PATH_CHUNK_FT, z0 + PATH_CHUNK_FT)
    {
        for p in pieces {
            b.add(PathPlace::Piece(p.spot), p.middle);
        }
    }
    if let Some(sg) = top.doors.g
        && let Ok(near) = sg.entrances_near(x0 + PATH_CHUNK_FT / 2.0, z0 + PATH_CHUNK_FT / 2.0, PATH_CHUNK_FT)
    {
        for e in near {
            if chunk_at(e.outside[0], e.outside[2]) == key {
                let at = e.outside;
                b.add(PathPlace::Door(e), at);
            }
        }
    }
    for i in 0..PATH_CHUNK_CELLS {
        for j in 0..PATH_CHUNK_CELLS {
            let (x, z) = (
                cell_middle(key.x * PATH_CHUNK_CELLS + i),
                cell_middle(key.z * PATH_CHUNK_CELLS + j),
            );
            if top.doors.covers(x, z) {
                continue;
            }
            let Ok(Some(s)) = g.at(x, z) else { continue };
            for h in standings(&s) {
                let at = [x, h, z];
                match b.places.place(at) {
                    p @ PathPlace::Cell(_) => {
                        b.add(p, at);
                    }
                    p @ PathPlace::Piece(_) => {
                        if b.index.contains_key(&p) {
                            b.covered.push(CoveredLevel {
                                cell: key_of(at),
                                piece: p,
                            });
                        } else {
                            b.add(PathPlace::Cell(key_of(at)), at); // another chunk's piece: the cell stands for it here
                        }
                    }
                    PathPlace::Door(_) => {}
                }
            }
        }
    }
    let mut i = 0;
    while i < b.list.len() {
        let (p, at) = (b.list[i].clone(), b.at[i]);
        // The places walkers of each stride step to from here.
        let mut takes: HashMap<usize, HashSet<PathPlace>> = HashMap::new();
        dips.store(false, Ordering::Relaxed);
        let steps = steps_from(&top, &p, at);
        for mut s in steps {
            let mut over = 0;
            // with no dip stepped across, every stride steps the same
            while dips.load(Ordering::Relaxed) && over < PATH_STRIDES.len() - 1 {
                let to = takes.entry(over).or_insert_with(|| {
                    let w = walks[over].get_or_insert_with(|| walk_on(&strides[over]));
                    steps_from(w, &p, at).into_iter().map(|t| t.to).collect()
                });
                if to.contains(&s.to) {
                    break;
                }
                over += 1;
            }
            s.mark.over = over as u8;
            b.step(i, s);
        }
        i += 1;
    }
    b.chunk()
}

/// The steps w takes from place p at `at`, as a search takes them, each marked with how wide a
/// walker fits through the entrances it goes by.
fn steps_from(w: &ChunkWalk, p: &PathPlace, at: [f64; 3]) -> Vec<ChunkStep> {
    let mut out = Vec::new();
    let mut here = Here {
        key: PathKey::default(),
        at,
        first: true,
    };
    let mut wide = f64::INFINITY;
    match p {
        PathPlace::Piece(s) => here.key = w.meshes.piece(*s),
        PathPlace::Door(e) => (here.key, wide) = (w.doors.door(e), e.width / 2.0),
        PathPlace::Cell(k) => here.key = *k,
    }
    {
        let mut push = |k: PathKey, at: [f64; 3], _: f64, _: Vec<[f64; 3]>, _: Option<[[f64; 3]; 2]>| {
            if k.door < 0 {
                return; // the end, inside a structure
            }
            let to = w.place_of(k);
            let mut fits = wide;
            if let PathPlace::Door(e) = &to {
                fits = fits.min(e.width / 2.0);
            }
            out.push(ChunkStep {
                to,
                at,
                mark: StepMark {
                    over: 0,
                    wide: wide_mark(fits),
                },
            });
        };
        if let PathPlace::Piece(_) = p {
            w.meshes.from(here, here.at, f64::INFINITY, &mut push);
            return out;
        }
        w.doors.from(here, here.at, here.at, &mut push);
        w.meshes.onto(here, &mut push);
    }
    for dx in -1..=1 {
        for dz in -1..=1 {
            let (x, z) = (cell_middle(here.key.x + dx), cell_middle(here.key.z + dz));
            if dx == 0 && dz == 0 || w.doors.covers(x, z) {
                continue;
            }
            let (end, ok, _) = step_to(w.g, w.steps.as_deref(), w.step, here.at, x, z);
            if ok {
                out.push(ChunkStep {
                    to: w.place_of(w.meshes.key(end)),
                    at: end,
                    mark: StepMark {
                        over: 0,
                        wide: wide_mark(wide),
                    },
                });
            }
        }
    }
    out
}

/// The heights at a spot to stand at, as Sample::stand_as picks from for a mob, as the chunks are
/// walked: the slabs' faces, steep ones too, the caves' floors, and the ground, or the bottom of the
/// water over it, unless a cave opens it.
fn standings(s: &Sample) -> Vec<f64> {
    // A cave floor under a pool deep enough to swim in is swum over, at the swimming height.
    let floors = s.floors.iter().map(|&f| {
        if s.pool_for(f).is_some() && s.deep_for(f) {
            s.swim_top(f)
        } else {
            f
        }
    });
    let mut out: Vec<f64> = s
        .footholds
        .iter()
        .chain(&s.steep_footholds)
        .copied()
        .chain(floors)
        .collect();
    if !s.open {
        let mut ground = s.ground;
        let water = s.water_for(s.ground);
        if !water.is_nan() && water - SWIM_DEPTH > ground {
            ground = water - SWIM_DEPTH;
        }
        out.push(ground);
    }
    out
}

impl ChunkBuild<'_> {
    /// A place's index, adding it at `at` the first time.
    fn add(&mut self, p: PathPlace, at: [f64; 3]) -> usize {
        if let Some(&i) = self.index.get(&p) {
            return i;
        }
        let i = self.list.len();
        self.index.insert(p.clone(), i);
        self.list.push(p);
        self.at.push(at);
        self.next.push(Vec::new());
        i
    }

    /// A step from the ith place: to another of the chunk's places, or an exit where it's not to one
    /// of the chunk's.
    fn step(&mut self, i: usize, s: ChunkStep) {
        if !self.index.contains_key(&s.to) {
            let c = self.places.chunk_of(&s.to);
            if c != Some(self.key) {
                self.exits.push(PathExit {
                    from: i as i32,
                    to: s.to,
                    chunk: c.unwrap_or_default(),
                    at: s.at,
                    mark: s.mark,
                });
                return;
            }
        }
        let j = self.add(s.to, s.at);
        if j != i {
            self.next[i].push(ChunkNext { to: j, mark: s.mark });
        }
    }

    /// Numbers each place by its component, the places it gets to and back from by the steps every
    /// walker takes between them (Tarjan's strongly connected components, without recursion), and
    /// says how many there are.
    fn components(&self) -> (Vec<i32>, i32) {
        let n = self.list.len();
        let (mut order, mut low, mut of) = (vec![-1i64; n], vec![0i64; n], vec![-1i32; n]);
        let mut stack: Vec<usize> = Vec::new();
        let mut count = 0;
        let mut seen = 0;
        struct Frame {
            at: usize,
            edge: usize,
        }
        for root in 0..n {
            if order[root] >= 0 {
                continue;
            }
            let mut calls = vec![Frame { at: root, edge: 0 }];
            (order[root], low[root]) = (seen, seen);
            seen += 1;
            stack.push(root);
            while let Some(f) = calls.last_mut() {
                if f.edge < self.next[f.at].len() {
                    let next = self.next[f.at][f.edge];
                    f.edge += 1;
                    if !next.mark.free() {
                        continue;
                    }
                    let to = next.to;
                    if order[to] < 0 {
                        (order[to], low[to]) = (seen, seen);
                        seen += 1;
                        stack.push(to);
                        calls.push(Frame { at: to, edge: 0 });
                    } else if of[to] < 0 {
                        let at = f.at;
                        low[at] = low[at].min(order[to]);
                    }
                    continue;
                }
                let at = f.at;
                calls.pop();
                if let Some(up) = calls.last() {
                    low[up.at] = low[up.at].min(low[at]);
                }
                if low[at] == order[at] {
                    while let Some(top) = stack.pop() {
                        of[top] = count;
                        if top == at {
                            break;
                        }
                    }
                    count += 1;
                }
            }
        }
        (of, count)
    }

    /// The components the build found, with each link and exit once from each, for each StepMark none
    /// of the others covers.
    fn chunk(&self) -> PathChunk {
        let (of, count) = self.components();
        let mut c = PathChunk {
            key: self.key,
            cell_start: [0; CHUNK_CELLS + 1],
            levels: Vec::new(),
            pieces: Vec::new(),
            doors: Vec::new(),
            link_start: Vec::new(),
            link_to: Vec::new(),
            exits: Vec::new(),
            far: Vec::new(),
        };
        let cell_index = |k: &PathKey| {
            ((k.x - self.key.x * PATH_CHUNK_CELLS) * PATH_CHUNK_CELLS + k.z - self.key.z * PATH_CHUNK_CELLS)
                as usize
        };
        let mut cells: Vec<Vec<ChunkLevel>> = vec![Vec::new(); CHUNK_CELLS];
        for (i, p) in self.list.iter().enumerate() {
            let comp = of[i] as u16;
            match p {
                PathPlace::Cell(k) => cells[cell_index(k)].push(ChunkLevel { y: k.y as i16, comp }),
                PathPlace::Piece(s) => c.pieces.push(ChunkPiece { spot: *s, comp }),
                PathPlace::Door(e) => c.doors.push(ChunkDoor {
                    door: e.clone(),
                    comp,
                }),
            }
        }
        for l in &self.covered {
            if let Some(&i) = self.index.get(&l.piece) {
                let j = cell_index(&l.cell);
                if !cells[j].iter().any(|c| c.y as i64 == l.cell.y) {
                    cells[j].push(ChunkLevel {
                        y: l.cell.y as i16,
                        comp: of[i] as u16,
                    });
                }
            }
        }
        for (i, levels) in cells.iter().enumerate() {
            c.cell_start[i] = c.levels.len() as u16;
            c.levels.extend_from_slice(levels);
        }
        c.cell_start[cells.len()] = c.levels.len() as u16;
        let mut links: Vec<BTreeMap<u16, Vec<StepMark>>> = vec![BTreeMap::new(); count as usize];
        for (i, next) in self.next.iter().enumerate() {
            for s in next {
                let (from, to) = (of[i], of[s.to]);
                if from != to {
                    add_mark(links[from as usize].entry(to as u16).or_default(), s.mark);
                }
            }
        }
        c.link_start = vec![0; count as usize + 1];
        for (comp, to) in links.iter().enumerate() {
            c.link_start[comp] = c.link_to.len() as u16;
            for (&l, marks) in to {
                for &m in marks {
                    c.link_to.push(ChunkLink { to: l, mark: m });
                }
            }
        }
        c.link_start[count as usize] = c.link_to.len() as u16;
        let mut exits: HashMap<(i32, PathPlace), Vec<StepMark>> = HashMap::new();
        let mut order: Vec<(i32, PathPlace)> = Vec::new();
        let mut firsts: HashMap<(i32, PathPlace), &PathExit> = HashMap::new();
        for e in &self.exits {
            let o = (of[e.from as usize], e.to.clone());
            if !exits.contains_key(&o) {
                order.push(o.clone());
                firsts.insert(o.clone(), e);
            }
            add_mark(exits.entry(o).or_default(), e.mark);
        }
        for o in &order {
            let e = firsts[o];
            let near = match &e.to {
                PathPlace::Cell(k) => {
                    let (x, z) = (
                        k.x - self.key.x * PATH_CHUNK_CELLS,
                        k.z - self.key.z * PATH_CHUNK_CELLS,
                    );
                    (fits_i16(x) && fits_i16(z) && fits_i16(k.y)).then_some((x as i16, z as i16, k.y as i16))
                }
                _ => None,
            };
            if near.is_none() {
                c.far.push(ChunkFar {
                    to: e.to.clone(),
                    chunk: e.chunk,
                    at: e.at,
                });
            }
            for &m in &exits[o] {
                match near {
                    Some((x, z, y)) => c.exits.push(ChunkExit {
                        from: o.0 as u16,
                        far: 0,
                        x,
                        z,
                        y,
                        mark: m,
                    }),
                    None => c.exits.push(ChunkExit {
                        from: o.0 as u16,
                        far: c.far.len() as u16,
                        x: 0,
                        z: 0,
                        y: 0,
                        mark: m,
                    }),
                }
            }
        }
        c.exits.shrink_to_fit();
        c
    }
}

/// Whether n fits in an i16.
fn fits_i16(n: i64) -> bool {
    n >= i16::MIN as i64 && n <= i16::MAX as i64
}

#[cfg(test)]
mod tests;
