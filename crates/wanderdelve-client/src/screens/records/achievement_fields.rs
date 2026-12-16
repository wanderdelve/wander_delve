//! The fields of an achievement, as the Achievements tab's form shows them: its own, then those of
//! what completes it, which pick from what the World has.

use std::rc::Rc;

use serde_json::{Value, json};
use wanderdelve_edit::catalog_achievements::Facts;
use wanderdelve_edit::json::text;
use wanderdelve_world::achievements::{StockContinent, StockCraft, StockZone};

use crate::form::{self, Field, Obj, Opts, area, check, group, list, multi, select, whole};

/// What can complete an achievement, each by its key, with what it's called.
pub(super) const CRITERIA: [(&str, &str); 13] = [
    ("kill", "Kills, from when it ships"),
    ("killEach", "Each creature killed once, from when it ships"),
    ("quests", "Quests handed in, from when it ships"),
    ("gather", "Things gathered, from when it ships"),
    ("craft", "Things made, from when it ships"),
    (
        "gatherEach",
        "Each kind of node gathered once, from when it ships",
    ),
    ("coin", "Copper earned, from when it ships"),
    ("level", "A level reached"),
    ("explore", "Every place discovered"),
    ("questsDone", "Quests finished"),
    ("skill", "A profession's skill"),
    ("recipes", "Every recipe known"),
    ("achievements", "Other achievements earned"),
];

/// What completes `a`, by its key.
pub(super) fn criterion_of(a: &Obj) -> &'static str {
    let keys = CRITERIA.iter().map(|(k, _)| *k);
    keys.into_iter().find(|k| a.contains_key(*k)).unwrap_or_default()
}

fn zones(facts: &Facts) -> impl Iterator<Item = &StockZone> {
    facts.stock.continents.iter().flat_map(|c| &c.zones)
}

fn land_name(c: &StockContinent) -> &str {
    if c.name.is_empty() { &c.key } else { &c.name }
}

/// The places with something in them to do, as `has` says: each zone, then each Land whole.
fn places(facts: &Facts, has: impl Fn(&StockZone) -> bool) -> Vec<(String, String)> {
    let lands = facts.stock.continents.iter().filter(|c| c.zones.iter().any(&has));
    zones(facts)
        .filter(|z| has(z))
        .map(|z| (format!("zone:{}", z.id), z.name.clone()))
        .chain(lands.map(|c| (format!("continent:{}", c.key), format!("all of {}", land_name(c)))))
        .collect()
}

/// A place as it's kept, {zone} or {continent}, as its option, and back.
fn place_option(v: &Value) -> Option<String> {
    let of = |k: &str| v[k].as_str().map(|id| format!("{k}:{id}"));
    of("zone").or_else(|| of("continent"))
}

fn place_kept(option: &str) -> Value {
    option
        .split_once(':')
        .map_or(Value::Null, |(kind, id)| json!({ kind: id }))
}

/// Those of the World's professions that `fit`, by name.
fn professions(facts: &Facts, fit: impl Fn(&StockCraft) -> bool) -> Opts {
    let fits = facts.stock.professions.iter().filter(|p| fit(p));
    form::owned(fits.map(|p| (p.id.clone(), p.name.clone())).collect())
}

fn by_name(names: &std::collections::BTreeMap<String, String>) -> Opts {
    let mut all: Vec<_> = names.iter().map(|(id, n)| (id.clone(), n.clone())).collect();
    all.sort_by(|a, b| (&a.1, &a.0).cmp(&(&b.1, &b.0)));
    form::owned(all)
}

/// A new criterion `key`, from what the World has, or why it can't have one. `others` are the
/// achievements it could need.
pub(super) fn new_criterion(key: &str, facts: &Facts, others: &Opts) -> Result<Value, String> {
    let crafts = &facts.stock.professions;
    let place = |has: fn(&StockZone) -> bool, what: &str| {
        let first = places(facts, has).into_iter().next();
        first
            .map(|(p, _)| place_kept(&p))
            .ok_or(format!("the World has no zones with {what}"))
    };
    Ok(match key {
        "kill" | "quests" => json!({"count": 10}),
        "gather" | "craft" => json!({"count": 50}),
        "coin" => json!({"count": 10000}),
        "level" => json!({"level": facts.stock.level_cap.min(10)}),
        "killEach" => {
            let first = facts.placed.keys().next();
            json!([first.ok_or("the World's Lands place no creatures")?])
        }
        "gatherEach" => {
            let craft = crafts.iter().find(|p| !p.nodes.is_empty());
            let craft = craft.ok_or("none of the World's professions has nodes")?;
            json!({"profession": craft.id, "nodes": craft.nodes})
        }
        "explore" => place(|z| z.locations > 0, "locations")?,
        "questsDone" => place(|z| z.quests > 0, "quests")?,
        "skill" => {
            let top = |p: &StockCraft| p.ranks.iter().copied().max().unwrap_or_default();
            let craft = crafts.iter().find(|p| top(p) >= 2);
            let craft = craft.ok_or("none of the World's professions has ranks")?;
            json!({"profession": craft.id, "skill": top(craft).min(75)})
        }
        "recipes" => {
            let craft = crafts.iter().find(|p| p.recipes > 0);
            let craft = craft.ok_or("none of the World's professions has recipes")?;
            json!({"profession": craft.id})
        }
        "achievements" => {
            let first = others.first().ok_or("there's no other achievement")?;
            json!([first.0])
        }
        _ => return Err(format!("nothing called {key} completes an achievement")),
    })
}

/// What completes `a`, in a few words.
pub(super) fn criterion_words(a: &Obj, facts: &Facts) -> String {
    let key = criterion_of(a);
    let Some(c) = a.get(key) else {
        return "nothing completes it".into();
    };
    let many = c.as_array().map_or(0, Vec::len);
    let count = &c["count"];
    let profession = || {
        let id = text(c, "profession");
        let known = facts.stock.professions.iter().find(|p| p.id == id);
        known.map_or(id, |p| p.name.as_str()).to_string()
    };
    let zone = |id: &str| {
        zones(facts)
            .find(|z| z.id == id)
            .map_or(id, |z| &z.name)
            .to_string()
    };
    let within = match text(c, "zone") {
        "" => String::new(),
        id => format!(" in {}", zone(id)),
    };
    let place = || match text(c, "zone") {
        "" => {
            let land = text(c, "continent");
            let known = facts.stock.continents.iter().find(|l| l.key == land);
            known.map_or(land, land_name).to_string()
        }
        id => zone(id),
    };
    match key {
        "kill" => {
            let rare = if c["rare"] == true { "rare" } else { "" };
            let creature = match text(c, "creature") {
                "" => "of anything",
                id => facts.placed.get(id).map_or(id, String::as_str),
            };
            let what = [rare, text(c, "classification"), creature];
            let what: Vec<_> = what.into_iter().filter(|w| !w.is_empty()).collect();
            format!("kill {count} {}{within}", what.join(" "))
        }
        "killEach" => format!("kill each of {many} creatures"),
        "quests" => format!("hand in {count} quests{within}"),
        "gather" | "craft" => {
            let what = if key == "gather" { "gather" } else { "make" };
            match text(c, "profession") {
                "" => format!("{what} {count} things"),
                _ => format!("{what} {count} things with {}", profession()),
            }
        }
        "gatherEach" => {
            let nodes = c["nodes"].as_array().map_or(0, Vec::len);
            format!("gather each of {nodes} {} nodes", profession())
        }
        "coin" => format!("earn {count} copper"),
        "level" => {
            let named = |list: &[wanderdelve_world::achievements::StockClass], id: &str| {
                let known = list.iter().find(|k| k.id == id);
                known.map_or(id, |k| k.name.as_str()).to_string()
            };
            let who = [
                named(&facts.stock.origins, text(c, "origin")),
                named(&facts.stock.classes, text(c, "class")),
            ];
            let who: Vec<_> = who.into_iter().filter(|w| !w.is_empty()).collect();
            let who = if who.is_empty() {
                String::new()
            } else {
                format!(" as {}", who.join(" "))
            };
            format!("reach level {}{who}", c["level"])
        }
        "explore" => format!("explore {}", place()),
        "questsDone" => match c["quests"].as_array() {
            Some(quests) => format!("finish {} quests", quests.len()),
            None => format!("finish every quest in {}", place()),
        },
        "skill" => format!("{} skill in {}", c["skill"], profession()),
        "recipes" => format!("know every {} recipe", profession()),
        _ => {
            let who = if text(a, "scope") == "account" {
                ", on the account"
            } else {
                ""
            };
            format!("earn {many} achievements{who}")
        }
    }
}

/// An achievement's own fields, its reward picked from `items`.
pub(super) fn own_fields(items: &Opts) -> Vec<Field> {
    let items = items.clone();
    let first = items.clone();
    vec![
        form::text("name"),
        area("text")
            .label("What it asks")
            .hint("as players see it in their list"),
        form::text("category"),
        form::text("icon").hint("an icon by name, a medal when left out"),
        form::text("title").hint("a title it gives, such as the Ratcatcher"),
        check("hidden").label("Hidden till it's earned"),
        list(
            "items",
            "item",
            move || vec![select("item", items.clone()), whole("count").min(1.0)],
            move |_| {
                let item = &first.first()?.0;
                json!({ "item": item }).as_object().cloned()
            },
        )
        .label("Items sent by letter")
        .limit(12),
    ]
}

/// The fields of what completes `a`. `others` are the achievements it could need.
pub(super) fn criterion_fields(a: &Obj, facts: &Facts, others: &Opts) -> Vec<Field> {
    let key = criterion_of(a);
    let zone_names: Opts = Rc::new(zones(facts).map(|z| (z.id.clone(), z.name.clone())).collect());
    let creatures = by_name(&facts.placed);
    let count = || whole("count").min(1.0);
    let zone = move || {
        select("zone", zone_names.clone())
            .none("any zone")
            .label("In zone")
    };
    match key {
        "kill" => {
            let sorts = form::opts(&["trivial", "normal", "elite", "boss"]);
            vec![
                group(key, move || {
                    vec![
                        select("creature", creatures.clone()).none("any"),
                        select("classification", sorts.clone()).none("any"),
                        check("rare").label("Rare ones only"),
                        zone(),
                        count(),
                    ]
                })
                .label("Kills"),
            ]
        }
        "killEach" => vec![multi(key, creatures).label("Creatures")],
        "quests" => vec![group(key, move || vec![zone(), count()]).label("Quests handed in")],
        "gather" | "craft" => {
            let crafts = professions(facts, |_| true);
            let fields = move || vec![select("profession", crafts.clone()).none("any"), count()];
            vec![group(key, fields).label(if key == "gather" { "Gathered" } else { "Made" })]
        }
        "gatherEach" => {
            let crafts = professions(facts, |p| !p.nodes.is_empty());
            let all: Vec<_> = facts.stock.professions.clone();
            let held = text(&a[key], "profession").to_string();
            let nodes_of = move |id: &str| {
                let craft = all.iter().find(|p| p.id == id);
                craft.map(|p| p.nodes.clone()).unwrap_or_default()
            };
            let nodes: Opts = Rc::new(nodes_of(&held).into_iter().map(|n| (n.clone(), n)).collect());
            let nodes_of = Rc::new(nodes_of);
            let fields = move || {
                let nodes_of = nodes_of.clone();
                // Another profession's nodes are others.
                let craft = select("profession", crafts.clone()).then(move |o| {
                    let nodes = nodes_of(text(o, "profession"));
                    o.insert("nodes".into(), json!(nodes));
                });
                vec![craft, multi("nodes", nodes.clone())]
            };
            vec![group(key, fields).label("Gathered")]
        }
        "coin" => vec![group(key, move || vec![count().label("Copper")]).label("Earned")],
        "level" => {
            let named = |list: &[wanderdelve_world::achievements::StockClass]| -> Opts {
                Rc::new(list.iter().map(|c| (c.id.clone(), c.name.clone())).collect())
            };
            let (classes, origins) = (named(&facts.stock.classes), named(&facts.stock.origins));
            vec![
                group(key, move || {
                    vec![
                        whole("level").min(2.0),
                        select("class", classes.clone()).none("any class"),
                        select("origin", origins.clone()).none("any origin"),
                    ]
                })
                .label("Reached"),
            ]
        }
        "explore" => {
            let places = form::owned(places(facts, |z| z.locations > 0));
            vec![
                select(key, places)
                    .label("Where")
                    .read_write(place_option, place_kept),
            ]
        }
        "questsDone" => {
            const PICKED: &str = "picked";
            let quests = by_name(&facts.quests);
            let mut choices = places(facts, |z| z.quests > 0);
            choices.push((PICKED.into(), "the quests picked below".into()));
            let first = quests.first().map(|(q, _)| q.clone());
            let where_ = select(key, form::owned(choices))
                .label("Every quest in")
                .read_write(
                    |v| match v.get("quests") {
                        Some(_) => Some(PICKED.into()),
                        None => place_option(v),
                    },
                    move |o| match o {
                        PICKED => json!({"quests": first.iter().collect::<Vec<_>>()}),
                        place => place_kept(place),
                    },
                );
            let picking = |a: &Obj| a.get("questsDone").is_some_and(|q| q.get("quests").is_some());
            let picks = group(key, move || vec![multi("quests", quests.clone())])
                .label("Picked")
                .show(picking);
            vec![where_, picks]
        }
        "skill" => {
            let crafts = professions(facts, |_| true);
            let skill = || whole("skill").min(2.0).max(300.0);
            let fields = move || vec![select("profession", crafts.clone()), skill()];
            vec![group(key, fields).label("Skill")]
        }
        "recipes" => {
            let crafts = professions(facts, |p| p.recipes > 0);
            let fields = move || vec![select("profession", crafts.clone())];
            vec![group(key, fields).label("Every recipe of")]
        }
        "achievements" => vec![
            multi(key, others.clone()).label("Achievements"),
            select(
                "scope",
                form::named(&[("account", "the account's characters between them")]),
            )
            .none("one character")
            .label("Met by"),
        ],
        _ => Vec::new(),
    }
}
