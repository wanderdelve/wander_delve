//! Screens, and how one leads to another.

use crate::Shared;

/// One screen of the app, such as Start or Options. The app keeps them in a stack: the top one
/// shows, and Back returns to the one under it.
pub trait Screen {
    /// The screen's name, shown in its header.
    fn title(&self) -> &str;

    /// Draws the screen for a frame, and says where to go next.
    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav;

    /// Called when the screen comes back to the top, as the one over it closes, so it can look
    /// again at what may have changed.
    fn returned(&mut self, _shared: &mut Shared) {}

    /// Called as you leave the app's window, for another or by minimizing it.
    fn left_window(&mut self, _shared: &Shared) {}

    /// Whether the app draws a header with Back and the title over this screen. The first
    /// screen draws its own.
    fn has_header(&self) -> bool {
        true
    }

    /// Whether this screen fills the window to its edges, as the world view does, with no margin
    /// round it.
    fn fills_window(&self) -> bool {
        false
    }

    /// Whether what's typed in a field is kept when a click, Escape or saving ends the typing,
    /// before any of them is acted on, as in the editors.
    fn keeps_typing(&self) -> bool {
        false
    }

    /// Whether it's laid out to fit a phone's screen at full size, a point to the phone's own.
    /// One that isn't shrinks to fit.
    fn fits_a_phone(&self) -> bool {
        true
    }

    /// How big this screen's drawn: the app's usual size, but play's scales with the window.
    fn ui_share(&self, _shared: &Shared) -> crate::ui_scale::Size {
        crate::ui_scale::Size::Usual
    }
}

/// Where to go after a frame.
#[derive(Default)]
pub enum Nav {
    /// Stay on this screen.
    #[default]
    Stay,
    /// Open another screen over this one.
    Open(Box<dyn Screen>),
    /// Return to the screen under this one.
    Back,
    /// Return this many screens down, as when a series of screens is done.
    BackBy(usize),
    /// Close the app.
    Quit,
}

impl Nav {
    /// Opens `screen` over this one.
    pub fn open(screen: impl Screen + 'static) -> Self {
        Nav::Open(Box::new(screen))
    }
}
