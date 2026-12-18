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
    /// Under music, the scores' pieces, which dip under stingers.
    scored: TrackHandle,
}

/// Sounds and scores being listed for the set and World they're from (`packages::hear_from`).
pub struct Listing {
    pub from: (Vec<std::path::PathBuf>, Option<String>),
    pub listed: std::sync::mpsc::Receiver<(Library, crate::music_shelf::Shelf)>,
}

/// The game's sound: on a device, or silent without one.
pub struct Audio<B: Backend = DefaultBackend> {
    out: Option<Out<B>>,
    /// The volumes last set.
    volumes: Option<options::Audio>,
    /// The stock sounds there are to play.
    pub library: Library,
    /// The stock scores and soundfonts there are to play.
    pub scores: crate::music_shelf::Shelf,
    /// The package folders the sounds and scores are from, and the World whose they are
    /// (`packages::hear_from`).
    pub heard_from: (Vec<std::path::PathBuf>, Option<String>),
    /// The sounds and scores of another set or World, being listed on a thread of their own.
    pub listing: Option<Listing>,
    /// The sounds asked for lately and near enough to hear, the last last, played or not: for
    /// tests to hear.
    asked: std::collections::VecDeque<String>,
    /// Where you hear from, once play's placed them.
    ears: Option<Ears>,
    /// What's playing, for how many play at once and what a cast holds.
    voices: Vec<Voice>,
}

/// A sound playing.
struct Voice {
    handle: kira::sound::static_sound::StaticSoundHandle,
    /// How much it matters, for what's dropped when too many play.
    worth: f64,
    held_by: Option<u64>,
}

/// How a sound plays: from where, whose, over and over, how long after now, and the run whose
/// cast holds it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct How {
    pub at: Option<[f64; 3]>,
    pub mine: bool,
    pub looped: bool,
    pub delay: f64,
    pub held_by: Option<u64>,
}

/// The most sounds that play at once.
pub const MOST_VOICES: usize = 24;
/// What your own sounds, and those from nowhere, add to how much they matter, which puts them
/// over anyone else's.
const MINE: f64 = 10.0;

/// How long a sound cut short takes to fade, so it doesn't click.
fn fade() -> Tween {
    Tween {
        duration: std::time::Duration::from_millis(120),
        ..Tween::default()
    }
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
    /// Takes in the sounds and scores being listed, once they are. Whether they're in.
    pub fn take_listed(&mut self) -> bool {
        let Some(listing) = &self.listing else {
            return false;
        };
        let listed = match listing.listed.try_recv() {
            Ok(listed) => listed,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Default::default(),
        };
        let listing = self.listing.take().expect("being listed");
        (self.library, self.scores) = listed;
        tracing::info!(
            sounds = self.library.len(),
            scores = self.scores.len(),
            packages = listing.from.0.len(),
            "sounds and music"
        );
        self.heard_from = listing.from;
        true
    }

    pub fn silent() -> Audio<B> {
        Audio {
            out: None,
            volumes: None,
            library: Library::default(),
            scores: Default::default(),
            heard_from: Default::default(),
            listing: None,
            asked: Default::default(),
            ears: None,
            voices: Vec::new(),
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
        let (effects, ambience, mut music) = (bus()?, bus()?, bus()?);
        let scored = music
            .add_sub_track(TrackBuilder::new())
            .map_err(|e| e.to_string())?;
        Ok(Audio {
            out: Some(Out {
                manager,
                effects,
                ambience,
                music,
                scored,
            }),
            volumes: None,
            library: Library::default(),
            scores: Default::default(),
            heard_from: Default::default(),
            listing: None,
            asked: Default::default(),
            ears: None,
            voices: Vec::new(),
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
        let [master, music, effects, ambience] = volumes.heard();
        out.manager.main_track().set_volume(decibels(master), now);
        out.effects.set_volume(decibels(effects), now);
        out.ambience.set_volume(decibels(ambience), now);
        out.music.set_volume(decibels(music), now);
    }

    /// The volumes last set.
    pub fn volumes(&self) -> Option<&options::Audio> {
        self.volumes.as_ref()
    }

    /// Plays one of `sound`'s recordings, picked at random, on `bus`, from nowhere. Says whether
    /// it played: not without sound, or a sound the library doesn't hold.
    pub fn play(&mut self, bus: Bus, sound: &Sound) -> bool {
        self.start(bus, sound, How::default())
    }

    /// Plays `sound` on `bus` from `from`, in feet in the world, as `play` does.
    pub fn play_at(&mut self, bus: Bus, sound: &Sound, from: [f64; 3]) -> bool {
        self.start(
            bus,
            sound,
            How {
                at: Some(from),
                ..How::default()
            },
        )
    }

    /// Puts your ears where `ears` says, for the sounds played from places.
    pub fn hear_from(&mut self, ears: Ears) {
        self.ears = Some(ears);
    }

    /// Plays `sound` on `bus` as `how` says: from a place, as loud and to the side as the ears
    /// last placed hear it, or from nowhere. Too far off to hear, it doesn't play. With too many
    /// playing, the one that matters least is dropped, or this one if it matters less. Says
    /// whether it played.
    pub fn start(&mut self, bus: Bus, sound: &Sound, how: How) -> bool {
        let (share, pan) = match (how.at, self.ears) {
            (Some(from), Some(ears)) => ears.hear(from),
            _ => (1.0, 0.0),
        };
        if share < HEARD_UNTIL {
            return false;
        }
        if self.asked.len() == ASKED_KEPT {
            self.asked.pop_front();
        }
        self.asked.push_back(sound.sound.clone());
        let Some(out) = self.out.as_mut() else {
            return false;
        };
        let worth = sound.volume * share + if how.mine || how.at.is_none() { MINE } else { 0.0 };
        self.voices
            .retain(|v| v.handle.state() != kira::sound::PlaybackState::Stopped);
        if self.voices.len() >= MOST_VOICES {
            let least = (0..self.voices.len())
                .min_by(|a, b| self.voices[*a].worth.total_cmp(&self.voices[*b].worth))
                .expect("voices");
            if self.voices[least].worth >= worth {
                return false;
            }
            let mut dropped = self.voices.swap_remove(least);
            dropped.handle.stop(fade());
        }
        let recordings = match sound.built_in {
            true => crate::sounds::built_in(&sound.sound),
            false => self.library.recordings(&sound.sound),
        };
        if recordings.is_empty() {
            return false;
        }
        let mut data = recordings[fastrand::usize(..recordings.len())]
            .volume(amplitude_decibels(sound.volume * share))
            .panning(kira::Panning(pan))
            .playback_rate(sound.pitch_at(fastrand::f64() * 2.0 - 1.0));
        if how.looped {
            data = data.loop_region(..);
        }
        if how.delay > 0.0 {
            data = data.start_time(kira::StartTime::Delayed(std::time::Duration::from_secs_f64(
                how.delay,
            )));
        }
        let track = match bus {
            Bus::Effects => &mut out.effects,
            Bus::Ambience => &mut out.ambience,
            Bus::Music => &mut out.music,
        };
        match track.play(data) {
            Ok(handle) => {
                self.voices.push(Voice {
                    handle,
                    worth,
                    held_by: how.held_by,
                });
                true
            }
            Err(e) => {
                tracing::warn!("sound {} didn't play: {e}", sound.sound);
                false
            }
        }
    }

    /// Plays a piece of music, on music's bus: a score's piece, which dips under stingers, or
    /// with `over` one that plays over them, a stinger or cue. None without sound.
    pub fn play_piece(
        &mut self,
        playing: crate::synth::Playing,
        over: bool,
    ) -> Option<crate::synth::PieceHandle> {
        let out = self.out.as_mut()?;
        let track = if over { &mut out.music } else { &mut out.scored };
        track
            .play(playing)
            .map_err(|e| tracing::warn!("music didn't play: {e}"))
            .ok()
    }

    /// Brings scores' pieces to `share` of their loudness over `seconds`, as under a stinger, or
    /// back with 1.
    pub fn duck(&mut self, share: f64, seconds: f64) {
        if let Some(out) = &mut self.out {
            out.scored.set_volume(
                amplitude_decibels(share),
                Tween {
                    duration: std::time::Duration::from_secs_f64(seconds.max(0.0)),
                    ..Tween::default()
                },
            );
        }
    }

    /// Fades out the sounds run `run` held, as its cast or channel ends.
    pub fn hush(&mut self, run: u64) {
        for v in self.voices.iter_mut().filter(|v| v.held_by == Some(run)) {
            v.handle.stop(fade());
        }
        self.voices.retain(|v| v.held_by != Some(run));
    }

    /// How many sounds are playing, or waiting to.
    pub fn voices(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.handle.state() != kira::sound::PlaybackState::Stopped)
            .count()
    }

    /// The sounds asked for lately and near enough to hear, the last last, played or not.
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
