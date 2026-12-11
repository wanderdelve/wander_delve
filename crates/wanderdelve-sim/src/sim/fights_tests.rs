use std::io::Cursor;
use std::sync::Mutex;

use super::super::tests::{boar, fixture};
use super::super::{Layout, once};
use super::*;

#[test]
fn a_fight_is_read_back_from_the_combat_log() {
    let log = Arc::new(Mutex::new(Vec::<u8>::new()));
    let mut s = boar();
    (s.level, s.distance) = (3, 20.0);
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 2,
        spacing: 6.0,
        packed: true,
        ..Layout::default()
    });
    s.combat_log = Some(log.clone());
    let r = once(&s, 1).expect("a run");
    assert!(r.won, "{r:?}");
    let text = log.lock().expect("the log").clone();
    let fights = read_fights(Cursor::new(text)).expect("fights");
    assert_eq!(fights.len(), 1, "{fights:?}");
    let f = &fights[0];
    assert_eq!(f.why, "killed");
    assert_eq!((f.players().len(), f.mobs().len()), (1, 2));
    let played = f.played_by(1, None);
    assert!(played.run.won && played.run.kills == 2, "{played:?}");
    assert!(
        (played.run.damage_dealt - r.damage_dealt).abs() < 1e-6,
        "{played:?}\n{r:?}"
    );
    assert!(
        (played.run.damage_taken - r.damage_taken).abs() < 1e-6,
        "{played:?}\n{r:?}"
    );
    assert!(played.run.health_lost > 0.0, "{played:?}");
    assert!(played.moving >= 0.0 && played.run.spent.get("energy").is_some_and(|e| *e > 0.0));

    // Simmed again from the log, it's the same setup.
    let again = f.setup_of(1, s.world.clone()).expect("a setup");
    assert_eq!(
        (again.class.as_str(), again.level, again.units.len()),
        ("adventur", 3, 2)
    );
    assert_eq!(again.units[0].creature, "stock-creatures:boar");
    assert!((5.0..=20.0).contains(&again.distance), "{}", again.distance);
    assert!(again.gear.as_ref().is_some_and(|g| !g.is_empty()));
    let r2 = once(&again, 1).expect("simmed again");
    assert!(r2.won, "{r2:?}");
    let (ttk, lost) = f.target(1);
    assert!(ttk > 0.0 && lost > 0.0);
    assert!(
        f.setup_of(9, s.world.clone()).is_err(),
        "simmed a player who wasn't there"
    );
    assert!(read_fights(Cursor::new("{")).is_err(), "read a broken log");
}

#[test]
fn percentiles() {
    let values = [1.0, 2.0, 3.0, 4.0];
    for (v, want) in [(0.0, 0.0), (5.0, 100.0), (2.0, 37.5), (2.5, 50.0)] {
        assert_eq!(percentile(&values, v), want, "{v}");
    }
    assert!(percentile(&[], 1.0).is_nan());
}

const BOAR_FIGHT: &str = r#"{
  "about": "three boars on a party of three, the last one twice as tough",
  "level": 10,
  "gear": "uncommon",
  "mobs": [
    {"creature": "stock-creatures:boar"},
    {"creature": "stock-creatures:boar", "damage": 1},
    {"creature": "stock-creatures:boar", "health": 2}
  ],
  "group": [
    {"role": "tank", "class": "adventur", "spec": "tough"},
    {"role": "healer", "class": "adventur", "spec": "kind"},
    {"role": "damage", "class": "adventur", "spec": "mean", "gear": "uncommon+10"}
  ]
}"#;

fn write_fight(body: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wanderdelve-fight-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("boars.json");
    std::fs::write(&path, body).expect("a file");
    path
}

#[test]
fn a_fight_is_a_pull_in_kill_order() {
    let f = read_fight(&write_fight(BOAR_FIGHT)).expect("a fight");
    let w = fixture();
    let s = f.setup(&w, None, 0).expect("a setup");
    assert_eq!(f.name, "boars");
    assert_eq!((s.role.as_str(), s.specialization.as_str()), ("tank", "tough"));
    assert_eq!((s.group.len(), s.targeting.as_str()), (2, "focus"));
    let g = s.group[1].typical.as_ref().expect("typical gear");
    assert_eq!((g.quality.as_str(), g.levels), ("uncommon", 10));
    // Only the tougher boar gets a creature of its own, and the world it's in isn't changed.
    let ids: Vec<&str> = s.units.iter().map(|u| u.creature.as_str()).collect();
    assert_eq!(
        ids,
        [
            "stock-creatures:boar",
            "stock-creatures:boar",
            "stock-creatures:boar~fight3"
        ]
    );
    let tough = s
        .world
        .creature("stock-creatures:boar~fight3")
        .expect("the tough boar");
    let plain = w.creature("stock-creatures:boar").expect("a boar").health;
    assert_eq!(tough.health, 2.0 * if plain == 0.0 { 1.0 } else { plain });
    assert!(w.creature("stock-creatures:boar~fight3").is_none());
    let r = once(&s, 2).expect("a run");
    assert!(r.won, "{r:?}");
    assert_eq!(r.kill_order.len(), 3);
    assert_eq!((r.kill_order[0], r.kill_order[2]), (0, 2));
}

fn classes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

#[test]
fn a_fight_can_be_fought_by_the_first_few_of_its_group() {
    let f = read_fight(&write_fight(BOAR_FIGHT)).expect("a fight");
    let s = f
        .setup(&fixture(), Some(rotations_in(&classes())), 2)
        .expect("a setup");
    assert_eq!(s.group.len(), 1);
    assert_eq!(s.group[0].role, "healer");
}

#[test]
fn a_fight_says_whats_wrong_with_it() {
    let six = r#"{"role": "tank", "class": "a"}"#;
    let cases = [
        (
            r#"{"mobs": [{"creature": "stock-creatures:boar"}], "group": [{"role": "tank", "class": "adventur"}]}"#.to_string(),
            "needs a level",
        ),
        (
            r#"{"level": 5, "mobs": [], "group": [{"role": "tank", "class": "adventur"}]}"#.to_string(),
            "needs mobs",
        ),
        (
            format!(r#"{{"level": 5, "mobs": [{{"creature": "stock-creatures:boar"}}], "group": [{}]}}"#, [six; 6].join(", ")),
            "1 to 5",
        ),
        (
            r#"{"level": 5, "mobs": [{"creature": "stock-creatures:boar"}], "group": [{"role": "dps", "class": "adventur"}]}"#.to_string(),
            "member 1",
        ),
        (
            r#"{"level": 5, "mobs": [{"creature": ""}], "group": [{"role": "tank", "class": "adventur"}]}"#.to_string(),
            "mob 1",
        ),
    ];
    for (body, want) in cases {
        let err = read_fight(&write_fight(&body)).expect_err(&body);
        assert!(err.contains(want), "{body}: {err}, want {want:?}");
    }
    let mut f = read_fight(&write_fight(
        r#"{"level": 5, "mobs": [{"creature": "stock/yeti"}], "group": [{"role": "tank", "class": "adventur"}]}"#,
    ))
    .expect("a fight");
    let err = f.setup(&fixture(), None, 0).err().expect("a missing creature");
    assert!(err.contains("no creature"), "{err}");
    (f.mobs[0].creature, f.gear) = ("stock-creatures:boar".into(), "rare+x".into());
    let err = f.setup(&fixture(), None, 0).err().expect("bad gear");
    assert!(err.contains("aren't a number"), "{err}");
}

#[test]
fn rotations_are_found_in_their_classes_files() {
    let mut find = rotations_in(&classes());
    let knight = find("stock-system:knight", "praesidium", "intended").expect("a read");
    assert!(knight.is_some_and(|p| p.ends_with("stock-system/rotations/knight.json")));
    assert_eq!(find("stock/nobody", "slumber", "intended").expect("a read"), None);
    assert_eq!(
        find("stock-system:knight", "praesidium", "nothing").expect("a read"),
        None
    );
}
