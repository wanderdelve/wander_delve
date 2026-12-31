//! The ability stage, beside an ability's form in the editors: a caster plays the ability on a
//! training dummy on a lawn, through play's own stage (`stage.rs`), so its animation, visuals and
//! sounds are seen and heard as players get them. It plays again a moment after each change, at
//! Play, and over and over while it loops.

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use glam::Vec3;
use serde::Deserialize;
use serde_json::{Value, json};
use wanderdelve_edit::lawn::Lawn;
use wanderdelve_protocol::messages::{
    Channel, Character, ServerMessage, SnapshotFromServer, UsedFromServer, WelcomeFromServer,
};
use wanderdelve_render::Camera;
use wanderdelve_render::characters::cast::{Cast, Stance, Unit};
use wanderdelve_render::characters::figures::SharedFigures;
use wanderdelve_render::sky::Sky;
use wanderdelve_source::PackageSet;

use crate::looks::{AbilityLook, Looks};
use crate::scene::Scene;
use crate::stage::Stage;
use crate::timeline::MELEE_FT;
use crate::{Shared, WorldView, theme};

/// The caster's and the target's ids.
pub const CASTER: i64 = 1;
pub const TARGET: i64 = 2;
/// How long after a change it plays again, so typing or dragging plays it once, seconds.
pub const SETTLE_S: f64 = 0.4;
/// How long it rests between plays while looping, seconds.
pub const LOOP_REST_S: f64 = 1.0;
/// The nearest and farthest the target stands, feet, so it stays in view.
pub const NEAREST_FT: f64 = 8.0;
pub const FARTHEST_FT: f64 = 40.0;
/// How far the target stands for an ability with no range, feet.
const NO_RANGE_FT: f64 = 20.0;
/// How big the stage is, points.
const SIZE: egui::Vec2 = egui::vec2(420.0, 260.0);
/// The camera's view top to bottom, degrees, and how far it looks down.
const FOV: f32 = 40.0;
const TILT: f32 = -12.0;
/// How far the camera turns for each point dragged, degrees.
const TURN_PER_POINT: f32 = 0.4;
/// The class abilities play under, in the looks the stage reads.
const OWNER: &str = "stage";

/// How far apart the caster and target stand for `look`: its range, kept in view.
pub fn distance(look: &AbilityLook) -> f64 {
    if look.melee() {
        return MELEE_FT;
    }
    look.range
        .as_f64()
        .filter(|r| *r > 0.0)
        .unwrap_or(NO_RANGE_FT)
        .clamp(NEAREST_FT, FARTHEST_FT)
}

/// When to play: a moment after the ability changes, at Play, and while looping, after a rest
/// once what it plays is over.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Replays {
    /// The ability as last seen.
    seen: Option<Value>,
    /// When it last changed, till it's played since.
    changed: Option<f64>,
    /// When what it played was last seen over.
    over_since: Option<f64>,
    pub looping: bool,
    asked: bool,
}

impl Replays {
    /// Plays it as soon as it's next asked whether to.
    pub fn ask(&mut self) {
        self.asked = true;
    }

    /// Whether to play `ability` at `now`, with what it played still showing if `busy`.
    pub fn due(&mut self, ability: &Value, now: f64, busy: bool) -> bool {
        if self.seen.as_ref() != Some(ability) {
            // The first it's seen plays straight away; a change once it settles.
            self.changed = Some(if self.seen.is_none() { now - SETTLE_S } else { now });
            self.seen = Some(ability.clone());
        }
        if busy {
            self.over_since = None;
        } else if self.over_since.is_none() {
            self.over_since = Some(now);
        }
        let settled = self.changed.is_some_and(|t| now - t >= SETTLE_S);
        let rested = self.looping && self.over_since.is_some_and(|t| now - t >= LOOP_REST_S);
        let due = self.asked || settled || rested;
        if due {
            self.asked = false;
            self.changed = None;
            self.over_since = None;
        }
        due
    }

    /// Whether it's waiting to play, or will again, so frames have to keep coming.
    pub fn waiting(&self) -> bool {
        self.asked || self.changed.is_some() || self.looping
    }
}

/// The ability stage's state, kept by an editor between frames.
pub struct AbilityStage {
    pub stage: Stage,
    pub scene: Scene,
    pub replays: Replays,
    /// The seconds it's played for, its own clock.
    pub clock: f64,
    cast: Cast,
    /// The two as posed, and the lawn they stand on, which the renderer draws.
    pub figures: SharedFigures,
    pub lawn: Arc<Lawn>,
    /// The ability's looks, and how far apart the two stand, as last played.
    looks: Looks,
    apart: f64,
    /// Which way the camera looks round the middle, degrees, and how far it's zoomed out.
    heading: f32,
    zoom: f32,
    /// Why the ability can't be played, if it can't.
    pub problem: Option<String>,
}

impl Default for AbilityStage {
    fn default() -> AbilityStage {
        let mut stage = Stage::default();
        stage.height = Some(Box::new(|_, _| Some(0.0)));
        AbilityStage {
            stage,
            scene: Scene::default(),
            replays: Replays::default(),
            clock: 0.0,
            cast: Cast::default(),
            figures: SharedFigures::default(),
            lawn: Arc::new(Lawn::new(wanderdelve_edit::scene::Scene {
                catalogue: Arc::default(),
                objects: vec![],
                structures: vec![],
                slabs: vec![],
            })),
            looks: Looks::default(),
            apart: NO_RANGE_FT,
            heading: 0.0,
            zoom: 1.0,
            problem: None,
        }
    }
}

/// Someone standing at `x` along the line between the two, facing the other, looking `look`.
fn standing(id: i64, x: f64, look: Value) -> Character {
    Character {
        id,
        name: if id == CASTER { "Caster" } else { "Training Dummy" }.into(),
        look,
        at: [x, 0.0, 0.0],
        yaw: if x > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 },
        dummy: id == TARGET,
        ..Default::default()
    }
}

impl AbilityStage {
    /// Plays on by `dt` seconds: plays `ability` again if it's due, cast by one looking
    /// `caster_look` with its `statuses` to hand, then fires what's due on the stage.
    pub fn step(&mut self, ability: &Value, caster_look: &Value, statuses: &[Value], dt: f64) {
        self.clock += dt.clamp(0.0, 0.1);
        self.scene.advance(self.clock);
        if self.replays.due(ability, self.clock, self.stage.busy()) {
            self.play(ability, caster_look, statuses);
        }
        self.stage.frame(&self.scene);
    }

    /// Plays `ability` from now: the two stand at its range, and the caster uses it on the
    /// target, at its feet for one aimed at the ground, or on itself.
    fn play(&mut self, ability: &Value, caster_look: &Value, statuses: &[Value]) {
        let look = match AbilityLook::deserialize(ability) {
            Ok(look) => look,
            Err(why) => {
                self.problem = Some(format!("It can't be played yet: {why}"));
                return;
            }
        };
        self.problem = None;
        self.apart = distance(&look);
        let half = self.apart / 2.0;
        let target_look = match look.target.as_str() {
            "ally" => caster_look.clone(),
            _ => json!({"body": "goblin"}),
        };
        let caster = standing(CASTER, half, caster_look.clone());
        let target = standing(TARGET, -half, target_look);
        self.scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
            you: caster.clone(),
            ..Default::default()
        }));
        self.scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
            characters: vec![caster, target.clone()],
        }));
        // An item's has no id of its own.
        let id = if look.id.is_empty() { "ability" } else { &look.id };
        let mut held = ability.clone();
        held["id"] = json!(id);
        self.looks = Looks::of(&[json!({"id": OWNER, "abilities": [held], "statuses": statuses})]);
        let (target_id, spot) = match look.target.as_str() {
            "self" => (CASTER, None),
            "none" => (0, None),
            "ground" => (0, Some(target.at)),
            _ => (TARGET, None),
        };
        let used = UsedFromServer {
            id: CASTER,
            class: OWNER.into(),
            ability: id.to_string(),
            target: target_id,
            spot,
            cast_time: look.cast_time,
            channel: look.channel.as_ref().map(|c| Channel {
                duration: c.duration,
                ticks: c.ticks,
                ..Default::default()
            }),
            school: look.school.clone(),
            schools: look.schools.clone(),
            animation: look.animation.clone(),
            ..Default::default()
        };
        self.stage.used(&used, &self.looks, &self.scene);
    }

    /// The two as the renderer draws them, doing what the stage has them doing.
    fn units<'a>(scene: &'a Scene, stage: &Stage, clock: f64) -> Vec<Unit<'a>> {
        [CASTER, TARGET]
            .into_iter()
            .filter_map(|id| scene.unit(id))
            .map(|c| Unit {
                id: c.id,
                look: &c.look,
                npc: false,
                variants: c.variants,
                at: c.at,
                yaw: c.yaw,
                stance: Stance::default(),
                act: stage.act(c.id, clock),
                hidden: false,
                stealthed: false,
                size: 0.0,
            })
            .collect()
    }

    /// Poses the two for the renderer as they are now, their bodies from `set`, `dt` seconds on.
    pub fn pose(&mut self, set: &PackageSet, dt: f64) {
        let kit = crate::packages::kit(set);
        let units = AbilityStage::units(&self.scene, &self.stage, self.clock);
        let figures = self.cast.frame(&kit, &units, dt.min(0.1));
        *self.figures.lock().expect("the figures' lock") = figures;
    }

    /// The camera, side on to the two, turned and zoomed as dragged and scrolled, for a picture
    /// `aspect` wide over high.
    pub fn camera(&self, aspect: f32) -> Camera {
        let aim = Vec3::new(0.0, 3.0, 0.0);
        let across = self.apart as f32 + 10.0;
        let half = (FOV / 2.0).to_radians().tan();
        let away = (across / 2.0 / (half * aspect)).max(8.0 / half) * self.zoom;
        let mut camera = Camera {
            at: aim,
            heading: self.heading,
            tilt: TILT,
            fov: FOV,
            aspect,
        };
        camera.at = aim - camera.turn() * Vec3::NEG_Z * away;
        camera
    }

    /// Shows the stage: Play, Loop, and the picture, playing `ability` again as it changes, cast
    /// by one looking `caster_look` with `statuses` to hand, its sounds from `set`.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        ability: &Value,
        caster_look: &Value,
        statuses: &[Value],
        set: &PackageSet,
    ) {
        ui.horizontal(|ui| {
            if ui.button("Play").clicked() {
                self.replays.ask();
            }
            ui.checkbox(&mut self.replays.looping, "Loop");
            ui.label(theme::muted("Plays again as you change it"));
        });
        if let Some(problem) = &self.problem {
            ui.label(egui::RichText::new(problem).color(egui::Color32::from_rgb(230, 90, 80)));
        }
        let (rect, response) = ui.allocate_exact_size(SIZE, egui::Sense::drag());
        let response = response.on_hover_cursor(egui::CursorIcon::Grab);
        self.heading += response.drag_delta().x * TURN_PER_POINT;
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.zoom = (self.zoom * (1.0 - scroll * 0.002)).clamp(0.4, 3.0);
        }
        ui.painter().rect_filled(rect, 4.0, theme::PANEL);
        if let Some(id) = shared.view_texture {
            let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, egui::Color32::WHITE);
        }

        let dt = f64::from(ui.input(|i| i.stable_dt));
        self.step(ability, caster_look, statuses, dt);
        self.pose(set, dt);

        let camera = self.camera(rect.aspect_ratio());
        // Sounds are heard from the middle, as the camera faces.
        if crate::packages::hear_from(&mut shared.audio, set, None) {
            shared
                .audio
                .hear_from(crate::audio::Ears::of([0.0, 3.0, 0.0], &camera));
            for heard in std::mem::take(&mut self.stage.heard) {
                let how = crate::audio::How {
                    at: Some(heard.at),
                    mine: heard.mine,
                    looped: heard.looped,
                    delay: heard.delay,
                    held_by: heard.held_by,
                };
                shared.audio.start(crate::audio::Bus::Effects, &heard.sound, how);
            }
        } else {
            self.stage.heard.clear();
        }
        for run in std::mem::take(&mut self.stage.hushed) {
            shared.audio.hush(run);
        }

        let scale = ui.ctx().pixels_per_point();
        shared.view = Some(WorldView {
            size: ((rect.width() * scale) as u32, (rect.height() * scale) as u32),
            camera,
            sky: Sky::day(),
            fogged: false,
            sight_ft: None,
            backdrop: None,
            behind: false,
            within: Default::default(),
            air: Default::default(),
            ground: Some(self.lawn.clone()),
            particles: Some(self.stage.particles.clone()),
            shapes: Some(self.stage.shapes.clone()),
            figures: Some(self.figures.clone()),
            marks: Vec::new(),
            left_out: Vec::new(),
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
}
