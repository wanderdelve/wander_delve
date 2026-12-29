use std::collections::BTreeSet;

use wanderdelve_rules::combat::{Ability, Build, Class};

use crate::bars::{
    PHONE_BARS, bars_for, cooldown_text, default_bars, known, later, phone_bars_for, swap_replaced, to_go,
};
use crate::keys::{BAR_COUNT, BAR_SLOTS};

fn ability(id: &str, level: i64, by_quest: bool) -> Ability {
    Ability {
        id: id.into(),
        level,
        by_quest,
        ..Default::default()
    }
}

#[test]
fn you_know_what_your_level_reaches_by_level_and_quest_ones_once_learned() {
    let class = Class {
        abilities: vec![
            ability("smite", 4, false),
            ability("heal", 1, false),
            ability("rite", 2, true),
            ability("nova", 20, false),
        ],
        ..Default::default()
    };
    let build = Build::default();
    assert_eq!(known(&class, 10, &build, None), vec!["heal", "rite", "smite"]);
    let learned = BTreeSet::new();
    assert_eq!(known(&class, 10, &build, Some(&learned)), vec!["heal", "smite"]);
}

#[test]
fn the_default_bars_fill_the_bottom_ones_and_saved_ones_come_back_in_full() {
    let ids: Vec<String> = (0..60).map(|k| format!("a{k}")).collect();
    let known: Vec<&str> = ids.iter().map(String::as_str).collect();
    let bars = default_bars(&known[..14]);
    assert_eq!((bars.len(), bars[0].len()), (BAR_COUNT, BAR_SLOTS));
    assert_eq!(
        (bars[0][0].as_str(), bars[1][1].as_str(), bars[1][2].as_str()),
        ("a0", "a13", "")
    );
    assert_eq!(
        default_bars(&known)
            .concat()
            .iter()
            .filter(|id| !id.is_empty())
            .count(),
        48
    );
    let saved = vec![vec!["x".to_string()], vec![]];
    let bars = bars_for(Some(&saved), &known);
    assert_eq!(
        (bars.len(), bars[0][0].as_str(), bars[0][1].as_str()),
        (BAR_COUNT, "x", "")
    );
}

#[test]
fn a_wait_shows_its_time_and_how_much_is_still_to_go() {
    assert_eq!(cooldown_text(0.0), "");
    assert_eq!(cooldown_text(3.42), "3.4");
    assert_eq!(cooldown_text(12.2), "13");
    assert_eq!(cooldown_text(61.0), "2m");
    let wait = later([(0.0, 4.0), (1.0, 11.0), (2.0, 3.0)]);
    assert_eq!(wait, (1.0, 11.0));
    assert_eq!(to_go(wait, 6.0), 0.5);
    assert_eq!(to_go(wait, 12.0), 0.0);
}

#[test]
fn attack_starts_on_your_target_and_stops_while_youre_attacking() {
    use crate::bars::attack_toggle;
    assert_eq!(attack_toggle(0, -4), Ok(-4));
    assert_eq!(attack_toggle(-4, -4), Ok(0));
    assert_eq!(attack_toggle(-4, 0), Ok(0));
    assert_eq!(attack_toggle(0, 0), Err("you need an enemy targeted"));
}

#[test]
fn a_phone_starts_with_what_you_know_on_its_registers_and_system_actions_where_they_go() {
    let ids: Vec<String> = (0..60).map(|k| format!("a{k}")).collect();
    let known: Vec<&str> = ids.iter().map(String::as_str).collect();
    let bars = phone_bars_for(None, &known);
    assert_eq!(bars.len(), PHONE_BARS);
    // Round the first register's ways, then the next's, then the shifted ones, past the third's
    // shifted tap and flick up, which open the marker menu and give the attack order.
    assert_eq!(
        (bars[0][1].as_str(), bars[1][1].as_str(), bars[5][8].as_str()),
        ("a0", "a8", "a46")
    );
    assert_eq!(
        (bars[5][0].as_str(), bars[5][1].as_str(), bars[5][2].as_str()),
        ("sys:markmenu", "sys:markattack", "a40")
    );
    let taps: Vec<&str> = [0, 1, 2, 6].iter().map(|b| bars[*b][0].as_str()).collect();
    assert_eq!(taps, ["sys:target", "sys:talk", "sys:use", "sys:map"]);
    assert_eq!(
        (bars[6][3].as_str(), bars[6][5].as_str()),
        ("sys:autorun", "sys:bags")
    );
    assert_eq!((bars[6].len(), bars[7][1].as_str()), (6, ""));
    // A saved set fills its bars, the rest keeping the default.
    let saved = vec![vec!["x".to_string()]];
    let bars = phone_bars_for(Some(&saved), &known);
    assert_eq!((bars[0][0].as_str(), bars[0][1].as_str()), ("x", ""));
    assert_eq!((bars[0].len(), bars[1][0].as_str()), (9, "sys:talk"));
    let mut saved = vec![vec![]; PHONE_BARS];
    saved[6] = vec!["".to_string(), "".to_string(), "sys:chat".to_string()];
    let bars = phone_bars_for(Some(&saved), &known);
    assert_eq!((bars[0][0].as_str(), bars[6][2].as_str()), ("", "sys:chat"));
}

#[test]
fn an_ability_you_have_outgrown_gives_its_slot_to_the_one_in_its_place() {
    let replacing = |id: &str, replaces: &str| Ability {
        replaces: replaces.into(),
        ..ability(id, 1, false)
    };
    let class = Class {
        abilities: vec![
            ability("bolt", 1, false),
            ability("snap", 1, false),
            ability("slow", 1, false),
            replacing("fireball", "bolt"),
            replacing("blast", "snap"),
            replacing("big-blast", "blast"),
        ],
        ..Default::default()
    };
    let known = ["attack", "fireball", "big-blast", "slow"];
    let mut bars = vec![vec![
        "bolt".to_string(),
        "snap".into(),
        "slow".into(),
        "attack".into(),
        "item:potion".into(),
        String::new(),
    ]];
    swap_replaced(&mut bars, &class, &known);
    assert_eq!(
        bars[0],
        ["fireball", "big-blast", "slow", "attack", "item:potion", ""]
    );
    let mut lost = vec![vec!["fireball".to_string()]];
    swap_replaced(&mut lost, &class, &["attack"]);
    assert_eq!(lost[0], ["fireball"], "nothing known in its place, so it stays");
}
