//! The World's joins: each joins two ends, of portals or Linkstones, by their names as the World
//! names things, another package's as `<package>:<name>`. Both have to be open, slots their packages
//! offer, so a package never names where it's reached from. A portal end takes one join, and a
//! Linkstone can take several.

use serde_json::Value;

use crate::dungeons::PortalEnd;
use crate::linkstones::Linkstone;
use crate::source::Source;

/// Where the World keeps its joins: a list in its settings.
pub const JOINS: &str = "joins";

/// The World's joins, each pair of names as the World names things. One that isn't two names is
/// left out: its problems say why.
pub fn joins(source: &Source) -> Vec<[String; 2]> {
    let pairs = source.settings.get(JOINS).and_then(Value::as_array);
    let pair = |v: &Value| {
        let [a, b] = v.as_array()?.as_slice() else {
            return None;
        };
        let name = |v: &Value| Some(source.as_seen(&source.slug, v.as_str()?));
        Some([name(a)?, name(b)?])
    };
    pairs.into_iter().flatten().filter_map(pair).collect()
}

/// What a name in a join names.
enum Named<'a> {
    Nothing,
    Ends(Vec<&'a PortalEnd>),
    Stones(Vec<&'a Linkstone>),
    Both,
}

fn named<'a>(name: &str, ends: &'a [PortalEnd], stones: &'a [Linkstone]) -> Named<'a> {
    let ends: Vec<_> = ends.iter().filter(|e| e.name == name).collect();
    let stones: Vec<_> = stones.iter().filter(|s| s.name == name).collect();
    match (ends.is_empty(), stones.is_empty()) {
        (true, true) => Named::Nothing,
        (false, true) => Named::Ends(ends),
        (true, false) => Named::Stones(stones),
        (false, false) => Named::Both,
    }
}

/// `ends`, as they're kept, with the World's joins: the second end of each join takes the first's
/// name, so the two make a portal. A join with a problem is left out.
pub(crate) fn join_ends(source: &Source, mut ends: Vec<PortalEnd>, stones: &[Linkstone]) -> Vec<PortalEnd> {
    for [a, b] in joins(source) {
        let (Named::Ends(of_a), Named::Ends(of_b)) = (named(&a, &ends, stones), named(&b, &ends, stones))
        else {
            continue;
        };
        let alone = |e: &[&PortalEnd]| e.len() == 1 && e[0].open;
        if a == b || !alone(&of_a) || !alone(&of_b) {
            continue;
        }
        if let Some(end) = ends.iter_mut().find(|e| e.name == b) {
            end.name = a;
        }
    }
    ends
}

/// `stones`, as they're kept, with the World's joins: the first stone of each join is connected to
/// the second. A join with a problem is left out.
pub(crate) fn join_stones(source: &Source, mut stones: Vec<Linkstone>) -> Vec<Linkstone> {
    for [a, b] in joins(source) {
        let (Named::Stones(of_a), Named::Stones(of_b)) = (named(&a, &[], &stones), named(&b, &[], &stones))
        else {
            continue;
        };
        if a == b || !of_a.iter().chain(&of_b).all(|s| s.open) {
            continue;
        }
        for s in stones.iter_mut().filter(|s| s.name == a) {
            s.links.push(b.clone());
        }
    }
    stones
}

/// Something wrong with the World's joins: with one of them, by its place in the list, or with the
/// list.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub join: Option<usize>,
    pub why: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.join {
            Some(n) => write!(f, "{JOINS}[{n}]: {}", self.why),
            None => write!(f, "{JOINS}: {}", self.why),
        }
    }
}

/// What's wrong with the World's joins.
pub fn problems(source: &Source) -> Vec<Problem> {
    let mut out = Vec::new();
    let Some(listed) = source.settings.get(JOINS) else {
        return out;
    };
    let Some(listed) = listed.as_array() else {
        let why = "it's a list of pairs of names".into();
        return vec![Problem { join: None, why }];
    };
    let ends = crate::dungeons::kept_portal_ends(source);
    let stones = crate::linkstones::kept_linkstones(source);
    let mut joined = std::collections::BTreeMap::<String, usize>::new();
    for (n, pair) in listed.iter().enumerate() {
        let mut say = |why: String| out.push(Problem { join: Some(n), why });
        let Some([Value::String(a), Value::String(b)]) = pair.as_array().map(Vec::as_slice) else {
            say("a join is two names".into());
            continue;
        };
        let [a, b] = [a, b].map(|n| source.as_seen(&source.slug, n));
        if a == b {
            say(format!("it joins {a} to itself"));
            continue;
        }
        let (of_a, of_b) = (named(&a, &ends, &stones), named(&b, &ends, &stones));
        let mut fine = true;
        for (name, of) in [(&a, &of_a), (&b, &of_b)] {
            let why = match of {
                Named::Nothing => Some(format!("no portal end or Linkstone is named {name}")),
                Named::Both => Some(format!("a portal end and a Linkstone are both named {name}")),
                Named::Ends(e) if e.len() > 1 => Some(format!("{name} is already joined, by its name")),
                Named::Ends(e) if !e[0].open => Some(format!("the portal end {name} isn't open")),
                Named::Stones(s) if !s[0].open => Some(format!("the Linkstone {name} isn't open")),
                _ => None,
            };
            if let Some(why) = why {
                say(why);
                fine = false;
            }
        }
        if !fine {
            continue;
        }
        match (&of_a, &of_b) {
            (Named::Ends(_), Named::Stones(_)) | (Named::Stones(_), Named::Ends(_)) => {
                say(format!(
                    "{a} and {b} are a portal end and a Linkstone, which can't be joined yet"
                ));
            }
            (Named::Ends(_), Named::Ends(_)) => {
                for name in [&a, &b] {
                    *joined.entry(name.clone()).or_default() += 1;
                    if joined[name] == 2 {
                        say(format!(
                            "the portal end {name} is in another join, and an end takes one"
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    out
}
