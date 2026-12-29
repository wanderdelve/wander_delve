//! Plays what's seen as abilities are used, a port of the old client's `abilities/stage.js`: each
//! `Used` the server sends runs its ability's timeline (`timeline.rs`) from that moment, on the
//! units as they're drawn, and a `Stopped` cuts it short. Particle visuals let particles go into
//! the renderer's field; shapes, projectiles' bolts, areas and auras come as they're drawn.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::Color32;
use glam::Vec3;
use wanderdelve_protocol::messages::UsedFromServer;
use wanderdelve_render::characters::cast::Act;
use wanderdelve_render::particles::{Emitted, ParticleSpec, Particles, SharedParticles};
use wanderdelve_render::shapes::{
    AREA_OPACITY, AREA_S, DECALS, Mesh, ShapeSpec, SharedShapes, area, disc, fade_at,
};

use crate::looks::{AbilityLook, ChannelLook, Looks, SoundLook, Visual};
use crate::scene::Scene;
use crate::timeline::{Event, MELEE_FT, MELEE_STRIKE_S, On, Timeline, timeline};

/// How high a unit's chest is over its feet, in feet, till bodies are drawn.
pub const CHEST_FT: f32 = 3.5;
/// How tall a unit is, for what's sized or raised by it, till bodies are drawn.
pub const UNIT_FT: f32 = 6.0;
/// How long a status-long aura takes to come in and to fade out, in seconds.
const AURA_IN_S: f64 = 0.25;
const AURA_OUT_S: f64 = 0.3;
/// How many lets-go a lasting effect keeps, to fade them out.
const MOST_EMITTED: usize = 64;
/// How long an attack's or cast's clip is remembered, in seconds: longer than any plays.
const LONGEST_CLIP_S: f64 = 10.0;

/// An ability being played.
struct Run {
    caster: i64,
    target: Option<i64>,
    spot: Option<Vec3>,
    began: f64,
    line: Timeline,
    next: usize,
    /// Each run's own, for what it holds.
    id: u64,
    /// Whether it's a plain swing, not an ability.
    plain: bool,
}

/// What someone's body is doing, as the last ability they used has it.
struct Acting {
    act: Act,
    /// The run it's from.
    run: u64,
    /// When its clip started, and how fast it plays.
    began: f64,
    speed: f64,
    /// Till when it carries on over what else they do: a hold till it ends, and an ability's
    /// attack till it lands.
    keeps: f64,
}

/// Who and what an event that's fired belongs to: its run's caster, target and spot, when the
/// run began and when the event's due, the run's id, and whether it's a plain swing.
#[derive(Debug, Clone, Copy)]
struct Fired {
    caster: i64,
    target: Option<i64>,
    spot: Option<Vec3>,
    began: f64,
    at: f64,
    id: u64,
    /// When the run's cast or channel ends, for what it holds.
    cast_ends: f64,
    plain: bool,
}

/// An ability's own sounds play at this share of their volume.
pub const ABILITY_GAIN: f64 = 0.5;

/// A sound to start, as the stage hears an event's due.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub sound: crate::sounds::Sound,
    /// Where it's from, in feet.
    pub at: [f64; 3],
    /// Your own, which is the last to be dropped when too many play.
    pub mine: bool,
    pub delay: f64,
    pub looped: bool,
    /// The run whose cast or channel holds it, which fades it as it ends.
    pub held_by: Option<u64>,
}

/// Where an emitter lets particles go from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// On a unit as it's drawn, this far up.
    On(i64, f32),
    /// Where something thrown is.
    Flying {
        from: Vec3,
        to: Target,
        began: f64,
        until: f64,
    },
    At(Vec3),
}

/// What a thrown thing flies to: a unit's chest, or a spot.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    Unit(i64),
    Spot(Vec3),
}

/// Who has which status, from whom: what a status-long aura's for.
pub type AuraKey = (i64, String, i64);

/// What makes a visual a status-long aura: whose it is, and when it started to end.
#[derive(Debug, Clone, PartialEq)]
struct Lasting {
    key: AuraKey,
    ending: Option<f64>,
}

/// A particle visual playing.
struct Emitter {
    spec: ParticleSpec,
    colors: [[f32; 3]; 2],
    place: Place,
    way: Vec3,
    floor: Option<f32>,
    began: f64,
    /// How long it lets go, at its rate.
    length: f64,
    sent: usize,
    emitted: Vec<Emitted>,
    /// The run whose cast or channel it lasts for, if any.
    held_by: Option<u64>,
    lasting: Option<Lasting>,
}

/// A shape visual playing: where it stands, and where a beam reaches to.
struct Showing {
    spec: ShapeSpec,
    colors: [[f32; 3]; 2],
    scale: f32,
    place: Place,
    to: Option<Place>,
    /// Which way it faces, as a turn round up.
    yaw: f32,
    began: f64,
    held_by: Option<u64>,
    /// A decal's meshes, laid over the ground where it started.
    draped: Vec<Arc<Mesh>>,
    lasting: Option<Lasting>,
}

/// What an area effect covers, shown for a moment.
struct Covering {
    mesh: Arc<Mesh>,
    center: Vec3,
    turn: f32,
    color: [f32; 3],
    began: f64,
}

/// The ground's height at (x, z), or None where it isn't known.
pub type Heights = Box<dyn Fn(f32, f32) -> Option<f32>>;

/// Everything playing, and the particles they've let go and the shapes they show, which the
/// renderer draws.
pub struct Stage {
    runs: Vec<Run>,
    emitters: Vec<Emitter>,
    showing: Vec<Showing>,
    covering: Vec<Covering>,
    /// The ground's height at a place, for what's laid over it, or None where it isn't known.
    pub height: Option<Heights>,
    pub particles: SharedParticles,
    pub shapes: SharedShapes,
    next_id: u64,
    /// The sounds to start, since play last took them.
    pub heard: Vec<Heard>,
    /// The runs whose held sounds are to fade, since play last took them.
    pub hushed: Vec<u64>,
    /// The runs holding sounds, and when their casts end.
    holding: Vec<(u64, f64)>,
    /// What everyone's bodies are doing, by unit.
    acting: HashMap<i64, Acting>,
    /// The class each unit used each ability from, as they last did, to find an effect area's look.
    classes: HashMap<(i64, String), String>,
    /// The effect areas whose `area` visuals have been started, by id, and those to start once
    /// they land.
    areas_seen: std::collections::HashSet<i64>,
    landing: Vec<Landing>,
}

/// An effect area's `area` visuals, to play over it from when it lands, for as long as it lasts.
struct Landing {
    lands: f64,
    from: i64,
    follows: i64,
    at: Vec3,
    lasts: f64,
    visuals: Vec<Visual>,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            runs: Vec::new(),
            emitters: Vec::new(),
            showing: Vec::new(),
            covering: Vec::new(),
            height: None,
            particles: Arc::new(Mutex::new(Particles::default())),
            shapes: Arc::new(Mutex::new(Vec::new())),
            next_id: 0,
            heard: Vec::new(),
            hushed: Vec::new(),
            holding: Vec::new(),
            acting: HashMap::new(),
            classes: HashMap::new(),
            areas_seen: Default::default(),
            landing: Vec::new(),
        }
    }
}

fn rgb(c: Color32) -> [f32; 3] {
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]
}

fn vec(at: [f64; 3]) -> Vec3 {
    Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32)
}

/// Where a unit's drawn, its feet, or None for one that isn't near.
fn feet(scene: &Scene, id: i64) -> Option<Vec3> {
    scene.unit(id).map(|c| vec(scene.shown_at(c)))
}

impl Stage {
    /// Whether anything's playing.
    pub fn busy(&self) -> bool {
        !self.runs.is_empty()
            || !self.emitters.is_empty()
            || !self.showing.is_empty()
            || !self.covering.is_empty()
    }

    /// Starts playing what's seen as someone uses an ability, now, as the server says they did:
    /// with the cast time and channel it says.
    pub fn used(&mut self, m: &UsedFromServer, looks: &Looks, scene: &Scene) {
        self.classes.insert((m.id, m.ability.clone()), m.class.clone());
        let Some(look) = looks.ability(&m.class, &m.ability) else {
            return;
        };
        let mut look = look.clone();
        look.cast_time = m.cast_time;
        if !m.animation.is_empty() {
            look.animation = m.animation.clone();
        }
        if let Some(c) = &m.channel {
            look.channel = Some(ChannelLook {
                duration: c.duration,
                ticks: c.ticks,
            });
        }
        let target = (m.target != 0).then_some(m.target);
        // Its sounds on conditions are judged now, from what this client's been sent.
        let mine = scene.you.as_ref().is_some_and(|you| you.id == m.id);
        let facts = crate::sound_conditions::Facts {
            mine,
            on_self: scene.unit(m.id).map_or_else(Default::default, |c| {
                crate::sound_conditions::stacks_from(&c.statuses, m.id)
            }),
            on_target: target
                .and_then(|t| scene.unit(t))
                .map_or_else(Default::default, |c| {
                    crate::sound_conditions::stacks_from(&c.statuses, m.id)
                }),
            resources: if mine {
                scene.resources.clone()
            } else {
                Default::default()
            },
            max: if mine {
                scene.max_resources.clone()
            } else {
                Default::default()
            },
        };
        look.sounds = crate::sound_conditions::sounds_heard(&look.sounds, &facts);
        self.run(m.id, target, m.spot.map(vec), &look, scene, false);
    }

    /// Readies an effect area's ability's `area` visuals, as the server tells of it, to play over
    /// it from when it lands for as long as it lasts: once, however often it's told of.
    pub fn area(
        &mut self,
        m: &wanderdelve_protocol::messages::EffectAreaFromServer,
        looks: &Looks,
        now: f64,
    ) {
        if !self.areas_seen.insert(m.id) {
            return;
        }
        let class = self
            .classes
            .get(&(m.from, m.ability.clone()))
            .cloned()
            .unwrap_or_default();
        let Some(look) = looks.ability(&class, &m.ability) else {
            return;
        };
        let visuals: Vec<Visual> = look
            .visuals
            .iter()
            .filter(|v| v.when == "area")
            .cloned()
            .collect();
        if visuals.is_empty() {
            return;
        }
        self.landing.push(Landing {
            lands: now + m.warning,
            from: m.from,
            follows: m.follows,
            at: vec(m.at),
            lasts: (m.lasts - m.warning).max(0.0),
            visuals,
        });
    }

    /// Starts the `area` visuals of the effect areas landed by now.
    fn land_areas(&mut self, scene: &Scene) {
        let now = scene.now();
        let (due, waiting): (Vec<Landing>, Vec<Landing>) =
            self.landing.drain(..).partition(|l| l.lands <= now);
        self.landing = waiting;
        for l in due {
            for visual in l.visuals {
                let colors = match visual.colors.as_slice() {
                    [main, trim] => [crate::looks::color(main), crate::looks::color(trim)],
                    _ => [Color32::WHITE; 2],
                };
                let by = Fired {
                    caster: l.from,
                    target: (l.follows != 0).then_some(l.follows),
                    spot: Some(l.at),
                    began: now,
                    at: now,
                    id: 0,
                    cast_ends: now,
                    plain: false,
                };
                let on = if l.follows != 0 { On::Target } else { On::Ground };
                let scale = visual.scale.unwrap_or(1.0);
                self.fire(
                    scene,
                    by,
                    Event::Visual {
                        on,
                        colors,
                        scale,
                        duration: Some(l.lasts),
                        visual,
                    },
                );
            }
        }
    }

    /// Starts playing a plain swing, one that isn't an ability, as the server says someone swung
    /// at `target`: an attack, with its trail and sound `swing`.
    pub fn swung(&mut self, caster: i64, target: i64, scene: &Scene, swing: &str) {
        let look = AbilityLook {
            id: "swing".into(),
            name: "swing".into(),
            target: "enemy".into(),
            school: "physical".into(),
            range: serde_json::Value::String("melee".into()),
            animation: "attack".into(),
            sounds: vec![SoundLook {
                sound: crate::sounds::Sound {
                    volume: 0.5,
                    pitch_variation: 0.08,
                    ..crate::sounds::Sound::named(swing)
                },
                when: "launch".into(),
                on: None,
                delay: 0.0,
                looped: false,
                if_all: None,
                if_mine: None,
                if_not_mine: None,
            }],
            ..AbilityLook::default()
        };
        self.run(caster, (target != 0).then_some(target), None, &look, scene, true);
    }

    /// Starts `look`'s timeline from `caster` now, at `target` or `spot`.
    fn run(
        &mut self,
        caster: i64,
        target: Option<i64>,
        spot: Option<Vec3>,
        look: &AbilityLook,
        scene: &Scene,
        plain: bool,
    ) {
        let from = feet(scene, caster);
        let to = target.and_then(|t| feet(scene, t)).or(spot);
        let distance = match (from, to) {
            (Some(a), Some(b)) => a.distance(b) as f64,
            _ => MELEE_FT,
        };
        self.next_id += 1;
        self.runs.push(Run {
            caster,
            target,
            spot,
            began: scene.now(),
            line: timeline(look, distance),
            next: 0,
            id: self.next_id,
            plain,
        });
    }

    /// What someone's body is doing at `now`, as the abilities and swings they've used have it.
    pub fn act(&self, id: i64, now: f64) -> Option<Act> {
        let a = self.acting.get(&id)?;
        (!a.act.looped || now < a.keeps).then(|| Act {
            since: ((now - a.began) * a.speed).max(0.0),
            ..a.act
        })
    }

    /// Delays what `caster`'s casting by `seconds`, as a hit pushes it back: it lets go later, and
    /// what it holds lasts as long. A channel cut short ends with a `Stopped` instead.
    pub fn pushed(&mut self, caster: i64, seconds: f64, now: f64) {
        let mut ids = Vec::new();
        for r in &mut self.runs {
            if r.caster == caster && !r.plain && now - r.began < r.line.launch {
                r.began += seconds;
                ids.push(r.id);
            }
        }
        for (id, ends) in &mut self.holding {
            if ids.contains(id) {
                *ends += seconds;
            }
        }
        for a in self.acting.values_mut() {
            if ids.contains(&a.run) {
                a.keeps += seconds;
            }
        }
        for e in &mut self.emitters {
            if e.held_by.is_some_and(|h| ids.contains(&h)) {
                e.length += seconds;
            }
        }
    }

    /// Cuts short what `caster`'s casting or channelling: what it holds fades, and what it's let go
    /// already carries on.
    pub fn stopped(&mut self, caster: i64, now: f64) {
        let cut: Vec<u64> = self
            .runs
            .iter()
            .filter(|r| r.caster == caster && now - r.began < r.line.cast_ends)
            .map(|r| r.id)
            .collect();
        self.runs.retain(|r| !cut.contains(&r.id));
        self.acting.retain(|_, a| !cut.contains(&a.run));
        self.holding.retain(|(id, _)| {
            let held = cut.contains(id);
            if held {
                self.hushed.push(*id);
            }
            !held
        });
        self.showing
            .retain(|s| !s.held_by.is_some_and(|id| cut.contains(&id)));
        let mut particles = self.particles.lock().expect("particles");
        self.emitters.retain(|e| {
            let held = e.held_by.is_some_and(|id| cut.contains(&id));
            if held {
                for &emitted in &e.emitted {
                    particles.fade_out(emitted);
                }
            }
            !held
        });
    }

    /// Plays on to `scene`'s now: fires what's due, and lets go what's due of each emitter.
    pub fn frame(&mut self, scene: &Scene) {
        self.land_areas(scene);
        let now = scene.now();
        let mut particles = self.particles.lock().expect("particles");
        particles.time = now as f32;
        let mut fired = Vec::new();
        for run in &mut self.runs {
            while let Some(e) = run.line.events.get(run.next)
                && run.began + e.at <= now
            {
                let fired_by = Fired {
                    caster: run.caster,
                    target: run.target,
                    spot: run.spot,
                    began: run.began,
                    at: run.began + e.at,
                    id: run.id,
                    cast_ends: run.began + run.line.cast_ends,
                    plain: run.plain,
                };
                fired.push((fired_by, e.event.clone()));
                run.next += 1;
            }
        }
        self.runs.retain(|r| now - r.began < r.line.duration);
        self.acting
            .retain(|_, a| now < a.keeps || (!a.act.looped && now - a.began < LONGEST_CLIP_S));
        // What a cast or channel holds fades as it ends.
        let hushed = &mut self.hushed;
        self.holding.retain(|(id, ends)| {
            let over = *ends <= now;
            if over {
                hushed.push(*id);
            }
            !over
        });
        drop(particles);
        for (by, event) in fired {
            self.fire(scene, by, event);
        }
        let mut particles = self.particles.lock().expect("particles");
        self.emitters.retain_mut(|e| {
            let Some(from) = where_is(scene, e.place, now) else {
                return false;
            };
            let played = now - e.began;
            let due = match &e.lasting {
                // As it ends, what it's let go fades.
                Some(Lasting { ending: Some(_), .. }) => {
                    for &emitted in &e.emitted {
                        particles.fade_out(emitted);
                    }
                    return false;
                }
                // For as long as it's wanted: on at its rate, or its count again as the last die.
                Some(_) if e.spec.rate > 0.0 => (e.spec.count + (e.spec.rate * played).floor()) as usize,
                Some(_) => (e.spec.count * (1.0 + (played / e.spec.lifetime.max(0.5)).floor())) as usize,
                None if e.length > 0.0 => e.spec.due_by(played / e.length),
                None => e.spec.due_by(1.0),
            };
            if due > e.sent {
                e.emitted
                    .push(particles.emit(&e.spec, due - e.sent, from, e.colors, e.way, e.floor));
                if e.emitted.len() > MOST_EMITTED {
                    e.emitted.remove(0);
                }
                e.sent = due;
            }
            e.lasting.is_some() || played < e.length
        });
        drop(particles);
        let mut drawn = Vec::new();
        self.showing.retain(|s| {
            let length = s.spec.duration.max(0.02);
            let played = now - s.began;
            // A status-long one plays on, coming in and fading out; the rest play out once.
            let (u, seen) = match &s.lasting {
                Some(l) => {
                    let left = l.ending.map_or(1.0, |t| 1.0 - (now - t) / AURA_OUT_S);
                    if left <= 0.0 {
                        return false;
                    }
                    (
                        (played / length).min(1.0) as f32,
                        ((played / AURA_IN_S).min(1.0) * left) as f32,
                    )
                }
                None if played >= length => return false,
                None => {
                    let u = (played / length) as f32;
                    (u, fade_at(&s.spec.fade, u))
                }
            };
            let Some(at) = where_is(scene, s.place, now) else {
                return false;
            };
            let to = s.to.and_then(|p| where_is(scene, p, now));
            if !s.draped.is_empty() {
                drawn.extend(s.spec.decal_draws(played as f32, seen, at, &s.draped, s.colors));
                return true;
            }
            let turn = glam::Quat::from_rotation_y(s.yaw);
            drawn.extend(
                s.spec
                    .draws(u, played as f32, seen, at, to, turn, UNIT_FT, s.scale, s.colors),
            );
            true
        });
        self.covering.retain(|c| {
            let u = ((now - c.began) / AREA_S) as f32;
            if u >= 1.0 {
                return false;
            }
            drawn.push(area(
                c.mesh.clone(),
                c.center,
                c.turn,
                c.color,
                AREA_OPACITY * (1.0 - u),
            ));
            true
        });
        *self.shapes.lock().expect("shapes") = drawn;
    }

    /// Plays a status's aura once on `unit` as it lands, unless it lasts as long as the status,
    /// which `auras` keeps.
    pub fn status_on(&mut self, unit: i64, class: &str, status: &str, looks: &Looks, scene: &Scene) {
        let Some(aura) = looks.status(class, status).and_then(|s| s.aura.clone()) else {
            return;
        };
        if aura.effect.is_empty() || aura.duration.as_str() == Some("status") {
            return;
        }
        self.aura(scene, unit, aura, None);
    }

    /// Keeps the auras that last as long as a status in step with who has what, however each came
    /// or went: a status landing or ending, or someone coming into sight or going out of it.
    pub fn auras(&mut self, scene: &Scene, looks: &Looks) {
        let mut wanted = Vec::new();
        for c in scene.you.iter().chain(scene.near.values()) {
            for held in &c.statuses {
                let aura = looks
                    .status(&held.class, &held.status)
                    .and_then(|s| s.aura.as_ref());
                if let Some(aura) =
                    aura.filter(|a| !a.effect.is_empty() && a.duration.as_str() == Some("status"))
                {
                    wanted.push(((c.id, held.status.clone(), held.from), aura.clone()));
                }
            }
        }
        let now = scene.now();
        let ends = |lasting: &mut Option<Lasting>| {
            if let Some(l) = lasting
                && l.ending.is_none()
                && !wanted.iter().any(|(key, _)| *key == l.key)
            {
                l.ending = Some(now);
            }
        };
        self.emitters.iter_mut().for_each(|e| ends(&mut e.lasting));
        self.showing.iter_mut().for_each(|s| ends(&mut s.lasting));
        let shown = |key: &AuraKey| {
            let live = |l: &Option<Lasting>| l.as_ref().is_some_and(|l| l.key == *key && l.ending.is_none());
            self.emitters.iter().any(|e| live(&e.lasting)) || self.showing.iter().any(|s| live(&s.lasting))
        };
        let new: Vec<_> = wanted.into_iter().filter(|(key, _)| !shown(key)).collect();
        for (key, aura) in new {
            self.aura(scene, key.0, aura, Some(key));
        }
    }

    /// Plays an aura on `unit`, following it unless it says not to, in its own colours or white;
    /// status-long for `key`'s status, or once.
    fn aura(&mut self, scene: &Scene, unit: i64, mut aura: Visual, key: Option<AuraKey>) {
        let colors = match aura.colors.as_slice() {
            [main, trim] => [crate::looks::color(main), crate::looks::color(trim)],
            _ => [Color32::WHITE; 2],
        };
        aura.params
            .entry("follow")
            .or_insert(serde_json::Value::Bool(true));
        let scale = aura.scale.unwrap_or(1.0);
        let duration = aura.duration.as_f64();
        let (emitters, showing) = (self.emitters.len(), self.showing.len());
        let by = Fired {
            caster: unit,
            target: Some(unit),
            spot: None,
            began: scene.now(),
            at: scene.now(),
            id: 0,
            cast_ends: scene.now(),
            plain: false,
        };
        let on = aura
            .on
            .as_deref()
            .filter(|o| *o == "ground")
            .map_or(On::Caster, |_| On::Ground);
        self.fire(
            scene,
            by,
            Event::Visual {
                on,
                colors,
                scale,
                duration,
                visual: aura,
            },
        );
        if let Some(key) = key {
            let lasting = Some(Lasting { key, ending: None });
            self.emitters[emitters..]
                .iter_mut()
                .for_each(|e| e.lasting = lasting.clone());
            self.showing[showing..]
                .iter_mut()
                .for_each(|s| s.lasting = lasting.clone());
        }
    }

    fn fire(&mut self, scene: &Scene, by: Fired, event: Event) {
        let Fired {
            caster,
            target,
            spot,
            began,
            at,
            id,
            cast_ends,
            plain,
        } = by;
        let unit_of = |on: On| {
            if on == On::Caster {
                caster
            } else {
                target.unwrap_or(caster)
            }
        };
        let yaw = scene.unit(caster).map_or(0.0, |c| c.yaw as f32);
        let ahead = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        match event {
            Event::Clip {
                role,
                speed,
                strikes,
                until,
            } => {
                let holds = until.is_some();
                // What else they do doesn't break a cast, nor a plain swing an ability's attack
                // before it lands.
                if let Some(a) = self.acting.get(&caster)
                    && a.run != id
                    && at < a.keeps
                    && if a.act.looped { !holds } else { plain }
                {
                    return;
                }
                // However fast it plays, its blow lands when the hit does.
                let starts = strikes.map_or(at, |s| at + s - MELEE_STRIKE_S / speed);
                let lands = if plain { at } else { at + strikes.unwrap_or(0.0) };
                self.next_id += 1;
                self.acting.insert(
                    caster,
                    Acting {
                        act: Act {
                            go: self.next_id,
                            role,
                            since: 0.0,
                            looped: holds,
                        },
                        run: id,
                        began: starts,
                        speed,
                        keeps: until.map_or(lands, |u| began + u),
                    },
                );
            }
            Event::Visual {
                on,
                colors,
                scale,
                duration,
                visual,
            } => {
                let Some(mut spec) = ParticleSpec::of(&visual.effect, &visual.params, scale) else {
                    let unit = unit_of(on);
                    let held = duration.is_some() && visual.duration.as_str() == Some("cast");
                    self.show(
                        scene,
                        &visual,
                        on,
                        unit,
                        caster,
                        spot,
                        colors,
                        scale,
                        duration,
                        at,
                        held.then_some(id),
                    );
                    return;
                };
                // A held one lets go for as long as the cast lasts.
                if let Some(d) = duration
                    && spec.rate > 0.0
                {
                    spec.duration = d;
                }
                let place = match on {
                    On::Ground => match spot.or_else(|| feet(scene, unit_of(on))) {
                        Some(p) => Place::At(p),
                        None => return,
                    },
                    _ => {
                        let up = if spec.at == "chest" { CHEST_FT } else { 0.0 };
                        // Particles follow who they're on unless they say not to.
                        let follows = visual
                            .params
                            .get("follow")
                            .and_then(|f| f.as_bool())
                            .unwrap_or(true);
                        let unit = unit_of(on);
                        match (follows, feet(scene, unit)) {
                            (true, Some(_)) => Place::On(unit, up),
                            (false, Some(p)) => Place::At(p + Vec3::Y * up),
                            _ => return,
                        }
                    }
                };
                let floor = match place {
                    Place::At(p) if on == On::Ground => Some(p.y),
                    _ => feet(scene, unit_of(on)).map(|p| p.y),
                };
                let held = duration.is_some() && visual.duration.as_str() == Some("cast");
                self.start(spec, colors, place, ahead, floor, at, held.then_some(id));
            }
            Event::Projectile {
                until,
                trails,
                visual,
                colors,
                scale,
            } => {
                let Some(from) = feet(scene, caster) else {
                    return;
                };
                let to = match (target, spot) {
                    (Some(t), _) => Target::Unit(t),
                    (None, Some(s)) => Target::Spot(s),
                    _ => return,
                };
                let flying = Place::Flying {
                    from: from + Vec3::Y * CHEST_FT,
                    to,
                    began: at,
                    until: began + until,
                };
                if let Some(mut spec) = ShapeSpec::of(&visual.effect, &visual.params) {
                    spec.duration = until - (at - began);
                    self.showing.push(Showing {
                        spec,
                        colors: [rgb(colors[0]), rgb(colors[1])],
                        scale: scale as f32,
                        place: flying,
                        to: None,
                        yaw,
                        began: at,
                        held_by: None,
                        draped: Vec::new(),
                        lasting: None,
                    });
                }
                for (visual, colors) in trails {
                    trail(self, &visual, colors, flying, ahead, at);
                }
            }
            Event::Area {
                radius,
                cone,
                around,
                colors,
            } => {
                let center = match around.as_str() {
                    "ground" => spot.or_else(|| target.and_then(|t| feet(scene, t))),
                    "target" => target.and_then(|t| feet(scene, t)),
                    _ => feet(scene, caster),
                };
                let Some(center) = center else {
                    return;
                };
                let sweep = cone.map_or(std::f32::consts::TAU, |c| (c as f32).to_radians());
                // Along +x, turned to where the caster faces.
                let turn = yaw - std::f32::consts::FRAC_PI_2;
                let ground = |x: f32, z: f32| self.height.as_ref().and_then(|h| h(x, z));
                let mesh = Arc::new(disc(
                    radius as f32,
                    0.0,
                    -sweep / 2.0,
                    sweep,
                    center,
                    turn,
                    &ground,
                ));
                self.covering.push(Covering {
                    mesh,
                    center,
                    turn,
                    color: rgb(colors[0]),
                    began: at,
                });
            }
            Event::Shake { .. } => {}
            Event::Sound {
                sound,
                on,
                delay,
                looped,
                held,
            } => {
                let from = match on {
                    On::Ground => spot.or_else(|| feet(scene, unit_of(on))),
                    _ => feet(scene, unit_of(on)),
                };
                let Some(from) = from else {
                    return;
                };
                // A held sound whose cast is already over doesn't start.
                if held && cast_ends <= scene.now() && cast_ends > began {
                    return;
                }
                let held_by = held.then_some(id);
                if held && !self.holding.iter().any(|(h, _)| *h == id) {
                    self.holding.push((id, cast_ends));
                }
                self.heard.push(Heard {
                    sound: crate::sounds::Sound {
                        volume: sound.volume * ABILITY_GAIN,
                        ..sound
                    },
                    at: [f64::from(from.x), f64::from(from.y), f64::from(from.z)],
                    mine: scene.you.as_ref().is_some_and(|you| you.id == caster),
                    delay,
                    looped,
                    held_by,
                });
            }
        }
    }

    /// Shows a shape visual on `unit`, or the ground: where it is as it starts, unless it says
    /// to follow. A beam reaches from the caster's chest to its target's, and a cone or slash on
    /// the caster faces where the caster does.
    #[allow(clippy::too_many_arguments)]
    fn show(
        &mut self,
        scene: &Scene,
        visual: &Visual,
        on: On,
        unit: i64,
        caster: i64,
        spot: Option<Vec3>,
        colors: [Color32; 2],
        scale: f64,
        duration: Option<f64>,
        at: f64,
        held_by: Option<u64>,
    ) {
        let Some(mut spec) = ShapeSpec::of(&visual.effect, &visual.params) else {
            return;
        };
        if let Some(d) = duration {
            spec.duration = d;
        }
        let follows = visual
            .params
            .get("follow")
            .and_then(|f| f.as_bool())
            .unwrap_or(false);
        let chest = |id: i64| feet(scene, id).map(|p| p + Vec3::Y * CHEST_FT);
        let thrown = matches!(spec.name.as_str(), "bolt" | "arrow");
        let up = if thrown { CHEST_FT } else { 0.0 };
        let place = match on {
            On::Ground => spot
                .or_else(|| feet(scene, unit))
                .map(|p| Place::At(p + Vec3::Y * up)),
            _ if follows => Some(Place::On(unit, up)),
            _ => feet(scene, unit).map(|p| Place::At(p + Vec3::Y * up)),
        };
        let Some(place) = place else {
            return;
        };
        let (place, to) = if spec.name == "beam" {
            let Some(hand) = chest(caster) else {
                return;
            };
            let to = match on {
                On::Ground => spot.map(Place::At),
                _ => Some(Place::On(unit, CHEST_FT)),
            };
            (Place::At(hand), to)
        } else {
            (place, None)
        };
        // A decal's laid over the ground where it starts, and stays there.
        if DECALS.contains(&spec.name.as_str()) {
            let Some(center) = where_is(scene, place, at) else {
                return;
            };
            let ground = |x: f32, z: f32| self.height.as_ref().and_then(|h| h(x, z));
            let meshes = spec.decal_meshes(scale as f32, center, &ground);
            self.showing.push(Showing {
                spec,
                colors: [rgb(colors[0]), rgb(colors[1])],
                scale: scale as f32,
                place: Place::At(center),
                to: None,
                yaw: 0.0,
                began: at,
                held_by,
                draped: meshes,
                lasting: None,
            });
            return;
        }
        let faces = matches!(spec.name.as_str(), "cone" | "slash") && on == On::Caster;
        let yaw = if faces {
            scene.unit(caster).map_or(0.0, |c| c.yaw as f32)
        } else {
            0.0
        };
        self.showing.push(Showing {
            spec,
            colors: [rgb(colors[0]), rgb(colors[1])],
            scale: scale as f32,
            place,
            to,
            yaw,
            began: at,
            held_by,
            draped: Vec::new(),
            lasting: None,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        spec: ParticleSpec,
        colors: [Color32; 2],
        place: Place,
        ahead: Vec3,
        floor: Option<f32>,
        at: f64,
        held_by: Option<u64>,
    ) {
        let way = if spec.direction == "forward" {
            ahead
        } else {
            Vec3::Y
        };
        self.emitters.push(Emitter {
            length: spec.emits_for().max(0.02),
            spec,
            colors: [rgb(colors[0]), rgb(colors[1])],
            place,
            way,
            floor,
            began: at,
            sent: 0,
            emitted: Vec::new(),
            held_by,
            lasting: None,
        });
    }
}

/// A trail following what's thrown, letting go for its flight unless it says how long.
fn trail(stage: &mut Stage, visual: &Visual, colors: [Color32; 2], flying: Place, ahead: Vec3, at: f64) {
    let Some(mut spec) = ParticleSpec::of(&visual.effect, &visual.params, visual.scale.unwrap_or(1.0)) else {
        return;
    };
    if let Place::Flying { until, began, .. } = flying
        && visual.duration.as_f64().is_none()
        && spec.rate > 0.0
    {
        spec.duration = until - began;
    }
    stage.start(spec, colors, flying, ahead, None, at, None);
}

/// Where a place is now, or None once what it's on has gone.
fn where_is(scene: &Scene, place: Place, now: f64) -> Option<Vec3> {
    match place {
        Place::On(unit, up) => feet(scene, unit).map(|p| p + Vec3::Y * up),
        Place::At(p) => Some(p),
        Place::Flying {
            from,
            to,
            began,
            until,
        } => {
            let end = match to {
                Target::Unit(t) => feet(scene, t).map(|p| p + Vec3::Y * CHEST_FT)?,
                Target::Spot(s) => s,
            };
            let u = if until > began {
                ((now - began) / (until - began)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            Some(from.lerp(end, u as f32))
        }
    }
}
