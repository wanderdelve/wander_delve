use serde_json::{Value, json};

use super::super::testing::{run as run_tool, temp_dir, world};
use super::page::{AREA_CHECKS, best_focus, rank};
use super::*;

/// A copy of the test world whose Adventurer has a damage specialization, "mean", and a folder of
/// rotations for it, one for each job, with two focuses.
fn swept() -> (PathBuf, PathBuf) {
    let dir = temp_dir();
    let (w, rotations) = (dir.join("world"), dir.join("rotations"));
    copy(&world(), &w);
    let file = w.join("records/classes/adventur.json");
    let mut class: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    class["specializations"][0]["role"] = json!("damage");
    std::fs::write(&file, class.to_string()).unwrap();
    std::fs::create_dir_all(&rotations).unwrap();
    let jab = json!({"main": [{"use": "jab00adv"}]});
    let file = json!({"class": "adventur", "rotations": [
        {"name": "jabs", "spec": "mean", "about": "Only jabs.", "lists": jab},
        {"name": "wide", "spec": "mean", "for": "cleave", "lists": jab},
        {"name": "storm", "spec": "mean", "for": "aoe", "lists": {"main": [{"use": "jab00adv", "if": "0 > 1"}]}},
        {"name": "alone", "spec": "mean", "for": "solo", "lists": jab},
    ], "focuses": [
        {"name": "crit", "weights": {"critRating": 1}},
        {"name": "haste", "about": "All haste.", "weights": {"hasteRating": 1}},
    ]});
    std::fs::write(rotations.join("adventur.json"), file.to_string()).unwrap();
    (dir, w)
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let to = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// Runs a short sweep of the world in `dir`, with `more` arguments.
fn sweep(dir: &Path, more: &[&str]) -> (Result<(), String>, String, String) {
    let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let (w, d, out, cache) = (at("world"), at(""), at("out"), at("cache"));
    let mut args = vec![
        "--world",
        &w,
        "--rotations-dir",
        &d,
        "--out",
        &out,
        "--cache",
        &cache,
    ];
    for (flag, value) in [
        ("--levels", "5,10"),
        ("--runs", "2"),
        ("--seconds", "10"),
        ("--gear", "worn,uncommon+10"),
    ] {
        if !more.contains(&flag) {
            args.extend([flag, value]);
        }
    }
    args.extend(more);
    run_tool(run, &args)
}

#[test]
fn a_sweep_writes_a_page_and_keeps_its_cells() {
    let (dir, _) = swept();
    let (r, out, errs) = sweep(&dir, &[]);
    r.expect("a sweep");
    // In 2 focuses at 2 levels: jabs on one mob in 2 tiers, and on 3 packs; wide on 3; storm on 2.
    assert!(out.contains("40 cells, 40 simmed, 0 from"), "{out}");
    assert!(errs.contains("0 of 40 cells: adventur/mean jabs"), "{errs}");
    let page = std::fs::read_to_string(dir.join("out/adventur-sims.md")).unwrap();
    for want in [
        "2 runs of 10 s",
        "## Mean",
        "### Worn gear\n\n| Rotation | 5 | 10 |\n|---|--:|--:|\n| jabs | 1 · ",
        "### Uncommon gear, 10 item levels up",
        "#### Pack of 3\n\n| Rotation | Job | 5 | 10 |\n|---|---|--:|--:|\n| jabs | damage | =1 · ",
        "| storm | aoe | 3 · 0.0 | 3 · 0.0 |",
        "| AoE loses to single-target on 3 | ok: -100.0% | ok: -100.0% |",
        "| AoE beats single-target on 5 | fails: -100.0% | fails: -100.0% |",
        "| Cleave beats single-target on 2, usually | warns: +0.0%, a tie | ",
        "### Best focus, Uncommon gear, 10 item levels up",
        "- **crit**: critRating 1\n- **haste**: All haste.",
        "- **jabs**: Only jabs.\n- **wide** (cleave): no description",
    ] {
        assert!(page.contains(want), "no {want:?} in {page}");
    }
    assert!(!page.contains("alone"), "solo rotations aren't swept");

    let (_, out, _) = sweep(&dir, &[]);
    assert!(out.contains("40 cells, 0 simmed, 40 from"), "{out}");
    let (_, out, _) = sweep(&dir, &["--levels", "10,20"]);
    assert!(
        out.contains("40 cells, 20 simmed, 20 from"),
        "only the new level's: {out}"
    );
    let (_, out, _) = sweep(&dir, &["--fresh", "--packs", "1", "--only", "adventur/mean"]);
    assert!(out.contains("8 cells, 8 simmed, 0 from"), "{out}");
    let page = std::fs::read_to_string(dir.join("out/adventur-sims.md")).unwrap();
    assert!(!page.contains("Packs") && page.contains("Best focus"));
    sweep(&dir, &["--packs", "3"]).0.unwrap();
    let page = std::fs::read_to_string(dir.join("out/adventur-sims.md")).unwrap();
    assert!(page.contains("Pack of 3") && !page.contains("Best focus"));
}

#[test]
fn what_cant_be_swept_is_refused() {
    let (dir, _) = swept();
    for (args, why) in [
        (vec!["--levels", "ten"], "--levels"),
        (vec!["--packs", ""], "--packs"),
        (vec!["--gear", "shiny"], "--gear"),
        (vec!["--gear", "uncommon+x"], "--gear"),
        (vec!["--runs", "1"], "--runs"),
        (vec!["--jobs", "0"], "--jobs"),
        (vec!["--only", "adventur/mean,wizard"], "wizard"),
        (vec!["--rotations-dir", ""], "required"),
    ] {
        let (r, _, _) = match args[0] {
            "--rotations-dir" => run_tool(run, &[]),
            _ => sweep(&dir, &args),
        };
        let e = r.expect_err(why);
        assert!(e.contains(why), "{args:?}: {e}");
    }
    let file = dir.join("rotations/adventur.json");
    let bad = json!({"rotations": [{"name": "x", "spec": "mean", "lists": {"main": [{"use": "nope"}]}}]});
    std::fs::write(&file, bad.to_string()).unwrap();
    assert!(sweep(&dir, &[]).0.unwrap_err().contains("doesn't fit"));
    std::fs::remove_file(&file).unwrap();
    assert!(sweep(&dir, &[]).0.unwrap_err().contains("no class"));
}

fn cell(rotation: &str, focus: &str, mean: f64, error: f64) -> Cell {
    Cell {
        rotation: rotation.into(),
        focus: focus.into(),
        level: 10,
        gear: "worn".into(),
        pack: 1,
        mean,
        error,
    }
}

#[test]
fn ties_share_a_rank_and_dont_chain() {
    // A ties B, and B ties C, but A is clearly over C.
    let cells = [
        cell("c", "", 96.0, 1.0),
        cell("a", "", 100.0, 1.0),
        cell("b", "", 98.0, 1.0),
    ];
    let ranked = rank(cells.iter().collect());
    let got: Vec<_> = ranked
        .iter()
        .map(|r| (r.cell.rotation.as_str(), r.rank, r.tied))
        .collect();
    assert_eq!(got, [("a", 1, true), ("b", 1, true), ("c", 2, false)]);

    let focus = |means: [f64; 3]| {
        let names = ["crit", "haste", "mastery"];
        let cells: Vec<Cell> = names
            .iter()
            .zip(means)
            .map(|(f, m)| cell("a", f, m, 1.0))
            .collect();
        best_focus(&cells, "a", 10, "worn")
    };
    assert_eq!(focus([100.0, 100.0, 100.0]), "any");
    assert_eq!(focus([99.0, 100.0, 50.0]), "haste or crit");
    assert_eq!(focus([90.0, 50.0, 50.0]), "crit");
    assert_eq!(
        best_focus(&[cell("a", "even", 1.0, 1.0)], "a", 10, "worn"),
        "even"
    );
    assert_eq!(mean_and_error(&[1.0, 3.0]), (2.0, 1.0));
}

#[test]
fn area_rules_judge_how_far_a_job_is_over_single_target() {
    let verdict = |k: usize, gain: f64| {
        let (job, pack) = [(CLEAVE, 3), (CLEAVE, 2), (AOE, 3), (AOE, 5)][k];
        let rotation = |name: &str, job: &str| -> Rotation {
            serde_json::from_value(json!({"name": name, "for": job})).unwrap()
        };
        let at = |c: Cell| Cell { pack, ..c };
        let sp = Spec {
            id: "s".into(),
            name: "S".into(),
            rotations: vec![rotation("one", DAMAGE), rotation("many", job)],
            focuses: Vec::new(),
            cells: vec![
                at(cell("one", "", 100.0, 0.5)),
                at(cell("many", "", 100.0 + gain, 0.5)),
            ],
        };
        AREA_CHECKS[k].verdict(&sp, 10, "worn")
    };
    assert_eq!(verdict(0, 5.0), "ok: +5.0%");
    assert_eq!(verdict(0, 12.0), "fails: +12.0%", "too far over");
    assert_eq!(verdict(0, 1.0), "fails: +1.0%, a tie");
    assert_eq!(verdict(1, -5.0), "warns: -5.0%");
    assert_eq!(verdict(2, 0.5), "ok: +0.5%, a tie");
    assert_eq!(verdict(2, 5.0), "fails: +5.0%");
    assert_eq!(verdict(3, 50.0), "ok: +50.0%");
}

#[test]
fn a_focus_called_something_else_is_shown_by_its_new_name() {
    let (dir, _) = swept();
    let few = ["--packs", "1"];
    sweep(&dir, &few).0.unwrap();
    let file = dir.join("rotations/adventur.json");
    let said = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, said.replace("\"crit\"", "\"sharp\"")).unwrap();
    let (_, out, _) = sweep(&dir, &few);
    assert!(out.contains(" 0 simmed"), "{out}");
    let page = std::fs::read_to_string(dir.join("out/adventur-sims.md")).unwrap();
    let best = page.split("### Best focus").nth(1).unwrap();
    assert!(!best.contains("crit ") && !best.contains("| crit"), "{best}");
}
