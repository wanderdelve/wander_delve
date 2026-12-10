//! Music's pieces, MIDI played through a soundfont by rustysynth, each a kira sound of its own on
//! the music bus. A piece fades in and out by itself, and keeps sounding a little past its last
//! note, so its notes ring out.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use kira::Frame;
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};

/// How loud music plays, at the music volume's top.
pub const MUSIC_GAIN: f32 = 0.6;
/// How long a piece goes on sounding after its last note, for the notes to ring out.
pub const TAIL_S: f64 = 3.0;
/// The most frames rendered in one go.
const CHUNK: usize = 1024;

/// A soundfont, which pieces play through.
#[derive(Clone)]
pub struct Font(Arc<SoundFont>);

impl Font {
    /// A soundfont from an SF2 file's bytes.
    pub fn read(bytes: &[u8]) -> Result<Font, String> {
        SoundFont::new(&mut Cursor::new(bytes))
            .map(|f| Font(Arc::new(f)))
            .map_err(|e| format!("{e:?}"))
    }
}

/// A piece of music: a MIDI file.
#[derive(Clone)]
pub struct Piece(Arc<MidiFile>);

impl Piece {
    /// A piece from a Standard MIDI File's bytes.
    pub fn read(bytes: &[u8]) -> Result<Piece, String> {
        MidiFile::new(&mut Cursor::new(bytes))
            .map(|m| Piece(Arc::new(m)))
            .map_err(|e| format!("{e:?}"))
    }

    /// How long it plays, to its last note's end.
    pub fn seconds(&self) -> f64 {
        self.0.get_length()
    }
}

/// What a playing piece and its handle share.
#[derive(Default)]
struct Shared {
    /// The gain to fade to, as f32 bits.
    to: AtomicU32,
    /// How long the fade takes, in seconds, as f32 bits.
    over: AtomicU32,
    /// Counts fades asked for, so the sound sees a new one.
    fades: AtomicU64,
    /// Stop once faded out.
    stopping: AtomicBool,
    /// Past its last note.
    ended: AtomicBool,
    /// Done sounding, tail and all.
    finished: AtomicBool,
}

/// A piece to play: through `font`, once or over and over, fading in over `fade_in` seconds.
pub struct Playing {
    pub font: Font,
    pub piece: Piece,
    pub looped: bool,
    pub fade_in: f64,
}

impl SoundData for Playing {
    type Error = ();
    type Handle = PieceHandle;

    fn into_sound(self) -> Result<(Box<dyn Sound>, PieceHandle), ()> {
        let shared = Arc::new(Shared::default());
        let handle = PieceHandle(shared.clone());
        let mut render = Render::new(self, shared);
        render.begin();
        Ok((Box::new(render), handle))
    }
}

/// A piece that's playing.
#[derive(Clone)]
pub struct PieceHandle(Arc<Shared>);

impl PieceHandle {
    /// Fades to `gain`, 0 to 1, over `seconds`.
    pub fn fade(&self, gain: f32, seconds: f64) {
        self.0.to.store(gain.to_bits(), Ordering::Relaxed);
        self.0.over.store((seconds as f32).to_bits(), Ordering::Relaxed);
        self.0.fades.fetch_add(1, Ordering::Release);
    }

    /// Fades out over `seconds`, then stops.
    pub fn stop(&self, seconds: f64) {
        self.0.stopping.store(true, Ordering::Relaxed);
        self.fade(0.0, seconds);
    }

    /// Whether it's past its last note, or stopped.
    pub fn ended(&self) -> bool {
        self.0.ended.load(Ordering::Relaxed) || self.finished()
    }

    /// Whether it's done sounding.
    pub fn finished(&self) -> bool {
        self.0.finished.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
impl PieceHandle {
    /// A handle to no piece, for tests to end and watch.
    pub(crate) fn detached() -> PieceHandle {
        PieceHandle(Arc::new(Shared::default()))
    }

    /// Has it reached its last note, as for a test.
    pub(crate) fn end(&self) {
        self.0.ended.store(true, Ordering::Relaxed);
    }

    /// Whether it's been told to stop, and over how long.
    pub(crate) fn stopping(&self) -> Option<f32> {
        self.0
            .stopping
            .load(Ordering::Relaxed)
            .then(|| f32::from_bits(self.0.over.load(Ordering::Relaxed)))
    }
}

/// A piece rendering, as the sound does on the audio thread.
pub(crate) struct Render {
    font: Font,
    piece: Piece,
    looped: bool,
    /// Made at the device's rate, once it's known.
    sequencer: Option<MidiFileSequencer>,
    left: Vec<f32>,
    right: Vec<f32>,
    gain: f32,
    /// The fade under way: from, to, seconds in, seconds long.
    fading: Option<(f32, f32, f64, f64)>,
    fades_seen: u64,
    /// Seconds left of the tail, once past the last note.
    tail: f64,
    shared: Arc<Shared>,
}

impl Render {
    fn new(playing: Playing, shared: Arc<Shared>) -> Render {
        let fade_in = playing.fade_in;
        let render = Render {
            font: playing.font,
            piece: playing.piece,
            looped: playing.looped,
            sequencer: None,
            left: vec![0.0; CHUNK],
            right: vec![0.0; CHUNK],
            gain: if fade_in > 0.0 { 0.0 } else { 1.0 },
            fading: None,
            fades_seen: 0,
            tail: TAIL_S,
            shared,
        };
        if fade_in > 0.0 {
            PieceHandle(render.shared.clone()).fade(1.0, fade_in);
        }
        render
    }

    /// Takes up the fade asked for first, if any.
    fn begin(&mut self) {
        self.take_fade();
    }

    /// A piece playing `playing`, for tests to render.
    #[cfg(test)]
    pub(crate) fn of(playing: Playing) -> (Render, PieceHandle) {
        let shared = Arc::new(Shared::default());
        let handle = PieceHandle(shared.clone());
        let mut render = Render::new(playing, shared);
        render.begin();
        (render, handle)
    }

    fn take_fade(&mut self) {
        let fades = self.shared.fades.load(Ordering::Acquire);
        if fades == self.fades_seen {
            return;
        }
        self.fades_seen = fades;
        let to = f32::from_bits(self.shared.to.load(Ordering::Relaxed));
        let over = f32::from_bits(self.shared.over.load(Ordering::Relaxed)) as f64;
        if over <= 0.0 {
            self.gain = to;
            self.fading = None;
        } else {
            self.fading = Some((self.gain, to, 0.0, over));
        }
    }

    /// Fills `out` with the next frames, `dt` seconds apart.
    pub(crate) fn fill(&mut self, out: &mut [Frame], dt: f64) {
        self.take_fade();
        if self.shared.finished.load(Ordering::Relaxed) {
            out.fill(Frame::ZERO);
            return;
        }
        let sequencer = self.sequencer.get_or_insert_with(|| {
            let rate = (1.0 / dt).round() as i32;
            let synth = Synthesizer::new(&self.font.0, &SynthesizerSettings::new(rate))
                .expect("a synthesizer at the device's rate");
            let mut sequencer = MidiFileSequencer::new(synth);
            sequencer.play(&self.piece.0, self.looped);
            sequencer
        });
        for frames in out.chunks_mut(CHUNK) {
            let n = frames.len();
            sequencer.render(&mut self.left[..n], &mut self.right[..n]);
            for (i, frame) in frames.iter_mut().enumerate() {
                if let Some((from, to, at, over)) = &mut self.fading {
                    *at += dt;
                    let share = (*at / *over).min(1.0) as f32;
                    self.gain = *from + (*to - *from) * share;
                    if share >= 1.0 {
                        self.fading = None;
                    }
                }
                let g = self.gain * MUSIC_GAIN;
                *frame = Frame {
                    left: self.left[i] * g,
                    right: self.right[i] * g,
                };
            }
        }
        let seconds = out.len() as f64 * dt;
        let faded_out =
            self.shared.stopping.load(Ordering::Relaxed) && self.fading.is_none() && self.gain <= 0.0;
        if !self.looped && sequencer.end_of_sequence() {
            self.shared.ended.store(true, Ordering::Relaxed);
            self.tail -= seconds;
        }
        if faded_out || self.tail <= 0.0 {
            self.shared.ended.store(true, Ordering::Relaxed);
            self.shared.finished.store(true, Ordering::Relaxed);
        }
    }
}

impl Sound for Render {
    fn process(&mut self, out: &mut [Frame], dt: f64, _info: &Info) {
        self.fill(out, dt);
    }

    fn finished(&self) -> bool {
        self.shared.finished.load(Ordering::Relaxed)
    }
}
