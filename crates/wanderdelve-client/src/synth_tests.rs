//! Music's pieces: MIDI through a soundfont, fading, ending and ringing out.

use kira::AudioManagerSettings;
use kira::Frame;
use kira::backend::mock::{MockBackend, MockBackendSettings};

use crate::audio::Audio;
use crate::synth::{Font, Piece, Playing, Render, TAIL_S};

const RATE: f64 = 48_000.0;

/// A RIFF chunk: its id, size and data, padded to an even length.
fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn list(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut data = kind.to_vec();
    for c in chunks {
        data.extend(c);
    }
    chunk(b"LIST", &data)
}

fn name(n: &str) -> Vec<u8> {
    let mut out = n.as_bytes().to_vec();
    out.resize(20, 0);
    out
}

fn words(ws: &[u16]) -> Vec<u8> {
    ws.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// A soundfont of one instrument, a looped sine at A 440, for any program.
pub(crate) fn tone_font() -> Font {
    Font::read(&tone_font_sf2()).expect("the tone font")
}

/// The SF2 file of `tone_font`.
pub(crate) fn tone_font_sf2() -> Vec<u8> {
    const PERIOD: usize = 100;
    const LEN: u32 = 1000;
    let mut smpl: Vec<i16> = (0..LEN as usize)
        .map(|i| ((i % PERIOD) as f64 / PERIOD as f64 * std::f64::consts::TAU).sin() * 16000.0)
        .map(|v| v as i16)
        .collect();
    smpl.extend([0; 46]);
    let smpl: Vec<u8> = smpl.iter().flat_map(|v| v.to_le_bytes()).collect();
    let preset = |n: &str, bag: u16| [name(n), words(&[0, 0, bag]), vec![0; 12]].concat();
    let inst = |n: &str, bag: u16| [name(n), words(&[bag])].concat();
    let mut shdr = name("Sine");
    for v in [0, LEN, 0, LEN, 44_100] {
        shdr.extend(u32::to_le_bytes(v));
    }
    shdr.extend([69, 0]);
    shdr.extend(words(&[0, 1]));
    let shdr = [shdr, name("EOS"), vec![0; 26]].concat();
    let sf2 = [
        b"sfbk".to_vec(),
        list(b"INFO", &[chunk(b"ifil", &words(&[2, 1]))]),
        list(b"sdta", &[chunk(b"smpl", &smpl)]),
        list(
            b"pdta",
            &[
                chunk(b"phdr", &[preset("Tone", 0), preset("EOP", 1)].concat()),
                chunk(b"pbag", &words(&[0, 0, 1, 0])),
                chunk(b"pmod", &[0; 10]),
                chunk(b"pgen", &words(&[41, 0, 0, 0])),
                chunk(b"inst", &[inst("Tone", 0), inst("EOI", 1)].concat()),
                chunk(b"ibag", &words(&[0, 0, 2, 0])),
                chunk(b"imod", &[0; 10]),
                chunk(b"igen", &words(&[54, 1, 53, 0, 0, 0])),
                chunk(b"shdr", &shdr),
            ],
        ),
    ]
    .concat();
    chunk(b"RIFF", &sf2)
}

/// A piece of one note, A 440, held `beats` beats at 120 a minute.
pub(crate) fn note(beats: u16) -> Piece {
    Piece::read(&note_midi(beats)).expect("the note")
}

/// The MIDI file of `note`.
pub(crate) fn note_midi(beats: u16) -> Vec<u8> {
    let ticks = beats as u32 * 480;
    let var = [
        0x80 | (ticks >> 14) as u8 & 0x7f,
        0x80 | (ticks >> 7) as u8 & 0x7f,
        ticks as u8 & 0x7f,
    ];
    let track = [
        &[0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20][..],
        &[0, 0xc0, 0],
        &[0, 0x90, 69, 100],
        &var,
        &[0x80, 69, 64],
        &[0, 0xff, 0x2f, 0],
    ]
    .concat();
    // Format 0, one track, 480 ticks a beat, big-endian as MIDI is.
    [
        &b"MThd"[..],
        &6u32.to_be_bytes(),
        &[0, 0, 0, 1, 0x01, 0xe0],
        b"MTrk",
        &(track.len() as u32).to_be_bytes(),
        &track,
    ]
    .concat()
}

/// Renders `seconds` of `render`, giving the loudest sample.
fn loudest(render: &mut Render, seconds: f64) -> f32 {
    let mut out = vec![Frame::ZERO; (seconds * RATE) as usize];
    render.fill(&mut out, 1.0 / RATE);
    out.iter()
        .map(|f| f.left.abs().max(f.right.abs()))
        .fold(0.0, f32::max)
}

fn playing(beats: u16, looped: bool, fade_in: f64) -> Playing {
    Playing {
        font: tone_font(),
        piece: note(beats),
        looped,
        fade_in,
    }
}

#[test]
fn a_piece_knows_how_long_it_plays() {
    assert!((note(2).seconds() - 1.0).abs() < 1e-6);
    assert!(Piece::read(b"not midi").is_err());
    assert!(Font::read(b"not a font").is_err());
}

#[test]
fn a_piece_sounds_its_notes_then_rings_out_and_finishes() {
    let (mut render, handle) = Render::of(playing(1, false, 0.0));
    assert!(loudest(&mut render, 0.3) > 0.01, "it sounds");
    assert!(!handle.ended());
    loudest(&mut render, 0.5);
    assert!(handle.ended(), "past its last note");
    assert!(!handle.finished(), "still ringing out");
    loudest(&mut render, TAIL_S);
    assert!(handle.finished());
    assert_eq!(loudest(&mut render, 0.1), 0.0);
}

#[test]
fn a_looped_piece_plays_on() {
    let (mut render, handle) = Render::of(playing(1, true, 0.0));
    loudest(&mut render, 2.0);
    assert!(!handle.ended());
    assert!(loudest(&mut render, 0.3) > 0.01);
}

#[test]
fn a_piece_fades_in_and_stops_by_fading_out() {
    let (mut render, handle) = Render::of(playing(8, false, 1.0));
    let start = loudest(&mut render, 0.05);
    let later = {
        loudest(&mut render, 0.9);
        loudest(&mut render, 0.2)
    };
    assert!(start < later / 4.0, "faded in from {start} to {later}");
    handle.stop(0.5);
    loudest(&mut render, 0.3);
    assert!(!handle.finished(), "still fading");
    loudest(&mut render, 0.3);
    assert!(handle.finished() && handle.ended());
}

#[test]
fn a_fade_can_dip_and_come_back() {
    let (mut render, handle) = Render::of(playing(8, false, 0.0));
    let full = loudest(&mut render, 0.2);
    handle.fade(0.25, 0.0);
    let dipped = loudest(&mut render, 0.2);
    assert!(dipped < full * 0.3, "{dipped} under {full}");
    handle.fade(1.0, 0.1);
    loudest(&mut render, 0.1);
    assert!(loudest(&mut render, 0.2) > full * 0.8);
}

#[test]
fn pieces_play_on_music_with_sound_and_not_without() {
    let mut audio = Audio::<MockBackend>::on(AudioManagerSettings {
        backend_settings: MockBackendSettings::default(),
        ..Default::default()
    })
    .unwrap();
    assert!(audio.play_piece(playing(1, false, 0.0), false).is_some());
    assert!(audio.play_piece(playing(1, false, 0.0), true).is_some());
    audio.duck(0.6, 0.4);
    let mut silent = Audio::<MockBackend>::silent();
    assert!(silent.play_piece(playing(1, false, 0.0), false).is_none());
    silent.duck(0.6, 0.4);
}
