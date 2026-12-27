//! Being in the world: your character moving as you press keys (`walker.rs`), the camera over it
//! (`camera_rig.rs`), reports to the server (`reports.rs`) and everyone near you (`others.rs`),
//! over the ground of your continent. Playing hands it what it hears and the keys and mouse each
//! frame, and draws what its camera sees.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_nav::SeenBy;
use wanderdelve_protocol::messages::{Character, ClientMessage, ServerMessage};
use wanderdelve_render::Camera;
use wanderdelve_world::dungeons::Dungeon;

use crate::camera_rig::{Drag, Rig, eye_of};
use crate::keys::{KeyBindings, code_of};
use crate::others::Others;
use crate::reports::Reporter;
use crate::walk_to::{WalkTo, ground_hit};
use crate::walker::{Controls, Walker};

/// How tall a body is when its look doesn't say.
const BODY_FT: f64 = 6.0;
/// The longest step a frame takes, seconds, so a stall doesn't throw you across the land.
const LONGEST_STEP: f64 = 0.05;
/// Wheel points to zoom by, a point turned.
const ZOOM_PER_POINT: f64 = 4.0;

/// What's held down, by action id.
pub type Held = HashSet<&'static str>;

/// The actions held by the keys down in `input`, by `keys`: moving keys whatever modifiers are
/// held with them.
pub fn held_in(input: &egui::InputState, keys: &KeyBindings) -> Held {
    input
        .keys_down
        .iter()
        .filter_map(|key| code_of(*key))
        .flat_map(|code| keys.held_by(&code))
        .map(|action| action.id.as_str())
        .collect()
}

/// The controls the actions `held` give.
pub fn controls_of(held: &Held, swim_pitch: f64) -> Controls {
    let has = |id: &str| held.contains(id);
    Controls {
        forward: has("forward"),
        back: has("back"),
        turn_left: has("turnLeft"),
        turn_right: has("turnRight"),
        strafe_left: has("strafeLeft"),
        strafe_right: has("strafeRight"),
        jump: has("jump"),
        down: has("sit"),
        swim_pitch,
    }
}

/// How long you leave off walking into a shut portal before you're told why again, in seconds.
const TRIES_AGAIN: f64 = 2.0;

/// You in the world.
pub struct Walking {
    /// The continent you're on, or the copy you're in, and its ground.
    pub continent: String,
    /// The dungeon you're in, if you're in one.
    pub dungeon: Option<Dungeon>,
    /// The portals here.
    pub portals: Vec<crate::portals::Portal>,
    /// The Linkstones here.
    pub linkstones: Vec<wanderdelve_world::linkstones::Linkstone>,
    /// When you last walked into one that's shut, by the clock, and why it won't have you, till it's
    /// been said.
    stopped: (f64, Option<String>),
    pub ground: Arc<Ground>,
    /// The character flags you have, which the placed objects there for you go by.
    flags: Arc<BTreeSet<String>>,
    /// What reads the ground ahead of you.
    ahead: crate::ground_ahead::Ahead,
    /// The ground as drawn, with the packages' objects, where play has given it them.
    pub drawn: Option<wanderdelve_render::ground::loader::Shared>,
    /// What's drawn on it that only you see.
    pub yours: Arc<wanderdelve_render::objects::yours::Yours>,
    /// Where what you can right-click stands.
    pub seats: crate::clickables::Seats,
    pub walker: Walker,
    pub rig: Rig,
    pub others: Others,
    /// You and everyone near as drawn, and this frame's figures of them.
    pub cast: wanderdelve_render::characters::cast::Cast,
    pub figures: wanderdelve_render::characters::figures::SharedFigures,
    pub reporter: Reporter,
    pub held: Held,
    pub walk_to: WalkTo,
    /// The camera as last placed, for clicks on the view.
    camera: Option<Camera>,
    /// The widget that had the keys last frame, if any, to tell Tab for play from Tab between
    /// fields.
    pub focused: Option<egui::Id>,
    you: i64,
    eye_ft: f64,
    /// The client's clock for reports, seconds.
    clock: f64,
    /// The world hidden as you arrive, till the buildings round you are ready.
    pub veil: crate::veil::Veil,
}

impl Walking {
    /// You, as the server welcomed you, on `continent`'s ground.
    pub fn new(ground: Arc<Ground>, you: &Character, continent: &str) -> Walking {
        let mut walker = Walker::new(you.at, you.yaw, &*ground);
        walker.dead = you.dead;
        let height = you.look.get("height").and_then(|h| h.as_f64()).unwrap_or(BODY_FT);
        Walking {
            continent: continent.into(),
            dungeon: None,
            portals: Vec::new(),
            linkstones: Vec::new(),
            stopped: (f64::NEG_INFINITY, None),
            ahead: crate::ground_ahead::Ahead::of(ground.clone()),
            yours: Arc::new(wanderdelve_render::objects::yours::Yours::on(ground.clone())),
            ground,
            flags: Arc::default(),
            seats: Default::default(),
            drawn: None,
            walker,
            rig: Rig::default(),
            others: Others::default(),
            cast: wanderdelve_render::characters::cast::Cast::behind(),
            figures: Default::default(),
            reporter: Reporter::default(),
            held: Held::new(),
            walk_to: WalkTo::default(),
            camera: None,
            focused: None,
            you: you.id,
            eye_ft: eye_of(height),
            // Never 0, which reports take as no time at all.
            clock: 1.0,
            veil: crate::veil::Veil::new(std::time::Instant::now()),
        }
    }

    /// Goes by `flags` for which placed objects are there for you, drawn and in your way.
    pub fn set_flags(&mut self, flags: &BTreeSet<String>) {
        if *self.flags != *flags {
            self.flags = Arc::new(flags.clone());
            self.yours.set_flags(flags);
        }
    }

    /// The ground as it is for you, with the placed objects your flags have there.
    pub fn footing(&self) -> SeenBy<Arc<Ground>> {
        SeenBy {
            ground: self.ground.clone(),
            flags: Some(self.flags.clone()),
        }
    }

    /// What the ground you're on goes by: its Land, or the dungeon you're in.
    pub fn land(&self) -> String {
        match &self.dungeon {
            Some(d) => d.ground(),
            None => self.continent.clone(),
        }
    }

    /// How far you see, in feet, where the place you're in cuts it short: a dungeon's sight, and an
    /// instanced Land's fog past its fog line. None where it doesn't.
    pub fn sight_ft(&self) -> Option<f64> {
        let own = self.dungeon.as_ref().and_then(|d| d.sight_ft);
        let [x, _, z] = self.walker.at;
        let fog = self.ground.boundary().and_then(|b| b.sight_ft(x, z));
        match (own, fog) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The scenery round the dungeon you're in, under its sky, or None on a Land or where it's dark.
    pub fn backdrop(&self) -> Option<wanderdelve_render::scenery::Backdrop> {
        let dungeon = self.dungeon.as_ref()?;
        if dungeon.sky.kind == wanderdelve_world::dungeons::SkyKind::Black {
            return None;
        }
        let [x0, z0, x1, z1, foot] = self.ground.dungeon_extent()?;
        Some(wanderdelve_render::scenery::Backdrop {
            scenery: dungeon.sky.scenery,
            extent: [x0, z0, x1, z1].map(|v| v as f32),
            foot_ft: foot as f32,
        })
    }

    /// Where your body is, while you're a ghost.
    pub fn body(&self, scene: &crate::scene::Scene) -> Option<crate::death::Body> {
        crate::death::body(scene, &self.continent, &self.portals, self.walker.at)
    }

    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        self.reporter.hear(message, self.you, &mut self.walker);
        if let ServerMessage::Portals(m) = message {
            crate::portals::shut(&mut self.portals, &m.shut);
        }
        if let ServerMessage::Path(path) = message {
            self.walk_to.heard(path, &mut self.walker);
        }
        self.others.hear(message, Some(self.you));
        // Lying dead, you can't move; a ghost can.
        if let ServerMessage::Death(m) = message {
            self.walker.dead = m.state == "dead";
        }
    }

    /// The camera the world was last drawn from, once it has been.
    pub fn last_camera(&self) -> Option<&Camera> {
        self.camera.as_ref()
    }

    /// Keys pressed this frame that toggle: walking or running, autorun and sitting.
    pub fn pressed(&mut self, action: &str) {
        match action {
            "walkRun" => self.walker.toggle_gait(),
            "autorun" => self.walker.toggle_autorun(),
            "sit" => self.walker.toggle_sit(),
            _ => {}
        }
    }

    /// A drag of the world's view by (dx, dy) points with the left button (`Drag::Swing`) or
    /// the right (`Drag::Turn`), or none dragging.
    pub fn drag(&mut self, drag: Option<(Drag, f64, f64)>) {
        self.rig.dragging = drag.map(|(d, _, _)| d);
        if let Some((d, dx, dy)) = drag {
            self.rig.drag(dx, dy, d, &mut self.walker);
        }
    }

    /// The wheel turned `points` over the view, positive away from you, which zooms in.
    pub fn wheel(&mut self, points: f64) {
        self.rig.zoom(-points * ZOOM_PER_POINT);
    }

    /// Two fingers pinched from `from` points apart to `to`: spreading them brings the camera in
    /// as far as they spread, and pinching sends it out.
    pub fn pinch(&mut self, from: f64, to: f64) {
        self.rig.pinch(from, to);
    }

    /// Moves on `dt` seconds by what's held, and gives what to tell the server, if anything.
    pub fn step(&mut self, dt: f64) -> Option<ClientMessage> {
        self.reporter.waited(dt);
        let dt = dt.min(LONGEST_STEP);
        self.clock += dt;
        self.rig.look_back = self.held.contains("lookBack");
        let controls = controls_of(&self.held, self.rig.swim_pitch());
        let yours = [
            "forward",
            "back",
            "turnLeft",
            "turnRight",
            "strafeLeft",
            "strafeRight",
        ]
        .iter()
        .any(|id| self.held.contains(id))
            || self.rig.dragging == Some(Drag::Turn);
        if self.walk_to.frame(&mut self.walker, yours) {
            self.reporter.report_soon();
        }
        let from = self.walker.at;
        let footing = self.footing();
        self.walker.step(dt, &controls, &footing);
        self.stop_at_portals(from);
        crate::portals::pass(&mut self.portals, dt);
        self.ahead.follow(self.walker.at[0], self.walker.at[2]);
        self.rig.follow(dt, self.walker.motion.speed > 0.0);
        self.others.frame(dt, &footing, &self.walker);
        self.reporter.next(&self.walker, &controls, self.clock * 1000.0)
    }

    /// Stops you at the surface of a portal you walk into, having walked from `from`, however fast,
    /// and says so to the server at once, which takes you through. One that's shut says why.
    pub(crate) fn stop_at_portals(&mut self, from: [f64; 3]) {
        let to = self.walker.at;
        let into = |p: &crate::portals::Portal| Some((p.end.stops(from, to)?, p.shut.clone()));
        let Some((at, shut)) = self.portals.iter().find_map(into) else {
            return;
        };
        self.walker.at = at;
        self.reporter.report_soon();
        let Some(why) = shut else {
            return;
        };
        let last = std::mem::replace(&mut self.stopped.0, self.clock);
        if self.clock - last >= TRIES_AGAIN {
            self.stopped.1 = Some(why);
        }
    }

    /// Why the portal you've just walked into won't have you, once each time you try.
    pub fn refused(&mut self) -> Option<String> {
        self.stopped.1.take()
    }

    /// The camera, `dt` on, for a view `aspect` wide over high.
    pub fn camera(&mut self, dt: f64, aspect: f32) -> Camera {
        let dt = dt.min(LONGEST_STEP);
        let footing = self.footing();
        let camera = self.rig.place(dt, &self.walker, self.eye_ft, &footing, aspect);
        self.camera = Some(camera);
        camera
    }

    /// A click on the view at (`x`, `y`), each -1 to 1 left to right and bottom to top: with
    /// walk-to on, asks the way to the ground there.
    pub fn click(&mut self, x: f32, y: f32) -> Option<ClientMessage> {
        if !self.walk_to.on {
            return None;
        }
        let spot = self.ground_at(x, y)?;
        self.walk_to.ask(spot)
    }

    /// The ground under (`x`, `y`) on the view, each -1 to 1 left to right and bottom to top.
    pub fn ground_at(&self, x: f32, y: f32) -> Option<[f64; 3]> {
        let camera = self.camera?;
        let way = camera.ray(x, y);
        let from = camera.at;
        ground_hit(
            &self.footing(),
            [from.x.into(), from.y.into(), from.z.into()],
            [way.x.into(), way.y.into(), way.z.into()],
        )
    }
}
