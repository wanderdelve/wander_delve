//! Manage's Problem reports tab: the reports a stopped Game's players filed, those not done first,
//! and the one picked, with its screenshot, what it says and what the app knew, to mark done.

use egui::{RichText, Vec2};
use wanderdelve_saves::Report;

use crate::manage::{self, Change};
use crate::theme;

/// The tab's state: the reports once read, the one picked, and its screenshot once shown.
#[derive(Default)]
pub struct ReportsTab {
    reports: Option<Result<Vec<Report>, String>>,
    picked: Option<i64>,
    shot: Option<(i64, Option<egui::TextureHandle>)>,
    problem: Option<String>,
}

/// How a report's list entry heads it: its kind, then the start of its note.
pub fn heading(report: &Report) -> String {
    let kind = crate::problem_reports::KINDS
        .iter()
        .find(|(k, _)| *k == report.kind)
        .map_or(report.kind.as_str(), |(_, label)| *label);
    let first = report.note.lines().next().unwrap_or("");
    let short: String = first.chars().take(40).collect();
    let more = if short.len() < report.note.len() {
        "…"
    } else {
        ""
    };
    format!("{kind}: {short}{more}")
}

impl ReportsTab {
    /// Reads them again when next shown.
    pub fn forget(&mut self) {
        *self = ReportsTab::default();
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, folder: &std::path::Path) {
        let reports = self
            .reports
            .get_or_insert_with(|| manage::reports(folder))
            .clone();
        let reports = match reports {
            Ok(reports) => reports,
            Err(why) => {
                ui.label(theme::muted(format!("Its save file doesn't read: {why}")));
                return;
            }
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                let open = reports.iter().filter(|r| r.done_at.is_none()).count();
                ui.label(theme::section(&format!("Problem reports, {open} open")));
                if reports.is_empty() {
                    ui.label(theme::muted("No one has reported a problem."));
                }
                egui::ScrollArea::vertical().id_salt("reports").show(ui, |ui| {
                    for report in &reports {
                        let mut title = RichText::new(heading(report)).size(15.0);
                        if report.done_at.is_some() {
                            title = title.color(theme::DISABLED);
                        }
                        let when = report.filed_at.get(..10).unwrap_or(&report.filed_at);
                        let button = egui::Button::new(title)
                            .right_text(theme::muted(format!("{} · {when}", report.player)))
                            .selected(self.picked == Some(report.id))
                            .min_size(Vec2::new(ui.available_width(), 36.0));
                        if ui.add(button).clicked() {
                            self.picked = Some(report.id);
                        }
                    }
                });
            });
            ui.separator();
            ui.vertical(
                |ui| match self.picked.and_then(|id| reports.iter().find(|r| r.id == id)) {
                    Some(report) => self.report_pane(ui, folder, report),
                    None => {
                        ui.label(theme::muted("Pick a report."));
                    }
                },
            );
        });
        if let Some(problem) = &self.problem {
            ui.add_space(8.0);
            ui.label(theme::muted(problem));
        }
    }

    fn report_pane(&mut self, ui: &mut egui::Ui, folder: &std::path::Path, report: &Report) {
        ui.label(theme::heading(heading(report), 22.0));
        ui.label(theme::muted(format!("{} · {}", report.player, report.filed_at)));
        ui.horizontal(|ui| {
            let change = match &report.done_at {
                Some(at) => {
                    ui.label(theme::muted(format!("Done {at}")));
                    ui.button("Reopen")
                        .clicked()
                        .then_some(Change::ReportOpen(report.id))
                }
                None => ui
                    .button("Mark done")
                    .clicked()
                    .then_some(Change::ReportDone(report.id)),
            };
            if let Some(change) = change {
                self.problem = manage::change(folder, &change).err();
                self.reports = None;
            }
        });
        ui.add_space(8.0);
        if report.screenshot {
            if self.shot.as_ref().is_none_or(|(id, _)| *id != report.id) {
                self.shot = Some((report.id, screenshot(ui.ctx(), folder, report.id)));
            }
            match self.shot.as_ref().and_then(|(_, t)| t.as_ref()) {
                Some(texture) => {
                    let width = ui.available_width().min(640.0);
                    let size = texture.resolution_vec2();
                    ui.add(
                        egui::Image::new(texture)
                            .fit_to_exact_size(Vec2::new(width, width * size.y / size.x)),
                    );
                }
                None => {
                    ui.label(theme::muted("Its screenshot doesn't read."));
                }
            }
        } else {
            ui.label(theme::muted("No screenshot."));
        }
        ui.add_space(8.0);
        ui.label(&report.note);
        ui.add_space(8.0);
        let character = report.character.map(|id| id.to_string()).unwrap_or_default();
        let details = [
            ("Character", character.as_str()),
            ("World", report.world.as_str()),
            ("Release", report.release.as_str()),
            ("Build", report.build.as_str()),
            ("Place", report.place.as_str()),
            ("Camera", report.camera.as_str()),
            ("Target", report.target.as_str()),
        ];
        egui::Grid::new("report details").num_columns(2).show(ui, |ui| {
            for (label, value) in details.into_iter().filter(|(_, v)| !v.is_empty()) {
                ui.label(theme::muted(label));
                ui.label(value);
                ui.end_row();
            }
            ui.label(theme::muted("Facing"));
            ui.label(format!("{:.2}", report.facing));
            ui.end_row();
        });
        if !report.log.is_empty() {
            egui::CollapsingHeader::new("Recent warnings and errors").show(ui, |ui| {
                ui.label(RichText::new(&report.log).monospace().size(11.0));
            });
        }
    }
}

/// Report `id`'s screenshot, as a texture, or none if it doesn't read.
fn screenshot(ctx: &egui::Context, folder: &std::path::Path, id: i64) -> Option<egui::TextureHandle> {
    let jpeg = manage::report_screenshot(folder, id).ok()??;
    let picture = image::load_from_memory(&jpeg).ok()?.into_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
    Some(ctx.load_texture(format!("report {id}"), image, egui::TextureOptions::LINEAR))
}
