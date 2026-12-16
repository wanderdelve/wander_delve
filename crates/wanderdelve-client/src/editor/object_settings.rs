//! One placed object's own settings as the Pick tool shows them, as the old browser editor's
//! were: the label its tooltip shows, the text read by clicking it, with its look, whether the
//! Library keeps it and its set; and whether its light shines only at night. A change to them
//! is the settings to set, each null to take away.

use serde_json::{Map, Value, json};
use wanderdelve_edit::placing::OwnOr;

/// The looks a text can have, the first if it says none.
pub const LOOKS: [&str; 4] = ["parchment", "page", "stone", "wood"];
/// The longest a label may be, letters.
pub const LABEL_MAX: usize = 80;

/// What an object says to read, as fields to type in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readable {
    pub label: String,
    pub text: String,
    pub look: String,
    pub in_library: bool,
    pub set: String,
    /// The lore its text tells, as its settings link it, which go and come back with the text.
    pub lore: Option<Value>,
}

impl Readable {
    /// What `settings` say, or nothing.
    pub fn of(settings: Option<&Map<String, Value>>) -> Readable {
        let text = |key: &str| {
            settings
                .and_then(|s| s.get(key))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let look = text("look");
        Readable {
            label: text("label"),
            text: text("text"),
            look: if look.is_empty() {
                LOOKS[0].to_string()
            } else {
                look
            },
            in_library: settings
                .and_then(|s| s.get("inLibrary"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            set: text("set"),
            lore: settings.and_then(|s| s.get("lore")).cloned(),
        }
    }

    /// The settings that say it, each null to take away: a blank label none, no text none of
    /// the text's own, and its look and Library only where they aren't the defaults.
    pub fn settings(&self) -> Map<String, Value> {
        let mut out = Map::new();
        let line = self.label.replace('\n', " ");
        let label: String = line.chars().take(LABEL_MAX).collect();
        out.insert(
            "label".into(),
            if label.trim().is_empty() {
                Value::Null
            } else {
                json!(label)
            },
        );
        let has_text = !self.text.trim().is_empty();
        let own = |on: bool, v: Value| if has_text && on { v } else { Value::Null };
        out.insert("text".into(), own(true, json!(self.text)));
        out.insert("look".into(), own(self.look != LOOKS[0], json!(self.look)));
        out.insert("inLibrary".into(), own(self.in_library, json!(true)));
        out.insert(
            "set".into(),
            own(!self.set.trim().is_empty(), json!(self.set.trim())),
        );
        if let Some(lore) = &self.lore {
            out.insert("lore".into(), own(true, lore.clone()));
        }
        out
    }
}

/// Whether an object shines only at night, as its settings say or its kind's light does.
pub fn night(settings: Option<&Map<String, Value>>, kinds: bool) -> bool {
    settings
        .and_then(|s| s.get("light"))
        .and_then(|l| l.get("night"))
        .and_then(Value::as_bool)
        .unwrap_or(kinds)
}

/// The change that has an object shine only at night or not, `wanted`, where its kind's light
/// does `kinds`: its own only where it differs.
pub fn night_change(wanted: bool, kinds: bool) -> OwnOr<bool> {
    if wanted == kinds {
        OwnOr::AsKind
    } else {
        OwnOr::Own(wanted)
    }
}
