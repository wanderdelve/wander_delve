//! Music: scores, and the conductor that plays a place's score as play goes on, a port of the old
//! client's `conductor.js`. It plays an exploring piece for the time of day, never the one it
//! played last, then the score's silence, then another. Coming to a new place fades to its score,
//! playing its entering cue first unless the place had it within the score's cooldown. Stingers
//! play over the music, which dips under them.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;

use crate::synth::{Piece, PieceHandle};

/// How loud the music stays under a stinger.
pub const DUCK: f64 = 0.6;
const DUCK_S: f64 = 0.4;
const UNDUCK_S: f64 = 1.5;
/// The quiet after an entering cue before the music comes in.
pub const AFTER_CUE_S: f64 = 1.0;

/// What a piece of a score is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Plays while you're in the place, with silence between.
    Explore,
    /// A soft cue as you come in.
    Enter,
    /// The stingers, over the music.
    QuestDone,
    LevelUp,
    Death,
}

/// The time of day a piece is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum When {
    Day,
    Night,
    #[default]
    Any,
}

/// When a score's pieces play, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    /// The silence between exploring pieces, least and most.
    pub silence: [f64; 2],
    #[serde(default = "fade_in")]
    pub fade_in: f64,
    #[serde(default = "fade_out")]
    pub fade_out: f64,
    #[serde(default = "enter_cooldown")]
    pub enter_cooldown: f64,
}

fn fade_in() -> f64 {
    2.0
}
fn fade_out() -> f64 {
    3.0
}
fn enter_cooldown() -> f64 {
    900.0
}

/// A piece of a score, as its JSON lists it.
#[derive(Debug, Clone, Deserialize)]
struct Listed {
    file: String,
    kind: Kind,
    #[serde(default)]
    when: When,
}

#[derive(Debug, Deserialize)]
struct ScoreJson {
    soundfont: String,
    timing: Timing,
    pieces: Vec<Listed>,
}

/// A piece of a score, read.
#[derive(Clone)]
pub struct ScorePiece {
    pub file: String,
    pub kind: Kind,
    pub when: When,
    pub piece: Piece,
}

/// A score: the music for a place.
pub struct Score {
    /// What places call it, such as `stock-music:market-town`.
    pub name: String,
    /// The soundfont it plays through, as `<package>:<name>`.
    pub soundfont: String,
    pub timing: Timing,
    /// Those that read: a piece whose file is missing or broken is left out.
    pub pieces: Vec<ScorePiece>,
}

impl Score {
    /// The score `name` from its `score.json` and its pieces' files, each read by `file`, held by
    /// package `owner`: a soundfont it names bare is that package's own.
    pub fn read(
        name: &str,
        owner: &str,
        json: &[u8],
        file: impl Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<Score, String> {
        let mut read: ScoreJson = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        if !read.soundfont.contains(':') {
            read.soundfont = format!("{owner}:{}", read.soundfont);
        }
        let pieces = read
            .pieces
            .into_iter()
            .filter_map(|p| {
                let piece = file(&p.file).map(|bytes| Piece::read(&bytes));
                match piece {
                    Some(Ok(piece)) => Some(ScorePiece {
                        file: p.file,
                        kind: p.kind,
                        when: p.when,
                        piece,
                    }),
                    Some(Err(e)) => {
                        tracing::warn!("score {name}'s {} doesn't read: {e}", p.file);
                        None
                    }
                    None => {
                        tracing::warn!("score {name} has no {}", p.file);
                        None
                    }
                }
            })
            .collect();
        Ok(Score {
            name: name.to_string(),
            soundfont: read.soundfont,
            timing: read.timing,
            pieces,
        })
    }
}

/// What the conductor plays on: the audio, through the scores' soundfont.
pub trait Stand {
    /// Plays `piece`, fading in over `fade_in` seconds: a score's piece, or with `over` a cue or
    /// stinger over the music. None when it can't.
    fn play(&mut self, piece: &Piece, fade_in: f64, over: bool) -> Option<PieceHandle>;
    /// Brings a score's pieces to `share` of their loudness over `seconds`.
    fn duck(&mut self, share: f64, seconds: f64);
}

/// What the conductor's doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Nothing to play.
    Idle,
    /// Waiting for an entering cue to end.
    Cue,
    Playing,
    /// Between pieces.
    Silence,
}

/// Plays a place's score as play goes on.
pub struct Conductor {
    score: Option<Arc<Score>>,
    place: Option<String>,
    night: bool,
    state: State,
    /// When the cue or silence ends.
    until: f64,
    /// The file of each kind of each score it played last.
    played: HashMap<(String, Kind), String>,
    /// When each place's entering cue last played.
    cued: HashMap<String, f64>,
    /// The score's piece playing.
    music: Option<PieceHandle>,
    /// The cue or stinger playing.
    over: Option<PieceHandle>,
    unduck_at: Option<f64>,
    random: Box<dyn FnMut() -> f64>,
}

impl Conductor {
    /// A conductor picking pieces and silences with `random`, a number in [0, 1) each call.
    pub fn new(random: Box<dyn FnMut() -> f64>) -> Conductor {
        Conductor {
            score: None,
            place: None,
            night: false,
            state: State::Idle,
            until: 0.0,
            played: HashMap::new(),
            cued: HashMap::new(),
            music: None,
            over: None,
            unduck_at: None,
            random,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// The score playing, if any.
    pub fn score(&self) -> Option<&str> {
        self.score.as_ref().map(|s| s.name.as_str())
    }

    /// The place you're in, as last set.
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }

    pub fn set_night(&mut self, night: bool) {
        self.night = night;
    }

    /// You're in `place` now, whose score is `score`, or none for silence, at `now` seconds. A
    /// place is any key, the same each time you come back to it.
    pub fn set_place(
        &mut self,
        place: Option<&str>,
        score: Option<Arc<Score>>,
        now: f64,
        stand: &mut dyn Stand,
    ) {
        let name = score.as_ref().map(|s| s.name.clone());
        if place == self.place.as_deref() && name.as_deref() == self.score() {
            return;
        }
        let came = place != self.place.as_deref();
        self.place = place.map(str::to_string);
        if name.as_deref() == self.score() {
            if came && name.is_some() {
                self.enter_cue(now, stand);
            }
            return;
        }
        if let Some(music) = self.music.take() {
            music.stop(self.timing().fade_out);
        }
        self.score = score;
        self.state = State::Idle;
        if self.score.is_some() && !self.enter_cue(now, stand) {
            self.next(stand);
        }
    }

    fn timing(&self) -> Timing {
        self.score.as_ref().map(|s| s.timing).unwrap_or(Timing {
            silence: [0.0, 0.0],
            fade_in: fade_in(),
            fade_out: fade_out(),
            enter_cooldown: enter_cooldown(),
        })
    }

    /// Plays the score's entering cue for the place, if it has one and the place hasn't had it
    /// within the cooldown, the music waiting for it. Says whether it played.
    fn enter_cue(&mut self, now: f64, stand: &mut dyn Stand) -> bool {
        let place = self.place.clone().unwrap_or_default();
        if let Some(at) = self.cued.get(&place)
            && now - at < self.timing().enter_cooldown
        {
            return false;
        }
        let Some(cue) = self.pick(Kind::Enter) else {
            return false;
        };
        self.cued.insert(place, now);
        self.over = stand.play(&cue.piece, 0.0, true);
        if self.state != State::Playing {
            self.state = State::Cue;
            self.until = now + cue.piece.seconds() + AFTER_CUE_S;
        }
        true
    }

    /// Plays the score's stinger of `kind` over the music, if it has one, at `now`.
    pub fn sting(&mut self, kind: Kind, now: f64, stand: &mut dyn Stand) {
        let Some(stinger) = self.pick(kind) else {
            return;
        };
        stand.duck(DUCK, DUCK_S);
        self.over = stand.play(&stinger.piece, 0.0, true);
        self.unduck_at = Some(now + (stinger.piece.seconds() - UNDUCK_S / 2.0).max(0.0));
    }

    /// A piece of `kind` from the score, for the time of day when it has one, and not the one of
    /// that kind it played last when there's another.
    fn pick(&mut self, kind: Kind) -> Option<ScorePiece> {
        let score = self.score.clone()?;
        let all: Vec<&ScorePiece> = score.pieces.iter().filter(|p| p.kind == kind).collect();
        let now = if self.night { When::Night } else { When::Day };
        let timed: Vec<&ScorePiece> = all
            .iter()
            .copied()
            .filter(|p| p.when == When::Any || p.when == now)
            .collect();
        let pool = if timed.is_empty() { all } else { timed };
        let key = (score.name.clone(), kind);
        let last = self.played.get(&key);
        let fresh: Vec<&ScorePiece> = pool.iter().copied().filter(|p| Some(&p.file) != last).collect();
        let choices = if fresh.is_empty() { pool } else { fresh };
        if choices.is_empty() {
            return None;
        }
        let at = ((self.random)() * choices.len() as f64) as usize;
        let choice = choices[at.min(choices.len() - 1)].clone();
        self.played.insert(key, choice.file.clone());
        Some(choice)
    }

    /// The next exploring piece, fading in as what played fades out.
    fn next(&mut self, stand: &mut dyn Stand) {
        let Some(piece) = self.pick(Kind::Explore) else {
            self.state = State::Idle;
            return;
        };
        let timing = self.timing();
        if let Some(old) = self.music.take() {
            old.stop(timing.fade_out);
        }
        self.music = stand.play(&piece.piece, timing.fade_in, false);
        self.state = State::Playing;
    }

    /// Moves the music on at `now` seconds. Call it every frame or so.
    pub fn tick(&mut self, now: f64, stand: &mut dyn Stand) {
        if let Some(at) = self.unduck_at
            && now >= at
        {
            stand.duck(1.0, UNDUCK_S);
            self.unduck_at = None;
        }
        let ended = self.music.as_ref().is_none_or(PieceHandle::ended);
        if self.state == State::Playing && ended {
            let [least, most] = self.timing().silence;
            self.state = State::Silence;
            self.until = now + least + (self.random)() * (most - least);
        } else if matches!(self.state, State::Silence | State::Cue) && now >= self.until {
            self.next(stand);
        }
    }

    /// Stops everything, fading out over `seconds`, and forgets the place, so the next one
    /// starts afresh.
    pub fn stop(&mut self, seconds: f64) {
        for handle in [self.music.take(), self.over.take()].into_iter().flatten() {
            handle.stop(seconds);
        }
        self.score = None;
        self.place = None;
        self.state = State::Idle;
    }
}
