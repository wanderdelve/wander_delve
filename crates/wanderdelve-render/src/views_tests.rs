use glam::Vec3;

use crate::views::{self, EYE_FT};

#[test]
fn views_read_as_delvedit_reads_them_with_its_defaults() {
    let list = views::read(
        r#"[{"name": "the ford", "at": [100, 200], "heading": 45, "tilt": -5, "time": "dusk"},
            {"at": [1, 2, 3], "fov": 50}]"#,
    )
    .unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!((list[0].above, list[0].fov), (EYE_FT, 60.0));
    assert_eq!(list[0].file_name(0), "the-ford.png");
    assert_eq!(list[1].file_name(1), "view-02.png");

    let on_ground = list[0].camera(2.0, |x, z| (x + z) / 100.0);
    assert_eq!(on_ground.at, Vec3::new(100.0, 3.0 + EYE_FT, 200.0));
    assert_eq!((on_ground.heading, on_ground.tilt), (45.0, -5.0));
    let placed = list[1].camera(2.0, |_, _| panic!("a placed view doesn't ask the ground"));
    assert_eq!(placed.at, Vec3::new(1.0, 2.0, 3.0));
}

#[test]
fn bad_views_say_whats_wrong() {
    assert_eq!(views::read("[]").unwrap_err(), "give a list of views");
    assert_eq!(
        views::read(r#"[{"at": [1]}]"#).unwrap_err(),
        "view 1 needs at: [x, y, z], or [x, z] on the ground, in feet"
    );
    assert!(views::read(r#"[{"at": [1, 2], "heading": "north"}]"#).is_err());
}

#[test]
fn a_views_times_are_each_parts_middle_frame() {
    let frames = [
        vec![("sky", 1.0), ("objects", 9.0)],
        vec![("sky", 30.0), ("objects", 7.0)],
        vec![("sky", 2.0), ("objects", 8.0)],
    ];
    assert_eq!(views::middle(&frames), [("sky", 2.0), ("objects", 8.0)]);
    assert!(views::middle(&[]).is_empty());
}

#[test]
fn a_dungeon_is_drawn_at_its_own_time_and_in_its_own_air_unless_told() {
    use crate::day_night::{at_time, sky_at};
    use crate::sky::Sky;
    let at = |time| Sky::at(&sky_at(at_time(time).unwrap()));
    use wanderdelve_world::atmospheres::Atmosphere;
    use wanderdelve_world::dungeons::{Dungeon, DungeonSky, SkyKind, SkyTime};
    let fen = Dungeon {
        id: "fen".into(),
        name: "Fen".into(),
        levels: [1, 1],
        players: 1,
        sight_ft: None,
        sky: DungeonSky {
            time: SkyTime::Dusk,
            ..DungeonSky::default()
        },
        resettable: false,
        respawn: 0.0,
        ways: Vec::new(),
        placed: Vec::new(),
        land: true,
        boundary: None,
        switches: Vec::new(),
        atmosphere: Some(Atmosphere {
            fog: Some("#405040".into()),
            share: Some(0.8),
            ..Atmosphere::default()
        }),
    };
    let (sky, air) = views::sky_of(Some(&fen), None, None);
    assert_eq!(sky, at(SkyTime::Dusk));
    assert!(air.tint.fog_share > 0.0 && air.dark.is_none(), "{air:?}");
    assert_eq!(
        views::sky_of(Some(&fen), Some(SkyTime::Midnight), None).0,
        at(SkyTime::Midnight)
    );
    let black = Dungeon {
        sky: DungeonSky {
            kind: SkyKind::Black,
            time: SkyTime::World,
            ..DungeonSky::default()
        },
        ..fen.clone()
    };
    let (sky, air) = views::sky_of(Some(&black), None, None);
    assert_eq!(sky, Sky::day(), "the World's time draws at midday");
    assert!(air.dark.is_some(), "its atmosphere lights the dark");
    assert_eq!(
        views::sky_of(None, None, None),
        (Sky::day(), crate::frame::Air::default())
    );
    let grey = views::sky_of(Some(&fen), None, Some(SkyKind::Overcast)).0;
    assert_eq!(
        grey,
        at(SkyTime::Dusk).overcast(),
        "told the sky, at its own time"
    );
}
