//! How templates differ, for checking before one replaces another, as the old browser editor
//! showed it (`client/src/create/templateDiff.js`): what's in each, counted by kind, and how big
//! each is. Things that only moved or turned don't show.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use wanderdelve_edit::templates::{CELL_FT, Template, hull_cells};
use wanderdelve_ground::convex_hull;

/// A template's cells, and how far it reaches across and deep, ft.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Footprint {
    pub cells: usize,
    pub across: f64,
    pub deep: f64,
}

/// One kind of thing whose count differs.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub label: String,
    pub before: usize,
    pub after: usize,
}

/// Template `t`'s footprint, unturned: the cells its parts' hull covers, or where there's no hull,
/// as for parts in a line, those they're in; and the cells across and deep they reach.
pub fn footprint(t: &Template) -> Footprint {
    let points = t.points([0.0; 3], 0.0);
    let mut cells = hull_cells(&convex_hull(&points));
    let mut under: Vec<(i64, i64)> = points
        .iter()
        .map(|p| ((p[0] / CELL_FT).floor() as i64, (p[1] / CELL_FT).floor() as i64))
        .collect();
    under.sort();
    under.dedup();
    if cells.len() < under.len() {
        cells = under;
    }
    if cells.is_empty() {
        return Footprint::default();
    }
    let span = |of: fn(&(i64, i64)) -> i64| {
        let (lo, hi) = (cells.iter().map(of).min(), cells.iter().map(of).max());
        (hi.unwrap_or(0) - lo.unwrap_or(0) + 1) as f64 * CELL_FT
    };
    Footprint {
        cells: cells.len(),
        across: span(|c| c.0),
        deep: span(|c| c.1),
    }
}

/// What kind of slab `s` is, by how it lies, and its surface.
fn slab_kind(s: &Map<String, Value>) -> String {
    let pitch = s
        .get("turn")
        .and_then(|t| t.get(1))
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .abs();
    let lies = if pitch < 1.0 {
        "floor"
    } else if (pitch - 90.0).abs() < 1.0 {
        "wall"
    } else {
        "roof"
    };
    let surface = s.get("surface").and_then(Value::as_str).unwrap_or("plain");
    format!("{lies} ({surface})")
}

/// The kinds whose counts differ from `before` to `after`: objects named by `name_of`, then slabs
/// by how they lie, then structures.
pub fn changes(before: &Template, after: &Template, name_of: impl Fn(&str) -> String) -> Vec<Change> {
    let counts = |t: &Template| {
        let mut out: BTreeMap<(u8, String), usize> = BTreeMap::new();
        for o in &t.objects {
            *out.entry((0, name_of(&o.kind))).or_default() += 1;
        }
        for s in &t.slabs {
            *out.entry((1, slab_kind(s))).or_default() += 1;
        }
        for s in &t.structures {
            *out.entry((2, format!("structure {}", s.structure))).or_default() += 1;
        }
        out
    };
    let (was, now) = (counts(before), counts(after));
    let mut keys: Vec<&(u8, String)> = was.keys().chain(now.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .map(|k| Change {
            label: k.1.clone(),
            before: was.get(k).copied().unwrap_or(0),
            after: now.get(k).copied().unwrap_or(0),
        })
        .filter(|c| c.before != c.after)
        .collect()
}
