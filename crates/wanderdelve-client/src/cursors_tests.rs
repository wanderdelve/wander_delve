use std::sync::Arc;

use wanderdelve_protocol::messages::Character;

use crate::cursors::{Kind, Pointer, Under, image, pointer};

fn under(unit: &Character, gap: f64) -> Under<'_> {
    Under {
        unit,
        gap,
        lootable: false,
        skinnable: false,
        enemy: false,
        melee_ft: 15.0,
    }
}

fn shown(kind: Kind, near: bool) -> Option<Pointer> {
    Some(Pointer { kind, near })
}

#[test]
fn a_body_you_can_loot_shows_the_loot_cursor_before_all_else() {
    let body = Character {
        id: -4,
        dead: true,
        ..Default::default()
    };
    let loot = Under {
        lootable: true,
        skinnable: true,
        enemy: true,
        ..under(&body, 10.0)
    };
    assert_eq!(pointer(loot), shown(Kind::Loot, true));
    assert_eq!(pointer(Under { gap: 30.0, ..loot }), shown(Kind::Loot, false));
    let skin = Under {
        skinnable: true,
        ..under(&body, 10.0)
    };
    assert_eq!(pointer(skin), shown(Kind::Gather, true));
    assert_eq!(pointer(under(&body, 10.0)), None, "nothing to do with it");
}

#[test]
fn npcs_talk_or_sell_and_enemies_are_attacked_in_your_swings_reach() {
    let npc = Character {
        npc: true,
        ..Default::default()
    };
    assert_eq!(pointer(under(&npc, 12.0)), shown(Kind::Talk, true));
    let vendor = Character {
        vendor: true,
        ..npc.clone()
    };
    assert_eq!(pointer(under(&vendor, 25.0)), shown(Kind::Vendor, false));

    let mob = Character {
        id: -3,
        ..Default::default()
    };
    let enemy = |gap| Under {
        enemy: true,
        ..under(&mob, gap)
    };
    assert_eq!(pointer(enemy(14.0)), shown(Kind::Attack, true));
    assert_eq!(pointer(enemy(16.0)), shown(Kind::Attack, false));
    assert_eq!(pointer(under(&mob, 5.0)), None, "one you can't fight");
}

#[test]
fn each_cursor_has_a_32_point_image_made_once() {
    for kind in [
        Kind::Attack,
        Kind::Gather,
        Kind::Loot,
        Kind::Talk,
        Kind::Use,
        Kind::Vendor,
    ] {
        for near in [true, false] {
            let a = image(Pointer { kind, near });
            assert_eq!(a.size, [32, 32]);
            assert_eq!(a.rgba.len(), 32 * 32 * 4);
            assert!(Arc::ptr_eq(&a.rgba, &image(Pointer { kind, near }).rgba));
        }
    }
    let near = image(Pointer {
        kind: Kind::Loot,
        near: true,
    });
    let far = image(Pointer {
        kind: Kind::Loot,
        near: false,
    });
    assert_ne!(near.rgba, far.rgba);
}
