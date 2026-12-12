use super::object_tool::{ObjectTool, RECENT};

#[test]
fn nothing_is_placed_till_a_kind_is_chosen_and_its_own_packages_kinds_go_by_bare_id() {
    let mut tool = ObjectTool::default();
    assert!(tool.placement([1.0, 2.0], "hills").is_none());
    tool.arm("hills:post");
    tool.random_turn = false;
    tool.turn = 45.0;
    let p = tool.placement([1.0, 2.0], "hills").unwrap();
    assert_eq!((p.kind.as_str(), p.turn, p.scale), ("post", 45.0, 1.0));
    tool.arm("stock-objects:rock");
    assert_eq!(
        tool.placement([0.0, 0.0], "hills").unwrap().kind,
        "stock-objects:rock"
    );
}

#[test]
fn a_variant_set_gives_way_to_another_variant_and_the_strip_keeps_one_to_a_set() {
    let mut tool = ObjectTool::default();
    let firs = ["s:fir1".to_string(), "s:fir2".to_string(), "s:fir3".to_string()];
    tool.arm("s:fir1");
    for _ in 0..5 {
        let before = tool.kind.clone().unwrap();
        tool.placed(&firs);
        assert_ne!(tool.kind.clone().unwrap(), before);
        assert!(firs.contains(tool.kind.as_ref().unwrap()));
    }
    assert_eq!(tool.recent, ["s:fir1"]);
    for n in 0..20 {
        tool.arm(&format!("s:rock{n}"));
        tool.placed(&[]);
    }
    assert_eq!(tool.recent.len(), RECENT);
    assert_eq!(tool.recent[0], "s:rock19");
}

#[test]
fn sizes_roll_within_the_range_and_turns_at_random_in_64ths() {
    let mut tool = ObjectTool::default();
    tool.arm("s:rock");
    (tool.vary, tool.scale, tool.scale_to) = (true, 0.5, 2.0);
    let mut sizes = Vec::new();
    let mut turns = std::collections::BTreeSet::new();
    for _ in 0..50 {
        let p = tool.placement([0.0, 0.0], "own").unwrap();
        assert!((0.5..=2.0).contains(&p.scale));
        assert_eq!((p.turn / 5.625).fract(), 0.0);
        sizes.push(p.scale);
        turns.insert(p.turn as i64);
        tool.placed(&[]);
    }
    assert!(
        sizes.iter().any(|&s| s < 0.8) && sizes.iter().any(|&s| s > 1.4),
        "{sizes:?}"
    );
    assert!(turns.len() > 10);
    tool.random_turn = false;
    tool.turn = 350.0;
    tool.turn_by(22.5);
    assert_eq!(tool.turn, 12.5);
}
