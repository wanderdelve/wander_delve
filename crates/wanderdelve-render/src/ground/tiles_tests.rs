use crate::ground::tiles::{Slots, within};

#[test]
fn the_tiles_within_sight_are_the_ones_any_of_whose_ground_is_that_near() {
    // In the middle of tile 0, 0: 256 ft from each edge.
    let near = within(256.0, 256.0, 200.0);
    assert_eq!(near, [(0, 0)]);
    let more = within(256.0, 256.0, 300.0);
    assert_eq!(more[0], (0, 0));
    assert_eq!(more.len(), 5, "{more:?}");
    // The corners are sqrt(2) * 256 off, about 362 ft.
    assert_eq!(within(256.0, 256.0, 370.0).len(), 9);
    // Play's sight takes in a few dozen.
    let play = within(100.0, 100.0, 1500.0);
    assert!((30..=60).contains(&play.len()), "{}", play.len());
}

#[test]
fn slots_let_go_of_tiles_out_of_sight_and_skip_ones_known_missing() {
    let mut slots = Slots::new(2);
    let wanted = [(0, 0), (1, 0), (2, 0)];
    assert_eq!(slots.update(&wanted), [(0, 0), (1, 0)]);
    assert_eq!(slots.take((0, 0)), Some(0));
    slots.missing((1, 0));
    assert_eq!(slots.update(&wanted), [(2, 0)]);
    assert_eq!(slots.take((2, 0)), Some(1));
    assert_eq!(slots.take((3, 0)), None);
    // Moving on lets (0, 0) go, and (1, 0) may be asked for again later.
    assert_eq!(slots.update(&[(2, 0), (5, 0)]), [(5, 0)]);
    assert_eq!(slots.kept().count(), 1);
    assert_eq!(slots.update(&[(1, 0)]), [(1, 0)]);
}

#[test]
fn a_placed_objects_height_is_its_kinds_which_its_scale_scales_once() {
    use crate::ground::tiles::TileSource;
    let ground = crate::testworld::fixture_ground();
    let things = ground.things_in_tile(0, 0).unwrap();
    let placed = TileSource::placed_objects(&ground, 0, 0);
    assert_eq!(placed.len(), things.len());
    assert!(things.iter().any(|t| t.scale != 1.0), "some scaled");
    for (p, t) in placed.iter().zip(&things) {
        assert!(
            (p.height * p.scale - t.height).abs() < 1e-9,
            "{}: {} x {} vs {}",
            t.kind,
            p.height,
            p.scale,
            t.height
        );
    }
}

#[test]
fn a_kept_tile_that_changed_is_read_again_into_its_own_slot() {
    let mut slots = Slots::new(2);
    let wanted = [(0, 0), (1, 0), (2, 0)];
    slots.update(&wanted);
    assert_eq!(slots.take((0, 0)), Some(0));
    assert_eq!(slots.take((1, 0)), Some(1));
    assert_eq!(slots.update(&wanted), Vec::<(i64, i64)>::new(), "no slot is free");

    slots.changed(&[(1, 0), (9, 9)]);
    assert_eq!(
        slots.update(&wanted),
        [(1, 0)],
        "read again though no slot is free"
    );
    assert_eq!(slots.place((1, 0)), Some(1));
    assert_eq!(slots.update(&wanted), Vec::<(i64, i64)>::new());
}

#[test]
fn a_tile_known_missing_that_changed_is_asked_for_and_one_kept_gone_lets_its_slot_go() {
    let mut slots = Slots::new(2);
    let wanted = [(0, 0), (1, 0)];
    slots.update(&wanted);
    assert_eq!(slots.take((0, 0)), Some(0));
    slots.missing((1, 0));
    assert_eq!(slots.update(&wanted), Vec::<(i64, i64)>::new());

    slots.changed(&[(0, 0), (1, 0)]);
    assert_eq!(slots.update(&wanted), [(0, 0), (1, 0)]);
    slots.missing((0, 0));
    assert_eq!(slots.kept().count(), 0);
    assert_eq!(slots.place((1, 0)), Some(0));
}
