//! Fitting the overview's views to a dungeon's masses, and labelling them.

use image::{Rgba, RgbaImage};
use wanderdelve_render::Camera;
use wanderdelve_world::masses::Mass;

use super::{bounds, label_spots, labelled, overview, viewer};

fn mass(name: &str, at: [f64; 3], size: [f64; 2], height: f64) -> Mass {
    serde_json::from_value(
        serde_json::json!({"id": name, "name": name, "at": at, "size": size,
        "height": height}),
    )
    .unwrap()
}

fn castle() -> Vec<Mass> {
    vec![
        mass("Hall", [0.0, 0.0, 0.0], [100.0, 40.0], 20.0),
        mass("Tower", [200.0, 30.0, -100.0], [40.0, 40.0], 30.0),
    ]
}

#[test]
fn the_box_round_masses_runs_floors_to_ceilings() {
    assert_eq!(
        bounds(&castle()),
        Some([[-50.0, 0.0, -120.0], [220.0, 60.0, 20.0]])
    );
    assert_eq!(bounds(&[]), None);
}

#[test]
fn each_view_sees_every_mass_and_its_label() {
    let masses = castle();
    let views = overview(&masses, 16.0 / 9.0);
    let names: Vec<&str> = views.iter().map(|v| v.name.as_deref().unwrap()).collect();
    assert_eq!(
        names,
        [
            "from-the-north-west",
            "from-the-south-west",
            "from-the-south-east",
            "from-the-north-east",
            "from-above"
        ]
    );
    for view in &views {
        let mut reach = 0.0f32;
        let camera: Camera = view.camera(16.0 / 9.0, |_, _| 0.0);
        let spots = label_spots(&masses, &camera, (1280, 720));
        assert_eq!(spots.len(), 2, "{:?} sees both labels", view.name);
        for m in &masses {
            for [x, z] in m.outline() {
                let p = camera
                    .to_screen(glam::Vec3::new(x as f32, m.at[1] as f32, z as f32))
                    .unwrap();
                assert!(
                    p.x.abs() < 1.0 && p.y.abs() < 1.0,
                    "{:?} sees {}'s corners",
                    view.name,
                    m.name
                );
                reach = reach.max(p.x.abs().max(p.y.abs()));
            }
        }
        assert!(reach > 0.6, "{:?} is fitted close: {reach}", view.name);
    }
    assert!(overview(&[], 1.0).is_empty());
    let above = views[4].camera(16.0 / 9.0, |_, _| 0.0);
    let [west, north] = [
        glam::Vec3::new(-50.0, 0.0, 0.0),
        glam::Vec3::new(0.0, 0.0, -120.0),
    ];
    let (w, n) = (above.to_screen(west).unwrap(), above.to_screen(north).unwrap());
    let middle = above.to_screen(glam::Vec3::ZERO).unwrap();
    assert!(
        w.x < middle.x && n.y > middle.y,
        "from above, west is left and north is up"
    );
}

#[test]
fn a_label_is_drawn_over_a_dark_band() {
    let image = RgbaImage::from_pixel(200, 60, Rgba([100, 100, 100, 255]));
    let drawn = labelled(image, &[("Hall".into(), [100.0, 40.0])]);
    let band = drawn.get_pixel(88, 25).0;
    assert!(band[0] < 60, "dark beside its text: {band:?}");
    let lit = (85..115).any(|x| (26..40).any(|y| drawn.get_pixel(x, y).0[0] > 200));
    assert!(lit, "its text is light");
    assert_eq!(
        drawn.get_pixel(5, 5).0,
        [100, 100, 100, 255],
        "the rest is left as it was"
    );
}

#[test]
fn labels_that_would_overlap_are_moved_apart() {
    let image = RgbaImage::from_pixel(200, 100, Rgba([100, 100, 100, 255]));
    let one = labelled(image.clone(), &[("Study".into(), [100.0, 30.0])]);
    let two = labelled(
        image,
        &[("Study".into(), [100.0, 30.0]), ("Library".into(), [100.0, 32.0])],
    );
    let dark_rows = |i: &RgbaImage| (0..100).filter(|&y| i.get_pixel(100, y).0[0] < 60).count();
    assert!(
        dark_rows(&two) > dark_rows(&one) * 3 / 2,
        "the second is put below the first"
    );
}

#[test]
fn the_viewer_page_holds_every_mass_and_marking_and_nothing_to_download() {
    let mut masses = castle();
    masses[1].name = "Tower </script><b>".into();
    let mark: wanderdelve_world::masses::Mark =
        serde_json::from_value(serde_json::json!({"id": "hall-tower",
        "kind": "stairs", "from": {"mass": "Hall", "at": [40.0, 0.0, 0.0]},
        "to": {"mass": "Tower", "at": [190.0, 30.0, -100.0]}}))
        .unwrap();
    let page = viewer("The <Keep>", &masses, std::slice::from_ref(&mark), &[]);
    assert!(page.starts_with("<!DOCTYPE html>"));
    assert!(
        page.contains("<title>The &lt;Keep&gt;</title>"),
        "the title is escaped"
    );
    assert_eq!(
        page.matches("</script>").count(),
        1,
        "a name can't close the script"
    );
    assert!(!page.contains("__DATA__") && !page.contains("__TITLE__"));
    assert!(
        !page.contains("src=") && !page.contains("href="),
        "it downloads nothing"
    );
    let start = page.find("const DATA = ").unwrap() + "const DATA = ".len();
    let line = &page[start..page[start..].find(";\n").unwrap() + start];
    let data: serde_json::Value = serde_json::from_str(line).unwrap();
    assert_eq!(data["labels"].as_array().unwrap().len(), 2);
    assert_eq!(data["labels"][1]["name"], "Tower </script><b>");
    assert_eq!(
        data["faces"].as_array().unwrap().len(),
        12,
        "a floor, a ceiling and four walls each"
    );
    assert_eq!(data["lines"][0]["color"], "#f58029");
    assert_eq!(data["legend"].as_array().unwrap().len(), 5);
    let scene = super::scene(&masses, &[mark]);
    assert_eq!(scene.labels[0].at, [0.0, 20.0, 0.0], "over its ceiling's middle");
    assert!(
        scene.labels[0].info.iter().any(|l| l == "markings: stairs"),
        "{:?}",
        scene.labels[0].info
    );
    assert_eq!(
        [1234567.4, 999.0, -4000.0].map(crate::scene_page::thousands),
        ["1,234,567", "999", "-4,000"]
    );
}
