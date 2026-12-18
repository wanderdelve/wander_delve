//! A character's own keys in play. A character plays with your keys from Options, the same for
//! every character, unless it keeps its own, which the server keeps with it, so they follow it to
//! another machine. The Key settings window turns that on, the first time from a copy of your keys,
//! or off, which keeps its own for when it's on again, and changes the keys it plays with: its own,
//! or yours, as Options does.

use std::sync::Arc;

use wanderdelve_protocol::create::CharacterKeys;
use wanderdelve_protocol::login::Credentials;

use crate::keys::KeyBindings;
use crate::keys_editor::KeysEditor;
use crate::loading::Loading;
use crate::net::{self, Login};
use crate::phone_windows::{OnPhone, Side};
use crate::pins::Pins;
use crate::solo::Host;
use crate::theme;

/// What the Key settings window says of whose keys it changes.
const YOURS: &str = "These are your keys, for every character that doesn't keep its own.";
const ITS_OWN: &str = "These are this character's keys, for it alone.";

/// Where a character's keys are kept.
#[derive(Clone)]
pub enum Store {
    /// On a server, read and kept by logging in as the app does.
    Server {
        addr: String,
        pins: Arc<Pins>,
        who: Option<Credentials>,
    },
    /// On the app's own server, playing alone.
    Alone,
}

/// A character's keys while you play it.
pub struct Keys {
    /// Where its keys are kept, and whose character it is, or none for one played by its own
    /// name, which can't keep keys.
    store: Option<(Store, String, i64)>,
    /// Its own keys, once read, if it's ever had any.
    own: Option<KeyBindings>,
    /// Whether it plays with its own keys.
    plays_own: bool,
    /// Whether its keys have been read. Till they are, they can't be changed, or a change would
    /// write over those it has.
    read: bool,
    /// Asking the server for its keys, or to keep them, and what it said.
    asking: Option<Loading<Result<CharacterKeys, String>>>,
    problem: Option<String>,
    /// Whether the Key settings window is open.
    pub open: bool,
    editor: KeysEditor,
}

impl Keys {
    /// Keys for no character: it plays with yours.
    pub fn none() -> Keys {
        Keys {
            store: None,
            own: None,
            plays_own: false,
            read: false,
            asking: None,
            problem: None,
            open: false,
            editor: KeysEditor::default(),
        }
    }

    /// The keys of the character `login` plays, kept in `store`.
    pub fn new(store: Store, login: &Login) -> Keys {
        let store = match login {
            Login::Player { name, character } => Some((store, name.clone(), *character)),
            Login::Named(_) => None,
        };
        Keys {
            store,
            own: None,
            plays_own: false,
            read: false,
            asking: None,
            problem: None,
            open: false,
            editor: KeysEditor::default(),
        }
    }

    /// Where the character is kept, its player and its id, or none for one played by its own name.
    pub fn kept(&self) -> Option<&(Store, String, i64)> {
        self.store.as_ref()
    }

    /// The keys to play with: its own, if it keeps them, or yours.
    pub fn bindings<'a>(&'a self, yours: &'a KeyBindings) -> &'a KeyBindings {
        self.own.as_ref().filter(|_| self.plays_own).unwrap_or(yours)
    }

    /// Asks where its keys are kept for them, as play starts.
    pub fn read(&mut self, ctx: &egui::Context, host: Option<&Host>) {
        self.ask(ctx, host, None);
    }

    /// Takes in what the server said, once it has.
    pub fn poll(&mut self) {
        let Some(answer) = self.asking.as_ref().and_then(Loading::take) else {
            return;
        };
        self.asking = None;
        match answer {
            Ok(keys) => {
                self.plays_own = keys.own;
                self.own = keys.keys.map(KeyBindings::with_changes);
                self.read = true;
                self.problem = None;
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// The Key settings window, while it's open: whether the character keeps its own keys, and the
    /// keys it plays with, its own or `yours`, to change. Gives whether yours changed, to save.
    pub fn window(&mut self, ctx: &egui::Context, yours: &mut KeyBindings, host: Option<&Host>) -> bool {
        if !self.open {
            return false;
        }
        let yours_before = yours.clone();
        let mut open = true;
        let mut changed = false;
        let mut again = false;
        egui::Window::new("Key settings")
            .open(&mut open)
            .default_size([560.0, 600.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                if self.store.is_none() {
                    ui.label(theme::muted(YOURS));
                    self.editor.ui(ui, yours);
                    return;
                }
                let keeps = egui::Checkbox::new(&mut self.plays_own, "This character keeps its own keys");
                if ui.add_enabled(self.read, keeps).changed() {
                    if self.plays_own && self.own.is_none() {
                        self.own = Some(yours.clone());
                    }
                    self.editor.stop();
                    changed = true;
                }
                if let Some(problem) = &self.problem {
                    ui.label(theme::muted(format!("The server said: {problem}")));
                    again = !self.read && ui.button("Try again").clicked();
                }
                match self.own.as_mut().filter(|_| self.plays_own) {
                    Some(own) => {
                        ui.label(theme::muted(ITS_OWN));
                        let before = own.clone();
                        self.editor.ui(ui, own);
                        changed |= *own != before;
                    }
                    // Which keys it plays with isn't known till they're read.
                    None if !self.read && self.problem.is_none() => {
                        ui.label(theme::muted("Reading its keys…"));
                    }
                    None => {
                        ui.label(theme::muted(YOURS));
                        self.editor.ui(ui, yours);
                    }
                }
            });
        if !open {
            self.open = false;
            self.editor.stop();
        }
        if changed {
            let keys = CharacterKeys {
                own: self.plays_own,
                keys: self.own.as_ref().map(|k| k.changes().clone()),
            };
            self.ask(ctx, host, Some(keys));
        } else if again {
            self.problem = None;
            self.read(ctx, host);
        }
        *yours != yours_before
    }

    /// Asks for the character's keys, keeping `set` first if given.
    fn ask(&mut self, ctx: &egui::Context, host: Option<&Host>, set: Option<CharacterKeys>) {
        let Some((store, player, id)) = self.store.clone() else {
            return;
        };
        match store {
            Store::Server { addr, pins, who } => {
                self.asking = Some(Loading::start(ctx, move || {
                    net::keys(&addr, &pins, &player, id, who.as_ref(), set.as_ref())
                }));
            }
            Store::Alone => {
                let answer = match host {
                    Some(host) => host.keys(&player, id, set),
                    None => Err("the game has stopped".into()),
                };
                self.asking = Some(Loading::done(answer));
            }
        }
    }
}
