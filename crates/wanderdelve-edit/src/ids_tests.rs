use std::collections::BTreeSet;

use serde_json::{Map, json};
use wanderdelve_ground::road_cells::WORN_SURFACES;
use wanderdelve_source::placements::Placement;

use crate::catalog_professions::free_id;
use crate::roads::RoadRoute;
use crate::testing::{open, square};

/// Placing, scattering and stamping the same things gives the same ids, so a Land's files stay as
/// they were.
#[test]
fn new_ids_are_the_same_each_time() {
    let mut taken = BTreeSet::new();
    let mut structure = || crate::building::new_id("cottage", [12.0, 0.5, -8.0], &mut taken);
    assert_eq!([structure(), structure()], ["7kb4ko3v", "um7zdjba"]);
    let post = Placement::new("bio:post", 10.0, 20.0);
    let mut object = || crate::placing::new_id(&post, &mut taken);
    assert_eq!([object(), object()], ["objm08fu", "objjgluq"]);
    let (_dir, mut e) = open();
    let mut worn = || e.add_worn(&square(12.0, 8.0, 10.0), WORN_SURFACES[0]).unwrap().id;
    let worn = [worn(), worn()];
    assert_eq!(worn, ["wornwds6", "wornyzfs"], "the second over the first");
    let route = RoadRoute {
        pins: vec![[40.0, 40.0], [200.0, 40.0]],
        kind: Some("trail".into()),
        ..RoadRoute::default()
    };
    assert_eq!(e.route_road(&route).unwrap().0.id, "road7lnx");
}

#[test]
fn an_id_from_a_name_is_its_words_numbered_once_its_taken() {
    let taken = [json!({"id": "fire-bolt"}), json!({"id": "fire-bolt-2"})];
    assert_eq!(free_id(&taken, "Fire  Bolt!"), "fire-bolt-3");
    assert_eq!(free_id(&taken, " ?"), "new");
    let (_dir, mut c) = crate::catalog_items_tests::catalog();
    for id in ["fire-bolt", "fire-bolt-2", "item"] {
        let name = if id == "item" { "?" } else { "Fire  Bolt!" };
        assert_eq!(c.add_item(name, &Map::new()).unwrap(), id);
    }
}
