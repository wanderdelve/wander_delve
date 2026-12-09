//! Options, for this machine: graphics, audio and the default keys.

use egui::{Color32, RichText};

use crate::keys::{ACTIONS, Bound, combo_of, label_of};
use wanderdelve_render::Settings;

use crate::options::{FrameCap, Quality, WindowMode};
use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// The Options screen. Changes save as they're made.
#[derive(Debug, Default)]
pub struct OptionsScreen {
    section: Section,
    /// The action waiting for a key, while one is.
    rebinding: Option<&'static str>,
    /// What the last change to the keys did, to tell you.
    note: Option<String>,
    /// Changes not yet saved, kept until the pointer lets go so a slider saves once.
    unsaved: bool,
    /// Why saving failed, if it did.
    save_failed: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Section {
    #[default]
    Graphics,
    Audio,
    Keys,
}

impl Section {
    const ALL: [Section; 3] = [Section::Graphics, Section::Audio, Section::Keys];

    fn label(self) -> &'static str {
        match self {
            Section::Graphics => "Graphics",
            Section::Audio => "Audio",
            Section::Keys => "Keybindings",
        }
    }
}

const LABEL_WIDTH: f32 = 180.0;

impl Screen for OptionsScreen {
    fn title(&self) -> &str {
        "Options"
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let before = shared.options.clone();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(200.0);
                for section in Section::ALL {
                    if ui
                        .selectable_label(self.section == section, section.label())
                        .clicked()
                    {
                        self.section = section;
                        self.rebinding = None;
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_max_width(760.0);
                ui.label(theme::muted(
                    "For this machine. Each character can change its own keys in play.",
                ));
                ui.add_space(8.0);
                match self.section {
                    Section::Graphics => graphics(ui, shared),
                    Section::Audio => audio(ui, shared),
                    Section::Keys => self.keys(ui, shared),
                }
                if let Some(problem) = &self.save_failed {
                    ui.colored_label(Color32::from_rgb(0xe0, 0x6c, 0x5a), problem);
                }
            });
        });

        if shared.options != before {
            self.unsaved = true;
        }
        if self.unsaved && !ui.input(|i| i.pointer.any_down()) {
            self.unsaved = false;
            self.save_failed = shared
                .save_options()
                .err()
                .map(|err| format!("Couldn't save the options: {err}"));
        }
        Nav::Stay
    }
}

/// A label `width` wide, its text at the left.
fn fixed_label(ui: &mut egui::Ui, width: f32, text: RichText) -> egui::Response {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(egui::vec2(width, height));
            ui.add(egui::Label::new(text).truncate())
        },
    )
    .inner
}

/// A labelled row: `add` gets the label's id, to tie its control to it.
fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui, egui::Id)) {
    ui.horizontal(|ui| {
        let label = fixed_label(ui, LABEL_WIDTH, RichText::new(label).color(theme::MUTED));
        add(ui, label.id);
    });
}

fn graphics(ui: &mut egui::Ui, shared: &mut Shared) {
    let graphics = &mut shared.options.graphics;
    row(ui, "Quality", |ui, _| {
        for quality in Quality::ALL {
            // Picking a quality sets what's drawn to its settings, which can be changed after.
            if ui
                .selectable_value(&mut graphics.quality, quality, quality.label())
                .clicked()
            {
                graphics.detail = quality.settings();
            }
        }
    });
    let detail = &mut graphics.detail;
    row(ui, "Sight distance", |ui, label| {
        let sights = Settings::SIGHTS.map(|ft| (ft, format!("{ft} ft")));
        theme::choice(ui, label, &mut detail.sight_ft, sights);
    });
    row(ui, "Lights", |ui, label| {
        let lights = Settings::LIGHTS.map(|n| (n, format!("{n} at once")));
        theme::choice(ui, label, &mut detail.lights, lights);
    });
    row(ui, "Shadows", |ui, label| {
        let shadows = Settings::SHADOWS.map(|px| (px, format!("{px} px")));
        theme::choice(ui, label, &mut detail.shadow_px, shadows);
    });
    row(ui, "Far detail", |ui, label| {
        let (least, most) = Settings::DETAIL;
        ui.add(
            egui::Slider::new(&mut detail.detail, least..=most)
                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                .custom_parser(|text| text.trim_end_matches('%').parse::<f64>().ok().map(|v| v / 100.0)),
        )
        .labelled_by(label);
    });
    row(ui, "Render scale", |ui, label| {
        let scales = Settings::SCALES.map(|scale| (scale, format!("{:.0}%", scale * 100.0)));
        theme::choice(ui, label, &mut detail.render_scale, scales);
    });
    row(ui, "Window", |ui, label| {
        let modes = WindowMode::ALL.map(|mode| (mode, mode.label().to_owned()));
        theme::choice(ui, label, &mut graphics.window, modes);
    });
    row(ui, "Resolution", |ui, label| {
        let mut resolutions = vec![(None, "Desktop's".to_owned())];
        resolutions.extend(shared.resolutions.iter().map(|r| (Some(*r), r.to_string())));
        ui.add_enabled_ui(graphics.window == WindowMode::Fullscreen, |ui| {
            theme::choice(ui, label, &mut graphics.resolution, resolutions);
        })
        .response
        .on_disabled_hover_text("Only full screen changes the resolution.");
    });
    row(ui, "Frame rate cap", |ui, label| {
        let caps = FrameCap::ALL.map(|cap| (cap, cap.label().to_owned()));
        theme::choice(ui, label, &mut graphics.frame_cap, caps);
    });
}

fn audio(ui: &mut egui::Ui, shared: &mut Shared) {
    let audio = &mut shared.options.audio;
    for (label, volume) in [
        ("Master", &mut audio.master),
        ("Music", &mut audio.music),
        ("Effects", &mut audio.effects),
        ("Ambience", &mut audio.ambience),
    ] {
        row(ui, label, |ui, label| {
            ui.style_mut().spacing.slider_width = 360.0;
            ui.add(egui::Slider::new(volume, 0..=100).suffix("%"))
                .labelled_by(label);
        });
    }
}

impl OptionsScreen {
    fn keys(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let keys = &mut shared.options.keys;

        if let Some(id) = self.rebinding {
            let pressed = ui.input_mut(|input| {
                let mut found = None;
                input.events.retain(|event| match event {
                    egui::Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        modifiers,
                        ..
                    } if found.is_none() => {
                        found = Some(match physical_key.unwrap_or(*key) {
                            egui::Key::Escape => None,
                            key => combo_of(key, *modifiers),
                        });
                        false
                    }
                    _ => true,
                });
                found
            });
            match pressed {
                Some(Some(combo)) => {
                    self.note = match keys.bind(id, &combo) {
                        Bound::Bound {
                            moved_from: Some(other),
                        } => Some(format!(
                            "{} was {}'s key, so {} has none now.",
                            label_of(&combo),
                            other.label,
                            other.label
                        )),
                        _ => None,
                    };
                    self.rebinding = None;
                }
                // Escape, or a key we can't bind: stop waiting.
                Some(None) => self.rebinding = None,
                None => {}
            }
        }

        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !keys.changes().is_empty(),
                    egui::Button::new("Reset all to defaults"),
                )
                .clicked()
            {
                keys.reset_all();
                self.note = None;
            }
            match (self.rebinding, &self.note) {
                (Some(_), _) => {
                    ui.label(theme::muted("Press a key, or Escape to stop."));
                }
                (None, Some(note)) => {
                    ui.label(RichText::new(note).color(theme::ACCENT));
                }
                (None, None) => {}
            }
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut group = "";
                for action in ACTIONS.iter() {
                    if action.group != group {
                        group = &action.group;
                        ui.add_space(8.0);
                        ui.label(theme::section(group));
                    }
                    ui.horizontal(|ui| {
                        fixed_label(ui, 240.0, RichText::new(&action.label));
                        let waiting = self.rebinding == Some(action.id.as_str());
                        let shown = if waiting {
                            "Press a key…".to_owned()
                        } else {
                            match label_of(keys.key_of(&action.id)) {
                                none if none.is_empty() => "None".to_owned(),
                                label => label,
                            }
                        };
                        let mut button = egui::Button::new(shown).min_size(egui::vec2(140.0, 0.0));
                        if waiting {
                            button = button
                                .fill(theme::SELECTED)
                                .stroke(egui::Stroke::new(1.0, theme::ACCENT));
                        }
                        if ui
                            .add(button)
                            .on_hover_text(format!("Change {}'s key", action.label))
                            .clicked()
                        {
                            self.rebinding = Some(action.id.as_str());
                            self.note = None;
                        }
                        if !keys.key_of(&action.id).is_empty()
                            && ui
                                .small_button("Clear")
                                .on_hover_text(format!("Leave {} with no key", action.label))
                                .clicked()
                        {
                            keys.clear(&action.id);
                        }
                        if !keys.is_default(&action.id)
                            && ui
                                .small_button("Reset")
                                .on_hover_text(format!(
                                    "Put {} back on {}",
                                    action.label,
                                    match label_of(&action.default) {
                                        none if none.is_empty() => "no key".to_owned(),
                                        label => label,
                                    }
                                ))
                                .clicked()
                        {
                            keys.reset(&action.id);
                        }
                    });
                }
            });
    }
}
