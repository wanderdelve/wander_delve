use super::*;
use crate::testing::{flat, hills, opened};

/// A flat Land with two zones, and their ids.
fn open() -> (tempfile::TempDir, Editing, [String; 2]) {
    let (dir, mut e) = opened(hills(), flat(1));
    let mut zone = |name: &str, x: f64| {
        let square = [[x, 0.0], [x + 900.0, 0.0], [x + 900.0, 900.0], [x, 900.0]];
        e.add_zone(name, &square).unwrap().zone.id
    };
    let zones = [zone("Vale", 0.0), zone("Moor", 1000.0)];
    (dir, e, zones)
}

#[test]
fn a_force_is_kept_with_its_zone_and_each_takes_the_next_colour() {
    let (dir, mut e, [vale, moor]) = open();
    let mut wolves = e.add_force(&vale, "Wolves").unwrap();
    assert_eq!(wolves.color, FORCE_COLORS[0]);
    assert_eq!(e.add_force(&vale, "Wolves").unwrap().color, FORCE_COLORS[1]);
    assert_eq!(e.add_force(&moor, "Fog").unwrap().color, FORCE_COLORS[0]);
    for n in 2..9 {
        let color = e.add_force(&vale, "More").unwrap().color;
        assert_eq!(color, FORCE_COLORS[n % 8], "the ninth starts over");
    }
    assert!(e.add_force("nowhere", "Lost").is_err());

    wolves.name = " The wolves ".into();
    wolves.notes = Some("Hungry.".into());
    wolves.loci = vec![[100.04, 200.0]];
    wolves.strokes = vec![vec![[100.0, 200.0], [300.0, 200.06]]];
    e.put_force(&wolves).unwrap();
    e.save().unwrap();
    let file = dir
        .path()
        .join(format!("lands/main/records/forces/{vale}/{}.json", wolves.id));
    let row: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert!(row.get("zone").is_none(), "its place says it: {row}");
    let mut e = Editing::open(dir.path(), None).unwrap();
    let back = e.force(&wolves.id).unwrap();
    assert_eq!(
        (back.zone.as_str(), back.name.as_str()),
        (vale.as_str(), "The wolves")
    );
    assert_eq!(
        (back.loci[0], back.strokes[0][1]),
        ([100.0, 200.0], [300.0, 200.1])
    );
    assert_eq!(e.forces(Some(&moor)).len(), 1);

    // Moved to another zone, it's there and not where it was.
    e.put_force(&Force {
        zone: moor.clone(),
        ..back
    })
    .unwrap();
    assert_eq!((e.forces(Some(&moor)).len(), e.forces(Some(&vale)).len()), (2, 8));
    e.remove_force(&wolves.id).unwrap();
    assert!(e.force(&wolves.id).is_err() && e.remove_force(&wolves.id).is_err());
    e.end_stroke();
    e.undo();
    assert_eq!(
        e.force(&wolves.id).unwrap().zone,
        vale,
        "one undo takes back the stroke"
    );
}

#[test]
fn one_that_isnt_whole_is_refused() {
    let (_dir, mut e, [vale, _]) = open();
    let force = e.add_force(&vale, "Wolves").unwrap();
    let mut bad = |change: &dyn Fn(&mut Force)| {
        let mut f = force.clone();
        change(&mut f);
        e.put_force(&f).unwrap_err()
    };
    assert!(bad(&|f| f.color = "teal".into()).contains("color"));
    assert!(bad(&|f| f.loci = vec![[0.0; 2]; 17]).contains("16"));
    assert!(bad(&|f| f.strokes = vec![vec![[0.0; 2]]]).contains("two points"));
    assert!(bad(&|f| f.zone = "nowhere".into()).contains("nowhere"));
}

#[test]
fn rubbing_out_cuts_strokes_in_two_and_takes_away_what_it_covers() {
    let (_dir, mut e, [vale, moor]) = open();
    let mut wolves = e.add_force(&vale, "Wolves").unwrap();
    wolves.strokes = vec![
        vec![[0.0, 100.0], [400.0, 100.0]],
        vec![[195.0, 100.0], [205.0, 100.0]],
        vec![[0.0, 500.0], [400.0, 500.0]],
    ];
    e.put_force(&wolves).unwrap();
    e.add_force(&moor, "Fog").unwrap();
    assert_eq!(
        e.erase_strokes([200.0, 100.0], 50.0, |_| true).unwrap(),
        [wolves.id.clone()]
    );
    assert_eq!(
        e.force(&wolves.id).unwrap().strokes,
        [
            [[0.0, 100.0], [150.0, 100.0]],
            [[250.0, 100.0], [400.0, 100.0]],
            [[0.0, 500.0], [400.0, 500.0]],
        ]
    );
    // Again in the same place, which its cuts are on the edge of.
    assert!(
        e.erase_strokes([200.0, 100.0], 50.0, |_| true)
            .unwrap()
            .is_empty()
    );
    assert_eq!(e.force(&wolves.id).unwrap().strokes.len(), 3);
    // Its end, its zone gone or not.
    e.remove_zones(std::slice::from_ref(&vale)).unwrap();
    e.erase_strokes([0.0, 500.0], 100.0, |_| true).unwrap();
    assert_eq!(e.force(&wolves.id).unwrap().strokes[2][0], [100.0, 500.0]);
    assert!(
        e.erase_strokes([900.0, 900.0], 10.0, |_| true)
            .unwrap()
            .is_empty()
    );
    assert!(e.erase_strokes([0.0, 0.0], 0.0, |_| true).is_err());
    let left = e.forces(None);
    assert!(e.erase_strokes([0.0, 0.0], 5000.0, |_| false).unwrap().is_empty());
    assert_eq!(e.forces(None), left, "none of those asked for");
}
