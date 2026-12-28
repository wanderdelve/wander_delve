//! Boss tracks: reading one, and playing it through a fight's phases to its end.

use std::sync::Arc;

use crate::boss_track::{BossPlayer, BossTrack, End, Part};
use crate::music::Stand;
use crate::synth::{Piece, PieceHandle};
use crate::synth_tests::note_midi;

/// What was played, each part known by how long it is, and its handle.
#[derive(Default)]
struct Band {
    played: Vec<(f64, PieceHandle)>,
}

impl Stand for Band {
    fn play(&mut self, piece: &Piece, _fade_in: f64, _over: bool) -> Option<PieceHandle> {
        let handle = PieceHandle::detached();
        self.played.push((piece.seconds(), handle.clone()));
        Some(handle)
    }

    fn duck(&mut self, _share: f64, _seconds: f64) {}
}

/// Each part a note of its own length at 120 beats a minute, so a 4/4 bar is 2 s: the intro and
/// bridges a bar, the loops two, the endings three beats.
fn beats(file: &str) -> Option<u16> {
    Some(match file {
        "intro.mid" | "bridge-2.mid" | "bridge-3.mid" => 4,
        "phase-1.mid" | "phase-2.mid" | "phase-3.mid" => 8,
        "victory.mid" | "wipe.mid" => 3,
        _ => return None,
    })
}

fn track(json: &str) -> Arc<BossTrack> {
    Arc::new(
        BossTrack::read("stock-audio:black-knight", "stock-audio", json.as_bytes(), |f| {
            beats(f).map(note_midi)
        })
        .unwrap(),
    )
}

fn knight() -> Arc<BossTrack> {
    track(
        r#"{"soundfont": "orchestral", "tempo": 120, "meter": [4, 4], "intro": "intro.mid",
            "phases": [{"loop": "phase-1.mid"}, {"loop": "phase-2.mid", "bridge": "bridge-2.mid"},
                       {"loop": "phase-3.mid", "bridge": "bridge-3.mid"}],
            "victory": "victory.mid", "wipe": "wipe.mid"}"#,
    )
}

/// Runs `player` on from `from` to `to` seconds, a frame each twentieth of a second.
fn run(player: &mut BossPlayer, band: &mut Band, from: f64, to: f64) {
    let mut t = from;
    while t < to - 1e-9 {
        t += 0.05;
        player.tick(t, band);
    }
}

#[test]
fn a_boss_track_reads_its_parts_and_its_bar() {
    let k = knight();
    assert_eq!(
        (k.bar_s, k.phases.len(), k.soundfont.as_str()),
        (2.0, 3, "stock-audio:orchestral")
    );
    assert!(k.intro.is_some() && k.victory.is_some() && k.phases[1].bridge.is_some());
    let waltz = track(
        r#"{"soundfont": "a:b", "tempo": 90, "meter": [6, 8], "phases": [{"loop": "phase-1.mid"}, {"loop": "gone.mid"}, {"loop": "phase-3.mid"}]}"#,
    );
    assert_eq!(waltz.bar_s, 2.0, "six eighths at 90 is three quarter-beats");
    assert_eq!(waltz.phases.len(), 1, "a phase that doesn't read ends them");
    let none = BossTrack::read(
        "x",
        "p",
        br#"{"soundfont": "a", "tempo": 100, "meter": [4, 4], "phases": [{"loop": "gone.mid"}]}"#,
        |_| None,
    );
    assert!(none.is_err());
}

#[test]
fn a_fight_plays_the_intro_then_loops_and_bridges_into_a_later_phase_at_a_bar_line() {
    let mut band = Band::default();
    let mut p = BossPlayer::start(knight(), 7, 0, 0.0, &mut band);
    assert_eq!(p.part(), Part::Intro);
    run(&mut p, &mut band, 0.0, 2.1);
    assert_eq!(p.part(), Part::Loop(0), "after its intro");
    run(&mut p, &mut band, 2.1, 6.1);
    assert_eq!((p.part(), band.played.len()), (Part::Loop(0), 3), "round again");
    p.hear(1, None);
    run(&mut p, &mut band, 6.1, 7.9);
    assert_eq!(p.part(), Part::Loop(0), "till the next bar line");
    run(&mut p, &mut band, 7.9, 8.1);
    assert_eq!(p.part(), Part::Bridge(1), "at the bar line");
    assert!(band.played[2].1.stopping().is_some(), "the loop gives way");
    run(&mut p, &mut band, 8.1, 10.1);
    assert_eq!(p.part(), Part::Loop(1));
    p.hear(1, Some(End::Won));
    run(&mut p, &mut band, 10.1, 12.1);
    assert_eq!(p.part(), Part::Ending, "its victory at the bar line");
    assert_eq!(band.played.last().unwrap().0, 1.5);
    run(&mut p, &mut band, 12.1, 14.0);
    assert!(p.done());
}

#[test]
fn a_fight_already_under_way_starts_in_its_phase_and_a_wipe_ends_it() {
    let mut band = Band::default();
    let mut p = BossPlayer::start(knight(), 7, 2, 0.0, &mut band);
    assert_eq!(p.part(), Part::Loop(2), "no intro partway through");
    p.hear(9, Some(End::Wiped));
    run(&mut p, &mut band, 0.0, 2.1);
    assert_eq!(p.part(), Part::Ending);
    let bare =
        track(r#"{"soundfont": "a:b", "tempo": 120, "meter": [4, 4], "phases": [{"loop": "phase-1.mid"}]}"#);
    let mut q = BossPlayer::start(bare, 8, 0, 0.0, &mut band);
    assert_eq!(q.part(), Part::Loop(0), "no intro to play");
    q.hear(0, Some(End::Won));
    run(&mut q, &mut band, 0.0, 2.1);
    assert!(q.done(), "no victory: it fades out");
    assert!(band.played.last().unwrap().1.stopping().is_some());
}
