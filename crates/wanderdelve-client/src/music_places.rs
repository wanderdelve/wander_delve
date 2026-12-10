//! Which score plays where, and play's music: places name scores, and the most specific you're in
//! that names one wins: a cave network, in its air; a location, inside its outline; its region; a zone; a continent; the
//! world. `none` names silence. A score named with its package, `<package>:<name>`, is that
//! package's; a bare name is the world's own, `music/<name>/score.json` in its files. Ports the old client's `places.js` and
//! `play/music.js`.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use wanderdelve_protocol::messages::{Character, QuestEntry, ServerMessage};
use wanderdelve_world::areas::in_polygon;
use wanderdelve_world::source::Source;

use kira::backend::Backend;

use crate::audio::Audio;
use crate::music::{Conductor, Kind, Score, Stand};
use crate::synth::{Font, Piece, PieceHandle, Playing};

/// A score's name that means silence.
pub const NO_SCORE: &str = "none";
/// How often play looks where you are, in seconds.
const LOOK_S: f64 = 0.5;

/// A location's scores and its region's outline.
#[derive(Debug, Clone, Default)]
struct Spot {
    id: String,
    score: Option<String>,
    region_score: Option<String>,
    region: Vec<[f64; 2]>,
}

/// The scores places name on a continent.
#[derive(Debug, Clone, Default)]
pub struct Places {
    continent: String,
    world: Option<String>,
    continent_score: Option<String>,
    zones: HashMap<String, String>,
    spots: Vec<Spot>,
    /// Cave networks' scores, by network.
    caves: HashMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WorldJson {
    score: Option<String>,
    continents: Vec<ContinentJson>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ContinentJson {
    key: String,
    score: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LayoutJson {
    zones: Vec<Named>,
    locations: Vec<Named>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CaveLayoutJson {
    networks: Vec<NetworkJson>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NetworkJson {
    slug: String,
    score: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Named {
    id: String,
    score: Option<String>,
    region_score: Option<String>,
}

impl Places {
    /// The scores places name on `continent`, from the world's files.
    pub fn read(source: &Source, continent: &str) -> Places {
        let world: WorldJson = source
            .settings()
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let lists = source.land_lists(continent, &[("zones", "zones"), ("locations", "locations")]);
        let layout: LayoutJson = serde_json::from_value(lists).unwrap_or_default();
        let (_, locations) = wanderdelve_world::World::zones_in(source, continent);
        let lists = source.land_lists(continent, &[("networks", "cave-networks")]);
        let caves: CaveLayoutJson = serde_json::from_value(lists).unwrap_or_default();
        let spots = layout
            .locations
            .into_iter()
            .map(|l| Spot {
                region: locations
                    .iter()
                    .find(|o| o.id == l.id)
                    .map(|o| o.region.clone())
                    .unwrap_or_default(),
                id: l.id,
                score: l.score,
                region_score: l.region_score,
            })
            .collect();
        Places {
            continent: continent.to_string(),
            continent_score: world
                .continents
                .iter()
                .find(|c| c.key == continent)
                .and_then(|c| c.score.clone()),
            world: world.score,
            zones: layout
                .zones
                .into_iter()
                .filter_map(|z| Some((z.id, z.score?)))
                .collect(),
            spots,
            caves: caves
                .networks
                .into_iter()
                .filter_map(|n| Some((n.slug, n.score?)))
                .collect(),
        }
    }

    /// The continent they're on.
    pub fn continent(&self) -> &str {
        &self.continent
    }

    /// The place whose score plays, and the score, none for silence, in cave network `cave`, if
    /// you're in one, and `zone` and `location`, as the server says you're in them, at `at`
    /// ([x, z]); none where nothing names one.
    pub fn at(
        &self,
        cave: Option<&str>,
        zone: &str,
        location: &str,
        at: [f64; 2],
    ) -> Option<(String, Option<String>)> {
        let inside = self
            .spots
            .iter()
            .find(|s| !location.is_empty() && s.id == location);
        let region = inside.or_else(|| {
            self.spots
                .iter()
                .find(|s| s.region.len() >= 3 && in_polygon(&s.region, at))
        });
        let pairs = [
            (
                cave.map(|c| format!("cave:{c}")),
                cave.and_then(|c| self.caves.get(c).cloned()),
            ),
            (
                inside.map(|s| format!("location:{}", s.id)),
                inside.and_then(|s| s.score.clone()),
            ),
            (
                region.map(|s| format!("region:{}", s.id)),
                region.and_then(|s| s.region_score.clone()),
            ),
            (Some(format!("zone:{zone}")), self.zones.get(zone).cloned()),
            (
                Some(format!("continent:{}", self.continent)),
                self.continent_score.clone(),
            ),
            (Some("world".to_string()), self.world.clone()),
        ];
        pairs.into_iter().find_map(|(place, score)| {
            let score = score?;
            Some((place?, (score != NO_SCORE).then_some(score)))
        })
    }
}

/// The stinger `message` calls for, judged before play takes it in, from `you` and the quests in
/// your log: your death, your level going up, or a quest leaving your log as one you've finished.
pub fn stinger(message: &ServerMessage, you: Option<&Character>, log: &[QuestEntry]) -> Option<Kind> {
    let you = you?;
    match message {
        ServerMessage::Died(m) if m.id == you.id => Some(Kind::Death),
        ServerMessage::Level(m) if m.id == you.id && m.level > you.level => Some(Kind::LevelUp),
        ServerMessage::QuestLog(m) => log
            .iter()
            .any(|q| !m.quests.iter().any(|n| n.id == q.id) && m.finished.contains(&q.id))
            .then_some(Kind::QuestDone),
        _ => None,
    }
}

/// Where you are, for the music.
pub struct Here<'a> {
    pub source: &'a Source,
    pub continent: &'a str,
    pub zone: &'a str,
    pub location: &'a str,
    /// The cave network you're in, if any.
    pub cave: Option<&'a str>,
    pub at: [f64; 2],
    pub night: bool,
}

/// Plays pieces on the audio through a font.
struct Through<'a, B: Backend> {
    audio: &'a mut Audio<B>,
    font: Option<Font>,
}

impl<B: Backend> Stand for Through<'_, B> {
    fn play(&mut self, piece: &Piece, fade_in: f64, over: bool) -> Option<PieceHandle> {
        let playing = Playing {
            font: self.font.clone()?,
            piece: piece.clone(),
            looped: false,
            fade_in,
        };
        self.audio.play_piece(playing, over)
    }

    fn duck(&mut self, share: f64, seconds: f64) {
        self.audio.duck(share, seconds);
    }
}

/// Play's music: the score for where you are, played by a conductor.
pub struct Music {
    conductor: Conductor,
    places: Option<Places>,
    /// Scores read, by what places call them; none for one that doesn't read.
    kept: HashMap<String, Option<Arc<Score>>>,
    /// The font the score playing plays through.
    font: Option<Font>,
    /// Seconds since play began, and when it next looks where you are.
    clock: f64,
    look_at: f64,
}

impl Default for Music {
    fn default() -> Music {
        Music::new(Box::new(fastrand::f64))
    }
}

impl Music {
    /// Music picking with `random`, a number in [0, 1) each call.
    pub fn new(random: Box<dyn FnMut() -> f64>) -> Music {
        Music {
            conductor: Conductor::new(random),
            places: None,
            kept: HashMap::new(),
            font: None,
            clock: 0.0,
            look_at: 0.0,
        }
    }

    /// The score playing, if any.
    pub fn score(&self) -> Option<&str> {
        self.conductor.score()
    }

    pub fn conductor(&self) -> &Conductor {
        &self.conductor
    }

    /// The score `name` names, read once: one of a package's, or the world's own.
    fn score_named<B: Backend>(
        &mut self,
        name: &str,
        source: &Source,
        audio: &Audio<B>,
    ) -> Option<Arc<Score>> {
        if let Some(kept) = self.kept.get(name) {
            return kept.clone();
        }
        let owner = match source {
            Source::Package(p) => p.slug.as_str(),
            Source::Files(_) => "",
        };
        let read = match name.contains(':') {
            true => audio.scores.score(name),
            false => source.score(name).and_then(|(json, dir)| {
                Score::read(name, owner, &json, |f| source.asset(&format!("{dir}/{f}")))
                    .map_err(|e| tracing::warn!("score {name} doesn't read: {e}"))
                    .ok()
            }),
        };
        if read.is_none() {
            tracing::warn!("no score {name}");
        }
        let read = read.map(Arc::new);
        self.kept.insert(name.to_string(), read.clone());
        read
    }

    /// Moves the music on `dt` seconds, for where you are, or none out of the world. It plays
    /// only while there's sound and the music's turned up.
    pub fn frame<B: Backend>(&mut self, dt: f64, here: Option<Here>, audio: &mut Audio<B>) {
        self.clock += dt;
        let muted = audio.volumes().is_some_and(|v| v.master == 0 || v.music == 0);
        if !audio.is_on() || muted {
            if self.conductor.score().is_some() {
                self.conductor.stop(1.0);
            }
            return;
        }
        if let Some(here) = here
            && self.clock >= self.look_at
        {
            self.look_at = self.clock + LOOK_S;
            self.look(here, audio);
        }
        let font = self.font.clone();
        self.conductor.tick(self.clock, &mut Through { audio, font });
    }

    fn look<B: Backend>(&mut self, here: Here, audio: &mut Audio<B>) {
        if self
            .places
            .as_ref()
            .is_none_or(|p| p.continent() != here.continent)
        {
            self.places = Some(Places::read(here.source, here.continent));
        }
        let at = self
            .places
            .as_ref()
            .and_then(|p| p.at(here.cave, here.zone, here.location, here.at));
        let (place, score) = match at {
            Some((place, Some(name))) => (Some(place), self.score_named(&name, here.source, audio)),
            Some((place, None)) => (Some(place), None),
            None => (None, None),
        };
        // A score waits for its font.
        if let Some(score) = &score {
            match audio.scores.font(&score.soundfont) {
                Some(font) => self.font = Some(font),
                None => return,
            }
        }
        self.conductor.set_night(here.night);
        let font = self.font.clone();
        self.conductor
            .set_place(place.as_deref(), score, self.clock, &mut Through { audio, font });
    }

    /// Plays the score's stinger of `kind` over the music.
    pub fn sting<B: Backend>(&mut self, kind: Kind, audio: &mut Audio<B>) {
        let font = self.font.clone();
        self.conductor
            .sting(kind, self.clock, &mut Through { audio, font });
    }

    /// Stops the music, fading out over `seconds`.
    pub fn stop(&mut self, seconds: f64) {
        self.conductor.stop(seconds);
    }
}

/// Leaving play fades its music out.
impl Drop for Music {
    fn drop(&mut self) {
        self.conductor.stop(1.0);
    }
}
