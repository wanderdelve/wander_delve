use serde_json::{Value, json};
use wanderdelve_ground::joins::Into;

use super::*;
use crate::cave_ops_tests::{dig, entrance, hill};

/// Caves `den`, with a mouth, and `pit`, with none, in the hill: a passage whose end's round (900,
/// 800), and a dome whose middle's (1000, 800), its floor 4 ft up from the passage's.
pub(crate) fn two() -> (tempfile::TempDir, Editing) {
    let (dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op": "cavePassage", "from": "e1", "to": [900, 4, 800], "width": 24, "height": 16}),
    );
    dig(&mut e, dome("pit", [1000., 8., 800.], 48));
    (dir, e)
}

fn dome(net: &str, at: [f64; 3], across: u32) -> Value {
    json!({"op": "caveRoughOut", "net": net, "seed": 1, "density": 0,
        "caverns": [{"id": "c1", "shape": "dome", "at": at, "size": [across, 16, across]}], "connections": []})
}

fn join(e: &mut Editing, more: Value) -> Result<Value, String> {
    let mut op = json!({"op": "caveJoin", "net": "den", "at": [895, 4, 800], "yaw": 90});
    op.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let done = e.cave_op(&op);
    e.end_stroke();
    done
}

fn says(e: &mut Editing) -> Vec<String> {
    let found = e.not_ready().unwrap().into_iter();
    found
        .filter(|f| f.kind.starts_with("cave"))
        .map(|f| format!("{}: {}", f.name, f.say))
        .collect()
}

#[test]
fn a_join_finds_the_other_cave_and_lets_one_with_no_mouth_out() {
    let (dir, mut e) = two();
    let done = join(&mut e, json!({"style": "arch"})).unwrap();
    assert_eq!(done["joined"], "j1");
    let j = e.cave_joins().remove(0);
    assert_eq!(j.nets().collect::<Vec<_>>(), ["den", "pit"]);
    assert_eq!([j.ends[0].at[1], j.ends[1].at[1]], [4.0, 8.0]);
    assert!(j.ends[1].at[0] - j.ends[0].at[0] >= 28.0);
    assert_eq!(says(&mut e), Vec::<String>::new());
    assert_eq!(e.cave_ways("pit").unwrap().unreached, Vec::<[f64; 3]>::new());
    assert_eq!(
        e.traps(None, Some(([950., 800.], 200.))).unwrap(),
        json!([]),
        "out by den's mouth"
    );
    assert_eq!(e.cave_networks()[1]["joins"][0]["id"], "j1");
    // You're in one cave or the other all the way through.
    let t = e.terrain();
    let middle = (j.ends[0].at[0] + j.ends[1].at[0]) / 2.0;
    assert_eq!(t.cave_at([middle - 3.0, 9.0, 800.0]).as_deref(), Some("den"));
    assert_eq!(t.cave_at([middle + 3.0, 9.0, 800.0]).as_deref(), Some("pit"));
    e.save().unwrap();
    assert_eq!(Editing::open(dir.path(), None).unwrap().cave_joins(), [j]);
}

#[test]
fn a_join_changes_and_goes_and_comes_back() {
    let (_dir, mut e) = two();
    join(&mut e, json!({})).unwrap();
    dig(
        &mut e,
        json!({"op": "caveJoinSet", "id": "j1", "fields": {"style": "timbered", "width": 8, "theme": "rocks:old"}}),
    );
    let j = e.cave_joins().remove(0);
    assert_eq!(
        (j.style, j.width, j.theme.as_deref()),
        (Style::Timbered, 8.0, Some("rocks:old"))
    );
    for fields in [json!({"width": 4}), json!({"style": "door"}), json!({"ends": []})] {
        assert!(
            e.cave_op(&json!({"op": "caveJoinSet", "id": "j1", "fields": fields}))
                .is_err()
        );
    }
    assert_eq!(e.cave_joins(), [j]);
    let gone = dig(&mut e, json!({"op": "caveRemove", "id": "j1"}));
    assert_eq!(gone, json!({"removed": "j1", "nets": ["den", "pit"]}));
    assert!(e.cave_joins().is_empty() && e.terrain().cave_joins().is_empty());
    e.undo();
    assert_eq!((e.cave_joins().len(), e.terrain().cave_joins().len()), (1, 1));
}

#[test]
fn a_join_that_cant_go_there_changes_nothing() {
    let (_dir, mut e) = two();
    let before = e.cave_networks();
    for (more, why) in [
        (json!({"yaw": 0}), "no way to another cave"),
        (json!({"width": 80}), "ft wide"),
        (json!({"net": "gone"}), "no cave gone"),
        (json!({"at": [895, 60, 800]}), "no floor there"),
        (json!({"to": [1000, 8, 800]}), "not both"),
        (json!({"height": 32, "width": 32, "id": "x"}), "join id"),
    ] {
        let said = join(&mut e, more.clone()).unwrap_err();
        assert!(said.contains(why), "{more}: {said}");
        assert_eq!(e.cave_networks(), before);
    }
    join(&mut e, json!({})).unwrap();
    let said = join(&mut e, json!({})).unwrap_err();
    assert!(said.contains("runs into join j1"), "{said}");
}

#[test]
fn joins_follow_their_caves_as_theyre_renamed_moved_and_removed() {
    let (_dir, mut e) = two();
    join(&mut e, json!({})).unwrap();
    let done = dig(&mut e, json!({"op": "caveRename", "net": "pit", "to": "hall"}));
    assert_eq!(done["joins"], json!(["j1"]));
    assert_eq!(e.cave_joins()[0].nets().collect::<Vec<_>>(), ["den", "hall"]);
    let was = e.cave_joins().remove(0);
    let done = dig(&mut e, json!({"op": "caveMove", "net": "hall", "by": [16, 4, 0]}));
    assert_eq!((&done["joins"], &done["unjoined"]), (&json!(["j1"]), &json!([])));
    let now = e.cave_joins().remove(0);
    assert_eq!(now.ends[1].at[1], was.ends[1].at[1] + 4.0);
    assert!(now.ends[1].at[0] > was.ends[1].at[0]);
    assert_eq!(says(&mut e), Vec::<String>::new());
    let done = dig(&mut e, json!({"op": "caveMove", "net": "hall", "by": [0, 0, 96]}));
    assert_eq!(done["joins"], json!([]));
    assert_eq!(done["unjoined"][0]["id"], "j1");
    assert!(e.cave_joins().is_empty());
    e.undo();
    let done = dig(&mut e, json!({"op": "caveRemove", "net": "hall"}));
    assert_eq!(done["joins"], json!(["j1"]));
    assert!(e.cave_joins().is_empty());
}

#[test]
fn a_join_whose_end_is_shut_isnt_ready() {
    let (_dir, mut e) = two();
    join(&mut e, json!({})).unwrap();
    let land = e.package.lands.get_mut("main").unwrap();
    let mut r = land.records.get(KIND, "j1").unwrap().clone();
    r["ends"][1]["at"][1] = json!(40);
    land.records.insert(KIND, "j1", r).unwrap();
    let said = says(&mut e);
    assert!(
        said.iter().any(|s| s.starts_with("join j1: its end in pit")),
        "{said:?}"
    );
}

#[test]
fn another_cave_keeps_away_from_a_join() {
    let (_dir, mut e) = two();
    join(&mut e, json!({})).unwrap();
    let j = e.cave_joins().remove(0);
    let middle = (j.ends[0].at[0] + j.ends[1].at[0]) / 2.0;
    let op = dome("third", [middle, 28., 800.], 24);
    let said = e.cave_op(&op).unwrap_err();
    assert!(said.contains("too close to"), "{said}");
}

#[test]
fn a_join_leads_out_of_a_cellars_doorway() {
    let (_dir, mut e) = two();
    cellar(&mut e);
    // The cellar's 12 ft deep: 9 ft, its own roof of 2, and a foot of ground.
    let mut op =
        json!({"op": "caveJoin", "structure": "home", "width": 8, "height": 10, "style": "timbered"});
    let (_, problem) = e.join_preview(&op).unwrap();
    assert_eq!(problem.as_deref(), Some("it needs 1 ft more ground over it"));
    op["height"] = json!(9);
    let (shown, problem) = e.join_preview(&op).unwrap();
    assert_eq!(problem, None);
    let done = dig(&mut e, op);
    assert_eq!(done["joined"], "j1");
    let j = e.cave_joins().remove(0);
    assert_eq!(j, shown);
    assert_eq!(j.ends[0].into, Into::Structure("home".into()));
    assert_eq!(j.nets().collect::<Vec<_>>(), ["pit"]);
    assert_eq!(says(&mut e), Vec::<String>::new());
    assert_eq!(e.cave_ways("pit").unwrap().unreached, Vec::<[f64; 3]>::new());
    e.remove_structures(&["home".into()]).unwrap();
    let said = says(&mut e);
    assert!(
        said.iter().any(|s| s.contains("isn't at a doorway of home")),
        "{said:?}"
    );
}

#[test]
fn a_unit_on_a_cellars_floor_isnt_buried() {
    let (_dir, mut e) = two();
    cellar(&mut e);
    let buried = |e: &mut Editing, at: [f64; 3]| {
        let unit = json!({"id": "rat1", "creature": "rat", "at": at});
        let problems = e.unit_problems(&serde_json::from_value(unit).unwrap());
        problems.iter().any(|p| p.code == "buried")
    };
    assert!(!buried(&mut e, [1072., 38., 800.]), "on the floor");
    assert!(buried(&mut e, [1072., 34., 800.]), "under it");
    assert!(buried(&mut e, [1040., 38., 800.]), "outside the house");
}

/// Stands a house over the hill east of `pit`, whose cellar has a doorway toward it.
fn cellar(e: &mut Editing) {
    let square = json!([[[0, 0], [24, 0], [24, 24], [0, 24]]]);
    let wall = |from: [i32; 2], to: [i32; 2], open: bool| {
        let door = json!([{"kind": "doorway", "along": 12, "width": 6, "height": 8}]);
        json!({"from": from, "to": to, "openings": if open { door } else { json!([]) }})
    };
    let round = |open: bool| {
        json!([
            wall([0, 0], [24, 0], false),
            wall([24, 0], [24, 24], false),
            wall([24, 24], [0, 24], false),
            wall([0, 24], [0, 0], open)
        ])
    };
    let Value::Object(house) = json!({"id": "house", "version": 1, "name": "House", "foundation": "solid", "floors": [
        {"id": "cellar", "y": -12, "height": 11, "areas": square, "walls": round(true)},
        {"id": "ground", "y": 0, "height": 10, "areas": square, "walls": round(false)}]})
    else {
        unreachable!()
    };
    e.package.records.insert("structures", "house", house).unwrap();
    let Value::Object(placed) = json!({"id": "home", "structure": "house", "at": [1060, 50, 788], "turn": 0})
    else {
        unreachable!()
    };
    let land = e.package.lands.get_mut("main").unwrap();
    land.records.insert("placed-structures", "home", placed).unwrap();
    e.show_structures();
}

/// The Land as the game has it, from what's saved in `dir`.
fn played(dir: &tempfile::TempDir, e: &mut Editing) -> wanderdelve_ground::Ground {
    e.save().unwrap();
    let set = wanderdelve_source::PackageSet::open(&[dir.path().to_path_buf()]).unwrap();
    let slug = e.package.manifest.slug.clone();
    let source = wanderdelve_world::source::Source::package(Arc::new(set), &slug).unwrap();
    wanderdelve_ground::Ground::of(Arc::new(source), "main")
}

#[test]
fn joins_of_every_size_and_angle_are_clear_to_walk_through_in_the_game() {
    for (k, (style, width, height)) in [
        ("crack", 6, 8),
        ("crack", 12, 12),
        ("arch", 8, 8),
        ("arch", 24, 16),
        ("timbered", 8, 8),
        ("timbered", 14, 12),
    ]
    .into_iter()
    .enumerate()
    {
        let (dir, mut e) = hill();
        dig(&mut e, dome("den", [900., 4., 800.], 64));
        let turn = [0.0f64, 17.0, 45.0, 90.0, 131.0, 340.0][k].to_radians();
        let there = [
            900.0 + 96.0 * turn.sin(),
            [4.0, 16.0][k % 2],
            800.0 + 96.0 * turn.cos(),
        ];
        let there = there.map(|v| (v / 4.0f64).round() * 4.0);
        dig(&mut e, dome("pit", there, 64));
        let op = json!({"op": "caveJoin", "net": "den", "at": [900, 4, 800], "to": there,
            "style": style, "width": width, "height": height});
        dig(&mut e, op);
        let j = e.cave_joins().remove(0);
        let g = played(&dir, &mut e);
        let [a, b] = [j.ends[0].at, j.ends[1].at];
        let length = (b[0] - a[0]).hypot(b[2] - a[2]);
        let way = [(b[0] - a[0]) / length, (b[2] - a[2]) / length];
        let at = |along: f64, side: f64| {
            [
                a[0] + way[0] * along + way[1] * side,
                a[2] + way[1] * along - way[0] * side,
            ]
        };
        let what = format!("{style} {width} by {height}, {:?}", j.ends);
        // There's head room in front of all of either end that has it, and nothing hangs in the
        // middle of it.
        for (out, inside, net) in [(-0.25, 0.1, "den"), (length + 0.25, length - 0.1, "pit")] {
            for n in -8i32..=8 {
                let side = f64::from(n) / 8.0 * (f64::from(width) / 2.0 - 0.8);
                let [x, z] = at(inside, side);
                let Some(through) = g.baked_air(x, z).unwrap().into_iter().find(|s| {
                    s.net == net && (s.span.floor - if out < 0.0 { a[1] } else { b[1] }).abs() < 1.0
                }) else {
                    panic!("{what}: no way {side} to the side at {net}");
                };
                let [x, z] = at(out, side);
                let air = g.baked_air(x, z).unwrap();
                let clear = air.iter().any(|s| {
                    let top = match n.abs() <= 4 {
                        true => through.span.ceiling - 0.3,
                        false => through.span.ceiling.min(through.span.floor + 6.0) - 0.3,
                    };
                    s.span.floor <= through.span.floor + 0.6 && s.span.ceiling >= top
                });
                assert!(
                    clear,
                    "{what}: {side} to the side at {net}, {:?} in {air:?}",
                    through.span
                );
            }
        }
        // And a character walks it both ways, and a path does.
        let from = [a[0] - way[0] * 4.0, a[1], a[2] - way[1] * 4.0];
        let to = [b[0] + way[0] * 4.0, b[1], b[2] + way[1] * 4.0];
        for (from, to) in [(from, to), (to, from)] {
            let mut at = from;
            let steps = ((to[0] - from[0]).hypot(to[2] - from[2]) * 2.0).ceil();
            for _ in 0..steps as usize {
                let next = [0, 2].map(|k| at[k] + (to[k] - from[k]) / steps);
                let stand = g
                    .at(next[0], next[1])
                    .unwrap()
                    .stand(at[1], 2.0)
                    .expect("a floor");
                let next = [next[0], stand.at, next[1]];
                assert!(
                    (next[1] - at[1]).abs() < 2.0,
                    "{what}: a step from {at:?} to {next:?}"
                );
                assert_eq!(
                    g.enters(at, next).unwrap(),
                    None,
                    "{what}: from {at:?} to {next:?}"
                );
                at = next;
            }
            assert!((at[1] - to[1]).abs() < 1.5, "{what}: came out at {at:?}");
        }
        let spot = |p: [f64; 3]| {
            g.mesh_at(p[0], p[1], p[2])
                .unwrap()
                .unwrap_or_else(|| panic!("{what}: no mesh at {p:?}"))
        };
        let (start, goal) = (spot(from), spot(to));
        let (mut seen, mut todo) = (std::collections::HashSet::from([start]), vec![start]);
        while let Some(s) = todo.pop() {
            for step in g.mesh_steps(s).unwrap() {
                if !step.off && step.character_walkable && seen.insert(step.to) {
                    todo.push(step.to);
                }
            }
        }
        assert!(seen.contains(&goal), "{what}: no path");
    }
}

/// A join from the open ground east of the hill, at 10 ft, west into `pit`.
pub(crate) fn open_join() -> Value {
    json!({"op": "caveJoin", "open": true, "at": [1100, 10, 800], "yaw": 270, "width": 12, "height": 12})
}

#[test]
fn a_join_opens_a_cave_onto_the_open_ground() {
    let (dir, mut e) = two();
    let (shown, problem) = e.join_preview(&open_join()).unwrap();
    assert_eq!(problem, None);
    let done = dig(&mut e, open_join());
    assert_eq!(done["joined"], "j1");
    let j = e.cave_joins().remove(0);
    assert_eq!(j, shown);
    assert_eq!(j.ends[0].into, Into::Open(true));
    assert_eq!(j.ends[0].at, [1100.0, 10.0, 800.0]);
    assert_eq!(j.nets().collect::<Vec<_>>(), ["pit"]);
    assert_eq!(says(&mut e), Vec::<String>::new());
    assert_eq!(
        e.cave_ways("pit").unwrap().unreached,
        Vec::<[f64; 3]>::new(),
        "it's a way out"
    );
    // In the game the ground gives way where its block stands bare of the hill, and its top's there
    // to stand on; the hill over it stays.
    let ground = played(&dir, &mut e);
    let bare = ground.at(1086.0, 800.0).unwrap();
    assert_eq!(bare.ground, wanderdelve_ground::EMPTY_FT);
    assert!(
        bare.footholds.iter().any(|h| (h - 24.0).abs() < 1.0),
        "its top: {:?}",
        bare.footholds
    );
    let inside = bare.stand(10.5, 1.0).unwrap();
    assert!((inside.at - 10.0).abs() < 0.5, "on its floor: {}", inside.at);
    assert_eq!(ground.at(1060.0, 800.0).unwrap().ground, 50.0);
    assert!(
        !ground.in_cave_rock(1086.0, 30.0, 800.0, 40.0).unwrap(),
        "the hill's given way over it"
    );
    assert_eq!(ground.bare_joins().unwrap()[0].bare_rings().len(), 1);
}

#[test]
fn an_open_join_needs_something_to_stand_on() {
    let (_dir, mut e) = two();
    let mut op = open_join();
    op["at"] = json!([1100, 40, 800]);
    let said = e.cave_op(&op).unwrap_err();
    assert!(said.contains("nothing") || said.contains("no ground"), "{said}");
    let mut op = open_join();
    op["open"] = json!(false);
    assert!(e.cave_op(&op).unwrap_err().contains("open true"));
    let mut op = open_join();
    op["net"] = json!("pit");
    assert!(e.cave_op(&op).unwrap_err().contains("or open true"));
}
