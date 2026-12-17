//! Frame time and memory, shown over the screens for a trial on a machine whose log is hard to
//! get at. Tapping it runs what it's been given to do, such as sharing the log.

use crate::frame_times::Summary;

/// What's shown: the last few seconds' frames and the memory the app holds.
#[derive(Default)]
pub struct Readout {
    frames: Option<String>,
    memory: Option<String>,
    /// What tapping it does.
    tapped: Option<Box<dyn Fn()>>,
}

impl Readout {
    /// One that does `tapped` when it's tapped.
    pub fn tapped(tapped: impl Fn() + 'static) -> Readout {
        Readout {
            tapped: Some(Box::new(tapped)),
            ..Readout::default()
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
        match (&self.frames, &self.memory) {
            (None, _) => "measuring…".into(),
            (Some(frames), None) => frames.clone(),
            (Some(frames), Some(memory)) => format!("{frames}, {memory}"),
        }
    }

    pub(crate) fn show(&self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::unique("readout"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                // The same size whatever the screen under it is zoomed to.
                let text = egui::RichText::new(self.text()).size(11.0 / ctx.zoom_factor());
                let button = egui::Button::new(text).wrap_mode(egui::TextWrapMode::Extend);
                if ui.add(button).clicked()
                    && let Some(tapped) = &self.tapped
                {
                    tapped();
                }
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
        let readout = Readout::tapped(move || counted.set(counted.get() + 1));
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
}
