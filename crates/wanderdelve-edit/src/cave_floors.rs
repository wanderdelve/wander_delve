//! Whether you can walk back out of everywhere you can get to in a cave, judged on the floors the
//! game bakes and walks, not on the cave's blocks. A one-block step can bake into a ramp, but steps
//! stacked up stay a cliff a character can't climb. So it floods out from the open ground round
//! the cave, and from its joins, a foot at a time, over the moves a walker makes: each the game's
//! own straight move, which steps, climbs and drops as play does. A spot it gets to that has no way
//! back to where it started is stuck. A way back that needs a jump doesn't count.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::{NavGround, reaches, standing_on};

/// How far round a cave's columns the flood starts, on open ground, ft.
pub const MARGIN_FT: i64 = 20;
/// How wide a cave's column is, ft.
const COLUMN_FT: i64 = 4;
/// The most spots one flood looks at, past which it stops and says nothing.
const MOST_SPOTS: usize = 2_000_000;

/// How far apart the spots it tries are, ft. Further apart, a move between two can fail where
/// a walker's smaller steps get through.
const GRID_FT: i64 = 1;

/// The ways a walker goes from a spot to the next: along the grid and across it.
const WAYS: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// A spot to stand: its square of the grid, and its feet's height in hundredths of a foot.
type Spot = (i64, i64, i64);

fn spot_of(x: f64, y: f64, z: f64) -> Spot {
    let square = |v: f64| (v / GRID_FT as f64).floor() as i64;
    (square(x), square(z), (y * 100.0).round() as i64)
}

/// The middle of a square of the grid, ft.
fn middle(i: i64) -> f64 {
    ((i * GRID_FT) as f64) + GRID_FT as f64 / 2.0
}

fn point(s: Spot) -> [f64; 3] {
    [middle(s.0), s.2 as f64 / 100.0, middle(s.1)]
}

/// The least floor a place needs to hold someone, square feet: a person's footprint, as wide as
/// their body reaches (PERSON_REACH, RADIUS_SHARE). A gap narrower, as between objects or inside
/// one, nobody gets into.
fn least_place() -> f64 {
    let radius = wanderdelve_world::bodies::PERSON_REACH * wanderdelve_nav::RADIUS_SHARE;
    std::f64::consts::PI * radius * radius
}

/// How many parts the kept places are split into, so the flood's threads seldom wait on each other.
const SHARDS: usize = 64;

/// Places asked about, by x's and z's bits, with what's there.
type Places = HashMap<(u64, u64), Option<Sample>>;

/// Ground `g` with each place it's asked about kept, since the flood asks again and again.
struct Kept<'a> {
    g: &'a dyn NavGround,
    at: Vec<Mutex<Places>>,
}

impl<'a> Kept<'a> {
    fn new(g: &'a dyn NavGround) -> Kept<'a> {
        Kept {
            g,
            at: (0..SHARDS).map(|_| Mutex::new(HashMap::new())).collect(),
        }
    }
}

impl NavGround for Kept<'_> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        let key = (x.to_bits(), z.to_bits());
        let shard =
            &self.at[(key.0 ^ key.1.rotate_left(17)).wrapping_mul(0x9e37_79b9_7f4a_7c15) as usize >> 58];
        if let Some(s) = shard.lock().expect("unpoisoned").get(&key) {
            return Ok(s.clone());
        }
        let s = self.g.at(x, z)?;
        shard.lock().expect("unpoisoned").insert(key, s.clone());
        Ok(s)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.g.enters(a, b)
    }
    fn sees(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        self.g.sees(a, b)
    }
}

/// A place in a cave you can get into but not walk out of.
#[derive(Debug, Clone, PartialEq)]
pub struct Stuck {
    /// Where you land when you get into it.
    pub at: [f64; 3],
    /// Where you step or drop into it from, on ground that gets out.
    pub from: [f64; 3],
    /// How much floor it has, square feet.
    pub area: f64,
}

/// The places in a cave you can get into but not walk out of, one for each, by where you'd drop
/// into it, but for those too small to hold anyone. `mouths` are the 4 ft columns where the ground opens into it,
/// by their low corner's x and z. The flood keeps to the cave, where `inside` says it is, and the
/// open ground within `MARGIN_FT` of its mouths, starting from that ground and from each of
/// `outs`, such as a join's front, which count as ways out too. None if it's too big to judge.
pub fn stuck(
    g: &dyn NavGround,
    mouths: &HashSet<(i64, i64)>,
    outs: &[[f64; 3]],
    inside: impl Fn([f64; 3]) -> bool + Sync,
) -> Option<Vec<Stuck>> {
    let g = &Kept::new(g);
    let column_of = |i: i64, j: i64| {
        let of = |v: i64| (v * GRID_FT).div_euclid(COLUMN_FT) * COLUMN_FT;
        (of(i), of(j))
    };
    let reach = MARGIN_FT / COLUMN_FT;
    let mut near: HashSet<(i64, i64)> = HashSet::new();
    for &(cx, cz) in mouths {
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                near.insert((cx + dx * COLUMN_FT, cz + dz * COLUMN_FT));
            }
        }
    }
    let within = |n: Spot| near.contains(&column_of(n.0, n.1)) || inside(point(n));
    let stand = |i: i64, j: i64, feet: f64| -> Option<Spot> {
        let (px, pz) = (middle(i), middle(j));
        let s = g.at(px, pz).ok()??;
        Some(spot_of(px, standing_on(g, &s, feet), pz))
    };
    // The open ground round the cave, standing on what's highest there, and the ways out.
    let mut starts: Vec<Spot> = Vec::new();
    for &(cx, cz) in near.iter().filter(|c| !mouths.contains(c)) {
        for i in cx / GRID_FT..(cx + COLUMN_FT) / GRID_FT {
            for j in cz / GRID_FT..(cz + COLUMN_FT) / GRID_FT {
                starts.extend(stand(i, j, 1e5).filter(|s| !inside(point(*s))));
            }
        }
    }
    for o in outs {
        let (i, j, _) = spot_of(o[0], o[1], o[2]);
        starts.extend(stand(i, j, o[1]));
    }
    // Forward: where each spot goes in one move, a wave at a time, each shared among threads.
    let goes_from = |s: Spot| -> Vec<Spot> {
        let a = point(s);
        WAYS.iter()
            .filter_map(|(dx, dz)| stand(s.0 + dx, s.1 + dz, a[1]))
            .filter(|&n| within(n) && reaches(g, a, point(n)))
            .collect()
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut from: HashMap<Spot, Vec<Spot>> = HashMap::new();
    let mut seen: HashSet<Spot> = starts.iter().copied().collect();
    let mut wave: Vec<Spot> = seen.iter().copied().collect();
    while !wave.is_empty() {
        if seen.len() > MOST_SPOTS {
            return None;
        }
        let part = wave.len().div_ceil(threads);
        let went: Vec<(Spot, Vec<Spot>)> = std::thread::scope(|scope| {
            let parts: Vec<_> = wave
                .chunks(part)
                .map(|spots| scope.spawn(|| spots.iter().map(|&s| (s, goes_from(s))).collect::<Vec<_>>()))
                .collect();
            parts
                .into_iter()
                .flat_map(|p| p.join().expect("a flood's thread"))
                .collect()
        });
        wave = Vec::new();
        for (s, goes) in went {
            wave.extend(goes.iter().filter(|n| seen.insert(**n)));
            from.insert(s, goes);
        }
    }
    // Back: those that get to where it started.
    let mut into: HashMap<Spot, Vec<Spot>> = HashMap::new();
    for (s, goes) in &from {
        for n in goes {
            into.entry(*n).or_default().push(*s);
        }
    }
    let mut out: HashSet<Spot> = starts.iter().copied().collect();
    let mut todo: VecDeque<Spot> = starts.iter().copied().collect();
    while let Some(s) = todo.pop_front() {
        for p in into.get(&s).into_iter().flatten() {
            if out.insert(*p) {
                todo.push_back(*p);
            }
        }
    }
    // Each place you're stuck in, by where you first drop into it.
    let stuck: HashSet<Spot> = seen
        .into_iter()
        .filter(|s| !out.contains(s) && inside(point(*s)))
        .collect();
    // Each spot dropped into, with the least spot it's dropped into from.
    let mut lips: HashMap<Spot, Spot> = HashMap::new();
    for (s, goes) in from.iter().filter(|(s, _)| out.contains(s)) {
        for n in goes.iter().filter(|n| stuck.contains(n)) {
            let edge = lips.entry(*n).or_insert(*s);
            *edge = (*edge).min(*s);
        }
    }
    let mut lips: Vec<(Spot, Spot)> = lips.into_iter().collect();
    lips.sort();
    let mut found = Vec::new();
    let mut marked: HashSet<Spot> = HashSet::new();
    for (lip, edge) in lips {
        if marked.contains(&lip) {
            continue;
        }
        // The whole place it drops into, every way it's joined, so it's said once.
        let mut todo = VecDeque::from([lip]);
        marked.insert(lip);
        let mut spots = 0;
        while let Some(s) = todo.pop_front() {
            spots += 1;
            let joined = from.get(&s).into_iter().chain(into.get(&s)).flatten();
            for n in joined {
                if stuck.contains(n) && marked.insert(*n) {
                    todo.push_back(*n);
                }
            }
        }
        let area = (spots * GRID_FT * GRID_FT) as f64;
        if area >= least_place() {
            found.push(Stuck {
                at: point(lip),
                from: point(edge),
                area,
            });
        }
    }
    Some(found)
}

#[cfg(test)]
#[path = "cave_floors_tests.rs"]
pub(crate) mod tests;
