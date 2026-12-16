use super::placing::RECENT;
use super::structure_tool::{Chosen, StructureTool};

fn chosen(name: &str, kinds: &[&str]) -> Chosen {
    Chosen {
        name: name.into(),
        kinds: kinds.iter().map(|k| k.to_string()).collect(),
    }
}

#[test]
fn a_variant_set_gives_way_to_another_of_its_set_after_each() {
    let mut tool = StructureTool::default();
    let cottages = chosen("cottage", &["cott0001", "cott0002", "cott0003"]);
    tool.arm(&cottages);
    assert_eq!(tool.kind.as_deref(), Some("cott0001"));
    for _ in 0..10 {
        let was = tool.kind.clone();
        tool.placed();
        assert_ne!(tool.kind, was);
        assert!(cottages.kinds.contains(tool.kind.as_ref().unwrap()));
    }
    assert_eq!(tool.recent, [cottages], "once in the strip");
}

#[test]
fn the_strip_keeps_the_latest_used_first() {
    let mut tool = StructureTool::default();
    for n in 0..RECENT + 2 {
        tool.arm(&chosen(&format!("hut {n}"), &[&format!("hut{n:05}")]));
        tool.placed();
        assert_eq!(
            tool.kind.as_deref(),
            Some(format!("hut{n:05}").as_str()),
            "no others to take"
        );
    }
    assert_eq!(tool.recent.len(), RECENT);
    assert_eq!(tool.recent[0].name, format!("hut {}", RECENT + 1));
}

#[test]
fn anchors_go_on_the_grid_and_turns_go_round() {
    assert_eq!(StructureTool::anchor([101.0, 198.9]), [100.0, 200.0]);
    let mut tool = StructureTool::default();
    tool.turn_by(-22.5);
    assert_eq!(tool.turn, 337.5);
    tool.turn_by(45.0);
    assert_eq!(tool.turn, 22.5);
}
