use serde_json::json;

use super::*;
use crate::recipe_sources::tests::{point, trader, wolf, world};

fn row<'a>(s: &'a Skilling, id: &str) -> &'a SkillRow {
    s.rows.iter().find(|r| r.profession == id).unwrap()
}

/// The eases through a row, a run at a time, with the skill each starts at.
fn runs(r: &SkillRow) -> Vec<(i64, Ease)> {
    r.cells
        .chunk_by(|a, b| a.ease == b.ease)
        .map(|c| (c[0].skill, c[0].ease))
        .collect()
}

fn fixes<'a>(s: &'a Skilling, id: &str) -> &'a [String] {
    &s.problems.iter().find(|p| p.id == id).unwrap().fixes
}

#[test]
fn a_zone_calls_for_five_times_its_levels() {
    assert_eq!(skills_of([3, 6]), [15, 30]);
    assert_eq!(skills_of([0, 1]), [1, 5]);
    assert_eq!(skills_of([58, 60]), [290, 300]);
}

#[test]
fn an_empty_zone_says_what_to_add_for_each_profession() {
    let (_dir, e) = world(&[]);
    let s = e.skilling("vale").unwrap();
    assert_eq!((s.skills, s.rows.len()), ([20, 30], 4));
    assert!(
        s.rows
            .iter()
            .all(|r| runs(r) == [(20, Ease::Red)] && r.cells.len() == 11)
    );
    assert_eq!(s.problems[0].say, "it can't level from skill 20 to 30");
    assert_eq!(fixes(&s, "herbalism"), ["add Herbalism points that spawn Sage"]);
    assert_eq!(fixes(&s, "skinning"), ["add skinnable mobs, levels 1 to 12"]);
    assert_eq!(
        fixes(&s, "fishing"),
        ["add water with something to catch: the sea, a lake, a pond or a river"]
    );
    let brewing = fixes(&s, "brewing");
    assert!(
        brewing[0].starts_with("Brew: Sage: no points spawn Sage; Vial:"),
        "{brewing:?}"
    );
    assert!(e.skilling("nowhere").is_err());
}

#[test]
fn nodes_and_bodies_count_by_how_many_give_skill() {
    let mut land: Vec<_> = (0..12).map(point).collect();
    land.extend((0..5).map(|k| wolf(k, [5, 5])));
    // Outside the zone.
    land.push((
        "spawns",
        json!({"id": "far", "creature": "wolf", "at": [3000, null, 200], "levels": [5, 5]}),
    ));
    let (_dir, e) = world(&land);
    let s = e.skilling("vale").unwrap();
    assert_eq!(runs(row(&s, "herbalism")), [(20, Ease::Green)]);
    let skinning = row(&s, "skinning");
    assert_eq!(runs(skinning), [(20, Ease::Yellow)]);
    assert_eq!(
        (skinning.cells[0].by[0].from, skinning.cells[0].by[0].amount),
        (From::Bodies, 5.0)
    );
    assert!(skinning.cells[10].by[0].amount < 5.0, "some give none from 26");
    // Bodies of level 14 take 40.
    let (_dir, e) = world(&(0..12).map(|k| wolf(k, [14, 14])).collect::<Vec<_>>());
    assert_eq!(
        runs(row(&e.skilling("vale").unwrap(), "skinning")),
        [(20, Ease::Red)]
    );
}

#[test]
fn fishing_needs_water_something_bites_in() {
    let (_dir, e) = world(&[]);
    let wet = |kind: u8| {
        e.terrain().edit(|g| {
            let wet = u64::MAX;
            g.set_water(
                2,
                2,
                wanderdelve_source::grid::Water {
                    kind,
                    level: 170,
                    wet,
                },
            );
            Vec::new()
        });
        runs(row(&e.skilling("vale").unwrap(), "fishing"))
    };
    assert_eq!(wet(2), [(20, Ease::Red)], "trout aren't in lakes");
    assert_eq!(wet(5), [(20, Ease::Green)]);
}

#[test]
fn unsaved_records_count_and_recipes_say_what_comes_next() {
    let mut land = vec![trader(&["vial"])];
    land.extend((0..11).map(point));
    let (_dir, mut e) = world(&land);
    let s = e.skilling("vale").unwrap();
    let brewing = row(&s, "brewing");
    assert_eq!(runs(brewing), [(20, Ease::Yellow)], "the brew alone");
    // Not saved.
    let more = [300.0, 300.0];
    for k in 0..3 {
        e.add_gather_point("herbalism", [more[0] + f64::from(k) * 9.0, more[1]], &[])
            .unwrap();
    }
    let at = |s: &Skilling| row(s, "herbalism").cells[0].by[0].amount;
    assert_eq!((at(&s), at(&e.skilling("vale").unwrap())), (11.0, 14.0));
}

#[test]
fn recipes_that_count_but_give_too_little_say_so_and_whats_next() {
    let mut land = vec![trader(&["vial", "crate"])];
    land.extend((0..13).map(point));
    land.extend((0..4).map(|k| wolf(k, [1, 1])));
    let (_dir, e) = world(&land);
    let w = e.world_as_edited().unwrap();
    let (all, p) = (recipe_report(&w), &w.professions["brewing"]);
    let own: Vec<_> = all.iter().filter(|r| r.counts()).collect();
    assert_eq!(
        gap_advice("Brewing", p, 18, &own),
        [
            "Ale gives skill here only 85% of the time, and none from 40",
            "Brew, the next recipe, isn't learned till 20",
            "add a Brewing recipe learned at skill 1 to 18, or have Brew learned at 18 or under",
        ]
    );
    assert_eq!(
        gap_advice("Brewing", p, 70, &own),
        ["add a Brewing recipe learned at skill 50 to 70"]
    );
    let advice = recipe_advice("Brewing", p, 30, &all);
    assert!(
        advice.contains(&"Strong Tonic: nothing teaches it".to_string()),
        "{advice:?}"
    );
}

#[test]
fn an_ingredient_thats_rare_near_the_level_says_where_it_comes_from() {
    let mut land = vec![wolf(0, [30, 30])];
    let zone = json!({"id": "low", "name": "Low", "levels": [1, 2],
        "points": [[0, 2000], [100, 2000], [100, 2100], [0, 2100]]});
    land.push(("zones", zone));
    let (_dir, e) = world(&land);
    let s = e.skilling("low").unwrap();
    assert_eq!(
        fixes(&s, "brewing")[0],
        "Ale: nothing near level 1 gives Fang: it comes from Wolf's loot, level 30"
    );
}

#[test]
fn a_package_of_lands_alone_is_judged_by_what_its_own_lands_give() {
    let (dir, e) = world(&[trader(&["vial"])]);
    drop(e);
    std::fs::remove_file(dir.path().join("records/world/settings.json")).unwrap();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    assert!(e.world_as_edited().is_err(), "its packages aren't read yet");
    e.read_biomes(&[]).unwrap();
    let w = e.world_as_edited().unwrap();
    let left = |id: &str| w.left_out["brewing"].iter().any(|r| r.id == id);
    assert!(left("brew") && !left("spare"), "nothing gives sage");
    assert_eq!(e.skilling("vale").unwrap().rows.len(), 4);
}
