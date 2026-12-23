use std::sync::Arc;

use serde_json::json;
use wanderdelve_protocol::rails::{Character, Entry};
use wanderdelve_rules::items::{Item, Library};
use wanderdelve_saves::Saves;

use crate::matching::{Defined, Mailing, match_character, match_save};

fn mailing() -> Mailing {
    Mailing {
        from: "The Vale".into(),
        subject: "Kept for you".into(),
        body: "While the world changed.".into(),
        sent_at: "2027-01-01T00:00:00Z".into(),
        expires_at: "2027-01-31T00:00:00Z".into(),
    }
}

/// A character with one of each kind matching looks at.
fn ada() -> Character {
    serde_json::from_value(json!({
        "id": 7, "personaId": 3, "name": "Ada", "look": {}, "class": "knight", "level": 4,
        "quests": [{"quest": "wolves", "objectives": {"kill:wolf": 3}}, {"quest": "letters", "completed": true}],
        "flags": ["met-the-hermit", "rang-the-bell"],
        "professions": [{"id": "smithing", "skill": 40, "rank": "journeyman", "recipes": ["nails", "old-blade"]}],
        "standings": [{"faction": "vale", "points": 300}],
        "found": [{"secret": "object:north:cache", "zone": "vale"}],
        "achievements": [{"id": "first-steps", "count": 1, "earnedAt": "2026-01-01"}],
        "title": "first-steps"
    }))
    .unwrap()
}

/// Everything ada has.
fn all() -> Defined {
    let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    Defined {
        quests: set(&["wolves", "letters"]),
        flags: set(&["met-the-hermit", "rang-the-bell"]),
        professions: [("smithing".to_string(), set(&["nails", "old-blade"]))].into(),
        factions: set(&["vale"]),
        secrets: Some(set(&["object:north:cache"])),
        achievements: set(&["first-steps"]),
        items: Default::default(),
    }
}

/// Everything ada has but one of each kind.
fn less() -> Defined {
    let mut d = all();
    d.quests.remove("wolves");
    d.flags.remove("rang-the-bell");
    d.professions.get_mut("smithing").unwrap().remove("old-blade");
    d.factions.clear();
    d.secrets = Some(Default::default());
    d.achievements.clear();
    d
}

fn things(list: &[(String, String)]) -> Vec<String> {
    list.iter()
        .map(|(kind, thing)| format!("{kind} {thing}"))
        .collect()
}

#[test]
fn a_world_that_defines_everything_changes_nothing() {
    let mut c = ada();
    let out = match_character(&mut c, &[], &all());
    assert!(out.hide.is_empty() && out.unhide.is_empty() && out.matched.is_empty());
    assert_eq!(c, ada());
}

#[test]
fn what_the_world_lacks_is_taken_out_and_hidden() {
    let mut c = ada();
    let out = match_character(&mut c, &[], &less());
    let (hide, matched) = (out.hide, out.matched);
    assert_eq!(
        things(&matched.hidden),
        [
            "quest wolves",
            "flag rang-the-bell",
            "recipe old-blade",
            "standing vale",
            "secret object:north:cache",
            "achievement first-steps",
            "title first-steps"
        ]
    );
    assert_eq!(hide.len(), matched.hidden.len());
    assert_eq!(
        hide[0].2["objectives"]["kill:wolf"], 3,
        "a quest is kept with its progress"
    );
    assert_eq!(hide[2].2["profession"], "smithing");
    assert_eq!(c.quests.len(), 1);
    assert_eq!(c.flags, ["met-the-hermit"]);
    assert_eq!(c.professions[0].recipes, ["nails"]);
    assert!(c.standings.is_empty() && c.found.is_empty() && c.achievements.is_empty());
    assert_eq!(c.title, "");
}

#[test]
fn a_gone_profession_is_hidden_whole_with_its_recipes() {
    let mut c = ada();
    let mut d = all();
    d.professions.clear();
    let out = match_character(&mut c, &[], &d);
    let (hide, matched) = (out.hide, out.matched);
    assert_eq!(things(&matched.hidden), ["profession smithing"]);
    assert_eq!(hide[0].2["recipes"], json!(["nails", "old-blade"]));
    assert!(c.professions.is_empty());
}

#[test]
fn a_save_matched_against_a_world_that_lacks_things_gets_them_back_from_one_that_has_them() {
    let mut saves = Saves::in_memory().unwrap();
    saves.import_character(&ada()).unwrap();
    let as_it_was = saves.character(7).unwrap().unwrap();
    let matched = match_save(&mut saves, &less(), &mailing()).unwrap();
    assert_eq!(matched.len(), 1);
    assert_eq!((matched[0].character, matched[0].hidden.len()), (7, 7));
    assert_eq!(saves.hidden().unwrap().len(), 7);
    let c = saves.character(7).unwrap().unwrap();
    assert_eq!(
        (c.quests.len(), c.flags.len(), c.found.len(), c.achievements.len()),
        (1, 1, 0, 0)
    );
    assert_eq!(
        match_save(&mut saves, &less(), &mailing()).unwrap(),
        [],
        "matching again changes nothing"
    );

    let back = match_save(&mut saves, &all(), &mailing()).unwrap();
    assert_eq!(back[0].restored.len(), 7);
    assert!(back[0].hidden.is_empty());
    assert_eq!(saves.hidden().unwrap(), []);
    let mut c = saves.character(7).unwrap().unwrap();
    c.quests.sort_by(|a, b| a.quest.cmp(&b.quest));
    let mut was = as_it_was;
    was.quests.sort_by(|a, b| a.quest.cmp(&b.quest));
    c.flags.sort();
    was.flags.sort();
    assert_eq!(c, was);
}

#[test]
fn a_hidden_recipe_comes_back_only_to_its_profession() {
    let mut saves = Saves::in_memory().unwrap();
    saves.import_character(&ada()).unwrap();
    let mut d = all();
    d.professions.get_mut("smithing").unwrap().remove("old-blade");
    match_save(&mut saves, &d, &mailing()).unwrap();
    let mut c = saves.character(7).unwrap().unwrap();
    c.professions.clear();
    saves.import_character(&c).unwrap();
    assert_eq!(
        match_save(&mut saves, &all(), &mailing()).unwrap(),
        [],
        "with no smithing, it stays hidden"
    );
    assert_eq!(saves.hidden().unwrap().len(), 1);
}

#[test]
fn found_secrets_are_left_as_they_are_when_the_world_s_are_unknown() {
    let mut c = ada();
    let mut d = less();
    d.secrets = None;
    let matched = match_character(&mut c, &[], &d).matched;
    assert!(!things(&matched.hidden).contains(&"secret object:north:cache".to_string()));
    assert_eq!(c.found.len(), 1);
}

#[test]
fn a_world_defines_its_own_and_its_packages_things() {
    let mut world = wanderdelve_source::testing::fixture();
    let flag = serde_json::json!({"id": "cellar", "name": "The cellar"});
    world
        .records
        .insert("flags", "cellar", flag.as_object().unwrap().clone())
        .unwrap();
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut world);
    let world = wanderdelve_world::World::read_package(set, &world.manifest.slug).unwrap();
    let d = Defined::of(&world);
    assert!(d.flags.contains("cellar"));
    assert!(
        d.achievements.contains("stock/coin/10000"),
        "the stock package's own"
    );
    assert_eq!(d.secrets, None);
}

/// A library of these items.
fn library(ids: &[&str]) -> Arc<Library> {
    let mut l = Library::default();
    let items = ids.iter().map(|id| Item {
        id: id.to_string(),
        ..Item::default()
    });
    l.add_others(items.collect());
    Arc::new(l)
}

fn entry(item: &str) -> Entry {
    Entry {
        item: item.into(),
        count: 1,
        ..Entry::default()
    }
}

/// Bea, with a sword on, bread and a free slot in her backpack, and a sack with a gem and a
/// free slot.
fn bea() -> Character {
    serde_json::from_value(json!({
        "id": 8, "personaId": 4, "name": "Bea", "look": {},
        "equipment": {"mainHand": {"item": "kit:sword", "count": 1}},
        "backpack": [{"item": "kit:bread", "count": 3}, null],
        "bags": [{"item": {"item": "kit:sack", "count": 1}, "slots": [{"item": "kit:gem", "count": 1}, null]}, null]
    }))
    .unwrap()
}

fn with_items(ids: &[&str]) -> Defined {
    Defined {
        items: library(ids),
        ..all()
    }
}

const KIT: [&str; 4] = ["kit:sword", "kit:bread", "kit:sack", "kit:gem"];

#[test]
fn items_the_world_lacks_are_hidden_wherever_they_are() {
    let mut c = bea();
    let out = match_character(&mut c, &[], &with_items(&["kit:sack"]));
    assert_eq!(
        things(&out.matched.hidden),
        ["item kit:sword", "item kit:bread", "item kit:gem"]
    );
    assert_eq!(out.hide[1].2["count"], 3, "a stack is kept whole");
    assert!(c.equipment.is_empty());
    assert_eq!(c.backpack, [None, None]);
    assert_eq!(c.bags[0].as_ref().unwrap().slots, [None, None]);
}

#[test]
fn what_was_in_a_bag_that_s_gone_is_found_room_for() {
    let mut c = bea();
    let out = match_character(&mut c, &[], &with_items(&["kit:sword", "kit:bread", "kit:gem"]));
    assert_eq!(things(&out.matched.hidden), ["item kit:sack"]);
    assert_eq!(c.bags[0], None);
    assert_eq!(c.backpack[1], Some(entry("kit:gem")));
    assert!(out.mail.is_empty());
}

#[test]
fn an_item_back_in_the_world_goes_to_a_free_slot_or_the_mail() {
    let mut saves = Saves::in_memory().unwrap();
    saves.import_character(&bea()).unwrap();
    for item in ["kit:ring", "kit:cloak", "kit:boots"] {
        saves
            .hide(8, "item", item, &serde_json::to_value(entry(item)).unwrap())
            .unwrap();
    }
    let mut d = with_items(&KIT);
    d.items = library(&[&KIT[..], &["kit:ring", "kit:cloak", "kit:boots", "kit:axe"]].concat());
    let mut c = saves.character(8).unwrap().unwrap();
    c.backpack
        .resize(crate::matching::BACKPACK_SLOTS, Some(entry("kit:bread")));
    c.backpack[1] = None;
    c.backpack[2] = None;
    saves.import_character(&c).unwrap();
    saves
        .hide(
            8,
            "item",
            "kit:axe",
            &serde_json::to_value(entry("kit:axe")).unwrap(),
        )
        .unwrap();
    let matched = match_save(&mut saves, &d, &mailing()).unwrap();
    assert_eq!((matched[0].restored.len(), matched[0].mailed), (4, 1));
    let c = saves.character(8).unwrap().unwrap();
    assert_eq!(c.backpack[1], Some(entry("kit:ring")));
    assert_eq!(c.backpack[2], Some(entry("kit:cloak")));
    assert_eq!(c.bags[0].as_ref().unwrap().slots[1], Some(entry("kit:boots")));
    let letters = saves.letters().unwrap();
    assert_eq!(letters.len(), 1);
    let l = &letters[0];
    assert_eq!(
        (l.recipient, l.from_name.as_str(), l.items.clone()),
        (8, "The Vale", vec![entry("kit:axe")])
    );
    assert_eq!(l.key, format!("letter-{}", l.id));
    assert_eq!(saves.hidden().unwrap(), []);
}

#[test]
fn an_item_on_a_letter_the_world_lacks_is_hidden_for_its_recipient() {
    let mut saves = Saves::in_memory().unwrap();
    saves.import_character(&bea()).unwrap();
    let letter = wanderdelve_saves::KeptLetter {
        id: 1,
        key: "letter-1".into(),
        from_name: "Aldo".into(),
        recipient: 8,
        items: vec![entry("kit:bread"), entry("kit:old-map")],
        ..Default::default()
    };
    saves.save_letters(&[letter], None).unwrap();
    let matched = match_save(&mut saves, &with_items(&KIT), &mailing()).unwrap();
    assert_eq!(things(&matched[0].hidden), ["item kit:old-map"]);
    assert_eq!(saves.letters().unwrap()[0].items, [entry("kit:bread")]);
    assert_eq!(saves.hidden().unwrap()[0].character_id, 8);
}

#[test]
fn a_backpack_is_as_big_as_the_game_has_it() {
    assert_eq!(
        crate::matching::BACKPACK_SLOTS,
        wanderdelve_combat::bags::BACKPACK_SLOTS
    );
}

#[test]
fn rolled_gear_is_known_by_its_template() {
    let rolled: Entry = serde_json::from_value(json!({
        "rolled": {"template": "kit:blade", "itemLevel": 10, "quality": "uncommon"}
    }))
    .unwrap();
    let mut l = Library::default();
    l.add_other_templates(vec![wanderdelve_rules::items::Template {
        id: "kit:blade".into(),
        ..Default::default()
    }]);
    let d = Defined {
        items: Arc::new(l),
        ..all()
    };
    assert!(d.knows(&rolled));
    assert!(!all().knows(&rolled));
    let mut c = bea();
    c.backpack[1] = Some(rolled);
    let out = match_character(&mut c, &[], &all());
    assert!(things(&out.matched.hidden).contains(&"item kit:blade".to_string()));
}
