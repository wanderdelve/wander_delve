//! The app's screens as a stack, drawn a frame at a time.

use egui::{Key, Margin};

use crate::audio::Bus;
use crate::interface_sounds::{self, Cues};
use crate::screen::{Nav, Screen};
use crate::ui_scale::Size;
use crate::{Shared, theme};

/// The app: a stack of screens over what they share. The window calls [`App::ui`] each frame.
pub struct App {
    stack: Vec<Box<dyn Screen>>,
    shared: Shared,
    quit: bool,
    /// The interface's sounds waiting to come together.
    cues: Cues,
}

impl App {
    /// An app showing `first`, which Back never leaves.
    pub fn new(first: impl Screen + 'static, shared: Shared) -> Self {
        App {
            stack: vec![Box::new(first)],
            shared,
            quit: false,
            cues: Cues::default(),
        }
    }

    /// Opens `screen` over those showing, as a screen's Nav::Open does.
    pub fn open(&mut self, screen: impl Screen + 'static) {
        self.stack.push(Box::new(screen));
    }

    /// Tells every screen you've left the window.
    pub fn left_window(&mut self) {
        for screen in &mut self.stack {
            screen.left_window(&self.shared);
        }
    }

    /// Draws the top screen, and goes where it says. Escape is Back on every screen but the first.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // A screen asks for the world's view afresh each frame it shows it.
        self.shared.view = None;
        let can_go_back = self.stack.len() > 1;
        let screen = self.stack.last_mut().expect("the first screen stays");
        self.shared.audio.set_volumes(&self.shared.options.audio);
        let phone = self.shared.phone;
        let size = match screen.ui_share(&self.shared) {
            Size::Usual if phone && screen.fits_a_phone() => Size::Phone,
            size => size,
        };
        crate::ui_scale::apply(ui.ctx(), size);
        self.shared.audio.take_listed();
        crate::cutouts::set(ui.ctx(), &self.shared.cutouts);
        crate::phone_windows::set(ui.ctx(), self.shared.options.interface.phone_mode());

        crate::typing::keep(ui.ctx(), screen.keeps_typing());

        let mut nav = Nav::Stay;
        // On a phone what's touched keeps clear of the back swipe, the camera and the home swipe.
        let room = phone.then(|| {
            let (room, whole) = (crate::phone_windows::room(ui.ctx()), ui.ctx().content_rect());
            Margin {
                left: (room.left() - whole.left()) as i8,
                right: (whole.right() - room.right()) as i8,
                top: 6,
                bottom: (whole.bottom() - room.bottom()) as i8,
            }
        });
        if screen.has_header() {
            let (margin, heading) = match room {
                Some(room) => (Margin { bottom: 4, ..room }, 20.0),
                None => (Margin::symmetric(32, 14), 26.0),
            };
            egui::Panel::top("header")
                .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(margin))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if can_go_back && ui.button("‹ Back").clicked() {
                            nav = Nav::Back;
                        }
                        ui.add_space(12.0);
                        ui.label(theme::heading(screen.title(), heading).extra_letter_spacing(2.0));
                    });
                });
        }
        let frame = if screen.fills_window() {
            egui::Frame::new().fill(theme::BACKGROUND)
        } else {
            match room {
                Some(room) => theme::body_frame().inner_margin(room),
                None => theme::body_frame(),
            }
        };
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let asked = screen.ui(ui, &mut self.shared);
            if !matches!(asked, Nav::Stay) {
                nav = asked;
            }
        });
        if can_go_back
            && matches!(nav, Nav::Stay)
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            nav = Nav::Back;
        }
        if phone {
            crate::keyboard::clear(ui.ctx(), ui.layer_id(), self.shared.keyboard_top);
        }
        self.sound(ui.ctx());
        self.go(nav, ui.ctx());
    }

    /// Plays the interface's sounds asked for this frame, once they've come together.
    fn sound(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        for cue in interface_sounds::asked(ctx) {
            if let Some(cue) = self.cues.hear(cue, now) {
                self.shared.audio.play(Bus::Effects, &cue.sound());
            }
        }
        if let Some(cue) = self.cues.due(now) {
            self.shared.audio.play(Bus::Effects, &cue.sound());
        }
        if self.cues.waiting() {
            ctx.request_repaint_after(interface_sounds::TOGETHER);
        }
    }

    fn go(&mut self, nav: Nav, ctx: &egui::Context) {
        match nav {
            Nav::Stay => return,
            Nav::Open(screen) => self.stack.push(screen),
            Nav::Back => self.back_by(1),
            Nav::BackBy(n) => self.back_by(n),
            Nav::Quit => self.quit = true,
        }
        ctx.request_repaint();
    }

    /// Closes `n` screens, never the first, and tells the one left on top.
    fn back_by(&mut self, n: usize) {
        let n = n.min(self.stack.len() - 1);
        if n == 0 {
            return;
        }
        self.stack.truncate(self.stack.len() - n);
        if let Some(top) = self.stack.last_mut() {
            top.returned(&mut self.shared);
        }
    }

    /// Whether a screen asked to close the app.
    pub fn wants_quit(&self) -> bool {
        self.quit
    }

    /// The titles of the screens open, the first one first.
    pub fn titles(&self) -> Vec<&str> {
        self.stack.iter().map(|screen| screen.title()).collect()
    }

    /// What the screens share.
    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    /// What the screens share, to change.
    pub fn shared_mut(&mut self) -> &mut Shared {
        &mut self.shared
    }
}
