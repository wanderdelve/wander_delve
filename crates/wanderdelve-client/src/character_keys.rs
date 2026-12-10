//! A character's own keys in play. A character plays with your keys from Options, the same for
//! every character, unless it keeps its own, which the server keeps with it, so they follow it to
//! another machine. The Key settings window turns that on, starting from your keys, or off, and
//! changes them.

use std::sync::Arc;

use wanderdelve_protocol::create::CharacterKeys;
use wanderdelve_protocol::login::Credentials;

use crate::keys::KeyBindings;
use crate::keys_editor::KeysEditor;
use crate::loading::Loading;
use crate::net::{self, Login};
use crate::pins::Pins;
use crate::solo::Host;
use crate::theme;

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
    /// Its own keys, once read, if it keeps them.
    own: Option<KeyBindings>,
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
        self.own.as_ref().unwrap_or(yours)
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
                self.own = keys.own.then(|| KeyBindings::with_changes(keys.keys));
                self.problem = None;
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// The Key settings window, while it's open: whether the character keeps its own keys, and
    /// those keys to change.
    pub fn window(&mut self, ctx: &egui::Context, yours: &KeyBindings, host: Option<&Host>) {
        if !self.open {
            return;
        }
        let mut open = true;
        let mut changed = false;
        egui::Window::new("Key settings")
            .open(&mut open)
            .default_size([560.0, 480.0])
            .show(ctx, |ui| {
                if self.store.is_none() {
                    ui.label(theme::muted("This character plays with your keys from Options."));
                    return;
                }
                let mut keeps = self.own.is_some();
                if ui
                    .checkbox(&mut keeps, "This character keeps its own keys")
                    .changed()
                {
                    self.own = keeps.then(|| yours.clone());
                    self.editor.stop();
                    changed = true;
                }
                if let Some(problem) = &self.problem {
                    ui.label(theme::muted(format!("The server said: {problem}")));
                }
                match &mut self.own {
                    Some(own) => {
                        let before = own.clone();
                        self.editor.ui(ui, own);
                        changed |= *own != before;
                    }
                    None => {
                        ui.label(theme::muted(
                            "It plays with your keys from Options. Keep its own to change them for it alone.",
                        ));
                    }
                }
            });
        if !open {
            self.open = false;
            self.editor.stop();
        }
        if changed {
            let keys = CharacterKeys {
                own: self.own.is_some(),
                keys: self.own.as_ref().map(|k| k.changes().clone()).unwrap_or_default(),
            };
            self.ask(ctx, host, Some(keys));
        }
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
