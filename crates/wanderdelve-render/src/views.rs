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
