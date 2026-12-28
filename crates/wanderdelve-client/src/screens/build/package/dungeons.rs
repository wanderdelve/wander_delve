//! A package's dungeons on its page: each opens in the editor, and its name, levels, players, how
//! far you see, what's seen over it and round it and whether its copies can be reset are set here, as a
//! new one's are.

use wanderdelve_edit::dungeons::{DungeonChange, DungeonRow, change_dungeon, new_dungeon, remove_dungeon};
use wanderdelve_world::dungeons::{DungeonSky, Scenery, SkyKind, SkyTime};

use super::{PackageScreen, TILE_HEIGHT};
use crate::screens::build::parts::{self, Tile};
use crate::theme;

/// The highest level and the most players the fields go to.
const MOST_LEVEL: i64 = 100;
const MOST_PLAYERS: i64 = 40;
/// How far you see when it's first limited, and the least and most it can be, ft.
const SIGHT_FT: f64 = 300.0;
const SIGHT_RANGE_FT: std::ops::RangeInclusive<f64> = 20.0..=5000.0;

/// The settings of a dungeon as they're filled in, and which dungeon's they are, None for a new one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DungeonForm {
    id: Option<String>,
    name: String,
    levels: [i64; 2],
    players: i64,
    sight: Option<f64>,
    sky: DungeonSky,
    resettable: bool,
    /// Taking it away has been asked for once.
    removing: bool,
}

impl Default for DungeonForm {
    fn default() -> Self {
        DungeonForm {
            id: None,
            name: String::new(),
            levels: [1, 1],
            players: 1,
            sight: None,
            sky: DungeonSky::default(),
            resettable: true,
            removing: false,
        }
    }
}

/// Each of `all` with its name as a picker shows it: "pine-mountains" as "Pine mountains", and the
/// World's own time as "The World's".
pub(super) fn named<T: Copy>(all: &[(T, &str)]) -> Vec<(T, String)> {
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

/// What was clicked in the form.
enum Asked {
    Keep,
    Remove,
    Cancel,
}

impl DungeonForm {
    pub fn is_new(&self) -> bool {
        self.id.is_none()
    }

    fn of(row: &DungeonRow) -> Self {
        DungeonForm {
            id: Some(row.id.clone()),
            name: row.name.clone(),
            levels: row.levels,
            players: row.players,
            sight: row.sight,
            sky: row.sky,
            resettable: row.resettable,
            removing: false,
        }
    }

    fn change(&self) -> DungeonChange {
        DungeonChange {
            name: Some(self.name.clone()),
            levels: Some(self.levels),
            players: Some(self.players),
            sight: Some(self.sight),
            sky_kind: Some(self.sky.kind),
            time: Some(self.sky.time),
            scenery: Some(self.sky.scenery),
            resettable: Some(self.resettable),
            respawn: None,
            wall_width: None,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let mut asked = None;
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Dungeon's name");
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(220.0))
                .labelled_by(label.id);
            let label = ui
                .label("Lowest level")
                .on_hover_text("The least you can be to go in");
            ui.add(egui::DragValue::new(&mut self.levels[0]).range(1..=MOST_LEVEL))
                .labelled_by(label.id);
            let [low, high] = &mut self.levels;
            *high = (*high).max(*low);
            let label = ui.label("Highest level");
            ui.add(egui::DragValue::new(high).range(*low..=MOST_LEVEL))
                .labelled_by(label.id);
            let label = ui
                .label("Players")
                .on_hover_text("The most characters in one copy of it");
            ui.add(egui::DragValue::new(&mut self.players).range(1..=MOST_PLAYERS))
                .labelled_by(label.id);
            let mut limited = self.sight.is_some();
            let limit = ui
                .checkbox(&mut limited, "Limit sight")
                .on_hover_text("How far you see in it, where that's less than your own setting");
            if limit.changed() {
                self.sight = limited.then_some(SIGHT_FT);
            }
            if let Some(ft) = &mut self.sight {
                let drag = egui::DragValue::new(ft).range(SIGHT_RANGE_FT).suffix(" ft");
                ui.add(drag).labelled_by(limit.id);
            }
            ui.checkbox(&mut self.resettable, "Copies can be reset")
                .on_hover_text(
                    "Players can clear their copy of it, for a fresh one the next time they go in",
                );
        });
        ui.horizontal_wrapped(|ui| {
            let sky = &mut self.sky;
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
            let ready = !self.name.trim().is_empty();
            let keep = if self.is_new() {
                "Add dungeon"
            } else {
                "Save settings"
            };
            if ui.add_enabled(ready, egui::Button::new(keep)).clicked() {
                asked = Some(Asked::Keep);
            }
            if ui.button("Cancel").clicked() {
                asked = Some(Asked::Cancel);
            }
            if self.is_new() {
                return;
            }
            if !self.removing {
                self.removing = ui.button("Remove…").clicked();
            } else if ui.button("Remove it and all that's in it").clicked() {
                asked = Some(Asked::Remove);
            }
        });
        asked
    }
}

/// A dungeon's levels and players in a few words.
fn about(row: &DungeonRow) -> String {
    let levels = match row.levels {
        [low, high] if low == high => format!("Level {low}"),
        [low, high] => format!("Levels {low} to {high}"),
    };
    match row.players {
        1 => format!("{levels} · for one"),
        n => format!("{levels} · for up to {n}"),
    }
}

impl PackageScreen {
    /// The dungeons it has, and the settings of the one they're open for. Gives the one to open in
    /// the editor, by id, when its tile's clicked.
    pub(super) fn dungeon_tiles(&mut self, ui: &mut egui::Ui, rows: &[DungeonRow]) -> Option<String> {
        if rows.is_empty() {
            return None;
        }
        let (mut open, mut settings) = (None, None);
        ui.label(theme::section("Dungeons"));
        let height = TILE_HEIGHT + if self.installed { 0.0 } else { 28.0 };
        parts::tiles(ui, rows, |ui, width, row| {
            let tile = Tile {
                title: row.name.clone(),
                line: about(row),
                ..Default::default()
            };
            let shown = tile.show(ui, egui::vec2(width, height), !self.installed, |ui| {
                if !self.installed && ui.button("Settings").clicked() {
                    settings = Some(DungeonForm::of(row));
                }
            });
            if shown.clicked() {
                open = Some(row.id.clone());
            }
        });
        if settings.is_some() {
            self.dungeon = settings;
            (self.adding, self.instanced) = (None, None);
            open = None;
        }
        if self.dungeon.as_ref().is_some_and(|d| !d.is_new()) {
            self.dungeon_form(ui);
        }
        ui.add_space(8.0);
        open
    }

    /// The fields to add a dungeon with, or change one.
    pub(super) fn dungeon_form(&mut self, ui: &mut egui::Ui) {
        let Some(form) = &mut self.dungeon else { return };
        let Some(asked) = form.ui(ui) else { return };
        let done = match (asked, &form.id) {
            (Asked::Cancel, _) => {
                self.dungeon = None;
                return;
            }
            (Asked::Keep, Some(id)) => change_dungeon(&self.folder, id, &form.change()).map(drop),
            (Asked::Remove, Some(id)) => remove_dungeon(&self.folder, id),
            (_, None) => new_dungeon(&self.folder, &form.name, &form.change()).map(drop),
        };
        self.checking.changed();
        self.stale = true;
        self.problem = done.err();
        if self.problem.is_none() {
            self.dungeon = None;
        }
    }
}
