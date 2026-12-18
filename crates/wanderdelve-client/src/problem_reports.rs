//! Problem reports from play. The Report a problem window, or `/bug` in chat, sends one to the
//! Game's server, which keeps it for its host: what kind it is, what you said, where you were and
//! what the app knew then, and a screenshot of the world without the interface.

use base64::Engine;
use wanderdelve_protocol::create::ProblemReport;

use crate::Shared;
use crate::loading::Loading;
use crate::phone_windows::{OnPhone, Side};

/// The kinds of problem, and how the window says them.
pub const KINDS: [(&str, &str); 6] = [
    ("bug", "Something broke"),
    ("world", "The world looks wrong"),
    ("quest", "A quest"),
    ("balance", "Too hard or too easy"),
    ("player", "Another player"),
    ("other", "Something else"),
];

/// How many frames a report waits for its screenshot before it goes without.
const SHOT_FRAMES: u32 = 5;

/// What sends a report where it's kept, giving its id.
pub type Filer = Box<dyn FnOnce(ProblemReport) -> Result<i64, String> + Send>;

/// The window, and a report on its way.
#[derive(Default)]
pub struct Reports {
    pub open: bool,
    kind: usize,
    note: String,
    /// A report waiting for its screenshot, and the frames it's waited.
    waiting: Option<(ProblemReport, u32)>,
    sending: Option<Loading<Result<i64, String>>>,
}

impl Reports {
    /// Starts sending `report`, asking the window for a screenshot of the world.
    pub fn file(&mut self, shared: &mut Shared, report: ProblemReport) {
        shared.screenshot = None;
        shared.screenshot_wanted = true;
        self.waiting = Some((report, 0));
    }

    /// Whether a report is on its way.
    pub fn busy(&self) -> bool {
        self.waiting.is_some() || self.sending.is_some()
    }

    /// Each frame: sends a report once its screenshot has come, through what `filer` gives, and
    /// gives a line for the log once it's sent or failed, with its kind of line.
    pub fn poll(
        &mut self,
        ctx: &egui::Context,
        shared: &mut Shared,
        filer: impl FnOnce() -> Result<Filer, String>,
    ) -> Option<(String, &'static str)> {
        if let Some((_, waited)) = &mut self.waiting {
            *waited += 1;
            if shared.screenshot.is_some() || *waited > SHOT_FRAMES {
                shared.screenshot_wanted = false;
                let picture = shared.screenshot.take();
                let (mut report, _) = self.waiting.take().expect("waiting");
                let file = match filer() {
                    Ok(file) => file,
                    Err(why) => return Some((format!("Your report wasn't sent: {why}"), "error")),
                };
                self.sending = Some(Loading::start(ctx, move || {
                    if let Some(picture) = picture {
                        let jpeg = crate::screenshot::jpeg(&picture);
                        report.screenshot = base64::engine::general_purpose::STANDARD.encode(jpeg);
                    }
                    file(report)
                }));
            }
        }
        let answer = self.sending.as_ref()?.take()?;
        self.sending = None;
        Some(match answer {
            Ok(_) => ("Your report's sent. Thank you!".into(), "status"),
            Err(why) => (format!("Your report wasn't sent: {why}"), "error"),
        })
    }

    /// Draws the window while it's open. Gives the kind and note of a report to send, once you
    /// send it.
    pub fn window(&mut self, ctx: &egui::Context) -> Option<(String, String)> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut sent = None;
        egui::Window::new("Report a problem")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                egui::ComboBox::from_id_salt("report kind")
                    .width(220.0)
                    .selected_text(KINDS[self.kind].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, label)) in KINDS.iter().enumerate() {
                            ui.selectable_value(&mut self.kind, i, *label);
                        }
                    });
                ui.add(
                    egui::TextEdit::multiline(&mut self.note)
                        .hint_text("What happened, and what you expected")
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                );
                ui.label(crate::theme::muted(
                    "A screenshot of the world, where you are, and the app's recent errors go with it.",
                ));
                let ready = !self.note.trim().is_empty() && !self.busy();
                if ui.add_enabled(ready, egui::Button::new("Send")).clicked() {
                    sent = Some((KINDS[self.kind].0.to_string(), self.note.trim().to_string()));
                }
            });
        if sent.is_some() {
            self.note.clear();
            self.kind = 0;
            open = false;
        }
        self.open = open;
        sent
    }
}
