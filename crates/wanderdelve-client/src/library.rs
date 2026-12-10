//! Your Library as the server says it when asked: what you've read that's kept in it, and how
//! much of each set you've read; and the player you last inspected.

use wanderdelve_protocol::messages::{
    InspectedFromServer, LibraryEntry, LibraryFromServer, ReadTextFromServer, ServerMessage,
};

#[derive(Debug, Default)]
pub struct Library {
    pub library: Option<LibraryFromServer>,
    pub inspected: Option<InspectedFromServer>,
}

impl Library {
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Library(m) => self.library = Some(m.clone()),
            ServerMessage::Inspected(m) => self.inspected = Some(m.clone()),
            _ => {}
        }
    }
}

/// The readables by zone, in the order they come, those with no zone under "Elsewhere".
pub fn by_zone(list: &[LibraryEntry]) -> Vec<(String, Vec<&LibraryEntry>)> {
    let mut out: Vec<(String, Vec<&LibraryEntry>)> = Vec::new();
    for e in list {
        let zone = if e.zone.is_empty() { "Elsewhere" } else { &e.zone };
        match out.iter_mut().find(|(z, _)| z == zone) {
            Some((_, v)) => v.push(e),
            None => out.push((zone.to_string(), vec![e])),
        }
    }
    out
}

/// What a readable's called: its name, or what a thing of its kind is called.
pub fn entry_name(e: &LibraryEntry) -> String {
    if e.name.is_empty() {
        crate::records::kind_words(&e.kind)
    } else {
        e.name.clone()
    }
}

/// A readable kept in the Library, to read again in the reading window.
pub fn to_read(e: &LibraryEntry) -> ReadTextFromServer {
    ReadTextFromServer {
        readable: e.readable.clone(),
        kind: e.kind.clone(),
        name: e.name.clone(),
        text: e.text.clone(),
        look: e.look.clone(),
        ..Default::default()
    }
}

/// The line under an inspected player's name: "the Bold, Level 12 Knight".
pub fn inspected_line(i: &InspectedFromServer) -> String {
    let mut line = format!("Level {}", i.level);
    if !i.class.is_empty() {
        line = format!("{line} {}", i.class);
    }
    if i.title.is_empty() {
        line
    } else {
        format!("{}, {line}", i.title)
    }
}
