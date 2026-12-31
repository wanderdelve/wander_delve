//! Making a character, as a series of screens: its origin, then its class, then how it looks, then
//! Create, which asks the server to make it: the server given with `--server`, or the app's own.
//! Its specialization is chosen in play. It has no name: a character is its class and level.

use std::sync::Arc;

use egui::{RichText, Vec2};
use serde_json::{Map, Value, json};
use wanderdelve_protocol::create::NewCharacter;

use crate::loading::Loading;
use crate::look::{BodyBase, CHOICES, COLORS, OTHER_EYE, PARTS, SLIDERS, color_of, set_other_eye};
use crate::net;
use crate::screen::{Nav, Screen};
use crate::screens::server::Joined;
use crate::solo::Host;
use crate::worlds::{ClassChoice, OriginChoice, WorldDetails};
use crate::{Shared, WorldView, theme};
use wanderdelve_render::Camera;
use wanderdelve_render::characters::cast::{Cast, Stance, Unit};
use wanderdelve_render::characters::figures::SharedFigures;
use wanderdelve_render::sky::Sky;

/// The character's picture, in points.
const PREVIEW: Vec2 = Vec2::new(360.0, 380.0);
/// The least the preview's height goes down to, and the room kept under it for its buttons.
const LEAST_PREVIEW: f32 = 160.0;
const UNDER_PREVIEW: f32 = 64.0;
/// How far a point dragged across the picture turns the character, in radians.
const TURN_PER_POINT: f64 = 0.01;
/// The way a character faces to look at the camera.
const FACING_YOU: f64 = std::f64::consts::PI;
/// The camera's field of view top to bottom, in degrees: narrow, as for a portrait.
const PREVIEW_FOV: f32 = 30.0;

/// A camera looking at a character `tall` feet tall standing at the middle of the world, from
/// far enough that all of it shows with a little room, in a picture `aspect` wide over high.
pub fn camera_on(tall: f32, aspect: f32) -> Camera {
    let shown = tall * 1.2;
    let away = shown / 2.0 / (PREVIEW_FOV / 2.0).to_radians().tan();
    Camera {
        at: glam::Vec3::new(0.0, tall / 2.0, -away),
        heading: 0.0,
        tilt: 0.0,
        fov: PREVIEW_FOV,
        aspect,
    }
}

/// What's been picked so far, carried from screen to screen.
#[derive(Debug, Clone)]
pub struct Draft {
    /// The world's id, where it's made.
    pub world_id: String,
    /// The world's name, to show where it's being made.
    pub world: String,
    /// Whose it is: your name in the world.
    pub player: String,
    pub details: Arc<WorldDetails>,
    pub origin: Option<OriginChoice>,
    pub class: Option<ClassChoice>,
    /// The server it's made on, or none to make it alone.
    pub joined: Option<Joined>,
}

impl Draft {
    /// A new character for `player` in your world `world_id`, called `world`, nothing picked yet,
    /// made alone.
    pub fn new(world_id: &str, world: &str, player: &str, details: Arc<WorldDetails>) -> Draft {
        Draft {
            world_id: world_id.into(),
            world: world.into(),
            player: player.trim().into(),
            details,
            origin: None,
            class: None,
            joined: None,
        }
    }
}

/// A big button for one of the things to pick from, with a line about it.
fn option_card(ui: &mut egui::Ui, name: &str, about: &str, picked: bool) -> egui::Response {
    let fill = if picked { theme::SELECTED } else { theme::PANEL };
    let stroke = egui::Stroke::new(1.0, if picked { theme::ACCENT } else { theme::RULE });
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(16, 12));
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width().min(720.0));
        ui.label(theme::strong(name).size(17.0));
        if !about.is_empty() {
            ui.label(theme::muted(about));
        }
    });
    let response = ui
        .interact(
            shown.response.rect,
            ui.scope_id().with(("option", name)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
    response
}

/// The step's place in the series, over its choices.
fn steps(ui: &mut egui::Ui, draft: &Draft, at: usize) {
    ui.horizontal(|ui| {
        for (i, step) in ["Origin", "Class", "Look"].iter().enumerate() {
            let text = RichText::new(format!("{}. {step}", i + 1));
            ui.label(if i == at {
                text.color(theme::ACCENT)
            } else {
                text.color(theme::MUTED)
            });
            if i < 2 {
                ui.label(theme::muted("›"));
            }
        }
        ui.label(theme::muted(format!("  in {}", draft.world)));
    });
    ui.add_space(8.0);
}

/// The first step: what the character is made as.
pub struct OriginStep {
    draft: Draft,
}

impl OriginStep {
    pub fn new(draft: Draft) -> OriginStep {
        OriginStep { draft }
    }
}

impl Screen for OriginStep {
    fn title(&self) -> &str {
        "New character"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        steps(ui, &self.draft, 0);
        let origins = self.draft.details.origins.clone();
        if origins.is_empty() {
            ui.label("This world offers no origins to make a character as.");
            return Nav::Stay;
        }
        let mut nav = Nav::Stay;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for origin in &origins {
                let names: Vec<&str> = origin
                    .classes
                    .iter()
                    .filter_map(|id| {
                        self.draft
                            .details
                            .classes
                            .iter()
                            .find(|class| &class.id == id)
                            .map(|class| class.name.as_str())
                    })
                    .collect();
                let about = format!(
                    "{} Classes: {}.",
                    origin.description,
                    if names.is_empty() {
                        "none".to_owned()
                    } else {
                        names.join(", ")
                    }
                );
                let picked = self.draft.origin.as_ref().map(|o| &o.id) == Some(&origin.id);
                if option_card(ui, &origin.name, about.trim(), picked).clicked() {
                    self.draft.origin = Some(origin.clone());
                    self.draft.class = None;
                    nav = Nav::open(ClassStep::new(self.draft.clone()));
                }
            }
        });
        nav
    }
}

/// The second step: the character's class.
pub struct ClassStep {
    draft: Draft,
}

impl ClassStep {
    pub fn new(draft: Draft) -> ClassStep {
        ClassStep { draft }
    }
}

impl Screen for ClassStep {
    fn title(&self) -> &str {
        "New character"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        steps(ui, &self.draft, 1);
        let Some(origin) = self.draft.origin.clone() else {
            return Nav::Back;
        };
        let classes: Vec<ClassChoice> = self
            .draft
            .details
            .classes
            .iter()
            .filter(|class| origin.classes.contains(&class.id))
            .cloned()
            .collect();
        if classes.is_empty() {
            ui.label(format!("{} can't take any of this world's classes.", origin.name));
            return Nav::Stay;
        }
        let mut nav = Nav::Stay;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for class in &classes {
                let picked = self.draft.class.as_ref().map(|c| &c.id) == Some(&class.id);
                if option_card(ui, &class.name, &class.description, picked).clicked() {
                    self.draft.class = Some(class.clone());
                    nav = Nav::open(LookStep::new(self.draft.clone()));
                }
            }
        });
        nav
    }
}

/// The last step: the character's body and look, then Create.
pub struct LookStep {
    draft: Draft,
    base: BodyBase,
    look: Map<String, Value>,
    rng: fastrand::Rng,
    /// Asking the server to make it.
    creating: Option<Loading<Result<i64, String>>>,
    /// Why it wasn't made.
    problem: Option<String>,
    /// The character as drawn, standing.
    cast: Cast,
    figures: SharedFigures,
    /// Which way it faces, in radians, turned by dragging it.
    yaw: f64,
    /// Whether the picture of it has been asked for, so the window's picture is its own.
    asked: bool,
}

impl LookStep {
    pub fn new(draft: Draft) -> LookStep {
        let base = BodyBase::of(
            &draft
                .origin
                .as_ref()
                .map(|origin| origin.look.clone())
                .unwrap_or_default(),
        );
        let mut rng = fastrand::Rng::new();
        let look = base.random(&mut rng);
        LookStep {
            draft,
            base,
            look,
            rng,
            creating: None,
            problem: None,
            cast: Cast::default(),
            figures: SharedFigures::default(),
            yaw: FACING_YOU,
            asked: false,
        }
    }

    /// Asks the server to make the character: the one given, or the app's own, started for it.
    fn create(&mut self, ctx: &egui::Context, shared: &Shared) {
        let (Some(origin), Some(class)) = (&self.draft.origin, &self.draft.class) else {
            return;
        };
        let new = NewCharacter {
            player: self.draft.player.clone(),
            origin: origin.id.clone(),
            class: class.id.clone(),
            look: self.look.clone(),
        };
        let joined = self.draft.joined.clone();
        let pins = shared.pins.clone();
        let files = shared.worlds.files(&self.draft.world_id);
        self.problem = None;
        self.creating = Some(Loading::start(ctx, move || match joined {
            Some(joined) => net::create(&joined.addr, &pins, &new, joined.logs_in.as_ref()),
            None => {
                let (world, saves) = files.ok_or("this world can't be played alone")?;
                Host::start(&world, &saves)?.create(new)
            }
        }));
    }

    /// The character as the renderer draws it, standing on nothing under the sky, turned by
    /// dragging it. The window draws it after this frame, so it shows from the next.
    fn preview(&mut self, ui: &mut egui::Ui, shared: &mut Shared, size: Vec2) {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::drag());
        let response = response.on_hover_cursor(egui::CursorIcon::Grab);
        self.yaw += f64::from(response.drag_delta().x) * TURN_PER_POINT;
        ui.painter().rect_filled(rect, 8.0, theme::PANEL);
        if self.asked
            && let Some(id) = shared.view_texture
        {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, egui::Color32::WHITE);
        }

        let dt = f64::from(ui.input(|i| i.stable_dt)).min(0.1);
        let pool = crate::packages::pool(&crate::packages::folder(&shared.folders.packages()));
        let kit = crate::packages::kit(&pool);
        let look = Value::Object(self.look.clone());
        let unit = Unit {
            id: 0,
            look: &look,
            npc: false,
            variants: 0,
            at: [0.0; 3],
            yaw: self.yaw,
            stance: Stance::default(),
            act: None,
            hidden: false,
            stealthed: false,
            size: 0.0,
        };
        *self.figures.lock().expect("the figures' lock") = self.cast.frame(&kit, &[unit], dt);

        let scale = ui.ctx().pixels_per_point();
        let size = ((rect.width() * scale) as u32, (rect.height() * scale) as u32);
        let tall = self.look.get("height").and_then(Value::as_f64).unwrap_or(6.0) as f32;
        shared.view = Some(WorldView {
            size,
            camera: camera_on(tall, rect.width() / rect.height()),
            sky: Sky::day(),
            fogged: true,
            sight_ft: None,
            backdrop: None,
            behind: false,
            within: Default::default(),
            air: Default::default(),
            ground: None,
            figures: Some(self.figures.clone()),
            marks: Vec::new(),
            left_out: Vec::new(),
            particles: None,
            shapes: None,
        });
        self.asked = true;
        // Often enough for it to breathe as it stands.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    /// The look as it stands, inside its body's rules.
    pub fn look(&self) -> &Map<String, Value> {
        &self.look
    }

    fn controls(&mut self, ui: &mut egui::Ui, phone: bool) {
        // Big enough for a finger on a phone.
        let swatch_px = if phone { 34.0 } else { 24.0 };
        let body = self
            .draft
            .origin
            .as_ref()
            .map_or("humanoid", |origin| origin.body.as_str())
            .to_owned();
        ui.label(theme::section("Body"));
        ui.horizontal(|ui| {
            ui.add(egui::Button::selectable(true, readable(&body)));
        });

        ui.add_space(8.0);
        ui.label(theme::section("Shape"));
        egui::Grid::new("sliders")
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                for (key, label) in SLIDERS {
                    let Some((low, high)) = self.base.slider(key) else {
                        continue;
                    };
                    let name = ui.label(theme::muted(label));
                    let mut value = self.look.get(key).and_then(Value::as_f64).unwrap_or(low);
                    let mut slider = egui::Slider::new(&mut value, low..=high)
                        .step_by(0.01)
                        .fixed_decimals(2);
                    if key == "height" {
                        slider = slider.suffix(" ft");
                    }
                    if ui.add(slider).labelled_by(name.id).changed() {
                        self.look.insert(key.into(), json!(value));
                    }
                    ui.end_row();
                }
            });

        ui.add_space(8.0);
        ui.label(theme::section("Features"));
        egui::Grid::new("choices")
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                let choices = CHOICES
                    .iter()
                    .filter_map(|(key, label, all)| Some((*key, *label, self.base.choice(key, all)?)))
                    .chain(
                        PARTS
                            .iter()
                            .filter_map(|(key, label)| Some((*key, *label, self.base.part(key)?))),
                    )
                    .map(|(key, label, options)| {
                        (
                            key,
                            label,
                            options.into_iter().map(str::to_owned).collect::<Vec<_>>(),
                        )
                    })
                    .collect::<Vec<_>>();
                for (key, label, options) in choices {
                    let name = ui.label(theme::muted(label));
                    let mut current = self
                        .look
                        .get(key)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let before = current.clone();
                    let options = options.into_iter().map(|option| {
                        let text = readable(&option);
                        (option, text)
                    });
                    theme::choice(ui, name.id, &mut current, options);
                    if current != before {
                        self.look.insert(key.into(), json!(current));
                    }
                    ui.end_row();
                }
            });

        ui.add_space(8.0);
        ui.label(theme::section("Colors"));
        for (part, label, palette) in COLORS {
            let Some(swatches) = self.base.palette(part, palette) else {
                continue;
            };
            let swatches: Vec<String> = swatches.into_iter().map(str::to_owned).collect();
            ui.label(theme::muted(label));
            let current = self.look["colors"][part].as_str().unwrap_or_default().to_owned();
            for row in swatches.chunks(10) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for swatch in row {
                        if swatch_button(ui, swatch, swatch_px, swatch.eq_ignore_ascii_case(&current))
                            .on_hover_text(format!("{label} {swatch}"))
                            .clicked()
                            && let Some(colors) = self.look.get_mut("colors").and_then(Value::as_object_mut)
                        {
                            colors.insert(part.into(), json!(swatch));
                            // An other eye the same as the first is no other eye.
                            if colors.get(OTHER_EYE) == colors.get("eyes") {
                                colors.remove(OTHER_EYE);
                            }
                        }
                    }
                });
            }
            if part == "eyes" {
                self.other_eye(ui, &swatches, swatch_px);
            }
        }
    }

    /// The other eye's swatches: the first eye's color until another's picked, for heterochromia.
    /// Picking the first eye's color matches them again.
    fn other_eye(&mut self, ui: &mut egui::Ui, swatches: &[String], swatch_px: f32) {
        ui.label(theme::muted("Other eye"));
        let colors = &self.look["colors"];
        let current = colors[OTHER_EYE]
            .as_str()
            .or(colors["eyes"].as_str())
            .unwrap_or_default()
            .to_owned();
        for row in swatches.chunks(10) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for swatch in row {
                    if swatch_button(ui, swatch, swatch_px, swatch.eq_ignore_ascii_case(&current))
                        .on_hover_text(format!("Other eye {swatch}"))
                        .clicked()
                        && let Some(colors) = self.look.get_mut("colors").and_then(Value::as_object_mut)
                    {
                        set_other_eye(colors, swatch);
                    }
                }
            });
        }
    }
}

impl Screen for LookStep {
    fn title(&self) -> &str {
        "New character"
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if let Some(made) = self.creating.as_ref().and_then(Loading::take) {
            self.creating = None;
            match made {
                // Back past the steps, to Play, which lists it.
                Ok(_) => return Nav::BackBy(3),
                Err(why) => self.problem = Some(why),
            }
        }
        steps(ui, &self.draft, 2);
        let summary = match (&self.draft.origin, &self.draft.class) {
            (Some(origin), Some(class)) => format!("{} {}", origin.name, class.name),
            _ => return Nav::Back,
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let wide = if shared.phone { 300.0 } else { PREVIEW.x };
                ui.set_width(wide);
                ui.label(theme::heading(&summary, if shared.phone { 20.0 } else { 26.0 }));
                ui.add_space(if shared.phone { 0.0 } else { 8.0 });
                // On a short screen, as a phone's, it's shorter, so the buttons under it show.
                let room = ui.available_height() - UNDER_PREVIEW;
                self.preview(
                    ui,
                    shared,
                    Vec2::new(wide, PREVIEW.y.min(room).max(LEAST_PREVIEW)),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Randomize").clicked() {
                        self.look = self.base.random(&mut self.rng);
                    }
                    if self.creating.is_some() {
                        ui.spinner();
                    } else if self.draft.player.is_empty() {
                        theme::primary_button(ui, "Create", false)
                            .on_disabled_hover_text("Set your name in Play first.");
                    } else if theme::primary_button(ui, "Create", true).clicked() {
                        self.create(ui.ctx(), shared);
                    }
                });
                if let Some(problem) = &self.problem {
                    ui.label(theme::muted(format!("It wasn't made: {problem}.")));
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical(|ui| self.controls(ui, shared.phone));
                });
        });
        self.look = self.base.within(&self.look);
        Nav::Stay
    }
}

/// A color swatch to click, outlined when it's the one picked.
fn swatch_button(ui: &mut egui::Ui, hex: &str, px: f32, picked: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(px), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, color_of(hex));
    let stroke = if picked {
        egui::Stroke::new(2.0, theme::ACCENT)
    } else if response.hovered() {
        egui::Stroke::new(1.0, theme::TEXT)
    } else {
        egui::Stroke::new(1.0, theme::RULE)
    };
    painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Outside);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, hex));
    response
}

/// An id or option as people read it: `faceLength` stays, `stock-gameplay:human` reads `Human`, `topknot`
/// reads `Topknot`.
fn readable(id: &str) -> String {
    let last = id.rsplit(['/', ':']).next().unwrap_or(id);
    let mut chars = last.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
