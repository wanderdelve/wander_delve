use serde_json::json;

use crate::cave_ops_tests::dig;
use crate::cave_pools::POOL;
use crate::cave_scatter_tests::dug;

#[test]
fn a_pool_floods_the_passage_from_its_spot_and_goes_with_its_network() {
    let (_dir, mut e) = dug(json!([]));
    let air = e
        .cave_ground()
        .unwrap()
        .cave_bake_of("den")
        .unwrap()
        .unwrap()
        .floors_at(900.0, 800.0);
    let floor = air[0].height;
    let level = floor + 7.0;
    let done = dig(
        &mut e,
        json!({"op":"cavePool","net":"den","at":[900, floor + 1.0, 800],"level":level,"flow":{"way":90,"speed":3}}),
    );
    let id = done["id"].as_str().unwrap().to_string();
    // The editor draws it: its cave has it, and its tile's ground is drawn again.
    let caves = e.terrain.caves();
    let den = caves.iter().find(|c| c.slug == "den").unwrap();
    assert!(!den.pools.at(900.0, 800.0).is_empty(), "the editor's cave has it");
    let tiles = e.terrain.take_changed_for(crate::terrain::Draws::Ground);
    assert!(tiles.contains(&(1, 1)), "{tiles:?}");
    assert!(done["floodsFt2"].as_u64().unwrap() > 100, "{done}");
    assert_eq!(done["liquid"], "water");
    let s = e.cave_ground().unwrap().at(900.0, 800.0).unwrap();
    assert!(!s.pools.is_empty(), "the ground has it");
    assert!(s.deep_for(floor), "7 ft of water is swum");

    // It's changed in place, and refused where it'd flood nothing.
    let lava = dig(
        &mut e,
        json!({"op":"cavePool","id":id,"liquid":"lava","flow":null}),
    );
    assert_eq!(lava["liquid"], "lava");
    let r = e.package.lands["main"].records.get(POOL, &id).unwrap().clone();
    assert!(r.get("flow").is_none() && r["level"] == json!(level));
    let low = e.cave_op(&json!({"op":"cavePool","id":id,"level":floor - 20.0}));
    assert!(low.unwrap_err().contains("under the floor"));
    let off = e.cave_op(&json!({"op":"cavePool","net":"den","at":[2000, 8, 2000],"level":12}));
    assert!(off.unwrap_err().contains("isn't over"));
    // Its light is set, and refused where it makes no sense.
    let dim = json!({"on": true, "reach": 0.5, "steady": true});
    dig(&mut e, json!({"op":"cavePool","id":id,"light":dim}));
    let r = e.package.lands["main"].records.get(POOL, &id).unwrap().clone();
    assert_eq!(r["light"], dim);
    let caves = e.terrain.caves();
    let w = caves[0].pools.at(900.0, 800.0)[0];
    assert!(
        w.light.steady && w.light.reach == 0.5 && w.light.strength == 1.0,
        "{w:?}"
    );
    for bad in [json!({"reach": 0}), json!({"bright": 2})] {
        let refused = e.cave_op(&json!({"op":"cavePool","id":id,"light":bad}));
        assert!(refused.unwrap_err().contains("light"));
    }

    // Renaming its network takes it along; removing the network removes it.
    dig(&mut e, json!({"op":"caveRename","net":"den","to":"lair"}));
    let r = e.package.lands["main"].records.get(POOL, &id).unwrap().clone();
    assert_eq!(r["net"], "lair");
    dig(&mut e, json!({"op":"cavePool","id":id,"remove":true}));
    assert!(e.package.lands["main"].records.get(POOL, &id).is_none());
}
