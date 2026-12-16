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
    pub night: bool,
}

/// `ground`, a Land's of `world`, with the world's packages' objects and paint.
pub fn with_objects(
    world: &wanderdelve_world::World,
    ground: std::sync::Arc<wanderdelve_ground::Ground>,
) -> anyhow::Result<crate::ground::loader::Shared> {
    let set = &world.source.set;
    let catalogue = crate::objects::Catalogue::read(set)?.owned_by(&world.source.slug);
    let grounds = crate::ground::textures::GroundTextures::read(set)?;
    Ok(std::sync::Arc::new(crate::objects::WithObjects {
        inner: ground,
        catalogue: std::sync::Arc::new(catalogue),
        grounds: std::sync::Arc::new(grounds),
    }))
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
    use std::sync::Arc;

    let ground = Arc::new(wanderdelve_ground::Ground::of(world.source.clone(), continent));
    let height = |x: f64, z: f64| ground.height_at(x, z).ok().flatten().unwrap_or(EMPTY_FT);
    std::fs::create_dir_all(out)?;
    let mut renderer = crate::Renderer::new(gpu);
    renderer.fogged = how.fogged;
    if how.night {
        use crate::day_night::{MIDNIGHT, sky_at};
        renderer.sky = crate::sky::Sky::at(&sky_at(MIDNIGHT));
    }
    renderer.ground = Some(with_objects(world, ground.clone())?);
    let (w, h) = how.size;
    let picture = crate::Offscreen::new(gpu, w, h);
    let mut written = Vec::new();
    for (n, view) in list.iter().enumerate() {
        let camera = view.camera(w as f32 / h as f32, height);
        renderer.settle(gpu, &camera);
        renderer.draw(gpu, &camera, &picture.view(), how.size);
        let file = out.join(view.file_name(n));
        picture.read(gpu).save(&file)?;
        written.push(file);
    }
    Ok(written)
}
