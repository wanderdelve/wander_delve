//! The form that adds an instanced Land to a package from a setup: its name, its boundary's size,
//! the levels and players it's for, its ground's shape and biome, what's seen over it, and where
//! its way in stands. It's made off the window's thread, since shaping and painting take a moment.

use std::path::PathBuf;

use wanderdelve_edit::setup::{self, GroundShape, Made, Setup, USUAL_DEPTH_FT, WayIn};
use wanderdelve_world::dungeons::{Scenery, SkyKind, SkyTime};

use super::PackageScreen;
use crate::loading::Loading;
use crate::theme;

/// The highest level and the most players the fields go to.
const MOST_LEVEL: u32 = 100;
const MOST_PLAYERS: u32 = 40;
/// The deepest a first cavern's floor goes in the form, ft.
const MOST_DEPTH_FT: f64 = 1000.0;

/// An instanced Land's setup as it's filled in.
pub(super) struct InstancedForm {
    name: String,
    setup: Setup,
    /// Its way in is a first cavern, at `depth` ft.
    cave: bool,
    depth: f64,
    /// The biomes it can paint, once they're read, or why they don't read.
    biomes: Option<Result<Vec<String>, String>>,
    reading: Option<Loading<Result<Vec<String>, String>>>,
    /// It's being made.
    making: Option<Loading<Result<Made, String>>>,
}

impl InstancedForm {
    /// A new setup with every choice at its default, the biomes the package can paint read off the
    /// window's thread from the installed packages in `packages`.
    pub fn new(ctx: &egui::Context, folder: PathBuf, packages: PathBuf) -> Self {
        InstancedForm {
            name: String::new(),
            setup: Setup::default(),
            cave: false,
            depth: USUAL_DEPTH_FT,
            biomes: None,
            reading: Some(Loading::start(ctx, move || {
                setup::biome_names(&folder, &[packages])
            })),
            making: None,
        }
    }
}

/// What was clicked in the form.
enum Asked {
    Add,
    Cancel,
}

/// Each ground shape with its name as the picker shows it.
fn shapes() -> Vec<(GroundShape, String)> {
    GroundShape::ALL
        .into_iter()
        .map(|s| {
            let name = match s {
                GroundShape::Flat => "Flat",
                GroundShape::Rolling => "Rolling hills",
                GroundShape::Basin => "Basin ringed by hills",
                GroundShape::Gorge => "Gorge, north to south",
            };
            (s, name.to_string())
        })
        .collect()
}

impl InstancedForm {
    fn ui(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        if let Some(read) = self.reading.as_ref().and_then(Loading::take) {
            self.reading = None;
            self.biomes = Some(read);
        }
        let mut asked = None;
        let setup = &mut self.setup;
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Instanced Land's name");
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(220.0))
                .labelled_by(label.id);
            for (i, way) in ["Width", "Depth"].into_iter().enumerate() {
                let label = ui
                    .label(way)
                    .on_hover_text("Its boundary's rough size, west to east and north to south");
                let range = setup::LEAST_SIZE_FT..=8000.0;
                ui.add(
                    egui::DragValue::new(&mut setup.size[i])
                        .range(range)
                        .suffix(" ft"),
                )
                .labelled_by(label.id);
            }
            let label = ui
                .label("Lowest level")
                .on_hover_text("The least you can be to go in");
            ui.add(egui::DragValue::new(&mut setup.levels[0]).range(1..=MOST_LEVEL))
                .labelled_by(label.id);
            let [low, high] = &mut setup.levels;
            *high = (*high).max(*low);
            let label = ui.label("Highest level");
            ui.add(egui::DragValue::new(high).range(*low..=MOST_LEVEL))
                .labelled_by(label.id);
            let label = ui
                .label("Players")
                .on_hover_text("The most characters in one copy of it");
            ui.add(egui::DragValue::new(&mut setup.players).range(1..=MOST_PLAYERS))
                .labelled_by(label.id);
        });
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Ground");
            theme::choice(ui, label.id, &mut setup.shape, shapes());
            let label = ui
                .label("Biome")
                .on_hover_text("Painted over all its ground. Its climate's otherwise");
            match &self.biomes {
                None => {
                    ui.label(theme::muted("Reading…"));
                }
                Some(Err(why)) => {
                    ui.label(theme::muted(why));
                }
                Some(Ok(names)) => {
                    let mut choices = vec![(None, "Its climate's".to_string())];
                    choices.extend(names.iter().map(|n| (Some(n.clone()), n.clone())));
                    theme::choice(ui, label.id, &mut setup.biome, choices);
                }
            }
            let label = ui
                .label("Way in")
                .on_hover_text("Where its first portal end stands. It can be moved later");
            let ways = [(false, "By its south edge".into()), (true, "In a cavern".into())];
            theme::choice(ui, label.id, &mut self.cave, ways);
            if self.cave {
                let label = ui
                    .label("Cavern depth")
                    .on_hover_text("How far under the ground the cavern's floor is");
                let drag = egui::DragValue::new(&mut self.depth)
                    .range(56.0..=MOST_DEPTH_FT)
                    .suffix(" ft");
                ui.add(drag).labelled_by(label.id);
            }
        });
        ui.horizontal_wrapped(|ui| {
            let sky = &mut setup.sky;
            let label = ui
                .label("Sky")
                .on_hover_text("Black is the dark, with nothing round it");
            theme::choice(ui, label.id, &mut sky.kind, named(&SkyKind::ALL));
            let label = ui.label("Time of day");
            theme::choice(ui, label.id, &mut sky.time, named(&SkyTime::ALL));
            ui.add_enabled_ui(sky.kind != SkyKind::Black, |ui| {
                let label = ui
                    .label("Scenery")
                    .on_hover_text("What stands round it under its sky, never walked");
                theme::choice(ui, label.id, &mut sky.scenery, named(&Scenery::ALL));
            });
        });
        ui.horizontal(|ui| {
            if self.making.is_some() {
                ui.label(theme::muted("Making it…"));
                return;
            }
            let ready = !self.name.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new("Add instanced Land"))
                .clicked()
            {
                asked = Some(Asked::Add);
            }
            if ui.button("Cancel").clicked() {
                asked = Some(Asked::Cancel);
            }
        });
        asked
    }

    /// The setup as filled in.
    fn setup(&self) -> Setup {
        Setup {
            way_in: match self.cave {
                true => WayIn::Cave { depth: self.depth },
                false => WayIn::Surface,
            },
            ..self.setup.clone()
        }
    }
}

impl PackageScreen {
    /// The fields to add an instanced Land with, and its making.
    pub(super) fn instanced_form(&mut self, ui: &mut egui::Ui, packages: PathBuf) {
        let Some(form) = &mut self.instanced else { return };
        if let Some(made) = form.making.as_ref().and_then(Loading::take) {
            form.making = None;
            self.checking.changed();
            self.stale = true;
            self.problem = made.err();
            if self.problem.is_none() {
                self.instanced = None;
            }
            return;
        }
        match form.ui(ui) {
            Some(Asked::Cancel) => self.instanced = None,
            Some(Asked::Add) => {
                let (folder, name, setup) = (self.folder.clone(), form.name.clone(), form.setup());
                form.making = Some(Loading::start(ui.ctx(), move || {
                    setup::new_instanced_land(&folder, &name, &setup, &[packages])
                }));
            }
            None => {}
        }
    }
}

/// Each of `all` with its name as a picker shows it: "pine-mountains" as "Pine mountains", and the
/// World's own time as "The World's".
fn named<T: Copy>(all: &[(T, &str)]) -> Vec<(T, String)> {
    all.iter()
        .map(|(t, name)| {
            let shown = match *name {
                "world" => "The World's".to_string(),
                _ => {
                    let words = name.replace('-', " ");
                    let mut chars = words.chars();
                    chars
                        .next()
                        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
                }
            };
            (*t, shown)
        })
        .collect()
}
