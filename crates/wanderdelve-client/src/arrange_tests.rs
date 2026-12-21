use crate::arrange::{Carry, can_pick_up, dropped, from_bags, tapped};

fn bars() -> Vec<Vec<String>> {
    vec![
        vec!["smite".into(), "heal".into(), String::new()],
        vec![String::new(), "renew".into(), String::new()],
    ]
}

fn ids(bars: &[Vec<String>]) -> Vec<Vec<&str>> {
    bars.iter()
        .map(|b| b.iter().map(String::as_str).collect())
        .collect()
}

#[test]
fn a_slot_dropped_on_another_swaps_with_it() {
    let carry = Carry {
        id: "smite".into(),
        from: Some((0, 0)),
    };
    let swapped = dropped(&bars(), &carry, Some((1, 1))).unwrap();
    assert_eq!(ids(&swapped), [["renew", "heal", ""], ["", "smite", ""]]);
    let moved = dropped(&bars(), &carry, Some((0, 2))).unwrap();
    assert_eq!(ids(&moved), [["", "heal", "smite"], ["", "renew", ""]]);
    assert_eq!(dropped(&bars(), &carry, Some((0, 0))), None, "back where it was");
}

#[test]
fn a_slot_dropped_off_the_bars_empties() {
    let carry = Carry {
        id: "heal".into(),
        from: Some((0, 1)),
    };
    let cleared = dropped(&bars(), &carry, None).unwrap();
    assert_eq!(ids(&cleared), [["smite", "", ""], ["", "renew", ""]]);
}

#[test]
fn an_ability_from_the_spellbook_takes_the_slot_its_dropped_on() {
    let carry = Carry {
        id: "fortitude".into(),
        from: None,
    };
    let placed = dropped(&bars(), &carry, Some((0, 1))).unwrap();
    assert_eq!(ids(&placed), [["smite", "fortitude", ""], ["", "renew", ""]]);
    assert_eq!(dropped(&bars(), &carry, None), None, "dropped nowhere");
}

#[test]
fn locked_bars_give_up_their_slots_only_with_the_spellbook_open() {
    assert!(can_pick_up(false, false));
    assert!(!can_pick_up(true, false));
    assert!(can_pick_up(true, true));
}

#[test]
fn a_usable_item_dragged_from_your_bags_carries_its_use() {
    use wanderdelve_protocol::messages::{InventoryFromServer, ServerMessage, ShownItem};
    let mut inv = crate::items::Inventory::default();
    let item = |at: &str, r#use: &str| ShownItem {
        at: at.into(),
        r#use: r#use.into(),
        ..Default::default()
    };
    inv.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![item("bag:0", "item:stock-gameplay:oat-cake"), item("bag:1", "")],
        ..Default::default()
    }));
    let carry = from_bags(&inv, "bag:0").expect("a cake has a use");
    assert_eq!(
        (carry.id.as_str(), carry.from),
        ("item:stock-gameplay:oat-cake", None)
    );
    assert!(from_bags(&inv, "bag:1").is_none(), "nothing to use");
    assert!(from_bags(&inv, "bag:2").is_none(), "an empty slot");
}

#[test]
fn on_a_phone_a_tapped_slot_takes_what_s_chosen_or_is_held_to_move_or_clear() {
    let (mut chosen, mut held) = (Some("fade".to_string()), None);
    let bars = tapped(&bars(), &mut chosen, &mut held, (0, 2)).unwrap();
    assert_eq!(ids(&bars)[0], ["smite", "heal", "fade"]);
    assert_eq!(chosen, None);
    // An empty slot isn't held.
    assert_eq!(tapped(&bars, &mut chosen, &mut held, (1, 0)), None);
    assert_eq!(held, None);
    assert_eq!(tapped(&bars, &mut chosen, &mut held, (0, 0)), None);
    assert_eq!(held, Some((0, 0)));
    let moved = tapped(&bars, &mut chosen, &mut held, (1, 0)).unwrap();
    assert_eq!((ids(&moved)[0][0], ids(&moved)[1][0]), ("", "smite"));
    tapped(&moved, &mut chosen, &mut held, (1, 1));
    let cleared = tapped(&moved, &mut chosen, &mut held, (1, 1)).unwrap();
    assert_eq!(ids(&cleared)[1][1], "");
}
