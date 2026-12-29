//! Where structures stand over the ground, or caves' joins stand bare of it by their open ends, the
//! ground isn't drawn (the old client's `render/groundHoles.js`): a mask of their footprints, less
//! their courtyards, HOLES_FT across round
//! the camera at HOLE_FT_PER_TEXEL a texel, that the ground's shader leaves out wherever it's set.
//! It's made on a thread of its own, again each time the camera's moved MOVE_FT from where the last
//! was made round.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use wanderdelve_ground::{PLATE_FT, footprint_areas, footprint_holes, outline_points};

use crate::ground::loader::Shared;

pub const HOLE_FT_PER_TEXEL: f64 = 0.5;
pub const HOLES_FT: f64 = 1024.0;
/// How many texels the mask is across.
pub const SIDE: usize = (HOLES_FT / HOLE_FT_PER_TEXEL) as usize;
/// How far the camera moves before the mask's made again round it.
pub const MOVE_FT: f64 = 128.0;
/// How far past the mask's plates a structure's footprint may reach from its anchor.
const REACH_FT: f64 = 256.0;

/// A mask of where the ground's left out: its north-west corner in continent feet, and SIDE by SIDE
/// texels, 255 where it's left out; or none at all, with no texels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub corner: [f64; 2],
    pub data: Vec<u8>,
}

impl Mask {
    /// The mask the footprints `rings` ([x, z] corners in continent feet) cover round `centre`, less
    /// their `holes`.
    pub fn of(rings: &[Vec<[f64; 2]>], holes: &[Vec<[f64; 2]>], centre: [f64; 2]) -> Mask {
        let snap = |v: f64| ((v - HOLES_FT / 2.0) / HOLE_FT_PER_TEXEL).floor() * HOLE_FT_PER_TEXEL;
        let mut mask = Mask {
            corner: [snap(centre[0]), snap(centre[1])],
            data: Vec::new(),
        };
        if rings.is_empty() {
            return mask;
        }
        mask.data = vec![0; SIDE * SIDE];
        for ring in rings {
            mask.fill(ring, 255);
        }
        for ring in holes {
            mask.fill(ring, 0);
        }
        mask
    }

    /// Sets the texels whose middles a ring holds to `value`, row by row.
    fn fill(&mut self, ring: &[[f64; 2]], value: u8) {
        if ring.len() < 3 {
            return;
        }
        let (lo, hi) = ring
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[1]), hi.max(p[1]))
            });
        let last = SIDE as f64 - 1.0;
        let r0 = ((lo - self.corner[1]) / HOLE_FT_PER_TEXEL).floor().max(0.0);
        let r1 = ((hi - self.corner[1]) / HOLE_FT_PER_TEXEL).ceil().min(last);
        if r0 > r1 {
            return;
        }
        for r in r0 as usize..=r1 as usize {
            let z = self.corner[1] + (r as f64 + 0.5) * HOLE_FT_PER_TEXEL;
            let mut xs = Vec::new();
            for (n, &[ax, az]) in ring.iter().enumerate() {
                let [bx, bz] = ring[(n + 1) % ring.len()];
                if (az > z) != (bz > z) {
                    xs.push(ax + (z - az) * (bx - ax) / (bz - az));
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let c0 = ((pair[0] - self.corner[0]) / HOLE_FT_PER_TEXEL - 0.5)
                    .ceil()
                    .max(0.0);
                let c1 = ((pair[1] - self.corner[0]) / HOLE_FT_PER_TEXEL - 0.5)
                    .floor()
                    .min(last);
                if c0 > c1 {
                    continue;
                }
                self.data[r * SIDE + c0 as usize..=r * SIDE + c1 as usize].fill(value);
            }
        }
    }

    /// Whether the ground at (x, z) is left out.
    pub fn at(&self, x: f64, z: f64) -> bool {
        if self.data.is_empty() {
            return false;
        }
        let c = ((x - self.corner[0]) / HOLE_FT_PER_TEXEL).floor();
        let r = ((z - self.corner[1]) / HOLE_FT_PER_TEXEL).floor();
        let side = SIDE as f64;
        c >= 0.0 && r >= 0.0 && c < side && r < side && self.data[r as usize * SIDE + c as usize] > 0
    }
}

/// The footprints and their holes of the structures whose plates are near the mask round `centre`,
/// in continent feet, and the mask of them.
pub fn mask_round(source: &Shared, centre: [f64; 2]) -> Mask {
    let reach = HOLES_FT / 2.0 + REACH_FT;
    let plate = |v: f64| (v / PLATE_FT).floor() as i64;
    let (mut rings, mut holes) = (Vec::new(), Vec::new());
    for pz in plate(centre[1] - reach)..=plate(centre[1] + reach) {
        for px in plate(centre[0] - reach)..=plate(centre[0] + reach) {
            for (placement, plan) in source.plate_structures(px, pz) {
                let (s, c) = placement.turn.to_radians().sin_cos();
                let at = placement.at;
                // One buried in a cave under the ground leaves the ground drawn over it.
                let ground = source.ground_height(at[0], at[2]);
                if wanderdelve_ground::buried(wanderdelve_ground::ground_top(&plan), at[1], ground) {
                    continue;
                }
                let placed = |outline: &Vec<Vec<f64>>| -> Vec<[f64; 2]> {
                    outline_points(outline)
                        .iter()
                        .map(|&[x, z]| [at[0] + x * c - z * s, at[2] + x * s + z * c])
                        .collect()
                };
                rings.extend(footprint_areas(&plan).iter().map(placed));
                holes.extend(footprint_holes(&plan).iter().map(placed));
            }
        }
    }
    rings.extend(source.bare_joins());
    Mask::of(&rings, &holes, centre)
}

/// The mask round tile `tile`'s middle, which covers the tile.
pub fn mask_over_tile(source: &Shared, tile: (i64, i64)) -> Mask {
    let half = wanderdelve_ground::TILE_FT / 2.0;
    mask_round(
        source,
        [
            tile.0 as f64 * wanderdelve_ground::TILE_FT + half,
            tile.1 as f64 * wanderdelve_ground::TILE_FT + half,
        ],
    )
}

/// The thread making masks, for one source.
pub struct HolesWorker {
    source: Shared,
    ask: Option<Sender<(usize, [f64; 2])>>,
    done: Receiver<(usize, Mask)>,
    thread: Option<JoinHandle<()>>,
    /// Where the last mask asked for is round, and the versions of the structures and caves it's of.
    asked: Option<([f64; 2], [u64; 2])>,
    /// How many have been asked for, and which of them came last.
    asks: usize,
    came: usize,
}

impl HolesWorker {
    pub fn new(source: Shared) -> HolesWorker {
        let (ask, asked) = channel::<(usize, [f64; 2])>();
        let (send, done) = channel();
        let thread = {
            let source = source.clone();
            std::thread::Builder::new()
                .name("ground holes".into())
                .spawn(move || {
                    while let Ok(mut latest) = asked.recv() {
                        // Only the latest matters.
                        while let Ok(later) = asked.try_recv() {
                            latest = later;
                        }
                        let (n, centre) = latest;
                        if send.send((n, mask_round(&source, centre))).is_err() {
                            return;
                        }
                    }
                })
                .expect("the ground holes' thread starts")
        };
        HolesWorker {
            source,
            ask: Some(ask),
            done,
            thread: Some(thread),
            asked: None,
            asks: 0,
            came: 0,
        }
    }

    /// Whether it reads the source.
    pub fn reads(&self, source: &Shared) -> bool {
        std::sync::Arc::ptr_eq(&self.source, source)
    }

    /// Asks for a mask round the camera at (x, z), if it's moved far enough from the last or
    /// the structures or caves have changed.
    pub fn follow(&mut self, x: f64, z: f64) {
        let version = [self.source.structures_version(), self.source.caves_version()];
        if self
            .asked
            .is_some_and(|([ax, az], of)| of == version && (x - ax).hypot(z - az) < MOVE_FT)
        {
            return;
        }
        self.asked = Some(([x, z], version));
        self.asks += 1;
        if let Some(ask) = &self.ask {
            let _ = ask.send((self.asks, [x, z]));
        }
    }

    /// The latest mask made, if one's come since it was last asked.
    pub fn take(&mut self) -> Option<Mask> {
        let mut latest = None;
        while let Ok((n, mask)) = self.done.try_recv() {
            self.came = n;
            latest = Some(mask);
        }
        latest
    }

    /// Whether a mask asked for hasn't come.
    pub fn busy(&self) -> bool {
        self.came < self.asks
    }
}

impl Drop for HolesWorker {
    fn drop(&mut self) {
        self.ask = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
