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
