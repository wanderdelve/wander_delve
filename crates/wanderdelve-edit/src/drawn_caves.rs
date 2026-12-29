//! A Land's caves as whatever draws its ground reads them: each network's air, rock, objects and
//! entrances, and the mouths they open in the ground, kept up with as they're carved.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::terrain::Draws;
use serde_json::{Map, Value};
use wanderdelve_ground::baking::{Network, bake};
use wanderdelve_ground::cave_regions::{Themed, ThemedRegion};
use wanderdelve_ground::cave_themes::{self, CaveTheme};
use wanderdelve_ground::entrance_mouths::{mouth_cells, mouth_tiles};
use wanderdelve_ground::joins::{Join, Piece, joined};
use wanderdelve_ground::mouths::{self, Mouth, PIECE_FT, half_at, piece_face, triangle_middle};
use wanderdelve_ground::{
    BakeSpan, CELL_CORNERS, CELL_FT, CaveBake, CaveEntrance, MouthPieces, NetSpan, TILE_CELLS, TILE_FT,
};
use wanderdelve_source::caves::Cave;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::cave_ground;
use crate::cave_ops::{ENTRY, Entrance, NET, POINT, entrance_of};
use crate::terrain::Terrain;

/// An entrance, its id, and whether the ground at its mouth is locked.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidEntrance {
    pub id: String,
    pub entrance: Entrance,
    pub locked: bool,
}

/// A cave network as it's drawn.
pub struct DrawnCave {
    pub slug: String,
    pub theme: CaveTheme,
    /// Its regions where they are on the Land, in the order they were added, each with its theme;
    /// those naming a theme that isn't there are left out.
    pub regions: Vec<ThemedRegion>,
    pub air: Arc<Network>,
    /// What's placed in it, where it is on the Land.
    pub objects: Vec<Placement>,
    /// The decals on its rock, where they are on the Land.
    pub decals: Vec<wanderdelve_source::caves::Decal>,
    pub entrances: Vec<CaveEntrance>,
    pub mouths: Vec<Mouth>,
    /// Its entrances as they're edited.
    pub laid: Vec<LaidEntrance>,
    /// Its named points, where passages can go on from.
    pub points: Vec<(String, [f64; 3])>,
    /// Its record: whether it's `hewn`, and the `theme` and `score` it names.
    pub record: Map<String, Value>,
    /// Its water and lava, and the pools' records they're from.
    pub pools: Arc<wanderdelve_ground::cave_pools::Flooded>,
    pool_rows: Vec<(String, Map<String, Value>)>,
    /// What it was made from: its air and objects, and its entrances' records.
    cave: Cave,
    ends: Vec<(String, Map<String, Value>)>,
    bake: Arc<OnceLock<CaveBake>>,
    /// The pieces that join it to others, cut out of its rock where it's drawn.
    joins: Vec<Arc<Piece>>,
    version: AtomicU64,
}

/// A piece joining caves, as it's drawn.
#[derive(Clone)]
pub struct DrawnJoin {
    pub piece: Arc<Piece>,
    pub theme: CaveTheme,
    /// A number that changes when it has to be drawn again.
    pub version: u64,
}

impl DrawnCave {
    /// Its regions as they're kept, every one, from its origin.
    pub fn cave_regions(&self) -> Vec<wanderdelve_source::caves::Region> {
        self.cave.regions.clone()
    }

    /// Its theme with its regions'.
    pub fn themed(&self) -> Themed {
        Themed {
            theme: self.theme.clone(),
            regions: self.regions.clone(),
        }
    }

    /// Its pools' records, each by its id.
    pub fn pool_records(&self) -> &[(String, Map<String, Value>)] {
        &self.pool_rows
    }

    /// Its rock, baked the first time it's asked for, which takes a while for a big one.
    pub fn bake(&self) -> &CaveBake {
        self.bake
            .get_or_init(|| CaveBake::of(self.air.origin, bake(&self.air)))
    }

    /// Its rock if it's been baked, without waiting for it.
    pub fn baked(&self) -> Option<&CaveBake> {
        self.bake.get()
    }

    /// A mesh of its rock with its joins' blocks cut out.
    pub fn cut(&self, (mut corners, mut triangles): (Vec<f64>, Vec<u32>)) -> (Vec<f64>, Vec<u32>) {
        for piece in &self.joins {
            if let Some(left) = piece.cut(&corners, &triangles) {
                (corners, triangles) = left;
            }
        }
        (corners, triangles)
    }

    /// Its rock, baked, with its joins' blocks cut out.
    pub fn cut_bake(&self) -> std::borrow::Cow<'_, CaveBake> {
        match self.joins.is_empty() {
            true => std::borrow::Cow::Borrowed(self.bake()),
            false => std::borrow::Cow::Owned(self.bake().cut(&self.joins)),
        }
    }

    /// What of its rock, `bake`, hangs in front of its joins' openings, seen from behind.
    pub fn backs(&self, bake: &CaveBake) -> (Vec<f64>, Vec<u32>) {
        bake.backs(&self.joins)
    }

    /// A number that changes when its rock has to be drawn again.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    /// Its rock as the 4 ft blocks it's made of, under `ground`, as `CaveBake::meshes` gives a
    /// section: each face by itself, wound to face the air.
    pub fn blocks(&self, ground: &Terrain) -> (Vec<f64>, Vec<u32>) {
        const SIDES: [[i64; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
        let (mut corners, mut triangles) = (Vec::new(), Vec::new());
        // A face from `at`, its sides `u` and `v`, facing along u across v.
        let mut face = |at: [i64; 3], u: [i64; 3], v: [i64; 3]| {
            let first = (corners.len() / 3) as u32;
            for (m, n) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                corners.extend((0..3).map(|k| (at[k] + u[k] * m + v[k] * n) as f64));
            }
            triangles.extend([0, 1, 2, 0, 2, 3].map(|n| first + n));
        };
        let b = self.air.bounds;
        let spans = |x: i64, z: i64| self.air.spans_at(x as f64 + 2.0, z as f64 + 2.0);
        for z in (b[2]..b[5]).step_by(4) {
            for x in (b[0]..b[3]).step_by(4) {
                for s in spans(x, z) {
                    // Over the ground there's no rock round it.
                    let top = match s.open {
                        true => ground.height_at(x as f64 + 2.0, z as f64 + 2.0),
                        false => None,
                    };
                    face([x, s.floor, z], [0, 0, 4], [4, 0, 0]);
                    if !s.open {
                        face([x, s.ceiling, z], [4, 0, 0], [0, 0, 4]);
                    }
                    for [dx, dz] in SIDES {
                        let beside = spans(x + dx * 4, z + dz * 4);
                        for y in (s.floor..s.ceiling).step_by(4) {
                            let opens = beside.iter().any(|o| o.floor <= y && y < o.ceiling);
                            if opens || top.is_some_and(|top| y as f64 >= top) {
                                continue;
                            }
                            let at = [x + (dx + 1) / 2 * 4, y, z + (dz + 1) / 2 * 4];
                            match [dx, dz] {
                                [1, _] => face(at, [0, 0, 4], [0, 4, 0]),
                                [-1, _] => face(at, [0, 4, 0], [0, 0, 4]),
                                [_, 1] => face(at, [0, 4, 0], [4, 0, 0]),
                                _ => face(at, [4, 0, 0], [0, 4, 0]),
                            }
                        }
                    }
                }
            }
        }
        (corners, triangles)
    }

    /// Where to stand in it, and the way to look, degrees: at its first entrance's end, or over the
    /// floor nearest its middle where that's filled.
    pub fn spot(&self) -> Option<([f64; 3], f64)> {
        let over = |[x, y, z]: [f64; 3]| {
            let spans = self.air.spans_at(x, z);
            let here = spans
                .iter()
                // An end's floor is its block's, a little over where the entrance says.
                .find(|s| s.floor as f64 <= y + VOXEL_FT && y + VOXEL_FT < s.ceiling as f64)?;
            let y = (here.floor as f64 + EYES_FT).min(here.ceiling as f64 - 2.0);
            Some([x, y, z])
        };
        let ends = self.laid.iter().map(|l| (l.entrance.end(), l.entrance.yaw));
        if let Some(found) = ends.filter_map(|(end, yaw)| Some((over(end)?, yaw))).next() {
            return Some(found);
        }
        let b = self.air.bounds;
        let middle = [(b[0] + b[3]) as f64 / 2.0, (b[2] + b[5]) as f64 / 2.0];
        let across = |lo: i64, hi: i64| (lo..hi).step_by(VOXEL_FT as usize).map(|v| v as f64 + 2.0);
        let places = across(b[0], b[3]).flat_map(|x| across(b[2], b[5]).map(move |z| [x, z]));
        let off = |p: &[f64; 2]| (p[0] - middle[0]).hypot(p[1] - middle[1]);
        let nearest = places
            .filter(|&[x, z]| !self.air.spans_at(x, z).is_empty())
            .min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let floor = self.air.spans_at(nearest[0], nearest[1])[0].floor as f64;
        Some((over([nearest[0], floor, nearest[1]])?, 0.0))
    }

    /// The tiles its mouths open in and its objects stand in.
    fn tiles(&self) -> BTreeSet<(i64, i64)> {
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        let objects = self.objects.iter().map(|p| (tile(p.x()), tile(p.z())));
        let wet = self.pools.columns().map(|(at, _)| (tile(at[0]), tile(at[1])));
        self.mouths
            .iter()
            .flat_map(mouth_tiles)
            .chain(objects)
            .chain(wet)
            .collect()
    }

    /// The tiles its box reaches.
    fn box_tiles(&self) -> Vec<(i64, i64)> {
        let side = TILE_FT as i64;
        let b = self.air.bounds;
        let (x0, x1) = (b[0].div_euclid(side), (b[3] - 1).div_euclid(side));
        let (z0, z1) = (b[2].div_euclid(side), (b[5] - 1).div_euclid(side));
        (z0..=z1).flat_map(|z| (x0..=x1).map(move |x| (x, z))).collect()
    }

    /// Whether its box reaches tile (tx, tz).
    pub fn reaches(&self, (tx, tz): (i64, i64)) -> bool {
        let side = TILE_FT as i64;
        let b = self.air.bounds;
        b[0] < (tx + 1) * side && b[3] > tx * side && b[2] < (tz + 1) * side && b[5] > tz * side
    }
}

/// Whether `piece`'s block reaches tile (tx, tz).
fn reaches(piece: &Piece, (tx, tz): (i64, i64)) -> bool {
    let b = piece.bounds();
    let side = |n: i64| n as f64 * TILE_FT;
    b[0] < side(tx + 1) && b[3] > side(tx) && b[2] < side(tz + 1) && b[5] > side(tz)
}

/// The ground at the caves' mouths, drawn and stood on in 4 ft pieces that meet their edges.
#[derive(Default)]
struct Edges {
    /// The 8 ft cells in pieces.
    cells: HashSet<(i64, i64)>,
    /// The heights of the mouths' 4 ft points, feet.
    heights: HashMap<(i64, i64), f64>,
}

impl Edges {
    fn of(caves: &[Arc<DrawnCave>]) -> Edges {
        let mut out = Edges::default();
        for m in caves.iter().flat_map(|c| &c.mouths) {
            out.cells.extend(mouth_cells(m));
            let points = m.points.iter().map(|&[si, sj]| (si, sj));
            out.heights.extend(points.zip(m.heights.iter().copied()));
        }
        out
    }
}

/// The caves, and a number that changes as any of them does.
#[derive(Default)]
pub(crate) struct DrawnCaves {
    all: std::sync::RwLock<Arc<Vec<Arc<DrawnCave>>>>,
    edges: std::sync::RwLock<Edges>,
    joins: std::sync::RwLock<Arc<Vec<DrawnJoin>>>,
    version: AtomicU64,
}

impl DrawnCaves {
    fn next(&self) -> u64 {
        self.version.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Notes that the ground of `tiles` changed: what's drawn of the caves by it changes with it.
    pub(crate) fn ground_changed(&self, tiles: &[(i64, i64)]) {
        let all = self.all.read().expect("the editor's caves");
        for cave in all.iter().filter(|c| tiles.iter().any(|&t| c.reaches(t))) {
            cave.version.store(self.next(), Ordering::Relaxed);
        }
        let mut joins = self.joins.write().expect("the editor's joins");
        let near = |j: &DrawnJoin| tiles.iter().any(|&t| reaches(&j.piece, t));
        if joins.iter().any(near) {
            let next = joins.iter().map(|j| DrawnJoin {
                version: if near(j) { self.next() } else { j.version },
                ..j.clone()
            });
            *joins = Arc::new(next.collect());
        }
    }
}

/// Where a ray meets a cave's rock from inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveHit {
    pub net: String,
    pub at: [f64; 3],
    /// The low corners of the 4 ft block of rock it meets, and of the air before it.
    pub rock: [i64; 3],
    pub air: [i64; 3],
    /// Which way the face met looks, out of the rock: one of its three is 1 or -1.
    pub out: [i64; 3],
}

const VOXEL_FT: f64 = 4.0;
/// How high over a cave's floor `DrawnCave::spot` stands you, feet.
const EYES_FT: f64 = 6.0;

impl Terrain {
    /// The cave networks there are.
    pub fn caves(&self) -> Arc<Vec<Arc<DrawnCave>>> {
        self.drawn_caves.all.read().expect("the editor's caves").clone()
    }

    /// The pieces joining them.
    pub fn cave_joins(&self) -> Arc<Vec<DrawnJoin>> {
        self.drawn_caves.joins.read().expect("the editor's joins").clone()
    }

    /// The pieces joining caves that have open ends, each with where it stands bare of the ground
    /// as the ground is now.
    pub fn bare_joins(&self) -> Vec<Piece> {
        let joins = self.cave_joins();
        let open = joins.iter().filter(|j| {
            j.piece
                .join
                .ends
                .iter()
                .any(|e| matches!(e.into, wanderdelve_ground::joins::Into::Open(_)))
        });
        open.map(|j| (*j.piece).clone().laid_bare(|x, z| self.height_at(x, z)))
            .collect()
    }

    /// Has joins `now` drawn in place of those there were, those that haven't changed as they were.
    fn set_joins(&self, now: Vec<(Join, CaveTheme)>) {
        let mut joins = self.drawn_caves.joins.write().expect("the editor's joins");
        let same = |j: &DrawnJoin, to: &(Join, CaveTheme)| j.piece.join == to.0 && j.theme == to.1;
        if joins.len() == now.len() && joins.iter().zip(&now).all(|(j, to)| same(j, to)) {
            return;
        }
        let laid = now
            .into_iter()
            .filter_map(|to| match joins.iter().find(|j| same(j, &to)) {
                Some(was) => Some(was.clone()),
                None => Some(DrawnJoin {
                    piece: Arc::new(Piece::of(to.0)?),
                    theme: to.1,
                    version: self.drawn_caves.next(),
                }),
            });
        *joins = Arc::new(laid.collect());
        self.drawn_caves.next();
    }

    /// The caves' air over (x, z), each network's `of` it, through their joins and round their
    /// blocks, and the heights of the blocks' tops there.
    pub fn joined_air(
        &self,
        x: f64,
        z: f64,
        of: impl Fn(&DrawnCave) -> Vec<[f64; 2]>,
    ) -> (Vec<NetSpan>, Vec<f64>) {
        let caves = self.caves();
        let spans = caves.iter().flat_map(|c| {
            let net = |[floor, ceiling]: [f64; 2]| NetSpan {
                net: c.slug.clone(),
                span: BakeSpan { floor, ceiling },
            };
            of(c).into_iter().map(net).collect::<Vec<_>>()
        });
        let joins = self.cave_joins();
        let pieces: Vec<_> = joins.iter().map(|j| j.piece.clone()).collect();
        joined(spans.collect(), &pieces, x, z)
    }

    /// The caves' air over (x, z) as it's dug, in blocks, through their joins.
    fn dug_air(&self, x: f64, z: f64) -> Vec<NetSpan> {
        let spans = |c: &DrawnCave| {
            let spans = c.air.spans_at(x, z);
            spans.iter().map(|s| [s.floor as f64, s.ceiling as f64]).collect()
        };
        self.joined_air(x, z, spans).0
    }

    /// A number that changes as the caves, or the ground over them, do.
    pub fn caves_version(&self) -> u64 {
        self.drawn_caves.version.load(Ordering::Relaxed)
    }

    /// Has `now` drawn in place of the caves there were, drawing the tiles again that those that
    /// changed open or stand things in.
    fn set_caves(&self, now: Vec<Arc<DrawnCave>>) {
        let was = std::mem::replace(
            &mut *self.drawn_caves.all.write().expect("the editor's caves"),
            Arc::new(now.clone()),
        );
        *self.drawn_caves.edges.write().expect("the mouths' edges") = Edges::of(&now);
        let kept = |c: &Arc<DrawnCave>, among: &[Arc<DrawnCave>]| among.iter().any(|o| Arc::ptr_eq(o, c));
        let gone = was.iter().filter(|c| !kept(c, &now));
        let come = now.iter().filter(|c| !kept(c, &was));
        let changed: Vec<_> = gone.chain(come).collect();
        if changed.is_empty() {
            return;
        }
        self.drawn_caves.next();
        let tiles: BTreeSet<_> = changed.iter().flat_map(|c| c.tiles()).collect();
        self.mark(tiles.into_iter().collect());
        // Clutter grows on a cave's floors wherever its box reaches.
        let cluttered: BTreeSet<_> = changed
            .iter()
            .filter(|c| {
                !c.theme.clutter.is_empty()
                    || was
                        .iter()
                        .any(|w| w.slug == c.slug && !w.theme.clutter.is_empty())
            })
            .flat_map(|c| c.box_tiles())
            .collect();
        self.mark_for(&[Draws::Clutter], &cluttered.into_iter().collect::<Vec<_>>());
    }

    /// The height things stand at on the ground at (x, z), and how steep it is there, rise over run,
    /// as play has it: by a cave's mouth, on the pieces drawn there, which meet its edge. None off
    /// the ground. `face_at` is the ground as it's shaped, whatever opens in it.
    pub fn standing_face(&self, x: f64, z: f64) -> Option<(f64, f64)> {
        let shaped = self.face_at(x, z)?;
        let edges = self.drawn_caves.edges.read().expect("the mouths' edges");
        let cell = |v: f64| (v / CELL_FT).floor() as i64;
        if !edges.cells.contains(&(cell(x), cell(z))) {
            return Some(shaped);
        }
        let corner = |si: i64, sj: i64| match edges.heights.get(&(si, sj)) {
            Some(&height) => height,
            None => self
                .height_at(si as f64 * PIECE_FT, sj as f64 * PIECE_FT)
                .unwrap_or(shaped.0),
        };
        Some(piece_face(x, z, corner))
    }

    /// The height things stand at on the ground at (x, z), feet, as `standing_face` has it.
    pub fn standing_height(&self, x: f64, z: f64) -> Option<f64> {
        self.standing_face(x, z).map(|(height, _)| height)
    }

    /// The caves' air over (x, z), each span's floor and ceiling, feet.
    pub fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        let spans = self.dug_air(x, z);
        spans.iter().map(|s| [s.span.floor, s.span.ceiling]).collect()
    }

    /// Whether a cave reaches the tile at (x, z) or one beside it.
    pub fn near_caves(&self, x: f64, z: f64) -> bool {
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        let round = |(dx, dz)| (tile(x) + dx, tile(z) + dz);
        let beside: Vec<_> = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dz| round((dx, dz))))
            .collect();
        self.caves().iter().any(|c| beside.iter().any(|&t| c.reaches(t)))
            || self
                .cave_joins()
                .iter()
                .any(|j| beside.iter().any(|&t| reaches(&j.piece, t)))
    }

    /// The network whose air (x, y, z) is in, under the ground; None in the open or in rock.
    pub fn cave_at(&self, [x, y, z]: [f64; 3]) -> Option<String> {
        if self.height_at(x, z)? <= y {
            return None;
        }
        let within = |s: &NetSpan| s.span.floor <= y && y < s.span.ceiling;
        self.dug_air(x, z).into_iter().find(within).map(|s| s.net)
    }

    fn net_at(&self, [x, y, z]: [f64; 3]) -> Option<String> {
        let caves = self.caves();
        let within = |c: &&Arc<DrawnCave>| {
            let spans = c.air.spans_at(x, z);
            spans.iter().any(|s| s.floor as f64 <= y && y < s.ceiling as f64)
        };
        caves.iter().find(within).map(|c| c.slug.clone())
    }

    /// Where the ray from `from` going `way` (a unit vector) meets rock, from inside a cave and
    /// within `most` ft; None from anywhere else, or where it leaves by a mouth. It steps from
    /// block to block (Amanatides and Woo's walk).
    pub fn cave_hit(&self, from: [f64; 3], way: [f64; 3], most: f64) -> Option<CaveHit> {
        let net = self.net_at(from)?;
        let caves = self.caves();
        let air = &caves.iter().find(|c| c.slug == net)?.air;
        let mut block = from.map(|v| (v / VOXEL_FT).floor() as i64);
        let step = way.map(|w| if w < 0.0 { -1 } else { 1 });
        let each = way.map(|w| (VOXEL_FT / w).abs());
        let mut next: [f64; 3] = std::array::from_fn(|k| {
            let edge = (block[k] + i64::from(step[k] > 0)) as f64 * VOXEL_FT;
            match way[k] == 0.0 {
                true => f64::INFINITY,
                false => (edge - from[k]) / way[k],
            }
        });
        loop {
            let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]))?;
            let t = next[axis];
            if t > most {
                return None;
            }
            let before = block;
            block[axis] += step[axis];
            next[axis] += each[axis];
            let [x, y, z] = block.map(|b| (b as f64 + 0.5) * VOXEL_FT);
            let at: [f64; 3] = std::array::from_fn(|k| from[k] + way[k] * t);
            if air
                .spans_at(x, z)
                .iter()
                .any(|s| (s.floor as f64) < y && y < s.ceiling as f64)
            {
                continue;
            }
            // Out by a mouth, there's only the open over it.
            if self
                .height_at(x, z)
                .is_none_or(|ground| ground <= y - VOXEL_FT / 2.0)
            {
                return None;
            }
            let mut out = [0; 3];
            out[axis] = -step[axis];
            return Some(CaveHit {
                net,
                at,
                rock: block.map(|b| b * 4),
                air: before.map(|b| b * 4),
                out,
            });
        }
    }

    /// Whether (x, z) is in a cave's mouth, where the ground's left out.
    pub fn in_mouth(&self, x: f64, z: f64) -> bool {
        let (si, sj) = ((x / PIECE_FT).floor() as i64, (z / PIECE_FT).floor() as i64);
        let (u, v) = triangle_middle(si, sj, half_at(x, z));
        self.caves()
            .iter()
            .flat_map(|c| &c.mouths)
            .any(|m| m.inside(u, v))
    }

    /// The pieces of tile (tx, tz)'s cells that mouths reach, its corners at `heights`.
    pub(crate) fn tile_mouth(&self, tx: i64, tz: i64, heights: &[f32]) -> Option<MouthPieces> {
        let caves = self.caves();
        let here: Vec<Mouth> = caves
            .iter()
            .flat_map(|c| &c.mouths)
            .filter(|m| mouth_tiles(m).contains(&(tx, tz)))
            .cloned()
            .collect();
        if here.is_empty() {
            return None;
        }
        let holes = mouths::holes(&here, tx, tz);
        let (cells, rim) = mouths::cut(&here, tx, tz, &holes);
        let corner = |i: usize, j: usize| f64::from(heights[j * CELL_CORNERS + i]);
        debug_assert_eq!(CELL_CORNERS, TILE_CELLS + 1);
        mouths::pieces(&cells, &holes, &rim, corner)
    }

    /// What's placed in caves in tile (tx, tz).
    pub fn cave_objects_in(&self, tx: i64, tz: i64) -> Vec<Placement> {
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        let caves = self.caves();
        let all = caves.iter().flat_map(|c| &c.objects);
        all.filter(|p| (tile(p.x()), tile(p.z())) == (tx, tz))
            .cloned()
            .collect()
    }
}

impl Editing {
    /// Hands the caves to whatever draws the ground, those that haven't changed as they were.
    pub fn show_caves(&mut self) {
        let land = &self.package.lands[&self.land];
        let was = self.terrain.caves();
        let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
        let laid = crate::cave_joins::joins(land).into_iter().map(|j| {
            let theme = match set {
                Some(set) => j.theme_in(set, &self.package.manifest.slug),
                None => j.style.look(),
            };
            (j, theme)
        });
        self.terrain.set_joins(laid.collect());
        let pieces = self.terrain.cave_joins();
        let now = land.caves.nets().map(|net| {
            let cave = land.caves.get(net).expect("a listed network");
            let record = land.records.get(NET, net);
            let hewn = record.and_then(|r| r.get("hewn")) == Some(&Value::Bool(true));
            let named = record.and_then(|r| r.get("theme")).and_then(Value::as_str);
            let theme = named
                .zip(set)
                .and_then(|(name, set)| cave_themes::find(set, &self.package.manifest.slug, name).ok()?)
                .unwrap_or_else(|| CaveTheme::plain(hewn));
            let origin = cave.voxels.origin.map(f64::from);
            let regions: Vec<ThemedRegion> = cave
                .regions
                .iter()
                .filter_map(|r| {
                    let theme = cave_themes::find(set?, &self.package.manifest.slug, &r.theme).ok()??;
                    Some(ThemedRegion {
                        region: wanderdelve_ground::cave_regions::on_land(r, origin),
                        theme,
                    })
                })
                .collect();
            let ends: Vec<_> = land
                .records
                .of(ENTRY)
                .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net))
                .map(|(id, r)| (id.to_string(), r.clone()))
                .collect();
            let old = was.iter().find(|c| c.slug == net);
            let of_net = land
                .records
                .of(POINT)
                .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net));
            let points: Vec<_> = of_net
                .filter_map(|(id, r)| {
                    Some((id.to_string(), serde_json::from_value(r.get("at")?.clone()).ok()?))
                })
                .collect();
            let kept = record.cloned().unwrap_or_default();
            let pool_rows: Vec<(String, Map<String, Value>)> = land
                .records
                .of(crate::cave_pools::POOL)
                .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net))
                .map(|(id, r)| (id.to_string(), r.clone()))
                .collect();
            let joins: Vec<_> = pieces
                .iter()
                .map(|j| j.piece.clone())
                .filter(|p| p.join.nets().any(|n| n == net))
                .collect();
            let alike = |a: &[Arc<Piece>]| {
                a.len() == joins.len() && a.iter().zip(&joins).all(|(a, b)| a.join == b.join)
            };
            let same = |c: &&Arc<DrawnCave>| {
                c.points == points
                    && alike(&c.joins)
                    && c.theme == theme
                    && c.regions == regions
                    && c.ends == ends
                    && c.record == kept
                    && c.pool_rows == pool_rows
                    && c.cave == *cave
            };
            if let Some(old) = old.filter(same) {
                return old.clone();
            }
            // Its rock stays as baked while its air does.
            let rock = old.filter(|c| c.cave.voxels == cave.voxels);
            let air = rock.map_or_else(|| Arc::new(Network::of(&cave.voxels)), |c| c.air.clone());
            let mouths = cave_ground::mouths(land, net, &cave.voxels);
            let looks = rock.filter(|c| {
                c.theme == theme && c.regions == regions && c.mouths == mouths && alike(&c.joins)
            });
            let version = looks.map_or_else(|| self.terrain.drawn_caves.next(), |c| c.version());
            let laid = |(id, r): &(String, Map<String, Value>)| {
                Some(LaidEntrance {
                    id: id.clone(),
                    entrance: entrance_of(r).ok()?,
                    locked: cave_ground::is_locked(r),
                })
            };
            let objects = cave.objects.iter().map(|p| {
                let mut p = p.clone();
                let last = p.at.len() - 1;
                p.at[0] += origin[0];
                p.at[last] += origin[2];
                if last == 2 {
                    p.at[1] += origin[1];
                }
                p
            });
            let pools: Vec<wanderdelve_ground::cave_pools::Pool> = pool_rows
                .iter()
                .filter_map(|(id, r)| {
                    let mut p: wanderdelve_ground::cave_pools::Pool =
                        serde_json::from_value(Value::Object(r.clone())).ok()?;
                    p.id = id.clone();
                    Some(p)
                })
                .collect();
            let pools = Arc::new(wanderdelve_ground::cave_pools::flood(&air, &pools));
            Arc::new(DrawnCave {
                slug: net.to_string(),
                pools,
                pool_rows,
                theme,
                regions,
                air,
                objects: objects.collect(),
                decals: cave
                    .decals
                    .iter()
                    .map(|d| wanderdelve_source::caves::Decal {
                        at: std::array::from_fn(|i| d.at[i] + origin[i]),
                        ..d.clone()
                    })
                    .collect(),
                entrances: ends
                    .iter()
                    .filter_map(|(_, r)| serde_json::from_value(Value::Object(r.clone())).ok())
                    .collect(),
                mouths,
                laid: ends.iter().filter_map(laid).collect(),
                points,
                record: kept,
                cave: cave.clone(),
                ends,
                bake: rock.map_or_else(Default::default, |c| c.bake.clone()),
                joins,
                version: AtomicU64::new(version),
            })
        });
        let now = now.collect();
        self.terrain.set_caves(now);
    }
}
