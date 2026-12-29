use serde_json::json;

use crate::cave_ops_tests::dig;
use crate::cave_scatter_tests::dug;

#[test]
fn decals_are_laid_changed_and_taken_away_by_hand_where_they_are_on_the_land() {
    let (_dir, mut e) = dug(json!([]));
    let origin = e.package.lands["main"]
        .caves
        .get("den")
        .unwrap()
        .voxels
        .origin
        .map(f64::from);
    let laid = dig(
        &mut e,
        json!({"op":"caveDecal","net":"den","mark":"seams","at":[900.0, 9.0, 800.0]}),
    );
    assert_eq!(laid["id"], "h1");
    assert_eq!(laid["at"], json!([900.0, 9.0, 800.0]));
    let kept = &e.package.lands["main"].caves.get("den").unwrap().decals[0];
    assert!(kept.by_hand);
    assert_eq!(
        kept.at,
        [900.0 - origin[0], 9.0 - origin[1], 800.0 - origin[2]],
        "from its origin"
    );
    assert_eq!((kept.facing, kept.size), ([0.0, -1.0, 0.0], [6.0, 6.0]));
    // Turned onto a wall, it stands upright there.
    let set = dig(
        &mut e,
        json!({"op":"caveDecal","net":"den","id":"h1","facing":[1, 0, 0],"size":[3, 5],"mark":"runes"}),
    );
    assert_eq!(
        (set["up"].clone(), set["size"].clone(), set["mark"].clone()),
        (json!([0.0, 1.0, 0.0]), json!([3.0, 5.0]), json!("runes"))
    );
    assert_eq!(set["at"], laid["at"]);
    let two = dig(
        &mut e,
        json!({"op":"caveDecal","net":"den","mark":"moss","at":[905, 9, 800],"size":4}),
    );
    assert_eq!(two["id"], "h2");
    // The editor draws them where they are on the Land.
    let caves = e.terrain.caves();
    let drawn = &caves.iter().find(|c| c.slug == "den").unwrap().decals;
    assert!(drawn.iter().any(|d| d.id == "h1" && d.at == [900.0, 9.0, 800.0]));
    // Refused: no such mark, a missing spot, and removing one that isn't there.
    for bad in [
        json!({"op":"caveDecal","net":"den","mark":"graffiti","at":[900, 9, 800]}),
        json!({"op":"caveDecal","net":"den","mark":"seams"}),
        json!({"op":"caveDecal","net":"den","id":"h9","remove":true}),
        json!({"op":"caveDecal","net":"den","id":"h1","size":0}),
        json!({"op":"caveDecal","net":"den","id":"h1","colour":"red"}),
    ] {
        assert!(e.cave_op(&bad).is_err(), "{bad}");
    }
    assert_eq!(
        e.package.lands["main"].caves.get("den").unwrap().decals.len(),
        2,
        "a refused one changes nothing"
    );
    dig(
        &mut e,
        json!({"op":"caveDecal","net":"den","id":"h1","remove":true}),
    );
    let left = &e.package.lands["main"].caves.get("den").unwrap().decals;
    assert_eq!(left.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), vec!["h2"]);
    e.undo();
    assert_eq!(e.package.lands["main"].caves.get("den").unwrap().decals.len(), 2);
}
