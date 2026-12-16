//! Which way water runs, worked out from lines drawn downstream along it, as flow maps are from
//! guide curves; a port of the old browser editor's `waterFlow.js`.
//!
//! - The lines' corners are cut first (Chaikin's way), `SMOOTHING` times.
//! - A cell runs the way the lines run where they pass nearest it, blended over about the water's
//!   half-width there, so bends and joins turn smoothly.
//! - It's fastest in the middle, falling as the square root of how far it is from the bank.
//! - Water further from every line than its half-width and `REACH_FT` more slows to still over
//!   `FADE_FT`, so a bay off the stream lies still.

use std::collections::{BTreeMap, HashMap, HashSet};

use wanderdelve_ground::CELL_FT;
use wanderdelve_ground::plate::flow_code;
use wanderdelve_source::edit::Square;
use wanderdelve_source::grid::Flows;

use crate::draft::{Cell, cell_at, middle, square_of};
use crate::wetting::{Mask, Point, nearest_on};

const SMOOTHING: usize = 3;
/// Cells round the water its banks are looked for in.
const PAD: i64 = 16;
const REACH_FT: f64 = 24.0;
const FADE_FT: f64 = 32.0;
/// Water no line comes within this of is still.
const MAX_FT: f64 = 1500.0;
const BUCKET_FT: f64 = 128.0;

struct Piece {
    a: Point,
    b: Point,
    way: Point,
}

/// The lines' pieces, and those whose boxes touch each `BUCKET_FT` square.
struct Pieces {
    all: Vec<Piece>,
    buckets: HashMap<(i64, i64), Vec<usize>>,
}

impl Pieces {
    fn of(lines: &[Vec<Point>]) -> Pieces {
        let mut all = Vec::new();
        for line in lines.iter().map(|l| smooth(l)) {
            for w in line.windows(2) {
                let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let length = dx.hypot(dz);
                if length > 0.0 {
                    all.push(Piece {
                        a: w[0],
                        b: w[1],
                        way: [dx / length, dz / length],
                    });
                }
            }
        }
        let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (n, p) in all.iter().enumerate() {
            let span = |d: usize| {
                let (lo, hi) = (p.a[d].min(p.b[d]), p.a[d].max(p.b[d]));
                (lo / BUCKET_FT).floor() as i64..=(hi / BUCKET_FT).floor() as i64
            };
            for j in span(1) {
                for i in span(0) {
                    buckets.entry((i, j)).or_default().push(n);
                }
            }
        }
        Pieces { all, buckets }
    }

    /// The pieces within `reach` ft of `p`, with how near each comes and where.
    fn within(&self, p: Point, reach: f64) -> Vec<(&Piece, f64, Point)> {
        let span =
            |v: f64| ((v - reach) / BUCKET_FT).floor() as i64..=((v + reach) / BUCKET_FT).floor() as i64;
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for j in span(p[1]) {
            for i in span(p[0]) {
                for &n in self.buckets.get(&(i, j)).into_iter().flatten() {
                    if seen.insert(n) {
                        let piece = &self.all[n];
                        let at = nearest_on(piece.a, piece.b, p);
                        let d = (at[0] - p[0]).hypot(at[1] - p[1]);
                        if d <= reach {
                            out.push((piece, d, at));
                        }
                    }
                }
            }
        }
        out
    }

    /// How near the lines come to `p` and where, or None past `MAX_FT`.
    fn nearest(&self, p: Point) -> Option<(f64, Point)> {
        let mut reach = BUCKET_FT;
        while reach < MAX_FT + BUCKET_FT {
            let found = self.within(p, reach.min(MAX_FT));
            if let Some((_, d, at)) = found.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
                return Some((d, at));
            }
            reach += BUCKET_FT;
        }
        None
    }
}

/// `line` with its corners cut, its ends kept.
fn smooth(line: &[Point]) -> Vec<Point> {
    let mut out = line.to_vec();
    let mix = |a: Point, b: Point, t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    for _ in 0..SMOOTHING {
        if out.len() <= 2 {
            break;
        }
        let last = out.len() - 2;
        let mut next = vec![out[0]];
        for (k, w) in out.windows(2).enumerate() {
            if k > 0 {
                next.push(mix(w[0], w[1], 0.25));
            }
            if k < last {
                next.push(mix(w[0], w[1], 0.75));
            }
        }
        next.push(out[out.len() - 1]);
        out = next;
    }
    out
}

/// How far each wet cell of a box is from the nearest dry one, in cells, 1 a side and √2 a corner;
/// 0 for dry ones. Past the box counts as wet.
struct Banks {
    lo: Cell,
    w: i64,
    h: i64,
    far: Vec<f64>,
}

impl Banks {
    fn of(lo: Cell, w: i64, h: i64, wet: &dyn Fn(Cell) -> bool) -> Banks {
        let mut far: Vec<f64> = (0..w * h)
            .map(|k| {
                if wet((lo.0 + k % w, lo.1 + k / w)) {
                    (w + h) as f64
                } else {
                    0.0
                }
            })
            .collect();
        let corner = std::f64::consts::SQRT_2;
        let steps = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, corner), (1, -1, corner)];
        let mut pass = |k: i64, sign: i64| {
            let (i, j) = (k % w, k / w);
            for (di, dj, step) in steps {
                let (a, b) = (i + di * sign, j + dj * sign);
                if a >= 0 && b >= 0 && a < w && b < h {
                    let through = far[(b * w + a) as usize] + step;
                    let own = &mut far[k as usize];
                    *own = own.min(through);
                }
            }
        };
        for k in 0..w * h {
            pass(k, 1);
        }
        for k in (0..w * h).rev() {
            pass(k, -1);
        }
        Banks { lo, w, h, far }
    }

    fn at(&self, (gx, gz): Cell) -> f64 {
        let (i, j) = (gx - self.lo.0, gz - self.lo.1);
        if i < 0 || j < 0 || i >= self.w || j >= self.h {
            return 0.0;
        }
        self.far[(j * self.w + i) as usize]
    }
}

/// How the cells `wet` run along `lines`, each drawn downstream, at `speed` ft/s in the middle, by
/// square. `wet_after` says whether a cell's wet once the water's set, for its banks.
pub fn bake(
    lines: &[Vec<Point>],
    speed: f64,
    wet: &Mask,
    wet_after: &dyn Fn(Cell) -> bool,
) -> BTreeMap<Square, Flows> {
    let pieces = Pieces::of(lines);
    let lo = (wet.lo.0 - PAD, wet.lo.1 - PAD);
    let banks = Banks::of(lo, wet.w + 2 * PAD, wet.h + 2 * PAD, wet_after);
    let mut out: BTreeMap<Square, Flows> = BTreeMap::new();
    for cell in wet.cells() {
        let p = middle(cell);
        let Some((near, at)) = pieces.nearest(p) else {
            continue;
        };
        let own = banks.at(cell);
        let half = match banks.at(cell_at(at)) {
            0.0 => own,
            half => half,
        };
        let fade = (1.0 - (near - half * CELL_FT - REACH_FT) / FADE_FT).clamp(0.0, 1.0);
        let blend = (2.0 * CELL_FT).max(half * CELL_FT);
        let mut sum = [0.0; 2];
        for (piece, d, _) in pieces.within(p, near + blend) {
            let weight = (1.0 - (d - near) / blend).powi(2);
            sum[0] += weight * piece.way[0];
            sum[1] += weight * piece.way[1];
        }
        let length = sum[0].hypot(sum[1]);
        if fade == 0.0 || length < 1e-6 {
            continue;
        }
        let s = speed * (own / half).min(1.0).sqrt() * fade / length;
        let code = flow_code(sum[0] * s, sum[1] * s);
        if code != 0 {
            let (square, bit) = square_of(cell);
            out.entry(square).or_insert([0; 64])[bit as usize] = code;
        }
    }
    out
}
