//! Portals as you see them: each end a sheet of light standing in its opening, with the name of
//! where it goes over it as you get close. The light moves out of its middle at the end in the world
//! and into it at the other,
//! and it's nearly still and dim in one that won't have you, with why under its name. The server takes you through as you walk into one.
//! An open end nothing's joined to is dark and still, with no name, and stops you like a wall. One
//! joined to a Linkstone is named for where the stone is.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use egui::{Color32, Painter, Rect};
use glam::{Mat4, Vec3};
use wanderdelve_protocol::messages::ShutPortal;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, ShapeVertex};
use wanderdelve_world::dungeons::{Color, Dungeon, End, Pattern, Place, PortalEnd, Way, dormant_ends};
use wanderdelve_world::source::Source;

use crate::hud;

/// How near you are to a portal when its name shows whole, and when it starts to show, in feet.
const NAMED_FT: f64 = 45.0;
const NAME_FROM_FT: f64 = 60.0;
/// How far over a portal its name stands, in feet, and how big it is beside a nameplate's.
const NAME_OVER_FT: f32 = 1.0;
const NAME_SIZE: f32 = 1.5;

/// How fast a portal's light stills as it shuts and starts up again as it opens, the share of the way
/// left it goes a second, and how much slower it moves once it's still.
const STILLS: f64 = 2.5;
const STILLED: f64 = 0.92;
/// What color why a portal won't have you is in, under its name.
const WHY: Color32 = Color32::from_rgb(0xff, 0xb0, 0x9c);

/// A dormant end's light, unless it has its own color, and how much of its color shows.
const DORMANT: Color = Color([40, 44, 58]);
const DORMANT_LIGHT: f32 = 0.25;

/// How far out a portal's sheet goes past its opening, for the haze round it, as a share of the way.
const HAZE: f32 = 1.28;

/// An end of a portal where you are, the place it goes, a dungeon or a continent, and that place's
/// name.
#[derive(Debug, Clone, PartialEq)]
pub struct Portal {
    /// Its id in its dungeon.
    pub id: String,
    pub end: End,
    pub place: String,
    pub to: String,
    pub pattern: Pattern,
    pub color: Color,
    /// Whether its light moves into its middle, as it does at the end you come out of it by.
    pub inward: bool,
    /// Its light's own time, in seconds.
    pub clock: f64,
    /// How still and dim its light is, 0 to 1.
    pub still: f64,
    /// Why it won't have you now, when it won't.
    pub shut: Option<String>,
    /// Whether it's an open end nothing's joined to, which goes nowhere.
    pub dormant: bool,
}

/// The ends of `dungeons`' portals on continent `land`, or in `inside` for one in a dungeon.
pub fn here(
    source: &Source,
    dungeons: &BTreeMap<String, Dungeon>,
    land: &str,
    inside: Option<&Dungeon>,
) -> Vec<Portal> {
    let mut out = dormant(source, land, inside);
    out.extend(to_stones(source, dungeons, land, inside));
    if let Some(dungeon) = inside {
        for way in &dungeon.ways {
            let Way::Portal { inside, world, .. } = way;
            let name = source
                .land(&world.land)
                .and_then(|l| l.settings.get("name")?.as_str());
            out.push(end_of(
                dungeon,
                way,
                *inside,
                &world.land,
                name.unwrap_or_default(),
                true,
            ));
        }
        return out;
    }
    for dungeon in dungeons.values() {
        for way in &dungeon.ways {
            let Way::Portal { world, .. } = way;
            if world.land == land {
                out.push(end_of(dungeon, way, world.end, &dungeon.id, &dungeon.name, false));
            }
        }
    }
    out
}

/// Whether portal end `e` stands on continent `land`, or in `inside`.
fn stands_here(e: &PortalEnd, land: &str, inside: Option<&Dungeon>) -> bool {
    match (&e.place, inside) {
        (Place::Dungeon(id), Some(d)) => *id == d.id,
        (Place::Land(key), None) => key == land,
        _ => false,
    }
}

/// The ends joined to Linkstones on continent `land`, or in `inside`: each named for where its stone
/// is, the stone's title or its place's name, and lit as the end says or else as the stone is.
fn to_stones(
    source: &Source,
    dungeons: &BTreeMap<String, Dungeon>,
    land: &str,
    inside: Option<&Dungeon>,
) -> Vec<Portal> {
    let stones = wanderdelve_world::linkstones::linkstones(source);
    let joined = wanderdelve_world::joins::stone_portals(source);
    let here = joined.into_iter().filter(|j| stands_here(&j.end, land, inside));
    here.filter_map(|j| {
        let stone = stones.iter().find(|s| s.name == j.stone)?;
        let (place, name) = match &stone.place {
            Place::Land(key) => (
                key,
                source.land(key).and_then(|l| l.settings.get("name")?.as_str()),
            ),
            Place::Dungeon(id) => (id, dungeons.get(id).map(|d| d.name.as_str())),
        };
        Some(Portal {
            id: j.end.id,
            end: j.end.end,
            place: place.clone(),
            to: stone.title.clone().or(name.map(String::from)).unwrap_or_default(),
            pattern: j.end.pattern.unwrap_or(stone.pattern),
            color: j.end.color.unwrap_or(stone.color),
            inward: inside.is_some(),
            clock: 0.0,
            still: 0.0,
            shut: None,
            dormant: false,
        })
    })
    .collect()
}

/// The open ends with nothing joined to them on continent `land`, or in `inside`.
fn dormant(source: &Source, land: &str, inside: Option<&Dungeon>) -> Vec<Portal> {
    let ends = dormant_ends(source)
        .into_iter()
        .filter(|e| stands_here(e, land, inside));
    ends.map(|e| Portal {
        id: e.id,
        end: e.end,
        place: String::new(),
        to: String::new(),
        pattern: e.pattern.unwrap_or_default(),
        color: e.color.unwrap_or(DORMANT),
        inward: false,
        clock: 0.0,
        still: 1.0,
        shut: None,
        dormant: true,
    })
    .collect()
}

/// An end of `dungeon`'s portal `way`, going to `place`, which is called `to`.
fn end_of(dungeon: &Dungeon, way: &Way, end: End, place: &str, to: &str, inward: bool) -> Portal {
    let Way::Portal {
        id, pattern, color, ..
    } = way;
    Portal {
        id: id.clone(),
        end,
        place: place.into(),
        to: to.into(),
        pattern: *pattern,
        color: color.unwrap_or(dungeon.color()),
        inward,
        clock: 0.0,
        still: 0.0,
        shut: None,
        dormant: false,
    }
}

/// Moves the light in `portals` on `dt` seconds, stilling it in those that are shut.
pub fn pass(portals: &mut [Portal], dt: f64) {
    for p in portals {
        let goal = if p.shut.is_some() || p.dormant { 1.0 } else { 0.0 };
        p.still += (goal - p.still) * (1.0 - (-dt * STILLS).exp());
        let moved = dt * (1.0 - STILLED * p.still);
        p.clock += if p.inward { -moved } else { moved };
    }
}

/// Shuts those of `portals` the server says won't have you, and opens the rest.
pub fn shut(portals: &mut [Portal], shut: &[ShutPortal]) {
    for p in portals {
        let why = shut.iter().find(|s| s.dungeon == p.place && s.portal == p.id);
        p.shut = why.map(|s| s.why.clone());
    }
}

/// A sheet standing up from its foot's middle, facing z, its opening a foot wide and a foot high and
/// the haze past that. Its texture goes from -0.5 to 0.5 across the opening and up it.
static SHEET: LazyLock<Arc<Mesh>> = LazyLock::new(|| {
    let far = HAZE / 2.0;
    let corner = |(x, y): (f32, f32)| ShapeVertex {
        place: [x, y + 0.5, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [x, y],
    };
    Arc::new(Mesh {
        corners: [(-far, -far), (far, -far), (far, far), (-far, far)]
            .map(corner)
            .into(),
        triangles: vec![0, 1, 2, 0, 2, 3],
    })
});

/// A pattern's number in `passes/portals.wgsl` and `passes/linkstones.wgsl`.
pub(crate) fn pattern_number(pattern: Pattern) -> f32 {
    let n = Pattern::ALL.iter().position(|(p, _)| *p == pattern);
    n.expect("every pattern's listed") as f32
}

/// The light in each of `portals`.
pub fn shapes(portals: &[Portal]) -> Vec<Shape> {
    portals.iter().map(light).collect()
}

/// The light of `end` as it moves out, `clock` seconds in, or into it with `inward`.
pub fn end_light(end: End, (pattern, color): (Pattern, Color), inward: bool, clock: f64) -> Shape {
    light(&Portal {
        id: String::new(),
        end,
        place: String::new(),
        to: String::new(),
        pattern,
        color,
        inward,
        clock: if inward { -clock } else { clock },
        still: 0.0,
        shut: None,
        dormant: false,
    })
}

fn light(p: &Portal) -> Shape {
    let at = glam::DVec3::from(p.end.at).as_vec3();
    let size = Vec3::new(p.end.width as f32, p.end.height as f32, 1.0);
    let model = Mat4::from_translation(at) * Mat4::from_rotation_y(p.end.yaw as f32) * Mat4::from_scale(size);
    let [r, g, b] = p.color.0.map(|c| f32::from(c) / 255.0);
    // Its brightest parts are nearly white, or barely lit in a dormant one.
    let ([r, g, b], [hr, hg, hb]) = match p.dormant {
        true => (
            [r, g, b].map(|c| c * DORMANT_LIGHT),
            [r, g, b].map(|c| c * DORMANT_LIGHT),
        ),
        false => ([r, g, b], [r, g, b].map(|c| 0.85 + 0.15 * c)),
    };
    Shape {
        geometry: Geometry::Mesh(SHEET.clone()),
        look: ShapeLook {
            model: model.to_cols_array_2d(),
            color: [r, g, b, 1.0],
            hot: [hr, hg, hb, 1.0],
            repeat_scroll: [size.x / size.y, pattern_number(p.pattern), 0.0, 0.0],
            play: [p.clock as f32, p.still as f32, 0.0, 0.0],
            misc: [0.0, 0.0, 0.0, 1.0],
        },
    }
}

/// How whole a portal's name shows, 0 to 1, with you `feet` from it.
fn shown(feet: f64) -> f32 {
    ((NAME_FROM_FT - feet) / (NAME_FROM_FT - NAMED_FT)).clamp(0.0, 1.0) as f32
}

/// Draws the names of those of `portals` near `you` over them in `view`, with why one won't have you
/// under its name.
pub fn names(painter: &Painter, view: Rect, portals: &[Portal], you: [f64; 3], camera: &Camera) {
    let size = (hud::NAME_SCREEN * view.height()).max(hud::NAME_MIN_PX) * NAME_SIZE;
    for p in portals.iter().filter(|p| !p.to.is_empty()) {
        let at = glam::DVec3::from(p.end.at);
        let alpha = shown(at.distance(you.into()));
        let top = at.as_vec3() + Vec3::Y * (p.end.height as f32 + NAME_OVER_FT);
        if alpha > 0.0
            && let Some(at) = hud::on_view(camera, view, top)
        {
            let mut over = at;
            if let Some(why) = &p.shut {
                let small = size / NAME_SIZE;
                hud::name_over(painter, at, why, small, WHY, alpha);
                over.y -= small * 1.3;
            }
            hud::name_over(painter, over, &p.to, size, Color32::WHITE, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dungeon_of_one() -> Dungeon {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        dungeons.into_values().next().unwrap()
    }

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
    fn an_open_end_nothing_is_joined_to_is_here_dark_still_and_nameless() {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let land = package.lands.get_mut("main").unwrap();
        let door = land.records.get_mut("portals", "door").unwrap();
        door.insert("name".into(), "slot".into());
        door.insert("open".into(), true.into());
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let mut outside = here(&source, &dungeons, "main", None);
        assert_eq!(outside.len(), 1);
        let p = &outside[0];
        assert!(p.dormant && p.to.is_empty() && p.still == 1.0, "{p:?}");
        assert!(here(&source, &dungeons, "main", dungeons.values().next()).is_empty());
        pass(&mut outside, 1.0);
        assert_eq!(outside[0].still, 1.0, "it stays still");
        let look = shapes(&outside)[0].look;
        assert!(
            look.color[..3].iter().chain(&look.hot[..3]).all(|c| *c < 0.1),
            "{look:?}"
        );
    }

    #[test]
    fn an_end_joined_to_a_stone_is_named_for_the_stones_place_and_lit_like_it() {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let mut world = package
            .records
            .get("world", "settings")
            .cloned()
            .unwrap_or_default();
        world.insert("joins".into(), serde_json::json!([["gate", "town"]]));
        package.records.insert("world", "settings", world).unwrap();
        let land = package.lands.get_mut("main").unwrap();
        land.settings.insert("name".into(), "The Glen".into());
        land.records.remove("portals", "door");
        let stone = serde_json::json!({"id": "town", "name": "town", "at": [9, 0, 9], "open": true, "color": "#102030"});
        land.records
            .insert("linkstones", "town", stone.as_object().unwrap().clone())
            .unwrap();
        let cellar = package
            .dungeons
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        let door = cellar.records.get_mut("portals", "door").unwrap();
        door.insert("name".into(), "gate".into());
        door.insert("open".into(), true.into());
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        assert!(
            here(&source, &dungeons, "main", None).is_empty(),
            "nothing outside"
        );
        let inside = here(&source, &dungeons, "main", dungeons.values().next());
        assert_eq!(inside.len(), 1);
        let p = &inside[0];
        assert_eq!(
            (p.to.as_str(), p.place.as_str(), p.dormant),
            ("The Glen", "main", false)
        );
        assert_eq!(p.color, Color([0x10, 0x20, 0x30]), "the stone's");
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
            pattern: Pattern::PoolRings,
            color: Color([255, 0, 0]),
            inward: false,
            clock: 3.0,
            still: 0.0,
            shut: None,
            dormant: false,
        };
        let light = shapes(&[portal]);
        assert_eq!(light.len(), 1);
        let look = light[0].look;
        assert_eq!((look.repeat_scroll[0], look.repeat_scroll[1]), (0.6, 2.0));
        assert!(look.color == [1.0, 0.0, 0.0, 1.0] && look.hot[1] > 0.8);
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        for shape in light {
            let model = Mat4::from_cols_array_2d(&shape.look.model);
            for c in shape.geometry.mesh().0 {
                // The opening itself, less the haze past it.
                let [x, y, z] = c.place;
                let p = Vec3::new(x / HAZE, (y - 0.5) / HAZE + 0.5, z);
                let p = model.transform_point3(p);
                (lo, hi) = (lo.min(p), hi.max(p));
            }
        }
        // Facing east, it's 6 ft from north to south and 10 ft high.
        assert!((lo - Vec3::new(100.0, 10.0, 47.0)).length() < 0.01, "{lo}");
        assert!((hi - Vec3::new(100.0, 20.0, 53.0)).length() < 0.01, "{hi}");
    }

    #[test]
    fn light_moves_out_of_the_end_outside_and_into_the_end_inside_in_the_portals_own_color() {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let cellar = package
            .dungeons
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        let door = cellar.records.get_mut("portals", "door").unwrap();
        door.insert("pattern".into(), "ink-veins".into());
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let mut dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let ends = |dungeons: &BTreeMap<String, Dungeon>| {
            let mut both = here(&source, dungeons, "main", None);
            both.extend(here(&source, dungeons, "main", dungeons.values().next()));
            pass(&mut both, 2.0);
            both
        };
        let both = ends(&dungeons);
        assert_eq!((both[0].clock, both[1].clock), (2.0, -2.0));
        let usual = dungeons.values().next().unwrap().color();
        for end in &both {
            assert_eq!((end.pattern, end.color), (Pattern::InkVeins, usual));
        }
        let Way::Portal { color, .. } = &mut dungeons.values_mut().next().unwrap().ways[0];
        *color = Some(Color([1, 2, 3]));
        assert!(ends(&dungeons).iter().all(|p| p.color == Color([1, 2, 3])));
    }

    #[test]
    fn a_shut_portals_light_comes_nearly_to_a_stop_and_starts_again_as_it_opens() {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let mut portals = here(&source, &dungeons, "main", None);
        let second = |portals: &mut Vec<Portal>| {
            let from = portals[0].clock;
            for _ in 0..60 {
                pass(portals, 1.0 / 60.0);
            }
            portals[0].clock - from
        };
        assert!((second(&mut portals) - 1.0).abs() < 1e-9);
        let no = |dungeon: &str| ShutPortal {
            dungeon: dungeon.into(),
            portal: "door".into(),
            why: "It's full.".into(),
        };
        shut(&mut portals, &[no("another")]);
        assert_eq!(portals[0].shut, None, "another's door");
        shut(&mut portals, &[no(wanderdelve_source::testing::DUNGEON)]);
        assert_eq!(portals[0].shut.as_deref(), Some("It's full."));
        let easing = second(&mut portals);
        assert!((0.2..0.8).contains(&easing), "it eases: {easing}");
        second(&mut portals);
        assert!(second(&mut portals) < 0.1, "nearly still");
        assert!(shapes(&portals)[0].look.play[1] > 0.95, "and dim");
        shut(&mut portals, &[]);
        for _ in 0..3 {
            second(&mut portals);
        }
        assert!(second(&mut portals) > 0.99, "going again");
    }

    #[test]
    fn why_a_portal_wont_have_you_stands_under_its_name() {
        let dungeon = Dungeon {
            name: "The Cellar".into(),
            ..dungeon_of_one()
        };
        let way = &dungeon.ways[0];
        let end = End::new([0.0, 0.0, 0.0], 0.0);
        let mut portal = end_of(&dungeon, way, end, &dungeon.id, &dungeon.name, false);
        let camera = Camera {
            at: Vec3::new(0.0, 8.0, 30.0),
            heading: 180.0,
            tilt: 0.0,
            fov: 60.0,
            aspect: 1.5,
        };
        let view = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        // Each line it says, and how far down it is.
        let said = |portal: &Portal| {
            let mut out = egui::Context::default().run_ui(Default::default(), |ui| {
                let painter = ui.ctx().debug_painter();
                names(
                    &painter,
                    view,
                    std::slice::from_ref(portal),
                    [0.0, 0.0, 20.0],
                    &camera,
                );
            });
            out.textures_delta.clear();
            let texts = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos.y)),
                _ => None,
            });
            texts.collect::<BTreeMap<_, _>>()
        };
        assert_eq!(said(&portal).into_keys().collect::<Vec<_>>(), ["The Cellar"]);
        portal.shut = Some("It's full.".into());
        let lines = said(&portal);
        assert!(lines["It's full."] > lines["The Cellar"], "{lines:?}");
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
