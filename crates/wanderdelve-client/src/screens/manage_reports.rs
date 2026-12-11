//! Manage's Problem reports tab: the reports a stopped Game's players filed, those not done first,
//! and the one picked, with its screenshot, what it says and what the app knew, to mark done.

use egui::{RichText, Vec2};
use wanderdelve_saves::Report;

use super::manage_target::Target;
use crate::loading::{Fetched, Loading};
use crate::manage::Change;
use crate::theme;

/// The tab's state: the reports once read, the one picked, its screenshot once read and once
/// shown, and a change being made.
#[derive(Default)]
pub struct ReportsTab {
    reports: Fetched<Result<Vec<Report>, String>>,
    picked: Option<i64>,
    shot: Option<(i64, Fetched<Option<egui::ColorImage>>)>,
    texture: Option<(i64, Option<egui::TextureHandle>)>,
    changing: Option<Loading<Result<(), String>>>,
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

    pub fn ui(&mut self, ui: &mut egui::Ui, target: &Target) {
        if let Some(done) = self.changing.as_ref().and_then(Loading::take) {
            self.changing = None;
            self.problem = done.err();
            self.reports.forget();
        }
        let reading = target.clone();
        let reports = match self.reports.get(ui.ctx(), move || reading.reports()) {
            None => {
                ui.label(theme::muted("Reading…"));
                return;
            }
            Some(Ok(reports)) => reports.clone(),
            Some(Err(why)) => {
                ui.label(theme::muted(format!("Its reports don't read: {why}")));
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
                    Some(report) => self.report_pane(ui, target, report),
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

    fn report_pane(&mut self, ui: &mut egui::Ui, target: &Target, report: &Report) {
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
                let target = target.clone();
                self.problem = None;
                self.changing = Some(Loading::start(ui.ctx(), move || target.change(&change)));
            }
        });
        ui.add_space(8.0);
        if report.screenshot {
            match self.screenshot(ui.ctx(), target, report.id) {
                None => {
                    ui.label(theme::muted("Reading its screenshot…"));
                }
                Some(Some(texture)) => {
                    let width = ui.available_width().min(640.0);
                    let size = texture.resolution_vec2();
                    ui.add(
                        egui::Image::new(&texture)
                            .fit_to_exact_size(Vec2::new(width, width * size.y / size.x)),
                    );
                }
                Some(None) => {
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

impl ReportsTab {
    /// Report `id`'s screenshot as a texture: None while it's read, then the texture, or None
    /// within if it doesn't read.
    fn screenshot(
        &mut self,
        ctx: &egui::Context,
        target: &Target,
        id: i64,
    ) -> Option<Option<egui::TextureHandle>> {
        if let Some((shown, texture)) = &self.texture
            && *shown == id
        {
            return Some(texture.clone());
        }
        if self.shot.as_ref().is_none_or(|(shot, _)| *shot != id) {
            self.shot = Some((id, Fetched::default()));
        }
        let (_, fetched) = self.shot.as_mut()?;
        let reading = target.clone();
        let image = fetched.get(ctx, move || picture(&reading, id))?.clone();
        let texture =
            image.map(|image| ctx.load_texture(format!("report {id}"), image, egui::TextureOptions::LINEAR));
        self.texture = Some((id, texture.clone()));
        Some(texture)
    }
}

/// Report `id`'s screenshot, decoded, or none if it doesn't read.
fn picture(target: &Target, id: i64) -> Option<egui::ColorImage> {
    let jpeg = target.screenshot(id).ok()??;
    let picture = image::load_from_memory(&jpeg).ok()?.into_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
}
