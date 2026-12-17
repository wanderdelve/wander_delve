//! What's built, standing on its lawn.
use super::{Kind, Preview, Value, json, walk::Walk};
use wanderdelve_edit::catalog::Catalog;
use wanderdelve_render::{Camera, Gpu, Offscreen, Renderer, ground::TileSource, sky::Sky};

/// A package among the stock ones, with a themed house in it, and the house.
fn house() -> (tempfile::TempDir, Catalog, Value) {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = wanderdelve_source::Manifest::new("workshop", "Workshop");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "stock-structures".into(),
        version: Some("0.1.0".parse().unwrap()),
        hash: None,
    });
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "stock-objects".into(),
        version: Some("0.3.0".parse().unwrap()),
        hash: None,
    });
    wanderdelve_source::Package::new(manifest)
        .write(dir.path())
        .unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    let stock = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages");
    c.read_among(&[stock]).unwrap();
    let looks = wanderdelve_ground::StructureLooks::of(c.set().unwrap(), c.slug());
    assert!(looks.themes.contains_key("stock-structures:timber"));
    let made = c
        .add_definition(Kind::Structure, "House", &Default::default())
        .unwrap();
    let id = made["id"].as_str().unwrap().to_owned();
    let mut plan = Value::Object(c.definition(Kind::Structure, &id).unwrap());
    plan["theme"] = json!("stock-structures:timber");
    plan["floors"][0]["lights"] = json!([
        {"kind": "brazier", "at": [5, -14], "up": 0},
        {"kind": "brazier", "at": [6, 6], "up": 0}]);
    (dir, c, plan)
}

fn built(c: &mut Catalog, plan: &Value, walking: bool) -> Preview {
    let mut p = Preview {
        zoom: 1.,
        angle: 0.45,
        elevation: 0.4,
        walking,
        ..Default::default()
    };
    p.build(c, Kind::Structure, plan).unwrap();
    p
}

#[test]
fn a_plan_stands_on_the_lawn_with_its_objects_and_all_of_it_in_view() {
    let (_dir, mut c, mut plan) = house();
    let chest = json!({"pieces": [{"type": "box", "at": [0, 0, 0], "size": [4, 3, 2], "color": 0}]});
    let chest = c
        .add_definition(Kind::Object, "Chest", chest.as_object().unwrap())
        .unwrap();
    let id = chest["id"].as_str().unwrap();
    plan["floors"][0]["objects"] = json!([{"type": id, "at": [-3, -9], "yaw": 0, "scale": 2}]);
    let p = built(&mut c, &plan, false);
    let lawn = &p.scene.as_ref().unwrap().lawn;
    assert_eq!(lawn.plate_structures(0, 0).len(), 1);
    assert!(lawn.plate_structures(1, 0).is_empty());
    let objects = lawn.placed_objects(-1, -1);
    assert_eq!((objects.len(), objects[0].at), (1, [-3., 0., -9.]));
    assert!(
        lawn.object_recipe(&format!("workshop:{id}")).is_some(),
        "though it's not saved"
    );
    assert!(lawn.tile(0, 0).is_some() && lawn.tile(9, 0).is_none());
    let camera = p.orbit();
    assert!(camera.at.y > 5., "it's seen from above: {:?}", camera.at);
    for corner in [[-10., 0., 0.], [10., 12., -20.], [-10., 12., -20.], [10., 0., 0.]] {
        let seen = camera.to_screen(glam::Vec3::from(corner)).unwrap();
        assert!(seen.abs().max_element() < 1., "{corner:?} at {seen:?}");
    }
}

#[test]
#[ignore = "needs a GPU; run by hand to look the previews over"]
fn pictures_of_a_plan_on_the_lawn() {
    let (_dir, mut c, plan) = house();
    let dir = crate::testing::pictures_dir();
    let gpu = Gpu::headless().unwrap();
    let picture = |p: &Preview, mut camera: Camera, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.sky = match p.night {
            true => Sky::at(&super::sky_at(super::MIDNIGHT)),
            false => Sky::day(),
        };
        renderer.ground = Some(p.scene.as_ref().unwrap().lawn.clone());
        camera.aspect = 1.5;
        renderer.settle(&gpu, &camera);
        let shot = Offscreen::new(&gpu, 720, 480);
        renderer.draw(&gpu, &camera, &shot.view(), (720, 480));
        shot.read(&gpu)
            .save(dir.join(format!("build-{name}.png")))
            .unwrap();
    };
    let mut p = built(&mut c, &plan, true);
    picture(&p, p.orbit(), "day");
    p.night = true;
    picture(&p, p.orbit(), "night");
    picture(&p, p.walk.as_ref().map(Walk::camera).unwrap(), "walk");

    // A fireplace set into a wall, and marks put on it.
    let mut plan = plan;
    plan["floors"][0]["lights"] = json!([]);
    plan["floors"][0]["walls"][0]["thickness"] = json!(0.5);
    plan["floors"][0]["objects"] = json!([
        {"type": "stock-objects:b1b2tcrz", "at": [6, -0.9], "yaw": std::f64::consts::PI, "scale": 1}]);
    plan["floors"][0]["walls"][0]["marks"] = json!([
        {"kind": "fresco", "side": "right", "along": 13.6, "up": 5.5, "width": 5, "height": 3},
        {"kind": "blood", "side": "right", "along": 1, "up": 2, "width": 4, "height": 4}]);
    let p = built(&mut c, &plan, false);
    let camera = Camera {
        at: glam::Vec3::new(3., 6., 18.),
        heading: 185.,
        tilt: -6.,
        ..p.orbit()
    };
    picture(&p, camera, "marks");
}
