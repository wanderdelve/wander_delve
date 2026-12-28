//! Which score plays where, the stock scores and fonts in the packages, and play's music.

use std::path::Path;

use kira::AudioManagerSettings;
use kira::backend::mock::{MockBackend, MockBackendSettings};
use serde_json::{Map, Value, json};
use wanderdelve_source::{Land, Package, testing};
use wanderdelve_world::source::Source;

use crate::audio::Audio;
use crate::music::State;
use crate::music_places::{Here, Music, Places};
use crate::music_shelf::Shelf;
use crate::options;
use crate::sounds_tests::set;
use crate::synth_tests::{note_midi, tone_font_sf2};

fn write(root: &Path, path: &str, bytes: &[u8]) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A square's corners, 100 ft a side.
fn square() -> Value {
    json!([[0, 0], [100, 0], [100, 100], [0, 100]])
}

/// `v`, a JSON object, as a record.
fn record(v: Value) -> Map<String, Value> {
    let Value::Object(map) = v else {
        panic!("{v} isn't an object")
    };
    map
}

/// Gives Land `land` of World `world` each record of kind `kind` in `records`, by its id.
fn add(world: &mut Package, land: &str, kind: &str, records: &[Value]) {
    let land = world.lands.get_mut(land).unwrap();
    for r in records {
        let id = r["id"].as_str().unwrap().to_owned();
        land.records.insert(kind, &id, record(r.clone())).unwrap();
    }
}

/// A World whose places name scores: the World, Land main, zone glen, the inn and its region,
/// and the mill, which names silence; with a score of its own, hearth.
fn places() -> Package {
    let mut world = testing::bare();
    testing::set_setting(&mut world, "score", json!("stock-audio:dune-sea"));
    let main = world.lands.get_mut("main").unwrap();
    main.settings = record(json!({"name": "Main", "score": "stock-audio:deep-crypt"}));
    let mut isle = Land::new("isle").unwrap();
    isle.settings = record(json!({"name": "Isle"}));
    world.lands.insert("isle".into(), isle);
    add(
        &mut world,
        "main",
        "zones",
        &[
            json!({"id": "glen", "name": "Glen", "points": square(), "score": "stock-audio:ancient-forest"}),
            json!({"id": "moor", "name": "Moor", "points": square()}),
        ],
    );
    add(
        &mut world,
        "main",
        "locations",
        &[
            json!({"id": "inn", "name": "Inn", "points": [[10, 10], [20, 10], [20, 20], [10, 20]],
                "region": [[0, 0], [50, 0], [50, 50], [0, 50]],
                "score": "hearth", "regionScore": "stock-audio:market-town"}),
            json!({"id": "mill", "name": "Mill", "points": [[60, 60], [70, 60], [70, 70], [60, 70]],
                "score": "none"}),
        ],
    );
    add(
        &mut world,
        "main",
        "cave-networks",
        &[
            json!({"id": "old-mine", "slug": "old-mine", "score": "stock-audio:dripping-cave"}),
            json!({"id": "bare-cave", "slug": "bare-cave"}),
        ],
    );
    let score = json!({"soundfont": "stock-soundfonts:orchestral", "timing": {"silence": [1, 2]},
        "pieces": [{"file": "a.mid", "kind": "explore"}]});
    let hearth = wanderdelve_source::assets::Asset {
        meta: record(json!({"name": "Hearth"})),
        file: "hearth.score.json".into(),
        bytes: score.to_string().into_bytes(),
        written: None,
    };
    world.assets.insert("scores", "hearth", hearth).unwrap();
    world
}

/// World `world` written into a temp dir that goes when the first is dropped, its score hearth's
/// piece beside it, and played as a World.
fn played(world: &mut Package) -> (tempfile::TempDir, Source) {
    let (dir, path, set) = testing::set_with(world);
    write(&path, "assets/scores/hearth/a.mid", &note_midi(2));
    let source = Source::package(set, &world.manifest.slug).unwrap();
    (dir, source)
}

/// The World `places` makes, played.
fn world() -> (tempfile::TempDir, Source) {
    played(&mut places())
}

#[test]
fn the_most_specific_place_naming_a_score_wins() {
    let (_dir, files) = world();
    let main = Places::read(&files, "main");
    let at = |zone: &str, location: &str, at: [f64; 2]| main.at(None, zone, location, at);
    assert_eq!(
        main.at(Some("old-mine"), "glen", "inn", [15.0, 15.0]),
        Some(("cave:old-mine".into(), Some("stock-audio:dripping-cave".into()))),
        "a cave's score wins over the places above"
    );
    assert_eq!(
        main.at(Some("bare-cave"), "glen", "", [80.0, 80.0]),
        Some(("zone:glen".into(), Some("stock-audio:ancient-forest".into()))),
        "a cave naming none has the place's"
    );
    assert_eq!(
        at("glen", "inn", [15.0, 15.0]),
        Some(("location:inn".into(), Some("hearth".into())))
    );
    assert_eq!(
        at("glen", "", [40.0, 40.0]),
        Some(("region:inn".into(), Some("stock-audio:market-town".into()))),
        "in the inn's region, out of its outline"
    );
    assert_eq!(
        at("glen", "", [80.0, 80.0]),
        Some(("zone:glen".into(), Some("stock-audio:ancient-forest".into())))
    );
    assert_eq!(
        at("moor", "", [80.0, 80.0]),
        Some(("continent:main".into(), Some("stock-audio:deep-crypt".into())))
    );
    assert_eq!(
        at("glen", "mill", [65.0, 65.0]),
        Some(("location:mill".into(), None)),
        "none is silence"
    );
    let isle = Places::read(&files, "isle");
    assert_eq!(
        isle.at(None, "", "", [0.0, 0.0]),
        Some(("world".into(), Some("stock-audio:dune-sea".into())))
    );
    let (_bare, bare) = played(&mut testing::bare());
    assert_eq!(Places::read(&bare, "main").at(None, "glen", "", [0.0, 0.0]), None);
}

/// Packages holding the tone font as orchestral and score glade, its pieces two notes.
fn packages() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "stock-soundfonts/assets/soundfonts/orchestral.json",
        br#"{"file": "orchestral.sf2"}"#,
    );
    write(
        root,
        "stock-soundfonts/assets/soundfonts/orchestral.sf2",
        &tone_font_sf2(),
    );
    write(
        root,
        "stock-soundfonts/assets/soundfonts/broken.json",
        br#"{"file": "broken.sf2"}"#,
    );
    write(
        root,
        "stock-soundfonts/assets/soundfonts/broken.sf2",
        b"not a font",
    );
    write(
        root,
        "stock-audio/assets/scores/glade.json",
        br#"{"name": "Glade", "file": "glade.score.json"}"#,
    );
    write(
        root,
        "stock-audio/assets/scores/glade.score.json",
        br#"{"soundfont": "stock-soundfonts:orchestral", "timing": {"silence": [1, 2]}, "pieces": [
            {"file": "day-1.mid", "kind": "explore"}, {"file": "day-2.mid", "kind": "explore"},
            {"file": "quest-done-1.mid", "kind": "questDone"}]}"#,
    );
    for (file, beats) in [("day-1", 2), ("day-2", 4), ("quest-done-1", 1)] {
        write(
            root,
            &format!("stock-audio/assets/scores/glade/{file}.mid"),
            &note_midi(beats),
        );
        write(
            root,
            &format!("stock-audio/assets/scores/glade/{file}.json"),
            format!(r#"{{"file": "{file}.mid"}}"#).as_bytes(),
        );
    }
    write(
        root,
        "stock-audio/assets/bosses/knight.json",
        br#"{"name": "Knight", "file": "knight.boss.json"}"#,
    );
    write(
        root,
        "stock-audio/assets/bosses/knight.boss.json",
        br#"{"name": "Knight", "soundfont": "stock-soundfonts:orchestral", "tempo": 120, "meter": [4, 4],
            "phases": [{"loop": "phase-1.mid"}], "victory": "victory.mid"}"#,
    );
    for (file, beats) in [("phase-1", 4), ("victory", 2)] {
        write(
            root,
            &format!("stock-audio/assets/bosses/knight/{file}.mid"),
            &note_midi(beats),
        );
        write(
            root,
            &format!("stock-audio/assets/bosses/knight/{file}.json"),
            format!(r#"{{"file": "{file}.mid"}}"#).as_bytes(),
        );
    }
    write(root, "zz-odd/assets/scores/odd.json", b"not json");
    for slug in ["stock-soundfonts", "stock-audio", "zz-odd"] {
        write(
            root,
            &format!("{slug}/package.json"),
            format!(r#"{{"slug": "{slug}", "kind": "assets", "name": "{slug}", "version": "0.1", "format": 1, "dependencies": []}}"#).as_bytes(),
        );
    }
    dir
}

/// Asks for font `name`, waiting while it's read.
fn font_in(shelf: &mut Shelf, name: &str) -> bool {
    shelf.font(name);
    while shelf.reading(name) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    shelf.font(name).is_some()
}

#[test]
fn the_shelf_holds_the_packages_scores_and_fonts() {
    let dir = packages();
    let mut shelf = Shelf::of(&set(dir.path()));
    assert_eq!(shelf.len(), 1, "a package whose scores don't read is left out");
    let glade = shelf.score("stock-audio:glade").unwrap();
    assert_eq!(
        (glade.name.as_str(), glade.pieces.len()),
        ("stock-audio:glade", 3)
    );
    assert_eq!(glade.soundfont, "stock-soundfonts:orchestral");
    assert!(
        shelf.score("glade").is_none(),
        "a package's score is named with its package"
    );
    assert!(shelf.score("zz-odd:odd").is_none());
    assert!(font_in(&mut shelf, "stock-soundfonts:orchestral"));
    assert!(!font_in(&mut shelf, "orchestral"));
    assert!(
        !font_in(&mut shelf, "stock-soundfonts:broken") && shelf.font("stock-soundfonts:broken").is_none()
    );
    assert!(shelf.font("none-such").is_none());
    assert!(Shelf::of(&set(&dir.path().join("none"))).is_empty());
}

fn audio(packages: &Path) -> Audio<MockBackend> {
    let mut audio = Audio::<MockBackend>::on(AudioManagerSettings {
        backend_settings: MockBackendSettings::default(),
        ..Default::default()
    })
    .unwrap();
    audio.scores = Shelf::of(&set(packages));
    audio
}

/// Runs play's music in `zone` for up to a few seconds, till the conductor plays.
fn play_in(music: &mut Music, audio: &mut Audio<MockBackend>, files: &Source, zone: &str) {
    for _ in 0..500 {
        let here = Here {
            source: files,
            continent: "main",
            zone,
            location: "",
            cave: None,
            at: [80.0, 80.0],
            night: false,
        };
        music.frame(0.5, Some(here), audio);
        if music.conductor().state() == State::Playing {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn play_plays_the_score_for_where_you_are_once_its_font_is_read() {
    let mut world = places();
    add(
        &mut world,
        "main",
        "zones",
        &[
            json!({"id": "glen", "points": square(), "score": "stock-audio:glade"}),
            json!({"id": "moor", "points": square(), "score": "hearth"}),
        ],
    );
    let (_dir, files) = played(&mut world);
    let packages = packages();
    let mut audio = audio(packages.path());
    let mut music = Music::new(Box::new(|| 0.0));
    play_in(&mut music, &mut audio, &files, "glen");
    assert_eq!(music.score(), Some("stock-audio:glade"));
    assert_eq!(music.conductor().state(), State::Playing);
    music.sting(crate::music::Kind::QuestDone, &mut audio);
    play_in(&mut music, &mut audio, &files, "moor");
    assert_eq!(music.score(), Some("hearth"), "the world's own");
    music.frame(0.5, None, &mut audio);
    assert_eq!(music.score(), Some("hearth"), "out of the world, it plays on");
    audio.set_volumes(&options::Audio {
        music: 0,
        ..Default::default()
    });
    music.frame(0.5, None, &mut audio);
    assert_eq!(music.score(), None, "turned down, it stops");
    music.stop(1.0);
}

#[test]
fn a_boss_fight_near_you_plays_its_track_in_place_of_the_place_s_score_till_it_ends() {
    use wanderdelve_protocol::messages::BossFightFromServer;
    let mut world = places();
    add(
        &mut world,
        "main",
        "zones",
        &[json!({"id": "glen", "points": square(), "score": "stock-audio:glade"})],
    );
    let (_dir, files) = played(&mut world);
    let packages = packages();
    let mut audio = audio(packages.path());
    assert!(audio.scores.boss("stock-audio:knight").is_some(), "on the shelf");
    let mut music = Music::new(Box::new(|| 0.0));
    play_in(&mut music, &mut audio, &files, "glen");
    let fight = |phase: i64, end: &str| BossFightFromServer {
        id: -4,
        track: "stock-audio:knight".into(),
        phase,
        end: end.into(),
    };
    music.boss_fight(&fight(0, ""));
    let here = || Here {
        source: &files,
        continent: "main",
        zone: "glen",
        location: "",
        cave: None,
        at: [80.0, 80.0],
        night: false,
    };
    music.frame(0.05, Some(here()), &mut audio);
    assert_eq!(music.boss().map(|b| b.track()), Some("stock-audio:knight"));
    assert_eq!(music.score(), None, "the place's score gives way");
    music.boss_fight(&BossFightFromServer {
        id: -5,
        ..fight(0, "")
    });
    music.boss_fight(&fight(0, "won"));
    for _ in 0..80 {
        music.frame(0.05, Some(here()), &mut audio);
    }
    assert!(music.boss().is_none(), "its victory played");
    music.frame(0.6, Some(here()), &mut audio);
    assert_eq!(
        music.score(),
        Some("stock-audio:glade"),
        "and the place's score comes back"
    );
    music.boss_fight(&fight(0, "wiped"));
    music.boss_fight(&BossFightFromServer {
        track: "stock-audio:nothing".into(),
        ..fight(0, "")
    });
    music.frame(0.05, Some(here()), &mut audio);
    assert!(music.boss().is_none(), "a track that isn't there plays nothing");
    music.stop(1.0);
}

#[test]
fn without_sound_nothing_plays() {
    let (_dir, files) = world();
    let mut audio = Audio::<MockBackend>::silent();
    let mut music = Music::default();
    let here = Here {
        source: &files,
        continent: "main",
        zone: "glen",
        location: "",
        cave: None,
        at: [80.0, 80.0],
        night: false,
    };
    music.frame(0.5, Some(here), &mut audio);
    assert_eq!(music.score(), None);
}

#[test]
fn your_death_level_and_quests_handed_in_call_for_stingers() {
    use crate::music::Kind;
    use crate::music_places::stinger;
    use wanderdelve_protocol::messages::{
        Character, DiedFromServer, LevelFromServer, QuestEntry, QuestLogFromServer, ServerMessage,
    };
    let you = Character {
        id: 7,
        level: 3,
        ..Default::default()
    };
    let quest = |id: &str| QuestEntry {
        id: id.into(),
        ..Default::default()
    };
    let log = [quest("a"), quest("b")];
    let died = |id| {
        ServerMessage::Died(DiedFromServer {
            id,
            ..Default::default()
        })
    };
    let level = |id, level| ServerMessage::Level(LevelFromServer { id, level });
    let quests = |on: &[&str], finished: &[&str]| {
        ServerMessage::QuestLog(QuestLogFromServer {
            quests: on.iter().map(|q| quest(q)).collect(),
            finished: finished.iter().map(|q| q.to_string()).collect(),
        })
    };
    let heard = |m: &ServerMessage| stinger(m, Some(&you), &log);
    assert_eq!(heard(&died(7)), Some(Kind::Death));
    assert_eq!(heard(&died(8)), None, "someone else's");
    assert_eq!(heard(&level(7, 4)), Some(Kind::LevelUp));
    assert_eq!(heard(&level(7, 3)), None, "no higher");
    assert_eq!(heard(&level(8, 9)), None);
    assert_eq!(heard(&quests(&["b"], &["a"])), Some(Kind::QuestDone));
    assert_eq!(heard(&quests(&["b"], &[])), None, "abandoned");
    assert_eq!(heard(&quests(&["a", "b", "c"], &["z"])), None, "one taken on");
    assert_eq!(stinger(&died(7), None, &log), None, "before you're in");
}
