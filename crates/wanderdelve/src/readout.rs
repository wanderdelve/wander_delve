//! Frame time and memory, shown over the screens for a trial on a machine whose log is hard to
//! get at. Tapping it runs what it's been given to do, such as sharing the log. In the world, a
//! button beside it finds what's slow to draw (`measure.rs`).

use std::time::Instant;

use crate::frame_times::Summary;
use crate::measure::{Measure, Step};

/// What's done with a measurement's results.
type Told = Box<dyn Fn(&str)>;

/// What's shown: the last few seconds' frames and the memory the app holds.
#[derive(Default)]
pub struct Readout {
    frames: Option<String>,
    memory: Option<String>,
    /// What tapping it does.
    tapped: Option<Box<dyn Fn()>>,
    /// Takes a measurement's results.
    measured: Option<Told>,
    measuring: Option<Measure>,
    /// The world's parts as last drawn, or none with no world on the screen.
    parts: Vec<&'static str>,
    /// Shown whatever Options says.
    always: bool,
}

impl Readout {
    /// One that does `tapped` when it's tapped.
    pub fn tapped(tapped: impl Fn() + 'static) -> Readout {
        Readout {
            tapped: Some(Box::new(tapped)),
            ..Readout::default()
        }
    }

    /// This one, giving `measured` what a measurement finds.
    pub fn measured(self, measured: impl Fn(&str) + 'static) -> Readout {
        Readout {
            measured: Some(Box::new(measured)),
            ..self
        }
    }

    /// This one, shown whatever Options says.
    pub fn always(self) -> Readout {
        Readout { always: true, ..self }
    }

    /// Whether it's shown, with Options `asking` for it or not.
    pub fn shown(&self, asking: bool) -> bool {
        self.always || asking
    }

    /// How a measurement under way wants the world drawn.
    pub(crate) fn step(&self) -> Option<&Step> {
        self.measuring.as_ref().and_then(Measure::step)
    }

    /// Counts a frame that ended at `now`, which drew the world if there's `world`: its parts, and
    /// whether it's still making ready some of what it draws. A measurement stops if it's gone.
    pub(crate) fn frame(&mut self, world: Option<(Vec<&'static str>, bool)>, now: Instant) {
        let Some((parts, busy)) = world else {
            self.parts.clear();
            self.measuring = None;
            return;
        };
        self.parts = parts;
        let results = self.measuring.as_mut().and_then(|m| m.frame(busy, now));
        if let Some(results) = results {
            self.measuring = None;
            tracing::info!("measured, a frame each way:\n{results}");
            if let Some(measured) = &self.measured {
                measured(&results);
            }
        }
    }

    /// Takes the frames since the last time, and looks at the memory held now.
    pub fn take(&mut self, summary: &Summary) {
        let [ui, world, acquire, present] = summary.mean_ms;
        self.frames = Some(format!(
            "{:.0} fps, slowest {:.0} ms (ui {ui:.0}, world {world:.0}, wait {acquire:.0}, show {present:.0})",
            summary.fps, summary.slowest_ms
        ));
        self.memory = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|status| held(&status));
        if let Some(memory) = &self.memory {
            tracing::info!(memory, "holding");
        }
    }

    fn text(&self) -> String {
        if let Some(measuring) = &self.measuring {
            return measuring.progress();
        }
        match (&self.frames, &self.memory) {
            (None, _) => "measuring…".into(),
            (Some(frames), None) => frames.clone(),
            (Some(frames), Some(memory)) => format!("{frames}, {memory}"),
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::unique("readout"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                // The same size whatever the screen under it is zoomed to.
                let button = |text: String| {
                    let text = egui::RichText::new(text).size(11.0 / ctx.zoom_factor());
                    egui::Button::new(text).wrap_mode(egui::TextWrapMode::Extend)
                };
                ui.horizontal(|ui| {
                    if ui.add(button(self.text())).clicked()
                        && let Some(tapped) = &self.tapped
                    {
                        tapped();
                    }
                    if self.parts.is_empty() {
                        return;
                    }
                    let does = if self.measuring.is_some() {
                        "Stop"
                    } else {
                        "Measure"
                    };
                    if ui.add(button(does.into())).clicked() {
                        self.measuring = match self.measuring {
                            Some(_) => None,
                            None => Some(Measure::new(
                                &self.parts,
                                &wanderdelve_render::passes::ground::SHADING,
                                Instant::now(),
                            )),
                        };
                    }
                });
            });
    }
}

/// The memory a process holds and the most it has, from Linux's status of it.
fn held(status: &str) -> Option<String> {
    let mb = |name: &str| {
        let line = status.lines().find_map(|l| l.strip_prefix(name))?;
        let kb: u64 = line.split_whitespace().next()?.parse().ok()?;
        Some(kb / 1024)
    };
    Some(format!("{} MB, most {} MB", mb("VmRSS:")?, mb("VmHWM:")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary() -> Summary {
        Summary {
            frames: 150,
            fps: 29.6,
            mean_ms: [2.2, 20.4, 1.0, 3.0],
            max_ms: [0.0; 4],
            slowest_ms: 61.3,
            longest_gap_ms: 0.0,
        }
    }

    #[test]
    fn it_shows_as_options_ask_unless_its_always_shown() {
        assert!(!Readout::default().shown(false));
        assert!(Readout::default().shown(true));
        assert!(Readout::default().always().shown(false));
    }

    #[test]
    fn it_tells_the_last_frames_once_there_are_some() {
        let mut readout = Readout::default();
        assert_eq!(readout.text(), "measuring…");
        readout.take(&summary());
        readout.memory = Some("500 MB, most 700 MB".into());
        assert_eq!(
            readout.text(),
            "30 fps, slowest 61 ms (ui 2, world 20, wait 1, show 3), 500 MB, most 700 MB"
        );
    }

    #[test]
    fn memory_held_is_read_from_the_process_status() {
        let status = "Name:\twanderdelve\nVmHWM:\t  716800 kB\nVmRSS:\t  512000 kB\n";
        assert_eq!(held(status).as_deref(), Some("500 MB, most 700 MB"));
        assert_eq!(held("Name:\twanderdelve\n"), None);
    }

    #[test]
    fn tapping_it_does_what_it_was_given() {
        use egui_kittest::kittest::Queryable as _;
        let taps = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = taps.clone();
        let mut readout = Readout::tapped(move || counted.set(counted.get() + 1));
        let mut harness = egui_kittest::Harness::new_ui(move |ui| {
            // Its fonts are there from the second frame on.
            if ui.ctx().cumulative_pass_nr() > 0 {
                readout.show(ui.ctx());
            }
            wanderdelve_client::theme::install(ui.ctx());
        });
        harness.get_by_label("measuring…").click();
        harness.run();
        assert_eq!(taps.get(), 1);
    }

    #[test]
    fn measuring_starts_in_the_world_and_tells_what_it_found() {
        use egui_kittest::kittest::Queryable as _;
        let found = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let kept = found.clone();
        let readout = Readout::default().measured(move |text| *kept.borrow_mut() = text.into());
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, readout: &mut Readout| {
                if ui.ctx().cumulative_pass_nr() > 0 {
                    readout.show(ui.ctx());
                }
                wanderdelve_client::theme::install(ui.ctx());
            },
            readout,
        );
        harness.run();
        assert!(harness.query_by_label("Measure").is_none(), "no world yet");
        let mut now = Instant::now();
        harness.state_mut().frame(Some((vec!["sky"], false)), now);
        harness.run();
        harness.get_by_label("Measure").click();
        harness.run();
        harness.get_by_label("Stop");
        assert_eq!(harness.state().step().unwrap().name, "high");
        while harness.state().step().is_some() {
            now += std::time::Duration::from_secs(1);
            harness.state_mut().frame(Some((vec!["sky"], false)), now);
        }
        assert!(found.borrow().contains("least, no sky: 1000.0 ms"), "{found:?}");
        assert!(harness.state().step().is_none());
    }

    #[test]
    fn leaving_the_world_stops_a_measurement() {
        let mut readout = Readout {
            measuring: Some(Measure::new(&["sky"], &[], Instant::now())),
            ..Readout::default()
        };
        readout.frame(None, Instant::now());
        assert!(readout.step().is_none());
    }
}
