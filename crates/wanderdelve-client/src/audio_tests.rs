//! The game's sound: its buses and their volumes.

use kira::AudioManagerSettings;
use kira::backend::mock::{MockBackend, MockBackendSettings};

use crate::audio::{Audio, Bus, decibels};
use crate::options;

#[test]
fn a_percent_is_as_loud_as_its_share_of_the_sound() {
    assert_eq!(decibels(100).0, 0.0);
    assert!((decibels(50).0 + 6.0206).abs() < 1e-3);
    assert!((decibels(50).as_amplitude() - 0.5).abs() < 1e-6);
    assert_eq!(decibels(0), kira::Decibels::SILENCE);
    assert_eq!(decibels(250), decibels(100));
}

#[test]
fn with_a_device_each_bus_takes_its_volume_from_options() {
    let mut audio = Audio::<MockBackend>::on(AudioManagerSettings {
        backend_settings: MockBackendSettings::default(),
        ..Default::default()
    })
    .unwrap();
    assert!(audio.is_on());
    for bus in [Bus::Effects, Bus::Ambience, Bus::Music] {
        assert!(audio.bus(bus).is_some());
    }
    let volumes = options::Audio {
        music: 10,
        ..Default::default()
    };
    audio.set_volumes(&volumes);
    assert_eq!(audio.volumes(), Some(&volumes));
    audio.set_volumes(&volumes);
}

#[test]
fn without_one_the_game_plays_on_in_silence() {
    let mut audio = Audio::<MockBackend>::silent();
    assert!(!audio.is_on());
    assert!(audio.bus(Bus::Effects).is_none());
    audio.set_volumes(&options::Audio::default());
    assert_eq!(audio.volumes(), Some(&options::Audio::default()));
}

#[test]
fn sounds_fade_past_a_dozen_feet_and_come_from_their_side() {
    use crate::audio::{Ears, HEARD_AT_FULL_FT, heard_at};
    assert_eq!(heard_at(0.0), 1.0);
    assert_eq!(heard_at(HEARD_AT_FULL_FT), 1.0);
    assert!((heard_at(24.0) - 0.5).abs() < 1e-9);
    // The camera looking down -z from behind you: its right is +x.
    let camera = wanderdelve_render::Camera {
        at: glam::Vec3::new(0.0, 10.0, 20.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let ears = Ears::of([0.0, 0.0, 0.0], &camera);
    let forward = camera.forward();
    let right = ears.right;
    // Right is across the way it looks.
    assert!((right[0] * f64::from(forward.x) + right[1] * f64::from(forward.z)).abs() < 1e-6);
    let (share, pan) = ears.hear([right[0] * 30.0, 0.0, right[1] * 30.0]);
    assert!((share - 12.0 / 30.0).abs() < 1e-9);
    assert!(pan > 0.5 && pan <= 0.8, "{pan}");
    let (_, left) = ears.hear([-right[0] * 30.0, 0.0, -right[1] * 30.0]);
    assert!((left + pan).abs() < 1e-6);
    assert_eq!(ears.hear([0.0, 0.0, 0.0]), (1.0, 0.0));
}

#[test]
fn a_sound_too_far_off_to_hear_isnt_played() {
    let mut audio = Audio::<MockBackend>::silent();
    let sound = crate::sounds::Sound::named("stock-sounds:whoosh");
    assert!(!audio.play_at(Bus::Effects, &sound, [1000.0, 0.0, 0.0]));
    assert_eq!(audio.asked(), ["stock-sounds:whoosh"]);
    audio.hear_from(crate::audio::Ears {
        at: [0.0; 3],
        right: [1.0, 0.0],
    });
    assert!(!audio.play_at(Bus::Effects, &sound, [1000.0, 0.0, 0.0]));
    assert_eq!(audio.asked(), ["stock-sounds:whoosh"]);
}

#[test]
fn no_more_than_two_dozen_play_and_yours_go_last() {
    use crate::audio::{How, MOST_VOICES};
    use crate::sounds::{Library, Sound};
    let dir = crate::sounds_tests::packages();
    let mut audio = Audio::<MockBackend>::on(AudioManagerSettings {
        backend_settings: MockBackendSettings::default(),
        ..Default::default()
    })
    .unwrap();
    audio.library = Library::of(&crate::sounds_tests::set(dir.path()), None);
    let theirs = How {
        at: Some([0.0; 3]),
        ..How::default()
    };
    let quiet = Sound {
        volume: 0.1,
        ..Sound::named("stock-sounds:whoosh")
    };
    for _ in 0..MOST_VOICES {
        assert!(audio.start(Bus::Effects, &quiet, theirs));
    }
    assert_eq!(audio.voices(), MOST_VOICES);
    // Another as quiet doesn't push in; a louder one, or yours, does.
    assert!(!audio.start(Bus::Effects, &quiet, theirs));
    assert!(audio.start(Bus::Effects, &Sound::named("stock-sounds:whoosh"), theirs));
    let mine = How { mine: true, ..theirs };
    assert!(audio.start(Bus::Effects, &quiet, mine));
    assert_eq!(audio.voices(), MOST_VOICES);
    // A cast's held ones go as it ends, looped and delayed alike.
    let held = How {
        mine: true,
        looped: true,
        delay: 0.5,
        held_by: Some(7),
        ..theirs
    };
    assert!(audio.start(Bus::Effects, &Sound::named("stock-sounds:whoosh"), held));
    audio.hush(7);
    assert_eq!(audio.voices(), MOST_VOICES - 1);
}
