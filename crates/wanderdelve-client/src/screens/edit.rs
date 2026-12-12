//! The editor's screen: a Land's terrain in 3D, flown over, with undo, redo and saving, and
//! play-testing it in the app. Leaving with changes not saved asks first.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers, PointerButton};
use std::sync::Arc;

use wanderdelve_render::sky::Sky;

use crate::editor::fly::{Fly, Moving};
use crate::editor::tiles::Tiles;
use crate::loading::Loading;
use crate::screen::{Nav, Screen};
use crate::screens::playing::{PlayingScreen, Starter};
use crate::solo::Host;
use crate::{Shared, WorldView, theme};
use wanderdelve_edit::Editing;
use wanderdelve_world::World;

/// What the view tells you of flying it.
pub const HINT: &str =
    "Drag with the right button to look  ·  W A S D to fly  ·  Q down, E up  ·  scroll to go nearer";

/// The editor's screen.
pub struct EditScreen {
    title: String,
    /// The package's folder and which Land, till it's asked for.
    to_open: Option<(PathBuf, Option<String>)>,
    opening: Option<Loading<Result<Editing, String>>>,
    editing: Option<Editing>,
    /// The Land's terrain as the view draws it, the same each frame so it's read once.
    tiles: Option<Arc<Tiles>>,
    fly: Option<Fly>,
    /// Why it couldn't open the Land, or save it.
    problem: Option<String>,
    /// Asking whether to leave with changes not saved.
    leaving: bool,
}

impl EditScreen {
    /// Opens Land `land` of the package in source folder `folder`, or its only Land, off the
    /// window's thread once it shows.
    pub fn open(folder: &Path, land: Option<String>) -> EditScreen {
        EditScreen {
            title: format!("Edit {}", folder.display()),
            to_open: Some((folder.to_path_buf(), land)),
            opening: None,
            editing: None,
            tiles: None,
            fly: None,
            problem: None,
            leaving: false,
        }
    }

    /// The editor on a Land already open.
    pub fn of(editing: Editing) -> EditScreen {
        let mut screen = EditScreen {
            title: String::new(),
            to_open: None,
            opening: Some(Loading::done(Ok(editing))),
            editing: None,
            tiles: None,
            fly: None,
            problem: None,
            leaving: false,
        };
        screen.opened_with(None);
        screen
    }

    /// Takes the Land once it's open.
    fn opened(&mut self, ctx: &egui::Context) {
        self.opened_with(Some(ctx));
    }

    /// Starts opening the Land, with `ctx` to wake the window when it's done, or takes it once
    /// it's open.
    fn opened_with(&mut self, ctx: Option<&egui::Context>) {
        if let (Some(ctx), Some((folder, land))) = (ctx, self.to_open.take()) {
            self.opening = Some(Loading::start(ctx, move || {
                Editing::open(&folder, land.as_deref())
            }));
        }
        let Some(done) = self.opening.as_ref().and_then(Loading::take) else {
            return;
        };
        self.opening = None;
        match done {
            Ok(editing) => {
                self.title = format!("Edit {} · {}", editing.slug(), editing.land());
                let terrain = editing.terrain();
                let bounds = terrain.bounds().unwrap_or([0.0; 4]);
                let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
                self.fly = Some(Fly::over(bounds, terrain.height_at(middle.0, middle.1)));
                self.tiles = Some(Arc::new(Tiles::of(terrain.clone())));
                self.editing = Some(editing);
            }
            Err(e) => self.problem = Some(e),
        }
    }

    fn save(&mut self) {
        if let Some(editing) = &mut self.editing {
            self.problem = editing.save().err();
        }
    }

    /// The row over the view: Back, Undo, Redo, Save, and what's not saved.
    fn bar(&mut self, ui: &mut egui::Ui, packages: &Path) -> Nav {
        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            let changed = self.editing.as_ref().is_some_and(Editing::changed);
            if ui.button("‹ Back").clicked() {
                if changed {
                    self.leaving = true;
                } else {
                    nav = Nav::Back;
                }
            }
            ui.add_space(12.0);
            ui.label(theme::heading(&self.title, 22.0));
            ui.add_space(24.0);
            let Some(editing) = &mut self.editing else {
                return;
            };
            if ui
                .add_enabled(editing.can_undo(), egui::Button::new("Undo (Ctrl+Z)"))
                .clicked()
            {
                editing.undo();
            }
            if ui
                .add_enabled(editing.can_redo(), egui::Button::new("Redo (Ctrl+Shift+Z)"))
                .clicked()
            {
                editing.redo();
            }
            if ui
                .add_enabled(changed, egui::Button::new("Save (Ctrl+S)"))
                .clicked()
            {
                self.save();
            }
            ui.label(if changed { "Not saved" } else { "Saved" });
            ui.add_space(24.0);
            let label = if changed {
                "Save and play-test"
            } else {
                "Play-test"
            };
            if ui.button(label).clicked() {
                nav = self.play_test(packages);
            }
        });
        nav
    }

    /// Saves the Land, then plays it in the app among the packages in `packages`, standing under
    /// the camera.
    fn play_test(&mut self, packages: &Path) -> Nav {
        self.save();
        let (Some(editing), Some(fly), None) = (&self.editing, &self.fly, &self.problem) else {
            return Nav::Stay;
        };
        let folder = editing.folder().to_path_buf();
        let land = editing.land().to_string();
        let (x, z) = (f64::from(fly.at.x), f64::from(fly.at.z));
        let y = editing.terrain().height_at(x, z).unwrap_or(0.0);
        let packages = packages.to_path_buf();
        let start: Starter = Box::new(move || {
            let world =
                World::open_among(&folder, &packages).map_err(|e| format!("couldn't read the Land: {e}"))?;
            Host::play_test(world, &land, [x, y, z])
        });
        Nav::open(PlayingScreen::hosted(&self.title, Host::tester(), start))
    }

    /// The keys the bar's buttons name.
    fn keys(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let (redo, undo, save) = ui.input_mut(|i| {
            (
                i.consume_key(shift, Key::Z),
                i.consume_key(Modifiers::COMMAND, Key::Z),
                i.consume_key(Modifiers::COMMAND, Key::S),
            )
        });
        if let Some(editing) = &mut self.editing {
            if redo {
                editing.redo();
            } else if undo {
                editing.undo();
            }
        }
        if save {
            self.save();
        }
    }

    /// The terrain in 3D, flown over, filling what's left of the screen.
    fn view(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let (Some(editing), Some(fly)) = (&self.editing, &mut self.fly) else {
            return;
        };
        ui.label(theme::muted(HINT));
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let terrain = editing.terrain().clone();
        let below = |fly: &Fly| {
            terrain
                .height_at(f64::from(fly.at.x), f64::from(fly.at.z))
                .map(|h| h as f32)
        };
        if response.dragged_by(PointerButton::Secondary) {
            let d = response.drag_delta();
            fly.turn(d.x, d.y);
        }
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if !ui.ctx().egui_wants_keyboard_input() {
            let moving = ui.input(|i| {
                let axis = |plus: &[Key], minus: &[Key]| {
                    let down = |keys: &[Key]| keys.iter().any(|&k| i.key_down(k));
                    f32::from(u8::from(down(plus))) - f32::from(u8::from(down(minus)))
                };
                Moving {
                    forward: axis(&[Key::W, Key::ArrowUp], &[Key::S, Key::ArrowDown]),
                    right: axis(&[Key::D, Key::ArrowRight], &[Key::A, Key::ArrowLeft]),
                    up: axis(&[Key::E], &[Key::Q]),
                }
            });
            if moving != Moving::default() {
                let ground = below(fly);
                fly.fly(moving, dt, ground);
                ui.ctx().request_repaint();
            }
        }
        if response.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0.0 {
                let ground = below(fly);
                fly.scroll(wheel, ground);
            }
        }

        ui.painter().rect_filled(rect, 0.0, theme::PANEL);
        if let Some(id) = shared.view_texture {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, egui::Color32::WHITE);
        }
        let scale = ui.ctx().pixels_per_point();
        shared.view = Some(WorldView {
            size: ((rect.width() * scale) as u32, (rect.height() * scale) as u32),
            camera: fly.camera(rect.width() / rect.height().max(1.0)),
            sky: Sky::day(),
            ground: self
                .tiles
                .clone()
                .map(|t| t as wanderdelve_render::ground::loader::Shared),
            particles: None,
            shapes: None,
            figures: None,
        });
    }

    /// Asks whether to leave with changes not saved.
    fn ask_to_leave(&mut self, ui: &mut egui::Ui) -> Nav {
        let mut nav = Nav::Stay;
        egui::Window::new("Leave without saving?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.label("This Land has changes that aren't saved.");
                ui.horizontal(|ui| {
                    if ui.button("Save and leave").clicked() {
                        self.save();
                        if self.problem.is_none() {
                            nav = Nav::Back;
                        }
                        self.leaving = false;
                    }
                    if ui.button("Leave without saving").clicked() {
                        nav = Nav::Back;
                    }
                    if ui.button("Stay").clicked() {
                        self.leaving = false;
                    }
                });
            });
        nav
    }
}

impl Screen for EditScreen {
    fn title(&self) -> &str {
        &self.title
    }

    fn has_header(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        self.opened(ui.ctx());
        // Escape is Back, which asks first when there are changes not saved.
        let escaped = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut nav = self.bar(ui, &shared.folders.packages());
        if escaped {
            if self.editing.as_ref().is_some_and(Editing::changed) {
                self.leaving = true;
            } else {
                nav = Nav::Back;
            }
        }
        if let Some(problem) = &self.problem {
            ui.label(theme::muted(problem.as_str()));
        }
        if self.opening.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Opening the Land…");
            });
        }
        self.keys(ui);
        self.view(ui, shared);
        if self.leaving {
            let asked = self.ask_to_leave(ui);
            if !matches!(asked, Nav::Stay) {
                nav = asked;
            }
        }
        nav
    }
}
