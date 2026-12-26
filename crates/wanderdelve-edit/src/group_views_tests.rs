use serde_json::Map;

use crate::group_views::{add_groups, difficulty_hue};
use crate::groups::{Difficulty, Group};
use crate::scene_page::Scene;

fn group(path: Vec<[f64; 3]>) -> Group {
    Group {
        id: "hall-1".into(),
        name: "Hall 1".into(),
        named: false,
        masses: vec!["hall".into()],
        at: [0.0, 4.0, 0.0],
        radius: 10.0,
        difficulty: Difficulty::Deadly,
        tags: vec!["swarm".into()],
        path,
        note: Some("by the altar".into()),
        rest: Map::new(),
    }
}

#[test]
fn a_group_is_a_disc_as_wide_as_its_radius_labelled_with_what_it_is() {
    let mut scene = Scene::default();
    add_groups(&mut scene, &[group(Vec::new())], |id| id.to_uppercase());
    assert_eq!(scene.faces.len(), 1);
    let disc = &scene.faces[0];
    assert!(
        disc.pts
            .iter()
            .all(|p| ((p[0].hypot(p[2])) - 10.0).abs() < 1e-9 && p[1] > 4.0)
    );
    assert!(
        disc.fill.as_deref().unwrap().starts_with("hsla(0,"),
        "deadly is red"
    );
    let label = &scene.labels[0];
    assert_eq!((label.name.as_str(), label.note.as_str()), ("Hall 1", "deadly"));
    assert!(label.hover, "named only while it's pointed at");
    assert_eq!(
        label.info,
        [
            "deadly, aggro radius 10 ft",
            "in HALL",
            "tags: swarm",
            "by the altar"
        ]
    );
    assert_eq!(scene.legend.len(), 4);
    assert!(scene.lines.is_empty());
}

#[test]
fn a_patrol_is_its_path_with_a_faint_band_along_it() {
    let mut scene = Scene::default();
    add_groups(&mut scene, &[group(vec![[40.0, 4.0, 0.0]])], |id| id.into());
    assert_eq!(scene.faces.len(), 3, "a disc at each end and a band between");
    let band = &scene.faces[2];
    let zs: Vec<f64> = band.pts.iter().map(|p| p[2]).collect();
    assert_eq!(zs, [10.0, 10.0, -10.0, -10.0]);
    assert!(band.edge.is_none() && band.fill.as_deref().unwrap().ends_with("0.07)"));
    assert_eq!(scene.lines.len(), 1);
    assert_eq!(scene.labels[0].note, "patrol, deadly");
}

#[test]
fn no_groups_add_nothing_and_each_difficulty_has_its_own_colour() {
    let mut scene = Scene::default();
    add_groups(&mut scene, &[], |id| id.into());
    assert!(scene.legend.is_empty() && scene.faces.is_empty());
    let hues: Vec<f64> = Difficulty::ALL.into_iter().map(difficulty_hue).collect();
    assert!(hues.windows(2).all(|w| w[0] > w[1]));
}
