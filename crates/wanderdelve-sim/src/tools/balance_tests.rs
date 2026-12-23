use wanderdelve_combat::sim_heals::SimHeal;

use super::super::testing::{file, run as run_tool, temp_dir, world};
use super::*;

fn balance(args: &[&str]) -> (Result<(), String>, String, String) {
    run_tool(run, args)
}

fn here(rel: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

fn last() -> String {
    temp_dir()
        .join("balance")
        .join("last.json")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn the_matrix_reports_and_diffs_against_the_last_run() {
    let (w, smoke, last) = (
        world().to_string_lossy().into_owned(),
        here("scenarios/smoke"),
        last(),
    );
    let args = [
        "--world",
        &w,
        // A cell of each kind is all the report and its diff need.
        "--levels",
        "1",
        "--gear",
        "uncommon+10",
        "--kinds",
        "solo,pull3,quest",
        "--runs",
        "1",
        "--last",
        &last,
    ];
    let (r, out, _) = balance(&args);
    r.expect("a matrix");
    for want in ["cells,", "solo", "uncommon+10", "new"] {
        assert!(out.contains(want), "no {want:?} in {out}");
    }
    assert!(Path::new(&last).exists(), "kept no last run");
    let mut again = args.to_vec();
    again.extend(["--scenarios", &smoke]);
    let (r, out, _) = balance(&again);
    r.expect("a second run");
    assert!(
        out.contains("same") && out.contains("scenario"),
        "second run = {out}"
    );
    for bad in [
        vec![],
        vec!["--world", "nope"],
        vec!["--world", &w, "--levels", "x"],
        vec![
            "--world", &w, "--levels", "1", "--kinds", "raid", "--runs", "1", "--last", &last,
        ],
    ] {
        assert!(balance(&bad).0.is_err(), "took {bad:?}");
    }
    assert_eq!(change(0.0, 5.0), "-");
    assert_eq!(change(10.0, 10.01), "same");
    assert_eq!(change(10.0, 12.0), "+20%");
}

#[test]
fn weights_cells_are_judged_on_their_spread() {
    let (w, last) = (world().to_string_lossy().into_owned(), last());
    let args = [
        "--world",
        &w,
        "--levels",
        "10",
        "--gear",
        "uncommon",
        "--kinds",
        "weights",
        "--weight-runs",
        "4",
        "--last",
        &last,
    ];
    let (r, out, _) = balance(&args);
    r.expect("weights");
    assert!(out.contains("weights") && out.contains("x worst"), "{out}");
    let (r, out, _) = balance(&args);
    r.expect("weights again");
    assert!(out.contains("spread same"), "second run = {out}");
}

fn weights_row(class: &str, top: &str) -> Row {
    Row {
        kind: "weights".into(),
        class: class.into(),
        level: 10,
        judged: true,
        top: top.into(),
        ..Row::default()
    }
}

#[test]
fn specs_may_not_all_share_their_best_stat() {
    let mut rows = vec![
        weights_row("a/x", "critRating"),
        weights_row("a/y", "critRating"),
        weights_row("b/x", "critRating"),
        weights_row("b/y", "hasteRating"),
        weights_row("c", "critRating"),
        weights_row("mine/d/x", "critRating"),
        weights_row("mine/e/x", "critRating"),
    ];
    same_tops(&mut rows);
    assert!(
        rows[0].missed.len() == 1 && rows[1].missed.len() == 1,
        "class a's specs share crit"
    );
    assert!(
        rows[2..].iter().all(|r| r.missed.is_empty()),
        "b differs, and c, mine/d and mine/e have one spec each"
    );
}

#[test]
fn tank_cells_are_judged_on_their_spikes() {
    let (w, last) = (world().to_string_lossy().into_owned(), last());
    let (r, out, _) = balance(&[
        "--world",
        &w,
        "--levels",
        "10",
        "--gear",
        "uncommon",
        "--kinds",
        "tank",
        "--tanks",
        "adventur/tough,adventur/mean",
        "--runs",
        "3",
        "--last",
        &last,
    ]);
    r.expect("tanks");
    assert!(out.contains("2 cells") && out.contains("worst 5 s"), "{out}");
    assert!(
        out.contains("adventur/tough") && !out.contains("adventur/kind"),
        "{out}"
    );
}

#[test]
fn tanks_must_take_their_worst_within_a_share_of_each_other() {
    let tank = |class: &str, level: i64, worst: f64| Row {
        kind: "tank".into(),
        class: class.into(),
        level,
        gear: "uncommon".into(),
        judged: true,
        worst_5s: worst,
        ..Row::default()
    };
    let mut rows = vec![
        tank("a/x", 10, 0.20),
        tank("b/x", 10, 0.22),
        tank("c/x", 10, 0.25),
        tank("d/x", 20, 0.40),
    ];
    tanks_apart(&mut rows);
    let missed: Vec<usize> = rows.iter().map(|r| r.missed.len()).collect();
    assert_eq!(missed, [0, 0, 1, 0]);
}

#[test]
fn heals_and_threat_cells() {
    let (w, last) = (world().to_string_lossy().into_owned(), last());
    let (r, out, _) = balance(&[
        "--world",
        &w,
        "--levels",
        "10",
        "--gear",
        "uncommon",
        "--kinds",
        "heals,threat",
        "--runs",
        "3",
        "--tanks",
        "adventur/tough",
        "--healers",
        "adventur/kind",
        "--heal-tank",
        "adventur/tough",
        "--dealers",
        "adventur/mean",
        "--last",
        &last,
    ]);
    r.expect("heals and threat");
    for want in ["heals", "refills in", "threat", "with adventur/mean: lead"] {
        assert!(out.contains(want), "no {want:?} in {out}");
    }
    for bad in [
        vec![
            "--world",
            &w,
            "--levels",
            "10",
            "--kinds",
            "heals",
            "--healers",
            "adventur/kind",
            "--heal-tank",
            "nope/x",
            "--last",
            &last,
        ],
        vec![
            "--world",
            &w,
            "--levels",
            "10",
            "--kinds",
            "threat",
            "--tanks",
            "adventur/tough",
            "--last",
            &last,
        ],
    ] {
        assert!(balance(&bad).0.is_err(), "took {bad:?}");
    }
}

#[test]
fn heals_are_sized_and_judged() {
    let heal = |name: &str, cast: f64, cost: f64, average: f64| SimHeal {
        name: name.into(),
        base_cast: cast,
        cast_time: cast,
        cost,
        average,
        ..SimHeal::default()
    };
    let got = SimHealing {
        resource: "mana".into(),
        kind: "mana".into(),
        max: 1000.0,
        regen: 20.0,
        heals: vec![
            heal("Big", 2.5, 100.0, 400.0),
            heal("Small", 1.5, 62.5, 200.0),
            heal("Bigger but quick", 1.5, 0.0, 100.0),
        ],
    };
    let mut h = sized(&got, 1000.0);
    // 1000 mana at 100 less 50 back a cast: 20 casts of 400, 8 tank healths, in 50 s.
    assert_eq!(
        (h.main.as_str(), h.main_share, h.quick.as_str()),
        ("Big", 0.4, "Small")
    );
    assert_eq!(
        (h.quick_share, h.quick_cost, h.bar, h.empty_in, h.refill),
        (0.5, 1.25, 8.0, 50.0, 50.0)
    );
    let missed = judge_heals(&h, 20);
    assert!(
        missed.len() == 2 && missed[0].contains("bar") && missed[1].contains("empty"),
        "{missed:?}"
    );
    assert_eq!(judge_heals(&Heals::default(), 10).len(), 1, "no main heal");
    h.mana = false;
    assert!(judge_heals(&h, 20).is_empty(), "a bar not of mana");
    let mut w = (*load_once(&world()).expect("the world")).clone();
    let knight = Class {
        id: "stock-gameplay:warrior".into(),
        ..Class::default()
    };
    w.classes.push(Arc::new(knight));
    for (both, want) in [
        (
            "stock-gameplay:warrior/guard",
            ("stock-gameplay:warrior", "guard"),
        ),
        ("adventur/mean", ("adventur", "mean")),
        ("stock-gameplay:warrior", ("stock-gameplay:warrior", "")),
        ("plain", ("plain", "")),
    ] {
        assert_eq!(
            class_and_spec(&w, both),
            (want.0.to_string(), want.1.to_string()),
            "{both}"
        );
    }
}

#[test]
fn each_bot_plays_its_specs_rotation() {
    let dir = temp_dir();
    std::fs::create_dir_all(dir.join("stock-gameplay/rotations")).expect("a folder");
    let warrior = r#"{"class": "stock-gameplay:warrior", "rotations": [
      {"name": "intended", "spec": "praesidium", "lists": {"main": [{"use": "strikekn"}]}},
      {"name": "other", "spec": "praesidium", "lists": {"main": [{"use": "smitekn"}]}}
    ]}"#;
    std::fs::write(dir.join("stock-gameplay/rotations/warrior.json"), warrior).expect("a file");
    let mut b = Book::new(&dir.to_string_lossy(), "intended");
    let mut s = Setup {
        class: "stock-gameplay:warrior".into(),
        specialization: "praesidium".into(),
        bot: serde_json::from_str(r#"{"rest_below": 0.6}"#).expect("a config"),
        group: vec![
            Member {
                class: "stock-gameplay:warrior".into(),
                specialization: "praesidium".into(),
                ..Member::default()
            },
            Member {
                class: "stock-gameplay:mage".into(),
                specialization: "slumber".into(),
                ..Member::default()
            },
        ],
        ..Setup::new(load_once(&world()).expect("the world"))
    };
    assert_eq!(b.give(&mut s, false).expect("rotations"), "intended");
    assert_eq!(s.bot["rotation"], "intended");
    assert_eq!(s.bot["rest_below"], 0.6);
    assert!(
        s.bot["rotations"]
            .as_str()
            .is_some_and(|p| p.ends_with("warrior.json"))
    );
    assert!(s.group[0].bot.contains_key("rotation") && s.group[1].bot.is_empty());
    let mut other = Setup {
        class: "stock-gameplay:mage".into(),
        specialization: "slumber".into(),
        ..Setup::new(load_once(&world()).expect("the world"))
    };
    assert_eq!(b.give(&mut other, false).expect("rotations"), "class order");
    assert!(other.bot.is_empty());
}

#[test]
fn fighting_alone_a_bot_plays_its_specs_solo_rotation_and_its_group_does_not() {
    let dir = temp_dir();
    std::fs::create_dir_all(dir.join("stock-gameplay/rotations")).expect("a folder");
    let warrior = r#"{"class": "stock-gameplay:warrior", "rotations": [
      {"name": "full", "spec": "praesidium", "for": "healing", "lists": {"main": [{"use": "strikekn"}]}},
      {"name": "alone", "spec": "praesidium", "for": "solo", "lists": {"main": [{"use": "smitekn"}]}}
    ]}"#;
    std::fs::write(dir.join("stock-gameplay/rotations/warrior.json"), warrior).expect("a file");
    let mut b = Book::new(&dir.to_string_lossy(), "full");
    let setup = || Setup {
        class: "stock-gameplay:warrior".into(),
        specialization: "praesidium".into(),
        group: vec![Member {
            class: "stock-gameplay:warrior".into(),
            specialization: "praesidium".into(),
            ..Member::default()
        }],
        ..Setup::new(load_once(&world()).expect("the world"))
    };
    let mut s = setup();
    assert_eq!(b.give(&mut s, true).expect("rotations"), "alone");
    assert_eq!(s.group[0].bot["rotation"], "full");
    let mut s = setup();
    assert_eq!(b.give(&mut s, false).expect("rotations"), "full");
}

#[test]
fn cleave_cells_set_the_pack_against_one_mob_at_a_time() {
    let w = world().to_string_lossy().into_owned();
    let rotations = file(
        "adventur.json",
        r#"{"class": "adventur", "rotations": [
          {"name": "full", "spec": "mean", "lists": {"main": [{"use": "jab00adv"}]}},
          {"name": "jab-on-3", "spec": "mean", "for": "cleave", "lists": {"main": [{"use": "jab00adv"}]}}
        ]}"#,
    );
    // The book looks for rotations/<class>.json under its folder.
    let dir = Path::new(&rotations).parent().expect("a folder").to_path_buf();
    std::fs::create_dir_all(dir.join("rotations")).expect("a folder");
    std::fs::rename(&rotations, dir.join("rotations/adventur.json")).expect("a move");
    let (d, last) = (dir.to_string_lossy().into_owned(), last());
    let (r, out, _) = balance(&[
        "--world",
        &w,
        "--levels",
        "10",
        "--gear",
        "uncommon",
        "--kinds",
        "cleave",
        "--runs",
        "2",
        "--rotations-dir",
        &d,
        "--last",
        &last,
    ]);
    r.expect("cleave");
    // Only mean has a cleave rotation, and jabbing one of three is no faster than one at a time.
    assert!(out.starts_with("1 cells, 1 off"), "{out}");
    assert!(
        out.contains("jab-on-3 on 3") && out.contains("not over single-target"),
        "{out}"
    );
}

#[test]
fn cleave_is_judged_on_how_much_faster_the_pack_falls() {
    for (gain, misses) in [
        (-0.02, "not over"),
        (0.0, "not over"),
        (0.05, ""),
        (0.10, "or more"),
        (0.3, "or more"),
    ] {
        let got = judge_cleave(&Cleaved {
            gain,
            ..Cleaved::default()
        });
        if misses.is_empty() {
            assert!(got.is_empty(), "gain {gain}: {got:?}");
        } else {
            assert!(got.len() == 1 && got[0].contains(misses), "gain {gain}: {got:?}");
        }
    }
    let c = Cleaved {
        single: "intended".into(),
        best: "wide".into(),
        single_dps: 100.0,
        best_dps: 105.0,
        gain: 0.05,
    };
    assert_eq!(
        c.to_string(),
        "wide on 3 +5.0% over intended apart (100 to 105 a second)"
    );
}
