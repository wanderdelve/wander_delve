//! Installing what comes with the app, with the screen saying so, for where it takes a while.

use wanderdelve_client::loading::Loading;
use wanderdelve_client::{Nav, Screen, Shared, theme};

/// Says the app's getting ready while `work` installs what came with it, then closes.
pub struct Installing {
    work: Option<Box<dyn FnOnce() + Send>>,
    going: Option<Loading<()>>,
}

impl Installing {
    pub fn new(work: impl FnOnce() + Send + 'static) -> Installing {
        Installing {
            work: Some(Box::new(work)),
            going: None,
        }
    }
}

impl Screen for Installing {
    fn title(&self) -> &str {
        "Getting ready"
    }

    fn has_header(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        // There's nothing to go back to till it's done.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if let Some(work) = self.work.take() {
            self.going = Some(Loading::start(ui.ctx(), work));
        }
        if self.going.as_ref().is_none_or(|going| going.take().is_some()) {
            crate::hear_packages(shared);
            return Nav::Back;
        }
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.4);
            ui.label(theme::heading("Getting your worlds ready", 26.0));
            ui.add_space(12.0);
            ui.spinner();
        });
        Nav::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_client::screens::start::Start;
    use wanderdelve_client::{App, Folders, testing};

    #[test]
    fn it_closes_once_the_work_is_done_and_not_before() {
        let dir = tempfile::tempdir().unwrap();
        let folders = Folders::at(dir.path());
        folders.create().unwrap();
        let mut app = App::new(Start::default(), Shared::new(folders, Default::default()));
        let (finish, finished) = std::sync::mpsc::channel::<()>();
        app.open(Installing::new(move || finished.recv().unwrap()));
        let mut harness = testing::harness(app);
        harness.run_steps(2);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        assert_eq!(harness.state().titles(), ["WanderDelve", "Getting ready"]);
        finish.send(()).unwrap();
        for _ in 0..200 {
            harness.run_steps(1);
            if harness.state().titles().len() == 1 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("it never closed");
    }
}
