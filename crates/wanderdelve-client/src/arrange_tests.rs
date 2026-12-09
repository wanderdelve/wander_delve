use crate::arrange::{Carry, can_pick_up, dropped};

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
