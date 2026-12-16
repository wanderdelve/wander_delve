use super::cave_draft::{CaveDraft, Placed, shown_name};
use super::view::to_segment;

fn two() -> CaveDraft {
    let mut d = CaveDraft::default();
    for x in [500.0, 900.0] {
        let mut p = Placed::default();
        p.put([x, 400.0], 200.0);
        d.add(p, |id| id == "c1");
    }
    d
}

#[test]
fn caverns_keep_their_rock_over_them_and_ids_of_their_own() {
    let d = two();
    let ids: Vec<_> = d.caverns.iter().map(|p| p.cavern.id.as_str()).collect();
    assert_eq!(ids, ["c2", "c3"], "c1's a point's");
    // A dome's 40 ft tall, with 24 ft of rock over it.
    assert_eq!(d.caverns[0].cavern.at, [500.0, 136.0, 400.0]);
}

#[test]
fn two_places_are_joined_once_and_a_cavern_goes_with_its_passages() {
    let mut d = two();
    let id = d.join("c2", "c3").unwrap();
    assert_eq!(d.join("c3", "c2"), None);
    assert_eq!(d.join("c2", "c2"), None);
    assert_eq!(d.join("e1", "c3").is_some(), d.links.len() == 2);
    assert!(d.remove(&id) && !d.remove(&id));
    assert_eq!((d.caverns.len(), d.links.len()), (2, 1));
    assert!(d.remove("c3"));
    assert_eq!((d.caverns.len(), d.links.len()), (1, 0));
    d.clear();
    assert!(d.is_empty());
}

#[test]
fn a_cavern_too_near_the_ground_holds_the_draft_back() {
    let mut d = two();
    let made = (d.description(), 1, 1);
    d.check(1, |_, _| Some(200.0));
    assert!(d.says(&made).0.starts_with("Working out"));
    d.check(2, |x, _| Some(if x < 700.0 { 200.0 } else { 150.0 }));
    assert!(d.problem("c2").is_none() && d.problem("c3").is_some());
    let (says, ready) = d.says(&made);
    assert!(says.starts_with("Cavern c3 can't go there") && !ready, "{says}");
}

#[test]
fn names_and_lines() {
    assert_eq!(shown_name("hewnShaft"), "Hewn shaft");
    assert_eq!(shown_name("rib-vault"), "Rib vault");
    assert_eq!(to_segment([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), 3.0);
    assert_eq!(to_segment([13.0, 4.0], [0.0, 0.0], [10.0, 0.0]), 5.0);
}
