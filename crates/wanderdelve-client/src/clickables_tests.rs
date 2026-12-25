//! What a right-click uses, which is under the pointer and how near you have to be, and the glow.

use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_nav::SeenBy;
use wanderdelve_protocol::messages::{
    FishingFromServer, GatherNode, LadderSpot, LootableSpot, Mailbox, PoolObject, QuestObject, ReadableSpot,
    ShownProfession,
};
use wanderdelve_render::Camera;

use crate::clickables::{Clickable, Does, LADDER_REACH_FT, Seats, Standing, Stands, clickables, under};
use crate::cursors::Kind;
use crate::loot::Loot;
use crate::mail::Mail;
use crate::objects::Objects;
use crate::professions::Crafts;

fn quest(key: &str, at: [f64; 2]) -> QuestObject {
    QuestObject {
        key: key.into(),
        label: "Cut the rush".into(),
        at,
        reach: 18.0,
        ..Default::default()
    }
}

fn node(key: &str, profession: &str) -> GatherNode {
    GatherNode {
        key: key.into(),
        name: "Sage".into(),
        profession: profession.into(),
        reach: 18.0,
        ..Default::default()
    }
}

#[test]
fn each_says_what_a_right_click_does_and_only_your_quests_glow() {
    let objects = Objects {
        quest: vec![quest("q", [1.0, 2.0])],
        readables: vec![ReadableSpot {
            key: "read:1".into(),
            at: [3.0, 4.0],
        }],
        ..Default::default()
    };
    let crafts = Crafts {
        professions: vec![ShownProfession {
            id: "herbalism".into(),
            ..Default::default()
        }],
        nodes: vec![node("n", "herbalism"), node("vein", "mining")],
        fishing: Some(FishingFromServer {
            at: Some([5.0, 6.0, 7.0]),
            bite: true,
        }),
        ..Default::default()
    };
    let mut loot = Loot::default();
    loot.spots = vec![LootableSpot {
        key: "loot:1".into(),
        at: [0.0, 0.0],
    }];
    let mail = Mail {
        mailboxes: vec![Mailbox {
            key: "mailbox:0".into(),
            at: [0.0, 0.0],
        }],
        unread: 2,
        ..Default::default()
    };
    let all = clickables(&objects, &crafts, &loot, &mail, &[]);
    let said: Vec<(Does, Option<Kind>, &str, bool)> = all
        .iter()
        .map(|c| (c.does.clone(), c.pointer, &*c.words, c.glows))
        .collect();
    let uses = |key: &str| Does::Use(key.into());
    assert_eq!(
        said,
        [
            (Does::Reel, Some(Kind::Use), "Reel in: a bite!", false),
            (Does::Loot("loot:1".into()), Some(Kind::Loot), "Loot", false),
            (uses("read:1"), Some(Kind::Use), "Read", false),
            (uses("q"), Some(Kind::Use), "Cut the rush", true),
            (uses("n"), Some(Kind::Gather), "Gather Sage", false),
            (uses("vein"), None, "Gather Sage", false),
            (uses("mailbox:0"), Some(Kind::Use), "Check mail (2 unread)", false),
        ]
    );
}

fn ground() -> Ground {
    let set = wanderdelve_source::testing::fixture_set();
    let source =
        wanderdelve_world::source::Source::package(set, wanderdelve_source::testing::FIXTURE).unwrap();
    Ground::of(Arc::new(source), "main")
}

#[test]
fn each_stands_where_its_object_does() {
    let ground = Arc::new(ground());
    let placed = (0..4)
        .flat_map(|x| (0..4).map(move |z| (x, z)))
        .find_map(|(x, z)| ground.things_in_tile(x, z).unwrap().into_iter().next())
        .expect("something placed");
    let objects = Objects {
        quest: vec![
            quest("placed", [placed.x, placed.z]),
            quest("pooled", [placed.x + 20.0, placed.z]),
            quest("far", [placed.x + 900.0, placed.z]),
        ],
        pooled: vec![PoolObject {
            key: "pooled".into(),
            r#type: placed.kind.clone(),
            at: [placed.x + 20.0, placed.z],
            y: Some(70.0),
            scale: 1.0,
            ..Default::default()
        }],
        ..Default::default()
    };
    let all = clickables(
        &objects,
        &Crafts::default(),
        &Loot::default(),
        &Mail::default(),
        &[],
    );
    let you = [placed.x, placed.bottom, placed.z];
    let ground = SeenBy {
        ground,
        flags: Some(Arc::default()),
    };
    let mut seats = Seats::default();
    let standing = seats.stand(all.clone(), &ground, you);
    assert_eq!(standing.len(), 2, "one 900 ft off is out of sight");
    assert!((standing[0].middle[1] - (placed.bottom + placed.height / 2.0)).abs() < 1e-9);
    assert!(standing[1].middle[1] > 70.0, "at its own height");
    assert!(standing[0].near(you) && !standing[1].near(you));
    assert_eq!(seats.stand(all, &ground, you), standing, "the same once kept");
}

fn standing(key: &str, middle: [f64; 3]) -> Standing {
    Standing {
        clickable: Clickable {
            does: Does::Use(key.into()),
            pointer: Some(Kind::Use),
            words: String::new(),
            at: [middle[0], middle[2]],
            stands: Stands::Placed,
            reach: 15.0,
            glows: key != "plain",
            mark: None,
        },
        middle,
        height: 2.0,
    }
}

/// Looking along -z from 5 ft up.
fn camera() -> Camera {
    Camera {
        at: glam::Vec3::new(0.0, 5.0, 0.0),
        heading: 180.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    }
}

#[test]
fn the_pointer_picks_the_nearest_thing_in_its_size_on_screen() {
    let camera = camera();
    let ahead = camera.at + camera.forward() * 20.0;
    let aside = ahead + camera.forward().cross(glam::Vec3::Y) * 4.0;
    let beyond = camera.at + camera.forward() * 250.0;
    let behind = camera.at - camera.forward() * 20.0;
    let at = |v: glam::Vec3| v.as_dvec3().to_array();
    let things = [standing("ahead", at(ahead)), standing("aside", at(aside))];
    let pick = |things: &[Standing], x: f32, y: f32| {
        under(things, &camera, [100.0, 50.0], [600.0, 600.0], [x, y]).map(|(s, _)| s.clickable.does.clone())
    };
    let uses = |key: &str| Some(Does::Use(key.into()));
    assert_eq!(pick(&things, 400.0, 350.0), uses("ahead"));
    assert_eq!(pick(&things, 500.0, 350.0), uses("aside"));
    assert_eq!(pick(&things, 400.0, 600.0), None);
    let out = [standing("beyond", at(beyond)), standing("behind", at(behind))];
    assert_eq!(pick(&out, 400.0, 350.0), None, "too far off, or behind you");
}

#[test]
fn a_bobber_dips_and_ripples_at_a_bite() {
    let shapes = |bite| crate::bobber::shapes([10.0, 3.0, 0.0], bite, [0.0; 3], 0.2);
    assert_eq!((shapes(false).len(), shapes(true).len()), (3, 4));
    let float = |bite: bool| shapes(bite)[0].look.model[3][1];
    assert!(float(true) < float(false));
}

#[test]
#[ignore = "needs a GPU"]
fn a_bobber_shows_in_the_world() {
    use wanderdelve_render::{Gpu, Offscreen, Renderer};
    let gpu = Gpu::headless().unwrap();
    let camera = camera();
    let camera = Camera {
        at: camera.at + glam::Vec3::Y * 400.0,
        ..camera
    };
    let mut renderer = Renderer::new(&gpu);
    let mut draw = |shapes: Vec<wanderdelve_render::shapes::Shape>, name: &str| {
        renderer.shapes = Some(Arc::new(std::sync::Mutex::new(shapes)));
        let picture = Offscreen::new(&gpu, 300, 300);
        renderer.draw(&gpu, &camera, &picture.view(), (300, 300));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let middle = (camera.at + camera.forward() * 8.0).as_dvec3().to_array();
    let side = draw(crate::bobber::shapes(middle, true, middle, 0.2), "bobber");
    assert!(
        side.pixels().any(|p| p.0[0] > 150 && p.0[2] < 80),
        "its red float"
    );
}

/// Flat ground with a note 3 ft south of (100, 100), there for those without the flag `read`, and
/// a wall over the way south that's there for the same ones.
fn note_and_wall() -> (tempfile::TempDir, Arc<Ground>) {
    use wanderdelve_source::testing::{bare, own_kind, set_with};
    let mut world = bare();
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, wanderdelve_source::Chunk::flat(40));
    for (kind, id, z, size) in [
        ("note0001", "objnote1", 103.0, [1.0, 1.0, 1.0]),
        ("wall0001", "objwall1", 110.0, [20.0, 12.0, 1.0]),
    ] {
        let mut p = wanderdelve_source::placements::Placement::new(kind, 100.0, z);
        (p.by_hand, p.id) = (true, Some(id.into()));
        let settings = serde_json::json!({"present": {"unless": ["read"]}});
        p.settings = settings.as_object().cloned();
        let land = world.lands.get_mut("main").unwrap();
        land.placements.add(p).unwrap();
        let recipe = serde_json::json!({"footprint": {"rect": [size[0], size[2]]}, "height": size[1], "sink": 0,
            "solid": {"pieces": [{"type": "box", "size": size, "at": [0, size[1] / 2.0, 0], "turn": [0, 0, 0]}]}});
        own_kind(&mut world, kind, recipe);
    }
    let (dir, _, set) = set_with(&mut world);
    let source = wanderdelve_world::source::Source::package(set, &world.manifest.slug).unwrap();
    (dir, Arc::new(Ground::of(Arc::new(source), "main")))
}

#[test]
fn only_whats_there_for_you_is_clicked_or_in_your_way() {
    use crate::walker::WalkGround;
    let (_dir, ground) = note_and_wall();
    let at = [100.0, 103.0];
    let objects = Objects {
        readables: vec![ReadableSpot {
            key: "read:objnote1".into(),
            at,
        }],
        ..Default::default()
    };
    let mail = Mail {
        mailboxes: vec![Mailbox {
            key: "mailbox:0".into(),
            at,
        }],
        ..Default::default()
    };
    let all = clickables(&objects, &Crafts::default(), &Loot::default(), &mail, &[]);
    let you = wanderdelve_protocol::messages::Character {
        at: [100.0, 10.0, 100.0],
        ..Default::default()
    };
    let mut walking = crate::walking::Walking::new(ground, &you, "main");
    let mut found = |flags: &[&str]| {
        walking.set_flags(&flags.iter().map(|f| f.to_string()).collect());
        let footing = walking.footing();
        let standing = walking.seats.stand(all.clone(), &footing, you.at);
        let blocks = footing.blocks([100.0, 10.0, 108.0], [100.0, 10.0, 112.0]);
        (standing.len(), blocks)
    };
    assert_eq!(
        found(&[]),
        (2, true),
        "by its id, and a mailbox by where it stands"
    );
    assert_eq!(found(&["read"]), (0, false));
    assert_eq!(found(&[]), (2, true), "back once the flag's gone");
}

#[test]
fn an_object_with_quests_for_you_has_their_mark_not_a_glow() {
    let giver = QuestObject {
        quests: vec![wanderdelve_protocol::messages::NpcQuest {
            id: "welcome".into(),
            state: "offer".into(),
            ..Default::default()
        }],
        ..quest("sign", [1.0, 2.0])
    };
    let objects = Objects {
        quest: vec![giver, quest("rush", [3.0, 4.0])],
        ..Default::default()
    };
    let all = clickables(
        &objects,
        &Crafts::default(),
        &Loot::default(),
        &Mail::default(),
        &[],
    );
    let marks: Vec<(bool, Option<&str>)> = all.iter().map(|c| (c.glows, c.mark.as_deref())).collect();
    assert_eq!(marks, [(false, Some("offer")), (true, None)]);
}

/// A 10 ft ladder leant 2 ft north.
fn ladder() -> LadderSpot {
    LadderSpot {
        key: "ladder:a".into(),
        foot: [100.0, 10.0, 100.0],
        top: [100.0, 20.0, 98.0],
    }
}

#[test]
fn a_ladder_is_climbed_by_a_right_click_from_near_either_end() {
    let objects = Objects {
        ladders: vec![ladder()],
        ..Default::default()
    };
    let all = clickables(
        &objects,
        &Crafts::default(),
        &Loot::default(),
        &Mail::default(),
        &[],
    );
    let l = &all[0];
    assert_eq!(
        (&l.does, l.pointer, l.words.as_str()),
        (&Does::Use("ladder:a".into()), Some(Kind::Use), "Climb")
    );
    assert_eq!((l.at, l.reach), ([100.0, 99.0], LADDER_REACH_FT + 1.0));
    assert_eq!(l.stands, Stands::Other(10.0, 10.0));
}

#[test]
fn a_dormant_stone_has_nothing_to_click() {
    use wanderdelve_world::dungeons::{Pattern, Place};
    use wanderdelve_world::linkstones::{Flow, Holder, Linkstone, USUAL_COLOR};
    let stone = |name: &str, dormant: bool| Linkstone {
        place: Place::Land("main".into()),
        slug: "test".into(),
        id: name.into(),
        name: name.into(),
        title: None,
        at: [10.0, 0.0, 10.0],
        yaw: 0.0,
        arrive: None,
        holder: Holder::default(),
        pattern: Pattern::default(),
        color: USUAL_COLOR,
        flow: Flow::Up,
        links: Vec::new(),
        open: true,
        dormant,
    };
    let (objects, crafts, loot, mail) = (
        Objects::default(),
        Crafts::default(),
        Loot::default(),
        Mail::default(),
    );
    let all = clickables(
        &objects,
        &crafts,
        &loot,
        &mail,
        &[stone("dark", true), stone("lit", false)],
    );
    let travel: Vec<_> = all.iter().filter(|c| c.words == "Travel").collect();
    assert_eq!(travel.len(), 1);
    assert_eq!(
        travel[0].does,
        Does::Use(crate::travel::key_of(&stone("lit", false)))
    );
}
