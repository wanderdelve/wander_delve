//! Everyone drawn, as the old client's `play/others.js` draws them: each unit's look filled in
//! the same way each time it appears, built into a figure once, and played the clip for what it's
//! doing, at the rate its feet keep pace with the ground.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_source::PackageSet;

use super::bodies::{Bodies, BodyDef};
use super::clips::{Baked, Clip, Rig, Stood, above_waist, attack_group, role_clips, stride_rate};
use super::figures::{Figure, FigureMesh};
use super::gltf::Model;
use super::look::Look;
use wanderdelve_models::clips::{Roles, role};

/// What characters are made from: the bodies, baked clips and models the packages hold, the
/// stock-models package's `bodies`, `clips`, `models` and `weapons` assets.
#[derive(Debug, Default)]
pub struct Kit {
    pub bodies: Bodies,
    pub baked: Option<Baked>,
    /// glTF models by id: `humanoid` for every person, and creatures by body.
    pub models: HashMap<String, Model>,
    /// glTF items by `<kind>-<style>`.
    pub weapons: HashMap<String, Model>,
}

impl Kit {
    /// The kit in the packages of `set`: every body, and the clips named `baked`.
    pub fn read(set: &PackageSet) -> anyhow::Result<Kit> {
        let mut kit = Kit::default();
        for member in set.members() {
            let assets = set.assets(member.slug(), &["bodies", "clips", "models", "weapons"])?;
            for (id, asset) in assets.of("bodies") {
                let text = std::str::from_utf8(&asset.bytes)?;
                let body = BodyDef::parse(text).map_err(|e| anyhow::anyhow!("body {id}: {e}"))?;
                kit.bodies.insert(id, body);
            }
            for (kind, into) in [("models", &mut kit.models), ("weapons", &mut kit.weapons)] {
                for (id, asset) in assets.of(kind) {
                    let model =
                        super::gltf::read(&asset.bytes).map_err(|e| anyhow::anyhow!("{kind} {id}: {e}"))?;
                    into.insert(id.to_string(), model);
                }
            }
            for (id, asset) in assets.of("clips") {
                if id == "baked" {
                    let text = std::str::from_utf8(&asset.bytes)?;
                    kit.baked = Some(Baked::parse(text).map_err(|e| anyhow::anyhow!("clips {id}: {e}"))?);
                }
            }
        }
        kit.say_unoffered(&kit.bodies);
        kit.lay_presets();
        kit.add_colorations(set)?;
        Ok(kit)
    }

    /// Each package's own colorations and patterns for the bodies, its `colorations` records by
    /// body, added to the bodies as worn only where named. What can't be added is said.
    pub fn add_colorations(&mut self, set: &PackageSet) -> anyhow::Result<()> {
        for member in set.members() {
            let records =
                wanderdelve_source::records::Records::read_kind(&member.folder, "records", "colorations")
                    .map_err(|e| anyhow::anyhow!("{}'s colorations: {e}", member.slug()))?;
            for (body, record) in records {
                let slug = member.slug();
                let Some(def) = self.bodies.get_mut(&body) else {
                    tracing::warn!("{slug}'s colorations for {body}: no package has the body {body}");
                    continue;
                };
                for why in def.add_colorations(&record) {
                    tracing::warn!("{slug}'s colorations for {body}: {why}, so it's left out");
                }
            }
        }
        Ok(())
    }
}

impl Kit {
    /// Each body naming a preset over that preset of the model it names, so its look, colorations
    /// and patterns are the preset's with its own over them. One whose model or preset the kit
    /// hasn't got is left as it is, and said.
    pub fn lay_presets(&mut self) {
        let models = &self.models;
        let model = |id: &str| models.get(id);
        for (name, body) in self.bodies.iter_mut() {
            let Some(preset) = body.preset.clone() else {
                continue;
            };
            match wanderdelve_models::offers::preset_of(name, body, &model) {
                Some(p) => *body = body.over(p),
                None => tracing::warn!("body {name}: no model it's drawn from has the preset {preset}"),
            }
        }
    }

    /// Says, once for each, what each body names that the models it's drawn from don't offer:
    /// its creatures are drawn without it.
    pub fn say_unoffered(&self, files: &Bodies) {
        let model = |id: &str| self.models.get(id);
        for (name, body) in files.iter() {
            for missing in wanderdelve_models::offers::unoffered_by(name, body, &model) {
                tracing::warn!("body {name}: {missing}, so its creatures are drawn without it");
            }
        }
    }
}

/// A unit's id at or under this is a corpse's, which keeps its own look.
const CORPSE_IDS: i64 = -(1 << 40);
/// How many looks a creature's mobs are drawn in, unless it says.
const VARIANTS: i64 = 8;

/// A seeded random, so someone's look fills in the same way each time they appear.
fn seeded(seed: i64) -> impl FnMut() -> f64 {
    let mut s = (seed as u32).max(1);
    move || {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(s) / 4294967296.0
    }
}

/// Where a unit's marks fall (Figure's seed): from its id, a player's body by its player's, so
/// the ghost's body wears the marks it wore alive.
pub fn mark_seed(id: i64) -> u32 {
    let id = if id <= CORPSE_IDS { CORPSE_IDS - id } else { id };
    ((id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as u32 % super::figures::MARK_SEEDS
}

/// The seed a unit's look fills in from: its id for one with its own look (a player, a corpse or
/// an NPC), or else its variant's, one of `variants`.
pub fn look_seed(id: i64, npc: bool, variants: i64) -> i64 {
    if id >= 0 || id <= CORPSE_IDS || npc {
        return id;
    }
    let variants = if variants > 0 { variants } else { VARIANTS };
    let variant = id.abs() % variants;
    i64::from(((variant + 1) as i32).wrapping_mul(0x9e3779b1_u32 as i32))
}

/// How a unit's moving: whether it moves and which way (ahead, back, left or right), walking or
/// running and how fast, sneaking in stealth, swimming, in the air, sitting, busy using something
/// in front of it, turning on the spot (1 left, -1 right), or dead.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stance {
    pub speed: f64,
    pub way: Way,
    pub walking: bool,
    pub sneaking: bool,
    pub swimming: bool,
    pub airborne: bool,
    pub sitting: bool,
    pub using: bool,
    pub turning: i64,
    pub dead: bool,
}

/// Which way a unit moves against the way it faces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Ahead,
    Back,
    Left,
    Right,
}

/// What a unit's doing besides moving, as it attacks or casts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Act {
    /// Which go this is: the same one carries on, and another starts over.
    pub go: u64,
    /// What it's doing: one of clips.rs's ROLES or SWINGS, or `channel` to hold a spell.
    pub role: &'static str,
    /// How many seconds into its clip it is.
    pub since: f64,
    /// Whether the clip plays over and over, or once.
    pub looped: bool,
}

/// How long a body takes to go into an attack's or a cast's clip, short so a quick swing isn't
/// mostly that, and to come out of it, in seconds.
const INTO_ACT_S: f64 = 0.08;
const OUT_OF_ACT_S: f64 = 0.2;

/// A unit to draw this frame: its id, its look as the server gives it, whether it's an NPC, how
/// many looks its creature comes in, where it stands and faces, how it's moving and what it's
/// doing.
pub struct Unit<'a> {
    pub id: i64,
    pub look: &'a Value,
    pub npc: bool,
    pub variants: i64,
    pub at: [f64; 3],
    pub yaw: f64,
    pub stance: Stance,
    pub act: Option<Act>,
    /// Kept and posed, but not drawn, as your own body is while the camera sees from your eyes.
    pub hidden: bool,
    /// Drawn see-through.
    pub stealthed: bool,
    /// How much bigger or smaller its statuses make it, 0 or 1 being its own size. Its body eases
    /// to a new one.
    pub size: f64,
}

/// How long a body takes to grow or shrink most of the way to a new size, s.
pub const SIZE_EASE_S: f64 = 0.3;

/// A unit as drawn: the look it was made from, its figure's mesh, its rig, a creature's roles'
/// clips (None for a person), its clips made so far, and the clip playing, how far through and
/// whether it plays once.
struct Drawn {
    /// Its shades' and marks' seed.
    seed: u32,
    from: Value,
    mesh: Arc<FigureMesh>,
    rig: Rig,
    look: Look,
    roles: Option<Roles>,
    /// The kit's model a creature plays its clips from, where it has one naming its roles.
    clips_from: Option<String>,
    clips: HashMap<String, Option<Clip>>,
    playing: String,
    time: f64,
    once: bool,
    acting: Option<Acting>,
    /// How its bones stood when last drawn.
    stood: Option<Stood>,
    fading: Option<Fading>,
    /// The size it's drawn at, easing to its unit's, or 0 till it's first drawn.
    size: f64,
}

/// An act as a body shows it: which go, and whether with all of it or only above the waist.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Acting {
    go: u64,
    whole: bool,
}

/// A body going from how it stood into what it's doing now: for how long it has been, how long
/// it takes, and whether its legs do too, or carry on as they are.
struct Fading {
    from: Stood,
    gone: f64,
    length: f64,
    legs: bool,
}

/// Everyone drawn, by id.
#[derive(Default)]
pub struct Cast {
    drawn: HashMap<i64, Drawn>,
    /// Where bodies are built on a thread of their own, if they are.
    behind: Option<Behind>,
    /// Those whose look made no body, by that look, so it's not tried again.
    failed: HashMap<i64, Value>,
    /// The seed every unit's shades and marks take (Figure's seed) in place of its own, for a
    /// picture of one body among others.
    seed: Option<u32>,
}

/// A body to build: whose, from what look, with what.
struct Wanted {
    id: i64,
    look: Value,
    npc: bool,
    variants: i64,
    kit: Arc<Kit>,
}

/// The bodies wanted, most needed first, and the one being built.
#[derive(Default)]
struct Queue {
    wanted: Vec<Wanted>,
    building: Option<(i64, Value)>,
    closed: bool,
}

/// A thread building bodies one at a time, the most needed first.
struct Behind {
    queue: Arc<(std::sync::Mutex<Queue>, std::sync::Condvar)>,
    made: std::sync::mpsc::Receiver<(i64, Value, Option<Drawn>)>,
}

impl Behind {
    fn start() -> Behind {
        let queue: Arc<(std::sync::Mutex<Queue>, std::sync::Condvar)> = Arc::default();
        let (tell, done) = std::sync::mpsc::channel();
        let theirs = queue.clone();
        std::thread::Builder::new()
            .name("bodies".into())
            .spawn(move || {
                let (lock, wake) = &*theirs;
                loop {
                    let wanted = {
                        let mut queue = lock.lock().expect("the bodies' lock");
                        while queue.wanted.is_empty() && !queue.closed {
                            queue = wake.wait(queue).expect("the bodies' lock");
                        }
                        if queue.closed {
                            return;
                        }
                        let wanted = queue.wanted.remove(0);
                        queue.building = Some((wanted.id, wanted.look.clone()));
                        wanted
                    };
                    let seed = mark_seed(wanted.id);
                    let drawn = made(
                        &wanted.kit,
                        wanted.id,
                        &wanted.look,
                        wanted.npc,
                        wanted.variants,
                        seed,
                    );
                    if tell.send((wanted.id, wanted.look, drawn)).is_err() {
                        return;
                    }
                    lock.lock().expect("the bodies' lock").building = None;
                }
            })
            .expect("the bodies' thread");
        Behind { queue, made: done }
    }
}

impl Drop for Behind {
    fn drop(&mut self) {
        let (lock, wake) = &*self.queue;
        lock.lock().expect("the bodies' lock").closed = true;
        wake.notify_all();
    }
}

impl Cast {
    /// A cast that draws every unit with `seed`'s shades and marks.
    pub fn seeded(seed: u32) -> Cast {
        Cast {
            seed: Some(seed),
            ..Cast::default()
        }
    }

    /// A cast whose bodies are built on a thread of its own, so a frame never waits on one: each
    /// is drawn from when its body's ready, in the order the units are given.
    pub fn behind() -> Cast {
        Cast {
            behind: Some(Behind::start()),
            ..Cast::default()
        }
    }

    /// The figures of `units`, each moved on `dt` seconds through its clip, with what `kit` holds.
    /// A creature is drawn on its skeleton's frame. Their bodies are built here and now.
    pub fn frame(&mut self, kit: &Kit, units: &[Unit<'_>], dt: f64) -> Vec<Figure> {
        self.frame_with(kit, None, units, dt)
    }

    /// As `frame`, but built behind where the cast is (`Cast::behind`): a unit is drawn only once
    /// its body's made, and one whose look changes keeps the body it had till its new one is.
    pub fn frame_shared(&mut self, kit: &Arc<Kit>, units: &[Unit<'_>], dt: f64) -> Vec<Figure> {
        self.frame_with(kit, Some(kit), units, dt)
    }

    fn frame_with(
        &mut self,
        kit: &Kit,
        shared: Option<&Arc<Kit>>,
        units: &[Unit<'_>],
        dt: f64,
    ) -> Vec<Figure> {
        let ids: std::collections::HashSet<i64> = units.iter().map(|u| u.id).collect();
        self.drawn.retain(|id, _| ids.contains(id));
        self.failed.retain(|id, _| ids.contains(id));
        let needs = |drawn: &HashMap<i64, Drawn>, failed: &HashMap<i64, Value>, unit: &Unit<'_>| {
            drawn.get(&unit.id).is_none_or(|d| &d.from != unit.look)
                && failed.get(&unit.id) != Some(unit.look)
        };
        match self.behind.as_ref().zip(shared) {
            None => {
                for unit in units {
                    if needs(&self.drawn, &self.failed, unit) {
                        let seed = self.seed.unwrap_or_else(|| mark_seed(unit.id));
                        match made(kit, unit.id, unit.look, unit.npc, unit.variants, seed) {
                            Some(drawn) => {
                                self.drawn.insert(unit.id, drawn);
                            }
                            None => {
                                self.drawn.remove(&unit.id);
                                self.failed.insert(unit.id, unit.look.clone());
                            }
                        }
                    }
                }
            }
            Some((behind, kit)) => {
                let looks: HashMap<i64, &Value> = units.iter().map(|u| (u.id, u.look)).collect();
                for (id, look, drawn) in behind.made.try_iter() {
                    if looks.get(&id) != Some(&&look) {
                        continue;
                    }
                    match drawn {
                        Some(drawn) => {
                            self.drawn.insert(id, drawn);
                        }
                        None => {
                            self.drawn.remove(&id);
                            self.failed.insert(id, look);
                        }
                    }
                }
                let (lock, wake) = &*behind.queue;
                let _timed = crate::timing::part("asking for bodies");
                let mut queue = lock.lock().expect("the bodies' lock");
                let building = queue.building.clone();
                queue.wanted = units
                    .iter()
                    .filter(|unit| needs(&self.drawn, &self.failed, unit))
                    .filter(|unit| building.as_ref() != Some(&(unit.id, unit.look.clone())))
                    .map(|unit| Wanted {
                        id: unit.id,
                        look: unit.look.clone(),
                        npc: unit.npc,
                        variants: unit.variants,
                        kit: kit.clone(),
                    })
                    .collect();
                if !queue.wanted.is_empty() {
                    wake.notify_one();
                }
            }
        }
        let mut out = Vec::new();
        for unit in units {
            let Some(drawn) = self.drawn.get_mut(&unit.id) else {
                continue;
            };
            let timed = crate::timing::part("posing bodies");
            let pose = drawn.play(kit, &unit.stance, unit.act, dt);
            drop(timed);
            let size = eased_size(drawn.size, unit.size, dt);
            drawn.size = size;
            if unit.hidden {
                continue;
            }
            out.push(Figure {
                stealthed: unit.stealthed,
                seed: drawn.seed,
                ..Figure::placed_at(
                    drawn.mesh.clone(),
                    &pose,
                    unit.at.map(|v| v as f32),
                    unit.yaw as f32,
                    size as f32,
                )
            });
        }
        out
    }

    /// Whether every body asked for is made or can't be: for tests, and for waiting on them.
    pub fn settled(&self) -> bool {
        self.behind.as_ref().is_none_or(|behind| {
            let queue = behind.queue.0.lock().expect("the bodies' lock");
            queue.wanted.is_empty() && queue.building.is_none()
        })
    }
}

/// The size a body's drawn at after `dt` s, from `shown` easing to `size`, 0 being 1; at once
/// when it's first drawn.
pub fn eased_size(shown: f64, size: f64, dt: f64) -> f64 {
    let size = if size > 0.0 { size } else { 1.0 };
    if shown <= 0.0 {
        return size;
    }
    let left = shown - size;
    if left.abs() < 0.001 {
        return size;
    }
    size + left * (-dt.max(0.0) / SIZE_EASE_S).exp()
}

/// The body a look's creature is drawn on, if it's a creature's other than a person's: its
/// body's skeleton is its model's own.
fn creature_body<'a>(kit: &'a Kit, look: &Look) -> Option<(String, &'a super::bodies::BodyDef)> {
    let name = look.body.strip_prefix("core:").unwrap_or(&look.body);
    let body = kit.bodies.get(name).filter(|b| b.skeleton != "humanoid")?;
    Some((body.model_of(name).to_string(), body))
}

/// Says `said` once for good, by `key`, however often it's met.
fn warn_once(key: String, said: impl FnOnce() -> String) {
    static SAID: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    let mut seen = SAID
        .get_or_init(Default::default)
        .lock()
        .expect("the warnings' lock");
    if seen.insert(key) {
        tracing::warn!("{}", said());
    }
}

/// The figure of unit `id`'s look `from`: a person's body, or a creature's on its frame, each from
/// the kit's models where it has them. None for a creature whose frame can't build it.
/// `seed` picks its own shades of its eyes and skin, and where its marks fall.
fn made(kit: &Kit, id: i64, from: &Value, npc: bool, variants: i64, seed: u32) -> Option<Drawn> {
    let mut random = seeded(look_seed(id, npc, variants));
    let native = |look: &Look, _: &super::bodies::Bodies| {
        let (model, _) = creature_body(kit, look)?;
        super::assemble::native_height(kit.models.get(&model)?, look)
    };
    let look = wanderdelve_models::recipe::resolve_recipe(from, &kit.bodies, &native, &mut random);
    let mut clips_from = None;
    let (mut body, rig, roles, items) = if let Some((name, _)) = creature_body(kit, &look) {
        // A creature is drawn from its model, and plays the clips its model names for its roles.
        let Some(model) = kit.models.get(&name) else {
            warn_once(format!("model {name}"), || {
                format!("no package has the model {name}, so {} isn't drawn", look.body)
            });
            return None;
        };
        let body = super::assemble::put_together(model, &look, &kit.bodies);
        let rig = Rig::scaled(&body.bones, body.scale);
        clips_from = Some(name);
        let roles = super::clips::model_roles(model)
            .unwrap_or_default()
            .iter()
            .map(|(role, clip)| (interned(role), Some(interned(clip))))
            .collect();
        (body, rig, Some(roles), Vec::new())
    } else {
        // Only people and creatures on a person's skeleton hold things, and they're all built on
        // the same bodies, held upright as they stand.
        let items = super::weapons::items_from(&look, &kit.weapons);
        let colored = wanderdelve_models::bodies::colored(&look, &kit.bodies);
        // A person's put together from the model of their body type, without what it doesn't
        // offer.
        let id = wanderdelve_models::offers::person_model(&look.people, &look.body_type)
            .unwrap_or_else(|| "person-broad".to_string());
        let id = id.as_str();
        let Some(model) = kit.models.get(id) else {
            warn_once(format!("model {id}"), || {
                format!("no package has the model {id}, so its people aren't drawn")
            });
            return None;
        };
        for missing in wanderdelve_models::offers::unoffered(model, &colored) {
            warn_once(format!("{id} {missing}"), || {
                format!("{id} doesn't offer {missing}, so it's left off")
            });
        }
        let body = super::assemble::put_together(model, &colored, &kit.bodies);
        let mut rig = Rig::new(&body.bones, &look);
        if let Some(baked) = &kit.baked {
            rig = rig.upright(baked);
        }
        (body, rig, None, items)
    };
    super::vary::vary(&mut body, &look, &kit.bodies, seed);
    Some(Drawn {
        seed,
        from: from.clone(),
        mesh: Arc::new(FigureMesh::holding(&body, &items, !look.sheathed)),
        rig,
        look,
        roles,
        clips_from,
        clips: HashMap::new(),
        playing: String::new(),
        time: 0.0,
        once: false,
        acting: None,
        stood: None,
        fading: None,
        size: 0.0,
    })
}

/// The clips a person moving each way plays, walking and running, and running with the weapon
/// `drawn`, if any: a two-handed one's carried, a one-handed one held low.
fn gait(walking: bool, way: Way, drawn: &str) -> &'static str {
    match (walking, way, drawn) {
        (false, Way::Ahead, "twoHanded") => return "Run_Fwd_Carry_Loop",
        (false, Way::Left, "twoHanded") => return "Run_Left_Carry_Loop",
        (false, Way::Right, "twoHanded") => return "Run_Right_Carry_Loop",
        (false, Way::Back, "twoHanded") => return "Run_Back_Carry_Loop",
        (false, Way::Ahead, "oneHanded") => return "Run_Fwd_Armed_Loop",
        (false, Way::Left, "oneHanded") => return "Run_Left_Armed_Loop",
        (false, Way::Right, "oneHanded") => return "Run_Right_Armed_Loop",
        (false, Way::Back, "oneHanded") => return "Run_Back_Armed_Loop",
        _ => {}
    }
    match (walking, way) {
        (true, Way::Ahead) => "Walk_Loop",
        (true, Way::Left) => "Walk_Left_Loop",
        (true, Way::Right) => "Walk_Right_Loop",
        (true, Way::Back) => "Walk_Back_Loop",
        (false, Way::Ahead) => "Run_Fwd_Loop",
        (false, Way::Left) => "Run_Left_Loop",
        (false, Way::Right) => "Run_Right_Loop",
        (false, Way::Back) => "Run_Back_Loop",
    }
}

/// The clip a person sneaks with, walking or running, going `way`.
fn sneak(way: Way) -> &'static str {
    match way {
        Way::Ahead => "Sneak_Fwd_Loop",
        Way::Left => "Sneak_Left_Loop",
        Way::Right => "Sneak_Right_Loop",
        Way::Back => "Sneak_Back_Loop",
    }
}

/// `name` kept for good, once whatever its first use: a role's or clip's name from a model, of
/// which there are few, so they're named as the frames' own are.
fn interned(name: &str) -> &'static str {
    static NAMES: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<&'static str>>> =
        std::sync::OnceLock::new();
    let mut names = NAMES
        .get_or_init(Default::default)
        .lock()
        .expect("the names' lock");
    match names.get(name) {
        Some(n) => n,
        None => {
            let kept: &'static str = Box::leak(name.to_string().into_boxed_str());
            names.insert(kept);
            kept
        }
    }
}

/// The clip a creature plays for `stance`, by its roles, and whether it plays once: its death's,
/// its walk's or run's on the move, its flight's in the air, else its idle's.
fn creature_clip(roles: &Roles, stance: &Stance) -> (&'static str, bool) {
    let idle = role(roles, "idle").unwrap_or("Idle_Loop");
    if stance.dead {
        return (role(roles, "death").unwrap_or(idle), true);
    }
    let clip = if stance.speed > 0.0 {
        role(roles, if stance.walking { "walk" } else { "run" })
    } else if stance.airborne {
        role(roles, "fly")
    } else {
        None
    };
    (clip.unwrap_or(idle), false)
}

/// The swings that take the whole body even on the move: kicks and spins.
const WHOLE_BODY: [&str; 3] = ["kick", "spinningKick", "spinningAttack"];

/// What a body does for a role it has no clip of its own for: the nearest it might have, nearest
/// first.
fn nearest(role: &str) -> &'static [&'static str] {
    match role {
        "bigAttack" | "spinningAttack" | "shieldBash" | "groundSlam" => &["bigAttack", "attack"],
        "spinningKick" => &["kick", "attack"],
        "offhandAttack" => &["punch", "attack"],
        "stab" | "kick" | "punch" | "dualAttack" => &["attack"],
        "released" => &["bigAttack", "attack"],
        "shoot" | "pray" | "breath" => &["cast", "battleCry", "attack"],
        "cast" => &["battleCry", "attack"],
        "battleCry" | "channel" => &["cast"],
        _ => &[],
    }
}

impl Drawn {
    /// The clip its body has for a role, if any: what a person holds a spell or draws back a
    /// swing with goes by name.
    fn role_clip(&self, what: &str) -> Option<&'static str> {
        match &self.roles {
            Some(roles) => role(roles, what),
            None if what == "channel" => Some("Spell_Simple_Idle_Loop"),
            None => role_clips(&self.look)
                .get(what)
                .copied()
                .or((what == "windup").then_some("Sword_Idle")),
        }
    }

    /// The clip it plays for `act`, or None once that's over, or for one its body has nothing
    /// like.
    fn act_clip(&mut self, kit: &Kit, act: Act) -> Option<&'static str> {
        let names: Vec<&str> = std::iter::once(&act.role)
            .chain(nearest(act.role))
            .filter_map(|role| self.role_clip(role))
            .collect();
        let name = names.into_iter().find(|name| self.clip(kit, name).is_some())?;
        let clip = self.clip(kit, name)?;
        (act.looped || act.since < clip.duration).then_some(name)
    }

    /// Its clip `name`, made the first time it's asked for.
    fn clip(&mut self, kit: &Kit, name: &str) -> Option<&Clip> {
        if !self.clips.contains_key(name) {
            let model = self.clips_from.as_ref().and_then(|m| kit.models.get(m));
            let clip = if let Some(model) = model {
                self.rig.model_clip(model, name)
            } else {
                kit.baked.as_ref().and_then(|b| self.rig.clip(b, name))
            };
            self.clips.insert(name.to_string(), clip);
        }
        self.clips[name].as_ref()
    }

    /// Plays on `dt` seconds and gives its bones' pose: how it moves, with `act` over it. A
    /// person on the move acts above the waist and their legs carry on, but for a kick or spin,
    /// which takes all of them. One swimming just swims, as no clip's made for lying in the water.
    fn play(&mut self, kit: &Kit, stance: &Stance, act: Option<Act>, dt: f64) -> Vec<[f32; 16]> {
        let mut stood = self.moved(kit, stance, dt);
        let act = act
            .filter(|_| !stance.dead && (!stance.swimming || self.roles.is_some()))
            .and_then(|act| Some((act, self.act_clip(kit, act)?)));
        let busy = stance.speed > 0.0 || stance.airborne;
        let whole =
            self.roles.is_some() || !busy || act.is_some_and(|(act, _)| WHOLE_BODY.contains(&act.role));
        let acting = act.map(|(act, _)| Acting { go: act.go, whole });
        if acting != self.acting {
            let was = self.acting;
            self.fading = self.stood.take().map(|from| Fading {
                from,
                gone: 0.0,
                length: if acting.is_some() {
                    INTO_ACT_S
                } else {
                    OUT_OF_ACT_S
                },
                legs: [was, acting].iter().flatten().any(|a| a.whole),
            });
            self.acting = acting;
        }
        let arms: Vec<bool> = self.rig.bones.iter().map(|b| above_waist(&b.name)).collect();
        if let Some((act, name)) = act
            && let Some(clip) = self.clips.get(name).and_then(Option::as_ref)
        {
            let doing = self.rig.stood(Some(clip), act.since.max(0.0));
            stood.toward(&doing, |i| f64::from(u8::from(whole || arms[i])));
        }
        if let Some(fading) = &mut self.fading {
            fading.gone += dt;
            let left = 1.0 - fading.gone / fading.length;
            stood.toward(&fading.from, |i| if fading.legs || arms[i] { left } else { 0.0 });
            if left <= 0.0 {
                self.fading = None;
            }
        }
        let pose = self.rig.skin(&stood);
        self.stood = Some(stood);
        pose
    }

    /// Plays the clip for `stance` on `dt` seconds, as others.js's animate does, and gives how its
    /// bones stand.
    fn moved(&mut self, kit: &Kit, stance: &Stance, dt: f64) -> Stood {
        let idle = self
            .roles
            .as_ref()
            .and_then(|r| role(r, "idle"))
            .unwrap_or("Idle_Loop");
        let (name, once) = if let Some(roles) = &self.roles {
            creature_clip(roles, stance)
        } else if stance.dead {
            (
                role_clips(&self.look).get("death").copied().unwrap_or("Death01"),
                true,
            )
        } else if stance.swimming {
            (
                if stance.speed > 0.0 {
                    "Swim_Fwd_Loop"
                } else {
                    "Swim_Idle_Loop"
                },
                false,
            )
        } else if stance.airborne {
            ("Jump_Loop", false)
        } else if stance.speed > 0.0 && stance.sneaking {
            (sneak(stance.way), false)
        } else if stance.speed > 0.0 {
            let drawn = if self.look.sheathed {
                "unarmed"
            } else {
                attack_group(&self.look.weapon)
            };
            (gait(stance.walking, stance.way, drawn), false)
        } else if stance.sitting {
            ("Sit_Ground_Idle_Loop", false)
        } else if stance.using {
            ("Use_Object_Loop", false)
        } else if stance.turning != 0 {
            (
                if stance.turning > 0 {
                    "Turn_Left_Loop"
                } else {
                    "Turn_Right_Loop"
                },
                false,
            )
        } else {
            ("Idle_Loop", false)
        };
        // A clip it hasn't got leaves it standing.
        let name = if self.clip(kit, name).is_some() {
            name
        } else {
            idle
        };
        self.clip(kit, name);
        if self.playing != name {
            self.playing = name.to_string();
            self.time = 0.0;
            self.once = once;
        }
        let rig = &self.rig;
        let Some(clip) = self.clips.get(name).and_then(Option::as_ref) else {
            return rig.stood(None, 0.0);
        };
        self.time += dt * stride_rate(clip, rig, stance.speed);
        if self.once {
            // Played once, it holds its last frame.
            self.time = self.time.min(clip.duration - 1e-6);
        }
        rig.stood(Some(clip), self.time)
    }
}
