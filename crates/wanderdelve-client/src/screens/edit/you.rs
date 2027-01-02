//! You in the Land you're editing, a builder with a body (`editor::builder`): the keys and drags
//! that move you and turn the view, and your body in it. Whatever tool's chosen goes on working.

use egui::{Key, PointerButton};
use wanderdelve_render::characters::cast::{Cast, Kit, Stance, Unit};
use wanderdelve_render::characters::figures::SharedFigures;

use super::EditScreen;
use super::grabs::Press;
use crate::camera_rig::Drag;
use crate::editor::brush::Tool;
use crate::editor::builder::{BODY_FT, Builder, Go, Keys};
use crate::editor::footing::Footing;
use crate::loading::Loading;

/// What the view tells you of getting about it.
pub const HINT: &str = "W S go  ·  A D turn  ·  Q E sidestep  ·  Space up, F down  ·  twice and hold: faster, and up or down through things  ·  drag looks, right drag turns  ·  scroll zooms";
/// And in the rock.
pub const ROCK_HINT: &str = "In the rock, caves show as outlines  ·  go anywhere with W S, Q E, Space and F  ·  come out over the ground or into a cave";

/// Wheel points to zoom by, a point turned, as in play.
const ZOOM_PER_POINT: f64 = 4.0;
/// How high you can fly, as a share of how far across the Land is, and at least, feet: enough to
/// see all of it.
const CEILING_SHARE: f64 = 1.5;
const CEILING_FT: f64 = 4000.0;

/// You, and the ground round you.
pub(super) struct You {
    pub builder: Builder,
    pub(super) footing: Footing,
}

/// Your body as it's drawn: what bodies are made of, once that's read, and its figure.
#[derive(Default)]
pub(super) struct Body {
    kit: Option<Loading<std::sync::Arc<Kit>>>,
    read: Option<std::sync::Arc<Kit>>,
    cast: Cast,
    pub figures: SharedFigures,
}

/// The keys that move you, as they're held. The Pick tool's up and down arrows raise and lower
/// what's picked.
fn keys_held(i: &egui::InputState, picking: bool) -> Keys {
    // Ctrl+S saves, and doesn't back away.
    if i.modifiers.command {
        return Keys::default();
    }
    let down = |keys: &[Key]| keys.iter().any(|&k| i.key_down(k));
    Keys {
        going: [
            down(&[Key::W]) || !picking && down(&[Key::ArrowUp]),
            down(&[Key::S]) || !picking && down(&[Key::ArrowDown]),
            down(&[Key::Q]),
            down(&[Key::E]),
            down(&[Key::Space]),
            down(&[Key::F]),
        ],
        turn_left: down(&[Key::A, Key::ArrowLeft]),
        turn_right: down(&[Key::D, Key::ArrowRight]),
    }
}

/// The moving keys pressed since the last frame, in order.
fn keys_pressed(i: &egui::InputState, picking: bool) -> Vec<Go> {
    let go = |e: &egui::Event| match e {
        egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if !modifiers.command => match key {
            Key::W => Some(Go::Ahead),
            Key::S => Some(Go::Back),
            Key::ArrowUp if !picking => Some(Go::Ahead),
            Key::ArrowDown if !picking => Some(Go::Back),
            Key::Q => Some(Go::Left),
            Key::E => Some(Go::Right),
            Key::Space => Some(Go::Up),
            Key::F => Some(Go::Down),
            _ => None,
        },
        _ => None,
    };
    i.events.iter().filter_map(go).collect()
}

impl EditScreen {
    /// Where you are, x, y and z in feet: your eyes, or the view's camera before you've a body.
    pub(super) fn here(&self) -> Option<[f64; 3]> {
        let fly = self.fly.as_ref()?;
        // A camera just put somewhere hasn't been gone to yet.
        let you = self.you.as_ref().filter(|y| y.builder.is_by(fly));
        Some(match you {
            Some(you) => you.builder.eyes(),
            None => fly.at.to_array().map(f64::from),
        })
    }

    /// Where you stand, while you're on the ground, a floor or a slab.
    pub(super) fn standing(&self) -> Option<[f64; 3]> {
        let you = self.you.as_ref().filter(|y| !y.builder.flying)?;
        Some(you.builder.walker.at)
    }

    /// Moves you on `dt` seconds by the keys held and the view's drags, the camera with you.
    pub(super) fn move_you(&mut self, ui: &egui::Ui, view: &egui::Response, dt: f64) {
        let (Some(editing), Some(fly)) = (&mut self.editing, &mut self.fly) else {
            return;
        };
        let objects = editing.objects().ok();
        let terrain = editing.terrain().clone();
        if self
            .you
            .as_ref()
            .is_none_or(|you| !you.footing.is_of(&terrain, objects.as_ref()))
        {
            let mut footing = Footing::new(terrain.clone(), objects, editing.slug());
            let builder = match self.you.take() {
                Some(you) => you.builder,
                None => {
                    footing.look_round(f64::from(fly.at.x), f64::from(fly.at.z));
                    Builder::at(fly, &footing)
                }
            };
            self.you = Some(You { builder, footing });
        }
        let You { builder, footing } = self.you.as_mut().expect("you're there");
        let at = match builder.is_by(fly) {
            true => [builder.walker.at[0], builder.walker.at[2]],
            false => [f64::from(fly.at.x), f64::from(fly.at.z)],
        };
        footing.look_round(at[0], at[1]);

        let swings = matches!(self.press, Press::Camera { moved: true, .. })
            && view.dragged_by(PointerButton::Primary);
        let drag = match () {
            _ if view.dragged_by(PointerButton::Secondary) => Some(Drag::Turn),
            _ if swings => Some(Drag::Swing),
            _ => None,
        };
        builder.rig.dragging = drag;
        let d = view.drag_delta();
        if let Some(drag) = drag
            && d != egui::Vec2::ZERO
        {
            builder.drag(f64::from(d.x), f64::from(d.y), drag);
        }
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if view.hovered() && wheel != 0.0 {
            builder.zoom(-f64::from(wheel) * ZOOM_PER_POINT);
        }

        let picking = self.brush.tool == Tool::Pick;
        let (keys, pressed, now) = match ui.ctx().egui_wants_keyboard_input() {
            true => (Keys::default(), Vec::new(), 0.0),
            false => ui.input(|i| (keys_held(i, picking), keys_pressed(i, picking), i.time)),
        };
        for go in pressed {
            builder.tap(go, now, footing);
        }
        let [west, north, east, south] = terrain.bounds().unwrap_or([0.0; 4]);
        let ceiling = CEILING_FT.max((east - west).max(south - north) * CEILING_SHARE);
        if builder.step(dt, &keys, footing, ceiling, fly) || keys != Keys::default() {
            ui.ctx().request_repaint();
        }
    }

    /// Your body, for what draws the view, posed as you move, and with `bodies` the placed units'
    /// near `camera`. Seeing from your own eyes, or in the rock, you don't see your own.
    pub(super) fn your_body(
        &mut self,
        ctx: &egui::Context,
        packages: std::path::PathBuf,
        camera: &wanderdelve_render::Camera,
        bodies: bool,
        dt: f64,
    ) -> SharedFigures {
        let body = &mut self.body;
        if body.read.is_none() {
            // Read on a thread of its own: it's some way into a second's work.
            let reading = body.kit.get_or_insert_with(|| {
                Loading::start(ctx, move || {
                    let set = crate::packages::pool(&crate::packages::folder(&packages));
                    crate::packages::kit(&set)
                })
            });
            body.read = reading.take();
        }
        let Some(kit) = body.read.clone() else {
            return body.figures.clone();
        };
        let mut figures = match &self.you {
            Some(you) => body.cast.frame(&kit, &[you_unit(&you.builder)], dt),
            None => Vec::new(),
        };
        let shown = super::sizes::shown_in_screen(self.editing.as_ref(), &self.uniting);
        match (&mut self.editing, bodies) {
            (Some(editing), true) => figures.extend(self.unit_bodies.frame(editing, &kit, camera, dt, shown)),
            _ => self.unit_bodies.clear(),
        }
        *body.figures.lock().expect("the figures' lock") = figures;
        body.figures.clone()
    }
}

/// You as the cast draws you, posed as `b` moves.
fn you_unit(b: &Builder) -> Unit<'static> {
    static LOOK: std::sync::LazyLock<serde_json::Value> =
        std::sync::LazyLock::new(|| serde_json::json!({ "height": BODY_FT }));
    {
        let stance = Stance {
            // In the air they go and stay as in water.
            swimming: b.flying || b.walker.motion.swimming,
            airborne: false,
            ..crate::cast::your_stance(&b.walker)
        };
        Unit {
            id: 1,
            look: &LOOK,
            npc: false,
            variants: 0,
            at: b.walker.at,
            yaw: b.walker.yaw,
            stance,
            act: None,
            hidden: b.rig.first_person() || b.in_rock(),
            stealthed: false,
            size: 0.0,
        }
    }
}

#[cfg(test)]
mod tests;
