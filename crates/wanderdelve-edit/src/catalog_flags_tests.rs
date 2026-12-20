use serde_json::json;

use crate::catalog_items_tests::catalog;
use crate::testing::fields;

#[test]
fn flags_are_added_changed_and_taken_away() {
    let (_dir, mut c) = catalog();
    let id = c.add_flag("Mayor's cellar").unwrap();
    assert!(wanderdelve_world::flags::is_flag_id(&id), "{id}");
    assert!(c.add_flag("mayor's CELLAR").unwrap_err().contains("another flag"));
    assert!(c.add_flag(" ").unwrap_err().contains("needs a name"));
    assert!(
        c.add_flag(&"long ".repeat(20))
            .unwrap_err()
            .contains("makes no id")
    );
    let f = c
        .change_flag(
            &id,
            &fields(json!({"name": "The cellar", "notes": "Dorcas opens it"})),
        )
        .unwrap();
    assert_eq!(
        (&f["name"], &f["notes"]),
        (&json!("The cellar"), &json!("Dorcas opens it"))
    );
    assert_eq!(c.flag_names()[&id], "The cellar");
    let mut bad = |v| c.change_flag(&id, &fields(v)).unwrap_err();
    assert!(bad(json!({"colour": "red"})).contains("no field"));
    assert!(bad(json!({"notes": 3})).contains("is text"));
    assert!(bad(json!({"name": null})).contains("needs a name"));
    c.remove_flag(&id).unwrap();
    assert!(c.flag(&id).unwrap_err().contains("no flag"));
    assert!(c.remove_flag(&id).is_err());
}
