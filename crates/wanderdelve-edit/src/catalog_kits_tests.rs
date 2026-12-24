use serde_json::{Value, json};

use crate::catalog_items_tests::catalog;

#[test]
fn a_kit_is_added_given_abilities_and_statuses_changed_and_taken_away() {
    let (_dir, mut c) = catalog();
    assert!(c.add_kit(" ").unwrap_err().contains("needs a name"));
    let kit = c.add_kit("Beasts").unwrap();
    assert_eq!(c.kits(), std::slice::from_ref(&kit));
    let bite = c.add_kit_part(&kit, "abilities").unwrap();
    let other = c.add_kit_part(&kit, "abilities").unwrap();
    assert_ne!(bite, other, "each gets an id of its own");
    let bleed = c.add_kit_part(&kit, "statuses").unwrap();
    assert!(c.add_kit_part(&kit, "units").unwrap_err().contains("no list"));

    let part = json!({"id": bite, "params": {"damage": {"name": "Damage", "default": 9, "min": 1,
        "max": 200, "at": ["effects.0.amount"]}}, "ability": {"name": "Bite", "range": "melee"}});
    c.put_kit_part(&kit, "abilities", &part).unwrap();
    let k = c.kit(&kit).unwrap();
    assert_eq!(k["abilities"][0], part);
    assert_eq!(k["statuses"][0]["id"], json!(bleed));
    assert!(
        c.put_kit_part(&kit, "abilities", &json!({"id": "gone"}))
            .unwrap_err()
            .contains("has no abilities gone")
    );

    c.remove_kit_part(&kit, "abilities", &other, false).unwrap();
    c.remove_kit_part(&kit, "statuses", &bleed, false).unwrap();
    let k = c.kit(&kit).unwrap();
    assert_eq!(k["abilities"].as_array().unwrap().len(), 1);
    assert_eq!(k["statuses"], json!([]));
    c.remove_kit(&kit, false).unwrap();
    assert!(c.kit(&kit).unwrap_err().contains("no kit"));
}

#[test]
fn what_a_creature_picks_stays_unless_taken_away_anyway_and_lends_its_look() {
    let (_dir, mut c) = catalog();
    let kit = c.add_kit("Beasts").unwrap();
    let bite = c.add_kit_part(&kit, "abilities").unwrap();
    let howl = c.add_creature_ability("Howl").unwrap();
    assert_eq!(c.creature_abilities(), std::slice::from_ref(&howl));
    let wolf = json!({"id": "wolf", "look": {"body": "wolf"},
        "abilities": [format!("{kit}/{bite}")], "onDeath": howl});
    let rat = json!({"id": "rat", "abilities": [{"id": format!("{kit}/{bite}"), "params": {}}]});
    for r in [&wolf, &rat] {
        let id = r["id"].as_str().unwrap();
        c.set_record("creatures", id, r.as_object().cloned()).unwrap();
    }
    assert_eq!(c.ability_pickers(&format!("{kit}/{bite}")), ["rat", "wolf"]);
    assert_eq!(c.ability_pickers(&howl), ["wolf"]);
    assert_eq!(c.picker_look(&howl), Some(json!({"body": "wolf"})));
    assert_eq!(c.picker_look("nobody/picks"), None);

    let refused = c.remove_kit_part(&kit, "abilities", &bite, false).unwrap_err();
    assert!(refused.contains("rat, wolf pick it"), "{refused}");
    assert!(
        c.remove_kit(&kit, false)
            .unwrap_err()
            .contains("pick its abilities")
    );
    assert!(
        c.remove_creature_ability(&howl, false)
            .unwrap_err()
            .contains("wolf pick it")
    );
    c.remove_kit(&kit, true).unwrap();
    c.remove_creature_ability(&howl, true).unwrap();
    assert!(c.kits().is_empty() && c.creature_abilities().is_empty());
}

#[test]
fn a_creature_ability_is_added_changed_and_taken_away() {
    let (_dir, mut c) = catalog();
    assert!(c.add_creature_ability("").unwrap_err().contains("needs a name"));
    let id = c.add_creature_ability("Tail Swipe").unwrap();
    assert_eq!(c.creature_ability(&id).unwrap()["name"], json!("Tail Swipe"));
    let changed = json!({"id": id, "name": "Swipe", "range": "melee"});
    c.put_creature_ability(&id, changed.as_object().unwrap().clone())
        .unwrap();
    assert_eq!(Value::Object(c.creature_ability(&id).unwrap()), changed);
    assert!(c.put_creature_ability("gone", Default::default()).is_err());
    c.remove_creature_ability(&id, false).unwrap();
    assert!(c.creature_ability(&id).unwrap_err().contains("no ability"));
}
