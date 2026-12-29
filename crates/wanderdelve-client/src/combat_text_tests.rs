use std::sync::Arc;

use wanderdelve_protocol::messages::{
    AppearFromServer, Character, HitFromServer, ServerMessage, WelcomeFromServer,
};
use wanderdelve_rules::combat::{Ability, Class, Status};

use crate::combat_text::{hit_line, hit_words};
use crate::hud::Book;
use crate::scene::Scene;

fn book() -> Book {
    Book::of(&[Arc::new(Class {
        id: "mage".into(),
        abilities: vec![Ability {
            id: "bolt".into(),
            name: "Fire Bolt".into(),
            ..Default::default()
        }],
        statuses: vec![Status {
            id: "burn".into(),
            name: "Burning".into(),
            ..Default::default()
        }],
        ..Default::default()
    })])
}

fn hit(effect: &str, amount: f64) -> HitFromServer {
    HitFromServer {
        from: 1,
        on: 2,
        class: "mage".into(),
        ability: "bolt".into(),
        effect: effect.into(),
        amount,
        ..Default::default()
    }
}

fn scene() -> Scene {
    let mut scene = Scene::default();
    let named = |id, name: &str| Character {
        id,
        name: name.into(),
        ..Default::default()
    };
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: named(1, "Ada"),
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(2, "Wolf"),
    }));
    scene
}

#[test]
fn a_hit_reads_as_what_it_did() {
    let book = book();
    let words = |h: HitFromServer| hit_words(&h, &book);
    assert_eq!(words(hit("damage", 12.4)), Some(("12".into(), "damage")));
    let crit = HitFromServer {
        crit: true,
        blocked: true,
        absorbed: 3.0,
        ..hit("damage", 9.0)
    };
    assert_eq!(words(crit), Some(("9! blocked (3 absorbed)".into(), "damage")));
    let missed = HitFromServer {
        missed: true,
        avoided: "dodge".into(),
        ..hit("damage", 0.0)
    };
    assert_eq!(words(missed), Some(("dodge".into(), "miss")));
    let overheal = HitFromServer {
        overhealed: 10.0,
        ..hit("heal", 10.0)
    };
    assert_eq!(words(overheal), None);
    assert_eq!(words(hit("heal", 7.0)), Some(("+7".into(), "heal")));
    let status = HitFromServer {
        status: "burn".into(),
        ..hit("status", 0.0)
    };
    assert_eq!(words(status), Some(("Burning".into(), "status")));
    let stopped = HitFromServer {
        stopped: "bolt".into(),
        ..hit("damage", 0.0)
    };
    assert_eq!(words(stopped), Some(("Fire Bolt interrupted".into(), "status")));
}

#[test]
fn a_hits_line_says_who_used_what_on_whom() {
    let (book, scene) = (book(), scene());
    let line = |h: HitFromServer| hit_line(&h, &scene, &book).map(|(text, _)| text);
    assert_eq!(
        line(hit("damage", 12.0)),
        Some("you: Fire Bolt on Wolf: 12".into())
    );
    let auto = HitFromServer {
        from: 2,
        on: 1,
        ability: String::new(),
        ..hit("damage", 4.0)
    };
    assert_eq!(line(auto), Some("Wolf: attack on you: 4".into()));
    let tick = HitFromServer {
        ticked: "burn".into(),
        on: 9,
        ..hit("damage", 3.0)
    };
    assert_eq!(line(tick), Some("you: Burning ticks on someone: 3".into()));
    let drown = HitFromServer {
        from: 0,
        on: 1,
        environment: "drowning".into(),
        ..hit("damage", 6.0)
    };
    assert_eq!(
        hit_line(&drown, &scene, &book),
        Some(("You're drowning, and take 6 damage.".into(), "status"))
    );
    let lava = HitFromServer {
        environment: "lava".into(),
        ..drown.clone()
    };
    assert_eq!(
        hit_line(&lava, &scene, &book),
        Some(("The lava burns you for 6 damage.".into(), "status"))
    );
    let fall = HitFromServer {
        environment: "falling".into(),
        ..drown
    };
    assert_eq!(
        hit_line(&fall, &scene, &book),
        Some(("You fall, and take 6 damage.".into(), "status"))
    );
}

#[test]
fn a_hit_floats_its_words_over_who_it_landed_on_for_a_while() {
    use crate::combat_text::Floats;
    let book = book();
    let mut floats = Floats::default();
    floats.hit(&hit("damage", 12.0), &book, 1.0);
    let tick = HitFromServer {
        ticked: "burn".into(),
        ..hit("damage", 3.0)
    };
    floats.hit(&tick, &book, 1.5);
    let overheal = HitFromServer {
        overhealed: 5.0,
        ..hit("heal", 5.0)
    };
    floats.hit(&overheal, &book, 1.5);
    let drown = HitFromServer {
        environment: "drowning".into(),
        ..hit("damage", 6.0)
    };
    floats.hit(&drown, &book, 1.5);
    floats.hit(
        &HitFromServer {
            environment: "falling".into(),
            ..hit("damage", 40.0)
        },
        &book,
        1.5,
    );
    let shown: Vec<(&str, bool, usize)> = floats
        .floats
        .iter()
        .map(|f| (f.text.as_str(), f.tick, f.shift))
        .collect();
    assert_eq!(shown, [("12", false, 0), ("3", true, 1), ("40", false, 2)]);
    floats.age(2.3);
    assert_eq!(floats.floats.len(), 2);
    floats.age(3.0);
    assert!(floats.floats.is_empty());
}
