//! Views of a flow's or old dungeon's masses whole: from above at each corner and from straight
//! over them, each fitted to them all, and a label over each mass.

use glam::Vec3;
use image::RgbaImage;
use wanderdelve_render::Camera;
use wanderdelve_render::views::View;
use wanderdelve_world::masses::{Mark, MarkKind, Mass, MassType, Shape};

use crate::graph_picture::Canvas;
use crate::groups::Group;
use crate::scene_page::{Face, Key, Label, Line, Scene, hex};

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
    let corners: Vec<[f64; 3]> = masses
        .iter()
        .flat_map(|m| {
            let ys = [m.at[1], m.at[1] + m.height];
            m.outline()
                .into_iter()
                .flat_map(move |[x, z]| ys.map(|y| [x, y, z]))
        })
        .collect();
    overview_of(&corners, aspect)
}

/// The same views, of `points`: each as near as sees every one.
pub fn overview_of(points: &[[f64; 3]], aspect: f32) -> Vec<View> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let (mut lo, mut hi) = (first, first);
    for p in points {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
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
    let box_corners: Vec<Vec3> = points
        .iter()
        .map(|&[x, y, z]| Vec3::new(x as f32, y as f32, z as f32))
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
pub fn label_spots(masses: &[Mass], camera: &Camera, size: (u32, u32)) -> Vec<(String, [f32; 2])> {
    let spots: Vec<(String, [f64; 3])> = masses
        .iter()
        .map(|m| (m.name.clone(), [m.at[0], m.at[1] + m.height, m.at[2]]))
        .collect();
    spots_on(&spots, camera, size)
}

/// Where each of `spots`, a name at a point, goes on a picture `size` pixels from `camera`. Those
/// behind the camera or off the picture are left out.
pub fn spots_on(
    spots: &[(String, [f64; 3])],
    camera: &Camera,
    (w, h): (u32, u32),
) -> Vec<(String, [f32; 2])> {
    let mut out = Vec::new();
    for (name, [x, y, z]) in spots {
        let Some(p) = camera.to_screen(Vec3::new(*x as f32, *y as f32, *z as f32)) else {
            continue;
        };
        let [x, y] = [(p.x + 1.0) / 2.0 * w as f32, (1.0 - p.y) / 2.0 * h as f32];
        if (0.0..w as f32).contains(&x) && (0.0..h as f32).contains(&y) {
            out.push((name.clone(), [x, y]));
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

/// The viewer page: `masses` and `marks` drawn whole with `groups` on them, to turn, pan and zoom
/// round, each mass labelled and coloured by its space, under the title `title`.
pub fn viewer(title: &str, masses: &[Mass], marks: &[Mark], groups: &[Group]) -> String {
    let mut scene = scene(masses, marks);
    crate::group_views::add_groups(&mut scene, groups, |id| mass_name(masses, id));
    crate::scene_page::page(title, &scene)
}

/// The name of mass `id` among `masses`, or its id where it isn't there.
pub fn mass_name(masses: &[Mass], id: &str) -> String {
    let m = masses.iter().find(|m| m.id == id);
    m.map_or(id, |m| m.name.as_str()).to_string()
}

/// The scene of `masses` and `marks`: each mass's floor, ceiling and walls, its label over its
/// ceiling, and a line for each marking.
pub fn scene(masses: &[Mass], marks: &[Mark]) -> Scene {
    let mut spaces: Vec<String> = Vec::new();
    let mut scene = Scene::default();
    for m in masses {
        let space = m.space.clone().unwrap_or_else(|| m.name.clone());
        if !spaces.contains(&space) {
            spaces.push(space.clone());
        }
        let h = crate::scene_page::hue(spaces.iter().position(|s| *s == space).unwrap_or(0));
        let n = scene.labels.len();
        let hsla = |s: u32, l: u32, a: f64| format!("hsla({h:.0},{s}%,{l}%,{a})");
        let outline = m.outline();
        let (floor, top) = (m.at[1], m.at[1] + m.height);
        let ring = |y: f64| outline.iter().map(|&[x, z]| [x, y, z]).collect::<Vec<_>>();
        let face = |pts: Vec<[f64; 3]>, a: f64, on: f64, edged: Option<(f64, f64)>| Face {
            pts,
            fill: Some(hsla(45, 60, a)),
            fill_on: Some(hsla(45, 60, on)),
            edge: edged.map(|(e, _)| hsla(60, 85, e)),
            edge_on: edged.map(|(_, e)| hsla(60, 85, e)),
            label: Some(n),
        };
        // A surface mass is open to the sky: its floor alone.
        let walled = !m.is_surface();
        scene.faces.push(face(ring(floor), 0.45, 0.7, Some((0.9, 0.9))));
        if walled {
            scene.faces.push(face(ring(top), 0.06, 0.2, Some((0.5, 0.9))));
        }
        let edged = (m.shape != Shape::Round).then_some((0.45, 0.9));
        for (i, &[ax, az]) in outline.iter().enumerate().filter(|_| walled) {
            let [bx, bz] = outline[(i + 1) % outline.len()];
            let side = vec![[ax, floor, az], [bx, floor, bz], [bx, top, bz], [ax, top, az]];
            scene.faces.push(face(side, 0.08, 0.22, edged));
        }
        let xs = outline.iter().map(|p| p[0]);
        let zs = outline.iter().map(|p| p[1]);
        let middle = [
            (xs.clone().fold(f64::MAX, f64::min) + xs.fold(f64::MIN, f64::max)) / 2.0,
            (zs.clone().fold(f64::MAX, f64::min) + zs.fold(f64::MIN, f64::max)) / 2.0,
        ];
        let shape = match (m.shape, m.size) {
            (Shape::Round, _) => format!("round, {} ft across the middle", m.radius.unwrap_or(0.0)),
            (_, Some([w, d])) => format!("{w} × {d} ft"),
            _ => "box".into(),
        };
        let mut info = vec![
            format!("space: {}", m.space.as_deref().unwrap_or("none, a spare room")),
            match (m.kind, m.lifted) {
                (MassType::Surface, true) => format!("{shape}, a surface mass lifted to {floor} ft"),
                (MassType::Surface, false) => format!("{shape}, a surface mass on the ground"),
                (kind, _) => format!("{shape}, a {} mass {} ft high", kind.name(), m.height),
            },
            match m.cut {
                Some(c) => format!("cut {} ft from its middle toward {}°", c.at, c.toward),
                None => String::new(),
            },
            format!("floor at {} ft", floor),
            format!("floor {} sq ft", crate::scene_page::thousands(m.floor_area())),
        ];
        info.retain(|line| !line.is_empty());
        let touching: Vec<String> = marks
            .iter()
            .filter(|k| k.from.mass == m.id || k.to.mass == m.id)
            .map(|k| match &k.path {
                Some(path) => format!("{} ({path})", k.kind.name()),
                None => k.kind.name().to_string(),
            })
            .collect();
        if !touching.is_empty() {
            info.push(format!("markings: {}", touching.join(", ")));
        }
        let mut focus = ring(floor);
        focus.extend(ring(top));
        scene.labels.push(Label {
            name: m.name.clone(),
            at: [middle[0], top, middle[1]],
            color: format!("hsl({h:.0},70%,82%)"),
            swatch: format!("hsl({h:.0},45%,55%)"),
            info,
            focus,
            note: format!("{floor} ft"),
            order: floor,
            hover: false,
        });
    }
    for k in marks {
        scene.lines.push(Line {
            a: k.from.at,
            b: k.to.at,
            color: hex(wanderdelve_render::masses::mark_color(k.kind)),
            width: 3.0,
        });
    }
    scene.legend = MarkKind::ALL
        .iter()
        .map(|&(kind, name)| Key {
            name: name.into(),
            color: hex(wanderdelve_render::masses::mark_color(kind)),
        })
        .collect();
    scene
}

#[cfg(test)]
#[path = "mass_views_tests.rs"]
mod tests;
