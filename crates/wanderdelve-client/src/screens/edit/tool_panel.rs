//! The panel down the editor's right side: every tool, grouped by what it's for, over the settings
//! of the one chosen and how it works. It's as wide whatever tool that is, so the view keeps its
//! size.

use super::EditScreen;
use crate::editor::brush::Tool;
use crate::theme;

pub(crate) const PANEL_WIDTH: f32 = 340.0;
/// The size of the tools' names, and of the space round and between their buttons.
const NAME_SIZE: f32 = 13.0;
const HEADING_SIZE: f32 = 11.0;
const GROUP_GAP: f32 = 4.0;
const PADDING: egui::Vec2 = egui::vec2(6.0, 2.0);
const GAP: egui::Vec2 = egui::vec2(2.0, 1.0);
/// Short enough for the longest of the settings' names beside it.
const SLIDER_WIDTH: f32 = 80.0;
const ROW_GAP: f32 = 5.0;
/// The least of the panel that's left for the chosen tool's settings. The tools scroll rather
/// than take it.
const SETTINGS_SHARE: f32 = 0.3;

impl EditScreen {
    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui) {
        if self.editing.is_none() {
            return;
        }
        let margin = egui::Margin {
            left: 12,
            ..Default::default()
        };
        let plain = egui::Frame::new().fill(theme::BACKGROUND);
        egui::Panel::right("tools")
            .exact_size(PANEL_WIDTH)
            .resizable(false)
            .frame(plain.inner_margin(margin))
            .show(ui, |ui| {
                egui::Panel::bottom("under the pointer")
                    .resizable(false)
                    .frame(plain.inner_margin(egui::Margin::symmetric(0, 4)))
                    .show(ui, |ui| ui.label(theme::muted(self.under_pointer())));
                let most = ui.available_height() * (1.0 - SETTINGS_SHARE);
                egui::ScrollArea::vertical()
                    .id_salt("tools")
                    .max_height(most)
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.tool_buttons(ui));
                ui.separator();
                // Each tool's starts at its top. Sideways too, so one thing too wide for the panel can't push it over the view.
                let width = ui.available_width();
                egui::ScrollArea::both()
                    .id_salt(("tool settings", self.brush.tool.name()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        ui.spacing_mut().slider_width = SLIDER_WIDTH;
                        ui.spacing_mut().item_spacing.y = ROW_GAP;
                        for tip in self.tips() {
                            ui.label(theme::muted(tip));
                        }
                        self.level_row(ui);
                        ui.horizontal_wrapped(|ui| self.tool_settings(ui));
                    });
            });
    }

    /// The tools, a click on one choosing it.
    fn tool_buttons(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy();
        let spacing = ui.spacing_mut();
        spacing.button_padding = PADDING;
        spacing.item_spacing = GAP;
        // As tall as a name and its padding, and no taller.
        spacing.interact_size.y = 0.0;
        let indoors = self.indoors();
        let shown = |tool: &Tool| match indoors {
            true => tool.indoors(),
            false => true,
        };
        let groups = Tool::GROUPS
            .into_iter()
            .filter(|(_, tools)| tools.iter().any(shown));
        for (n, (group, tools)) in groups.enumerate() {
            if n > 0 {
                ui.add_space(GROUP_GAP);
            }
            ui.label(theme::section(group).size(HEADING_SIZE));
            ui.horizontal_wrapped(|ui| {
                for &tool in tools.iter().filter(|t| shown(t)) {
                    let now = self.brush.tool == tool;
                    let name = egui::RichText::new(tool.name()).size(NAME_SIZE);
                    let button = ui.add_enabled(!busy, egui::Button::selectable(now, name));
                    if button.on_hover_text(tool.tip()).clicked() && !now {
                        self.harden();
                        self.brush.pick(tool);
                        self.water.start_over(tool);
                        self.caves.say("");
                    }
                }
            });
        }
    }

    /// How the tool chosen works, as it's set.
    fn tips(&self) -> Vec<&'static str> {
        match self.brush.tool {
            _ if self.brush.ramp_from.is_some() => vec!["Click where the ramp ends"],
            Tool::Ridge => self.ridge.help().to_vec(),
            Tool::Biome => vec![self.biome.how.tip()],
            Tool::Grow => vec![self.grow.over.tip()],
            Tool::Slab => vec![self.slab.mode.tip()],
            tool => vec![tool.tip()],
        }
    }

    /// In a dungeon, the height things go at where there's no floor to point at.
    fn level_row(&mut self, ui: &mut egui::Ui) {
        if !self.indoors() || matches!(self.brush.tool, Tool::Pick | Tool::Graph) {
            return;
        }
        ui.horizontal(|ui| {
            let label = ui.label("Level").on_hover_text(
                "The height structures and templates go at, and other things where there's no floor",
            );
            let drag = egui::DragValue::new(&mut self.level).speed(0.25).suffix(" ft");
            ui.add(drag).labelled_by(label.id);
        });
    }

    /// Where the pointer is on the map, across and down, and the ground's height there and the
    /// water's.
    fn under_pointer(&self) -> String {
        if self.graph_shown() {
            return String::new();
        }
        let Some([x, y, z]) = self.under else {
            return if self.indoors() {
                "Height here -"
            } else {
                "Ground here -"
            }
            .into();
        };
        if self.indoors() {
            return format!("At {x:.0}, {z:.0} · height {y:.1} ft");
        }
        let water = self.under_water.map(|w| format!(" · water {w:.1} ft"));
        format!(
            "At {x:.0}, {z:.0} · ground {y:.1} ft{}",
            water.unwrap_or_default()
        )
    }

    /// The settings of the tool chosen, such as the brush's size and strength.
    fn tool_settings(&mut self, ui: &mut egui::Ui) {
        if self.brush.tool.plans() {
            self.planning_tools(ui);
        }
        match self.brush.tool {
            tool if tool.erodes() => self.erosion_tools(ui),
            tool if tool.waters() => self.water_tools(ui),
            tool if tool.drafts_caves() => self.draft_tools(ui),
            tool if tool.caves() => {}
            Tool::Biome => self.biome_tools(ui),
            Tool::Climate => self.climate_tools(ui),
            Tool::Paint => self.paint_tools(ui),
            Tool::Grow => self.grow_tools(ui),
            Tool::Object => self.object_tools(ui),
            Tool::Structure => self.structure_tools(ui),
            Tool::Template => self.template_tools(ui),
            Tool::Slab => self.slab_tools(ui),
            Tool::Graveyard | Tool::Arrival => self.marker_tools(ui),
            Tool::Portal => self.portal_tools(ui),
            Tool::Linkstone => self.linkstone_tools(ui),
            Tool::Flows => self.dungeon_flow_tools(ui),
            Tool::Graph => self.graph_tools(ui),
            Tool::Masses => self.mass_tools(ui),
            Tool::Groups => self.group_tools(ui),
            Tool::Gather => self.gather_tools(ui),
            Tool::Zone => self.zone_tools(ui),
            Tool::Location => self.location_tools(ui),
            Tool::Road => self.road_tools(ui),
            Tool::Place => self.place_tools(ui),
            Tool::Finds => self.find_tools(ui),
            Tool::Review => self.review_tools(ui),
            Tool::Way => self.way_tools(ui),
            Tool::Measure => self.measure_tools(ui),
            Tool::Quest => self.quest_tools(ui),
            Tool::Path | Tool::QuestPlans | Tool::NpcPlans => {}
            Tool::Forces => self.force_tools(ui),
            Tool::Unit => self.unit_tools(ui),
            Tool::SpawnArea => self.spawn_tools(ui),
            Tool::Area | Tool::Worn => self.outlined_tools(ui),
            Tool::Pick => self.pick_tools(ui),
            Tool::Flow => self.flow_tools(ui),
            Tool::Ridge => self.ridge_tools(ui),
            _ => self.brush_tools(ui),
        }
    }
}

/// Starts a new row of the settings, unless one's just been started.
pub(super) fn next_row(ui: &mut egui::Ui) {
    if ui.cursor().left() > ui.max_rect().left() + 1.0 {
        ui.end_row();
    }
}

/// A slider on a row of its own: one doesn't wrap, and would run out of the panel after anything.
pub(super) fn slider(ui: &mut egui::Ui, enabled: bool, slider: egui::Slider<'_>) -> egui::Response {
    next_row(ui);
    let response = ui.add_enabled(enabled, slider);
    ui.end_row();
    response
}

#[cfg(test)]
mod tests;
