//! Erosion run on a thread of its own, so a window stays live while it works: it says how far along
//! it is, shows the ground as it stands every few seconds, can be stopped, and ends as one stroke
//! to undo.
//!
//! It reads a copy of the ground as it starts, and lays each look at the ground on that, as `Run`
//! wants. It changes the shared ground a batch of corners at a time, so whatever draws it never
//! waits long. Nothing else may change the ground while it runs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use wanderdelve_source::edit::{Corner, SQUARE_CELLS, Stroke};
use wanderdelve_source::land::Ground;

use super::{Pass, Run};
use crate::terrain::Terrain;

/// The least time between looks at the ground as it stands.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many corners change under one hold of the ground.
const BATCH: usize = 100_000;

/// What a job's doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Reading,
    Eroding,
    Finishing,
    Done,
}

/// How far along a job is: its stage, and 0 to 1 through the whole job.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub stage: Stage,
    pub progress: f64,
}

/// Erosion under way on its own thread.
pub struct Job {
    status: Arc<Mutex<Status>>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Result<Stroke, String>>,
}

impl Job {
    /// Starts `pass` for `steps` over the ring `area`, or all the Land's ground for none, on
    /// `terrain`. `wake` is called when there's something new to show.
    pub fn start(
        terrain: Arc<Terrain>,
        area: Option<Vec<[f64; 2]>>,
        pass: Pass,
        steps: u32,
        wake: Box<dyn Fn() + Send>,
    ) -> Job {
        let status = Arc::new(Mutex::new(Status {
            stage: Stage::Reading,
            progress: 0.0,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (said, stopped) = (status.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let tell = |stage: Stage, progress: f64| {
                *said.lock().unwrap_or_else(|e| e.into_inner()) = Status { stage, progress };
                wake();
            };
            let out = work(&terrain, area.as_deref(), pass, steps, &stopped, &tell);
            tell(Stage::Done, 1.0);
            out
        });
        Job { status, stop, thread }
    }

    pub fn status(&self) -> Status {
        *self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Asks it to stop: the ground goes back as it was.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_done(&self) -> bool {
        self.thread.is_finished()
    }

    /// Waits for it to end: the stroke it made, empty when it was stopped or had no ground.
    pub fn finish(self) -> Result<Stroke, String> {
        self.thread
            .join()
            .unwrap_or_else(|_| Err("erosion stopped with a problem".to_string()))
    }
}

/// The job's work, on its thread.
fn work(
    terrain: &Terrain,
    area: Option<&[[f64; 2]]>,
    pass: Pass,
    steps: u32,
    stop: &AtomicBool,
    tell: &dyn Fn(Stage, f64),
) -> Result<Stroke, String> {
    let start = terrain.read(Ground::clone);
    let Some(mut run) = Run::begin(&start, area, pass, steps)? else {
        return Ok(Stroke::default());
    };
    let mut stroke = Stroke::default();
    let mut shown: Vec<(Corner, i32)> = Vec::new();
    let mut looked = Instant::now();
    let mut wait = LOOK_EVERY;
    loop {
        if stop.load(Ordering::Relaxed) {
            terrain.edit(|ground| stroke.undo(ground));
            return Ok(Stroke::default());
        }
        tell(Stage::Eroding, run.progress());
        if !run.step() {
            break;
        }
        if looked.elapsed() >= wait {
            let took = Instant::now();
            let now = run.preview(&start);
            show(terrain, &mut stroke, &start, &shown, &now);
            shown = now;
            // Looking takes long over much ground: look less often, so most of the time steps.
            wait = LOOK_EVERY.max(took.elapsed() * 2);
            looked = Instant::now();
        }
    }
    tell(Stage::Finishing, run.progress());
    let changes = run.finish(&start);
    show(terrain, &mut stroke, &start, &shown, &changes.heights);
    for batch in changes.water.chunks(BATCH) {
        terrain.edit(|ground| {
            batch
                .iter()
                .filter(|&&(at, w)| stroke.set_water(ground, at, w))
                .map(|&((sx, sz), _)| (sx * SQUARE_CELLS, sz * SQUARE_CELLS))
                .collect()
        });
    }
    Ok(stroke)
}

/// Gives the corners the heights `now` gives them as part of `stroke`, and those `shown` before
/// that `now` doesn't name their heights in `start` again. Both are in rows, north to south.
pub(crate) fn show(
    terrain: &Terrain,
    stroke: &mut Stroke,
    start: &Ground,
    shown: &[(Corner, i32)],
    now: &[(Corner, i32)],
) {
    let row_order = |&((gx, gz), _): &(Corner, i32)| (gz, gx);
    let back: Vec<(Corner, i32)> = shown
        .iter()
        .filter(|c| now.binary_search_by_key(&row_order(c), row_order).is_err())
        .filter_map(|&((gx, gz), _)| start.height(gx, gz).map(|h| ((gx, gz), h)))
        .collect();
    for batch in back.chunks(BATCH).chain(now.chunks(BATCH)) {
        terrain.edit(|ground| {
            batch
                .iter()
                .filter(|&&(at, h)| stroke.set(ground, at, h))
                .map(|&(at, _)| at)
                .collect()
        });
    }
}
