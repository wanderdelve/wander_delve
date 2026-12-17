//! The Valleys and Erode tools: an area laid by clicks or the whole Land, worn down on a thread of
//! its own, the ground shown as it goes.

use wanderdelve_edit::erosion::job::{Job, Stage};
use wanderdelve_edit::erosion::{Pass, Style};
use wanderdelve_render::camera::Camera;

use super::ground::clear_points;
use super::pick::Pointer;
use super::tool_panel::slider;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;

/// How many steps Valleys and Erode run unless changed, and the most either may.
pub(super) const VALLEY_STEPS: u32 = 300;
pub(super) const ERODE_STEPS: u32 = 150;
const MOST_STEPS: u32 = 1000;

/// What a style's called.
fn style_name(style: Style) -> &'static str {
    match style {
        Style::Mountains => "Mountains",
        Style::Hills => "Hills",
    }
}

impl EditScreen {
    /// Starts the erosion tool's run over its area, waking the window as it goes.
    fn run(&mut self, ctx: &egui::Context) {
        let area = self.erosion_area();
        let (Some(editing), Some(area), None) = (&mut self.editing, area, &self.job) else {
            return;
        };
        let (pass, steps) = match self.brush.tool {
            Tool::Valleys => (Pass::Valleys, self.valley_steps),
            _ => (Pass::Erode(self.style), self.erode_steps),
        };
        let ctx = ctx.clone();
        self.job = Some(editing.erode(area, pass, steps, Box::new(move || ctx.request_repaint())));
    }

    /// Takes the run once it's done, keeping what it did to undo.
    pub(super) fn take_job(&mut self) {
        if !self.job.as_ref().is_some_and(Job::is_done) {
            return;
        }
        let (Some(job), Some(editing)) = (self.job.take(), &mut self.editing) else {
            return;
        };
        self.problem = editing.finish_job(job).err();
        self.area.clear();
    }

    /// The ring the erosion tools work on, None for the whole Land; nothing till it's laid.
    fn erosion_area(&self) -> Option<Option<Vec<[f64; 2]>>> {
        if self.whole {
            Some(None)
        } else {
            self.area.ring().map(Some)
        }
    }

    /// The erosion tools' settings: the whole Land or the points laid, how much, Erode's style,
    /// and Run; or while it runs, how far along it is and Stop.
    pub(super) fn erosion_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.job {
            let status = job.status();
            let doing = match status.stage {
                Stage::Reading => "Reading the ground…",
                Stage::Eroding => "Eroding…",
                Stage::Finishing | Stage::Done => "Finishing…",
            };
            ui.add(
                egui::ProgressBar::new(status.progress as f32)
                    .desired_width(240.0)
                    .show_percentage(),
            );
            ui.label(doing);
            if ui
                .button("Stop")
                .on_hover_text("Stop and put the ground back")
                .clicked()
            {
                job.stop();
            }
            return;
        }
        ui.checkbox(&mut self.whole, "Whole Land");
        let steps = match self.brush.tool {
            Tool::Valleys => &mut self.valley_steps,
            _ => &mut self.erode_steps,
        };
        slider(
            ui,
            true,
            egui::Slider::new(steps, 10..=MOST_STEPS)
                .logarithmic(true)
                .text("Amount"),
        );
        if self.brush.tool == Tool::Erode {
            egui::ComboBox::from_label("Style")
                .selected_text(style_name(self.style))
                .show_ui(ui, |ui| {
                    for style in [Style::Mountains, Style::Hills] {
                        ui.selectable_value(&mut self.style, style, style_name(style));
                    }
                });
        }
        clear_points(ui, &mut self.area);
        let ready = self.erosion_area().is_some();
        let run = ui
            .add_enabled(ready, egui::Button::new("Run"))
            .on_disabled_hover_text("Click three points round the ground first, or tick Whole Land");
        if run.clicked() {
            self.run(ui.ctx());
        }
        self.fog_box(ui);
    }

    /// Lays the points of the area.
    pub(super) fn erosion_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        if self.whole || self.busy() {
            return;
        }
        let editing = self.editing.as_ref().expect("open");
        let view = Seen::of(camera, rect, editing);
        pointer.lay_or_take(&mut self.area, &view);
    }

    /// Escape takes back the last point, where it works on points, and does nothing while erosion
    /// runs. False when there was none.
    pub(super) fn erosion_escape(&mut self) -> bool {
        self.busy() || !self.whole && self.area.take_last()
    }

    /// The area over the view.
    pub(super) fn draw_erosion(&self, painter: &egui::Painter, view: &Seen, pointer: Option<egui::Pos2>) {
        if !self.whole {
            let to = pointer.filter(|_| self.job.is_none());
            self.area
                .draw(painter, view, to, egui::Color32::from_rgb(140, 220, 255));
        }
    }
}
