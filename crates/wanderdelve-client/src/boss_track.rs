//! Boss tracks: music for a boss's fight, in place of the place's. A track is an intro, then a
//! loop for each of the boss's phases, played over and over while it lasts, with a bridge into
//! each later one, and its victory as the boss dies or its wipe as the fight resets. Every part
//! keeps the track's tempo and meter, and loops and bridges are whole bars, so the player moves on
//! at a bar line (boss-track.schema.json). Ports the old client's `bossPlayer.js`.

use std::sync::Arc;

use serde::Deserialize;

use crate::music::Stand;
use crate::synth::{Piece, PieceHandle};

/// How long the part playing takes to fade as the next comes in, and how long the music fades as a
/// track without an ending stops, in seconds.
const HANDOVER_S: f64 = 0.15;
const STOP_S: f64 = 2.0;

/// A phase's music: its loop, and the bridge into it from the phase before.
pub struct TrackPhase {
    pub looped: Piece,
    pub bridge: Option<Piece>,
}

/// A boss track, read.
pub struct BossTrack {
    pub name: String,
    /// The soundfont it plays through, as `<package>:<name>`.
    pub soundfont: String,
    /// How long a bar is, in seconds.
    pub bar_s: f64,
    pub intro: Option<Piece>,
    pub phases: Vec<TrackPhase>,
    pub victory: Option<Piece>,
    pub wipe: Option<Piece>,
}

#[derive(Deserialize)]
struct PhaseJson {
    #[serde(rename = "loop")]
    looped: String,
    bridge: Option<String>,
}

#[derive(Deserialize)]
struct TrackJson {
    soundfont: String,
    tempo: f64,
    meter: [u32; 2],
    intro: Option<String>,
    phases: Vec<PhaseJson>,
    victory: Option<String>,
    wipe: Option<String>,
}

impl BossTrack {
    /// The track `name` from its `boss.json` and its parts' files, each read by `file`, held by
    /// package `owner`: a soundfont it names bare is that package's own. A part that's missing or
    /// doesn't read is left out; a phase whose loop is, and all after it, too.
    pub fn read(
        name: &str,
        owner: &str,
        json: &[u8],
        file: impl Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<BossTrack, String> {
        let read: TrackJson = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        if read.tempo <= 0.0 || read.meter[0] == 0 || read.meter[1] == 0 {
            return Err("its tempo and meter can't be nothing".into());
        }
        let part = |f: &Option<String>| -> Option<Piece> {
            let f = f.as_deref()?;
            match file(f).map(|bytes| Piece::read(&bytes)) {
                Some(Ok(piece)) => Some(piece),
                Some(Err(e)) => {
                    tracing::warn!("boss track {name}'s {f} doesn't read: {e}");
                    None
                }
                None => {
                    tracing::warn!("boss track {name} has no {f}");
                    None
                }
            }
        };
        let phases: Vec<TrackPhase> = read
            .phases
            .iter()
            .map_while(|p| {
                Some(TrackPhase {
                    looped: part(&Some(p.looped.clone()))?,
                    bridge: part(&p.bridge),
                })
            })
            .collect();
        if phases.is_empty() {
            return Err("its first phase's loop doesn't read".into());
        }
        let soundfont = match read.soundfont.contains(':') {
            true => read.soundfont.clone(),
            false => format!("{owner}:{}", read.soundfont),
        };
        let beats = f64::from(read.meter[0]) * 4.0 / f64::from(read.meter[1]);
        Ok(BossTrack {
            name: name.to_string(),
            soundfont,
            bar_s: beats * 60.0 / read.tempo,
            intro: part(&read.intro),
            phases,
            victory: part(&read.victory),
            wipe: part(&read.wipe),
        })
    }
}

/// The part of a track playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Intro,
    /// The bridge into a phase.
    Bridge(usize),
    /// A phase's loop.
    Loop(usize),
    /// Its victory or wipe.
    Ending,
    /// Nothing more to play.
    Done,
}

/// How a fight ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Won,
    Wiped,
}

/// Plays a boss track through one boss's fight.
pub struct BossPlayer {
    track: Arc<BossTrack>,
    /// The boss.
    pub id: i64,
    part: Part,
    /// When the part playing started, and how long it is.
    started: f64,
    length: f64,
    /// When it last moved on, to see a bar line go by.
    last: f64,
    playing: Option<PieceHandle>,
    /// The phase the fight's in, and how it ended.
    phase: usize,
    end: Option<End>,
}

impl BossPlayer {
    /// Starts `track` for boss `id`'s fight, in its phase `phase`, at `now` seconds: its intro
    /// from the first phase, or straight into a later one's loop for a fight already under way.
    pub fn start(
        track: Arc<BossTrack>,
        id: i64,
        phase: usize,
        now: f64,
        stand: &mut dyn Stand,
    ) -> BossPlayer {
        let phase = phase.min(track.phases.len() - 1);
        let mut player = BossPlayer {
            track,
            id,
            part: Part::Done,
            started: now,
            length: 0.0,
            last: now,
            playing: None,
            phase,
            end: None,
        };
        match (phase, player.track.intro.clone()) {
            (0, Some(intro)) => player.play(Part::Intro, &intro, now, stand),
            _ => player.play_loop(phase, now, stand),
        }
        player
    }

    /// The part playing.
    pub fn part(&self) -> Part {
        self.part
    }

    /// Whether it's played all it will.
    pub fn done(&self) -> bool {
        self.part == Part::Done
    }

    /// The track playing.
    pub fn track(&self) -> &str {
        &self.track.name
    }

    /// The fight's in phase `phase` now, or ended as `end` says.
    pub fn hear(&mut self, phase: usize, end: Option<End>) {
        self.phase = phase.min(self.track.phases.len() - 1);
        if end.is_some() {
            self.end = end;
        }
    }

    /// Stops it, fading out over `seconds`.
    pub fn stop(&mut self, seconds: f64) {
        if let Some(p) = self.playing.take() {
            p.stop(seconds);
        }
        self.part = Part::Done;
    }

    fn play(&mut self, part: Part, piece: &Piece, now: f64, stand: &mut dyn Stand) {
        if let Some(p) = self.playing.take() {
            p.stop(HANDOVER_S);
        }
        self.playing = stand.play(piece, 0.0, false);
        self.part = part;
        self.started = now;
        self.length = piece.seconds();
    }

    fn play_loop(&mut self, k: usize, now: f64, stand: &mut dyn Stand) {
        let piece = self.track.phases[k].looped.clone();
        self.play(Part::Loop(k), &piece, now, stand);
    }

    /// Goes on from a part that's done or cut at a bar line: to its ending, or the phase the fight's
    /// in, through its bridge if it's a later one.
    fn go_on(&mut self, now: f64, stand: &mut dyn Stand) {
        if let Some(end) = self.end {
            let ending = match end {
                End::Won => self.track.victory.clone(),
                End::Wiped => self.track.wipe.clone(),
            };
            match ending {
                Some(piece) => self.play(Part::Ending, &piece, now, stand),
                None => self.stop(STOP_S),
            }
            return;
        }
        let into = self.phase;
        let later = match self.part {
            Part::Loop(k) => into > k,
            Part::Intro => into > 0,
            _ => false,
        };
        match self.track.phases[into].bridge.clone().filter(|_| later) {
            Some(piece) => self.play(Part::Bridge(into), &piece, now, stand),
            None => self.play_loop(into, now, stand),
        }
    }

    /// Moves the music on at `now` seconds. Call it every frame or so.
    pub fn tick(&mut self, now: f64, stand: &mut dyn Stand) {
        let last = std::mem::replace(&mut self.last, now);
        let over = now >= self.started + self.length;
        let bar = self.track.bar_s;
        let bars = |t: f64| ((t - self.started) / bar).floor();
        let bar_line = bars(now) > bars(last);
        match self.part {
            Part::Done => {}
            Part::Ending if over => {
                self.playing = None;
                self.part = Part::Done;
            }
            Part::Ending => {}
            Part::Intro | Part::Bridge(_) if over => self.go_on(now, stand),
            Part::Intro | Part::Bridge(_) => {}
            Part::Loop(k) => {
                let moving = self.end.is_some() || self.phase != k;
                if moving && (bar_line || over) {
                    self.go_on(now, stand);
                } else if over {
                    // Round again, on the beat it ended on.
                    let at = self.started + self.length;
                    self.play_loop(k, now, stand);
                    self.started = at;
                }
            }
        }
    }
}
