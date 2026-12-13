//! The Template tool, as the old browser editor's was: the template chosen, from a strip of those
//! used last or the library, stamped a click each, its anchor on the 4 ft grid and its turn set by
//! C and V; and the ghost it shows, kept so it's worked out again only as it moves.

use wanderdelve_edit::building::on_grid;
use wanderdelve_edit::templates::{Template, TemplateEntry};

/// How many templates the strip of those used last keeps.
pub const RECENT: usize = 12;

/// A template to stamp: its id, as the package names it, and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub id: String,
    pub name: String,
}

impl From<&TemplateEntry> for Chosen {
    fn from(e: &TemplateEntry) -> Chosen {
        Chosen {
            id: e.id.clone(),
            name: e.name.clone(),
        }
    }
}

/// The Template tool's state.
#[derive(Default)]
pub struct TemplateTool {
    /// The template it stamps, and what it holds, once read.
    pub chosen: Option<Chosen>,
    pub template: Option<Template>,
    /// Those used last, newest first.
    pub recent: Vec<Chosen>,
    /// The next one's turn, degrees, as an object turns.
    pub turn: f64,
    /// Whether the library's open.
    pub library_open: bool,
}

impl TemplateTool {
    /// Chooses `chosen` to stamp, holding `template`.
    pub fn arm(&mut self, chosen: Chosen, template: Template) {
        self.chosen = Some(chosen);
        self.template = Some(template);
    }

    /// Turns the next one by `deg` degrees.
    pub fn turn_by(&mut self, deg: f64) {
        self.turn = (self.turn + deg).rem_euclid(360.0);
    }

    /// Where a click at [x, z] puts the anchor: on the grid.
    pub fn anchor(at: [f64; 2]) -> [f64; 2] {
        [on_grid(at[0]), on_grid(at[1])]
    }

    /// After one's stamped: it leads the strip.
    pub fn stamped(&mut self) {
        let Some(chosen) = self.chosen.clone() else {
            return;
        };
        self.recent.retain(|c| c.id != chosen.id);
        self.recent.insert(0, chosen);
        self.recent.truncate(RECENT);
    }
}

/// Library entries by shelf: `<package>: <collection>`, "other" for those in none, in order.
pub fn shelves(entries: &[TemplateEntry]) -> Vec<(String, Vec<Chosen>)> {
    let mut out: Vec<(String, Vec<Chosen>)> = Vec::new();
    for e in entries {
        let shelf = format!("{}: {}", e.package, e.collection.as_deref().unwrap_or("other"));
        match out.last_mut() {
            Some((name, list)) if *name == shelf => list.push(e.into()),
            _ => out.push((shelf, vec![e.into()])),
        }
    }
    out
}
