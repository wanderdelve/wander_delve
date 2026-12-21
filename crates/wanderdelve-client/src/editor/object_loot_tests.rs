use serde_json::json;
use wanderdelve_edit::finds::secret_problems;

use super::object_loot::{Item, Loot, secret_of, secret_settings};

#[test]
fn loot_reads_what_a_file_keeps_and_writes_only_what_isnt_the_default() {
    assert!(Loot::of(None).is_none());
    assert_eq!(
        Loot::new().value(),
        Some(json!({"table": "stock-gameplay:crate"}))
    );
    let file = json!({"table": "stock/chest", "level": 5, "refill": 7200,
        "items": [{"item": "bread", "chance": 0.5, "count": [1, 3]}, {"item": "key"}]});
    let loot = Loot::of(Some(&file)).unwrap();
    assert_eq!(
        (loot.level.as_str(), loot.hours.as_str(), loot.once),
        ("5", "2", false)
    );
    assert_eq!(
        loot.items[0],
        Item {
            item: "bread".into(),
            chance: "0.5".into(),
            least: "1".into(),
            most: "3".into()
        }
    );
    assert_eq!(loot.value(), Some(file), "the same back");
    let mut typed = Loot::new();
    typed.table.clear();
    typed.hours = "4".into();
    assert_eq!(typed.value(), Some(json!({})), "the default refill left out");
    typed.once = true;
    assert_eq!(typed.value(), Some(json!({"refill": "never"})));
    let own = json!({"table": {"bands": []}});
    assert_eq!(
        Loot::of(Some(&own)).unwrap().value(),
        Some(own),
        "a table of its own kept"
    );
}

#[test]
fn loot_typed_wrong_isnt_kept_till_its_put_right() {
    let mut loot = Loot::new();
    loot.level = "0".into();
    loot.hours = "soon".into();
    loot.items.push(Item {
        item: "".into(),
        chance: "2".into(),
        least: "3".into(),
        most: "1".into(),
    });
    assert_eq!(loot.problems().len(), 5, "{:?}", loot.problems());
    assert!(loot.value().is_none());
}

#[test]
fn a_secrets_loot_keeps_a_secrets_rules() {
    let file = json!({"table": "stock/chest", "level": 5, "items": [{"item": "ring", "chance": 0.5, "count": [2, 4]}]});
    let loot = Loot::of(Some(&file)).unwrap();
    let s = secret_settings(Some(false), Some(&loot));
    assert_eq!(s["secret"], "uncounted");
    assert_eq!(
        s["loot"],
        json!({"refill": "never", "items": [{"item": "ring", "count": [2, 2]}]})
    );
    assert_eq!(secret_of(Some(&s)), Some(false));
    assert!(secret_problems(&s).is_empty());
    assert!(secret_settings(None, Some(&loot))["secret"].is_null());
    let bad = json!({"secret": true, "loot": file});
    assert_eq!(secret_problems(bad.as_object().unwrap()).len(), 4);
    for empty in [
        json!({"secret": true}),
        json!({"secret": true, "text": " ", "loot": {"refill": "never"}}),
    ] {
        assert_eq!(
            secret_problems(empty.as_object().unwrap()),
            ["a secret needs loot, text to read or both"]
        );
    }
}
