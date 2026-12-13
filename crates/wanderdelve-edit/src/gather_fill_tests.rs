use wanderdelve_world::professions::Node;

use crate::gather_fill::{
    FillZone, How, Random, Sample, Want, fill_zone, fits_themes, pick_kinds, short_advice, target_for,
    zone_bands,
};

fn spot(x: f64, z: f64, biome: &str) -> Sample {
    Sample {
        biome: vec![biome.to_string()],
        ..Sample::at(x, z)
    }
}

fn themes(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| t.to_string()).collect()
}

fn node(id: &str, level: i64, skill: i64, on: &[&str]) -> Node {
    Node {
        id: id.into(),
        level,
        skill,
        themes: themes(on),
        ..Node::default()
    }
}

#[test]
fn themes_fit_a_biome_by_name_or_a_kind_of_place_by_what_s_near() {
    let plains = spot(0.0, 0.0, "plains");
    assert!(fits_themes(&themes(&["plains", "forest"]), &plains));
    assert!(!fits_themes(&themes(&["swamp"]), &plains));
    assert!(fits_themes(
        &themes(&["riverbank"]),
        &Sample {
            running: 12.0,
            ..plains.clone()
        }
    ));
    let mut grave = plains.clone();
    grave.tags.insert("tomb".into());
    assert!(fits_themes(&themes(&["graveyard"]), &grave));
    assert!(!fits_themes(&themes(&["caves"]), &plains));
    assert!(fits_themes(&[], &plains));
    assert!(fits_themes(
        &themes(&["trunk"]),
        &Sample {
            trunk: 4.0,
            ..plains.clone()
        }
    ));
    assert!(!fits_themes(
        &themes(&["trunk"]),
        &Sample {
            trunk: 20.0,
            ..plains.clone()
        }
    ));
    assert!(fits_themes(
        &themes(&["hillfoot"]),
        &Sample {
            foot: true,
            ..plains.clone()
        }
    ));
    assert!(!fits_themes(&themes(&["hillfoot"]), &plains));
}

fn herbs() -> Vec<Node> {
    vec![
        node("chamomile", 1, 1, &["plains"]),
        node("comfrey", 20, 0, &["swamp"]),      // needs 100
        node("mandrake", 24, 0, &["graveyard"]), // 120
        node("valerian", 30, 0, &["swamp"]),     // 150
    ]
}

#[test]
fn a_band_takes_its_own_kinds_that_fit_or_fitting_ones_from_below_or_is_left_short() {
    let nodes = herbs();
    let plains_only = |n: &Node| {
        if n.themes.iter().any(|t| t == "plains") {
            10
        } else {
            0
        }
    };
    assert_eq!(zone_bands([1, 30]), [0, 1, 2, 3, 4, 5, 6]);
    let (kinds, bands) = pick_kinds(&nodes, [1, 30], &plains_only);
    // Chamomile gives skill up to 101, so it covers to band 4. Nothing fits from 125 on.
    use How::*;
    assert_eq!(
        bands.iter().map(|b| b.how).collect::<Vec<_>>(),
        [Fits, Nearby, Nearby, Nearby, Nearby, Short, Short]
    );
    assert_eq!(bands[5].skills, [125, 149]);
    assert_eq!(
        bands[5].wants.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
        ["comfrey", "mandrake"]
    );
    assert_eq!(bands[6].wants[0].id, "valerian");
    assert_eq!(
        kinds.iter().map(|k| k.id.as_str()).collect::<Vec<_>>(),
        ["chamomile"]
    );
    let (_, bands) = pick_kinds(&nodes, [30, 30], &plains_only);
    assert_eq!(
        bands[0].advice.as_deref(),
        Some("skill 150-174: nowhere in the zone suits valerian; add at least one place like swamp")
    );
    let cave = Want {
        id: "ironwort".into(),
        name: "Ironwort".into(),
        themes: themes(&["rocky", "riverbank", "graveyard", "caves"]),
    };
    assert_eq!(
        short_advice([100, 124], &[cave]),
        "skill 100-124: nowhere in the zone suits Ironwort; add at least one place like rocky, a riverbank or a graveyard, or place a point by hand in a cave"
    );
    let swampy = |n: &Node| {
        if n.themes.iter().any(|t| t == "swamp") {
            5
        } else {
            0
        }
    };
    let (kinds, bands) = pick_kinds(&nodes, [20, 30], &swampy);
    let said: Vec<String> = bands
        .iter()
        .map(|b| format!("{:?}:{}", b.how, b.kinds.join(",")))
        .collect();
    assert_eq!(said, ["Fits:comfrey", "Nearby:comfrey", "Fits:valerian"]);
    assert_eq!(kinds.len(), 2);
}

#[test]
fn a_fill_makes_four_points_a_node_each_listing_the_kinds_that_fit_and_keeps_hand_placed_ones() {
    let area = 4.0 * 512.0 * 512.0;
    let mut samples = Vec::new();
    for x in (0..1024).step_by(40) {
        for z in (0..1024).step_by(40) {
            let biome = if x < 120 { "swamp" } else { "plains" };
            samples.push(spot(f64::from(x), f64::from(z), biome));
        }
    }
    let nodes = vec![
        node("chamomile", 1, 1, &["plains"]),
        node("sage", 1, 1, &["swamp"]),
    ];
    assert_eq!(target_for("herbalism", area), 2);
    let fill = |kept: &[[f64; 2]], seed| {
        let f = FillZone {
            profession: "herbalism",
            nodes: &nodes,
            levels: [1, 4],
            area,
            samples: &samples,
            kept,
            spare: 0,
        };
        fill_zone(&f, &mut Random::new(seed))
    };
    let plan = fill(&[], 1);
    assert_eq!((plan.target, plan.points.len()), (2, 8));
    for p in &plan.points {
        assert_eq!(p.nodes, [if p.at[0] < 120.0 { "sage" } else { "chamomile" }]);
    }
    assert!(
        plan.points.iter().any(|p| p.nodes == ["sage"]),
        "the rare kind gets its place"
    );
    assert_eq!(fill(&[], 1), plan, "the same seed gives the same points");
    let plan = fill(&[[500.0, 500.0], [520.0, 500.0]], 3);
    assert_eq!(plan.points.len(), 6);
    assert!(
        plan.points
            .iter()
            .all(|p| (p.at[0] - 500.0).hypot(p.at[1] - 500.0) > 40.0)
    );
}
