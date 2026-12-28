use serde_json::{Value, json};
use wanderdelve_source::testing::{self, DUNGEON};

use crate::Editing;

/// The test dungeon, open, its three goblins replaced by one at `at` with `more` set, and reached by
/// its portal alone, or by a `stone` at [112, 108].
fn cellar(stone: bool, at: [f64; 3], more: Value) -> (tempfile::TempDir, Editing) {
    let mut package = testing::dungeon_world();
    let inside = &mut package.lands.get_mut(DUNGEON).unwrap().records;
    for n in 0..3 {
        inside.remove("spawns", &format!("goblin{n}"));
    }
    let mut goblin = json!({"id": "goblin", "creature": "stock-gameplay:goblin", "at": at, "levels": 2});
    let more = more.as_object().unwrap().clone();
    goblin.as_object_mut().unwrap().extend(more);
    let put = |v: Value| v.as_object().unwrap().clone();
    inside.insert("spawns", "goblin", put(goblin)).unwrap();
    if stone {
        inside.remove("portals", "door");
        let deep = json!({"id": "deep", "name": "deep", "at": [112, 10, 108], "links": ["town"]});
        inside.insert("linkstones", "deep", put(deep)).unwrap();
        let land = &mut package.lands.get_mut("main").unwrap().records;
        land.remove("portals", "door");
        let town = json!({"id": "town", "name": "town", "at": [40, 10, 40]});
        land.insert("linkstones", "town", put(town)).unwrap();
    }
    let (dir, path, _) = testing::set_with(&mut package);
    let mut e = Editing::open(&path, Some(DUNGEON)).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    (dir, e)
}

/// What's said of the mobs that could attack you as you arrive.
fn said(e: &mut Editing) -> Vec<String> {
    let found = e.arrivals_not_ready().unwrap();
    found.into_iter().map(|f| f.say).collect()
}

const BY_STONE: &str = "it could attack players as they come by Linkstone deep";
const BY_PORTAL: &str = "it could attack players as they come out of portal door";
/// In the far room, where the wall hides it from the portal.
const CORNER: [f64; 3] = [152.0, 10.0, 126.0];

#[test]
fn a_mob_in_sight_of_where_you_arrive_isnt_ready_and_one_behind_a_wall_is() {
    let still = || json!({"wander": 0});
    let (_dir, mut e) = cellar(true, [124.0, 10.0, 124.0], still());
    assert_eq!(said(&mut e), [BY_STONE]);
    let (_dir, mut e) = cellar(false, [124.0, 10.0, 104.0], still());
    assert_eq!(said(&mut e), [BY_PORTAL]);
    let (_dir, mut e) = cellar(false, CORNER, still());
    assert_eq!(said(&mut e), [""; 0]);
}

#[test]
fn one_that_wanders_or_patrols_into_sight_isnt_ready_either() {
    let (_dir, mut e) = cellar(false, CORNER, json!({}));
    assert_eq!(
        said(&mut e),
        [BY_PORTAL],
        "wandering as far as it does unless it says"
    );
    let patrol = json!({"wander": 0, "patrol": {"points": [[152, 126], [140, 112], [112, 112]]}});
    let (_dir, mut e) = cellar(false, CORNER, patrol);
    assert_eq!(said(&mut e), [BY_PORTAL]);
}

#[test]
fn mobs_that_leave_players_alone_are_fine_and_so_are_those_where_no_one_arrives() {
    let beside = [124.0, 10.0, 124.0];
    let (_dir, mut e) = cellar(true, beside, json!({"faction": "guards"}));
    assert_eq!(said(&mut e), [""; 0], "whom it attacks goes by standing");
    let (_dir, mut e) = cellar(true, beside, json!({}));
    e.disconnect_linkstone("deep", "town").unwrap();
    assert_eq!(said(&mut e), [""; 0]);
}

#[test]
fn a_lands_mobs_are_looked_at_where_its_portals_and_linkstones_bring_you_out() {
    let mut package = testing::dungeon_world();
    let land = &mut package.lands.get_mut("main").unwrap().records;
    let goblin = {
        let v = json!({"id": "goblin", "creature": "stock-gameplay:goblin", "at": [120, 10, 150],
            "levels": 2});
        v.as_object().unwrap().clone()
    };
    land.insert("spawns", "goblin", goblin).unwrap();
    let (_dir, path, _) = testing::set_with(&mut package);
    let mut e = Editing::open(&path, Some("main")).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    assert_eq!(said(&mut e), [BY_PORTAL]);
    e.package
        .lands
        .get_mut("main")
        .unwrap()
        .records
        .remove("spawns", "goblin");
    assert_eq!(said(&mut e), [""; 0]);
}
