//! The stock sounds: finding them in packages, reading them, and playing them.

use kira::AudioManagerSettings;
use kira::backend::mock::{MockBackend, MockBackendSettings};

use crate::audio::{Audio, Bus, amplitude_decibels};
use crate::sounds::{Library, Sound};

/// A tenth of a second of a quiet tone, as a WAV file.
fn wav() -> Vec<u8> {
    let samples: Vec<i16> = (0..800)
        .map(|i| ((i as f32 * 0.3).sin() * 1000.0) as i16)
        .collect();
    let data = samples.len() as u32 * 2;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8000u32.to_le_bytes());
    out.extend(16000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for s in samples {
        out.extend(s.to_le_bytes());
    }
    out
}

/// A packages folder with a package holding "whoosh", two recordings, and "broken", whose
/// recording isn't sound, one with no sounds, and one with a "whoosh" of its own.
pub fn packages() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let sounds = dir.path().join("stock-sounds/assets/sounds");
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::create_dir_all(dir.path().join("stock-trees/assets/trees")).unwrap();
    for n in [1, 2] {
        std::fs::write(sounds.join(format!("whoosh-{n}.wav")), wav()).unwrap();
    }
    std::fs::write(sounds.join("broken-1.wav"), b"not sound").unwrap();
    for n in [1, 2] {
        std::fs::write(
            sounds.join(format!("whoosh-{n}.json")),
            format!(r#"{{"sound": "whoosh", "kind": "ability", "file": "whoosh-{n}.wav"}}"#),
        )
        .unwrap();
    }
    std::fs::write(
        sounds.join("broken-1.json"),
        r#"{"sound": "broken", "file": "broken-1.wav"}"#,
    )
    .unwrap();
    // A sound of one recording can go by the recording's id; another package's of the same
    // name is its own.
    std::fs::write(sounds.join("lone.json"), r#"{"file": "whoosh-1.wav"}"#).unwrap();
    let later = dir.path().join("zz-more/assets/sounds");
    std::fs::create_dir_all(&later).unwrap();
    std::fs::write(later.join("whoosh-9.wav"), wav()).unwrap();
    std::fs::write(
        later.join("whoosh-9.json"),
        r#"{"sound": "whoosh", "file": "whoosh-9.wav"}"#,
    )
    .unwrap();
    let garbled = dir.path().join("zz-garbled/assets/sounds");
    std::fs::create_dir_all(&garbled).unwrap();
    std::fs::write(garbled.join("garbled.json"), "{").unwrap();
    for slug in ["stock-sounds", "stock-trees", "zz-more", "zz-garbled"] {
        std::fs::write(
            dir.path().join(slug).join("package.json"),
            format!(r#"{{"slug": "{slug}", "kind": "assets", "name": "{slug}", "version": "0.1.0", "format": 1, "dependencies": []}}"#),
        )
        .unwrap();
    }
    dir
}

/// The packages in `dir`, as a set.
pub fn set(dir: &std::path::Path) -> wanderdelve_source::PackageSet {
    wanderdelve_source::PackageSet::in_folder(dir).unwrap()
}

#[test]
fn the_library_holds_each_packages_sounds_and_reads_them_as_theyre_wanted() {
    let dir = packages();
    let mut library = Library::of(&set(dir.path()), None);
    assert_eq!(library.len(), 4);
    assert!(
        library.recordings("whoosh").is_empty(),
        "no World, so no bare names"
    );
    assert_eq!(library.recordings("stock-sounds:whoosh").len(), 2);
    assert_eq!(library.recordings("zz-more:whoosh").len(), 1);
    assert!(library.recordings("stock-trees:whoosh").is_empty());
    assert_eq!(library.recordings("stock-sounds:lone").len(), 1);
    assert!(library.recordings("stock-sounds:broken").is_empty());
    assert!(library.recordings("stock-sounds:nothing").is_empty());
    assert!(Library::of(&set(&dir.path().join("none")), None).is_empty());
}

#[test]
fn a_sound_plays_as_an_abilitys_json_says_its_pitch_varied() {
    let sound: Sound = serde_json::from_str(
        r#"{"sound": "whoosh", "when": "cast", "volume": 0.1, "pitchVariation": 0.1, "pitch": 1.1}"#,
    )
    .unwrap();
    assert_eq!(sound.volume, 0.1);
    assert!((sound.pitch_at(1.0) - 1.21).abs() < 1e-9);
    assert!((sound.pitch_at(-5.0) - 0.99).abs() < 1e-9);
    assert_eq!(Sound::named("whoosh").pitch_at(0.7), 1.0);
    assert!((amplitude_decibels(0.5).0 + 6.0206).abs() < 1e-3);
    assert_eq!(amplitude_decibels(0.0), kira::Decibels::SILENCE);
}

#[test]
fn sounds_play_on_a_device_and_not_in_silence() {
    let dir = packages();
    let mut audio = Audio::<MockBackend>::on(AudioManagerSettings {
        backend_settings: MockBackendSettings::default(),
        ..Default::default()
    })
    .unwrap();
    audio.library = Library::of(&set(dir.path()), None);
    assert!(audio.play(Bus::Effects, &Sound::named("stock-sounds:whoosh")));
    assert!(!audio.play(Bus::Effects, &Sound::named("stock-sounds:nothing")));
    let mut silent = Audio::<MockBackend>::silent();
    silent.library = Library::of(&set(dir.path()), None);
    assert!(!silent.play(Bus::Effects, &Sound::named("stock-sounds:whoosh")));
}

#[test]
fn a_bare_name_is_the_worlds_own_sound_and_never_another_packages() {
    let dir = packages();
    let world = dir.path().join("zzz-world");
    std::fs::create_dir_all(world.join("assets/sounds")).unwrap();
    std::fs::create_dir_all(world.join("records/world")).unwrap();
    std::fs::write(world.join("records/world/settings.json"), r#"{"id": "settings"}"#).unwrap();
    std::fs::write(
        world.join("package.json"),
        r#"{"slug": "zzz-world", "name": "World", "version": "0.1.0", "format": 1, "dependencies": []}"#,
    )
    .unwrap();
    for n in [1, 2, 3] {
        std::fs::write(world.join(format!("assets/sounds/whoosh-{n}.wav")), wav()).unwrap();
        std::fs::write(
            world.join(format!("assets/sounds/whoosh-{n}.json")),
            format!(r#"{{"sound": "whoosh", "file": "whoosh-{n}.wav"}}"#),
        )
        .unwrap();
    }
    let mut library = Library::of(&set(dir.path()), Some("zzz-world"));
    assert_eq!(library.recordings("whoosh").len(), 3, "the World's own");
    assert_eq!(library.recordings("stock-sounds:whoosh").len(), 2);
    assert!(
        library.recordings("lone").is_empty(),
        "one the World hasn't got isn't another package's"
    );
}
