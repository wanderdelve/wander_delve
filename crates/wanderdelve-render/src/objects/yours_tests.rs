//! What only you see: shown and gone by tile, standing on the ground, and lights put out.

use std::sync::Arc;

use wanderdelve_ground::{ObjectPlacement, OnlyFor, Thing};
use wanderdelve_source::placements::Present;

use super::yours::{OUT, Yours};
use super::{Catalogue, WithObjects};
use crate::ground::tiles::{PlacedObject, TileSource};
use glam::Vec3;

const BALE: &str = "stock-objects:bfarm001";
const BRAZIER: &str = "stock-objects:bfort002";
const SIGN: &str = "stock-objects:bvill014";

/// A place in the tile beside the first.
const OVER: f64 = wanderdelve_ground::TILE_FT + 50.0;

/// A flat lawn with two braziers placed on it.
struct Braziers;

impl TileSource for Braziers {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{Biomes, CELL_CORNERS, TILE_CELLS};
        Some(wanderdelve_ground::DrawnTile {
            biomes: Biomes::stock(),
            heights: vec![0.0; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            kind: Vec::new(),
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        if (tx, tz) != (0, 0) {
            return Vec::new();
        }
        let brazier = |x: f64| PlacedObject {
            kind: BRAZIER.into(),
            at: [x, 0.0, 100.0],
            yaw: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            height: 9.2,
            looks: None,
            night: None,
            only_for: None,
        };
        vec![brazier(88.0), brazier(112.0)]
    }
}

fn source() -> (Arc<WithObjects>, Arc<Yours>) {
    let yours = Arc::new(Yours::on(Arc::new(crate::testworld::fixture_ground())));
    let source = WithObjects {
        inner: Arc::new(Braziers),
        catalogue: Arc::new(Catalogue::read(&crate::testworld::assets()).unwrap()),
        grounds: Default::default(),
        yours: Some(yours.clone()),
        caves_as: Default::default(),
    };
    (Arc::new(source), yours)
}

fn shown(kind: &str, x: f64, z: f64, y: Option<f64>) -> ObjectPlacement {
    ObjectPlacement {
        kind: kind.into(),
        x,
        z,
        scale: 1.0,
        absolute: y.is_some(),
        y: y.unwrap_or(0.0),
        ..Default::default()
    }
}

#[test]
fn what_you_see_is_drawn_in_its_tile_till_its_gone_and_heard_of_once() {
    let (source, yours) = source();
    assert!(source.objects_changed().is_empty());
    let sign = ObjectPlacement {
        yaw: 1.5,
        scale: 2.0,
        settings: Some(r##"{"colors": ["#aa2020"]}"##.into()),
        ..shown(SIGN, OVER, 100.0, Some(7.0))
    };
    let gone = shown("stock-objects:nothing", OVER + 1.0, 100.0, None);
    yours.set(
        vec![shown(BALE, 100.0, 90.0, Some(3.0)), sign.clone(), gone.clone()],
        vec![],
    );
    let (first, second) = ((0, 0), (1, 0));
    assert_eq!(source.objects_changed(), [first, second]);
    assert_eq!(source.lights_changed(), [first, second]);
    assert!(source.objects_changed().is_empty(), "heard once");
    let drawn = source.placed_objects(0, 0);
    assert_eq!(drawn.len(), 3, "with the two placed there");
    assert_eq!((&*drawn[2].kind, drawn[2].at), (BALE, [100.0, 3.0, 90.0]));
    let drawn = source.placed_objects(second.0, second.1);
    assert_eq!(drawn.len(), 1, "a kind there's none of isn't drawn");
    assert_eq!(
        (drawn[0].at, drawn[0].yaw, drawn[0].scale),
        ([OVER, 7.0, 100.0], 1.5, 2.0)
    );
    assert_eq!(drawn[0].looks.as_ref().unwrap().colors, ["#aa2020"]);

    yours.set(vec![sign, gone], vec![]);
    assert_eq!(source.objects_changed(), [first], "only where it went");
    assert_eq!(source.placed_objects(0, 0).len(), 2);
}

#[test]
fn one_without_a_height_stands_on_the_ground() {
    let ground = crate::testworld::fixture_ground();
    let (source, yours) = source();
    yours.set(vec![shown(BALE, 60.0, 60.0, None)], vec![]);
    let [_, y, _] = source.placed_objects(0, 0)[2].at;
    let under = ground.height_at(60.0, 60.0).unwrap().unwrap();
    assert!((y - under).abs() < 3.0, "{y} on {under}");
}

#[test]
fn an_object_thats_out_has_no_light_or_flames_till_its_lit() {
    let (source, yours) = source();
    yours.set(
        vec![],
        vec![(BRAZIER.into(), [88.0, 100.0]), (BALE.into(), [112.0, 100.0])],
    );
    assert_eq!(source.lights_changed(), [(0, 0)]);
    let kinds = || -> Vec<String> { source.placed_objects(0, 0).into_iter().map(|o| o.kind).collect() };
    assert_eq!(
        kinds(),
        [format!("{BRAZIER}{OUT}"), BRAZIER.into()],
        "only the one meant"
    );
    let lit = source.object_recipe(BRAZIER).unwrap();
    let out = source.object_recipe(&format!("{BRAZIER}{OUT}")).unwrap();
    assert!(lit.light.is_some() && out.light.is_none());
    let count = |r: &super::recipe::Recipe, kind: &str| r.pieces.iter().filter(|p| p.kind == kind).count();
    assert!(count(&lit, "flowingSurface") > 0 && count(&out, "flowingSurface") == 0);
    assert!(!out.pieces.is_empty(), "the brazier itself stays");
    yours.set(vec![], vec![]);
    assert_eq!(kinds(), [BRAZIER, BRAZIER]);
    assert_eq!(source.lights_changed(), [(0, 0)]);
}

/// The braziers, the second there only for those with the flag `lit`, and shading light as drawn.
struct OneForSome;

fn only_for_lit() -> Option<Arc<OnlyFor>> {
    let settings = serde_json::json!({"present": {"if": ["lit"]}});
    Some(Arc::new(OnlyFor {
        id: "brazier2".into(),
        present: Present::of(settings.as_object().unwrap()).unwrap().unwrap(),
    }))
}

impl TileSource for OneForSome {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Braziers.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        Braziers.ground_height(x, z)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let mut placed = Braziers.placed_objects(tx, tz);
        if let Some(second) = placed.get_mut(1) {
            second.only_for = only_for_lit();
        }
        placed
    }
    fn tile_things(&self, tx: i64, tz: i64) -> Vec<Thing> {
        let thing = |o: PlacedObject| Thing {
            kind: o.kind,
            only_for: o.only_for,
            ..Default::default()
        };
        self.placed_objects(tx, tz).into_iter().map(thing).collect()
    }
}

#[test]
fn a_placed_object_is_drawn_and_shades_only_while_its_there_for_you() {
    let yours = Arc::new(Yours::on(Arc::new(crate::testworld::fixture_ground())));
    let source = WithObjects {
        inner: Arc::new(OneForSome),
        catalogue: Default::default(),
        grounds: Default::default(),
        yours: Some(yours.clone()),
        caves_as: Default::default(),
    };
    let there = || (source.placed_objects(0, 0).len(), source.tile_things(0, 0).len());
    assert_eq!(there(), (1, 1));
    assert!(source.placed_objects(1, 0).is_empty());
    let flags = ["lit".to_string()].into();
    yours.set_flags(&flags);
    assert_eq!(source.objects_changed(), [(0, 0)], "only where there's one");
    assert_eq!(source.lights_changed(), [(0, 0)]);
    assert_eq!(there(), (2, 2));
    yours.set_flags(&flags);
    assert!(
        source.objects_changed().is_empty(),
        "the same flags change nothing"
    );
    yours.set_flags(&Default::default());
    assert_eq!((source.objects_changed(), there()), (vec![(0, 0)], (1, 1)));
}

#[test]
#[ignore = "needs a GPU"]
fn quest_objects_come_and_go_and_a_brazier_is_out_till_its_lit() {
    let gpu = crate::Gpu::headless().unwrap();
    let camera = crate::Camera {
        at: Vec3::new(100.0, 9.0, 72.0),
        heading: 0.0,
        tilt: -8.0,
        fov: 60.0,
        aspect: 1.5,
    };
    let (source, yours) = source();
    let mut renderer = crate::Renderer::new(&gpu);
    renderer.ground = Some(source);
    renderer.sky = crate::sky::Sky::at(&crate::day_night::sky_at(crate::day_night::MIDNIGHT));
    // The braziers flicker, so the pictures are of one moment.
    renderer.held_at = Some(0.0);
    let mut draw = |name: &str| {
        renderer.settle(&gpu, &camera);
        let picture = crate::Offscreen::new(&gpu, 600, 400);
        renderer.draw(&gpu, &camera, &picture.view(), (600, 400));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/yours-{name}.png")).unwrap();
        }
        (image, renderer.lights.lights)
    };
    let differ = |a: &image::RgbaImage, b: &image::RgbaImage, x: std::ops::Range<u32>| {
        a.enumerate_pixels()
            .filter(|(px, py, p)| {
                let q = b.get_pixel(*px, *py);
                x.contains(px) && (0..3).any(|k| p.0[k].abs_diff(q.0[k]) > 12)
            })
            .count()
    };
    let (bare, lights) = draw("bare");
    assert_eq!(lights, 2);
    let things = vec![
        shown(BALE, 100.0, 92.0, Some(0.0)),
        shown("stock-objects:bfarm014", 105.0, 94.0, Some(0.0)),
    ];
    yours.set(things, vec![(BRAZIER.into(), [88.0, 100.0])]);
    let (seen, lights) = draw("seen");
    assert_eq!(lights, 1, "the one that's out gives none");
    assert!(differ(&bare, &seen, 250..350) > 200, "the bale in the middle");
    assert!(
        differ(&bare, &seen, 0..250) > 1000,
        "the dark round the one that's out"
    );
    yours.set(vec![], vec![]);
    let (lit, lights) = draw("lit");
    assert_eq!(lights, 2, "lit again");
    assert_eq!(differ(&bare, &lit, 0..600), 0, "as it was");
}
