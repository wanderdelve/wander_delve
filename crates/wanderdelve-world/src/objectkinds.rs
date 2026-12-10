//! A package World's records name objects each by the key its ground knows them by, `<slug>:<id>`,
//! so a quest, a node or an item finds the placed objects it means however each names it.

use std::collections::BTreeMap;

use wanderdelve_rules::items::Library;

use crate::professions::Profession;
use crate::quests::{KIND_PREFIX, Quests};
use crate::source::Source;

/// Names each object kind the records name by its key, in place; a kind naming no object stays
/// as it is. Nothing changes in world files, whose kinds are their keys.
pub(crate) fn key_object_kinds(
    source: &Source,
    professions: &mut BTreeMap<String, Profession>,
    library: &mut Library,
    quests: &mut Quests,
) {
    if !matches!(source, Source::Package(_)) {
        return;
    }
    let mut keys: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut key = |kind: &mut String| {
        if kind.is_empty() {
            return;
        }
        let found = keys
            .entry(kind.clone())
            .or_insert_with(|| source.object_key(kind))
            .clone();
        if let Some(found) = found {
            *kind = found;
        }
    };
    for p in professions.values_mut() {
        for n in &mut p.nodes {
            key(&mut n.object);
        }
    }
    for item in library.items.values_mut() {
        if let Some(m) = &mut item.makes {
            key(&mut m.near);
        }
    }
    for q in quests.by_id.values_mut() {
        for o in &mut q.objectives {
            if let Some(kind) = o.r#use.strip_prefix(KIND_PREFIX) {
                let mut kind = kind.to_string();
                key(&mut kind);
                o.r#use = format!("{KIND_PREFIX}{kind}");
            }
            for d in &mut o.drops {
                key(&mut d.object_kind);
            }
        }
        for s in &mut q.source_items {
            for d in &mut s.drops {
                key(&mut d.object_kind);
            }
        }
        for pool in &mut q.object_pools {
            key(&mut pool.r#type);
        }
    }
}
