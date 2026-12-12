//! The editor's screen: a Land's terrain in 3D, flown over and shaped with the ground brushes,
//! with ground too steep to walk shown red, undo, redo and saving, and play-testing it in the app.
//! Leaving with changes not saved asks first.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers, PointerButton};
use std::sync::{Arc, Mutex};

use glam::Vec3;
use wanderdelve_render::shapes::{Shape, SharedShapes, area, disc};
use wanderdelve_render::sky::Sky;

use crate::editor::brush::{Brush, Tool, radii};
use crate::editor::fly::{Fly, Moving};
use crate::editor::pick::ground_hit;
use crate::editor::steep;
use crate::editor::tiles::Tiles;
use crate::loading::Loading;
use crate::screen::{Nav, Screen};
use crate::screens::playing::{PlayingScreen, Starter};
use crate::solo::Host;
use crate::{Shared, WorldView, theme};
use wanderdelve_edit::Editing;
use wanderdelve_edit::water::Kind;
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
    brush: Brush,
    /// A brush stroke is being made, the left button held since it started.
    stroking: bool,
    /// How wide the ground the screen shows is where the brush is, feet, for the brush's sizes.
    across: f64,
    show_steep: bool,
    /// Whether the view's fogged as in play: clearer without, for shaping far ground.
    fogged: bool,
    /// The overlay over steep ground, where it was made round and the terrain's edits it shows,
    /// and when it was made.
    steep: Option<Steep>,
    /// What's drawn over the ground: the brush and the overlay.
    shapes: SharedShapes,
    /// The ground under the cursor last frame, x, y and z in feet, and any water's level there.
    under: Option<[f64; 3]>,
    under_water: Option<f64>,
}

/// What a kind of water's called.
fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Lake => "Lake",
        Kind::Pond => "Pond",
        Kind::Swamp => "Swamp",
    }
}

/// The overlay over ground too steep to walk, as last made.
struct Steep {
    shape: Option<Shape>,
    around: [f64; 2],
    edits: u64,
    made: f64,
}

/// How wide the brush's ring is on the screen, points.
const RING_PX: f32 = 3.0;

/// How often the overlay's made again while the ground's changing, seconds.
const STEEP_EVERY_S: f64 = 0.25;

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
            brush: Brush::default(),
            stroking: false,
            across: 1500.0,
            show_steep: true,
            fogged: false,
            steep: None,
            shapes: Arc::new(Mutex::new(Vec::new())),
            under: None,
            under_water: None,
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
            brush: Brush::default(),
            stroking: false,
            across: 1500.0,
            show_steep: true,
            fogged: false,
            steep: None,
            shapes: Arc::new(Mutex::new(Vec::new())),
            under: None,
            under_water: None,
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

    /// The row of ground tools: which brush, its size and strength, and the steepness overlay.
    fn tools(&mut self, ui: &mut egui::Ui) {
        if self.editing.is_none() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for tool in Tool::ALL {
                let chosen = ui
                    .selectable_label(self.brush.tool == tool, tool.name())
                    .on_hover_text(tool.tip());
                if chosen.clicked() {
                    self.brush.pick(tool);
                }
            }
            ui.add_space(16.0);
            let (least, most) = radii(self.across);
            ui.add(
                egui::Slider::new(&mut self.brush.radius, least..=most)
                    .logarithmic(true)
                    .clamping(egui::SliderClamping::Never)
                    .fixed_decimals(0)
                    .text("Size (ft)"),
            );
            if self.brush.tool == Tool::Fill {
                let mut level = self.brush.level.unwrap_or_default();
                let changed = ui
                    .add(
                        egui::DragValue::new(&mut level)
                            .speed(0.5)
                            .suffix(" ft")
                            .prefix("Level "),
                    )
                    .changed();
                if changed {
                    self.brush.level = Some(level);
                }
                egui::ComboBox::from_label("Kind")
                    .selected_text(kind_name(self.brush.kind))
                    .show_ui(ui, |ui| {
                        for kind in [Kind::Lake, Kind::Pond, Kind::Swamp] {
                            ui.selectable_value(&mut self.brush.kind, kind, kind_name(kind));
                        }
                    });
            } else {
                ui.add(egui::Slider::new(&mut self.brush.strength, 0.05..=1.0).text("Strength"));
            }
            ui.checkbox(&mut self.show_steep, "Show ground too steep to walk");
            ui.checkbox(&mut self.fogged, "Fog as in play");
        });
        let tip = match self.brush.ramp_from {
            Some(_) => "Click where the ramp ends",
            None => self.brush.tool.tip(),
        };
        ui.horizontal(|ui| {
            ui.label(theme::muted(tip));
            if let Some([_, ground, _]) = self.under {
                ui.add_space(16.0);
                let water = self
                    .under_water
                    .map(|w| format!(" · water {w:.1} ft"))
                    .unwrap_or_default();
                ui.label(theme::muted(format!("Ground here {ground:.1} ft{water}")));
            }
        });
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
        let height = |x: f32, z: f32| terrain.height_at(f64::from(x), f64::from(z)).map(|h| h as f32);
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

        let aspect = rect.width() / rect.height().max(1.0);
        let camera = fly.camera(aspect);
        let pick = |p: egui::Pos2| {
            let x = (p.x - rect.left()) / rect.width() * 2.0 - 1.0;
            let y = 1.0 - (p.y - rect.top()) / rect.height() * 2.0;
            ground_hit(camera.at, camera.ray(x, y), height)
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let over = response.hovered() || self.stroking;
        let cursor = pointer.filter(|_| over).and_then(pick);
        let middle = pick(rect.center());
        if let Some(seen) = cursor.or(middle) {
            let far = f64::from(seen.distance(camera.at));
            let half = f64::from((camera.fov / 2.0).to_radians().tan() * aspect);
            self.across = 2.0 * far * half;
        }
        let feet = |p: Vec3| [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
        self.under = cursor.map(feet);
        self.under_water = cursor.and_then(|p| terrain.water_at(f64::from(p.x), f64::from(p.z)));
        // Water's level starts 10 ft over the ground in the middle of the view.
        if self.brush.level.is_none()
            && let Some(seen) = middle
        {
            self.brush.level = Some((f64::from(seen.y) + 10.0).round());
        }
        let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        let editing = self.editing.as_mut().expect("open");
        if pressed
            && response.hovered()
            && let Some(at) = cursor
        {
            if self.brush.tool.clicks() {
                if let Some(op) = self.brush.click(feet(at)) {
                    self.problem = editing.apply(&op).err();
                    editing.end_stroke();
                }
            } else {
                self.brush.start(feet(at));
                self.stroking = true;
            }
        }
        if self.stroking {
            if down {
                if let Some(op) = cursor.and_then(|at| self.brush.dab(feet(at), f64::from(dt))) {
                    self.problem = editing.apply(&op).err();
                }
                ui.ctx().request_repaint();
            } else {
                self.stroking = false;
                editing.end_stroke();
            }
        }

        // Rings RING_PX points wide on the screen, whatever their size.
        let ft_per_point = self.across as f32 / rect.width().max(1.0);
        // What's laid on the ground is lifted about a point's worth of feet at its distance, to
        // stay over far ground the renderer draws coarser.
        let half_fov = (camera.fov / 2.0).to_radians().tan();
        let lift = |at: Vec3| at.distance(camera.at) * half_fov * 2.0 / rect.height().max(1.0);
        let mut shapes = Vec::new();
        if self.show_steep {
            let look = middle.unwrap_or(camera.at);
            let around = [f64::from(look.x), f64::from(look.z)];
            let now = ui.input(|i| i.time);
            let edits = terrain.edits();
            let stale = self.steep.as_ref().is_none_or(|s| {
                let moved = (s.around[0] - around[0]).hypot(s.around[1] - around[1]) > steep::REACH_FT / 4.0;
                moved || (s.edits != edits && (!self.stroking || now - s.made > STEEP_EVERY_S))
            });
            if stale {
                self.steep = Some(Steep {
                    shape: steep::overlay(&terrain, around[0], around[1]),
                    around,
                    edits,
                    made: now,
                });
            }
            if let Some(mut shape) = self.steep.as_ref().and_then(|s| s.shape.clone()) {
                shape.look.model[3][1] += lift(look);
                shapes.push(shape);
            }
        }
        let ring = |center: Vec3, radius: f32, color: [f32; 3]| {
            let inner = (1.0 - RING_PX * ft_per_point / radius).clamp(0.5, 0.98);
            let mesh = disc(radius, inner, 0.0, std::f32::consts::TAU, center, 0.0, &height);
            area(Arc::new(mesh), center + Vec3::Y * lift(center), 0.0, color, 0.85)
        };
        if let Some(at) = cursor {
            // Water fills from a point, so its tools mark the point, not a brush's size.
            let water = matches!(self.brush.tool, Tool::Fill | Tool::Drain);
            shapes.push(match water {
                true => ring(at, ft_per_point * 10.0, [0.4, 0.75, 1.0]),
                false => ring(at, self.brush.radius as f32, [1.0, 1.0, 1.0]),
            });
        }
        if let Some([x, y, z]) = self.brush.ramp_from {
            let r = (self.brush.radius / 2.0) as f32;
            shapes.push(ring(Vec3::new(x as f32, y as f32, z as f32), r, [1.0, 0.85, 0.2]));
        }
        *self.shapes.lock().expect("the editor's shapes") = shapes;

        ui.painter().rect_filled(rect, 0.0, theme::PANEL);
        if let Some(id) = shared.view_texture {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, egui::Color32::WHITE);
        }
        let scale = ui.ctx().pixels_per_point();
        shared.view = Some(WorldView {
            size: ((rect.width() * scale) as u32, (rect.height() * scale) as u32),
            camera,
            sky: Sky::day(),
            fogged: self.fogged,
            ground: self
                .tiles
                .clone()
                .map(|t| t as wanderdelve_render::ground::loader::Shared),
            particles: None,
            shapes: Some(self.shapes.clone()),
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
        self.tools(ui);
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
