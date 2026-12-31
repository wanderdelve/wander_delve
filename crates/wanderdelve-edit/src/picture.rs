//! Pictures of objects, structures, templates and units, standing in a row on Build's lawn and lit as
//! in play, to judge how they look without a Land or the app.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};

use glam::Vec3;
use image::RgbaImage;
use image::imageops::{FilterType, replace, resize};
use serde_json::{Map, Value, json};
use wanderdelve_render::characters::cast::{Act, Cast, Kit, Stance, Unit, mark_seed};
use wanderdelve_render::characters::figures::Figure;
use wanderdelve_render::day_night::{CYCLE_MINUTES, MIDDAY, MIDNIGHT, sky_at};
use wanderdelve_render::objects::{Catalogue, build::piece_surface, lofi::lofi_recipe};
use wanderdelve_render::sky::Sky;
use wanderdelve_render::slabs::mesh::slab_mesh;
use wanderdelve_render::structures;
use wanderdelve_render::{Camera, Gpu, Offscreen, Renderer};

use crate::catalog::Catalog;
use crate::catalog_definitions::{Definition, Fields};
use crate::lawn::{Lawn, Made};
use crate::scene::Scene;
use crate::template_parts::Part;

/// How tall the person standing by for scale is, feet.
pub const PERSON_FT: f64 = 6.0;
/// How wide the view is, top to bottom, degrees.
const FOV: f32 = 40.0;
/// How much more than what stands there is shown, so nothing touches the picture's edge.
const ROOM: f32 = 1.08;
/// The least space between two things in a row, feet, and the share of the wider one's width.
const GAP_FT: f64 = 1.5;
const GAP_SHARE: f64 = 0.15;
/// The space between a sheet's pictures, pixels, and its colour.
const SEAM_PX: u32 = 4;
const SEAM: image::Rgba<u8> = image::Rgba([24, 24, 24, 255]);

/// Something to picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    /// An object, structure, template, creature or kind of NPC, by its id: the package's own, or
    /// another's as `<slug>:<id>`.
    Defined(Definition, String),
    /// A player character, from a file with its look as JSON.
    Character(PathBuf),
}

/// What each kind of subject is called.
const KINDS: [(&str, Definition); 5] = [
    ("object", Definition::Object),
    ("structure", Definition::Structure),
    ("template", Definition::Template),
    ("creature", Definition::Creature),
    ("npc", Definition::Npc),
];

impl std::str::FromStr for Subject {
    type Err = String;

    fn from_str(text: &str) -> Result<Subject, String> {
        let unread = || {
            format!(
                "{text} isn't object:, structure:, template:, creature: or npc: and an id, or \
                 character: and a look file"
            )
        };
        let (kind, name) = text.split_once(':').ok_or_else(unread)?;
        if name.is_empty() {
            return Err(unread());
        }
        if kind == "character" {
            return Ok(Subject::Character(name.into()));
        }
        let (_, what) = KINDS.iter().find(|(k, _)| *k == kind).ok_or_else(unread)?;
        Ok(Subject::Defined(*what, name.to_owned()))
    }
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Subject::Character(file) => write!(f, "character:{}", file.display()),
            Subject::Defined(what, id) => {
                let named = KINDS.iter().find(|(_, d)| d == what);
                write!(f, "{}:{id}", named.map_or(what.kind(), |(k, _)| k))
            }
        }
    }
}

/// When in the day a picture's taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Time {
    /// The sun at its highest.
    #[default]
    Midday,
    /// The sun low, lighting warm and casting long shade.
    Sunset,
    /// Midnight, for lights.
    Night,
}

/// Minutes into the day's cycle of the sunset picture: late in the day, its sun just clear of the
/// horizon.
const SUNSET_MINUTE: f64 = 76.0;

impl Time {
    /// How far through the day's cycle it is.
    pub fn cycles(self) -> f64 {
        match self {
            Time::Midday => MIDDAY,
            Time::Sunset => SUNSET_MINUTE / CYCLE_MINUTES,
            Time::Night => MIDNIGHT,
        }
    }
}

/// What a unit's doing in its picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Pose {
    #[default]
    Idle,
    Walk,
    Run,
    /// Sneaking along in stealth.
    Sneak,
    Dead,
    /// Sitting down.
    Sit,
    /// Busy using an object.
    Use,
    /// Partway through an attack, a big attack or a cast, as far as it reaches.
    Attack,
    BigAttack,
    Cast,
}

impl Pose {
    /// What it's doing besides moving, partway into it.
    fn act(self) -> Option<Act> {
        let (role, since) = match self {
            Pose::Attack => ("attack", 0.3),
            Pose::BigAttack => ("bigAttack", 0.4),
            Pose::Cast => ("cast", 0.45),
            _ => return None,
        };
        Some(Act {
            go: 1,
            role,
            since,
            looped: false,
        })
    }

    /// How it's moving, and how many seconds it's been at it.
    fn stance(self) -> (Stance, f64) {
        let moving = |speed, walking| Stance {
            speed,
            walking,
            ..Stance::default()
        };
        match self {
            Pose::Idle | Pose::Attack | Pose::BigAttack | Pose::Cast => (Stance::default(), 0.3),
            Pose::Sit => {
                let sitting = Stance {
                    sitting: true,
                    ..Stance::default()
                };
                (sitting, 3.0)
            }
            Pose::Use => {
                let using = Stance {
                    using: true,
                    ..Stance::default()
                };
                (using, 0.45)
            }
            Pose::Walk => (moving(7.5, true), 0.3),
            Pose::Run => (moving(21.0, false), 0.3),
            Pose::Sneak => {
                let sneaking = Stance {
                    sneaking: true,
                    ..moving(12.6, false)
                };
                (sneaking, 0.3)
            }
            Pose::Dead => {
                let dead = Stance {
                    dead: true,
                    ..Stance::default()
                };
                // Long enough to have fallen.
                (dead, 60.0)
            }
        }
    }
}

/// How a picture's taken.
#[derive(Clone, Debug)]
pub struct How {
    /// Each side's picture, pixels wide and high.
    pub size: (u32, u32),
    /// How far round from the front it's seen, degrees.
    pub angle: f32,
    /// How far over level it's seen from, degrees.
    pub tilt: f32,
    /// How many times nearer than shows all of it.
    pub zoom: f32,
    /// How many sides are on the sheet, spread evenly round from `angle`.
    pub angles: u32,
    pub time: Time,
    /// Whether someone 6 ft tall stands by.
    pub person: bool,
    /// Whether objects are as they're drawn from afar.
    pub far: bool,
    pub pose: Pose,
    /// What the ground's made of, grass when it's `None`.
    pub ground: Option<Arc<wanderdelve_ground::Biomes>>,
    /// How steeply the ground rises toward the east, degrees, level under the middle.
    pub slope: f64,
}

impl Default for How {
    fn default() -> How {
        How {
            size: (960, 720),
            angle: 25.0,
            tilt: 20.0,
            zoom: 1.0,
            angles: 1,
            time: Time::Midday,
            person: false,
            far: false,
            pose: Pose::Idle,
            ground: None,
            slope: 0.0,
        }
    }
}

/// The look of the person who stands by for scale: plain, and in the middle of every slider.
pub fn person() -> &'static Value {
    static LOOK: LazyLock<Value> = LazyLock::new(|| {
        let base: Map<String, Value> =
            serde_json::from_str(include_str!("../../../data/stock/person-base.json"))
                .expect("the person base is JSON");
        let middle = |v: Value| match v.as_array() {
            Some(range) => {
                let ends = (range[0].as_f64(), range[1].as_f64());
                ends.0.zip(ends.1).map(|(low, high)| json!((low + high) / 2.0))
            }
            None => Some(v),
        };
        let mut look: Map<String, Value> = base
            .into_iter()
            .filter_map(|(key, v)| Some((key, middle(v)?)))
            .collect();
        let chosen = json!({"height": PERSON_FT, "hair": "bald", "beard": "none", "expression": "neutral",
            "lips": "default", "colors": {"skin": "#be8558", "hair": "#c05a2a", "eyes": "#8a8a4a",
            "primary": "#3e5a32", "secondary": "#3e5a32"}});
        look.extend(chosen.as_object().cloned().unwrap_or_default());
        Value::Object(look)
    });
    &LOOK
}

/// The yaw that turns what faces +x to face +z, toward the front.
const QUARTER: f64 = -std::f64::consts::FRAC_PI_2;

/// The box round something, feet: its least and greatest x, y and z.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds([f64; 3], [f64; 3]);

impl Bounds {
    /// The box round `points`, or a foot each way where there are none to go by.
    fn round(points: impl IntoIterator<Item = [f64; 3]>) -> Bounds {
        let none = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        let (low, high) = points
            .into_iter()
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .fold(none, |(low, high), p| {
                (
                    std::array::from_fn(|k| low[k].min(p[k])),
                    std::array::from_fn(|k| high[k].max(p[k])),
                )
            });
        match low[0].is_finite() {
            true => Bounds(low, high),
            false => Bounds([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]),
        }
    }

    fn wide(&self, k: usize) -> f64 {
        self.1[k] - self.0[k]
    }

    /// How far to raise something that hangs wholly below where it's placed, as things hung from
    /// a ceiling or a beam do, so all of it stands above the lawn; nothing for what stands on it.
    fn lift(&self) -> f64 {
        match self.1[1] <= 0.25 && self.0[1] < -0.25 {
            true => -self.0[1],
            false => 0.0,
        }
    }

    /// Whether it's a wall thing, its back on a wall at x = 0 and reaching out along +x: nothing
    /// is behind that wall, and it reaches out less than twice as far as it runs along it.
    fn on_a_wall(&self) -> bool {
        self.0[0] >= -0.15 && self.0[2] < -0.3 && self.1[2] > 0.3 && self.wide(0) < self.wide(2) * 2.0
    }

    /// The same box turned a quarter, so what faced +x faces +z, as `QUARTER` turns it.
    fn quartered(&self) -> Bounds {
        Bounds(
            [-self.1[2], self.0[1], self.0[0]],
            [-self.0[2], self.1[1], self.1[0]],
        )
    }

    /// The same box `up` ft higher.
    fn raised(&self, up: f64) -> Bounds {
        Bounds(
            [self.0[0], self.0[1] + up, self.0[2]],
            [self.1[0], self.1[1] + up, self.1[2]],
        )
    }

    /// Its corners, `east` ft east of where it is, without what's under the lawn.
    fn corners(&self, east: f64) -> [[f64; 3]; 8] {
        std::array::from_fn(|i| {
            let end = |k: usize| if i & (1 << k) == 0 { self.0[k] } else { self.1[k] };
            [end(0) + east, end(1).max(0.0), end(2)]
        })
    }
}

/// Something read and measured, ready to stand in the row.
struct Ready {
    what: What,
    bounds: Bounds,
}

enum What {
    Object(String, Value),
    Structure(Fields),
    Template(Value),
    Unit(Box<Posed>),
}

/// A unit, holding its pose wherever it's stood.
struct Posed {
    cast: Cast,
    look: Value,
    npc: bool,
    stance: Stance,
    act: Option<Act>,
}

impl Posed {
    /// Its figure `east` ft east of the middle, `dt` seconds on, or None where the kit has no
    /// model for it.
    fn figure(&mut self, kit: &Kit, east: f64, dt: f64) -> Option<Figure> {
        let unit = Unit {
            // The same whoever's beside it, as what its look leaves out is filled in from this.
            id: 1,
            look: &self.look,
            npc: self.npc,
            variants: 0,
            at: [east, 0.0, 0.0],
            yaw: 0.0,
            stance: self.stance.clone(),
            act: self.act,
            hidden: false,
            stealthed: false,
            size: 0.0,
        };
        self.cast.frame(kit, &[unit], dt).pop()
    }
}

/// Where each corner of `figure` is, as it's posed.
fn posed_corners(figure: &Figure) -> Vec<[f64; 3]> {
    let bones: Vec<glam::Mat4> = figure.matrices.iter().map(glam::Mat4::from_cols_array).collect();
    let corner = |v: &wanderdelve_render::characters::figures::FigureVertex| {
        let at = Vec3::from(v.at);
        let carried = v.bones.iter().zip(v.weights).filter(|(_, w)| *w > 0.0);
        let there = carried.filter_map(|(b, w)| Some(bones.get(*b as usize)?.transform_point3(at) * w));
        there.sum::<Vec3>().to_array().map(f64::from)
    };
    figure.mesh.vertices.iter().map(corner).collect()
}

/// Where each corner of what's drawn of `scene` is.
fn drawn_corners(scene: &Scene) -> Vec<[f64; 3]> {
    let recipes = &scene.catalogue.recipes;
    let mut out = Vec::new();
    for o in &scene.objects {
        let pieces = recipes.get(&o.kind).into_iter().flat_map(|r| &r.pieces);
        let (s, c) = o.yaw.sin_cos();
        for [x, y, z] in pieces.filter(|p| !p.cut).flat_map(piece_surface).flatten() {
            let [x, y, z] = [x, y, z].map(|v| v * o.scale);
            out.push([o.at[0] + x * c + z * s, o.at[1] + y, o.at[2] + z * c - x * s]);
        }
    }
    let mut faces = Vec::new();
    for s in &scene.structures {
        let built = structures::build(&s.plan, &|kind| recipes.get(kind).cloned());
        for part in &built.parts {
            structures::place(part, s.placement.at, s.placement.turn, 0, 1.0, None, &mut faces);
        }
    }
    for s in &scene.slabs {
        slab_mesh(&s.slab, 0, 1.0, None, &mut faces);
    }
    out.extend(faces.iter().map(|v| v.at.map(f64::from)));
    out
}

/// The packages' objects and models, to draw with.
struct Stock {
    catalogue: Catalogue,
    kit: Kit,
    far: bool,
}

/// Reads and measures `subject`, or says why it can't be shown.
fn ready(c: &mut Catalog, stock: &Stock, subject: &Subject, pose: Pose) -> Result<Ready, String> {
    let at = [0.0; 3];
    let no_model = || format!("the packages it needs have no model for {subject}");
    let mut made = Made::new(c, &stock.catalogue, stock.far);
    let (what, id) = match subject {
        Subject::Character(file) => {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
            let look: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
            if !look.is_object() {
                return Err(format!("{} isn't a look: give a JSON object", file.display()));
            }
            return unit(stock, look, false, pose).ok_or_else(no_model);
        }
        Subject::Defined(what, id) => (*what, id.as_str()),
    };
    let none = format!("no {subject} in {} or the packages it needs", c.slug());
    let what = match what {
        Definition::Object => {
            // `<id>*<n>` draws a repeating object of n segments.
            let (id, segments) = match id.rsplit_once('*').map(|(i, n)| (i, n.parse::<u16>())) {
                Some((i, Ok(n))) if (1..=wanderdelve_source::placements::MOST_SEGMENTS).contains(&n) => {
                    (i, n)
                }
                _ => (id, 1),
            };
            let record = crate::lawn::repeated(&Value::Object(c.built_object(id)?), segments);
            let recipe = serde_json::from_value(record.clone()).map_err(|e| format!("{subject}: {e}"))?;
            if stock.far && lofi_recipe(&recipe).is_none() {
                return Err(format!("nothing of {subject} is left to draw from afar"));
            }
            let mut kind = wanderdelve_source::names::qualify(c.slug(), id);
            if segments > 1 {
                kind = format!("{kind}*{segments}");
            }
            made.object(&kind, &record, at, 0.0, 1.0)?;
            What::Object(kind, record)
        }
        Definition::Structure => {
            let plan = c.named("structures", id).ok_or(none)?;
            made.plan(c, &plan, at, 0.0)?;
            What::Structure(plan)
        }
        Definition::Template => {
            let t = Value::Object(c.definition(what, id)?);
            let missing = made.template(c, &t);
            if !missing.is_empty() {
                return Err(format!("{subject}: {}", missing.join("; ")));
            }
            What::Template(t)
        }
        Definition::Creature | Definition::Npc => {
            let record = c.named(what.kind(), id).ok_or(none)?;
            let look = record.get("look").cloned().unwrap_or_default();
            return unit(stock, look, what == Definition::Npc, pose).ok_or_else(no_model);
        }
        _ => return Err(none),
    };
    Ok(Ready {
        what,
        bounds: Bounds::round(drawn_corners(&made.ghosts())),
    })
}

/// A unit with `look` in `pose`, measured as it's posed; None where there's no model for it.
fn unit(stock: &Stock, look: Value, npc: bool, pose: Pose) -> Option<Ready> {
    // A body nobody has would be drawn as a person.
    let body = look["body"].as_str().unwrap_or_default();
    if !matches!(body, "" | "humanoid" | "core:humanoid") && stock.kit.bodies.get(body).is_none() {
        return None;
    }
    let (stance, seconds) = pose.stance();
    let mut posed = Posed {
        cast: Cast::default(),
        look,
        npc,
        stance,
        act: pose.act(),
    };
    let figure = posed.figure(&stock.kit, 0.0, seconds)?;
    Some(Ready {
        bounds: Bounds::round(posed_corners(&figure)),
        what: What::Unit(Box::new(posed)),
    })
}

/// How far east each thing goes to stand in a row in order, west to east, the row's middle at 0.
fn row(all: &[Bounds]) -> Vec<f64> {
    let mut edge = 0.0;
    let mut out: Vec<f64> = Vec::new();
    for (k, b) in all.iter().enumerate() {
        if k > 0 {
            edge += (all[k - 1].wide(0).max(b.wide(0)) * GAP_SHARE).max(GAP_FT);
        }
        out.push(edge - b.0[0]);
        edge += b.wide(0);
    }
    out.iter().map(|x| x - edge / 2.0).collect()
}

/// Cameras on `points` from `how.angles` sides, each as far off as shows all of them from every side.
fn cameras(points: &[[f64; 3]], how: &How) -> Vec<Camera> {
    let Bounds(low, high) = Bounds::round(points.iter().copied());
    let aim = Vec3::from(std::array::from_fn(|k| ((low[k] + high[k]) / 2.0) as f32));
    let (w, h) = how.size;
    let half = (FOV / 2.0).to_radians().tan();
    let mut sides: Vec<Camera> = (0..how.angles)
        .map(|k| Camera {
            at: aim,
            heading: 180.0 - how.angle - 360.0 * k as f32 / how.angles as f32,
            tilt: -how.tilt,
            fov: FOV,
            aspect: w as f32 / h as f32,
        })
        .collect();
    let away = sides
        .iter()
        .flat_map(|camera| points.iter().map(move |p| (camera, p)))
        .map(|(camera, p)| {
            // Where it is across, up and towards the camera from the aim.
            let p = camera.turn().inverse() * (Vec3::from(p.map(|v| v as f32)) - aim);
            (p.x.abs() / camera.aspect).max(p.y.abs()) * ROOM / half + p.z
        })
        .fold(1.0, f32::max);
    for camera in &mut sides {
        camera.at = aim - camera.forward() * (away / how.zoom);
    }
    sides
}

/// `pictures`, all the same size, on one sheet, in rows as near square as they go, with
/// `reference` beside them at the sheet's height.
fn sheet(pictures: &[RgbaImage], reference: Option<&RgbaImage>) -> RgbaImage {
    let (w, h) = pictures[0].dimensions();
    let n = pictures.len() as u32;
    let across = (1..=n).find(|k| k * k >= n).unwrap_or(1);
    let down = n.div_ceil(across);
    let seams = |count: u32| (count - 1) * SEAM_PX;
    let (wide, high) = (across * w + seams(across), down * h + seams(down));
    let beside = reference.map(|r| {
        let width = (f64::from(r.width()) * f64::from(high) / f64::from(r.height())).round();
        resize(r, (width as u32).max(1), high, FilterType::Lanczos3)
    });
    let extra = beside.as_ref().map_or(0, |r| r.width() + SEAM_PX);
    let mut out = RgbaImage::from_pixel(wide + extra, high, SEAM);
    for (k, picture) in (0..).zip(pictures) {
        let (x, y) = (k % across * (w + SEAM_PX), k / across * (h + SEAM_PX));
        replace(&mut out, picture, x.into(), y.into());
    }
    if let Some(r) = &beside {
        replace(&mut out, r, (wide + SEAM_PX).into(), 0);
    }
    out
}

/// What's in a picture, standing on its lawn.
pub struct Shown {
    lawn: Lawn,
    figures: Vec<Figure>,
    points: Vec<[f64; 3]>,
    /// How wide, tall and deep each subject is, feet.
    pub feet: Vec<[f64; 3]>,
}

/// Stands `subjects` from `c`, read among the packages it needs, on the lawn in a row, left to right
/// as it's seen from the front, after someone for scale if `how` asks.
pub fn stand(c: &mut Catalog, subjects: &[Subject], how: &How) -> Result<Shown, String> {
    let set = c.set().ok_or("give --packages")?;
    let stock = Stock {
        catalogue: Catalogue::read(set).map_err(|e| format!("the packages' objects: {e:#}"))?,
        kit: Kit::read(set).map_err(|e| format!("the packages' models: {e:#}"))?,
        far: how.far,
    };
    let mut all: Vec<Ready> = Vec::new();
    for subject in subjects {
        all.push(ready(c, &stock, subject, how.pose)?);
    }
    let feet = all
        .iter()
        .map(|r| [0, 1, 2].map(|k| tidy(r.bounds.wide(k))))
        .collect();
    if how.person {
        let by = unit(&stock, person().clone(), true, Pose::Idle);
        all.insert(0, by.ok_or("the packages have no model for a person")?);
    }
    // A thing hung from above is raised into sight, and a wall thing turned to face the front.
    let posed: Vec<(f64, f64, Bounds)> = all
        .iter()
        .map(|r| match r.what {
            What::Object(..) if r.bounds.on_a_wall() => {
                let seen = r.bounds.quartered();
                (seen.lift(), QUARTER, seen)
            }
            What::Object(..) => (r.bounds.lift(), 0.0, r.bounds),
            _ => (0.0, 0.0, r.bounds),
        })
        .map(|(up, yaw, seen)| (up, yaw, seen.raised(up)))
        .collect();
    let places = row(&posed.iter().map(|p| p.2).collect::<Vec<_>>());
    let mut made = Made::new(c, &stock.catalogue, stock.far);
    let (mut figures, mut points) = (vec![], vec![]);
    // Each unit in the row wears its own shades and marks, as units do in the game; the first
    // as its look has them.
    for (i, ((Ready { what, .. }, (up, yaw, seen)), east)) in
        all.into_iter().zip(posed).zip(places).enumerate()
    {
        points.extend(seen.corners(east));
        let at = [east, 0.0, 0.0];
        match what {
            What::Object(kind, record) => {
                made.object(&kind, &record, [east, up, 0.0], yaw, 1.0)?;
            }
            What::Structure(plan) => {
                made.plan(c, &plan, at, 0.0)?;
            }
            What::Template(mut t) => {
                for (key, part) in [
                    ("objects", Part::Object as fn(usize) -> Part),
                    ("structures", Part::Structure),
                    ("slabs", Part::Slab),
                ] {
                    for k in 0..t[key].as_array().map_or(0, Vec::len) {
                        part(k).shift(&mut t, at);
                    }
                }
                made.template(c, &t);
            }
            What::Unit(mut posed) => {
                if i > 0 {
                    posed.cast = Cast::seeded(mark_seed(i as i64));
                }
                figures.extend(posed.figure(&stock.kit, east, 0.0));
            }
        }
    }
    let (lawn, aim, _) = made.lawn(0);
    let lawn = lawn.sloped(how.slope, f64::from(aim[0]));
    Ok(Shown {
        lawn: match &how.ground {
            Some(biomes) => lawn.on(biomes.clone()),
            None => lawn,
        },
        figures,
        points,
        feet,
    })
}

/// `v` to a tenth.
fn tidy(v: f64) -> f64 {
    (v * 10.0).round() / 10.0 + 0.0
}

/// Draws `shown` as `how` says on `gpu`, with `reference` beside it.
pub fn draw(gpu: &Gpu, shown: Shown, how: &How, reference: Option<&RgbaImage>) -> Result<RgbaImage, String> {
    let most = gpu.device.limits().max_texture_dimension_2d;
    let (w, h) = how.size;
    if w.max(h) > most {
        return Err(format!("a picture can't be over {most} pixels either way"));
    }
    let mut renderer = Renderer::new(gpu);
    renderer.fogged = false;
    renderer.sky = Sky::at(&sky_at(how.time.cycles()));
    renderer.ground = Some(Arc::new(shown.lawn));
    renderer.figures = Some(Arc::new(Mutex::new(shown.figures)));
    let shot = Offscreen::new(gpu, w, h);
    let pictures: Vec<RgbaImage> = cameras(&shown.points, how)
        .iter()
        .map(|camera| {
            renderer.settle(gpu, camera);
            renderer.draw(gpu, camera, &shot.view(), how.size);
            shot.read(gpu)
        })
        .collect();
    Ok(sheet(&pictures, reference))
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
