use crate::{
    Editing,
    cave_ops_tests::{dig, entrance},
    cave_stamps_tests::{den, spans},
};
use serde_json::{Value, json};

fn brush(work: &str, at: [f64; 3], more: Value) -> Value {
    let mut op = json!({"op":"caveBrush","net":"den","work":work,"at":at});
    for (k, v) in more.as_object().unwrap() {
        op[k] = v.clone();
    }
    op
}

fn count(e: &Editing, op: &Value) -> (usize, usize) {
    let p = e.cave_preview(op).unwrap();
    (p.opened.len(), p.filled.len())
}

#[test]
fn a_block_is_broken_and_put_back() {
    let (_dir, mut e) = den();
    let before = e.package.lands["main"].caves.clone();
    // the rock under the passage's floor
    let hole = brush("carve", [902., 6., 802.], json!({"shape":"block"}));
    let seen = e.cave_preview(&hole).unwrap();
    assert_eq!((seen.opened, seen.filled), (vec![[900, 4, 800]], vec![]));
    let done = dig(&mut e, hole);
    assert_eq!((&done["opened"], &done["filled"]), (&json!(1), &json!(0)));
    assert_eq!(spans(&e, 902., 802.)[0][0], 4.);
    let back = brush("fill", [902., 6., 802.], json!({"shape":"block"}));
    assert_eq!(dig(&mut e, back)["filled"], 1);
    assert_eq!(e.package.lands["main"].caves.get("den"), before.get("den"));
}

#[test]
fn each_shape_carves_and_fills_and_stops_under_the_ground() {
    for shape in [
        json!({"shape":"sphere","radius":12}),
        json!({"shape":"cylinder","radius":12}),
        json!({"shape":"box","radius":12}),
        json!({"shape":"box","size":[24,40,16]}),
    ] {
        let (_dir, mut e) = den();
        // at the roof's edge, 50 ft of ground over it
        let carve = brush("carve", [900., 40., 820.], shape.clone());
        let (opened, filled) = count(&e, &carve);
        assert!(opened > 0 && filled == 0, "{shape}");
        assert_eq!(dig(&mut e, carve)["opened"], opened, "{shape}");
        assert!(spans(&e, 902., 822.).iter().all(|s| s[1] <= 48.), "{shape}");
        let fill = brush("fill", [900., 12., 800.], shape.clone());
        let done = dig(&mut e, fill.clone());
        assert!(
            done["filled"].as_u64().unwrap() > 0 && done["opened"] == 0,
            "{shape}"
        );
        // a drag over what it's done changes nothing, and isn't a mistake
        assert_eq!(dig(&mut e, fill)["filled"], 0, "{shape}");
        e.undo();
        e.undo();
        assert_eq!(spans(&e, 902., 802.)[0][0], 8., "{shape}");
    }
}

#[test]
fn smoothing_takes_off_a_bump_and_fills_a_hollow() {
    let (_dir, mut e) = den();
    dig(&mut e, brush("fill", [902., 10., 802.], json!({"shape":"block"})));
    dig(&mut e, brush("carve", [922., 6., 802.], json!({"shape":"block"})));
    assert_eq!(
        (spans(&e, 902., 802.)[0][0], spans(&e, 922., 802.)[0][0]),
        (12., 4.)
    );
    dig(&mut e, brush("smooth", [912., 8., 802.], json!({"radius":16})));
    assert_eq!(
        (spans(&e, 902., 802.)[0][0], spans(&e, 922., 802.)[0][0]),
        (8., 8.)
    );
}

#[test]
fn flattening_levels_a_floor_or_a_ceiling_where_it_reaches() {
    let (_dir, mut e) = den();
    let top = spans(&e, 902., 802.)[0][1];
    dig(
        &mut e,
        brush("flatten", [902., 8., 802.], json!({"radius":8,"level":13})),
    );
    assert_eq!(spans(&e, 902., 802.)[0], [12., top]);
    assert_eq!(spans(&e, 930., 802.)[0][0], 8.);
    // a ceiling, no nearer the ground than 4 ft
    dig(
        &mut e,
        brush(
            "flatten",
            [902., top, 802.],
            json!({"radius":8,"level":90,"face":"ceiling"}),
        ),
    );
    let roof = spans(&e, 902., 802.)[0][1];
    assert!(roof > top && roof <= 48., "{roof}");
    // one that would leave no air stays
    dig(
        &mut e,
        brush("flatten", [902., 12., 802.], json!({"radius":8,"level":60})),
    );
    assert_eq!(spans(&e, 902., 802.)[0][0], 12.);
}

#[test]
fn a_brush_thats_wrong_or_near_another_cave_is_refused() {
    let (_dir, mut e) = den();
    dig(&mut e, entrance("other", "e2", 864.));
    let before = e.cave_networks();
    let at = [900., 8., 800.];
    for (op, why) in [
        (brush("paint", at, json!({})), "unknown variant"),
        (brush("carve", at, json!({"radius":100})), "4 to 64"),
        (brush("carve", at, json!({"size":[8,8,8]})), "only a box"),
        (
            brush("carve", at, json!({"shape":"box","size":[8,2,8]})),
            "a side",
        ),
        (brush("carve", at, json!({"level":8})), "only flatten"),
        (brush("smooth", at, json!({"shape":"block"})), "a block"),
        (brush("carve", at, json!({"tall":8})), "unknown field"),
        (
            brush("carve", [830., 12., 840.], json!({"radius":20})),
            "too close",
        ),
        (
            json!({"op":"caveBrush","net":"no","work":"carve","at":at}),
            "no cave",
        ),
    ] {
        assert!(e.cave_op(&op).unwrap_err().contains(why), "{op}");
        assert!(e.cave_preview(&op).is_err(), "{op}");
        assert_eq!(e.cave_networks(), before);
    }
    assert!(
        e.cave_preview(&json!({"op":"caveMove","net":"den","by":[8,0,0]}))
            .is_err()
    );
}

#[test]
fn a_stamps_preview_is_what_it_does() {
    let (_dir, mut e) = den();
    let op = json!({"op":"caveStamp","net":"den","kind":"pillar","at":[900,8,800]});
    let (opened, filled) = count(&e, &op);
    assert!(opened == 0 && filled > 0);
    dig(&mut e, op.clone());
    let again = e.cave_preview(&op).unwrap();
    assert!(again.opened.is_empty() && again.filled.is_empty());
}
