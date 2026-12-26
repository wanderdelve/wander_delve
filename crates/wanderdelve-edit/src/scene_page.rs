//! A page that shows a scene in 3D, to turn, pan and zoom round in a browser: see-through faces,
//! lines and labels, with a list to go to each label by and a legend. One file that downloads
//! nothing. The masses view and the floor plan view are both drawn on it.

use serde::Serialize;

/// What's in a scene.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Scene {
    pub faces: Vec<Face>,
    pub lines: Vec<Line>,
    pub labels: Vec<Label>,
    pub legend: Vec<Key>,
}

/// A flat face, its corners going round, filled and edged in CSS colours; brighter while the label
/// it belongs to is picked.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    pub pts: Vec<[f64; 3]>,
    pub fill: Option<String>,
    pub edge: Option<String>,
    pub fill_on: Option<String>,
    pub edge_on: Option<String>,
    /// The label it belongs to, by its place in the scene's labels.
    pub label: Option<usize>,
}

/// A line `width` pixels wide.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Line {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub color: String,
    pub width: f64,
}

/// A name set out beside the drawing and joined to `at` by a line, listed by `order`, highest
/// first, beside its `note`, with `info` shown when it's picked. Going to it fits `focus` in the
/// view.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Label {
    pub name: String,
    pub at: [f64; 3],
    pub color: String,
    pub swatch: String,
    pub info: Vec<String>,
    pub focus: Vec<[f64; 3]>,
    pub note: String,
    pub order: f64,
    /// Shown at its spot only while it's pointed at or picked, not set out beside the drawing.
    pub hover: bool,
}

/// One of the legend's colours and what it means.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Key {
    pub name: String,
    pub color: String,
}

/// The page showing `scene`, titled `title`.
pub fn page(title: &str, scene: &Scene) -> String {
    let data = serde_json::to_string(scene).unwrap_or_else(|_| "{}".into());
    // Nothing in the data may close the page's script.
    let data = data.replace("</", "<\\/");
    let title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    include_str!("scene_viewer.html")
        .replace("__TITLE__", &title)
        .replace("__DATA__", &data)
}

/// The colour a set of things is each given, by its place among them, as a hue in degrees.
pub fn hue(n: usize) -> f64 {
    (n as f64 * 137.508) % 360.0
}

/// `n` rounded, with commas between its thousands.
pub fn thousands(n: f64) -> String {
    let digits = format!("{:.0}", n.abs());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    match n < -0.5 {
        true => format!("-{out}"),
        false => out,
    }
}

/// A colour, each part 0 to 1, as #rrggbb.
pub fn hex(c: [f32; 3]) -> String {
    let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", part(c[0]), part(c[1]), part(c[2]))
}
