//! Finding what makes the world slow to draw on a machine we can't reach: it draws the same view at
//! a few settings, then with each part left out in turn, and tells how long a frame takes each way.
//! The time a frame loses without a part is about what the part costs. Unlike timing the parts on
//! the GPU, it works on any GPU, and the rest is drawn just as play draws it.

use std::time::{Duration, Instant};

use wanderdelve_render::Settings;

/// Frames let by as a step starts, which were on their way before it.
const FRAMES_LET_BY: u32 = 4;
/// The longest it waits for what a step draws to be made ready.
const LONGEST_WAIT: Duration = Duration::from_secs(15);
/// A step's timed for at least this many frames and this long.
const FRAMES: u32 = 5;
const LEAST: Duration = Duration::from_secs(2);

/// The least the settings go down to, which the parts are measured at.
pub const LEAST_SETTINGS: Settings = Settings {
    render_scale: 0.5,
    ..Settings::LOW
};

/// One way of drawing the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: String,
    pub settings: Settings,
    /// The renderer's parts it leaves out.
    pub without: Vec<&'static str>,
    /// The parts of the ground's shading it leaves out, as bits (`ground::SHADING`).
    pub ground: u32,
}

/// Every way it's drawn, for a renderer with `parts`.
fn steps(parts: &[&'static str], shading: &[(&str, u32)]) -> Vec<Step> {
    let step = |name: &str, settings, without: &[&'static str]| Step {
        name: name.into(),
        settings,
        without: without.to_vec(),
        ground: 0,
    };
    let mut steps = vec![
        step("high", Settings::HIGH, &[]),
        step(
            "low, every pixel",
            Settings {
                render_scale: 1.0,
                ..Settings::LOW
            },
            &[],
        ),
        step("least", LEAST_SETTINGS, &[]),
    ];
    steps.extend(
        parts
            .iter()
            .map(|part| step(&format!("least, no {part}"), LEAST_SETTINGS, &[part])),
    );
    steps.extend(shading.iter().map(|&(part, bit)| Step {
        ground: bit,
        ..step(&format!("least, ground without {part}"), LEAST_SETTINGS, &[])
    }));
    steps.push(step("least, nothing drawn", LEAST_SETTINGS, parts));
    // Again, to show whether the machine slowed as it warmed up.
    steps.push(step("least, again", LEAST_SETTINGS, &[]));
    steps
}

/// A measurement under way.
#[derive(Debug)]
pub struct Measure {
    steps: Vec<Step>,
    /// The time a frame took, in milliseconds, for each step done.
    took: Vec<f64>,
    began: Instant,
    let_by: u32,
    /// When its timed frames started, once what it draws is ready, and how many there've been.
    timing: Option<(Instant, u32)>,
}

impl Measure {
    pub fn new(parts: &[&'static str], shading: &[(&str, u32)], now: Instant) -> Measure {
        Measure {
            steps: steps(parts, shading),
            took: Vec::new(),
            began: now,
            let_by: 0,
            timing: None,
        }
    }

    /// How to draw the next frame, till it's done.
    pub fn step(&self) -> Option<&Step> {
        self.steps.get(self.took.len())
    }

    /// Counts a frame that ended at `now`, with some of what it draws still being made ready
    /// (`busy`) or not. Gives the results once every step's done.
    pub fn frame(&mut self, busy: bool, now: Instant) -> Option<String> {
        self.step()?;
        match &mut self.timing {
            None => {
                self.let_by += 1;
                let ready = !busy || now.duration_since(self.began) >= LONGEST_WAIT;
                if self.let_by >= FRAMES_LET_BY && ready {
                    self.timing = Some((now, 0));
                }
            }
            Some((since, frames)) => {
                *frames += 1;
                let span = now.duration_since(*since);
                if *frames >= FRAMES && span >= LEAST {
                    self.took.push(span.as_secs_f64() * 1000.0 / f64::from(*frames));
                    (self.began, self.let_by, self.timing) = (now, 0, None);
                }
            }
        }
        (self.took.len() == self.steps.len()).then(|| self.results())
    }

    /// What it's doing, to show meanwhile.
    pub fn progress(&self) -> String {
        let name = self.step().map_or("done", |step| step.name.as_str());
        let at = (self.took.len() + 1).min(self.steps.len());
        format!("stand still, measuring {at} of {}: {name}", self.steps.len())
    }

    fn results(&self) -> String {
        let least = self
            .steps
            .iter()
            .position(|step| step.settings == LEAST_SETTINGS && step.without.is_empty() && step.ground == 0)
            .map_or(0.0, |k| self.took[k]);
        let lines = self.steps.iter().zip(&self.took).map(|(step, took)| {
            if step.without.is_empty() && step.ground == 0 {
                format!("{}: {took:.1} ms", step.name)
            } else {
                format!("{}: {took:.1} ms, saves {:.1}", step.name, least - took)
            }
        });
        lines.collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws frames that take what `ms` says for each step till it's done.
    fn run(measure: &mut Measure, mut now: Instant, ms: impl Fn(&Step) -> u64) -> String {
        for _ in 0..100_000 {
            let step = measure.step().expect("not done").clone();
            now += Duration::from_millis(ms(&step));
            if let Some(results) = measure.frame(false, now) {
                return results;
            }
        }
        panic!("it never finished");
    }

    #[test]
    fn it_tells_what_each_part_costs() {
        let now = Instant::now();
        let mut measure = Measure::new(&["sky", "ground"], &[("grain", 4)], now);
        let results = run(&mut measure, now, |step| {
            let cost = |part, ms| if step.without.contains(&part) { 0 } else { ms };
            // The ground's grain is part of the ground.
            let grain = if step.ground & 4 == 0 { 5 } else { 0 };
            let all = 10 + cost("sky", 20) + cost("ground", 65 + grain);
            if step.settings == Settings::HIGH {
                4 * all
            } else {
                all
            }
        });
        assert_eq!(
            results.lines().collect::<Vec<_>>(),
            [
                "high: 400.0 ms",
                "low, every pixel: 100.0 ms",
                "least: 100.0 ms",
                "least, no sky: 80.0 ms, saves 20.0",
                "least, no ground: 30.0 ms, saves 70.0",
                "least, ground without grain: 95.0 ms, saves 5.0",
                "least, nothing drawn: 10.0 ms, saves 90.0",
                "least, again: 100.0 ms",
            ]
        );
        assert_eq!(measure.step(), None);
        assert_eq!(measure.frame(false, now), None, "it tells once");
    }

    #[test]
    fn it_waits_for_whats_drawn_to_be_ready_but_not_forever() {
        let mut now = Instant::now();
        let mut measure = Measure::new(&[], &[], now);
        for _ in 0..10 {
            now += Duration::from_secs(1);
            measure.frame(true, now);
        }
        assert!(measure.timing.is_none());
        for _ in 0..5 {
            now += Duration::from_secs(1);
            measure.frame(true, now);
        }
        assert!(measure.timing.is_some());
    }

    #[test]
    fn it_tells_how_far_along_it_is() {
        let measure = Measure::new(&["sky"], &[], Instant::now());
        assert_eq!(measure.progress(), "stand still, measuring 1 of 6: high");
    }
}
