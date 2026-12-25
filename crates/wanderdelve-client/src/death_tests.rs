use wanderdelve_protocol::messages::{
    Character, Corpse, DeathFromServer, GraveyardsFromServer, NamedSpot, ResurrectOfferFromServer,
    ServerMessage, WelcomeFromServer,
};

use crate::death::{Body, Panel, body, clock};
use crate::portals::Portal;
use crate::scene::Scene;

/// The panel for you standing at `at` on the continent your body's on.
fn panel(scene: &Scene, at: [f64; 3]) -> Option<Panel> {
    crate::death::panel(scene, at, body(scene, "", &[], at).as_ref())
}

fn dying(state: &str, corpse: Option<[f64; 3]>) -> Scene {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            ..Default::default()
        },
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Graveyards(GraveyardsFromServer {
        graveyards: vec![NamedSpot {
            id: "g".into(),
            name: "Chapel".into(),
            at: [500.0, 0.0, 0.0],
        }],
    }));
    scene.hear(&ServerMessage::Death(DeathFromServer {
        state: state.into(),
        corpse: corpse.map(|at| Corpse {
            at,
            ..Default::default()
        }),
        release_in: 90.0,
    }));
    scene
}

#[test]
fn a_clock_shows_minutes_and_seconds() {
    assert_eq!(clock(0.0), "0:00");
    assert_eq!(clock(61.2), "1:02");
    assert_eq!(clock(-4.0), "0:00");
}

#[test]
fn lying_dead_you_can_release_your_spirit_in_time() {
    assert_eq!(panel(&dying("alive", None), [0.0; 3]), None);
    let mut scene = dying("dead", None);
    scene.advance(30.0);
    let shown = panel(&scene, [0.0; 3]).unwrap();
    assert!(shown.release && !shown.quiet());
    assert_eq!(shown.line, "You died. You'll release your spirit in 1:00.");
}

#[test]
fn a_ghost_comes_back_near_its_body_or_by_a_spirit_healer() {
    let scene = dying("ghost", Some([100.0, 0.0, 0.0]));
    let far = panel(&scene, [300.0, 0.0, 0.0]).unwrap();
    assert!(far.quiet(), "nothing to do away from its body");
    assert_eq!(far.line, "Your body is 200 ft away.");
    let near = panel(&scene, [10.0, 0.0, 0.0]).unwrap();
    assert!(near.can_resurrect && !near.quiet());
    assert!(panel(&scene, [490.0, 0.0, 0.0]).unwrap().healer);
}

#[test]
fn a_ghost_well_above_or_below_its_body_is_told_so_and_cant_come_back_there() {
    let scene = dying("ghost", Some([100.0, 0.0, 0.0]));
    let line = |at: [f64; 3]| {
        let shown = panel(&scene, at).unwrap();
        assert!(!shown.can_resurrect, "at {at:?}");
        shown.line
    };
    assert_eq!(line([100.0, 200.0, 0.0]), "Your body is 200 ft below you.");
    assert_eq!(line([110.0, -150.0, 0.0]), "Your body is 150 ft above you.");
    assert_eq!(
        line([0.0, 90.0, 0.0]),
        "Your body is 100 ft away and 90 ft below you."
    );
    assert_eq!(line([300.0, 10.0, 0.0]), "Your body is 200 ft away.");
    assert!(panel(&scene, [100.0, 100.0, 0.0]).unwrap().can_resurrect);
}

#[test]
fn an_offer_to_bring_you_back_shows_until_it_runs_out_or_you_live() {
    let mut scene = dying("dead", None);
    scene.hear(&ServerMessage::ResurrectOffer(ResurrectOfferFromServer {
        from: 2,
        name: "Bob".into(),
        expires_in: 60.0,
    }));
    scene.advance(5.0);
    assert_eq!(
        panel(&scene, [0.0; 3]).unwrap().offer.as_deref(),
        Some("Bob wants to bring you back to life (0:55).")
    );
    scene.advance(61.0);
    assert_eq!(panel(&scene, [0.0; 3]).unwrap().offer, None);
    scene.hear(&ServerMessage::ResurrectOffer(ResurrectOfferFromServer {
        from: 2,
        name: "Bob".into(),
        expires_in: 60.0,
    }));
    scene.hear(&ServerMessage::Death(DeathFromServer {
        state: "alive".into(),
        ..Default::default()
    }));
    assert!(scene.offer.is_none());
}

#[test]
fn a_ghost_outside_is_shown_the_portal_to_its_body() {
    let mut scene = dying("ghost", Some([100.0, 0.0, 0.0]));
    if let Some((death, _)) = &mut scene.death {
        death.corpse.as_mut().unwrap().continent = "cellar~18".into();
    }
    let portal = |x: f64, place: &str, to: &str| Portal {
        id: "door".into(),
        shut: None,
        dormant: false,
        pattern: Default::default(),
        color: wanderdelve_world::dungeons::Color([0, 0, 0]),
        inward: false,
        clock: 0.0,
        still: 0.0,
        end: wanderdelve_world::dungeons::End::new([x, 0.0, 0.0], 0.0),
        place: place.into(),
        to: to.into(),
    };
    let portals = [
        portal(110.0, "attic", "The Attic"),
        portal(900.0, "cellar", "The Cellar"),
        portal(400.0, "cellar", "The Cellar"),
    ];
    let at = [100.0, 0.0, 0.0];
    let shown = |key: &str, portals: &[Portal]| {
        let body = body(&scene, key, portals, at);
        (crate::death::panel(&scene, at, body.as_ref()).unwrap(), body)
    };
    let (outside, found) = shown("main", &portals);
    assert_eq!(
        outside.line,
        "Your body is in The Cellar. Walk into its portal, 300 ft away, to come back to life."
    );
    assert!(
        !outside.can_resurrect,
        "though it lies at the same place in there"
    );
    assert!(matches!(found, Some(Body::Through { door, .. }) if door[0] == 400.0));
    let (inside, _) = shown("cellar~18", &[]);
    assert!(inside.can_resurrect);
    let (another, _) = shown("cellar~19", &[]);
    assert_eq!(another.line, "Your body is far away.");
}
