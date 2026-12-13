//! The fields of a profession's own parts and its entries, its recipes, items, nodes, corpses,
//! catches and drops, as the Professions tab's forms show them, by `schema/profession.schema.json`.

use std::rc::Rc;
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::fields::{Made, ability_fields, new_status, status_fields};
use crate::form::{
    self, Field, Obj, Opts, area, check, group, list, multi, number, range, select, text, whole, words,
};

/// What a profession's fields pick from: the items its records can name, the World's other
/// professions, the factions, its own recipes as `<profession>/<id>`, and its nodes.
#[derive(Clone, Default)]
pub(super) struct Lists {
    pub items: Opts,
    pub professions: Opts,
    pub factions: Opts,
    pub recipes: Opts,
    pub nodes: Opts,
}

fn schema(file: &str) -> &'static Value {
    static PROFESSION: OnceLock<Value> = OnceLock::new();
    static ITEM: OnceLock<Value> = OnceLock::new();
    static FACTIONS: OnceLock<Value> = OnceLock::new();
    let (cell, text) = match file {
        "item" => (&ITEM, include_str!("../../../../../schema/item.schema.json")),
        "factions" => (
            &FACTIONS,
            include_str!("../../../../../schema/factions.schema.json"),
        ),
        _ => (
            &PROFESSION,
            include_str!("../../../../../schema/profession.schema.json"),
        ),
    };
    cell.get_or_init(|| serde_json::from_str(text).expect("the schema reads"))
}

fn schema_opts(file: &str, pointer: &str) -> Opts {
    let words: Vec<String> = schema(file)
        .pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    form::owned(words.into_iter().map(|w| (w.clone(), w)).collect())
}

fn obj(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

fn qualities() -> Opts {
    super::fields::schema_opts("common", "/$defs/quality/enum")
}

/// A group kept only while it holds `needs`: without it, it's left out.
fn kept_with(f: Field, needs: &'static str) -> Field {
    f.group_read_write(
        |v| v.and_then(Value::as_object).cloned().unwrap_or_default(),
        move |o| {
            if o.contains_key(needs) {
                Value::Object(o)
            } else {
                Value::Null
            }
        },
    )
}

/// A standing with a faction that something needs.
pub(super) fn standing(key: &str, label: &str, hint: &str, factions: &Opts) -> Field {
    let factions = factions.clone();
    let f = group(key, move || {
        vec![
            select("faction", factions.clone()).none("none"),
            select("standing", schema_opts("factions", "/$defs/standing/enum")),
        ]
    })
    .label(label)
    .hint(hint)
    .collapsed();
    kept_with(f, "faction")
}

/// Which creatures, by one of category, family, creature or tag. An `optional` one can be left out,
/// for every creature.
fn from(optional: bool, hint: &str) -> Field {
    let by = form::named(&[
        ("type", "category"),
        ("family", "family"),
        ("creature", "creature"),
        ("tag", "tag"),
    ]);
    group("from", move || {
        let pick = select("by", by.clone());
        vec![
            if optional { pick.none("every one") } else { pick },
            text("what").hint("such as humanoid, wolves, a creature's id, or caster"),
        ]
    })
    .hint(hint)
    .group_read_write(
        |v| match v.and_then(Value::as_object).and_then(|o| o.iter().next()) {
            Some((by, what)) => obj(json!({"by": by, "what": what})),
            None => Obj::new(),
        },
        |o| match o.get("by").and_then(Value::as_str) {
            Some(by) => json!({ by: o.get("what").cloned().unwrap_or(json!("")) }),
            None => Value::Null,
        },
    )
}

/// What something gives: items, each with a count range and a chance.
fn loot(l: &Lists, label: &str) -> Field {
    let items = l.items.clone();
    list(
        "loot",
        "item",
        move || {
            vec![
                select("item", items.clone()).none("pick one"),
                range("count").min(1.0).hint("1 when left out"),
                number("chance")
                    .min(0.0)
                    .max(1.0)
                    .hint("0 to 1; always when left out"),
            ]
        },
        |_| Some(Obj::new()),
    )
    .label(label)
}

/// One item picked from the list, at `key`.
fn item(key: &str, l: &Lists) -> Field {
    select(key, l.items.clone()).none("none")
}

/// A recipe's fields.
pub(super) fn recipe_fields(l: &Lists) -> Vec<Field> {
    let (items, makes_items) = (l.items.clone(), l.items.clone());
    let lists = l.clone();
    let reagents = list(
        "reagents",
        "reagent",
        move || {
            vec![
                select("item", items.clone()).none("pick one"),
                whole("count").min(1.0).hint("1 by default"),
            ]
        },
        |_| Some(Obj::new()),
    )
    .hint("what it uses up");
    let makes = kept_with(
        group("makes", move || {
            vec![
                select("item", makes_items.clone()).none("nothing"),
                whole("count").min(1.0).hint("1 by default"),
            ]
        })
        .hint("the item it makes; leave it out for a recipe that breaks gear down"),
        "item",
    );
    let breaks_down = list(
        "breaksDown",
        "kind of gear",
        move || {
            vec![
                whole("skill")
                    .min(1.0)
                    .max(300.0)
                    .hint("the skill it needs, 1 when left out"),
                multi("qualities", qualities()),
                range("levels").label("item levels").min(1.0),
                loot(&lists, "gives"),
            ]
        },
        |_| {
            Some(obj(
                json!({"qualities": ["uncommon"], "levels": [1, 20], "loot": []}),
            ))
        },
    )
    .label("breaks down")
    .hint("turns gear you hold into materials, by the first of these its quality and item level fit")
    .adv("breaking gear down");
    vec![
        text("name").hint("the made item's name when left out"),
        whole("learn").label("skill").min(1.0).max(300.0).hint("the skill it needs"),
        whole("gray")
            .min(1.0)
            .max(300.0)
            .hint("where it stops giving skill; orange, yellow and green fall evenly before it"),
        whole("cost").min(0.0).hint(
            "what a trainer charges to teach it, in copper; without one, only a recipe item or a quest teaches it",
        ),
        standing(
            "requiresStanding",
            "needs standing",
            "a standing with a faction trainers teach it only from",
            &l.factions,
        ),
        makes,
        reagents,
        item("tool", l).hint("an item that has to be in your bags, not used up"),
        text("station").hint("a tag a placed object within 30 ft has to have, such as anvil or smelter"),
        number("time").min(0.0).hint("seconds to make it"),
        check("inspiration").hint("making it costs a moment of inspiration, which comes once a day"),
        check("ifNeeded")
            .label("only if needed")
            .hint("there only when nothing else in the world gives what it makes")
            .adv("when it's there"),
        check("onlyIfUsed")
            .label("only if used")
            .hint("there only when a recipe in the world uses what it makes")
            .adv("when it's there"),
        multi("needs", l.professions.clone())
            .hint("professions the world has to have, every one")
            .adv("when it's there"),
        multi("without", l.professions.clone())
            .hint("professions the world mustn't have, any")
            .adv("when it's there"),
        breaks_down,
    ]
}

pub(super) fn node_fields(l: &Lists) -> Vec<Field> {
    vec![
        text("name"),
        whole("level")
            .min(1.0)
            .hint("it needs 5 times this in skill, unless skill says otherwise"),
        whole("skill")
            .min(1.0)
            .max(300.0)
            .hint("the skill it needs, in place of 5 times its level"),
        whole("gray")
            .min(1.0)
            .max(400.0)
            .hint("where gathering it stops giving skill; 100 over what it needs when left out"),
        text("object").hint("the object it looks like: a built-in kind, or built:<id>"),
        words("themes")
            .hint("the biomes and kinds of place it grows or lies in, such as swamp, riverbank or graveyard"),
        loot(l, "gives"),
    ]
}

pub(super) fn corpse_fields(l: &Lists) -> Vec<Field> {
    vec![
        from(true, "the skinnable creatures it's for; every one when left out"),
        range("levels")
            .label("creature levels")
            .min(1.0)
            .hint("every level when left out"),
        loot(l, "gives"),
    ]
}

pub(super) fn catch_fields(l: &Lists) -> Vec<Field> {
    vec![
        select("item", l.items.clone()).none("pick one"),
        range("count").min(1.0).hint("1 when left out"),
        number("weight")
            .min(0.0)
            .hint("how likely it is among those that fit; 1 when left out"),
        multi(
            "waters",
            schema_opts("profession", "/$defs/catch/properties/waters/items/enum"),
        )
        .hint("the water types it's in; every one when left out"),
        words("biomes").hint("the biomes it's in; every one when left out"),
        range("levels")
            .label("zone levels")
            .min(1.0)
            .hint("by the zone's lowest level; every level when left out"),
        select("pool", l.nodes.clone())
            .none("any water")
            .hint("caught only near a node of this kind placed in the water"),
    ]
}

pub(super) fn drop_fields(l: &Lists) -> Vec<Field> {
    vec![
        from(false, "the creatures it drops from"),
        item("item", l).hint("one item it drops; or give it tiers instead"),
        multi("tiered", l.items.clone()).label("tiers").hint(
            "drops the one with the highest item level at or under the creature's level, or the lowest",
        ),
        range("levels")
            .label("creature levels")
            .min(1.0)
            .hint("every level when left out"),
        number("chance")
            .min(0.0)
            .max(1.0)
            .hint("the chance one kill drops it, 0 to 1"),
        range("count").min(1.0).hint("1 when left out"),
    ]
}

/// Stats by name, each a number.
fn stat_pairs(key: &str, label: &str) -> Field {
    let mut stats = super::fields::enum_of("common", "/$defs/stat/enum");
    stats.push("primary".into());
    let stats = form::owned(stats.into_iter().map(|w| (w.clone(), w)).collect());
    form::pairs(key, "stat", "stat", stats, number("amount")).label(label)
}

/// A profession item's fields, `item` the one shown, for its ability's statuses.
pub(super) fn item_fields(l: &Lists, item: &Obj) -> Vec<Field> {
    let mut holder = Obj::new();
    if let Some(s) = item.get("statuses") {
        holder.insert("statuses".into(), s.clone());
    }
    let made: Rc<Made> = Made::of(&holder);
    let (for_use, for_statuses) = (made.clone(), made);
    let professions = l.professions.clone();
    let (gather, boost) = (professions.clone(), professions.clone());
    let enchant_slots = schema_opts("item", "/properties/enchant/properties/slot/enum");
    let more = "more about it";
    vec![
        text("name"),
        select("quality", qualities()),
        whole("itemLevel").label("item level").min(1.0),
        select("slot", super::fields::schema_opts("common", "/$defs/slot/enum")).none("none"),
        area("description"),
        text("icon").hint("an icon by name"),
        whole("stack").min(1.0),
        whole("price").min(0.0).hint("in copper"),
        check("consumed").hint("using it uses it up"),
        select("teaches", l.recipes.clone())
            .none("nothing")
            .hint("a recipe item: using it teaches this recipe, and uses it up"),
        kept_with(
            group("requiresProfession", move || {
                vec![
                    select("profession", professions.clone()).none("none"),
                    whole("skill").min(1.0).max(300.0),
                ]
            })
            .label("requires profession")
            .collapsed(),
            "profession",
        ),
        standing(
            "requiresStanding",
            "requires standing",
            "a standing with a faction you need to buy, wear or use it",
            &l.factions,
        ),
        group("use", move || ability_fields(&for_use))
            .label("ability it casts")
            .collapsed(),
        list(
            "statuses",
            "status",
            move || {
                let mut f = vec![text("id").hint("what its ability names it by")];
                f.extend(status_fields(&for_statuses));
                f
            },
            |held| Some(new_status(held)),
        )
        .label("statuses it puts on"),
        select(
            "armorType",
            super::fields::schema_opts("common", "/$defs/armorType/enum"),
        )
        .label("armor type")
        .none("none")
        .adv(more),
        text("weaponType").label("weapon type").adv(more),
        number("speed").min(0.0).adv(more),
        check("caster")
            .hint("gives spell power in place of weapon damage")
            .adv(more),
        whole("requiredLevel").label("required level").min(1.0).adv(more),
        range("damage").adv(more),
        stat_pairs("stats", "stats").adv(more),
        words("colors").hint("main, trim: two #rrggbb colors").adv(more),
        whole("slots")
            .hint("makes it a bag: how many slots it adds")
            .adv(more),
        kept_with(
            group("makes", {
                let items = l.items.clone();
                move || {
                    vec![
                        select("item", items.clone()).none("nothing"),
                        whole("count").min(1.0).hint("1 by default"),
                    ]
                }
            })
            .hint("using it from the bags makes another item")
            .collapsed(),
            "item",
        )
        .adv(more),
        kept_with(
            group("gatherTool", move || {
                vec![
                    select("profession", gather.clone()).none("none"),
                    whole("bonus").min(0.0),
                ]
            })
            .label("gathering tool")
            .collapsed(),
            "profession",
        )
        .adv(more),
        kept_with(
            group("boost", move || {
                vec![
                    select("profession", boost.clone()).none("none"),
                    whole("skill").min(1.0).max(300.0),
                    number("duration").label("duration s").min(0.0),
                ]
            })
            .hint("using it, as a lure, adds skill to a profession for a while")
            .collapsed(),
            "profession",
        )
        .adv(more),
        kept_with(
            group("enchant", move || {
                vec![
                    select("slot", enchant_slots.clone()).none("none"),
                    stat_pairs("stats", "stats"),
                ]
            })
            .hint("a scroll: using it works these stats onto the gear worn where slot says")
            .collapsed(),
            "slot",
        )
        .adv(more),
        select("kind", schema_opts("item", "/properties/kind/enum"))
            .none("worked out")
            .adv(more),
        area("text")
            .hint("makes it readable, in Markdown, --- between pages")
            .adv("reading"),
        select(
            "look",
            super::fields::schema_opts("common", "/$defs/readableLook/enum"),
        )
        .none("parchment")
        .adv("reading"),
        check("inLibrary")
            .label("kept in the Library")
            .default(true)
            .adv("reading"),
        text("set")
            .hint("the named set it's gathered into in the Library")
            .adv("reading"),
        area("notes").adv("notes"),
    ]
}

/// The fields of an entry of `list`, `entry` the one shown.
pub(super) fn entry_fields(list: &str, l: &Lists, entry: &Obj) -> Vec<Field> {
    match list {
        "recipes" => recipe_fields(l),
        "items" => item_fields(l, entry),
        "nodes" => node_fields(l),
        "corpses" => corpse_fields(l),
        "catches" => catch_fields(l),
        _ => drop_fields(l),
    }
}

/// A profession's own fields the Professions tab shows in forms: how it gathers and what it needs.
pub(super) fn gathering_fields(l: &Lists) -> Vec<Field> {
    let items = l.items.clone();
    vec![
        kept_with(
            group("gathers", move || {
                vec![
                    select(
                        "from",
                        form::named(&[
                            ("node", "nodes"),
                            ("corpse", "skinnable bodies"),
                            ("water", "water"),
                        ]),
                    )
                    .none("nothing"),
                    select("tool", items.clone())
                        .none("none")
                        .hint("an item that has to be in your bags"),
                ]
            })
            .collapsed(),
            "from",
        ),
        multi("needs", l.professions.clone()).hint("professions the world has to have for this one"),
    ]
}
