//! The World's joins: each joins two ends, portal ends or Linkstones, by their names as the World
//! names things, another package's as `<package>:<name>`. Both have to be open, slots their packages
//! offer, so a package never names where it's reached from. A portal end takes one join, and a
//! Linkstone can take several. A portal end joined to a stone brings you out beside it, and the
//! stone's list goes to the end.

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

/// The portal end a stone's joined to: walking into the end brings you out beside the stone, and
/// the stone's list goes to the end.
#[derive(Debug, Clone, PartialEq)]
pub struct StonePortal {
    pub end: PortalEnd,
    /// The stone's name, as the World names things.
    pub stone: String,
}

/// The joins that hold of those with a portal end, in the World's order: pairs of ends, and ends
/// joined to stones. An end takes only the first join it's in, and a join with a problem is left out.
fn portal_joins(
    source: &Source,
    ends: &[PortalEnd],
    stones: &[Linkstone],
) -> (Vec<[String; 2]>, Vec<StonePortal>) {
    let (mut pairs, mut to_stones) = (Vec::new(), Vec::new());
    let mut taken = std::collections::BTreeSet::new();
    let alone = |e: &[&PortalEnd]| e.len() == 1 && e[0].open;
    for [a, b] in joins(source) {
        if a == b || taken.contains(&a) || taken.contains(&b) {
            continue;
        }
        match (named(&a, ends, stones), named(&b, ends, stones)) {
            (Named::Ends(of_a), Named::Ends(of_b)) if alone(&of_a) && alone(&of_b) => {
                taken.extend([a.clone(), b.clone()]);
                pairs.push([a, b]);
            }
            (Named::Ends(end), Named::Stones(stone)) | (Named::Stones(stone), Named::Ends(end))
                if alone(&end) && stone.iter().all(|s| s.open) =>
            {
                taken.insert(end[0].name.clone());
                to_stones.push(StonePortal {
                    end: end[0].clone(),
                    stone: stone[0].name.clone(),
                });
            }
            _ => {}
        }
    }
    (pairs, to_stones)
}

/// `ends`, as they're kept, with the World's joins: the second end of each join of two takes the
/// first's name, so the two make a portal.
pub(crate) fn join_ends(source: &Source, mut ends: Vec<PortalEnd>, stones: &[Linkstone]) -> Vec<PortalEnd> {
    for [a, b] in portal_joins(source, &ends, stones).0 {
        if let Some(end) = ends.iter_mut().find(|e| e.name == b) {
            end.name = a;
        }
    }
    ends
}

/// The portal ends the World joins to stones.
pub fn stone_portals(source: &Source) -> Vec<StonePortal> {
    let ends = crate::dungeons::kept_portal_ends(source);
    let stones = crate::linkstones::kept_linkstones(source);
    portal_joins(source, &ends, &stones).1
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
        let ends_in = [(&a, &of_a), (&b, &of_b)]
            .into_iter()
            .filter(|(_, of)| matches!(of, Named::Ends(_)));
        for (name, _) in ends_in {
            *joined.entry(name.clone()).or_default() += 1;
            if joined[name] >= 2 {
                say(format!(
                    "the portal end {name} is in another join, and an end takes one"
                ));
            }
        }
    }
    out
}
