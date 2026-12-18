//! How long frames take, written to the log: a line every few seconds with the frames' rate and
//! where their time went, and a warning for each frame slow enough to feel.

use std::time::{Duration, Instant};

/// How often the summary's written.
pub const EVERY: Duration = Duration::from_secs(5);
/// A frame this slow is warned of on its own.
pub const SLOW: Duration = Duration::from_millis(100);

/// Where a frame's time went: the screens' own work, drawing the world's view, waiting for the
/// window's next picture, and drawing the screens over it and showing it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Parts {
    pub ui: Duration,
    pub world: Duration,
    pub acquire: Duration,
    pub present: Duration,
}

impl Parts {
    pub fn total(&self) -> Duration {
        self.ui + self.world + self.acquire + self.present
    }

    fn each(&self) -> [Duration; 4] {
        [self.ui, self.world, self.acquire, self.present]
    }
}

/// The frames since the last summary.
#[derive(Debug)]
pub struct FrameTimes {
    since: Instant,
    frames: u32,
    sum: [Duration; 4],
    max: [Duration; 4],
    slowest: Duration,
    /// The longest wait between one frame's end and the next one's start.
    longest_gap: Duration,
    last_end: Option<Instant>,
}

/// What the frames since the last summary came to, in milliseconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub frames: u32,
    pub fps: f64,
    /// Each part's average and longest: ui, world, acquire, present.
    pub mean_ms: [f64; 4],
    pub max_ms: [f64; 4],
    pub slowest_ms: f64,
    pub longest_gap_ms: f64,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

impl FrameTimes {
    pub fn new(now: Instant) -> FrameTimes {
        FrameTimes {
            since: now,
            frames: 0,
            sum: [Duration::ZERO; 4],
            max: [Duration::ZERO; 4],
            slowest: Duration::ZERO,
            longest_gap: Duration::ZERO,
            last_end: None,
        }
    }

    /// Counts a frame that started at `start` and took `parts`, ending at `end`. Gives the summary
    /// when it's time for one, and starts counting again.
    pub fn record(&mut self, start: Instant, parts: Parts, end: Instant) -> Option<Summary> {
        if let Some(last) = self.last_end {
            self.longest_gap = self.longest_gap.max(start.saturating_duration_since(last));
        }
        self.last_end = Some(end);
        self.frames += 1;
        for (k, part) in parts.each().into_iter().enumerate() {
            self.sum[k] += part;
            self.max[k] = self.max[k].max(part);
        }
        self.slowest = self.slowest.max(parts.total());
        let span = end.saturating_duration_since(self.since);
        if span < EVERY {
            return None;
        }
        let n = f64::from(self.frames);
        let summary = Summary {
            frames: self.frames,
            fps: n / span.as_secs_f64(),
            mean_ms: self.sum.map(|s| ms(s) / n),
            max_ms: self.max.map(ms),
            slowest_ms: ms(self.slowest),
            longest_gap_ms: ms(self.longest_gap),
        };
        *self = FrameTimes {
            last_end: self.last_end,
            ..FrameTimes::new(end)
        };
        Some(summary)
    }
}

/// A part marked shorter than this is left out of a slow frame's warning.
const MARKED_LEAST: Duration = Duration::from_millis(5);

/// The marked parts of a slow frame worth naming, as `bodies 1903, sounds 470` in milliseconds.
fn marked_parts(marked: &[(&str, Duration)]) -> String {
    marked
        .iter()
        .filter(|(_, took)| *took >= MARKED_LEAST)
        .map(|(name, took)| format!("{name} {:.0}", ms(*took)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Writes a frame's times to the log if it was slow, with the `marked` parts that took a while,
/// and the summary when there is one.
pub fn log(parts: &Parts, summary: Option<Summary>, marked: &[(&str, Duration)]) {
    if parts.total() >= SLOW {
        tracing::warn!(
            total_ms = ms(parts.total()),
            ui_ms = ms(parts.ui),
            world_ms = ms(parts.world),
            acquire_ms = ms(parts.acquire),
            present_ms = ms(parts.present),
            marked = marked_parts(marked),
            "slow frame"
        );
    }
    if let Some(s) = summary {
        let parts = |v: [f64; 4]| {
            format!(
                "ui {:.1}, world {:.1}, acquire {:.1}, present {:.1}",
                v[0], v[1], v[2], v[3]
            )
        };
        tracing::info!(
            frames = s.frames,
            fps = format!("{:.1}", s.fps),
            mean_ms = parts(s.mean_ms),
            max_ms = parts(s.max_ms),
            slowest_ms = format!("{:.1}", s.slowest_ms),
            longest_gap_ms = format!("{:.1}", s.longest_gap_ms),
            "frames"
        );
    }
}

/// The GPU's time in each pass, summed since the last summary, for its average.
#[derive(Debug, Default)]
pub struct PassTimes {
    sums: Vec<(&'static str, f64)>,
    frames: u32,
}

impl PassTimes {
    /// Counts a frame's passes' times, in milliseconds.
    pub fn add(&mut self, times: &[(&'static str, f64)]) {
        if self.sums.len() != times.len() {
            self.sums = times.iter().map(|(name, _)| (*name, 0.0)).collect();
            self.frames = 0;
        }
        for (sum, (_, ms)) in self.sums.iter_mut().zip(times) {
            sum.1 += ms;
        }
        self.frames += 1;
    }

    /// Each pass's average and their total, as the log shows them, and starts again; None with no
    /// frames timed.
    pub fn take_line(&mut self) -> Option<String> {
        if self.frames == 0 {
            return None;
        }
        let n = f64::from(self.frames);
        let total: f64 = self.sums.iter().map(|(_, sum)| sum / n).sum();
        let mut line: Vec<String> = self
            .sums
            .iter()
            .map(|(name, sum)| format!("{name} {:.2}", sum / n))
            .collect();
        line.push(format!("total {total:.2}"));
        *self = PassTimes::default();
        Some(line.join(", "))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_slow_frame_names_its_marked_parts_that_took_a_while() {
        let marked = [
            ("bodies", Duration::from_millis(1903)),
            ("sounds", Duration::from_millis(470)),
            ("sky", Duration::from_millis(2)),
        ];
        assert_eq!(super::marked_parts(&marked), "bodies 1903, sounds 470");
    }

    use super::*;

    fn parts(ms: u64) -> Parts {
        Parts {
            ui: Duration::from_millis(ms),
            world: Duration::from_millis(2 * ms),
            acquire: Duration::ZERO,
            present: Duration::from_millis(1),
        }
    }

    #[test]
    fn a_summary_comes_every_few_seconds_with_the_rate_and_where_time_went() {
        let t0 = Instant::now();
        let mut times = FrameTimes::new(t0);
        let mut at = t0;
        let mut summaries = Vec::new();
        // 100 ms apart, one frame slower than the rest.
        for i in 0..60u64 {
            let start = at;
            let p = parts(if i == 10 { 30 } else { 5 });
            let end = start + p.total();
            summaries.extend(times.record(start, p, end));
            at = start + Duration::from_millis(100);
        }
        assert_eq!(summaries.len(), 1, "{summaries:?}");
        let s = &summaries[0];
        assert_eq!(s.frames, 51);
        assert!((s.fps - 51.0 / 5.016).abs() < 0.1, "{}", s.fps);
        assert_eq!(s.max_ms, [30.0, 60.0, 0.0, 1.0]);
        assert_eq!(s.slowest_ms, 91.0);
        assert!(s.mean_ms[0] > 5.0 && s.mean_ms[0] < 6.0);
        assert!((s.longest_gap_ms - 84.0).abs() < 1e-6, "{}", s.longest_gap_ms);
    }

    #[test]
    fn counting_starts_again_after_a_summary() {
        let t0 = Instant::now();
        let mut times = FrameTimes::new(t0);
        let p = parts(1);
        assert!(times.record(t0, p, t0 + EVERY).is_some());
        let next = t0 + EVERY + Duration::from_millis(10);
        assert!(times.record(next, p, next + p.total()).is_none());
        assert_eq!(times.frames, 1);
        assert_eq!(times.longest_gap, Duration::from_millis(10));
    }

    #[test]
    fn passes_times_average_over_the_frames_timed() {
        let mut times = PassTimes::default();
        assert_eq!(times.take_line(), None);
        times.add(&[("sky", 1.0), ("ground", 4.0)]);
        times.add(&[("sky", 2.0), ("ground", 6.0)]);
        assert_eq!(
            times.take_line().as_deref(),
            Some("sky 1.50, ground 5.00, total 6.50")
        );
        assert_eq!(times.take_line(), None, "it starts again");
    }

    #[test]
    fn a_slow_frame_is_one_that_takes_a_tenth_of_a_second() {
        assert!(parts(40).total() >= SLOW);
        assert!(parts(30).total() < SLOW);
    }
}
