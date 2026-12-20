//! The quest panel's fields. Lists of targets come from the open Land and its packages.
use crate::form::{
    self, Field, Obj, Opts, area, check, group, list, multi, number, opts, select, text, whole,
};
use serde_json::{Value, json};
use wanderdelve_edit::catalog_factions::standing_ids;
use wanderdelve_edit::catalog_quests::{OBJECTIVE_KINDS, with_kind};

#[derive(Default, Clone)]
pub(super) struct Picks {
    pub npcs: Opts,
    pub objects: Opts,
    pub types: Opts,
    pub creatures: Opts,
    pub items: Opts,
    pub areas: Opts,
    pub zones: Opts,
    pub hubs: Opts,
    pub professions: Opts,
    pub classes: Opts,
    pub factions: Opts,
    pub flags: Opts,
    pub quests: Opts,
    pub pools: Opts,
}

fn blank(v: Value) -> Option<Obj> {
    v.as_object().cloned()
}
fn count() -> Field {
    whole("count").min(1.)
}
fn seconds() -> Field {
    number("time").label("Takes (s)").min(0.)
}
fn standing(key: &str) -> Field {
    select(key, opts(&standing_ids())).none("Any")
}
/// An area of the Land's, picked from a list or drawn there and then.
fn land_area(key: &str, areas: &Opts) -> Field {
    select(key, areas.clone()).beside("Draw area", "Draw a new area on the ground for this")
}
fn alternative(key: &'static str, choices: Opts, others: &'static [&'static str]) -> Field {
    select(key, choices).none("None").then(move |row| {
        if row.contains_key(key) {
            for other in others {
                row.remove(*other);
            }
        }
    })
}
fn item_list(key: &str, one: &str, items: Opts) -> Field {
    list(
        key,
        one,
        move || vec![select("item", items.clone()), count()],
        |_| blank(json!({"item":""})),
    )
}

impl Picks {
    pub fn details(&self) -> Vec<Field> {
        let professions = self.professions.clone();
        let factions = self.factions.clone();
        vec![
            text("name"),
            whole("level").min(1.),
            whole("requiredLevel").label("Offered from").min(1.),
            select("zone", self.zones.clone()).none("Other"),
            select("hub", self.hubs.clone()).none("None"),
            multi("classes", self.classes.clone()),
            group("requiresProfession", move || {
                vec![
                    select("profession", professions.clone()).none("None"),
                    whole("skill").min(1.).max(300.),
                ]
            })
            .collapsed(),
            group("requiresStanding", move || {
                vec![
                    select("faction", factions.clone()).none("None"),
                    standing("min"),
                    standing("max"),
                ]
            })
            .collapsed(),
            area("notes"),
            alternative("giver", self.npcs.clone(), &["giverObject", "startItem"]).label("Given by NPC"),
            alternative("giverObject", self.objects.clone(), &["giver", "startItem"]).label("Or object"),
            alternative("startItem", self.items.clone(), &["giver", "giverObject"]).label("Or item"),
            alternative("turnIn", self.npcs.clone(), &["turnInObject"]).label("Hand in to NPC"),
            alternative("turnInObject", self.objects.clone(), &["turnIn"]).label("Or object"),
            group("text", || {
                vec![area("offer"), area("summary"), area("waiting"), area("done")]
            }),
        ]
    }

    pub fn rewards(&self) -> Vec<Field> {
        let p = self.clone();
        let flags = self.flags.clone();
        vec![
            group("rewards", move || {
                let factions = p.factions.clone();
                let items = p.items.clone();
                vec![
                    whole("xp").min(0.),
                    number("xpScale").min(0.).show(|r| !r.contains_key("xp")),
                    whole("money").label("Copper").min(0.),
                    number("moneyScale").min(0.).show(|r| !r.contains_key("money")),
                    item_list("items", "item", p.items.clone()),
                    item_list("choice", "choice", p.items.clone()),
                    text("teach"),
                    select("cast", p.items.clone()).none("None"),
                    list(
                        "reputation",
                        "change",
                        move || {
                            vec![
                                select("faction", factions.clone()),
                                whole("amount"),
                                standing("upTo"),
                            ]
                        },
                        |_| blank(json!({"amount":1})),
                    ),
                    group("mail", move || {
                        vec![
                            text("from"),
                            text("subject"),
                            area("body"),
                            whole("money").min(0.),
                            item_list("items", "item", items.clone()),
                            whole("delay").min(0.).label("After (s)"),
                        ]
                    })
                    .collapsed(),
                ]
            }),
            item_list("given", "item", self.items.clone()).label("Given on taking it"),
            whole("cost").min(0.).label("Cost (copper)"),
            group("flags", move || {
                vec![
                    multi("accept", flags.clone()).label("On taking it"),
                    multi("finish", flags.clone()).label("On handing it in"),
                ]
            })
            .label("Character flags it gives")
            .hint("What the game remembers of the character, named in Records under Flags")
            .collapsed(),
        ]
    }

    pub fn chain(&self) -> Vec<Field> {
        vec![
            multi("after", self.quests.clone()),
            select("next", self.quests.clone()).none("None"),
            select("breadcrumbFor", self.quests.clone())
                .none("None")
                .label("Leads to"),
            text("exclusiveGroup"),
            check("repeatable"),
            check("daily"),
        ]
    }

    fn sources(&self, act: bool) -> Field {
        let p = self.clone();
        let (key, one) = if act { ("act", "way") } else { ("drops", "drop") };
        list(
            key,
            one,
            move || {
                let mut fields = vec![];
                if act {
                    fields.push(text("ability").show(|o| !o.contains_key("item")));
                    fields.push(alternative("item", p.items.clone(), &["ability"]));
                } else {
                    fields.push(alternative(
                        "objectKind",
                        p.types.clone(),
                        &["creature", "object", "pool"],
                    ));
                    fields.push(number("chance").min(0.).max(1.));
                }
                fields.extend([
                    alternative(
                        "creature",
                        p.creatures.clone(),
                        &["object", "objectKind", "pool", "time"],
                    ),
                    alternative(
                        "object",
                        p.objects.clone(),
                        &["creature", "objectKind", "pool", "area"],
                    ),
                    alternative(
                        "pool",
                        p.pools.clone(),
                        &["creature", "objectKind", "object", "area"],
                    ),
                    land_area("area", &p.areas)
                        .none("Anywhere")
                        .show(|o| o.contains_key("creature") || o.contains_key("objectKind")),
                    seconds().show(|o| !o.contains_key("creature")),
                ]);
                fields
            },
            move |_| {
                blank(if act {
                    json!({"ability":"","creature":""})
                } else {
                    json!({"chance":1,"creature":""})
                })
            },
        )
    }

    pub fn objective(&self) -> Vec<Field> {
        let mut targets = self.objects.as_ref().clone();
        targets.extend(
            self.types
                .iter()
                .map(|(id, n)| (format!("kind:{id}"), format!("Any {n}"))),
        );
        targets.extend(
            self.pools
                .iter()
                .map(|(id, n)| (format!("pool:{id}"), format!("Pool {n}"))),
        );
        vec![
            select("kind", opts(&OBJECTIVE_KINDS)).then(|row| {
                let kind = row["kind"].as_str().unwrap();
                if let Ok(Value::Object(next)) = with_kind(&json!(row), kind) {
                    *row = next;
                }
            }),
            select("kill", self.creatures.clone())
                .label("Creature")
                .show(|o| o.contains_key("kill")),
            select("bring", self.items.clone())
                .label("Item")
                .show(|o| o.contains_key("bring")),
            select("talk", self.npcs.clone())
                .label("NPC")
                .show(|o| o.contains_key("talk")),
            land_area("reach", &self.areas)
                .label("Area")
                .show(|o| o.contains_key("reach")),
            select("standing", self.factions.clone())
                .label("Faction")
                .show(|o| o.contains_key("standing")),
            select("atLeast", opts(&standing_ids())).show(|o| o.contains_key("standing")),
            select("use", form::owned(targets))
                .label("Object")
                .show(|o| o.contains_key("use")),
            self.sources(true).show(|o| o.contains_key("act")),
            count().show(|o| {
                ["kill", "bring", "act"].iter().any(|k| o.contains_key(*k))
                    || target(o, "pool:")
                    || target(o, "kind:")
            }),
            seconds().show(|o| o.contains_key("use")),
            check("lights").show(|o| o.contains_key("use")),
            land_area("area", &self.areas)
                .none("Anywhere")
                .show(|o| o.contains_key("kill") || target(o, "kind:")),
            text("text").label("Log text"),
            area("doneText")
                .label("Moment")
                .show(|o| !o.contains_key("bring") && !o.contains_key("standing")),
            self.sources(false).show(|o| o.contains_key("bring")),
        ]
    }

    pub fn advanced(&self) -> Vec<Field> {
        let p = self.clone();
        vec![
            check("failOnDeath"),
            whole("timeLimit").label("Time limit (s)").min(0.),
            whole("objectsReturn").label("Objects back (s)").min(0.),
            list(
                "sourceItems",
                "source item",
                move || vec![select("item", p.items.clone()), count(), p.sources(false)],
                |_| blank(json!({"item":""})),
            ),
        ]
    }
}
fn target(o: &Obj, prefix: &str) -> bool {
    o.get("use")
        .and_then(Value::as_str)
        .is_some_and(|s| s.starts_with(prefix))
}
