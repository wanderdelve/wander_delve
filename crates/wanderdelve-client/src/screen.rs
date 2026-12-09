//! Screens, and how one leads to another.

use crate::Shared;

/// One screen of the app, such as Start or Options. The app keeps them in a stack: the top one
/// shows, and Back returns to the one under it.
pub trait Screen {
    /// The screen's name, shown in its header.
    fn title(&self) -> &str;

    /// Draws the screen for a frame, and says where to go next.
    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav;

    /// Whether the app draws a header with Back and the title over this screen. The first
    /// screen draws its own.
    fn has_header(&self) -> bool {
        true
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
    /// Close the app.
    Quit,
}

impl Nav {
    /// Opens `screen` over this one.
    pub fn open(screen: impl Screen + 'static) -> Self {
        Nav::Open(Box::new(screen))
    }
}
