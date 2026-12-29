//! The keys for play's actions, which you can change. A key is a combo: the modifiers held, then
//! the key's code, as `Shift+Digit1`. Codes name a key by where it sits, so a binding stays put
//! whatever the keyboard's layout. Escape is never bound: it's always the way out.
//!
//! Combos are written as the old browser client wrote them, so a character's bindings mean the
//! same in both.

use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The modifiers, in the order a combo names them.
const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Meta"];

/// The action bars' slots: twelve to a bar, four bars along the bottom and two down the right.
pub const BAR_SLOTS: usize = 12;
/// How many action bars a desktop has.
pub const BAR_COUNT: usize = 6;
const SLOT_CODES: [&str; BAR_SLOTS] = [
    "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0",
    "Minus", "Equal",
];
/// The modifier each bar's slots take by default. The fourth bar and the two down the right have
/// no keys until you give them some.
const BAR_MODIFIERS: [Option<&str>; BAR_COUNT] = [Some(""), Some("Shift+"), Some("Alt+"), None, None, None];

/// Something a key does in play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// Its id, as bindings are kept by.
    pub id: String,
    /// What the key settings call it.
    pub label: String,
    /// The heading it's listed under.
    pub group: String,
    /// Its key unless you change it, `""` for none.
    pub default: String,
}

/// Every action, in the order the key settings list them.
pub static ACTIONS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    let named = [
        ("forward", "Move forward", "Moving", "KeyW"),
        ("back", "Move back", "Moving", "KeyS"),
        ("turnLeft", "Turn left", "Moving", "KeyA"),
        ("turnRight", "Turn right", "Moving", "KeyD"),
        ("strafeLeft", "Step left", "Moving", "KeyQ"),
        ("strafeRight", "Step right", "Moving", "KeyE"),
        ("jump", "Jump", "Moving", "Space"),
        ("lookBack", "Look behind (held)", "Moving", "KeyV"),
        ("autorun", "Autorun", "Moving", "KeyR"),
        ("walkRun", "Walk or run", "Moving", "KeyZ"),
        ("sit", "Sit or stand, or swim down", "Moving", "KeyX"),
        ("target", "Next target", "Fighting", "Tab"),
        ("focus", "Focus your target", "Fighting", ""),
        ("targetFocus", "Target your focus", "Fighting", ""),
        ("spellbook", "Spellbook", "Fighting", "KeyP"),
        ("talents", "Talents", "Fighting", "KeyT"),
        ("character", "Character", "Gear", "KeyC"),
        ("bags", "Backpack", "Gear", "KeyB"),
        ("map", "Map", "Finding your way", "KeyM"),
        ("quests", "Quest log", "Finding your way", "KeyL"),
        ("professions", "Professions", "Gear", "KeyN"),
        ("reputation", "Reputation", "Finding your way", "KeyU"),
        ("achievements", "Achievements", "Finding your way", "KeyY"),
        ("library", "Library", "Finding your way", "KeyJ"),
        ("secretsFound", "Secrets found", "Finding your way", ""),
        ("dungeons", "Dungeons", "Finding your way", ""),
        ("chat", "Open chat", "Chat", "Enter"),
        ("command", "Type a command", "Chat", "Slash"),
        ("social", "Social", "Chat", "KeyO"),
        ("keySettings", "Key settings", "Settings", "KeyK"),
    ];
    let mut actions: Vec<Action> = named
        .into_iter()
        .map(|(id, label, group, key)| Action {
            id: id.into(),
            label: label.into(),
            group: group.into(),
            default: key.into(),
        })
        .collect();
    actions.extend(
        crate::target_marks::key_actions()
            .into_iter()
            .map(|(id, label, key)| Action {
                id,
                label,
                group: "Marking".into(),
                default: key,
            }),
    );
    for (bar, modifier) in BAR_MODIFIERS.iter().enumerate() {
        for (slot, code) in SLOT_CODES.iter().enumerate() {
            actions.push(Action {
                id: slot_action(bar, slot),
                label: format!("Slot {}", slot + 1),
                group: format!("Action bar {}", bar + 1),
                default: modifier.map_or(String::new(), |m| format!("{m}{code}")),
            });
        }
    }
    actions
});

/// The id of a slot's action, counting bars and slots from 0: `bar1.1` is the first.
pub fn slot_action(bar: usize, slot: usize) -> String {
    format!("bar{}.{}", bar + 1, slot + 1)
}

fn action(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.id == id)
}

/// The combo a key press is, or `None` for Escape or a key we have no code for.
pub fn combo_of(key: egui::Key, modifiers: egui::Modifiers) -> Option<String> {
    let code = code_of(key)?;
    let held = [
        modifiers.ctrl,
        modifiers.alt,
        modifiers.shift,
        // On a Mac, Command; elsewhere, the Windows or Super key, which egui doesn't report.
        modifiers.mac_cmd,
    ];
    let mut parts: Vec<&str> = MODIFIERS
        .iter()
        .zip(held)
        .filter_map(|(name, held)| held.then_some(*name))
        .collect();
    parts.push(&code);
    Some(parts.join("+"))
}

/// Whether `key` is a modifier on its own, which waits for the key it's held with.
pub fn is_modifier(key: egui::Key) -> bool {
    use egui::Key;
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
            | Key::Fn
    )
}

/// A key's code, named by where it sits, as browsers name it: `KeyW`, `Digit1`, `Space`.
pub fn code_of(key: egui::Key) -> Option<String> {
    use egui::Key;
    let name = key.name();
    let code = match key {
        Key::Escape => return None,
        Key::A
        | Key::B
        | Key::C
        | Key::D
        | Key::E
        | Key::F
        | Key::G
        | Key::H
        | Key::I
        | Key::J
        | Key::K
        | Key::L
        | Key::M
        | Key::N
        | Key::O
        | Key::P
        | Key::Q
        | Key::R
        | Key::S
        | Key::T
        | Key::U
        | Key::V
        | Key::W
        | Key::X
        | Key::Y
        | Key::Z => {
            format!("Key{name}")
        }
        Key::Num0
        | Key::Num1
        | Key::Num2
        | Key::Num3
        | Key::Num4
        | Key::Num5
        | Key::Num6
        | Key::Num7
        | Key::Num8
        | Key::Num9 => format!("Digit{}", &name[name.len() - 1..]),
        Key::ArrowUp => "ArrowUp".into(),
        Key::ArrowDown => "ArrowDown".into(),
        Key::ArrowLeft => "ArrowLeft".into(),
        Key::ArrowRight => "ArrowRight".into(),
        Key::Space => "Space".into(),
        Key::Tab => "Tab".into(),
        Key::Enter => "Enter".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Delete".into(),
        Key::Insert => "Insert".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
        Key::Minus => "Minus".into(),
        Key::Equals => "Equal".into(),
        Key::Slash => "Slash".into(),
        Key::Backslash => "Backslash".into(),
        Key::Backtick => "Backquote".into(),
        Key::OpenBracket => "BracketLeft".into(),
        Key::CloseBracket => "BracketRight".into(),
        Key::Semicolon => "Semicolon".into(),
        Key::Quote => "Quote".into(),
        Key::Comma => "Comma".into(),
        Key::Period => "Period".into(),
        Key::F1
        | Key::F2
        | Key::F3
        | Key::F4
        | Key::F5
        | Key::F6
        | Key::F7
        | Key::F8
        | Key::F9
        | Key::F10
        | Key::F11
        | Key::F12 => name.into(),
        _ => return None,
    };
    Some(code)
}

/// A combo as people read it: `Shift 1`, `W`, `Space`. `""` for none.
pub fn label_of(combo: &str) -> String {
    if combo.is_empty() {
        return String::new();
    }
    let mut parts: Vec<&str> = combo.split('+').collect();
    let code = parts.pop().unwrap_or_default();
    let name = match code {
        "Minus" => "-".to_owned(),
        "Equal" => "=".to_owned(),
        "Slash" => "/".to_owned(),
        "Backslash" => "\\".to_owned(),
        "Backquote" => "`".to_owned(),
        "BracketLeft" => "[".to_owned(),
        "BracketRight" => "]".to_owned(),
        "Semicolon" => ";".to_owned(),
        "Quote" => "'".to_owned(),
        "Comma" => ",".to_owned(),
        "Period" => ".".to_owned(),
        "ArrowUp" => "↑".to_owned(),
        "ArrowDown" => "↓".to_owned(),
        "ArrowLeft" => "←".to_owned(),
        "ArrowRight" => "→".to_owned(),
        code => {
            if let Some(rest) = code.strip_prefix("Numpad") {
                format!("Num {rest}")
            } else {
                code.strip_prefix("Key")
                    .or_else(|| code.strip_prefix("Digit"))
                    .unwrap_or(code)
                    .to_owned()
            }
        }
    };
    parts.push(&name);
    parts.join(" ")
}

/// Your bindings: the defaults, with what you've changed over them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct KeyBindings {
    /// What you've changed, by action id: a combo, or `""` for none.
    changes: BTreeMap<String, String>,
}

/// What binding a key did.
#[derive(Debug, PartialEq, Eq)]
pub enum Bound {
    /// The key was bound.
    Bound {
        /// The action that had the key before, now left with none.
        moved_from: Option<&'static Action>,
    },
    /// The key can't be bound: Escape, or an unknown action.
    Refused,
}

impl KeyBindings {
    /// Bindings with `changes` over the defaults, leaving out any for an action there isn't.
    pub fn with_changes(changes: BTreeMap<String, String>) -> KeyBindings {
        let mut bindings = KeyBindings { changes };
        bindings.changes.retain(|id, _| action(id).is_some());
        bindings
    }

    /// What's changed from the defaults.
    pub fn changes(&self) -> &BTreeMap<String, String> {
        &self.changes
    }

    /// The combo an action is bound to, `""` for none.
    pub fn key_of(&self, id: &str) -> &str {
        match self.changes.get(id) {
            Some(combo) => combo,
            None => action(id).map_or("", |action| &action.default),
        }
    }

    /// Whether an action's key is its default one.
    pub fn is_default(&self, id: &str) -> bool {
        !self.changes.contains_key(id)
    }

    /// The actions bound to the key `code`, whatever modifiers are held with it: a moving key held
    /// down moves you whatever else you hold.
    pub fn held_by(&self, code: &str) -> Vec<&'static Action> {
        ACTIONS
            .iter()
            .filter(|a| {
                let key = self.key_of(&a.id);
                !key.is_empty() && key.rsplit('+').next() == Some(code)
            })
            .collect()
    }

    /// The action a combo does, if any.
    pub fn action_for(&self, combo: &str) -> Option<&'static Action> {
        ACTIONS.iter().find(|action| self.key_of(&action.id) == combo)
    }

    /// Binds an action to a combo. An action that had the combo is left with none.
    pub fn bind(&mut self, id: &str, combo: &str) -> Bound {
        if action(id).is_none() || combo.is_empty() || combo.rsplit('+').next() == Some("Escape") {
            return Bound::Refused;
        }
        let moved_from = ACTIONS
            .iter()
            .find(|other| other.id != id && self.key_of(&other.id) == combo);
        if let Some(other) = moved_from {
            self.set(&other.id, "");
        }
        self.set(id, combo);
        Bound::Bound { moved_from }
    }

    /// Leaves an action with no key.
    pub fn clear(&mut self, id: &str) {
        if action(id).is_some() {
            self.set(id, "");
        }
    }

    /// Puts an action back on its default key. Another action on that key keeps it too, until
    /// one of them is changed.
    pub fn reset(&mut self, id: &str) {
        self.changes.remove(id);
    }

    /// Puts every action back on its default key.
    pub fn reset_all(&mut self) {
        self.changes.clear();
    }

    fn set(&mut self, id: &str, combo: &str) {
        let default = action(id).map_or("", |action| &action.default);
        if combo == default {
            self.changes.remove(id);
        } else {
            self.changes.insert(id.to_owned(), combo.to_owned());
        }
    }
}
