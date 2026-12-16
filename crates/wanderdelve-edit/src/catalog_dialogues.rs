//! The dialogue editor, as the old browser editor had it (`dialogues/dialogueFile.js` and
//! `dialogueEditor.js`): a package's dialogues, each a graph of lines by key from `start`, each with
//! the NPC's text, your choices and `at`, its place in the editor's graph. A choice goes to the line
//! `next` names, or does one of DOES, and with `restore` has the NPC restore you first. A choice's
//! `when`, and an opening's, says what must hold of your quests: the game offers the choice only
//! then, and starts at the first opening whose `when` holds in place of `start`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::catalog::Catalog;

pub const DIALOGUES: &str = "dialogues";

/// What a choice can do in place of going to a line.
pub const DOES: [&str; 5] = ["close", "vendor", "train", "mail", "home"];

/// What a `when` can ask of a quest, and how the editor says each.
pub const WHEN: [(&str, &str); 4] = [
    ("finished", "finished"),
    ("notFinished", "not finished"),
    ("inLog", "in their log"),
    ("notInLog", "not in their log"),
];

/// Where a choice goes: a line, or something it does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Aim {
    Line(String),
    Do(String),
}

impl Aim {
    /// From the way the old editor wrote it: a line's key, or `do:<what>`.
    pub fn parse(text: &str) -> Aim {
        match text.strip_prefix("do:") {
            Some(d) => Aim::Do(d.to_string()),
            None => Aim::Line(text.to_string()),
        }
    }
}

/// What changes about a choice; None leaves it. `when` Some(None) takes its `when` away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceChange {
    pub text: Option<String>,
    pub aim: Option<Aim>,
    pub restore: Option<bool>,
    pub when: Option<Option<Map<String, Value>>>,
}

/// A dialogue as the list shows it: its id and the start of what it first says.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DialogueRow {
    pub id: String,
    pub label: String,
}

fn lines(d: &Map<String, Value>) -> Map<String, Value> {
    d.get("lines")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn start(d: &Map<String, Value>) -> String {
    d.get("start").and_then(Value::as_str).unwrap_or("").to_string()
}

fn openings(d: &Map<String, Value>) -> Vec<Value> {
    d.get("openings")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn choices_of(line: &Value) -> Vec<Value> {
    line.get("choices")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The quest ids a `when` names, with what it asks of each.
pub fn when_rows(when: &Value) -> Vec<(String, String)> {
    WHEN.iter()
        .flat_map(|(key, _)| {
            when.get(*key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|q| q.as_str())
                .map(|q| (key.to_string(), q.to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A `when` from rows of what's asked and of which quest, each once, or None with none.
pub fn when_of(rows: &[(String, String)]) -> Option<Map<String, Value>> {
    let mut when = Map::new();
    for (key, _) in WHEN {
        let mut ids: Vec<&str> = Vec::new();
        for (k, id) in rows {
            if k == key && !id.is_empty() && !ids.contains(&id.as_str()) {
                ids.push(id);
            }
        }
        if !ids.is_empty() {
            when.insert(key.into(), json!(ids));
        }
    }
    (!when.is_empty()).then_some(when)
}

/// Lines no one can get to from the start or an opening.
pub fn unreachable(d: &Map<String, Value>) -> Vec<String> {
    let all = lines(d);
    let mut seen = BTreeSet::new();
    let mut todo: Vec<String> = vec![start(d)];
    todo.extend(
        openings(d)
            .iter()
            .filter_map(|o| o.get("line").and_then(Value::as_str).map(str::to_string)),
    );
    while let Some(key) = todo.pop() {
        let Some(line) = all.get(&key) else { continue };
        if !seen.insert(key) {
            continue;
        }
        for c in choices_of(line) {
            if let Some(n) = c.get("next").and_then(Value::as_str) {
                todo.push(n.to_string());
            }
        }
    }
    all.keys().filter(|k| !seen.contains(*k)).cloned().collect()
}

/// What's wrong with a dialogue that the game would trip on, or that you'd want to know.
/// `quests`, if given, are the ids of the package's quests, for its `when`s to name.
pub fn dialogue_problems(d: &Map<String, Value>, quests: Option<&BTreeSet<String>>) -> Vec<String> {
    let mut out = Vec::new();
    let all = lines(d);
    let check_when = |when: &Value, what: &str, out: &mut Vec<String>| {
        let rows = when_rows(when);
        if rows.is_empty() {
            out.push(format!("{what} asks nothing of your quests."));
        }
        for (_, id) in rows {
            if quests.is_some_and(|q| !q.contains(&id)) {
                out.push(format!("{what} asks about quest {id}, which isn't there."));
            }
        }
    };
    let s = start(d);
    if !all.contains_key(&s) {
        out.push(format!("It starts at \"{s}\", which isn't one of its lines."));
    }
    for o in openings(d) {
        let line = o.get("line").and_then(Value::as_str).unwrap_or("");
        if !all.contains_key(line) {
            out.push(format!("It opens at \"{line}\", which isn't one of its lines."));
        }
        check_when(
            o.get("when").unwrap_or(&Value::Null),
            &format!("Opening at \"{line}\""),
            &mut out,
        );
    }
    for (key, line) in &all {
        if line
            .get("text")
            .and_then(Value::as_str)
            .is_none_or(|t| t.trim().is_empty())
        {
            out.push(format!("\"{key}\" says nothing."));
        }
        for (i, c) in choices_of(line).iter().enumerate() {
            let n = i + 1;
            if c.get("text")
                .and_then(Value::as_str)
                .is_none_or(|t| t.trim().is_empty())
            {
                out.push(format!("\"{key}\"'s choice {n} has no words."));
            }
            if let Some(next) = c.get("next").and_then(Value::as_str)
                && !all.contains_key(next)
            {
                out.push(format!(
                    "\"{key}\"'s choice {n} goes to \"{next}\", which isn't one of its lines."
                ));
            }
            if let Some(what) = c.get("do").and_then(Value::as_str)
                && !DOES.contains(&what)
            {
                out.push(format!(
                    "\"{key}\"'s choice {n} does {what}, which isn't one of {}.",
                    DOES.join(", ")
                ));
            }
            if let Some(when) = c.get("when") {
                check_when(when, &format!("\"{key}\"'s choice {n}"), &mut out);
            }
        }
    }
    for key in unreachable(d) {
        out.push(format!("Nothing leads to \"{key}\"."));
    }
    out
}

/// Checks a `when` is a set of WHEN keys, each a list of quest ids.
fn check_when(when: &Map<String, Value>) -> Result<(), String> {
    if when.is_empty() {
        return Err("a when asks something of your quests".into());
    }
    for (key, ids) in when {
        if !WHEN.iter().any(|(k, _)| k == key) {
            return Err(format!(
                "a when asks {}, not {key}",
                WHEN.map(|(k, _)| k).join(", ")
            ));
        }
        if !ids
            .as_array()
            .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string))
        {
            return Err(format!("a when's {key} is a list of quest ids"));
        }
    }
    Ok(())
}

impl Catalog {
    /// The package's dialogues, by id.
    pub fn dialogues(&self) -> Vec<DialogueRow> {
        self.of(DIALOGUES)
            .map(|(id, d)| {
                let text = lines(d)
                    .get(&start(d))
                    .and_then(|l| l.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let label = match text.chars().count() {
                    0 => id.to_string(),
                    n if n > 40 => format!("{id}: {}…", text.chars().take(39).collect::<String>()),
                    _ => format!("{id}: {text}"),
                };
                DialogueRow {
                    id: id.to_string(),
                    label,
                }
            })
            .collect()
    }

    /// Dialogue `id`.
    pub fn dialogue(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(DIALOGUES, id)
            .cloned()
            .ok_or_else(|| format!("there's no dialogue {id}"))
    }

    /// The ids of the quests on the package's Lands.
    pub fn quest_ids(&mut self) -> Result<BTreeSet<String>, String> {
        Ok(self
            .land_records("quests")?
            .into_iter()
            .map(|(_, id, _)| id)
            .collect())
    }

    /// The quests a dialogue can ask about: each one's id, and its name, level and Land, the lowest
    /// level first.
    pub fn quest_names(&mut self) -> Result<Vec<(String, String)>, String> {
        let many = self.lands()?.len() > 1;
        let mut all: Vec<(i64, String, String)> = Vec::new();
        for (land, id, q) in self.land_records("quests")? {
            let level = q.get("level").and_then(Value::as_i64).unwrap_or(1);
            let name = q.get("name").and_then(Value::as_str).unwrap_or(&id);
            let on = if many { format!(", {land}") } else { String::new() };
            all.push((level, format!("{name} ({level}){on}"), id));
        }
        all.sort();
        Ok(all.into_iter().map(|(_, name, id)| (id, name)).collect())
    }

    /// What's wrong with dialogue `id`, its `when`s checked against the package's quests.
    pub fn check_dialogue(&mut self, id: &str) -> Result<Vec<String>, String> {
        let d = self.dialogue(id)?;
        let quests = self.quest_ids()?;
        Ok(dialogue_problems(&d, Some(&quests)))
    }

    /// Adds a dialogue that says "Well met." and offers "Goodbye.". Gives its id.
    pub fn add_dialogue(&mut self) -> Result<String, String> {
        let mut taken: BTreeSet<String> = self.of(DIALOGUES).map(|(id, _)| id.to_string()).collect();
        let n = taken.len() as f64;
        let id = crate::building::new_id("dialogue", [n, 0.0, 0.0], &mut taken);
        let d = json!({
            "id": id,
            "start": "hello",
            "lines": {"hello": {"text": "Well met.", "at": [0, 0], "choices": [{"text": "Goodbye.", "do": "close"}]}},
        });
        let Value::Object(d) = d else { unreachable!() };
        self.set_record(DIALOGUES, &id, Some(d))?;
        Ok(id)
    }

    fn edit_dialogue<T>(
        &mut self,
        id: &str,
        f: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut d = self.dialogue(id)?;
        let out = f(&mut d)?;
        self.set_record(DIALOGUES, id, Some(d))?;
        Ok(out)
    }

    /// Adds a line saying `text` at `at` in the graph. Gives its key: line2, line3 and on.
    pub fn add_line(&mut self, id: &str, at: [f64; 2], text: &str) -> Result<String, String> {
        self.edit_dialogue(id, |d| {
            let mut all = lines(d);
            let key = (all.len() + 1..)
                .map(|n| format!("line{n}"))
                .find(|k| !all.contains_key(k))
                .expect("a free key");
            all.insert(
                key.clone(),
                json!({"text": text, "at": [at[0].round(), at[1].round()], "choices": []}),
            );
            d.insert("lines".into(), Value::Object(all));
            Ok(key)
        })
    }

    /// Changes what line `key` says, or where it sits in the graph.
    pub fn change_line(
        &mut self,
        id: &str,
        key: &str,
        text: Option<&str>,
        at: Option<[f64; 2]>,
    ) -> Result<(), String> {
        self.edit_dialogue(id, |d| {
            let mut all = lines(d);
            let line = all.get_mut(key).ok_or_else(|| format!("there's no line {key}"))?;
            if let Some(t) = text {
                line["text"] = json!(t);
            }
            if let Some(at) = at {
                line["at"] = json!([at[0].round(), at[1].round()]);
            }
            d.insert("lines".into(), Value::Object(all));
            Ok(())
        })
    }

    /// Takes line `key` away: the choices that went to it close the talk instead. The start can't
    /// go.
    pub fn remove_line(&mut self, id: &str, key: &str) -> Result<(), String> {
        self.edit_dialogue(id, |d| {
            if key == start(d) {
                return Err("the start can't go: start somewhere else first".into());
            }
            let mut all = lines(d);
            if all.remove(key).is_none() {
                return Err(format!("there's no line {key}"));
            }
            for line in all.values_mut() {
                let mut choices = choices_of(line);
                for c in &mut choices {
                    if c.get("next").and_then(Value::as_str) == Some(key)
                        && let Some(c) = c.as_object_mut()
                    {
                        c.remove("next");
                        c.insert("do".into(), json!("close"));
                    }
                }
                line["choices"] = json!(choices);
            }
            d.insert("lines".into(), Value::Object(all));
            set_opening_in(d, key, None);
            Ok(())
        })
    }

    /// Starts dialogue `id` at line `key`.
    pub fn set_start(&mut self, id: &str, key: &str) -> Result<(), String> {
        self.edit_dialogue(id, |d| {
            if !lines(d).contains_key(key) {
                return Err(format!("there's no line {key}"));
            }
            d.insert("start".into(), json!(key));
            Ok(())
        })
    }

    /// Adds a choice to line `key` saying `text` and going to `aim`. Gives its index.
    pub fn add_choice(&mut self, id: &str, key: &str, text: &str, aim: &Aim) -> Result<usize, String> {
        self.edit_dialogue(id, |d| {
            let mut all = lines(d);
            check_aim(&all, aim)?;
            let line = all.get_mut(key).ok_or_else(|| format!("there's no line {key}"))?;
            let mut choices = choices_of(line);
            let mut c = Map::new();
            c.insert("text".into(), json!(text));
            aim_choice(&mut c, aim);
            choices.push(Value::Object(c));
            let n = choices.len() - 1;
            line["choices"] = json!(choices);
            d.insert("lines".into(), Value::Object(all));
            Ok(n)
        })
    }

    /// Changes choice `index` of line `key`.
    pub fn change_choice(
        &mut self,
        id: &str,
        key: &str,
        index: usize,
        change: &ChoiceChange,
    ) -> Result<(), String> {
        self.edit_dialogue(id, |d| {
            let mut all = lines(d);
            if let Some(aim) = &change.aim {
                check_aim(&all, aim)?;
            }
            if let Some(Some(when)) = &change.when {
                check_when(when)?;
            }
            let line = all.get_mut(key).ok_or_else(|| format!("there's no line {key}"))?;
            let mut choices = choices_of(line);
            let c = choices
                .get_mut(index)
                .and_then(Value::as_object_mut)
                .ok_or_else(|| format!("line {key} has no choice {}", index + 1))?;
            if let Some(t) = &change.text {
                c.insert("text".into(), json!(t));
            }
            if let Some(aim) = &change.aim {
                aim_choice(c, aim);
            }
            match change.restore {
                Some(true) => {
                    c.insert("restore".into(), json!(true));
                }
                Some(false) => {
                    c.remove("restore");
                }
                None => {}
            }
            match &change.when {
                Some(Some(when)) => {
                    c.insert("when".into(), Value::Object(when.clone()));
                }
                Some(None) => {
                    c.remove("when");
                }
                None => {}
            }
            line["choices"] = json!(choices);
            d.insert("lines".into(), Value::Object(all));
            Ok(())
        })
    }

    /// Moves choice `index` of line `key` to `to`, or takes it away with None.
    pub fn move_choice(
        &mut self,
        id: &str,
        key: &str,
        index: usize,
        to: Option<usize>,
    ) -> Result<(), String> {
        self.edit_dialogue(id, |d| {
            let mut all = lines(d);
            let line = all.get_mut(key).ok_or_else(|| format!("there's no line {key}"))?;
            let mut choices = choices_of(line);
            if index >= choices.len() {
                return Err(format!("line {key} has no choice {}", index + 1));
            }
            let c = choices.remove(index);
            if let Some(to) = to {
                choices.insert(to.min(choices.len()), c);
            }
            line["choices"] = json!(choices);
            d.insert("lines".into(), Value::Object(all));
            Ok(())
        })
    }

    /// Makes line `key` an opening, last of them, when `when` holds, changes the `when` of one
    /// that is, or with None makes it no opening.
    pub fn set_opening(
        &mut self,
        id: &str,
        key: &str,
        when: Option<&Map<String, Value>>,
    ) -> Result<(), String> {
        if let Some(w) = when {
            check_when(w)?;
        }
        self.edit_dialogue(id, |d| {
            if !lines(d).contains_key(key) {
                return Err(format!("there's no line {key}"));
            }
            set_opening_in(d, key, when);
            Ok(())
        })
    }

    /// Moves opening `key` one earlier, so it's checked before the one that was ahead of it.
    pub fn open_earlier(&mut self, id: &str, key: &str) -> Result<(), String> {
        self.edit_dialogue(id, |d| {
            let mut all = openings(d);
            let i = all
                .iter()
                .position(|o| o.get("line").and_then(Value::as_str) == Some(key))
                .ok_or_else(|| format!("{key} isn't an opening"))?;
            if i > 0 {
                all.swap(i - 1, i);
            }
            d.insert("openings".into(), json!(all));
            Ok(())
        })
    }

    /// The package's Lands' placed NPCs that say dialogue `id`, as `<land>/<spawn id>`.
    pub fn saying(&mut self, id: &str) -> Result<Vec<String>, String> {
        Ok(self
            .land_records("spawns")?
            .into_iter()
            .filter(|(_, _, r)| r.get("dialogue").and_then(Value::as_str) == Some(id))
            .map(|(land, spawn, _)| format!("{land}/{spawn}"))
            .collect())
    }

    /// Takes dialogue `id` away. One a placed NPC says stays, unless `anyway`.
    pub fn remove_dialogue(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        self.dialogue(id)?;
        let saying = self.saying(id)?;
        if !anyway && !saying.is_empty() {
            return Err(format!("placed NPCs say it: {}", saying.join(", ")));
        }
        self.set_record(DIALOGUES, id, None)
    }
}

fn check_aim(all: &Map<String, Value>, aim: &Aim) -> Result<(), String> {
    match aim {
        Aim::Line(k) if !all.contains_key(k) => Err(format!("there's no line {k}")),
        Aim::Do(what) if !DOES.contains(&what.as_str()) => {
            Err(format!("a choice does one of {}", DOES.join(", ")))
        }
        _ => Ok(()),
    }
}

fn aim_choice(c: &mut Map<String, Value>, aim: &Aim) {
    c.remove("next");
    c.remove("do");
    match aim {
        Aim::Line(k) => c.insert("next".into(), json!(k)),
        Aim::Do(what) => c.insert("do".into(), json!(what)),
    };
}

fn set_opening_in(d: &mut Map<String, Value>, key: &str, when: Option<&Map<String, Value>>) {
    let mut all = openings(d);
    let at = all
        .iter()
        .position(|o| o.get("line").and_then(Value::as_str) == Some(key));
    match (when, at) {
        (Some(w), Some(i)) => all[i]["when"] = Value::Object(w.clone()),
        (Some(w), None) => all.push(json!({"line": key, "when": w})),
        (None, Some(i)) => {
            all.remove(i);
        }
        (None, None) => {}
    }
    if all.is_empty() {
        d.remove("openings");
    } else {
        d.insert("openings".into(), json!(all));
    }
}
