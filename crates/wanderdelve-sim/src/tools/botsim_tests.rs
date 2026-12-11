use super::super::testing::{file, run as run_tool, temp_dir};
use super::run;

fn botsim(args: &[&str]) -> (Result<(), String>, String, String) {
    run_tool(run, args)
}

const BOAR: &str =
    r#"{"world": "WORLD", "class": "adventur", "level": 1, "creature": "stock-creatures:boar"}"#;

#[test]
fn reports_a_spread() {
    let path = file("sim.json", BOAR);
    let (r, out, errs) = botsim(&["--runs", "4", &path]);
    r.expect(&errs);
    for want in ["4 runs: 4 won", "time to kill", "energy spent"] {
        assert!(out.contains(want), "no {want:?} in {out}");
    }
    let logged = temp_dir().join("fight.log");
    let at = logged.to_string_lossy().into_owned();
    let (r, out, errs) = botsim(&["--log", &at, "--json", &path]);
    r.expect("a logged run");
    let fight = std::fs::read_to_string(&logged).expect("the log");
    // The fight goes in its file, and only where it is to the terminal.
    assert!(out.contains(r#""runs": 1"#), "json {out}");
    assert!(!fight.is_empty(), "an empty log");
    assert!(errs.contains(&at) && !errs.contains("Boar"), "said {errs}");
}

#[test]
fn bad_configs() {
    assert!(botsim(&[]).0.is_err(), "no config");
    let err = botsim(&[&file("sim.json", r#"{"world": "WORLD"}"#)])
        .0
        .expect_err("missing fields");
    assert!(err.contains("needs"), "{err}");
    assert!(botsim(&[&file("sim.json", "{")]).0.is_err(), "bad JSON");
}

#[test]
fn comparing_sloppiness() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 1, "creature": "stock-creatures:boar", "sloppiness": "good"}"#,
    );
    let (r, out, _) = botsim(&["--runs", "3", "--sloppiness", "perfect,casual", &path]);
    r.expect("a comparison");
    assert!(
        out.contains("perfect  casual  change") && out.contains("time to kill"),
        "{out}"
    );
    let (r, out, _) = botsim(&["--runs", "2", "--sloppiness", "casual", &path]);
    r.expect("one sloppiness");
    assert!(out.contains("2 runs"), "{out}");
}

#[test]
fn sweeping_pulls_and_levels() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 3, "creature": "stock-creatures:boar", "creatureLevel": 1}"#,
    );
    let (r, out, _) = botsim(&["--runs", "2", "--pulls", "1,2", "--levels", "2,3", &path]);
    r.expect("a sweep");
    assert!(
        out.matches('%').count() >= 12 && out.contains("level  pull"),
        "{out}"
    );
    let (r, out, _) = botsim(&["--runs", "1", "--levels", "2", &path]);
    r.expect("levels alone");
    assert!(out.contains("config"), "{out}");
    for bad in ["--pulls=0", "--pulls=x", "--levels=1,y"] {
        assert!(botsim(&[bad, &path]).0.is_err(), "took {bad}");
    }
}

#[test]
fn a_group_report() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 10, "specialization": "tough", "role": "tank", "creature": "stock-creatures:boar", "distance": 30,
            "layout": {"kind": "camp", "count": 2, "spacing": 10, "packed": true}, "group": [{"role": "healer", "specialization": "kind"}, {"role": "damage"}]}"#,
    );
    let (r, out, _) = botsim(&["--runs", "2", &path]);
    r.expect("a group run");
    for want in ["by character", "healer", "threat lost"] {
        assert!(out.contains(want), "no {want:?} in {out}");
    }
    let (r, out, _) = botsim(&["--runs", "2", "--targeting", "focus,nearest", &path]);
    r.expect("targeting");
    assert!(out.contains("focus  nearest") && out.contains("deaths"), "{out}");
    let (r, out, _) = botsim(&["--runs", "2", "--cc", &path]);
    r.expect("cc");
    assert!(out.contains("cc  no cc"), "{out}");
}

#[test]
fn weighing_stats() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 10, "creatureLevel": 10, "creature": "stock-creatures:boar"}"#,
    );
    let (r, out, errs) = botsim(&["--weights", "--runs", "20", &path]);
    r.expect(&errs);
    for want in [
        "stat weights for adventur level 10, dps",
        "hasteRating",
        "weaponDamage",
        "energy/s per point",
        "best secondary",
        "target 1.5",
    ] {
        assert!(out.contains(want), "no {want:?} in {out}");
    }
    let (r, out, _) = botsim(&["--weights", "--json", "--runs", "4", "--delta", "20", &path]);
    r.expect("json weights");
    assert!(out.contains(r#""measure":"dps""#), "json = {out}");
}

#[test]
fn threat_and_damage_gear() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 10, "specialization": "tough", "role": "tank", "creature": "stock-creatures:boar", "distance": 30,
            "group": [{"role": "healer", "specialization": "kind"}, {"role": "damage", "specialization": "mean"}]}"#,
    );
    let (r, out, errs) = botsim(&["--runs", "3", &path]);
    r.expect(&errs);
    for want in ["tank's threat lead", "healer pulls", "worst 5 s"] {
        assert!(out.contains(want), "no {want:?} in {out}");
    }
    let (r, out, _) = botsim(&["--runs", "3", "--dps-gear", "-15,+15", &path]);
    r.expect("damage gear");
    assert!(
        out.contains("-15") && out.contains("threat lead, narrowest"),
        "{out}"
    );
    assert!(
        botsim(&["--runs", "1", "--dps-gear", "-15,lots", &path])
            .0
            .is_err(),
        "took lots"
    );
}

/// One sloppiness plays in every mode, not only a plain run.
#[test]
fn one_sloppiness_holds_when_weighing() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 3, "creature": "stock-creatures:boar"}"#,
    );
    let base = |sloppiness: &str| {
        let (r, out, errs) = botsim(&[
            "--runs",
            "6",
            "--weights",
            "--json",
            "--sloppiness",
            sloppiness,
            &path,
        ]);
        r.expect(&errs);
        let w: serde_json::Value = serde_json::from_str(&out).expect("json");
        w["base"].as_f64().expect("a base")
    };
    let (perfect, casual) = (base("perfect"), base("casual"));
    assert_ne!(perfect, casual, "casual weighs as perfect does");
}

#[test]
fn a_focus_dresses_the_bot() {
    let path = file(
        "sim.json",
        r#"{"world": "WORLD", "class": "adventur", "level": 20, "creature": "stock-creatures:boar"}"#,
    );
    let rotations = file(
        "r.json",
        r#"{"rotations": [{"name": "a", "spec": "", "lists": {"main": [{"use": "jab00adv"}]}}],
            "focuses": [{"name": "deep", "weights": {"masteryRating": 1}}]}"#,
    );
    let (r, _, errs) = botsim(&["--runs", "1", "--focus", "deep", "--rotations", &rotations, &path]);
    r.expect(&errs);
    for (args, want) in [
        (vec!["--focus", "deep"], "needs --rotations"),
        (
            vec!["--focus", "wide", "--rotations", &rotations],
            "no gear focus wide",
        ),
        (vec!["--focus", "deep", "--rotations", "missing"], "missing"),
    ] {
        let mut argv = args.clone();
        argv.push(&path);
        let err = botsim(&argv).0.expect_err(&args.join(" "));
        assert!(err.contains(want), "{args:?}: {err}, want {want:?}");
    }
}
