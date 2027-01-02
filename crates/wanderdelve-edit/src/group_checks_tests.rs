use serde_json::{Map, Value, json};

use crate::Editing;
use crate::graph::SpaceChange;
use crate::groups::{GROUPS, GroupChange};
use crate::groups_tests::keep;
use crate::units::{KIND, Unit};

fn whys(found: Vec<crate::ready::Found>) -> Vec<(&'static str, String, String)> {
    found.into_iter().map(|f| (f.kind, f.id, f.why)).collect()
}

fn is(list: &[(&'static str, &str, &str)]) -> Vec<(&'static str, String, String)> {
    let own = |&(kind, id, why): &(&'static str, &str, &str)| (kind, id.to_string(), why.to_string());
    list.iter().map(own).collect()
}

fn encounters(e: &mut Editing, space: &str, n: u32) {
    let change = SpaceChange {
        encounters: Some(n),
        ..SpaceChange::default()
    };
    e.change_graph_space(space, &change).unwrap();
}

fn tagged(tags: &[&str]) -> GroupChange {
    GroupChange {
        tags: Some(tags.iter().map(|t| t.to_string()).collect()),
        ..GroupChange::default()
    }
}

/// Places creature `creature` in group `group`.
fn unit(e: &mut Editing, id: &str, creature: &str, group: &str) {
    placed(e, id, creature, "", Some(group));
}

/// Places creature `creature`, or NPC kind `npc`, in `group` if it's given.
fn placed(e: &mut Editing, id: &str, creature: &str, npc: &str, group: Option<&str>) {
    let mut settings = Map::new();
    if let Some(group) = group {
        settings.insert("group".into(), Value::from(group));
    }
    let u = Unit {
        id: id.into(),
        creature: creature.into(),
        npc: npc.into(),
        at: (0.0, Some(0.0), 0.0),
        yaw: 0.0,
        settings,
    };
    e.put_rows(KIND, &[u], &[]).unwrap();
}

#[test]
fn a_dungeon_with_no_groups_has_nothing_of_them_to_ready() {
    let (_dir, mut e) = keep();
    encounters(&mut e, "hall", 2);
    assert!(e.groups_not_ready().is_empty());
}

#[test]
fn each_space_holds_as_many_groups_as_its_encounters_and_patrols_dont_count() {
    let (_dir, mut e) = keep();
    encounters(&mut e, "chapel", 2);
    encounters(&mut e, "hall", 1);
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    let walk = GroupChange {
        path: Some(vec![[0.0, 0.0, 10.0]]),
        ..GroupChange::default()
    };
    e.add_group([42.0, 0.0, 0.0], &walk).unwrap();
    e.add_group([84.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    let found = e.groups_not_ready();
    let say: Vec<&str> = found.iter().map(|f| f.say.as_str()).collect();
    assert_eq!(
        whys(found.clone()),
        is(&[
            ("space", "barracks", "encounters"),
            ("space", "chapel", "encounters"),
            ("space", "hall", "encounters"),
        ])
    );
    assert_eq!(
        say,
        [
            "it's to hold 0 groups and its masses hold 1",
            "it's to hold 2 groups and its masses hold 1",
            "it's to hold 1 group and its masses hold 0",
        ]
    );
}

#[test]
fn groups_out_of_their_masses_or_with_unknown_tags_arent_ready() {
    let (_dir, mut e) = keep();
    e.add_group([0.0, 0.0, 100.0], &GroupChange::default()).unwrap();
    let walk = GroupChange {
        path: Some(vec![[0.0, 0.0, 100.0]]),
        ..GroupChange::default()
    };
    e.add_group([0.0, 0.0, 200.0], &walk).unwrap();
    let mut g = e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    g.masses = vec!["hall".into()];
    g.tags = vec!["pirates".into()];
    e.put_rows(GROUPS, &[g], &[]).unwrap();
    encounters(&mut e, "chapel", 1);
    encounters(&mut e, "tower", 0);
    let found = whys(e.groups_not_ready());
    assert!(found.contains(&("group", "group-1".into(), "massless".into())));
    assert!(found.contains(&("group", "tower-patrol-1".into(), "massless".into())));
    assert!(found.contains(&("group", "chapel-1".into(), "stale".into())));
    assert!(found.contains(&("group", "chapel-1".into(), "unknown-tag".into())));
    assert!(
        found.contains(&("space", "hall".into(), "encounters".into())),
        "counted where it keeps"
    );
    assert_eq!(found.len(), 6, "{found:?}");
}

#[test]
fn a_unit_naming_a_group_there_isnt_isnt_ready() {
    let (_dir, mut e) = keep();
    encounters(&mut e, "chapel", 1);
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    unit(&mut e, "w1", "wolf", "chapel-1");
    unit(&mut e, "w2", "wolf", "gone");
    let found = whys(e.not_ready().unwrap());
    let units: Vec<_> = found.into_iter().filter(|f| f.2 == "no-group").collect();
    assert_eq!(units, is(&[("unit", "w2", "no-group")]));
}

#[test]
fn once_a_unit_is_in_a_group_empty_groups_and_ungrouped_creatures_arent_ready() {
    let (_dir, mut e) = keep();
    encounters(&mut e, "chapel", 2);
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    e.add_group([5.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    placed(&mut e, "w1", "wolf", "", None);
    placed(&mut e, "n1", "", "guard", None);
    assert!(e.groups_not_ready().is_empty(), "units aren't started");
    unit(&mut e, "w2", "wolf", "chapel-1");
    assert_eq!(
        whys(e.groups_not_ready()),
        is(&[("unit", "w1", "ungrouped"), ("group", "chapel-2", "empty")])
    );
}

#[test]
fn creatures_their_groups_tags_leave_out_are_noted_unless_its_mixed() {
    let (_dir, mut e) = keep();
    e.add_group([0.0, 0.0, 0.0], &tagged(&["wolves", "melee", "swarm"]))
        .unwrap();
    e.add_group([5.0, 0.0, 0.0], &tagged(&["wolves", "mixed"]))
        .unwrap();
    e.add_group([84.0, 0.0, 0.0], &tagged(&["swarm"])).unwrap();
    unit(&mut e, "w1", "wolf", "chapel-1");
    unit(&mut e, "l1", "lich", "chapel-1");
    unit(&mut e, "l2", "lich", "chapel-2");
    unit(&mut e, "l3", "lich", "barracks-1");
    let noted = e.noted();
    assert_eq!(whys(noted.clone()), is(&[("unit", "l1", "off-tags")]));
    assert_eq!(
        noted[0].say,
        "its family \"skeletons\" isn't one of wolves; it isn't a melee"
    );
    assert!(e.groups_not_ready().iter().all(|f| f.kind != "unit"));
}

#[test]
fn check_ready_lists_the_noted_without_failing_for_them() {
    let (dir, mut e) = keep();
    encounters(&mut e, "chapel", 1);
    e.add_group([0.0, 0.0, 0.0], &tagged(&["wolves"])).unwrap();
    unit(&mut e, "l1", "lich", "chapel-1");
    e.save().unwrap();
    let f = dir.path().to_str().unwrap();
    let none = dir.path().join("none");
    let none = none.to_str().unwrap();
    let args = ["check", "ready", f, "--packages", none];
    let out = crate::cli_tests::delvedit(&args).unwrap();
    assert_eq!(out["noted"][0]["why"], json!("off-tags"));
}

#[test]
fn a_dungeons_not_ready_items_each_carry_their_stage_in_stage_order() {
    let (dir, mut e) = keep();
    e.read_biomes(&[dir.path().join("none")]).unwrap();
    e.add_group([0.0, 0.0, 100.0], &GroupChange::default()).unwrap();
    let found = e.not_ready().unwrap();
    let stages: Vec<&str> = found.iter().map(|f| f.stage).collect();
    let order = |s: &str| crate::ready::STAGES.iter().position(|t| *t == s).unwrap();
    assert!(
        stages.windows(2).all(|w| order(w[0]) <= order(w[1])),
        "{stages:?}"
    );
    for stage in ["masses", "groups"] {
        assert!(stages.contains(&stage), "{stages:?}");
    }
}

#[test]
fn in_a_dungeon_of_sizes_each_group_needs_units_and_its_boss_in_each() {
    let (_dir, mut e) = keep();
    let main = e.package.lands.get_mut("main").unwrap();
    let instanced = json!({"levels": [1, 1], "sizes": [1, 3]});
    main.settings.insert("instanced".into(), instanced);
    encounters(&mut e, "chapel", 2);
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    e.add_group([5.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    let sized = |e: &mut Editing, id: &str, group: &str, size: i64, boss: bool| {
        unit(e, id, "lich", group);
        let mut changes = Map::new();
        if size != 0 {
            changes.insert("size".into(), json!(size));
        }
        if boss {
            changes.insert("classification".into(), json!("boss"));
        }
        e.change_units(&[id.to_string()], &changes).unwrap();
    };
    // The first group has its boss only in the smallest size, and the second its units only in 3.
    sized(&mut e, "boss1", "chapel-1", 0, true);
    sized(&mut e, "guard3", "chapel-1", 3, false);
    sized(&mut e, "imp3", "chapel-2", 3, false);
    assert_eq!(
        whys(e.groups_not_ready()),
        is(&[
            ("group", "chapel-1", "bossless-size"),
            ("group", "chapel-2", "empty-size")
        ])
    );
    let says: Vec<String> = e.groups_not_ready().into_iter().map(|f| f.say).collect();
    assert_eq!(
        says,
        ["its boss has no unit in size 3", "no unit is in it in size 1"]
    );
    sized(&mut e, "boss3", "chapel-1", 3, true);
    sized(&mut e, "imp1", "chapel-2", 1, false);
    assert!(e.groups_not_ready().is_empty());

    sized(&mut e, "imp5", "chapel-2", 5, false);
    let groups = e.taken(GROUPS);
    assert_eq!(
        whys(e.units_in_no_group(&groups)),
        is(&[("unit", "imp5", "no-size")])
    );
}
