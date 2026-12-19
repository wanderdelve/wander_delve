//! Portals as you see them: each end a sheet of light standing in its opening, with the name of
//! where it goes over it as you get close. The server takes you through as you walk into one.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use egui::{Color32, Painter, Rect};
use glam::{Mat4, Vec3};
use wanderdelve_protocol::messages::ShutPortal;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, ShapeVertex, repeating_layer};
use wanderdelve_world::dungeons::{Dungeon, End, Way};
use wanderdelve_world::source::Source;

use crate::hud;

/// How near you are to a portal when its name shows whole, and when it starts to show, in feet.
const NAMED_FT: f64 = 45.0;
const NAME_FROM_FT: f64 = 60.0;
/// How far over a portal its name stands, in feet, and how big it is beside a nameplate's.
const NAME_OVER_FT: f32 = 1.0;
const NAME_SIZE: f32 = 1.5;

/// How dark the sheet behind the light is, so what's behind a portal hardly shows.
const DEEP: [f32; 4] = [0.05, 0.07, 0.22, 0.98];
const LIGHT: [f32; 3] = [0.35, 0.5, 1.0];
const BRIGHT: [f32; 3] = [0.85, 0.93, 1.0];
/// How far in from its edge the brighter rim starts, as a share of the way out.
const RIM_FROM: f32 = 0.72;
/// How far out the rippling light goes, as a share of the way.
const FACE: f32 = 0.88;
/// How many corners go round a sheet.
const ROUND: u32 = 96;

/// An end of a portal where you are, the place it goes, a dungeon or a continent, and that place's
/// name.
#[derive(Debug, Clone, PartialEq)]
pub struct Portal {
    /// Its id in its dungeon.
    pub id: String,
    pub end: End,
    pub place: String,
    pub to: String,
    /// Why it won't have you now, when it won't.
    pub shut: Option<String>,
}

/// The ends of `dungeons`' portals on continent `land`, or in `inside` for one in a dungeon.
pub fn here(
    source: &Source,
    dungeons: &BTreeMap<String, Dungeon>,
    land: &str,
    inside: Option<&Dungeon>,
) -> Vec<Portal> {
    let mut out = Vec::new();
    if let Some(dungeon) = inside {
        for Way::Portal {
            id, inside, world, ..
        } in &dungeon.ways
        {
            let name = source
                .land(&world.land)
                .and_then(|l| l.settings.get("name")?.as_str());
            out.push(Portal {
                id: id.clone(),
                end: *inside,
                place: world.land.clone(),
                to: name.unwrap_or_default().to_string(),
                shut: None,
            });
        }
        return out;
    }
    for dungeon in dungeons.values() {
        for Way::Portal { id, world, .. } in dungeon.ways.iter() {
            if world.land == land {
                out.push(Portal {
                    id: id.clone(),
                    end: world.end,
                    place: dungeon.id.clone(),
                    to: dungeon.name.clone(),
                    shut: None,
                });
            }
        }
    }
    out
}

/// Shuts those of `portals` the server says won't have you, and opens the rest.
pub fn shut(portals: &mut [Portal], shut: &[ShutPortal]) {
    for p in portals {
        let why = shut.iter().find(|s| s.dungeon == p.place && s.portal == p.id);
        p.shut = why.map(|s| s.why.clone());
    }
}

/// A sheet standing up from its foot's middle, a foot wide and a foot high, facing z: nearly
/// square, its corners rounded, from `inner` of the way out to its edge. Its texture runs round it
/// from its foot and out, so it can fade at its rim, or with `flat` lies straight across it.
fn sheet(inner: f32, flat: bool) -> Mesh {
    let mut mesh = Mesh::default();
    for j in 0..=1u32 {
        for i in 0..=ROUND {
            let round = i as f32 / ROUND as f32;
            let (sin, cos) = ((round - 0.25) * std::f32::consts::TAU).sin_cos();
            // Where the way out at this angle meets a square with rounded corners.
            let out = (cos.abs().powi(8) + sin.abs().powi(8)).powf(-1.0 / 8.0) / 2.0;
            // A flat one can't fade, so it stops short, under the rim.
            let out = if flat { out * FACE } else { out };
            let r = out * if j == 0 { inner } else { 1.0 };
            let v = match (j, inner > 0.0) {
                // A whole sheet starts half way out in its middle, so only its rim fades.
                (0, false) => 0.5,
                (j, _) => j as f32,
            };
            let place = [cos * r, sin * r + 0.5, 0.0];
            mesh.corners.push(ShapeVertex {
                place,
                normal: [0.0, 0.0, 1.0],
                uv: if flat { [place[0], place[1]] } else { [round, v] },
            });
        }
    }
    for i in 0..ROUND {
        let (a, b) = (i, i + ROUND + 1);
        mesh.triangles.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
    }
    mesh
}

static DARK: LazyLock<Arc<Mesh>> = LazyLock::new(|| Arc::new(sheet(0.0, false)));
static LIT: LazyLock<Arc<Mesh>> = LazyLock::new(|| Arc::new(sheet(0.0, true)));
static RIM: LazyLock<Arc<Mesh>> = LazyLock::new(|| Arc::new(sheet(RIM_FROM, false)));

/// The light in each of `portals` at `now` seconds: a dark sheet, light rippling down it, and a
/// brighter rim.
pub fn shapes(portals: &[Portal], now: f64) -> Vec<Shape> {
    portals.iter().flat_map(|p| of(&p.end, now)).collect()
}

fn of(end: &End, now: f64) -> [Shape; 3] {
    let at = glam::DVec3::from(end.at).as_vec3();
    let size = Vec3::new(end.width as f32, end.height as f32, 1.0);
    let model = (Mat4::from_translation(at) * Mat4::from_rotation_y(end.yaw as f32) * Mat4::from_scale(size))
        .to_cols_array_2d();
    // Wrapped, so it stays fine-grained however long the app's been open: every scroll below
    // comes round whole in it.
    let time = (now % 500.0) as f32;
    let layer =
        |mesh: &Arc<Mesh>, color: [f32; 4], hot: [f32; 4], flow: [f32; 4], edge: f32, texture| Shape {
            geometry: Geometry::Mesh(mesh.clone()),
            look: ShapeLook {
                model,
                color,
                hot,
                repeat_scroll: flow,
                play: [time, edge, 0.0, 0.0],
                misc: match texture {
                    Some(name) => [0.0, repeating_layer(name) as f32, 0.0, 0.0],
                    None => [0.0, 0.0, 1.0, 0.0],
                },
            },
        };
    let [r, g, b] = LIGHT;
    let [hr, hg, hb] = BRIGHT;
    // A hot's last number is how much it hides what's behind: light only adds.
    [
        layer(
            &DARK,
            DEEP,
            [DEEP[0], DEEP[1], DEEP[2], 1.0],
            [1.0, 1.0, 0.0, 0.0],
            0.08,
            None,
        ),
        layer(
            &LIT,
            [r, g, b, 0.75],
            [hr, hg, hb, 0.0],
            [0.8, 1.0, 0.03, 0.06],
            0.0,
            Some("energy"),
        ),
        layer(
            &RIM,
            [r, g, b, 1.0],
            [hr, hg, hb, 0.0],
            [4.0, 1.0, -0.1, 0.0],
            0.45,
            Some("energy"),
        ),
    ]
}

/// How whole a portal's name shows, 0 to 1, with you `feet` from it.
fn shown(feet: f64) -> f32 {
    ((NAME_FROM_FT - feet) / (NAME_FROM_FT - NAMED_FT)).clamp(0.0, 1.0) as f32
}

/// Draws the names of those of `portals` near `you` over them in `view`.
pub fn names(painter: &Painter, view: Rect, portals: &[Portal], you: [f64; 3], camera: &Camera) {
    let size = (hud::NAME_SCREEN * view.height()).max(hud::NAME_MIN_PX) * NAME_SIZE;
    for p in portals.iter().filter(|p| !p.to.is_empty()) {
        let at = glam::DVec3::from(p.end.at);
        let alpha = shown(at.distance(you.into()));
        let top = at.as_vec3() + Vec3::Y * (p.end.height as f32 + NAME_OVER_FT);
        if alpha > 0.0
            && let Some(at) = hud::on_view(camera, view, top)
        {
            hud::name_over(painter, at, &p.to, size, Color32::WHITE, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portals_here_are_the_lands_outside_and_the_dungeons_own_inside() {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let land = package.lands.get_mut("main").unwrap();
        land.settings.insert("name".into(), "The Glen".into());
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let outside = here(&source, &dungeons, "main", None);
        assert_eq!(outside.len(), 1);
        assert_eq!(
            (outside[0].to.as_str(), outside[0].end.at[2]),
            ("The Cellar", 136.0)
        );
        assert!(here(&source, &dungeons, "isle", None).is_empty());
        let inside = here(&source, &dungeons, "main", dungeons.values().next());
        assert_eq!(inside.len(), 1);
        assert_eq!((inside[0].to.as_str(), inside[0].end.at[2]), ("The Glen", 130.0));
    }

    #[test]
    fn a_portals_light_fills_its_opening_and_faces_as_it_does() {
        let mut end = End::new([100.0, 10.0, 50.0], std::f64::consts::FRAC_PI_2);
        end.width = 6.0;
        let portal = Portal {
            id: String::new(),
            end,
            place: String::new(),
            to: String::new(),
            shut: None,
        };
        let light = shapes(&[portal], 3.0);
        assert_eq!(light.len(), 3);
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        for shape in light {
            let model = Mat4::from_cols_array_2d(&shape.look.model);
            for c in shape.geometry.mesh().0 {
                let p = model.transform_point3(c.place.into());
                (lo, hi) = (lo.min(p), hi.max(p));
            }
        }
        // Facing east, it's 6 ft from north to south and 10 ft high.
        assert!((lo - Vec3::new(100.0, 10.0, 47.0)).length() < 0.01, "{lo}");
        assert!((hi - Vec3::new(100.0, 20.0, 53.0)).length() < 0.01, "{hi}");
    }

    #[test]
    fn a_portals_name_comes_up_as_you_get_close() {
        assert_eq!(
            (shown(80.0), shown(60.0), shown(45.0), shown(5.0)),
            (0.0, 0.0, 1.0, 1.0)
        );
        assert!((0.4..0.6).contains(&shown(52.5)));
    }
}
