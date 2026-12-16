use glam::DVec3;

use super::clouds::*;
use super::recipe::Recipe;

fn recipe(motion: &str, turn: f64) -> Recipe {
    let text = format!(
        r##"{{"palette": [{{"color": "#ffffff", "param": true}}], "pieces": [{{"type": "cloud", "size": [8, 4, 6],
            "at": [0, 5, 0], "turn": [0, 0, {turn}], "puff": "ember", "count": 40, "cycle": 3, "motion": "{motion}",
            "sizes": [1, 2], "opacity": 0.4, "glow": 0.7}}]}}"##
    );
    Recipe::parse(text.as_bytes()).unwrap()
}

/// Where a puff is `life` of the way through its cycle, as the shader works it out.
fn place(p: &Path, life: f64) -> DVec3 {
    let (sin, cos) = ((p.turns * life + p.start) * std::f64::consts::TAU).sin_cos();
    p.from.lerp(p.to, life) + p.sway[0] * cos + p.sway[1] * sin
}

#[test]
fn every_motions_puffs_keep_to_their_box_and_start_one_by_one() {
    for motion in ["rise", "fall", "spread", "swirl", "wander"] {
        let r = recipe(motion, 0.0);
        let paths = puff_paths(&r.pieces[0]);
        assert_eq!(paths.len(), 40);
        assert_eq!(paths, puff_paths(&r.pieces[0]), "the same each time");
        assert!(paths.windows(2).all(|w| w[0].start < w[1].start));
        for p in &paths {
            for life in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let at = place(p, life).abs();
                assert!(at.cmple(DVec3::new(4.0, 2.0, 3.0) + 1e-9).all(), "{motion}: {at}");
            }
        }
    }
}

#[test]
fn puffs_rise_or_fall_through_the_whole_box_by_their_motion() {
    let way = |motion: &str| {
        let r = recipe(motion, 0.0);
        puff_paths(&r.pieces[0])
            .iter()
            .map(|p| p.to.y - p.from.y)
            .collect::<Vec<_>>()
    };
    assert!(way("rise").iter().all(|&y| y >= 3.0));
    assert!(way("fall").iter().all(|&y| y == -4.0));
    assert!(way("wander").iter().all(|&y| y == 0.0));
}

#[test]
fn a_puffs_path_is_the_old_clients() {
    // Its puffPaths for this piece gives this first.
    let p = puff_paths(&recipe("rise", 0.0).pieces[0])[0];
    let old = Path {
        from: DVec3::new(-0.9931234493851662, -2.0, -1.5363369938218965),
        to: DVec3::new(-0.6096146978437901, 1.4279668950475752, -1.1465088563505559),
        sway: [DVec3::X * 0.023531596781685947, DVec3::Z * 0.40893027236452323],
        turns: 1.0,
        start: 0.014990228889510035,
    };
    assert!(
        p.from.distance(old.from) < 1e-12 && p.to.distance(old.to) < 1e-12,
        "{p:?}"
    );
    assert!(p.sway[0].distance(old.sway[0]) < 1e-12 && p.sway[1].distance(old.sway[1]) < 1e-12);
    assert!((p.start - old.start).abs() < 1e-12 && p.turns == old.turns);
}

#[test]
fn a_clouds_motion_turns_with_its_piece_and_it_wears_its_palettes_colour() {
    // Rolled a quarter turn, what rose goes west.
    let sets = cloud_sets(&recipe("rise", 90.0), &["#ff0000".into()]);
    let (look, paths) = &sets[0];
    assert_eq!((look.puff, look.color), (Puff::Ember, DVec3::X));
    assert_eq!(
        (look.sizes, look.cycle, look.opacity, look.glow),
        ([1.0, 2.0], 3.0, 0.4, 0.7)
    );
    for p in paths {
        assert!(p.to.x - p.from.x <= -3.0 + 1e-9, "{p:?}");
        assert!((p.from.y - 5.0).abs() <= 4.0 + 1e-9);
    }
}

#[test]
fn a_puff_named_otherwise_is_a_soft_one() {
    assert_eq!(puff("soft"), Puff::Soft);
    assert_eq!(puff("wool"), Puff::Soft);
    assert_eq!(puff("bubble"), Puff::Bubble);
}
