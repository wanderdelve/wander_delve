use std::time::{Duration, Instant};

use wanderdelve_render::ground::caves::CavesAs;

use super::CaveFloors;

/// Asks `floors` for the lips at `version` till they've been found, by a `find` giving none.
fn found(floors: &mut CaveFloors, version: u64) -> usize {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let shapes = floors.lips(version, || Box::new(|| Ok(Vec::new())));
        if !floors.finding() {
            return shapes.len();
        }
        assert!(Instant::now() < deadline, "never found");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn lips_are_found_only_where_the_floors_are_coloured() {
    let mut floors = CaveFloors::default();
    assert!(!floors.floors());
    let asked = std::cell::Cell::new(false);
    assert!(
        floors
            .lips(1, || {
                asked.set(true);
                Box::new(|| Ok(Vec::new()))
            })
            .is_empty()
    );
    assert!(!asked.get() && !floors.finding());
    floors.shown = CavesAs::Floors;
    assert!(floors.floors());
    assert!(floors.lips(1, || unreachable!()).is_empty());
}

#[test]
fn lips_are_found_again_when_the_caves_change() {
    let mut floors = CaveFloors {
        shown: CavesAs::Walkable,
        ..Default::default()
    };
    assert_eq!(found(&mut floors, 1), 0);
    // Found for version 1, they aren't found again for it.
    let again = floors.lips(1, || unreachable!());
    assert!(again.is_empty() && !floors.finding());
    // A new version finds them again.
    floors.lips(2, || Box::new(|| Err("the packages haven't been read".into())));
    let deadline = Instant::now() + Duration::from_secs(5);
    while floors.finding() {
        floors.lips(2, || unreachable!());
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(floors.failed.as_deref(), Some("the packages haven't been read"));
}
