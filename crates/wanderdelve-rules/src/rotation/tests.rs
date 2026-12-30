use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

// expr_test.go

/// Answers names from a map, and calls as "name(arg)" keys.
struct MapEnv(BTreeMap<String, f64>);

fn map_env(list: &[(&str, f64)]) -> MapEnv {
    MapEnv(list.iter().map(|&(k, v)| (k.to_string(), v)).collect())
}

impl Env for MapEnv {
    fn value(&self, n: &str) -> Result<f64> {
        match self.0.get(n) {
            Some(&v) => Ok(v),
            None => bail!("no {n}"),
        }
    }

    fn call(&self, n: &str, args: &[Arg]) -> Result<f64> {
        let parts: Vec<String> = args
            .iter()
            .map(|a| {
                if a.word.is_empty() {
                    a.number.to_string()
                } else {
                    a.word.clone()
                }
            })
            .collect();
        self.value(&format!("{n}({})", parts.join(",")))
    }
}

#[test]
fn conditions_read_and_evaluate() {
    let env = map_env(&[
        ("momentum", 3.0),
        ("momentum.deficit", 2.0),
        ("time", 5.0),
        ("target.has(judged)", 0.0),
        ("target.remains(rend)", 1.5),
        ("enemies(8)", 3.0),
        ("ready(fury)", 1.0),
    ]);
    let cases = [
        ("momentum >= 3", 1.0),
        ("momentum >= 3 && !target.has(judged)", 1.0),
        ("momentum > 3 || target.remains(rend) < 2", 1.0),
        ("(momentum.deficit < 2 || ready(fury)) && time > 2", 1.0),
        ("momentum * 2 - 1", 5.0),
        ("-momentum + 4", 1.0),
        ("enemies(8) >= 3 && !ready(fury)", 0.0),
        ("momentum == 3 != 0", 1.0),
        ("1 + 2 * 3", 7.0),
        ("momentum / 0 > 100", 1.0),
    ];
    for (text, want) in cases {
        let e = parse(text).unwrap_or_else(|err| panic!("{text}: {err}"));
        let got = e.eval(&env);
        assert_eq!(got, Ok(want), "{text}");
    }
}

#[test]
fn and_and_or_stop_early() {
    // The right side names what env doesn't have, so it'd fail if asked.
    for text in ["0 && nothing", "1 || nothing"] {
        if let Err(err) = must_parse(text).eval(&map_env(&[])) {
            panic!("{text} asked its right side: {err}");
        }
    }
}

#[test]
fn bad_conditions_say_where() {
    let cases = [
        ("momentum >=", "ends where a value should be"),
        ("(momentum > 3", "a ( with no )"),
        ("momentum > 3 3", r#""3" after the end"#),
        ("ready(fury rend)", "need commas"),
        ("momentum ^ 2", r#""^" isn't part"#),
        ("has(>)", "arguments are numbers or words"),
    ];
    for (text, want) in cases {
        match parse(text) {
            Err(err) if err.to_string().contains(want) => {}
            got => panic!("{text}: got {got:?}, want {want:?}"),
        }
    }
}

#[test]
fn uses_lists_names_and_calls() {
    let mut got = Vec::new();
    must_parse("momentum >= 3 && target.has(judged) || enemies(8) > 2").uses(|n, args, is_call| {
        let mut n = n.to_string();
        if is_call {
            let args: Vec<String> = args
                .iter()
                .map(|a| format!("{{{} {}}}", a.word, a.number))
                .collect();
            n += &format!("([{}])", args.join(" "));
        }
        got.push(n);
    });
    let want = "momentum target.has([{judged 0}]) enemies([{ 8}])";
    assert_eq!(got.join(" "), want);
}

// rotation_test.go

struct FakeClass;

impl Class for FakeClass {
    fn has_ability(&self, id: &str) -> bool {
        id.ends_with("kn")
    }
    fn has_status(&self, id: &str) -> bool {
        id.starts_with('s')
    }
    fn has_resource(&self, k: &str) -> bool {
        k == "momentum"
    }
}

/// A rotations file written for a test, removed when it's dropped.
struct Written(PathBuf);

impl Drop for Written {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn write(text: &str) -> Written {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "wanderdelve-rules-rotation-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("knight.rotations.json");
    std::fs::write(&path, text).unwrap();
    Written(path)
}

/// Reads text as a rotations file.
fn read_text(text: &str) -> Result<File> {
    read(&write(text).0)
}

const STEADY: &str = r#"{"class": "stock-gameplay:warrior", "rotations": [{
  "name": "steady", "spec": "praesidium", "about": "spends momentum at 3",
  "variables": {"flush": "momentum >= 3"},
  "lists": {
    "main": [
      {"call": "pack", "if": "enemies(10) >= 3"},
      {"use": "smitekn", "if": "var.flush"},
      {"use": "strikekn"}
    ],
    "pack": [{"use": "sweepkn"}]
  }
}]}"#;

#[test]
fn a_rotation_picks_the_first_entry_that_holds_and_can_be_used() {
    let f = read_text(STEADY).unwrap();
    let r = f.named("praesidium", "steady").unwrap();
    let all = |_: &str| true;
    let pick = |env: MapEnv, can: &dyn Fn(&str) -> bool| r.next(&env, can).unwrap();
    assert_eq!(
        pick(map_env(&[("enemies(10)", 1.0), ("momentum", 1.0)]), &all),
        "strikekn",
        "building"
    );
    assert_eq!(
        pick(map_env(&[("enemies(10)", 1.0), ("momentum", 3.0)]), &all),
        "smitekn",
        "spending"
    );
    assert_eq!(
        pick(map_env(&[("enemies(10)", 3.0), ("momentum", 3.0)]), &all),
        "sweepkn",
        "a pack"
    );
    // What can't be used now is passed over, and a called list with nothing usable falls through.
    assert_eq!(
        pick(map_env(&[("enemies(10)", 3.0), ("momentum", 3.0)]), &|id| id
            != "sweepkn"),
        "smitekn",
        "past what can't be used"
    );
    assert_eq!(
        pick(map_env(&[("enemies(10)", 1.0), ("momentum", 0.0)]), &|_| false),
        "",
        "nothing usable"
    );
    assert_eq!(r.uses().join(" "), "sweepkn smitekn strikekn", "uses");
}

#[test]
fn check_says_what_doesnt_fit_the_class() {
    let f = read_text(
        r#"{"class": "stock-gameplay:warrior", "rotations": [{"name": "bad", "spec": "p", "lists": {"main": [
	  {"use": "fireball", "if": "mana > 3"},
	  {"use": "strikekn", "if": "target.has(nope) || ready(fireball) || enemies(x) || var.none || bogus(sx)"}
	]}}]}"#,
    )
    .unwrap();
    let got = f.check(&FakeClass).join("\n");
    for want in [
        "no ability fireball",
        "there's no mana",
        "no status nope",
        "ready(fireball): the class has no ability",
        "enemies takes a distance",
        "no variable none",
        "no call bogus",
    ] {
        assert!(got.contains(want), "missing {want:?} in:\n{got}");
    }
    let good = read_text(STEADY).unwrap();
    let problems = good.check(&FakeClass);
    assert!(problems.is_empty(), "a good file: {problems:?}");
}

#[test]
fn read_refuses_what_cant_be_played() {
    let cases = [
        (
            r#"{"rotations": [{"name": "a", "lists": {"other": [{"use": "x"}]}}]}"#,
            "no main list",
        ),
        (
            r#"{"rotations": [{"name": "a", "lists": {"main": [{"use": "x", "call": "main"}]}}]}"#,
            "one of use or call",
        ),
        (
            r#"{"rotations": [{"name": "a", "lists": {"main": [{"call": "b"}]}}]}"#,
            "doesn't have",
        ),
        (
            r#"{"rotations": [{"name": "a", "lists": {"main": [{"call": "b"}], "b": [{"call": "main"}]}}]}"#,
            "call round",
        ),
        (
            r#"{"rotations": [{"name": "a", "lists": {"main": [{"use": "x", "if": "momentum >"}]}}]}"#,
            "ends where",
        ),
        (
            r#"{"rotations": [{"name": "a", "lists": {"main": [{"use": "x"}]}}, {"name": "a", "lists": {"main": [{"use": "x"}]}}]}"#,
            "two rotations",
        ),
        (
            r#"{"rotations": [{"name": "a", "for": "dancing", "lists": {"main": [{"use": "x"}]}}]}"#,
            "none of damage",
        ),
    ];
    for (text, want) in cases {
        match read_text(text) {
            Err(err) if err.to_string().contains(want) => {}
            got => panic!("{text}: got {:?}, want {want:?}", got.err()),
        }
    }
}

#[test]
fn a_rotation_is_for_a_job_and_damage_without_one() {
    let f = read_text(
        r#"{"class": "stock-gameplay:warrior", "rotations": [
	  {"name": "a", "spec": "praesidium", "lists": {"main": [{"use": "strikekn"}]}},
	  {"name": "b", "spec": "praesidium", "for": "tanking", "lists": {"main": [{"use": "strikekn"}]}},
	  {"name": "c", "spec": "arcana", "for": "damage", "lists": {"main": [{"use": "strikekn"}]}},
	  {"name": "d", "spec": "arcana", "for": "cleave", "lists": {"main": [{"use": "strikekn"}]}},
	  {"name": "e", "spec": "arcana", "for": "aoe", "lists": {"main": [{"use": "strikekn"}]}}
	]}"#,
    )
    .unwrap();
    let names = |rs: Vec<&Rotation>| rs.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(",");
    for (spec, job, want) in [
        ("praesidium", DAMAGE, "a"),
        ("praesidium", TANKING, "b"),
        ("arcana", DAMAGE, "c"),
        ("arcana", CLEAVE, "d"),
        ("arcana", AOE, "e"),
        ("arcana", HEALING, ""),
    ] {
        assert_eq!(names(f.for_job(spec, job)), want, "{spec}'s {job} rotations");
    }
}

const MAIN_ONLY: &str = r#"{"name": "a", "spec": "praesidium", "lists": {"main": [{"use": "strikekn"}]}}"#;

#[test]
fn focuses_are_the_class_wide_ones_and_the_specs_own() {
    let f = read_text(&format!(
        r#"{{"class": "stock-gameplay:warrior", "rotations": [{MAIN_ONLY}], "focuses": [
	  {{"name": "crit", "weights": {{"critRating": 1}}}},
	  {{"name": "haste", "spec": "praesidium", "weights": {{"hasteRating": 2}}}},
	  {{"name": "mastery", "spec": "other", "weights": {{"masteryRating": 1}}}}
	]}}"#
    ))
    .unwrap();
    let names: Vec<&str> = f
        .focuses_of("praesidium")
        .iter()
        .map(|fo| fo.name.as_str())
        .collect();
    assert_eq!(
        names.join(","),
        "crit,haste",
        "praesidium's focuses, want crit and haste"
    );
    let haste = f.focus_named("praesidium", "haste");
    assert!(
        haste.is_some_and(|fo| fo.weights.get("hasteRating") == Some(&2.0)),
        "praesidium's haste focus is {haste:?}"
    );
    assert!(
        f.focus_named("other", "crit").is_some(),
        "the class-wide crit focus isn't other's too"
    );
    let mastery = f.focus_named("praesidium", "mastery");
    assert!(
        mastery.is_none(),
        "praesidium has other's mastery focus: {mastery:?}"
    );
}

#[test]
fn read_refuses_focuses_that_cant_be_worn() {
    let cases = [
        (r#"{"weights": {"critRating": 1}}"#, "no name"),
        (
            r#"{"name": "a", "weights": {"critRating": 1}}, {"name": "a", "spec": "x", "weights": {"critRating": 1}}"#,
            "two focuses",
        ),
        (
            r#"{"name": "a", "spec": "x", "weights": {"critRating": 1}}, {"name": "a", "spec": "x", "weights": {"critRating": 1}}"#,
            "two focuses",
        ),
        (r#"{"name": "a", "weights": {}}"#, "weights"),
        (r#"{"name": "a", "weights": {"strength": 1}}"#, "strength"),
        (r#"{"name": "a", "weights": {"critRating": 0}}"#, "critRating"),
        (r#"{"name": "a", "weights": {"hasteRating": -1}}"#, "hasteRating"),
    ];
    for (focuses, want) in cases {
        let text = format!(r#"{{"rotations": [{MAIN_ONLY}], "focuses": [{focuses}]}}"#);
        match read_text(&text) {
            Err(err) if err.to_string().contains(want) => {}
            got => panic!("{focuses}: got {:?}, want {want:?}", got.err()),
        }
    }
}

#[test]
fn a_specializations_rotations_are_read_with_its_class_and_bad_ones_left_out() {
    let mut c: crate::combat::Class = serde_json::from_value(serde_json::json!({
        "id": "trio0001", "name": "Trio",
        "specializations": [
            {"id": "wall", "name": "Wall", "role": "tank", "rotations": [
                {"name": "lean", "for": "tanking", "lists": {"main": [{"use": "bash"}]}},
                {"name": "full", "variables": {"low": "health < 50"},
                 "lists": {"main": [{"use": "wall", "if": "var.low"}, {"use": "bash"}]}}
            ]},
            {"id": "edge", "name": "Edge", "role": "damage", "rotations": [
                {"name": "lean", "lists": {"main": [{"use": "cut", "if": "health <"}]}}
            ]}
        ]
    }))
    .unwrap();
    let problems = c.read_rotations();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("trio0001's edge rotations are left out"));
    let wall = &c.specializations[0];
    let lean = wall.rotation("lean").expect("its lean rotation");
    assert_eq!((lean.spec.as_str(), lean.r#for.as_str()), ("wall", TANKING));
    assert_eq!(
        wall.rotation("full").unwrap().r#for,
        DAMAGE,
        "damage when it doesn't say"
    );
    assert!(c.specializations[1].rotations.is_empty());
}
