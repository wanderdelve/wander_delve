//! Music's conductor: a place's score, its pieces, silences, cues and stingers.

use std::sync::Arc;

use crate::music::{AFTER_CUE_S, Conductor, DUCK, Kind, Score, Stand, State};
use crate::synth::{Piece, PieceHandle};
use crate::synth_tests::note_midi;

/// What the conductor played, each piece known by how long it is.
#[derive(Default)]
struct Band {
    played: Vec<(f64, f64, bool, PieceHandle)>,
    ducks: Vec<(f64, f64)>,
}

impl Stand for Band {
    fn play(&mut self, piece: &Piece, fade_in: f64, over: bool) -> Option<PieceHandle> {
        let handle = PieceHandle::detached();
        self.played.push((piece.seconds(), fade_in, over, handle.clone()));
        Some(handle)
    }

    fn duck(&mut self, share: f64, seconds: f64) {
        self.ducks.push((share, seconds));
    }
}

impl Band {
    fn last(&self) -> &(f64, f64, bool, PieceHandle) {
        self.played.last().expect("something played")
    }
}

/// Each file a note of its own length: day-1 1 s, day-2 2 s, night-1 3 s, enter-1 0.5 s,
/// quest-done-1 4 s.
fn beats(file: &str) -> Option<u16> {
    Some(match file {
        "day-1.mid" => 2,
        "day-2.mid" => 4,
        "night-1.mid" => 6,
        "enter-1.mid" => 1,
        "quest-done-1.mid" => 8,
        _ => return None,
    })
}

fn score(name: &str, pieces: &str) -> Arc<Score> {
    let json =
        format!(r#"{{"soundfont": "fonts:tone", "timing": {{"silence": [10, 20]}}, "pieces": [{pieces}]}}"#);
    Arc::new(Score::read(name, "music", json.as_bytes(), |f| beats(f).map(note_midi)).unwrap())
}

fn town() -> Arc<Score> {
    score(
        "stock-audio:market-town",
        r#"{"file": "day-1.mid", "kind": "explore", "when": "day"},
           {"file": "day-2.mid", "kind": "explore", "when": "day"},
           {"file": "night-1.mid", "kind": "explore", "when": "night"},
           {"file": "enter-1.mid", "kind": "enter"},
           {"file": "quest-done-1.mid", "kind": "questDone"}"#,
    )
}

/// Picks the first choice each time, and the least silence.
fn conductor() -> Conductor {
    Conductor::new(Box::new(|| 0.0))
}

#[test]
fn a_score_reads_its_pieces_and_leaves_out_those_that_dont() {
    let s = score(
        "x",
        r#"{"file": "day-1.mid", "kind": "explore"}, {"file": "gone.mid", "kind": "death"}"#,
    );
    assert_eq!(s.pieces.len(), 1);
    assert_eq!(s.pieces[0].kind, Kind::Explore);
    assert_eq!(
        (
            s.timing.silence,
            s.timing.fade_in,
            s.timing.fade_out,
            s.timing.enter_cooldown
        ),
        ([10.0, 20.0], 2.0, 3.0, 900.0)
    );
    assert_eq!(s.soundfont, "fonts:tone");
    let broken = Score::read(
        "y",
        "music",
        br#"{"soundfont": "tone", "timing": {"silence": [1, 2]}, "pieces": [{"file": "a.mid", "kind": "explore"}]}"#,
        |_| Some(b"not midi".to_vec()),
    )
    .unwrap();
    assert!(broken.pieces.is_empty());
    assert_eq!(
        broken.soundfont, "music:tone",
        "a bare font is its score's package's own"
    );
    assert!(Score::read("z", "music", b"{}", |_| None).is_err());
}

#[test]
fn coming_to_a_place_plays_its_entering_cue_then_its_music() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    assert_eq!(c.score(), Some("stock-audio:market-town"));
    assert_eq!(c.state(), State::Cue);
    let (seconds, _, over, _) = band.last();
    assert_eq!((*seconds, *over), (0.5, true), "the cue, over the music");
    c.tick(0.5 + AFTER_CUE_S - 0.01, &mut band);
    assert_eq!(band.played.len(), 1, "waits for the cue and a breath");
    c.tick(0.5 + AFTER_CUE_S, &mut band);
    let (seconds, fade_in, over, _) = band.last();
    assert_eq!((*seconds, *fade_in, *over), (1.0, 2.0, false));
    assert_eq!(c.state(), State::Playing);
}

#[test]
fn a_place_has_its_cue_once_in_its_cooldown() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    c.set_place(Some("zone:b"), None, 10.0, &mut band);
    assert_eq!(c.state(), State::Idle);
    c.set_place(Some("zone:a"), Some(town()), 20.0, &mut band);
    assert_eq!(c.state(), State::Playing, "no cue this soon");
    assert!(!band.last().2);
    c.set_place(Some("zone:c"), Some(town()), 30.0, &mut band);
    assert!(band.last().2, "another place with the same score cues");
    c.stop(1.0);
    c.set_place(Some("zone:a"), Some(town()), 1000.0, &mut band);
    assert_eq!(c.state(), State::Cue, "past the cooldown");
}

#[test]
fn a_piece_ends_in_silence_then_another_plays() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    c.tick(2.0, &mut band);
    let first = band.last().0;
    band.last().3.end();
    c.tick(3.0, &mut band);
    assert_eq!(c.state(), State::Silence);
    c.tick(12.9, &mut band);
    assert_eq!(c.state(), State::Silence, "the least silence is 10 s");
    c.tick(13.0, &mut band);
    assert_eq!(c.state(), State::Playing);
    assert_ne!(band.last().0, first, "never the same twice running");
}

#[test]
fn night_plays_its_own_pieces_and_any_when_it_has_none() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_night(true);
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    c.tick(2.0, &mut band);
    assert_eq!(band.last().0, 3.0);
    let day_only = score(
        "day",
        r#"{"file": "day-1.mid", "kind": "explore", "when": "day"}"#,
    );
    c.set_place(Some("zone:b"), Some(day_only), 3.0, &mut band);
    assert_eq!(band.last().0, 1.0);
}

#[test]
fn a_new_score_fades_the_old_out() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    c.tick(2.0, &mut band);
    let old = band.last().3.clone();
    let other = score("other", r#"{"file": "day-2.mid", "kind": "explore"}"#);
    c.set_place(Some("zone:b"), Some(other), 5.0, &mut band);
    assert_eq!(old.stopping(), Some(3.0));
    assert_eq!(band.last().0, 2.0);
    c.set_place(Some("zone:b"), None, 6.0, &mut band);
    assert!(band.last().3.stopping().is_some());
    assert_eq!((c.state(), c.score()), (State::Idle, None));
}

#[test]
fn a_stinger_plays_over_the_music_which_dips_under_it() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    c.tick(2.0, &mut band);
    c.sting(Kind::QuestDone, 10.0, &mut band);
    let (seconds, _, over, _) = band.last();
    assert_eq!((*seconds, *over), (4.0, true));
    assert_eq!(band.ducks, [(DUCK, 0.4)]);
    c.tick(13.0, &mut band);
    assert_eq!(band.ducks.len(), 1);
    c.tick(13.25, &mut band);
    assert_eq!(band.ducks.last(), Some(&(1.0, 1.5)), "comes back up as it ends");
    let played = band.played.len();
    c.sting(Kind::Death, 20.0, &mut band);
    assert_eq!(
        band.played.len(),
        played,
        "a score with no such stinger stays quiet"
    );
}

#[test]
fn stopping_fades_everything_and_forgets_the_place() {
    let (mut c, mut band) = (conductor(), Band::default());
    c.set_place(Some("zone:a"), Some(town()), 0.0, &mut band);
    let cue = band.last().3.clone();
    c.stop(1.0);
    assert_eq!(cue.stopping(), Some(1.0));
    assert_eq!((c.state(), c.place(), c.score()), (State::Idle, None, None));
    c.tick(100.0, &mut band);
    assert_eq!(band.played.len(), 1);
}
