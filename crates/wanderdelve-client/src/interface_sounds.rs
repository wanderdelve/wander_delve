//! The interface's sounds, built into the app, quiet and from nowhere: a click for its buttons, a
//! page turning as a window opens and a book shutting as one closes, and a soft "no" for the
//! server's errors. What one press sets off plays once, at its most telling: a button that opens a
//! window turns the page without the click. Screens ask for one with [`ask`], and the app plays
//! them.

use std::time::{Duration, Instant};

use crate::sounds::Sound;

/// What the interface says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cue {
    Click,
    Close,
    Open,
    Error,
}

/// How long what one press sets off has to come together.
pub const TOGETHER: Duration = Duration::from_millis(30);

impl Cue {
    /// The interface's own sound it plays, built into the app, as loud as it plays it.
    pub fn sound(self) -> Sound {
        let (name, volume) = match self {
            Cue::Click => ("ui-click", 0.15),
            Cue::Close => ("ui-close", 0.2),
            Cue::Open => ("ui-open", 0.25),
            Cue::Error => ("ui-error", 0.3),
        };
        Sound {
            volume,
            ..Sound::built_in(name)
        }
    }

    /// The cue for a count of open windows going from `was` to `now`.
    pub fn windows(was: usize, now: usize) -> Option<Cue> {
        match now.cmp(&was) {
            std::cmp::Ordering::Greater => Some(Cue::Open),
            std::cmp::Ordering::Less => Some(Cue::Close),
            std::cmp::Ordering::Equal => None,
        }
    }
}

fn id() -> egui::Id {
    egui::Id::unique("interface sounds asked")
}

/// Asks for `cue` this frame.
pub fn ask(ctx: &egui::Context, cue: Cue) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Cue>>(id()).push(cue));
}

/// The cues asked for this frame, taken: the screens' and a click for each widget clicked.
pub fn asked(ctx: &egui::Context) -> Vec<Cue> {
    let mut cues = ctx.data_mut(|d| d.remove_temp::<Vec<Cue>>(id()).unwrap_or_default());
    let clicked = ctx.output(|o| {
        o.events
            .iter()
            .any(|e| matches!(e, egui::output::OutputEvent::Clicked(_)))
    });
    if clicked {
        cues.push(Cue::Click);
    }
    cues
}

/// The cues waiting to come together.
#[derive(Debug, Default)]
pub struct Cues {
    waiting: Option<(Cue, Instant)>,
}

impl Cues {
    /// Takes in `cue`, asked at `now`. An error plays at once and is returned; the rest wait.
    pub fn hear(&mut self, cue: Cue, now: Instant) -> Option<Cue> {
        if cue == Cue::Error {
            return Some(cue);
        }
        match &mut self.waiting {
            Some((waiting, _)) => *waiting = (*waiting).max(cue),
            None => self.waiting = Some((cue, now)),
        }
        None
    }

    /// The cue to play at `now`, if one has waited long enough.
    pub fn due(&mut self, now: Instant) -> Option<Cue> {
        match self.waiting {
            Some((cue, since)) if now.duration_since(since) >= TOGETHER => {
                self.waiting = None;
                Some(cue)
            }
            _ => None,
        }
    }

    /// Whether a cue is waiting.
    pub fn waiting(&self) -> bool {
        self.waiting.is_some()
    }
}
