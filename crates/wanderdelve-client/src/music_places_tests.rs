//! Which score plays where, the stock scores and fonts in the packages, and play's music.

use std::path::Path;

use kira::AudioManagerSettings;
use kira::backend::mock::{MockBackend, MockBackendSettings};
use wanderdelve_world::files::Files;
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

const SQUARE: &str = "[[0, 0], [100, 0], [100, 100], [0, 100]]";

/// A world whose places name scores: the world, continent main, zone glen, the inn and its
/// region, and the mill, which names silence.
fn world() -> (tempfile::TempDir, Source) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "world.json",
        br#"{"score": "stock-music:dune-sea", "scores": ["hearth"],
            "continents": [{"key": "main", "name": "Main", "score": "stock-music:deep-crypt"}, {"key": "isle", "name": "Isle"}]}"#,
    );
    write(
        root,
        "places/continents/main/layout.json",
        format!(
            r#"{{"zones": [{{"id": "glen", "name": "Glen", "points": {SQUARE}, "score": "stock-music:ancient-forest"}},
                          {{"id": "moor", "name": "Moor", "points": {SQUARE}}}],
                "locations": [{{"id": "inn", "name": "Inn", "area": "inn-area", "regionArea": "inn-region",
                               "score": "hearth", "regionScore": "stock-music:market-town"}},
                             {{"id": "mill", "name": "Mill", "area": "mill-area", "score": "none"}}]}}"#
        )
        .as_bytes(),
    );
    write(
        root,
        "places/continents/main/regions.json",
        br#"{"areas": [
            {"id": "inn-area", "points": [[10, 10], [20, 10], [20, 20], [10, 20]]},
            {"id": "inn-region", "points": [[0, 0], [50, 0], [50, 50], [0, 50]]},
            {"id": "mill-area", "points": [[60, 60], [70, 60], [70, 70], [60, 70]]}]}"#,
    );
    write(
        root,
        "places/continents/main/caves/layout.json",
        br#"{"version": 2, "networks": [{"slug": "old-mine", "score": "stock-music:dripping-cave"}, {"slug": "bare-cave"}]}"#,
    );
    write(
        root,
        "music/hearth/score.json",
        br#"{"soundfont": "stock-soundfonts:orchestral", "timing": {"silence": [1, 2]}, "pieces": [{"file": "a.mid", "kind": "explore"}]}"#,
    );
    write(root, "music/hearth/a.mid", &note_midi(2));
    let files = Source::from(Files::open(root).unwrap());
    (dir, files)
}

#[test]
fn the_most_specific_place_naming_a_score_wins() {
    let (_dir, files) = world();
    let main = Places::read(&files, "main");
    let at = |zone: &str, location: &str, at: [f64; 2]| main.at(None, zone, location, at);
    assert_eq!(
        main.at(Some("old-mine"), "glen", "inn", [15.0, 15.0]),
        Some(("cave:old-mine".into(), Some("stock-music:dripping-cave".into()))),
        "a cave's score wins over the places above"
    );
    assert_eq!(
        main.at(Some("bare-cave"), "glen", "", [80.0, 80.0]),
        Some(("zone:glen".into(), Some("stock-music:ancient-forest".into()))),
        "a cave naming none has the place's"
    );
    assert_eq!(
        at("glen", "inn", [15.0, 15.0]),
        Some(("location:inn".into(), Some("hearth".into())))
    );
    assert_eq!(
        at("glen", "", [40.0, 40.0]),
        Some(("region:inn".into(), Some("stock-music:market-town".into()))),
        "in the inn's region, out of its outline"
    );
    assert_eq!(
        at("glen", "", [80.0, 80.0]),
        Some(("zone:glen".into(), Some("stock-music:ancient-forest".into())))
    );
    assert_eq!(
        at("moor", "", [80.0, 80.0]),
        Some(("continent:main".into(), Some("stock-music:deep-crypt".into())))
    );
    assert_eq!(
        at("glen", "mill", [65.0, 65.0]),
        Some(("location:mill".into(), None)),
        "none is silence"
    );
    let isle = Places::read(&files, "isle");
    assert_eq!(
        isle.at(None, "", "", [0.0, 0.0]),
        Some(("world".into(), Some("stock-music:dune-sea".into())))
    );
    let bare = tempfile::tempdir().unwrap();
    write(bare.path(), "world.json", b"{}");
    let bare = Source::from(Files::open(bare.path()).unwrap());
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
        "stock-music/assets/scores/glade.json",
        br#"{"name": "Glade", "file": "glade.score.json"}"#,
    );
    write(
        root,
        "stock-music/assets/scores/glade.score.json",
        br#"{"soundfont": "stock-soundfonts:orchestral", "timing": {"silence": [1, 2]}, "pieces": [
            {"file": "day-1.mid", "kind": "explore"}, {"file": "day-2.mid", "kind": "explore"},
            {"file": "quest-done-1.mid", "kind": "questDone"}]}"#,
    );
    for (file, beats) in [("day-1", 2), ("day-2", 4), ("quest-done-1", 1)] {
        write(
            root,
            &format!("stock-music/assets/scores/glade/{file}.mid"),
            &note_midi(beats),
        );
        write(
            root,
            &format!("stock-music/assets/scores/glade/{file}.json"),
            format!(r#"{{"file": "{file}.mid"}}"#).as_bytes(),
        );
    }
    write(root, "zz-odd/assets/scores/odd.json", b"not json");
    for slug in ["stock-soundfonts", "stock-music", "zz-odd"] {
        write(
            root,
            &format!("{slug}/package.json"),
            format!(r#"{{"slug": "{slug}", "kind": "assets", "name": "{slug}", "version": "0.1.0", "format": 1, "dependencies": []}}"#).as_bytes(),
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
    let glade = shelf.score("stock-music:glade").unwrap();
    assert_eq!(
        (glade.name.as_str(), glade.pieces.len()),
        ("stock-music:glade", 3)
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
    let (dir, _) = world();
    let packages = packages();
    write(
        dir.path(),
        "places/continents/main/layout.json",
        format!(r#"{{"zones": [{{"id": "glen", "points": {SQUARE}, "score": "stock-music:glade"}}, {{"id": "moor", "points": {SQUARE}, "score": "hearth"}}]}}"#).as_bytes(),
    );
    let files = Source::from(Files::open(dir.path()).unwrap());
    let mut audio = audio(packages.path());
    let mut music = Music::new(Box::new(|| 0.0));
    play_in(&mut music, &mut audio, &files, "glen");
    assert_eq!(music.score(), Some("stock-music:glade"));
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
