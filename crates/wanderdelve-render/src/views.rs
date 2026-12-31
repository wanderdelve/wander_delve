//! Views of a world, in the same views file the old client's `delvedit render` reads, so the two
//! can draw the same shots side by side.

use serde::Deserialize;

use crate::Camera;

/// How far over the ground a view stands, when it gives no height.
pub const EYE_FT: f32 = 6.0;
/// The ground's height where there are no tiles: the sea floor's.
pub const EMPTY_FT: f64 = -100.0;

/// One view: where the camera stands, which way it looks, and how wide it sees. Other fields the
/// old client reads, such as `time` and `creatures`, are passed over until there's something to
/// draw them with.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct View {
    #[serde(default)]
    pub name: Option<String>,
    /// [x, y, z], or [x, z] to stand `above` feet over the ground there.
    pub at: Vec<f64>,
    #[serde(default = "eye")]
    pub above: f32,
    #[serde(default)]
    pub heading: f32,
    #[serde(default)]
    pub tilt: f32,
    #[serde(default = "wide")]
    pub fov: f32,
}

fn eye() -> f32 {
    EYE_FT
}

fn wide() -> f32 {
    60.0
}

/// The views in a views file, or what's wrong with them.
pub fn read(text: &str) -> Result<Vec<View>, String> {
    let views: Vec<View> = serde_json::from_str(text).map_err(|e| format!("the views: {e}"))?;
    if views.is_empty() {
        return Err("give a list of views".into());
    }
    for (n, view) in views.iter().enumerate() {
        if !matches!(view.at.len(), 2 | 3) || !view.at.iter().all(|v| v.is_finite()) {
            return Err(format!(
                "view {} needs at: [x, y, z], or [x, z] on the ground, in feet",
                n + 1
            ));
        }
    }
    Ok(views)
}

impl View {
    /// The picture's file name: the view's own name, or its place in the list, from 0.
    pub fn file_name(&self, n: usize) -> String {
        let name = self.name.clone().unwrap_or_else(|| format!("view-{:02}", n + 1));
        let mut safe = String::new();
        for c in name.chars() {
            if c.is_alphanumeric() || matches!(c, '_' | '.' | '-') {
                safe.push(c);
            } else if !safe.ends_with('-') {
                safe.push('-');
            }
        }
        format!("{safe}.png")
    }

    /// The camera for this view, `aspect` wide, with `ground` giving the ground's height where
    /// it stands on the ground.
    pub fn camera(&self, aspect: f32, ground: impl Fn(f64, f64) -> f64) -> Camera {
        let at = match self.at[..] {
            [x, z] => glam::Vec3::new(x as f32, ground(x, z) as f32 + self.above, z as f32),
            [x, y, z] => glam::Vec3::new(x as f32, y as f32, z as f32),
            _ => unreachable!("read() checks at"),
        };
        Camera {
            at,
            heading: self.heading,
            tilt: self.tilt,
            fov: self.fov,
            aspect,
        }
    }
}

/// How views are drawn: the pictures' size, and whether with fog and at night.
#[derive(Clone, Copy, Debug)]
pub struct Drawing {
    pub size: (u32, u32),
    pub fogged: bool,
    /// The time of day it's drawn at. None takes a dungeon's own, with `own`, or midday.
    pub time: Option<wanderdelve_world::dungeons::SkyTime>,
    /// The kind of sky it's drawn under. None takes a dungeon's own, with `own`, or a normal one.
    pub sky: Option<wanderdelve_world::dungeons::SkyKind>,
    /// Whether a dungeon is drawn under its own sky, time and atmosphere, as play has it.
    pub own: bool,
    pub settings: crate::Settings,
    /// How caves are drawn. Drawing only their floors leaves out the ground, so they're seen from
    /// over it.
    pub caves_as: crate::ground::caves::CavesAs,
}

/// The passes left out to show caves' floors from over the ground.
pub const FLOORS_LEAVE_OUT: [&str; 3] = ["ground", "clutter", "sea"];

/// `ground`, a Land's of `world`, with the world's packages' objects and paint.
pub fn with_objects(
    world: &wanderdelve_world::World,
    ground: std::sync::Arc<wanderdelve_ground::Ground>,
) -> anyhow::Result<crate::ground::loader::Shared> {
    with_objects_as(world, ground, Default::default())
}

/// The same, its caves drawn as `caves_as` says.
pub fn with_objects_as(
    world: &wanderdelve_world::World,
    ground: std::sync::Arc<wanderdelve_ground::Ground>,
    caves_as: crate::ground::caves::CavesAs,
) -> anyhow::Result<crate::ground::loader::Shared> {
    let set = &world.source.set;
    let catalogue = crate::objects::Catalogue::read(set)?.owned_by(&world.source.slug);
    let grounds = crate::ground::textures::GroundTextures::read(set)?;
    Ok(std::sync::Arc::new(crate::objects::WithObjects {
        inner: ground,
        catalogue: std::sync::Arc::new(catalogue),
        grounds: std::sync::Arc::new(grounds),
        yours: None,
        caves_as,
    }))
}

/// A world's continent made ready to look at, and the picture it's drawn into.
struct Scene {
    ground: std::sync::Arc<wanderdelve_ground::Ground>,
    renderer: crate::Renderer,
    picture: crate::Offscreen,
}

/// The sky a view is drawn under, and its air: at `time`, or `dungeon`'s own time, under `kind`, or
/// `dungeon`'s own kind of sky, and in `dungeon`'s atmosphere, as play has them there. Midday under a
/// normal sky where neither says; midday too where the dungeon keeps the World's time.
pub(crate) fn sky_of(
    dungeon: Option<&wanderdelve_world::dungeons::Dungeon>,
    time: Option<wanderdelve_world::dungeons::SkyTime>,
    kind: Option<wanderdelve_world::dungeons::SkyKind>,
) -> (crate::sky::Sky, crate::frame::Air) {
    use wanderdelve_world::dungeons::SkyKind;
    let time = time.or(dungeon.map(|d| d.sky.time));
    let kind = kind.or(dungeon.map(|d| d.sky.kind)).unwrap_or_default();
    let cycles = time
        .and_then(crate::day_night::at_time)
        .unwrap_or(crate::day_night::MIDDAY);
    let sky = crate::sky::Sky::at(&crate::day_night::sky_at(cycles));
    let sky = if kind == SkyKind::Overcast {
        sky.overcast()
    } else {
        sky
    };
    let air = match dungeon.and_then(|d| d.atmosphere.as_ref()) {
        Some(own) => crate::frame::Air {
            tint: own.tint(),
            dark: (kind == SkyKind::Black).then(|| own.whole()),
            ..Default::default()
        },
        None => crate::frame::Air::default(),
    };
    (sky, air)
}

impl Scene {
    fn new(
        gpu: &crate::Gpu,
        world: &wanderdelve_world::World,
        continent: &str,
        how: Drawing,
        floors: Vec<serde_json::Value>,
    ) -> anyhow::Result<Scene> {
        let source = world.source.clone();
        let dungeon = world
            .dungeons
            .get(wanderdelve_world::dungeons::place_of(continent));
        let place =
            wanderdelve_ground::Ground::of_place(source, &world.dungeons, continent).with_floors(floors);
        let ground = std::sync::Arc::new(place);
        let mut renderer = crate::Renderer::drawing(gpu, how.settings);
        renderer.fogged = how.fogged;
        let (sky, air) = sky_of(dungeon.filter(|_| how.own), how.time, how.sky);
        renderer.sky = sky;
        renderer.air = air;
        renderer.ground = Some(with_objects_as(world, ground.clone(), how.caves_as)?);
        if how.caves_as != crate::ground::caves::CavesAs::Played {
            renderer.left_out.extend(FLOORS_LEAVE_OUT);
        }
        Ok(Scene {
            ground,
            renderer,
            picture: crate::Offscreen::new(gpu, how.size.0, how.size.1),
        })
    }

    /// The camera for `view`, once everything it sees is ready to draw.
    fn look(&mut self, gpu: &crate::Gpu, view: &View, (w, h): (u32, u32)) -> Camera {
        let height = |x: f64, z: f64| self.ground.height_at(x, z).ok().flatten().unwrap_or(EMPTY_FT);
        let camera = view.camera(w as f32 / h as f32, height);
        let at = camera.at.as_dvec3();
        if self.ground.in_rock(at.x, at.y, at.z).unwrap_or(false) {
            let name = view.name.clone().unwrap_or_else(|| "a view".into());
            eprintln!(
                "{name}'s camera at [{:.0}, {:.0}, {:.0}] is in rock or under the ground, so the rock \
                 looks holed: move it into the air, a foot or more clear of the floor",
                at.x, at.y, at.z
            );
        }
        self.renderer.settle(gpu, &camera);
        camera
    }
}

/// Draws each view of `world`'s continent `continent`, with its objects, into a PNG in `out`,
/// on `gpu`: the files written, in the views' order.
pub fn draw(
    gpu: &crate::Gpu,
    world: &wanderdelve_world::World,
    continent: &str,
    list: &[View],
    out: &std::path::Path,
    how: Drawing,
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    draw_with(gpu, world, continent, list, out, how, Vec::new())
}

/// The same, with `figures` standing in it, such as the people and creatures placed there.
pub fn draw_with(
    gpu: &crate::Gpu,
    world: &wanderdelve_world::World,
    continent: &str,
    list: &[View],
    out: &std::path::Path,
    how: Drawing,
    figures: Vec<crate::characters::figures::Figure>,
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    let shown = Shown {
        figures,
        ..Shown::default()
    };
    draw_shown(gpu, world, continent, list, out, how, shown)
}

/// What's drawn in a view besides the place itself.
#[derive(Default)]
pub struct Shown {
    /// The people and creatures standing in it.
    pub figures: Vec<crate::characters::figures::Figure>,
    /// Shapes over it, such as a dungeon's masses.
    pub shapes: Vec<crate::shapes::Shape>,
    /// Floors to stand on in it that it doesn't keep, as slabs' records: a flow's masses' floors.
    pub floors: Vec<serde_json::Value>,
}

/// The same, with what `shown` gives drawn in it too.
pub fn draw_shown(
    gpu: &crate::Gpu,
    world: &wanderdelve_world::World,
    continent: &str,
    list: &[View],
    out: &std::path::Path,
    how: Drawing,
    shown: Shown,
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    std::fs::create_dir_all(out)?;
    let mut scene = Scene::new(gpu, world, continent, how, shown.floors)?;
    if !shown.figures.is_empty() {
        scene.renderer.figures = Some(std::sync::Arc::new(std::sync::Mutex::new(shown.figures)));
    }
    if !shown.shapes.is_empty() {
        scene.renderer.shapes = Some(std::sync::Arc::new(std::sync::Mutex::new(shown.shapes)));
    }
    let mut written = Vec::new();
    for (n, view) in list.iter().enumerate() {
        let camera = scene.look(gpu, view, how.size);
        scene.renderer.draw(gpu, &camera, &scene.picture.view(), how.size);
        let file = out.join(view.file_name(n));
        scene.picture.read(gpu).save(&file)?;
        written.push(file);
    }
    Ok(written)
}

/// How many frames a view's times are the middle of.
const TIMED_FRAMES: usize = 60;

/// How long a frame takes on the GPU at each view of `world`'s continent `continent`, whole as play
/// draws it, then each part of it as a render pass of its own, which costs a little more: in
/// milliseconds by name, the middle of TIMED_FRAMES frames' times. None where the GPU takes no
/// timestamps.
pub fn time(
    gpu: &crate::Gpu,
    world: &wanderdelve_world::World,
    continent: &str,
    list: &[View],
    how: Drawing,
) -> anyhow::Result<Option<Vec<Times>>> {
    let mut scene = Scene::new(gpu, world, continent, how, Vec::new())?;
    let mut all = Vec::new();
    for view in list {
        let camera = scene.look(gpu, view, how.size);
        let mut times = Times::new();
        for start in [crate::Renderer::time_frames, crate::Renderer::time_passes] {
            if !start(&mut scene.renderer, gpu) {
                return Ok(None);
            }
            let mut frames = Vec::new();
            while frames.len() < TIMED_FRAMES {
                scene.renderer.draw(gpu, &camera, &scene.picture.view(), how.size);
                gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
                frames.extend(scene.renderer.pass_times());
            }
            times.extend(middle(&frames));
        }
        all.push(times);
    }
    Ok(Some(all))
}

/// How long a frame and its parts took, in milliseconds, by name.
pub type Times = Vec<(&'static str, f64)>;

/// Each part's middle time over `frames`, which all time the same parts.
pub(crate) fn middle(frames: &[Times]) -> Times {
    let names = frames.first().into_iter().flatten().map(|(name, _)| *name);
    names
        .enumerate()
        .map(|(n, name)| {
            let mut times: Vec<f64> = frames.iter().map(|frame| frame[n].1).collect();
            times.sort_by(f64::total_cmp);
            (name, times[times.len() / 2])
        })
        .collect()
}
