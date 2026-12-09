use super::*;

fn stats(list: &[(&str, f64)]) -> Stats {
    list.iter().map(|&(k, v)| (k.to_string(), v)).collect()
}

fn at(stats: &Stats, k: &str) -> f64 {
    stats.get(k).copied().unwrap_or(0.0)
}

fn gear(slot: &str, weapon_type: &str, quality: &str, item_level: i64) -> Item {
    Item {
        slot: slot.into(),
        weapon_type: weapon_type.into(),
        quality: quality.into(),
        item_level,
        ..Item::default()
    }
}

fn armored(slot: &str, armor_type: &str, quality: &str, item_level: i64) -> Item {
    Item {
        armor_type: armor_type.into(),
        ..gear(slot, "", quality, item_level)
    }
}

fn testdata(name: &str) -> String {
    let path = format!("{}/testdata/items/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The client's budget.test.js checks the same cases against the same answers.
#[test]
fn budgets_match_the_cases() {
    let cases: Vec<Item> = serde_json::from_str(&testdata("budgets.json")).unwrap();
    let want: Vec<f64> = serde_json::from_str(&testdata("budget-answers.json")).unwrap();
    assert_eq!(
        want.len(),
        cases.len(),
        "{} answers for {} cases",
        want.len(),
        cases.len()
    );
    for (c, want) in cases.iter().zip(want) {
        let got = c.budget();
        assert!((got - want).abs() <= 0.001, "{c:?}: budget {got}, want {want}");
    }
}

#[test]
fn for_wearer_turns_primary_into_the_wearers_stat() {
    let it = Item {
        stats: stats(&[(WEARER_PRIMARY, 9.0), ("agility", 1.0), ("stamina", 6.0)]),
        ..Item::default()
    };
    let got = it.for_wearer("agility");
    assert!(
        at(&got.stats, "agility") == 10.0
            && at(&got.stats, WEARER_PRIMARY) == 0.0
            && at(&got.stats, "stamina") == 6.0,
        "stats = {:?}",
        got.stats
    );
    assert_eq!(
        at(&it.stats, WEARER_PRIMARY),
        9.0,
        "changed the item it was given"
    );
    let none = it.for_wearer("");
    assert!(
        at(&none.stats, WEARER_PRIMARY) == 0.0 && at(&none.stats, "agility") == 1.0,
        "no primary: {:?}",
        none.stats
    );
}

#[test]
fn budgets_grow_with_level_and_slot_and_shrink_below_uncommon() {
    let chest = gear("chest", "", "uncommon", 100);
    let b = chest.budget();
    assert!(
        (b - (4.0 * gomath::pow(1.035, 20.0) - 3.0)).abs() <= 1e-9,
        "budget {b}"
    );
    let rare = gear("chest", "", "rare", 100);
    let epic = gear("chest", "", "epic", 100);
    let wrists = gear("wrists", "", "uncommon", 100);
    let common = gear("chest", "", "common", 100);
    assert!(
        rare.budget() == chest.budget()
            && epic.budget() == chest.budget()
            && wrists.budget() < chest.budget()
            && common.budget() < chest.budget()
            && gear("chest", "", "poor", 100).budget() == 0.0,
        "rare {}, wrists {}, common {}",
        rare.budget(),
        wrists.budget(),
        common.budget()
    );
}

#[test]
fn spread_spends_the_budget() {
    let got = spread(
        60.0,
        &stats(&[
            ("agility", 2.0),
            ("stamina", 2.0),
            ("critRating", 1.0),
            ("hasteRating", 1.0),
        ]),
        "",
    );
    assert_eq!(
        got,
        stats(&[
            ("agility", 20.0),
            ("stamina", 20.0),
            ("critRating", 10.0),
            ("hasteRating", 10.0)
        ])
    );
    assert!((spent(&got) - 60.0).abs() <= 1.0, "spent {}", spent(&got));
    assert_eq!(at(&spread(10.0, &stats(&[("armor", 1.0)]), ""), "armor"), 100.0);
}

#[test]
fn weapons_hit_by_level_slot_and_speed() {
    // Gear for level 60 does 27.2 a second, 70.7 a swing.
    let sword = gear("mainHand", "sword", "uncommon", 300);
    let hit = sword.weapon_hit();
    assert!(
        hit.speed == 2.6 && hit.min == 57.0 && hit.max == 85.0,
        "sword {hit:?}"
    );
    let great = gear("twoHand", "greatsword", "uncommon", 300);
    assert_eq!(great.dps(), sword.dps() * 1.3, "two-handed against one-handed");
    let set = Item {
        speed: 1.5,
        damage: Some([3.0, 5.0]),
        ..gear("mainHand", "dagger", "", 0)
    };
    assert_eq!(
        set.weapon_hit(),
        Hit {
            min: 3.0,
            max: 5.0,
            speed: 1.5
        }
    );
    assert_eq!(gear("", "shield", "", 0).dps(), 0.0, "a shield hits");
}

#[test]
fn armor_by_type_slot_and_quality() {
    let chest = armored("chest", "leather", "uncommon", 300);
    assert_eq!(chest.armor(), 160.0);
    let plate = armored("chest", "plate", "uncommon", 300);
    let hands = armored("hands", "leather", "uncommon", 300);
    let ring = armored("finger", "leather", "uncommon", 300);
    assert!(
        plate.armor() > chest.armor() && hands.armor() < chest.armor() && ring.armor() == 0.0,
        "plate {}, hands {}, ring {}",
        plate.armor(),
        hands.armor(),
        ring.armor()
    );
}

#[test]
fn sum_adds_stats_armor_and_weapons() {
    let total = sum(&[
        Item {
            stats: stats(&[("agility", 4.0), ("armor", 10.0)]),
            ..armored("chest", "leather", "uncommon", 300)
        },
        gear("mainHand", "sword", "uncommon", 50),
        gear("offHand", "dagger", "uncommon", 50),
    ]);
    assert!(
        at(&total.stats, "agility") == 4.0
            && at(&total.stats, "armor") == 170.0
            && total.main.is_some_and(|h| h.speed == 2.6)
            && total.off.is_some_and(|h| h.speed == 1.8),
        "{total:?}"
    );
    assert_eq!(
        Item {
            item_level: 100,
            ..Item::default()
        }
        .required(),
        15
    );
    assert_eq!(
        Item {
            item_level: 15,
            ..Item::default()
        }
        .required(),
        1
    );
}

#[test]
fn a_caster_weapon_gives_spell_power_in_place_of_damage() {
    let mut staff = Item {
        stats: stats(&[("intellect", 9.0)]),
        ..gear("twoHand", "staff", "uncommon", 300)
    };
    let plain = sum(std::slice::from_ref(&staff));
    staff.caster = true;
    let caster = sum(std::slice::from_ref(&staff));
    assert!(
        plain.main.is_some()
            && at(&plain.stats, "spellPower") == 0.0
            && staff.spell_power() == (SPELL_POWER_PER_DPS * staff.dps()).round(),
        "plain {plain:?}, spell power {}",
        staff.spell_power()
    );
    assert!(
        caster.main.is_none()
            && at(&caster.stats, "spellPower") == staff.spell_power()
            && at(&caster.stats, "intellect") == 9.0,
        "caster {caster:?}"
    );
    let shield = Item {
        caster: true,
        ..gear("offHand", "shield", "", 300)
    };
    assert_eq!(shield.spell_power(), 0.0, "a shield gave spell power");
}

/// Weapon damage grows as the stat budget does, so weapons keep pace with stats, and better quality
/// does more only by its item level, but for poor and common.
#[test]
fn weapon_damage_follows_the_budget() {
    let sword = |item_level, quality| gear("mainHand", "sword", quality, item_level);
    let (green, top) = (sword(300, "uncommon"), sword(400, "epic"));
    let (got, want) = (top.dps() / green.dps(), full_budget(400) / full_budget(300));
    assert!(
        (got - want).abs() <= 1e-9,
        "an epic 100 item levels up does {got} times the damage; its budget is {want} times"
    );
    let (rare, common) = (sword(300, "rare"), sword(300, "common"));
    assert!(
        rare.dps() == green.dps() && (common.dps() - 0.9 * green.dps()).abs() <= 1e-9,
        "rare {}, common {}, uncommon {}",
        rare.dps(),
        common.dps(),
        green.dps()
    );
    let wand = Item {
        caster: true,
        ..gear("mainHand", "wand", "epic", 400)
    };
    let held = Item {
        caster: true,
        ..gear("mainHand", "wand", "uncommon", 300)
    };
    let (got, want) = (
        wand.spell_power() / held.spell_power(),
        full_budget(400) / full_budget(300),
    );
    assert!(
        (got - want).abs() <= 0.01,
        "a caster weapon's spell power grows {got} times, its budget {want}"
    );
}

/// A small budget still gives whole points that come to about it, rather than rounding each stat
/// away, and the points left go to the stats nearest their next, ties by each item's own hash.
#[test]
fn spread_keeps_a_small_budgets_points() {
    let weights = stats(&[
        ("strength", 2.0),
        ("stamina", 2.0),
        ("critRating", 1.0),
        ("hasteRating", 1.0),
    ]);
    let mut won: BTreeMap<String, i64> = BTreeMap::new();
    for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        let neck = spread(1.43, &weights, seed);
        let chest = spread(2.64, &weights, seed);
        assert!(
            neck.len() == 1 && at(&neck, "strength") + at(&neck, "stamina") == 1.0,
            "{seed}: a neck's 1.43 gave {neck:?}"
        );
        assert!(
            at(&chest, "strength") == 1.0
                && at(&chest, "stamina") == 1.0
                && at(&chest, "critRating") + at(&chest, "hasteRating") == 1.0,
            "{seed}: a chest's 2.64 gave {chest:?}"
        );
        assert_eq!(
            spread(2.64, &weights, seed),
            chest,
            "{seed}: gave another the second time"
        );
        for stat in neck.keys().chain(chest.keys()) {
            *won.entry(stat.clone()).or_default() += 1;
        }
    }
    for stat in ["strength", "stamina", "critRating", "hasteRating"] {
        let n = won.get(stat).copied().unwrap_or(0);
        assert!(
            !(n == 0 || n == 8 * 2 && stat != "strength" && stat != "stamina"),
            "{stat} won {n} ties"
        );
    }
    let leaning = spread(
        2.64,
        &stats(&[
            ("strength", 2.0),
            ("stamina", 2.0),
            ("critRating", 1.0),
            ("hasteRating", 1.01),
        ]),
        "a",
    );
    assert!(
        at(&leaning, "hasteRating") == 1.0 && at(&leaning, "critRating") == 0.0,
        "leaning to haste gave {leaning:?}"
    );
    let under = spread(0.4, &weights, "a");
    assert!(under.is_empty(), "under half a point gave {under:?}");
    let mixed = spread(10.0, &stats(&[("armor", 1.0), ("stamina", 1.0)]), "");
    assert!(
        at(&mixed, "armor") == 50.0 && at(&mixed, "stamina") == 5.0,
        "armor and stamina gave {mixed:?}"
    );
    assert_eq!(
        tie_order("wrap0001", "critRating"),
        2298808726,
        "the tie order changed"
    );
}

/// Armor grows as the stat budget does, so each gear tier adds armor as it adds stats, and better
/// quality gives more only by its item level, but for poor and common.
#[test]
fn armor_follows_the_budget() {
    let chest = |item_level, quality| armored("chest", "plate", quality, item_level);
    let (green, top) = (chest(300, "uncommon"), chest(400, "epic"));
    let (got, want) = (top.armor() / green.armor(), full_budget(400) / full_budget(300));
    assert!(
        (got - want).abs() <= 0.01,
        "an epic 100 item levels up has {got} times the armor; its budget is {want} times"
    );
    let (rare, common) = (chest(300, "rare"), chest(300, "common"));
    assert!(
        rare.armor() == green.armor()
            && (common.armor() - (0.9 * chest_armor(300) * lookup(TYPE_SHARE, "plate")).round()).abs() <= 1.0,
        "rare {}, common {}, uncommon {}",
        rare.armor(),
        common.armor(),
        green.armor()
    );
    assert!(
        typical_armor(60) == typical_armor(60) && typical_armor(80) > typical_armor(60),
        "typical armor {} at 60, {} at 80",
        typical_armor(60),
        typical_armor(80)
    );
}

/// Heavier armor is only a little tougher: against a same-level attacker, each type takes about as
/// much as leather, plate least, by under a tenth, and shields far more than any.
#[test]
fn heavier_armor_is_only_a_little_tougher() {
    let chest = |kind| armored("chest", kind, "uncommon", 300).armor();
    assert!(
        chest("cloth") < chest("leather")
            && chest("leather") < chest("chain")
            && chest("chain") < chest("plate"),
        "chests: {} {} {} {}",
        chest("cloth"),
        chest("leather"),
        chest("chain"),
        chest("plate")
    );
    let plate = chest("plate") / chest("leather");
    assert!(plate <= 1.6, "plate has {plate} times leather's armor");
    let shield = gear("offHand", "shield", "uncommon", 300).armor();
    assert!(
        shield >= 6.0 * chest("plate"),
        "a shield has {shield} armor, a plate chest {}",
        chest("plate")
    );
}

/// Enchants fit gear by where it's worn, or by the weapon for a weapon's.
#[test]
fn enchants_fit_by_slot_or_weapon() {
    let enchant = |slot: &str| Enchant {
        slot: slot.into(),
        stats: Stats::new(),
    };
    let staff = gear("twoHand", "staff", "", 0);
    let sword = gear("mainHand", "sword", "", 0);
    assert!(enchant("weapon").fits("mainHand", &sword) && !enchant("weapon").fits("offHand", &sword));
    assert!(enchant("twoHand").fits("mainHand", &staff) && !enchant("twoHand").fits("mainHand", &sword));
    assert!(enchant("ranged").fits("mainHand", &gear("twoHand", "bow", "", 0)));
    assert!(enchant("shield").fits("offHand", &gear("offHand", "shield", "", 0)));
    assert!(
        enchant("chest").fits("chest", &gear("chest", "", "", 0))
            && !enchant("chest").fits("legs", &gear("legs", "", "", 0))
    );
    assert_eq!(enchant("twoHand").worn_for(), "mainHand");
    assert_eq!(enchant("shield").worn_for(), "offHand");
    assert_eq!(enchant("feet").worn_for(), "feet");
}

/// An item reads from its collection file and writes back as Go writes it, leaving out what's
/// empty and keeping its use as it was.
#[test]
fn items_read_and_write_as_their_files_have_them() {
    let text = r#"{"id":"pot1","name":"Potion","quality":"common","itemLevel":5,"stats":null,"use":{"cast": [1, 2]},"consumed":true,"makes":{"item":"x","uses":[{"item":"y"}]}}"#;
    let it: Item = serde_json::from_str(text).unwrap();
    assert!(it.stats.is_empty() && it.consumed && it.makes.as_ref().unwrap().uses[0].amount() == 1);
    assert_eq!(it.makes.as_ref().unwrap().odds(), 1.0);
    assert_eq!(
        serde_json::to_string(&it).unwrap(),
        r#"{"id":"pot1","name":"Potion","quality":"common","itemLevel":5,"use":{"cast": [1, 2]},"consumed":true,"makes":{"item":"x","uses":[{"item":"y"}]}}"#
    );
}
