//! quests_schema_test.go's, factions_test.go's, dialogues_test.go's and itemkinds_test.go's tests
//! of reading quests, factions, dialogues and areas.

use std::path::Path;

use crate::World;
use crate::factions::{MAX_POINTS, MIN_POINTS, STANDINGS, clamp_points, standing_at};
use crate::quests::{QuestPlace, Quests};

fn read_world(files: &[(&str, &str)]) -> World {
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap();
        std::fs::write(path, body).unwrap();
    }
    World::open(dir.path()).unwrap()
}

const ONE: &str = r#"{"version":2,"continents":[{"key":"main"}],"origins":[{"origin":"stock/human","spawns":[{"continent":"main","at":[0,0]}]}]}"#;

const GOOD_QUESTS: &str = r##"{"version": 1, "quests": [{
	"id": "rats0001", "name": "Rats", "level": 3, "requiredLevel": 2, "classes": ["warr0001"],
	"giver": "p1x9z2aa", "turnIn": "north/p2b7c3dd", "after": ["intro001"], "next": "rats0002", "breadcrumbFor": "rats0003",
	"text": {"offer": "Help.", "summary": "Kill rats.", "waiting": "Well?", "done": "Thanks."},
	"given": [{"item": "lett0001"}],
	"objectives": [
		{"id": "kills", "kill": "rat00001", "count": 8, "area": "areak2m9"},
		{"id": "tails", "bring": "tail0001", "count": 5, "drops": [{"creature": "rat00001", "area": "areak2m9", "chance": 0.4}]},
		{"id": "chat", "talk": "p2b7c3dd"},
		{"id": "well", "reach": "aread3p7", "text": "Find the well", "mapAreas": ["aread3p7", "pool:a", [[0, 0], [10, 0], [5, 9]]]},
		{"id": "lit", "text": "Shrines lit", "act": [{"item": "torc0001", "pool": "shrines"}]},
		{"id": "known", "standing": "facttimb", "atLeast": "friendly"}
	],
	"requiresStanding": {"faction": "facttimb", "min": "neutral", "max": "revered"},
	"sourceItems": [{"item": "unts0001", "count": 20, "drops": [{"creature": "basl0001", "chance": 0.5}]}],
	"objectPools": [{"id": "shrines", "type": "built:shrine01", "show": 2, "spots": [
		{"at": [10, 20], "yaw": 1.2, "scale": 1},
		{"at": [30, 40], "y": 43, "yaw": 0, "scale": 1.1, "colors": ["#aa8844"]}
	]}],
	"rewards": {"xpScale": 1.5, "money": 90, "items": [{"item": "belt0001", "count": 2}], "choice": [{"item": "sword001"}], "reputation": [{"faction": "facttimb", "amount": 250, "upTo": "honored"}]}
}, {"id": "rats0002", "name": "More rats", "level": 4, "giver": "p1x9z2aa", "text": {"offer": "Go.", "summary": "Go."}}]}"##;

#[test]
fn a_whole_quest_reads_with_what_follows_from_it() {
    let w = read_world(&[
        ("world.json", ONE),
        ("places/continents/main/quests.json", GOOD_QUESTS),
    ]);
    let q = w.quests.get("rats0001").expect("rats");
    assert_eq!(
        (
            q.continent.as_str(),
            q.objectives.len(),
            q.object_pools[0].spots.len()
        ),
        ("main", 6, 2)
    );
    assert_eq!(q.objectives[0].key(), "kills:rat00001");
    assert_eq!(q.objectives[4].target(), "act");
    assert_eq!(q.rewards.money, Some(90));
    let need = q.requires_standing.as_ref().unwrap();
    assert!(need.holds(3) && need.holds(6) && !need.holds(2) && !need.holds(7));
    assert_eq!(w.quests.get("rats0002").unwrap().led_by, ["rats0001"]);
    let giver = QuestPlace {
        continent: "main".into(),
        id: "p1x9z2aa".into(),
        object: false,
    };
    let taker = QuestPlace {
        continent: "north".into(),
        id: "p2b7c3dd".into(),
        object: false,
    };
    assert_eq!(w.quests.at(&giver).count(), 2);
    assert_eq!(
        w.quests.at(&taker).map(|q| q.id.as_str()).collect::<Vec<_>>(),
        ["rats0001"]
    );
    assert!(w.quests.standing_quests && !w.quests.skill_quests);
}

#[test]
fn a_quest_takes_its_zone_name_from_the_layout() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "places/continents/main/layout.json",
            r#"{"version":2,"zones":[{"id":"west0001","name":"West","points":[[0,0],[9,0],[0,9]]}]}"#,
        ),
        (
            "places/continents/main/quests.json",
            r#"{"version":1,"quests":[{"id":"q1","name":"Q","giver":"n","zone":"west0001"},{"id":"q2","name":"R","giver":"n","zone":"gone0001"}]}"#,
        ),
    ]);
    let q1 = w.quests.get("q1").unwrap();
    assert_eq!((q1.zone.as_str(), q1.zone_name.as_str()), ("west0001", "West"));
    assert_eq!(w.quests.get("q2").unwrap().zone, "");
}

#[test]
fn quests_start_at_objects_and_items_and_end_at_objects() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "places/continents/main/quests.json",
            r#"{"version":1,"quests":[{"id":"q1","name":"Q","giverObject":"post0001"},{"id":"q2","name":"R","startItem":"note0001","turnInObject":"post0001"},{"id":"q3","name":"S","startItem":"note0001"},{"id":"q4","name":"T","giver":"n","giverObject":"post0001"}]}"#,
        ),
    ]);
    assert!(w.quests.get("q3").is_none() && w.quests.get("q4").is_none());
    let poster = QuestPlace {
        continent: "main".into(),
        id: "post0001".into(),
        object: true,
    };
    assert_eq!(w.quests.at(&poster).count(), 2);
    assert_eq!(w.quests.items_start["note0001"], ["q2"]);
}

#[test]
fn an_exclusive_group_knows_its_other_quests() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "places/continents/main/quests.json",
            r#"{"version":1,"quests":[{"id":"q1","name":"Q","giver":"n","exclusiveGroup":"g"},{"id":"q2","name":"R","giver":"m","exclusiveGroup":"g"},{"id":"q3","name":"S","giver":"n"}]}"#,
        ),
    ]);
    assert_eq!(w.quests.get("q1").unwrap().others, ["q2"]);
    assert!(w.quests.get("q3").unwrap().others.is_empty());
}

#[test]
fn quest_items_are_the_ones_quests_define() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "places/continents/main/quests.json",
            r#"{"version":1,"quests":[{"id":"q","name":"Q","giver":"n","startItem":"","given":[{"item":"parcel","count":1}],
            "sourceItems":[{"item":"shard","count":3}],
            "objectives":[{"bring":"idol","drops":[{"creature":"cultist","chance":0.5}]},{"bring":"cloth"}]},
            {"id":"l","name":"L","startItem":"letter","turnIn":"n"}]}"#,
        ),
    ]);
    let Quests { items, .. } = &w.quests;
    assert_eq!(
        items.iter().map(String::as_str).collect::<Vec<_>>(),
        ["idol", "letter", "parcel", "shard"],
        "cloth it only asks for keeps its own kind"
    );
}

#[test]
fn factions_read_from_their_file() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "factions.json",
            r#"[
			{"id":"facttimb","name":"Timberfolk","text":"Bear-folk of the deep wood.","group":"The Wilds","start":"unfriendly"},
			{"id":"factport","name":"Port Hollow","start":-500},
			{"id":"factnone","name":"Neutral by default"},
			{"id":"BAD","name":"Bad id"},
			{"id":"factbadd","name":"Bad start","start":"beloved"},
			{"id":"facttimb","name":"Taken id"}
		]"#,
        ),
    ]);
    let ids: Vec<&str> = w.factions.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["factnone", "factport", "facttimb"], "in order of id");
    let timb = w.faction("facttimb").unwrap();
    assert_eq!(
        (timb.name.as_str(), timb.group.as_str(), timb.start),
        ("Timberfolk", "The Wilds", -3000)
    );
    assert_eq!(
        (
            w.faction("factport").unwrap().start,
            w.faction("factnone").unwrap().start
        ),
        (-500, 0)
    );
    assert!(read_world(&[("world.json", ONE)]).factions.is_empty());
}

#[test]
fn standings_follow_from_points() {
    for (points, want) in [
        (-42000, "hated"),
        (-6001, "hated"),
        (-6000, "hostile"),
        (-1, "unfriendly"),
        (0, "neutral"),
        (2999, "neutral"),
        (3000, "friendly"),
        (9000, "honored"),
        (20999, "honored"),
        (21000, "revered"),
        (42000, "exalted"),
        (42999, "exalted"),
    ] {
        assert_eq!(STANDINGS[standing_at(points)].id, want, "{points} points");
    }
    assert_eq!(
        (clamp_points(50000), clamp_points(-50000)),
        (MAX_POINTS, MIN_POINTS)
    );
}

#[test]
fn dialogues_keep_openings_at_their_own_lines() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "dialogues/hols0001.json",
            r#"{"id":"hols0001","start":"hello",
		"openings":[{"line":"after","when":{"finished":["qend0001"],"notInLog":["qmid0001"]}},{"line":"gone","when":{"inLog":["qmid0001"]}}],
		"lines":{"hello":{"text":"Well met.","choices":[{"text":"Errand?","next":"hello","when":{"notFinished":["qmid0001"]}}]},"after":{"text":"Safe now."}}}"#,
        ),
        (
            "dialogues/bad00001.json",
            r#"{"id":"bad00001","start":"nowhere","lines":{}}"#,
        ),
    ]);
    let d = &w.dialogues["hols0001"];
    assert_eq!(d.openings.len(), 1);
    assert_eq!(
        (
            d.openings[0].line.as_str(),
            d.openings[0].when.not_in_log[0].as_str()
        ),
        ("after", "qmid0001")
    );
    assert_eq!(
        d.lines["hello"].choices[0].when.as_ref().unwrap().not_finished,
        ["qmid0001"]
    );
    assert!(!w.dialogues.contains_key("bad00001"));
}

#[test]
fn areas_read_from_regions_and_hold_what_they_cover() {
    let w = read_world(&[
        ("world.json", ONE),
        (
            "places/continents/main/regions.json",
            r#"{"areas":[{"id":"sq","points":[[0,0],[10,0],[10,10],[0,10]]},{"id":"line","points":[[0,0],[1,1]]}]}"#,
        ),
    ]);
    let sq = w.area("main", "sq").unwrap();
    assert!(sq.holds(5.0, 5.0) && !sq.holds(15.0, 5.0));
    assert!(w.area("main", "line").is_none());
}
