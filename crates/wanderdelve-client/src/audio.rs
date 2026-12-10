//! The game's sound, on kira: a bus each for effects, ambience and music under the master, each
//! as loud as Options says. With no sound device, as in tests, the game plays on in silence.

use kira::backend::Backend;
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween};

use crate::options;
use crate::sounds::{Library, Sound};

/// A share of a sound's loudness as kira takes it: silent at 0.
pub fn amplitude_decibels(share: f64) -> Decibels {
    if share <= 0.0 {
        Decibels::SILENCE
    } else {
        Decibels((20.0 * share.log10()) as f32)
    }
}

/// Where a sound plays, for its volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    Effects,
    Ambience,
    Music,
}

/// A volume in percent, as kira takes it: silent at 0, the sound as it is at 100.
pub fn decibels(percent: u8) -> Decibels {
    match percent {
        0 => Decibels::SILENCE,
        p => Decibels(20.0 * (f32::from(p.min(100)) / 100.0).log10()),
    }
}

/// The sound device and its buses.
struct Out<B: Backend> {
    manager: AudioManager<B>,
    effects: TrackHandle,
    ambience: TrackHandle,
    music: TrackHandle,
}

/// The game's sound: on a device, or silent without one.
pub struct Audio<B: Backend = DefaultBackend> {
    out: Option<Out<B>>,
    /// The volumes last set.
    volumes: Option<options::Audio>,
    /// The stock sounds there are to play.
    pub library: Library,
    /// The sounds asked for lately, the last last, played or not: for tests to hear.
    asked: std::collections::VecDeque<String>,
    /// Where you hear from, once play's placed them.
    ears: Option<Ears>,
}

/// Nearer than this, a sound is as loud as it gets.
pub const HEARD_AT_FULL_FT: f64 = 12.0;
/// A sound isn't played if distance leaves less than this share of it.
pub const HEARD_UNTIL: f64 = 0.04;
/// How far to one side a sound can be heard, so none is only in one ear.
const WIDEST_PAN: f64 = 0.8;

/// The share of a sound's volume left `feet` off.
pub fn heard_at(feet: f64) -> f64 {
    HEARD_AT_FULL_FT / (HEARD_AT_FULL_FT + (feet - HEARD_AT_FULL_FT).max(0.0))
}

/// Where you hear from: your character, turned the way the camera looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ears {
    pub at: [f64; 3],
    /// The way to your right, across the ground, a unit vector in x and z.
    pub right: [f64; 2],
}

impl Ears {
    /// Ears at `at`, facing the way `camera` looks.
    pub fn of(at: [f64; 3], camera: &wanderdelve_render::Camera) -> Ears {
        let right = camera.turn() * glam::Vec3::X;
        let (x, z) = (f64::from(right.x), f64::from(right.z));
        let len = x.hypot(z);
        let right = if len > 1e-6 {
            [x / len, z / len]
        } else {
            [1.0, 0.0]
        };
        Ears { at, right }
    }

    /// How much of a sound from `from` they hear, and how far to the right, -1 to 1.
    pub fn hear(&self, from: [f64; 3]) -> (f64, f32) {
        let d = [from[0] - self.at[0], from[1] - self.at[1], from[2] - self.at[2]];
        let off = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let across = d[0].hypot(d[2]);
        // Close by, a sound's barely to one side, so your own steps stay in the middle.
        let pan = if across < 1e-6 {
            0.0
        } else {
            let side = (d[0] * self.right[0] + d[2] * self.right[1]) / across;
            side * WIDEST_PAN * across / (across + 4.0)
        };
        (heard_at(off), pan as f32)
    }
}

/// How many of the sounds asked for lately are kept.
const ASKED_KEPT: usize = 32;

impl Audio {
    /// Sound on the system's device, or silence if there's none.
    pub fn open() -> Audio {
        Audio::on(AudioManagerSettings::default()).unwrap_or_else(|e| {
            tracing::warn!("no sound: {e}");
            Audio::silent()
        })
    }
}

impl<B: Backend> Audio<B> {
    /// No sound at all.
    pub fn silent() -> Audio<B> {
        Audio {
            out: None,
            volumes: None,
            library: Library::default(),
            asked: Default::default(),
            ears: None,
        }
    }

    /// Sound through a backend made with `settings`.
    pub fn on(settings: AudioManagerSettings<B>) -> Result<Audio<B>, String>
    where
        B::Error: std::fmt::Debug,
    {
        let mut manager = AudioManager::<B>::new(settings).map_err(|e| format!("{e:?}"))?;
        let mut bus = || {
            manager
                .add_sub_track(TrackBuilder::new())
                .map_err(|e| e.to_string())
        };
        let (effects, ambience, music) = (bus()?, bus()?, bus()?);
        Ok(Audio {
            out: Some(Out {
                manager,
                effects,
                ambience,
                music,
            }),
            volumes: None,
            library: Library::default(),
            asked: Default::default(),
            ears: None,
        })
    }

    /// Whether it plays sound.
    pub fn is_on(&self) -> bool {
        self.out.is_some()
    }

    /// Sets each bus as loud as `volumes` says, if they've changed since last set.
    pub fn set_volumes(&mut self, volumes: &options::Audio) {
        if self.volumes.as_ref() == Some(volumes) {
            return;
        }
        self.volumes = Some(volumes.clone());
        let Some(out) = &mut self.out else {
            return;
        };
        let now = Tween::default();
        out.manager.main_track().set_volume(decibels(volumes.master), now);
        out.effects.set_volume(decibels(volumes.effects), now);
        out.ambience.set_volume(decibels(volumes.ambience), now);
        out.music.set_volume(decibels(volumes.music), now);
    }

    /// The volumes last set.
    pub fn volumes(&self) -> Option<&options::Audio> {
        self.volumes.as_ref()
    }

    /// Plays one of `sound`'s recordings, picked at random, on `bus`, from nowhere. Says whether
    /// it played: not without sound, or a sound the library doesn't hold.
    pub fn play(&mut self, bus: Bus, sound: &Sound) -> bool {
        self.play_heard(bus, sound, 1.0, 0.0)
    }

    /// Plays `sound` on `bus` from `from`, in feet in the world, as loud and to the side as the
    /// ears last placed hear it: from nowhere before they're placed. Says whether it played: not
    /// too far off to hear either.
    pub fn play_at(&mut self, bus: Bus, sound: &Sound, from: [f64; 3]) -> bool {
        let (share, pan) = self.ears.map_or((1.0, 0.0), |ears| ears.hear(from));
        if share < HEARD_UNTIL {
            return false;
        }
        self.play_heard(bus, sound, share, pan)
    }

    /// Puts your ears where `ears` says, for the sounds played from places.
    pub fn hear_from(&mut self, ears: Ears) {
        self.ears = Some(ears);
    }

    fn play_heard(&mut self, bus: Bus, sound: &Sound, share: f64, pan: f32) -> bool {
        if self.asked.len() == ASKED_KEPT {
            self.asked.pop_front();
        }
        self.asked.push_back(sound.sound.clone());
        let Some(out) = self.out.as_mut() else {
            return false;
        };
        let recordings = self.library.recordings(&sound.sound);
        if recordings.is_empty() {
            return false;
        }
        let data = recordings[fastrand::usize(..recordings.len())]
            .volume(amplitude_decibels(sound.volume * share))
            .panning(kira::Panning(pan))
            .playback_rate(sound.pitch_at(fastrand::f64() * 2.0 - 1.0));
        let track = match bus {
            Bus::Effects => &mut out.effects,
            Bus::Ambience => &mut out.ambience,
            Bus::Music => &mut out.music,
        };
        match track.play(data) {
            Ok(_) => true,
            Err(e) => {
                tracing::warn!("sound {} didn't play: {e}", sound.sound);
                false
            }
        }
    }

    /// The sounds asked for lately, the last last, played or not.
    pub fn asked(&self) -> Vec<&str> {
        self.asked.iter().map(String::as_str).collect()
    }

    /// The bus `bus` plays on, with sound.
    pub fn bus(&mut self, bus: Bus) -> Option<&mut TrackHandle> {
        let out = self.out.as_mut()?;
        Some(match bus {
            Bus::Effects => &mut out.effects,
            Bus::Ambience => &mut out.ambience,
            Bus::Music => &mut out.music,
        })
    }
}
