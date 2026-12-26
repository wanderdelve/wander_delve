//! Views of a dungeon's masses whole: from above at each corner and from straight over them, each
//! fitted to them all, and a label over each mass.

use glam::Vec3;
use image::RgbaImage;
use serde_json::{Value, json};
use wanderdelve_render::Camera;
use wanderdelve_render::views::View;
use wanderdelve_world::masses::{Mark, MarkKind, Mass, Shape};

use crate::graph_picture::Canvas;

/// How wide the overview's camera sees top to bottom, degrees, and how far it looks down from the
/// corners, degrees.
pub const FOV_DEG: f32 = 45.0;
pub const DOWN_DEG: f32 = 35.0;
/// How much room is left round the masses, as a share of their size.
const ROOM: f64 = 1.1;
/// The labels' text size, pixels, and their colours.
const LABEL_PX: f32 = 15.0;
const LABEL_INK: [u8; 3] = [245, 246, 250];
const LABEL_BACK: [u8; 3] = [28, 32, 44];

/// The box round `masses`, [x0, y0, z0] to [x1, y1, z1], floors to ceilings; None for none.
pub fn bounds(masses: &[Mass]) -> Option<[[f64; 3]; 2]> {
    let mut out: Option<[[f64; 3]; 2]> = None;
    for m in masses {
        for [x, z] in m.outline() {
            for y in [m.at[1], m.at[1] + m.height] {
                let b = out.get_or_insert([[x, y, z], [x, y, z]]);
                b[0] = [b[0][0].min(x), b[0][1].min(y), b[0][2].min(z)];
                b[1] = [b[1][0].max(x), b[1][1].max(y), b[1][2].max(z)];
            }
        }
    }
    out
}

/// The views of `masses` whole, named for where each looks from: from above at each corner, then
/// from straight over them, north at the top. Each is as near as sees every corner of every mass,
/// `aspect` wide, with a little room.
pub fn overview(masses: &[Mass], aspect: f32) -> Vec<View> {
    let Some([lo, hi]) = bounds(masses) else {
        return Vec::new();
    };
    let middle = Vec3::new(
        ((lo[0] + hi[0]) / 2.0) as f32,
        ((lo[1] + hi[1]) / 2.0) as f32,
        ((lo[2] + hi[2]) / 2.0) as f32,
    );
    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let radius = (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt() / 2.0;
    let half = (FOV_DEG / 2.0).to_radians();
    let narrowest = half.min((half.tan() * aspect).atan());
    let away = (radius * ROOM / f64::from(narrowest.sin())) as f32;
    let views = [
        ("from-the-north-west", 45.0, -DOWN_DEG),
        ("from-the-south-west", 135.0, -DOWN_DEG),
        ("from-the-south-east", 225.0, -DOWN_DEG),
        ("from-the-north-east", 315.0, -DOWN_DEG),
        ("from-above", 180.0, -89.9),
    ];
    let box_corners: Vec<Vec3> = masses
        .iter()
        .flat_map(|m| {
            let ys = [m.at[1], m.at[1] + m.height];
            m.outline()
                .into_iter()
                .flat_map(move |[x, z]| ys.map(|y| Vec3::new(x as f32, y as f32, z as f32)))
        })
        .collect();
    views
        .iter()
        .map(|&(name, heading, tilt)| {
            // Nearer till the farthest corner out is at the edge, a few times over, since how far out
            // a corner looks isn't quite in step with how far away the camera is.
            let mut away = away;
            for _ in 0..4 {
                let camera = looking_at(name, middle, heading, tilt, away).camera(aspect, |_, _| 0.0);
                let reach = box_corners
                    .iter()
                    .filter_map(|&c| camera.to_screen(c))
                    .map(|p| p.x.abs().max(p.y.abs()))
                    .fold(0.0f32, f32::max);
                if reach > 0.0 {
                    away *= reach * (ROOM as f32) / FILL;
                }
            }
            looking_at(name, middle, heading, tilt, away)
        })
        .collect()
}

/// How far across the picture, from its middle to its edge, the farthest corner comes.
const FILL: f32 = 0.92;

/// The view `away` feet from `middle`, looking at it toward `heading` and `tilt` degrees.
fn looking_at(name: &str, middle: Vec3, heading: f32, tilt: f32, away: f32) -> View {
    let camera = Camera {
        at: Vec3::ZERO,
        heading,
        tilt,
        fov: FOV_DEG,
        aspect: 1.0,
    };
    let at = middle - camera.forward() * away;
    View {
        name: Some(name.into()),
        at: vec![f64::from(at.x), f64::from(at.y), f64::from(at.z)],
        above: 0.0,
        heading,
        tilt,
        fov: FOV_DEG,
    }
}

/// Where each of `masses`' labels goes on a picture `size` pixels from `camera`: over the middle
/// of its ceiling. Those behind the camera or off the picture are left out.
pub fn label_spots(masses: &[Mass], camera: &Camera, (w, h): (u32, u32)) -> Vec<(String, [f32; 2])> {
    let mut out = Vec::new();
    for m in masses {
        let top = Vec3::new(m.at[0] as f32, (m.at[1] + m.height) as f32, m.at[2] as f32);
        let Some(p) = camera.to_screen(top) else { continue };
        let [x, y] = [(p.x + 1.0) / 2.0 * w as f32, (1.0 - p.y) / 2.0 * h as f32];
        if (0.0..w as f32).contains(&x) && (0.0..h as f32).contains(&y) {
            out.push((m.name.clone(), [x, y]));
        }
    }
    out
}

/// `image` with each of `labels` on it, centred on its spot over a dark band, each moved down
/// clear of those drawn before it.
pub fn labelled(image: RgbaImage, labels: &[(String, [f32; 2])]) -> RgbaImage {
    let mut c = Canvas::on(image);
    let mut taken: Vec<[f32; 4]> = Vec::new();
    let mut order: Vec<&(String, [f32; 2])> = labels.iter().collect();
    order.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    for (text, [x, y]) in order.into_iter().map(|(t, p)| (t, *p)) {
        let wide = c.text_width(text, LABEL_PX);
        let l = x - wide / 2.0;
        let band = |y: f32| [l - 4.0, y - LABEL_PX - 2.0, l + wide + 4.0, y + 4.0];
        let mut y = y;
        while let Some(clash) = taken.iter().find(|o| overlap(**o, band(y))) {
            y = clash[3] + LABEL_PX + 3.0;
        }
        taken.push(band(y));
        c.rect(band(y), LABEL_BACK);
        c.text(text, [l, y], LABEL_PX, LABEL_INK);
    }
    c.image
}

/// Whether two boxes, [left, top, right, bottom], overlap.
fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The viewer page: one file with no downloads, `masses` and `marks` drawn whole in it, to turn,
/// pan and zoom round, with each mass labelled, under the title `title`.
pub fn viewer(title: &str, masses: &[Mass], marks: &[Mark]) -> String {
    let data = json!({
        "masses": masses.iter().map(viewer_mass).collect::<Vec<_>>(),
        "marks": marks.iter().map(|k| json!({
            "kind": k.kind.name(),
            "color": hex(wanderdelve_render::masses::mark_color(k.kind)),
            "path": k.path,
            "from": k.from.at,
            "to": k.to.at,
            "from_mass": k.from.mass,
            "to_mass": k.to.mass,
        })).collect::<Vec<_>>(),
        "kinds": MarkKind::ALL.iter().map(|&(kind, name)| json!({
            "name": name,
            "color": hex(wanderdelve_render::masses::mark_color(kind)),
        })).collect::<Vec<_>>(),
    });
    // Nothing in the data may close the page's script.
    let data = data.to_string().replace("</", "<\\/");
    let title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    include_str!("mass_viewer.html")
        .replace("__TITLE__", &title)
        .replace("__DATA__", &data)
}

fn viewer_mass(m: &Mass) -> Value {
    json!({
        "id": m.id,
        "name": m.name,
        "space": m.space,
        "shape": if m.shape == Shape::Round { "round" } else { "box" },
        "size": m.size,
        "radius": m.radius,
        "y": m.at[1],
        "height": m.height,
        "area": m.floor_area(),
        "outline": m.outline(),
    })
}

/// A colour, each part 0 to 1, as #rrggbb.
fn hex(c: [f32; 3]) -> String {
    let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", part(c[0]), part(c[1]), part(c[2]))
}

#[cfg(test)]
#[path = "mass_views_tests.rs"]
mod tests;
