use wanderdelve_protocol::messages::{
    AppearFromServer, AttackingFromServer, Character, MovedFromServer, PickClassFromServer, QueuedFromServer,
    ServerMessage, SnapshotFromServer, VanishFromServer, WelcomeFromServer,
};

use crate::scene::Scene;

fn named(id: i64, name: &str) -> Character {
    Character {
        id,
        name: name.into(),
        ..Default::default()
    }
}

fn welcomed() -> Scene {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::PickClass(PickClassFromServer {
        classes: vec!["warrior".into()],
    }));
    assert_eq!(scene.classes, ["warrior"]);
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: named(1, "Ada"),
        ..Default::default()
    }));
    scene
}

#[test]
fn a_welcome_is_you_and_ends_picking_a_class() {
    let scene = welcomed();
    assert_eq!(scene.you, Some(named(1, "Ada")));
    assert!(scene.classes.is_empty());
}

#[test]
fn others_come_move_and_go_and_you_are_never_among_them() {
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![named(1, "Ada"), named(2, "Bob")],
    }));
    assert_eq!(scene.near.keys().collect::<Vec<_>>(), [&2]);
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(3, "Cy"),
    }));
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(1, "Ada"),
    }));
    assert_eq!(scene.near.keys().collect::<Vec<_>>(), [&2, &3]);

    for id in [1, 3] {
        scene.hear(&ServerMessage::Moved(MovedFromServer {
            id,
            at: [1.0, 2.0, 3.0],
            yaw: 0.5,
            ..Default::default()
        }));
    }
    assert_eq!(scene.you.as_ref().unwrap().at, [1.0, 2.0, 3.0]);
    assert_eq!(scene.near[&3].yaw, 0.5);

    scene.hear(&ServerMessage::Vanish(VanishFromServer { id: 2 }));
    assert_eq!(scene.near.keys().collect::<Vec<_>>(), [&3]);
}

#[test]
fn units_health_level_absorb_and_target_keep_up_with_the_server() {
    use wanderdelve_protocol::messages::{
        AbsorbFromServer, HealthFromServer, LevelFromServer, TargetedFromServer,
    };
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(2, "Bob"),
    }));
    scene.hear(&ServerMessage::Health(HealthFromServer {
        id: 2,
        health: 40.0,
        max_health: 90.0,
    }));
    scene.hear(&ServerMessage::Level(LevelFromServer { id: 1, level: 7 }));
    scene.hear(&ServerMessage::Absorb(AbsorbFromServer { id: 2, absorb: 12.0 }));
    scene.hear(&ServerMessage::Targeted(TargetedFromServer { id: 1, target: 2 }));
    let bob = scene.unit(2).unwrap();
    assert_eq!((bob.health, bob.max_health, bob.absorb), (40.0, 90.0, 12.0));
    let you = scene.unit(1).unwrap();
    assert_eq!((you.level, you.target), (7, 2));
}

#[test]
fn someone_is_shown_using_something_while_the_server_says_they_are() {
    use wanderdelve_protocol::messages::UsingFromServer;
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(2, "Bob"),
    }));
    for id in [1, 2] {
        for using in [true, false] {
            scene.hear(&ServerMessage::Using(UsingFromServer { id, using }));
            assert_eq!(scene.unit(id).unwrap().using, using);
        }
    }
}

#[test]
fn someone_is_stealthed_while_the_server_says_theyre_seen_in_it() {
    use wanderdelve_protocol::messages::StealthFromServer;
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(2, "Bob"),
    }));
    for id in [1, 2] {
        for (shown, kept) in [("seen", "seen"), ("none", "")] {
            scene.hear(&ServerMessage::Stealth(StealthFromServer {
                id,
                shown: shown.into(),
            }));
            assert_eq!(scene.unit(id).unwrap().stealth, kept);
        }
    }
}

#[test]
fn statuses_come_change_and_go_and_run_down() {
    use wanderdelve_protocol::messages::{StatusChangedFromServer, StatusGoneFromServer, StatusOnFromServer};
    let mut scene = welcomed();
    scene.advance(10.0);
    scene.hear(&ServerMessage::StatusOn(StatusOnFromServer {
        id: 1,
        status: "burning".into(),
        from: 2,
        class: "mage".into(),
        stacks: 1,
        lasts: 8.0,
    }));
    scene.advance(13.0);
    let burning = scene.unit(1).unwrap().statuses[0].clone();
    assert_eq!(scene.left(1, &burning), Some(5.0));
    scene.hear(&ServerMessage::StatusChanged(StatusChangedFromServer {
        id: 1,
        status: "burning".into(),
        from: 2,
        stacks: 3,
        lasts: 8.0,
    }));
    scene.advance(14.0);
    let burning = scene.unit(1).unwrap().statuses[0].clone();
    assert_eq!((burning.stacks, scene.left(1, &burning)), (3, Some(7.0)));
    scene.hear(&ServerMessage::StatusGone(StatusGoneFromServer {
        id: 1,
        status: "burning".into(),
        from: 2,
    }));
    assert!(scene.unit(1).unwrap().statuses.is_empty());
}

#[test]
fn dying_lying_dead_and_letting_go() {
    use wanderdelve_protocol::messages::{DeathFromServer, DiedFromServer};
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Died(DiedFromServer {
        id: 1,
        yielded: false,
    }));
    assert!(scene.unit(1).unwrap().dead);
    scene.advance(5.0);
    scene.hear(&ServerMessage::Death(DeathFromServer {
        state: "dead".into(),
        corpse: None,
        release_in: 300.0,
    }));
    scene.advance(65.0);
    assert_eq!(scene.release_in(), Some(240.0));
    scene.hear(&ServerMessage::Death(DeathFromServer {
        state: "ghost".into(),
        ..Default::default()
    }));
    let you = scene.unit(1).unwrap();
    assert!(you.ghost && !you.dead);
    assert_eq!(scene.release_in(), None);
}

#[test]
fn your_party_and_how_its_members_are_keep_up_with_the_server() {
    use wanderdelve_protocol::messages::{PartyFromServer, PartyMember, PartyStatusFromServer};
    let member = |id, name: &str| PartyMember {
        id,
        name: name.into(),
        online: true,
        ..PartyMember::default()
    };
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Party(PartyFromServer {
        leader: 1,
        members: vec![member(1, "Ada"), member(2, "Bob"), member(3, "Cy")],
        ..Default::default()
    }));
    for id in [2, 3] {
        scene.hear(&ServerMessage::PartyStatus(PartyStatusFromServer {
            id,
            health: 10.0,
            ..Default::default()
        }));
    }
    assert_eq!(scene.party_status.len(), 2);
    scene.hear(&ServerMessage::Party(PartyFromServer {
        leader: 1,
        members: vec![member(1, "Ada"), member(2, "Bob")],
        ..Default::default()
    }));
    assert_eq!(scene.party_status.keys().copied().collect::<Vec<_>>(), vec![2]);
    scene.hear(&ServerMessage::Party(PartyFromServer::default()));
    assert!(scene.party.is_none() && scene.party_status.is_empty());
}

#[test]
fn your_bars_cooldowns_lockouts_and_global_cooldown_keep_up_with_the_server() {
    use wanderdelve_protocol::messages::{
        BarsFromServer, CooldownFromServer, LockoutFromServer, UsedFromServer,
    };
    let mut scene = welcomed();
    scene.advance(10.0);
    scene.hear(&ServerMessage::Bars(BarsFromServer {
        bars: vec![vec!["smite".into()]],
        phone: false,
    }));
    scene.hear(&ServerMessage::Cooldown(CooldownFromServer {
        ability: "smite".into(),
        seconds: 6.0,
    }));
    scene.hear(&ServerMessage::Lockout(LockoutFromServer {
        school: "holy".into(),
        seconds: 4.0,
    }));
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 1,
        gcd: 1.5,
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 2,
        gcd: 9.0,
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Bars(BarsFromServer {
        bars: vec![vec!["heal".into()]],
        phone: true,
    }));
    assert_eq!(scene.bars, Some(vec![vec!["smite".to_string()]]));
    assert_eq!(scene.phone_bars, Some(vec![vec!["heal".to_string()]]));
    assert_eq!(scene.cooldowns["smite"], (10.0, 16.0));
    assert_eq!(scene.lockouts["holy"], (10.0, 14.0));
    assert_eq!(scene.gcd, (10.0, 11.5));
    scene.hear(&ServerMessage::Cooldown(CooldownFromServer {
        ability: "smite".into(),
        seconds: 0.0,
    }));
    assert!(scene.cooldowns.is_empty());
}

#[test]
fn your_cast_bar_fills_a_channel_drains_and_stopping_ends_it() {
    use wanderdelve_protocol::messages::{Channel, StoppedFromServer, UsedFromServer};
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 1,
        ability: "smite".into(),
        cast_time: 2.0,
        ..Default::default()
    }));
    scene.advance(0.5);
    assert_eq!(scene.cast_share(), Some(0.25));
    scene.advance(2.5);
    assert_eq!(scene.cast_share(), None);
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 1,
        ability: "drain".into(),
        channel: Some(Channel {
            duration: 4.0,
            ..Default::default()
        }),
        ..Default::default()
    }));
    scene.advance(3.5);
    assert_eq!(scene.cast_share(), Some(0.75));
    scene.hear(&ServerMessage::Stopped(StoppedFromServer { id: 2 }));
    assert!(scene.casting.is_some());
    scene.hear(&ServerMessage::Stopped(StoppedFromServer { id: 1 }));
    assert_eq!(scene.cast_share(), None);
}

#[test]
fn a_push_back_lengthens_your_cast_and_shortens_your_channel() {
    use wanderdelve_protocol::messages::{Channel, PushedBackFromServer, UsedFromServer};
    let mut scene = welcomed();
    let push = ServerMessage::PushedBack(PushedBackFromServer { id: 1, seconds: 0.5 });
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 1,
        ability: "smite".into(),
        cast_time: 2.0,
        ..Default::default()
    }));
    scene.advance(0.5);
    scene.hear(&push);
    scene.hear(&push);
    assert_eq!(scene.cast_share(), Some(1.0 / 6.0));
    scene.advance(2.9);
    assert!(scene.cast_share().is_some(), "ended before its pushed 3 s");
    scene.advance(3.1);
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 1,
        ability: "drain".into(),
        channel: Some(Channel {
            duration: 4.0,
            ..Default::default()
        }),
        ..Default::default()
    }));
    scene.advance(4.1);
    scene.hear(&push);
    scene.hear(&push);
    let share = scene.cast_share().unwrap();
    assert!(
        (share - 2.0 / 3.0).abs() < 1e-5,
        "a third through a channel cut to 3 s: {share}"
    );
}

#[test]
fn a_hit_leaves_who_it_lands_on_with_its_health() {
    use wanderdelve_protocol::messages::HitFromServer;
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Hit(HitFromServer {
        from: 2,
        on: 1,
        effect: "damage".into(),
        amount: 12.0,
        health: 88.0,
        max_health: 100.0,
        ..Default::default()
    }));
    let you = scene.unit(1).unwrap();
    assert_eq!((you.health, you.max_health), (88.0, 100.0));
}

#[test]
fn a_unit_is_drawn_where_walking_eases_it_or_else_where_the_server_put_it() {
    let mut scene = welcomed();
    let mut bob = named(2, "Bob");
    bob.at = [1.0, 2.0, 3.0];
    assert_eq!(scene.shown_at(&bob), [1.0, 2.0, 3.0]);
    scene.shown.insert(2, [4.0, 5.0, 6.0]);
    assert_eq!(scene.shown_at(&bob), [4.0, 5.0, 6.0]);
}

#[test]
fn your_focus_is_your_target_till_its_unit_goes() {
    use wanderdelve_protocol::messages::DiedFromServer;
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![named(2, "Bob"), named(-5, "Wolf")],
    }));
    scene.toggle_focus();
    assert_eq!(scene.focus, 0, "no target, no focus");
    let target = |scene: &mut Scene, id| scene.you.as_mut().unwrap().target = id;
    target(&mut scene, -5);
    scene.toggle_focus();
    assert_eq!(scene.focus, -5);
    target(&mut scene, 2);
    assert_eq!(scene.focus, -5, "it stays as you target others");
    target(&mut scene, -5);
    scene.toggle_focus();
    assert_eq!(scene.focus, 0, "focusing your focus clears it");
    // A player stays through dying; a mob goes, and anyone going out of sight.
    target(&mut scene, 2);
    scene.toggle_focus();
    scene.hear(&ServerMessage::Died(DiedFromServer {
        id: 2,
        ..Default::default()
    }));
    assert_eq!(scene.focus, 2);
    assert!(scene.unit(2).unwrap().dead, "the death's still heard");
    scene.hear(&ServerMessage::Vanish(VanishFromServer { id: 2 }));
    assert_eq!(scene.focus, 0);
    assert!(scene.unit(2).is_none());
    target(&mut scene, -5);
    scene.toggle_focus();
    scene.hear(&ServerMessage::Died(DiedFromServer {
        id: -5,
        ..Default::default()
    }));
    assert_eq!(scene.focus, 0);
}

#[test]
fn the_scene_keeps_what_waits_to_fire_and_who_you_auto_attack() {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Queued(QueuedFromServer {
        ability: "smite".into(),
    }));
    scene.hear(&ServerMessage::Attacking(AttackingFromServer { target: -4 }));
    assert_eq!((scene.queued.as_str(), scene.attacking), ("smite", -4));
    scene.hear(&ServerMessage::Queued(QueuedFromServer::default()));
    scene.hear(&ServerMessage::Attacking(AttackingFromServer::default()));
    assert_eq!((scene.queued.as_str(), scene.attacking), ("", 0));
}

#[test]
fn you_let_go_of_a_target_far_from_where_you_are_now_not_where_you_came_in() {
    let mut scene = welcomed();
    let mut fox = named(-2, "Fox");
    fox.at = [1000.0, 0.0, 0.0];
    scene.hear(&ServerMessage::Appear(AppearFromServer { character: fox }));
    assert!(scene.lets_go(-2), "a thousand feet off");
    scene.stand_at([990.0, 0.0, 0.0]);
    assert!(!scene.lets_go(-2), "beside it");
    scene.stand_at([700.0, 0.0, 0.0]);
    assert!(scene.lets_go(-2), "walked off");
    assert!(scene.lets_go(-9), "gone");
    assert!(!scene.lets_go(0), "no target");
}

#[test]
fn an_ability_you_pressed_says_whether_it_went_off_for_a_moment() {
    use crate::scene::Answer;
    use wanderdelve_protocol::messages::{RefusedFromServer, UsedFromServer};
    let mut scene = welcomed();
    scene.advance(10.0);
    let used = |id, cast_time| {
        ServerMessage::Used(UsedFromServer {
            id,
            ability: "smite".into(),
            cast_time,
            ..Default::default()
        })
    };
    assert_eq!(scene.answer_to("smite"), None);
    scene.answered("smite", Answer::Pressed);
    assert_eq!(scene.answer_to("smite"), Some((Answer::Pressed, 1.0)));
    scene.hear(&used(2, 0.0));
    assert_eq!(
        scene.answer_to("smite").unwrap().0,
        Answer::Pressed,
        "someone else's"
    );
    // It goes off, though it starts no global cooldown.
    scene.hear(&used(1, 2.0));
    assert_eq!(scene.answer_to("smite"), Some((Answer::Went, 1.0)));
    assert!(scene.casting_now("smite") && !scene.casting_now("heal"));
    scene.advance(11.0);
    assert_eq!(scene.answer_to("smite"), None, "only for a moment");
    assert!(scene.casting_now("smite"), "and lit while it's cast");
    scene.advance(12.5);
    assert!(!scene.casting_now("smite"));
    let refused = |ability: &str| {
        ServerMessage::Refused(RefusedFromServer {
            ability: ability.into(),
            why: "out of range".into(),
        })
    };
    scene.hear(&refused("smite"));
    assert_eq!(scene.answer_to("smite").unwrap().0, Answer::Refused);
    scene.hear(&refused(""));
    assert_eq!(scene.answer_to(""), None);
    // Attack says as much as it starts, and nothing as it stops.
    scene.hear(&ServerMessage::Attacking(AttackingFromServer { target: -4 }));
    assert_eq!(scene.answer_to(crate::bars::ATTACK).unwrap().0, Answer::Went);
    scene.advance(14.0);
    scene.hear(&ServerMessage::Attacking(AttackingFromServer::default()));
    assert_eq!(scene.answer_to(crate::bars::ATTACK), None);
}

#[test]
fn a_units_size_keeps_up_with_its_statuses() {
    use wanderdelve_protocol::messages::SizeFromServer;
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(2, "Bob"),
    }));
    for (id, size) in [(1, 0.5), (2, 1.3)] {
        scene.hear(&ServerMessage::Size(SizeFromServer { id, size }));
    }
    assert_eq!(scene.you.as_ref().unwrap().size, 0.5);
    assert_eq!(scene.near[&2].size, 1.3);
}

#[test]
fn a_form_from_a_status_is_kept_over_a_units_own_look_till_it_ends() {
    use wanderdelve_protocol::messages::LookFromServer;
    let mut scene = welcomed();
    let mut bob = named(2, "Bob");
    bob.look = serde_json::json!({"body": "people"});
    scene.hear(&ServerMessage::Appear(AppearFromServer { character: bob }));
    let newt = serde_json::json!({"body": "lizard", "scale": 0.5});
    scene.hear(&ServerMessage::Look(LookFromServer {
        id: 2,
        look: newt.clone(),
    }));
    assert_eq!(
        (&scene.near[&2].form, &scene.near[&2].look["body"]),
        (&newt, &serde_json::json!("people"))
    );
    scene.hear(&ServerMessage::Look(LookFromServer {
        id: 2,
        look: serde_json::Value::Null,
    }));
    assert!(scene.near[&2].form.is_null(), "back to its own");
}
