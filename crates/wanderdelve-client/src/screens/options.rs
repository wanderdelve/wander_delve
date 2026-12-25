//! Options, for this machine: graphics, audio, the interface and the default keys.

use egui::{Color32, RichText};

use crate::keys_editor::KeysEditor;
use wanderdelve_render::Settings;

use crate::options::{FrameCap, Graphics, Quality, WindowMode};
use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// The Options screen. Changes save as they're made.
#[derive(Debug, Default)]
pub struct OptionsScreen {
    section: Section,
    keys_editor: KeysEditor,
    /// Changes not yet saved, kept until the pointer lets go so a slider saves once.
    unsaved: bool,
    /// Why saving failed, if it did.
    save_failed: Option<String>,
    /// How much the derived-data cache holds, read as Storage opens, or why it couldn't be cleared.
    cache: Option<Result<u64, String>>,
    /// It's play's Options window, which leaves keys to each character's Key settings, and
    /// Storage to the app.
    in_play: bool,
}

impl OptionsScreen {
    /// Play's Options window.
    pub fn in_play() -> OptionsScreen {
        OptionsScreen {
            in_play: true,
            ..OptionsScreen::default()
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Section {
    #[default]
    Graphics,
    Audio,
    Interface,
    Gameplay,
    Keys,
    Storage,
}

impl Section {
    const ALL: [Section; 6] = [
        Section::Graphics,
        Section::Audio,
        Section::Interface,
        Section::Gameplay,
        Section::Keys,
        Section::Storage,
    ];

    fn label(self) -> &'static str {
        match self {
            Section::Graphics => "Graphics",
            Section::Audio => "Audio",
            Section::Interface => "Interface",
            Section::Gameplay => "Gameplay",
            Section::Keys => "Keybindings",
            Section::Storage => "Storage",
        }
    }
}

const LABEL_WIDTH: f32 = 180.0;
/// How wide the sections' list is, and on a phone.
const SECTIONS_WIDTH: f32 = 200.0;
const PHONE_SECTIONS_WIDTH: f32 = 130.0;

impl Screen for OptionsScreen {
    fn title(&self) -> &str {
        "Options"
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let before = shared.options.clone();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(if shared.phone {
                    PHONE_SECTIONS_WIDTH
                } else {
                    SECTIONS_WIDTH
                });
                // A phone has no keys to bind, and play keeps its own.
                let in_play = self.in_play;
                let has = |section: &Section| match section {
                    Section::Keys => !shared.phone && !in_play,
                    Section::Storage => !in_play,
                    _ => true,
                };
                for section in Section::ALL.into_iter().filter(has) {
                    if ui
                        .selectable_label(self.section == section, section.label())
                        .clicked()
                    {
                        self.section = section;
                        self.keys_editor.stop();
                        self.cache = None;
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_max_width(760.0);
                if !shared.phone && !self.in_play {
                    ui.label(theme::muted(
                        "For this machine. Each character can keep its own keys instead, in play.",
                    ));
                    ui.add_space(8.0);
                }
                // A section taller than the window, as on a phone, scrolls.
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| match self.section {
                        Section::Graphics => graphics(ui, shared),
                        Section::Audio => audio(ui, shared),
                        Section::Interface => interface(ui, shared),
                        Section::Gameplay => gameplay(ui, shared),
                        Section::Keys => self.keys(ui, shared),
                        Section::Storage => self.storage(ui, shared),
                    });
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
    let phone = shared.phone;
    let graphics = &mut shared.options.graphics;
    row(ui, "Quality", |ui, _| {
        for quality in Quality::ALL {
            // Picking a quality sets what's drawn to its settings, which can be changed after.
            if ui
                .selectable_value(&mut graphics.quality, quality, quality.label())
                .clicked()
            {
                // How characters look isn't a quality's to change.
                let faceted = graphics.detail.faceted;
                graphics.detail = quality.settings();
                graphics.detail.faceted = faceted;
            }
        }
    });
    let detail = &mut graphics.detail;
    row(ui, "Sight distance", |ui, label| {
        let sights = Settings::SIGHTS.map(|ft| (ft, format!("{ft} ft")));
        theme::choice(ui, label, &mut detail.sight_ft, sights);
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
    let switches: [(&str, &mut bool); 8] = [
        ("Flat ground", &mut detail.flat_ground),
        ("Baked ground", &mut detail.baked_ground),
        ("Baked ground light", &mut detail.baked_light),
        ("Grass and clutter", &mut detail.clutter),
        ("Lamp and fire light", &mut detail.placed_lights),
        ("Smooth edges", &mut detail.smooth_edges),
        ("Objects past the fog", &mut detail.objects_past_fog),
        ("Faceted characters", &mut detail.faceted),
    ];
    for (name, on) in switches {
        row(ui, name, |ui, label| {
            ui.checkbox(on, "").labelled_by(label);
        });
    }
    // A phone's app always fills its screen.
    if phone {
        return frame_cap(ui, graphics);
    }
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
    frame_cap(ui, graphics);
}

fn frame_cap(ui: &mut egui::Ui, graphics: &mut Graphics) {
    row(ui, "Frame rate cap", |ui, label| {
        let caps = FrameCap::ALL.map(|cap| (cap, cap.label().to_owned()));
        theme::choice(ui, label, &mut graphics.frame_cap, caps);
    });
}

fn audio(ui: &mut egui::Ui, shared: &mut Shared) {
    for (label, volume, muted) in shared.options.audio.each() {
        row(ui, label, |ui, label| {
            crate::volume_view::volume(ui, label, volume, muted, 360.0);
        });
    }
}

fn interface(ui: &mut egui::Ui, shared: &mut Shared) {
    let phone = shared.phone;
    let interface = &mut shared.options.interface;
    // A phone draws play at its own size.
    if !phone {
        row(ui, "Interface size", |ui, label| {
            let [least, most] = crate::ui_scale::SHARES;
            ui.add(
                egui::Slider::new(&mut interface.size, least..=most)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                    .custom_parser(|text| text.trim_end_matches('%').parse::<f64>().ok().map(|v| v / 100.0)),
            )
            .labelled_by(label);
        });
    }
    for (label, on, what) in [
        (
            "Minimal frames",
            &mut interface.minimal_frames,
            "No box, small text, thin bars",
        ),
        (
            "Party grid",
            &mut interface.grid_frames,
            "A small cell for each member",
        ),
        (
            "Grid in a column",
            &mut interface.grid_vertical,
            "Down, not along",
        ),
        (
            "Hide party frames",
            &mut interface.hide_party_frames,
            "As for the grid in their place",
        ),
        (
            "Lock bars",
            &mut interface.lock_bars,
            "Move slots only with the spellbook open",
        ),
        (
            "Pause on leaving the window",
            &mut interface.pause_on_leaving,
            "Playing alone, the menu opens and the world stops",
        ),
        (
            "Chat filter",
            &mut interface.chat_filter,
            "Bad words others say show as asterisks",
        ),
        (
            "Frame rate and Measure",
            &mut interface.readout,
            "A line at the top with the frame rate and memory",
        ),
    ] {
        // A phone's bars are its registers, which a drag never moves.
        if phone && label == "Lock bars" {
            continue;
        }
        row(ui, label, |ui, label| {
            ui.checkbox(on, what).labelled_by(label);
        });
    }
    if phone || interface.phone {
        row(ui, "Flick to cast", |ui, label| {
            ui.checkbox(
                &mut interface.grid_flicks,
                "Flick a party grid cell to cast on them",
            )
            .labelled_by(label);
        });
        row(ui, "Camera drag speed", |ui, label| {
            drag_speed(ui, &mut interface.drag_speed).labelled_by(label);
        });
    }
    if !phone {
        row(ui, "Phone mode", |ui, label| {
            ui.checkbox(&mut interface.phone, "A phone's controls, the mouse as a finger")
                .labelled_by(label);
        });
    }
}

fn gameplay(ui: &mut egui::Ui, shared: &mut Shared) {
    let gameplay = &mut shared.options.gameplay;
    for (label, on, what) in [
        (
            "Walk to a click",
            &mut gameplay.walk_to_click,
            "Clicking the ground walks you there",
        ),
        (
            "Auto-loot",
            &mut gameplay.auto_loot,
            "Looting a body takes all it holds",
        ),
    ] {
        row(ui, label, |ui, label| {
            ui.checkbox(on, what).labelled_by(label);
        });
    }
}

/// A slider for how far a finger dragged on the view turns you, as a share of the usual.
pub fn drag_speed(ui: &mut egui::Ui, speed: &mut f32) -> egui::Response {
    let [least, most] = crate::options::DRAG_SPEEDS;
    ui.add(egui::Slider::new(speed, least..=most).custom_formatter(|v, _| format!("{v:.2}x")))
}

impl OptionsScreen {
    fn storage(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let cache = crate::manage::cache_in(shared.folders.root());
        let size = self.cache.get_or_insert_with(|| Ok(cache.size())).clone();
        row(ui, "Derived data", |ui, label| {
            let shown = match &size {
                Ok(bytes) => crate::manage::megabytes(*bytes),
                Err(why) => why.clone(),
            };
            ui.label(shown).labelled_by(label);
            if ui.button("Clear cache").clicked() {
                self.cache = Some(
                    cache
                        .clear()
                        .map(|()| 0)
                        .map_err(|e| format!("Couldn't clear it: {e}")),
                );
            }
        });
        ui.label(theme::muted(
            "What's worked out from each Game's ground as you play, kept so it's quick the next time. \
             Clearing it is always safe: it's worked out again as it's needed.",
        ));
    }

    fn keys(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        self.keys_editor.ui(ui, &mut shared.options.keys);
    }
}
