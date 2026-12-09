//! Ability effects' particles, a port of the old client's `abilities/particleStock.js` and
//! `particles.js`: the stock particle effects abilities pick by name, and every particle let go,
//! kept in a ring the particle pass draws (`passes/particles.rs`). Each particle is worked out on
//! the GPU from when and how it was let go, so nothing changes between lets-go. Past the ring's
//! capacity the oldest make way.

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::Deserialize;
use serde_json::{Map, Value};

/// How many particles the ring holds.
pub const CAPACITY: usize = 6000;
/// How long particles told to fade take, in seconds.
pub const FADE_OUT_S: f32 = 0.15;
const NEVER: f32 = 1e9;

/// The particles a scene shares with the renderer.
pub type SharedParticles = Arc<Mutex<Particles>>;

/// What the stock effects sheet holds: its grid, its cells' names in order, and the names of the
/// repeating textures beside it.
#[derive(Debug, Clone, Deserialize)]
pub struct SheetList {
    pub columns: u32,
    pub rows: u32,
    pub textures: Vec<String>,
    pub repeating: Vec<String>,
}

/// The stock effects sheet's list, as the game ships it.
pub fn stock_sheet() -> &'static SheetList {
    static SHEET: std::sync::OnceLock<SheetList> = std::sync::OnceLock::new();
    SHEET.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/stock/effects/stock-textures.json"))
            .expect("the stock sheet's list reads")
    })
}

/// The stock effects sheet's picture, greyscale, a cell for each of its textures.
pub const STOCK_SHEET_PNG: &[u8] = include_bytes!("../../../data/stock/effects/stock.png");

/// Which of the sheet's cells a texture is, or the dot's for a name that isn't one, so a missing
/// texture still shows its effect.
pub fn texture_cell(name: &str) -> u32 {
    stock_sheet().textures.iter().position(|t| t == name).unwrap_or(0) as u32
}

/// A particle effect with what each of its particles does. Every one an ability's visual can set
/// over the stock value:
/// - count: how many it lets go at once. rate and duration: how many a second, for how long.
/// - lifetime: seconds each lasts. speed: feet a second each starts at.
/// - direction and spread: which way they go, up or forward, and how many degrees across.
/// - gravity: feet a second a second down, or up below 0. drag: how fast they slow.
/// - size and size_end: feet across at the start and end. radius: how far round its point they go.
/// - texture: the cell each shows. blend: glow adds light, solid covers what's behind.
/// - stretch: how far they draw out along their way. spin: turns a second. opacity: 0 to 1.
/// - at: where on a unit they start, feet or chest. facing: camera, or ground to lie flat.
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleSpec {
    pub count: f64,
    pub rate: f64,
    pub duration: f64,
    pub lifetime: f64,
    pub speed: f64,
    pub direction: String,
    pub spread: f64,
    pub gravity: f64,
    pub drag: f64,
    pub size: f64,
    pub size_end: f64,
    pub radius: f64,
    pub texture: String,
    pub blend: String,
    pub stretch: f64,
    pub spin: f64,
    pub opacity: f64,
    pub at: String,
    pub facing: String,
}

impl Default for ParticleSpec {
    fn default() -> ParticleSpec {
        ParticleSpec {
            count: 0.0,
            rate: 0.0,
            duration: 0.0,
            lifetime: 1.0,
            speed: 0.0,
            direction: "up".into(),
            spread: 360.0,
            gravity: 0.0,
            drag: 0.0,
            size: 0.5,
            size_end: 0.5,
            radius: 0.0,
            texture: "dot".into(),
            blend: "glow".into(),
            stretch: 0.0,
            spin: 0.0,
            opacity: 1.0,
            at: "chest".into(),
            facing: "camera".into(),
        }
    }
}

/// The stock particle effects' names.
pub const PARTICLE_EFFECTS: [&str; 8] = [
    "sparks",
    "embers",
    "smoke",
    "motes",
    "flare",
    "shards",
    "flames",
    "shockwave",
];

impl ParticleSpec {
    /// A stock particle effect, or None for a name that isn't one.
    pub fn stock(name: &str) -> Option<ParticleSpec> {
        let base = ParticleSpec::default();
        let s = |t: &str| t.to_string();
        Some(match name {
            "sparks" => ParticleSpec {
                count: 45.0,
                lifetime: 0.55,
                speed: 24.0,
                gravity: 45.0,
                drag: 1.5,
                size: 0.7,
                size_end: 0.2,
                texture: s("spark"),
                stretch: 1.5,
                ..base
            },
            "embers" => ParticleSpec {
                rate: 30.0,
                duration: 1.2,
                lifetime: 1.3,
                speed: 2.5,
                spread: 50.0,
                gravity: -5.0,
                size: 0.8,
                size_end: 0.2,
                radius: 1.2,
                ..base
            },
            "smoke" => ParticleSpec {
                rate: 16.0,
                duration: 1.2,
                lifetime: 2.0,
                speed: 2.5,
                spread: 40.0,
                gravity: -2.5,
                drag: 0.5,
                size: 2.2,
                size_end: 7.0,
                radius: 1.0,
                texture: s("smoke"),
                blend: s("solid"),
                spin: 0.15,
                opacity: 0.45,
                at: s("feet"),
                ..base
            },
            "motes" => ParticleSpec {
                rate: 22.0,
                duration: 1.5,
                lifetime: 1.3,
                speed: 1.0,
                gravity: -2.5,
                size: 1.0,
                size_end: 0.25,
                radius: 3.0,
                texture: s("star"),
                spin: 0.5,
                at: s("feet"),
                ..base
            },
            "flare" => ParticleSpec {
                count: 2.0,
                lifetime: 0.28,
                size: 2.5,
                size_end: 8.0,
                opacity: 0.8,
                ..base
            },
            "shards" => ParticleSpec {
                count: 22.0,
                lifetime: 0.7,
                speed: 20.0,
                gravity: 50.0,
                drag: 0.6,
                size: 1.0,
                size_end: 0.4,
                texture: s("shard"),
                blend: s("solid"),
                spin: 2.5,
                ..base
            },
            "flames" => ParticleSpec {
                rate: 40.0,
                duration: 1.2,
                lifetime: 0.6,
                speed: 7.0,
                spread: 25.0,
                gravity: -8.0,
                size: 2.4,
                size_end: 0.5,
                radius: 0.9,
                texture: s("flame"),
                opacity: 0.45,
                at: s("feet"),
                ..base
            },
            "shockwave" => ParticleSpec {
                count: 1.0,
                lifetime: 0.45,
                size: 1.0,
                size_end: 18.0,
                texture: s("ring"),
                opacity: 0.8,
                at: s("feet"),
                facing: s("ground"),
                ..base
            },
            _ => return None,
        })
    }

    /// A stock effect with a visual's parameters laid over it, and its scale taken into its sizes,
    /// speeds and reach, so a bigger one keeps its shape. None for a name that isn't one.
    pub fn of(name: &str, params: &Map<String, Value>, scale: f64) -> Option<ParticleSpec> {
        let mut s = ParticleSpec::stock(name)?;
        let num = |key: &str, into: &mut f64| {
            if let Some(v) = params.get(key).and_then(Value::as_f64) {
                *into = v;
            }
        };
        num("count", &mut s.count);
        num("rate", &mut s.rate);
        num("duration", &mut s.duration);
        num("lifetime", &mut s.lifetime);
        num("speed", &mut s.speed);
        num("spread", &mut s.spread);
        num("gravity", &mut s.gravity);
        num("drag", &mut s.drag);
        num("size", &mut s.size);
        num("sizeEnd", &mut s.size_end);
        num("radius", &mut s.radius);
        num("stretch", &mut s.stretch);
        num("spin", &mut s.spin);
        num("opacity", &mut s.opacity);
        let text = |key: &str, into: &mut String| {
            if let Some(v) = params.get(key).and_then(Value::as_str) {
                *into = v.to_string();
            }
        };
        text("direction", &mut s.direction);
        text("texture", &mut s.texture);
        text("blend", &mut s.blend);
        text("at", &mut s.at);
        text("facing", &mut s.facing);
        for v in [
            &mut s.speed,
            &mut s.gravity,
            &mut s.size,
            &mut s.size_end,
            &mut s.radius,
        ] {
            *v *= scale;
        }
        Some(s)
    }

    /// How long it keeps letting particles go, in seconds.
    pub fn emits_for(&self) -> f64 {
        if self.rate > 0.0 { self.duration } else { 0.0 }
    }

    /// How many it's let go by `u` of the way through letting them go: all of its count at the
    /// start, then its rate.
    pub fn due_by(&self, u: f64) -> usize {
        (self.count + (self.rate * self.duration * u.min(1.0)).floor()) as usize
    }
}

/// A unit vector for one particle: `spread` degrees across round `way`.
pub fn aimed(way: Vec3, spread: f32, rand: &mut Rand) -> Vec3 {
    let reach = (spread.min(360.0) / 2.0).to_radians();
    let cos = 1.0 - rand.unit() * (1.0 - reach.cos());
    let sin = (1.0 - cos * cos).max(0.0).sqrt();
    let turn = rand.unit() * std::f32::consts::TAU;
    let across = if way.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let u = across.cross(way).normalize_or_zero();
    let v = way.cross(u);
    way * cos + u * (turn.cos() * sin) + v * (turn.sin() * sin)
}

/// Numbers that look random, from a seed, 0 to 1.
#[derive(Debug, Clone)]
pub struct Rand(u64);

impl Rand {
    pub fn new(seed: u64) -> Rand {
        Rand(seed.max(1))
    }

    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// One particle as the GPU reads it (`passes/particles.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Particle {
    /// Where it starts, and when, in the scene's seconds.
    pub origin: [f32; 3],
    pub birth: f32,
    /// How fast it starts out, and how long it lasts.
    pub velocity: [f32; 3],
    pub life: f32,
    /// Gravity, drag, size and end size.
    pub motion: [f32; 4],
    /// Stretch, spin, the turn it starts at, and when it was told to fade out.
    pub look: [f32; 4],
    /// Its colour at the start, sRGB, and how opaque.
    pub color: [f32; 3],
    pub opacity: f32,
    /// Its colour at the end, and 1 for solid or 0 to only add light.
    pub color_end: [f32; 3],
    pub solid: f32,
    /// How low it can fall, 1 to lie flat, and its texture's cell.
    pub floor: f32,
    pub flat: f32,
    pub cell: f32,
    pub pad: f32,
}

impl Particle {
    /// One that's never seen.
    const GONE: Particle = Particle {
        origin: [0.0; 3],
        birth: -1e6,
        velocity: [0.0; 3],
        life: 1e-6,
        motion: [0.0; 4],
        look: [0.0, 0.0, 0.0, NEVER],
        color: [0.0; 3],
        opacity: 0.0,
        color_end: [0.0; 3],
        solid: 0.0,
        floor: -1e6,
        flat: 0.0,
        cell: 0.0,
        pad: 0.0,
    };
}

/// Which particles one emit let go, to fade them out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emitted {
    pub first: usize,
    pub n: usize,
}

/// Every particle let go, in a ring.
#[derive(Debug, Clone)]
pub struct Particles {
    ring: Vec<Particle>,
    next: usize,
    /// The scene's seconds now.
    pub time: f32,
    /// When the last of them dies.
    pub until: f32,
    /// Counts up with each change, for the pass to know when to send them again.
    pub generation: u64,
    rand: Rand,
}

impl Default for Particles {
    fn default() -> Particles {
        Particles::new(CAPACITY)
    }
}

impl Particles {
    pub fn new(capacity: usize) -> Particles {
        Particles {
            ring: vec![Particle::GONE; capacity.max(1)],
            next: 0,
            time: 0.0,
            until: f32::MIN,
            generation: 0,
            rand: Rand::new(0x5eed),
        }
    }

    pub fn ring(&self) -> &[Particle] {
        &self.ring
    }

    /// Whether any are still to be seen.
    pub fn any(&self) -> bool {
        self.time < self.until
    }

    /// Lets `n` go from `origin`, going from `colors`' trim to its main colour, `way` the unit
    /// vector its direction points, and none falling below `floor`.
    pub fn emit(
        &mut self,
        spec: &ParticleSpec,
        n: usize,
        origin: Vec3,
        colors: [[f32; 3]; 2],
        way: Vec3,
        floor: Option<f32>,
    ) -> Emitted {
        let first = self.next;
        let n = n.min(self.ring.len());
        let cell = texture_cell(&spec.texture) as f32;
        let r = &mut self.rand;
        for _ in 0..n {
            let out = aimed(way, spec.spread as f32, r);
            let speed = spec.speed as f32 * (0.6 + 0.4 * r.unit());
            let place = if spec.radius > 0.0 {
                let p = aimed(Vec3::Y, 360.0, r);
                let away = spec.radius as f32 * r.unit().cbrt();
                Vec3::new(p.x * away, p.y.abs() * away * 0.4, p.z * away)
            } else {
                Vec3::ZERO
            };
            let life = spec.lifetime as f32 * (0.75 + 0.5 * r.unit());
            let big = 0.8 + 0.4 * r.unit();
            let spin = spec.spin as f32 * if r.unit() < 0.5 { -1.0 } else { 1.0 };
            let turn = if spec.spin != 0.0 {
                r.unit() * std::f32::consts::TAU
            } else {
                0.0
            };
            self.ring[self.next] = Particle {
                origin: (origin + place).to_array(),
                birth: self.time,
                velocity: (out * speed).to_array(),
                life,
                motion: [
                    spec.gravity as f32,
                    spec.drag as f32,
                    spec.size as f32 * big,
                    spec.size_end as f32 * big,
                ],
                look: [spec.stretch as f32, spin, turn, NEVER],
                color: colors[1],
                opacity: spec.opacity as f32,
                color_end: colors[0],
                solid: if spec.blend == "solid" { 1.0 } else { 0.0 },
                floor: floor.unwrap_or(-1e6),
                flat: if spec.facing == "ground" { 1.0 } else { 0.0 },
                cell,
                pad: 0.0,
            };
            self.until = self.until.max(self.time + life);
            self.next = (self.next + 1) % self.ring.len();
        }
        self.generation += 1;
        Emitted { first, n }
    }

    /// Has what an emit let go fade out over a moment from now.
    pub fn fade_out(&mut self, emitted: Emitted) {
        let len = self.ring.len();
        for k in 0..emitted.n {
            let p = &mut self.ring[(emitted.first + k) % len];
            p.look[3] = p.look[3].min(self.time);
        }
        self.generation += 1;
    }

    /// Takes every particle away.
    pub fn clear(&mut self) {
        self.ring.fill(Particle::GONE);
        self.until = f32::MIN;
        self.generation += 1;
    }
}
