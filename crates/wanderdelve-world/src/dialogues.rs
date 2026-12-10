//! Dialogues (worlds/dialogues.go): conversations placed NPCs have, from dialogues/<id>.json.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::creatures::read_game_data;
use crate::source::Source;

/// A conversation a placed NPC has: lines by key, from `start`, each with the NPC's text and your
/// choices. The first of its openings whose `when` holds for you starts it in place of `start`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Dialogue {
    pub id: String,
    pub start: String,
    pub openings: Vec<DialogueOpening>,
    pub lines: BTreeMap<String, DialogueLine>,
}

/// A line a dialogue starts at, when its `when` holds.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DialogueOpening {
    pub line: String,
    pub when: DialogueWhen,
}

/// What must all hold of your quests, by id, for an opening or a choice: those you've finished,
/// haven't, have in your log, and haven't.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DialogueWhen {
    pub finished: Vec<String>,
    pub not_finished: Vec<String>,
    pub in_log: Vec<String>,
    pub not_in_log: Vec<String>,
}

/// One thing an NPC says, and what you can say back. With no choices, it ends the conversation.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DialogueLine {
    pub text: String,
    pub choices: Vec<DialogueChoice>,
}

/// Something you can say back: it goes to the line `next` names, or does `do` (vendor, train,
/// home or close).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DialogueChoice {
    pub text: String,
    pub next: String,
    pub r#do: String,
    /// The NPC fully restores your health and mana first.
    pub restore: bool,
    /// It's offered only when this holds.
    pub when: Option<DialogueWhen>,
}

/// The world's dialogues by id, leaving out any whose start isn't one of its lines, and openings
/// at lines they haven't got.
pub(crate) fn read_dialogues(source: &Source) -> BTreeMap<String, Dialogue> {
    let mut out = BTreeMap::new();
    for mut d in read_game_data(source, "dialogues", |d: &Dialogue| d.id.as_str()) {
        if !d.lines.contains_key(&d.start) {
            tracing::warn!(
                "worlds: dialogue {} starts at a line it hasn't got: {:?}",
                d.id,
                d.start
            );
            continue;
        }
        let id = d.id.clone();
        d.openings.retain(|o| {
            let ok = d.lines.contains_key(&o.line);
            if !ok {
                tracing::warn!(
                    "worlds: dialogue {id} opens at a line it hasn't got: {:?}",
                    o.line
                );
            }
            ok
        });
        out.insert(d.id.clone(), d);
    }
    out
}
