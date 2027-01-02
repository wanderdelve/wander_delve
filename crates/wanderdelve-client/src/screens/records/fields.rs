//! The fields of abilities, their effects and the conditions they hang on, as the Records screen's
//! forms show them, by the formats in `schema/`. Lists of options come from the schema where it
//! has them. Fields that pick a status, an ability, a unit or a resource take their options from
//! what holds them: a class, or an item.

use std::rc::Rc;
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::form::{
    self, Field, Obj, Opts, amount, area, check, color, group, list, multi, number, number_or, number_value,
    opts, select, text, whole, words,
};

/// What a class or an item holds that its parts name, as options.
#[derive(Clone, Default)]
pub(super) struct Made {
    pub abilities: Opts,
    pub statuses: Opts,
    pub units: Opts,
    /// The creatures a creature's summon can bring, or none for a class's or an item's.
    pub creatures: Opts,
    pub specializations: Opts,
    pub resources: Opts,
    /// Its talents, by tier.
    pub talents: Obj,
}

/// Each of `holder`'s `list`, by its `key` and its name.
fn listed(holder: &Obj, list: &str, key: &str) -> Opts {
    let items = holder.get(list).and_then(Value::as_array).into_iter().flatten();
    form::owned(
        items
            .filter_map(|i| {
                let id = i.get(key)?.as_str()?.to_string();
                let name = i.get("name").and_then(Value::as_str).filter(|n| !n.is_empty());
                Some((id.clone(), name.map_or(id, String::from)))
            })
            .collect(),
    )
}

impl Made {
    /// What `holder`, a class or something shaped like one, holds.
    pub fn of(holder: &Obj) -> Rc<Made> {
        Rc::new(Made {
            abilities: listed(holder, "abilities", "id"),
            statuses: listed(holder, "statuses", "id"),
            units: listed(holder, "units", "id"),
            creatures: Opts::default(),
            specializations: listed(holder, "specializations", "id"),
            resources: listed(holder, "resources", "key"),
            talents: holder
                .get("talents")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        })
    }

    /// What a creature's kit holds, a summon in it able to bring any of `creatures`.
    pub fn of_kit(holder: &Obj, creatures: Opts) -> Rc<Made> {
        let mut made = Rc::unwrap_or_clone(Made::of(holder));
        made.creatures = creatures;
        Rc::new(made)
    }
}

/// A schema file, read once.
fn schema(file: &str) -> &'static Value {
    static COMMON: OnceLock<Value> = OnceLock::new();
    static ABILITY: OnceLock<Value> = OnceLock::new();
    static STATUS: OnceLock<Value> = OnceLock::new();
    static CLASS: OnceLock<Value> = OnceLock::new();
    static PROFESSION: OnceLock<Value> = OnceLock::new();
    static ITEM: OnceLock<Value> = OnceLock::new();
    static FACTIONS: OnceLock<Value> = OnceLock::new();
    let (cell, text) = match file {
        "ability" => (
            &ABILITY,
            include_str!("../../../../../schema/ability.schema.json"),
        ),
        "status" => (&STATUS, include_str!("../../../../../schema/status.schema.json")),
        "class" => (&CLASS, include_str!("../../../../../schema/class.schema.json")),
        "profession" => (
            &PROFESSION,
            include_str!("../../../../../schema/profession.schema.json"),
        ),
        "item" => (&ITEM, include_str!("../../../../../schema/item.schema.json")),
        "factions" => (
            &FACTIONS,
            include_str!("../../../../../schema/factions.schema.json"),
        ),
        _ => (&COMMON, include_str!("../../../../../schema/common.schema.json")),
    };
    cell.get_or_init(|| serde_json::from_str(text).expect("the schema reads"))
}

/// The enum at `pointer` in a schema file, as words.
pub(super) fn enum_of(file: &str, pointer: &str) -> Vec<String> {
    schema(file)
        .pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| match v {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .collect()
}

/// That enum as options.
pub(super) fn schema_opts(file: &str, pointer: &str) -> Opts {
    form::owned(
        enum_of(file, pointer)
            .into_iter()
            .map(|w| (w.clone(), w))
            .collect(),
    )
}

/// That enum as the options `common` names, then the rest, set apart.
fn split(file: &str, pointer: &str, common: &[&str]) -> (Opts, Opts) {
    let all = enum_of(file, pointer);
    let rest: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|w| !common.contains(w))
        .collect();
    (opts(common), opts(&rest))
}

const SCHOOL: &str = "/$defs/school/enum";
const CREATURE_TYPE: &str = "/$defs/creatureType/enum";
const EFFECT: &str = "/$defs/effect/properties";

fn schools() -> Opts {
    schema_opts("common", SCHOOL)
}

fn school_lists() -> Opts {
    let mut all = enum_of("common", SCHOOL);
    all.push("all".into());
    form::owned(all.into_iter().map(|w| (w.clone(), w)).collect())
}

fn creature_types() -> Opts {
    schema_opts("common", CREATURE_TYPE)
}

/// Shows a field only for these `type`s.
pub(super) fn is(types: &'static [&'static str]) -> impl Fn(&Obj) -> bool + 'static {
    move |v| {
        v.get("type")
            .and_then(Value::as_str)
            .is_some_and(|t| types.contains(&t))
    }
}

/// Shows a field only for these condition kinds.
fn kind_is(kinds: &'static [&'static str]) -> impl Fn(&Obj) -> bool + 'static {
    move |v| {
        v.get("kind")
            .and_then(Value::as_str)
            .is_some_and(|t| kinds.contains(&t))
    }
}

fn word(v: &Obj, key: &str) -> String {
    wanderdelve_edit::json::text(v, key).to_string()
}

fn obj(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

/// Shows a select's default written out as leaving it out.
fn defaulted(f: Field, default: &'static str) -> Field {
    f.read_write(
        move |v| v.as_str().filter(|s| *s != default).map(String::from),
        |s| json!(s),
    )
}

/// What a condition of a kind that holds a value under its own key starts with.
fn plain_condition(kind: &str) -> Option<Value> {
    Some(match kind {
        "state" => json!("casting"),
        "position" => json!("behind"),
        "since" => json!("attack"),
        "resource" | "holders" | "inEffectArea" | "group" | "ready" => json!(""),
        "unitsOut" | "nearUnits" | "classification" => json!([]),
        "spentAtLeast" => json!(1),
        "targetsHitAtLeast" => json!(2),
        "outcome" => json!("crit"),
        "targetHealthBelowMine" => json!(true),
        "wielding" => json!("shield"),
        "attacking" => json!("other"),
        _ => return None,
    })
}

const PLAIN_KINDS: [&str; 17] = [
    "state",
    "position",
    "since",
    "resource",
    "holders",
    "unitsOut",
    "nearUnits",
    "classification",
    "inEffectArea",
    "spentAtLeast",
    "targetsHitAtLeast",
    "outcome",
    "targetHealthBelowMine",
    "group",
    "wielding",
    "ready",
    "attacking",
];

/// A condition as the form edits it, with the `kind` the format leaves implicit.
pub(super) fn read_condition(c: &Obj) -> Obj {
    let with = |kind: &str, rest: &Obj| {
        let mut out = Obj::new();
        out.insert("kind".into(), json!(kind));
        out.extend(rest.clone());
        out
    };
    if c.contains_key("health") {
        return with("health", c);
    }
    if c.contains_key("status") {
        return with("status", c);
    }
    if let Some(any) = c.get("anyOf") {
        return obj(json!({"kind": "anyOf", "anyOf": any}));
    }
    if let Some(not) = c.get("not") {
        return obj(json!({"kind": "not", "not": [not]}));
    }
    if let Some(t) = c.get("targetIs") {
        return obj(json!({"kind": "targetIs", "targetIs": t}));
    }
    if let Some(plain) = PLAIN_KINDS.iter().find(|k| c.contains_key(**k)) {
        return with(plain, c);
    }
    for kind in ["stealthed", "inCombat"] {
        if let Some(yes) = c.get(kind) {
            return obj(json!({"kind": kind, "yes": yes}));
        }
    }
    obj(json!({"kind": "health", "health": "self"}))
}

/// That back as the format has it.
pub(super) fn write_condition(mut c: Obj) -> Value {
    let kind = c
        .remove("kind")
        .and_then(|k| k.as_str().map(String::from))
        .unwrap_or_default();
    let get = |k: &str| c.get(k).cloned();
    match kind.as_str() {
        "health" => {
            let mut out = obj(json!({"health": get("health").unwrap_or(json!("self"))}));
            match (get("below"), get("above")) {
                (Some(b), _) => out.insert("below".into(), b),
                (None, Some(a)) => out.insert("above".into(), a),
                (None, None) => out.insert("below".into(), json!(100)),
            };
            Value::Object(out)
        }
        "status" => {
            let mut out = obj(json!({
                "status": get("status").unwrap_or(json!("")),
                "on": get("on").unwrap_or(json!("self")),
            }));
            for k in ["stacks", "endsWithin", "from"] {
                if let Some(v) = get(k) {
                    out.insert(k.into(), v);
                }
            }
            Value::Object(out)
        }
        "not" => {
            let first = c.get("not").and_then(|n| n.get(0)).cloned();
            json!({"not": first.unwrap_or(json!({"status": "", "on": "self"}))})
        }
        "targetIs" => json!({"targetIs": get("targetIs").unwrap_or(json!("enemy"))}),
        "anyOf" => json!({"anyOf": get("anyOf").unwrap_or(json!([]))}),
        k => match plain_condition(k) {
            // One just picked holds its key from the start, so reading it back finds the same kind.
            Some(start) => {
                let mut out = Obj::new();
                out.insert(k.to_string(), start);
                out.extend(c);
                Value::Object(out)
            }
            None => json!({ k: get("yes").unwrap_or(json!(true)) }),
        },
    }
}

/// Clears what a condition held before its kind changed, which would read back as that kind.
fn fresh_kind(c: &mut Obj) {
    c.retain(|k, _| k == "kind");
}

/// A condition's own fields; one that `nests` can be an any-of or a not.
fn simple_condition_fields(m: &Rc<Made>, nests: bool) -> Vec<Field> {
    let cond = |pointer: &str| schema_opts("common", &format!("/$defs/condition/oneOf/{pointer}"));
    vec![
        select("kind", condition_kinds())
            .label("needs")
            .more(more_condition_kinds(nests))
            .then(fresh_kind),
        text("group").label("of group").show(kind_is(&["group"])),
        select("wielding", cond("21/properties/wielding/enum")).show(kind_is(&["wielding"])),
        select("state", cond("7/properties/state/enum")).show(kind_is(&["state"])),
        select("position", opts(&["behind", "inFront"])).show(kind_is(&["position"])),
        select("since", cond("9/properties/since/enum")).show(kind_is(&["since"])),
        select("resource", m.resources.clone())
            .none("pick one")
            .show(kind_is(&["resource"])),
        check("percent").label("in percent").show(kind_is(&["resource"])),
        check("full").show(kind_is(&["resource"])),
        select("ready", m.abilities.clone())
            .label("ability")
            .none("pick one")
            .show(kind_is(&["ready"])),
        select("holders", m.statuses.clone())
            .label("of status")
            .none("pick one")
            .show(kind_is(&["holders"])),
        whole("atLeast")
            .label("at least")
            .min(0.0)
            .show(kind_is(&["holders"])),
        whole("atMost")
            .label("at most")
            .min(0.0)
            .show(kind_is(&["holders"])),
        multi("unitsOut", m.units.clone())
            .label("units")
            .show(kind_is(&["unitsOut"])),
        multi("nearUnits", m.units.clone())
            .label("units")
            .show(kind_is(&["nearUnits"])),
        number("within")
            .label("within ft")
            .min(0.0)
            .show(kind_is(&["nearUnits"])),
        multi("classification", cond("14/properties/classification/items/enum"))
            .label("kinds")
            .show(kind_is(&["classification"])),
        select("inEffectArea", m.abilities.clone())
            .label("of ability")
            .none("pick one")
            .show(kind_is(&["inEffectArea"])),
        number("spentAtLeast")
            .label("points")
            .min(0.0)
            .show(kind_is(&["spentAtLeast"])),
        whole("targetsHitAtLeast")
            .label("targets")
            .min(1.0)
            .show(kind_is(&["targetsHitAtLeast"])),
        select("outcome", opts(&["crit", "survived"])).show(kind_is(&["outcome"])),
        select("targetIs", cond("6/properties/targetIs/enum"))
            .label("used on")
            .show(kind_is(&["targetIs"])),
        select("attacking", opts(&["you", "other", "anyone", "none"])).show(kind_is(&["attacking"])),
        whole("stacks")
            .label("at stacks")
            .min(1.0)
            .show(kind_is(&["status"])),
        number("endsWithin")
            .label("ending within s")
            .min(0.0)
            .show(kind_is(&["status"])),
        select("from", opts(&["anyone"]))
            .label("put on by")
            .none("you")
            .show(kind_is(&["status"])),
        select("health", opts(&["self", "target"])).show(kind_is(&["health"])),
        number("below")
            .min(0.0)
            .show(kind_is(&["health", "since", "resource"])),
        number("above")
            .min(0.0)
            .show(kind_is(&["health", "since", "resource"])),
        select("status", m.statuses.clone())
            .none("pick one")
            .show(kind_is(&["status"])),
        select("on", opts(&["self", "target"])).show(kind_is(&[
            "status",
            "state",
            "group",
            "classification",
            "attacking",
        ])),
        check("yes")
            .label("true")
            .default(true)
            .show(kind_is(&["stealthed", "inCombat"])),
    ]
}

/// A condition's fields; `depth` is how many more any-ofs and nots it can hold inside.
fn condition_fields(m: &Rc<Made>, depth: usize) -> Vec<Field> {
    let mut fields = simple_condition_fields(m, depth > 0);
    if depth > 0 {
        fields.push(conditions(m, "not", depth - 1).limit(1).show(kind_is(&["not"])));
        fields.push(
            conditions(m, "anyOf", depth - 1)
                .label("any of")
                .show(kind_is(&["anyOf"])),
        );
    }
    fields
}

fn condition_kinds() -> Opts {
    form::named(&[
        ("health", "health"),
        ("status", "a status"),
        ("resource", "a resource"),
        ("targetIs", "used on"),
        ("inCombat", "combat"),
        ("stealthed", "stealth"),
    ])
}

/// The rarer kinds of condition; with `nests`, any-of and not too.
fn more_condition_kinds(nests: bool) -> Opts {
    let mut kinds = vec![
        ("state", "a state"),
        ("position", "position"),
        ("since", "time since"),
        ("holders", "units holding"),
        ("unitsOut", "a unit out"),
        ("nearUnits", "near a unit"),
        ("classification", "a mob kind"),
        ("inEffectArea", "in your effect area"),
        ("spentAtLeast", "spent at least"),
        ("targetsHitAtLeast", "hit at least"),
        ("outcome", "the hit"),
        ("targetHealthBelowMine", "target under your health"),
        ("group", "a status group"),
        ("wielding", "what you wield"),
        ("ready", "an ability ready"),
        ("attacking", "whom a mob attacks"),
    ];
    if nests {
        kinds.extend([("anyOf", "any of"), ("not", "not")]);
    }
    form::named(&kinds)
}

/// A list of conditions under `key`, each with the depth left to nest.
pub(super) fn conditions(m: &Rc<Made>, key: &str, depth: usize) -> Field {
    let m = m.clone();
    list(
        key,
        "condition",
        move || condition_fields(&m, depth),
        |_| Some(obj(json!({"kind": "status", "on": "self"}))),
    )
    .list_read_write(
        |v| {
            v.and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|c| read_condition(&c.as_object().cloned().unwrap_or_default()))
                .collect()
        },
        |items| Value::Array(items.into_iter().map(write_condition).collect()),
    )
}

/// A level curve: its [level, multiplier] points as rows, written in rising level order, one to a
/// level.
pub(super) fn level_curve(key: &str) -> Field {
    list(
        key,
        "point",
        || vec![whole("level").min(1.0), number("by").label("times").min(0.0)],
        |items| {
            let top = items
                .iter()
                .filter_map(|p| p.get("level")?.as_i64())
                .max()
                .unwrap_or(0);
            Some(obj(json!({"level": top + 10, "by": 1})))
        },
    )
    .label("level curve")
    .list_read_write(
        |v| {
            v.and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|p| obj(json!({"level": p.get(0), "by": p.get(1)})))
                .collect()
        },
        |items| {
            let mut points: Vec<(i64, Value)> = items
                .into_iter()
                .filter_map(|p| {
                    let level = p.get("level")?.as_i64().filter(|l| *l >= 1)?;
                    let by = p.get("by").filter(|b| b.as_f64().is_some_and(|b| b > 0.0))?;
                    Some((level, by.clone()))
                })
                .collect();
            points.sort_by_key(|p| p.0);
            points.dedup_by_key(|p| p.0);
            json!(points.into_iter().map(|(l, b)| json!([l, b])).collect::<Vec<_>>())
        },
    )
}

fn by_missing_health() -> Field {
    group("byMissingHealth", || {
        vec![
            number("upTo").label("reaching at none"),
            select("of", opts(&["self", "target"]))
                .label("whose")
                .none("whoever it lands on"),
        ]
    })
    .label("more as health falls")
    .collapsed()
}

/// The rarer parts of an amount. `deep` lets them hold amounts of their own, once.
fn amount_more(m: &Rc<Made>, deep: bool) -> Vec<Field> {
    const SCALES: &str = "scales with";
    let share_of = {
        let m = m.clone();
        group("shareOf", move || {
            let recent = |s: &Obj| matches!(word(s, "of").as_str(), "recentDamage" | "recentHealthLost");
            vec![
                select(
                    "of",
                    schema_opts(
                        "common",
                        "/$defs/amount/oneOf/2/properties/shareOf/properties/of/enum",
                    ),
                ),
                number("share"),
                number("seconds").label("how far back s").min(0.0).show(recent),
                select("on", opts(&["target"]))
                    .label("who took it")
                    .none("self")
                    .show(recent),
                number("maxOfHealth").label("at most, of their health").min(0.0),
                multi("statuses", m.statuses.clone()).show(|s| word(s, "of") == "statusLeft"),
                select("resource", m.resources.clone())
                    .none("pick one")
                    .show(|s| word(s, "of") == "maxResource"),
            ]
        })
        .label("share of something tracked")
        .collapsed()
        .adv(SCALES)
    };
    let mut out = vec![
        number("weapon").label("× weapon").adv(SCALES),
        number("mastery").label("× mastery").adv(SCALES),
        number("byMastery")
            .label("% per mastery")
            .hint("the whole amount grows by this much for each point of mastery")
            .adv(SCALES),
        number("maxHealth")
            .label("× max health")
            .hint("of whoever it affects")
            .adv(SCALES),
        number("shareOfTrigger").label("× what set it off").adv(SCALES),
        share_of,
        by_missing_health().adv(SCALES),
        group("byDistanceMoved", || {
            vec![
                number("perFoot").label("more per foot"),
                number("upTo").label("at most times").min(0.0),
            ]
        })
        .label("grows with the distance just moved")
        .collapsed()
        .adv(SCALES),
    ];
    if deep {
        for (key, label) in [
            ("perSpent", "per point spent"),
            ("minimum", "at least"),
            ("maximum", "at most"),
        ] {
            let m = m.clone();
            let more: form::Fields = Rc::new(move || amount_more(&m, false));
            out.push(amount(key, Some(more)).label(label).adv("limits and spending"));
        }
    }
    out
}

/// An amount under `key`, with its rarer parts.
pub(super) fn amount_field(m: &Rc<Made>, key: &str) -> Field {
    let m = m.clone();
    amount(key, Some(Rc::new(move || amount_more(&m, true))))
}

fn per_count(m: &Rc<Made>) -> Field {
    let m = m.clone();
    group("perCount", move || {
        vec![
            select("statusStacks", m.statuses.clone())
                .label("stacks of")
                .none("none"),
            check("statusesFromMe").label("your statuses on the target"),
            multi("statusesOnTarget", m.statuses.clone()).label("of these on the target"),
            select("holders", m.statuses.clone())
                .label("units holding")
                .none("none"),
            multi("unitsOut", m.units.clone()).label("units out"),
            select("resource", m.resources.clone()).none("none"),
            form::pairs(
                "weights",
                "status",
                "status",
                m.statuses.clone(),
                number("counts").label("this many").min(0.0),
            )
            .label("counts as")
            .adv(""),
            number("add").hint("this much per count, not the whole amount again"),
            number("max").min(0.0).hint("the most it counts"),
        ]
    })
    .label("per count of")
    .collapsed()
}

/// A stack taken from this status, or from another named one.
fn spends_stack(m: &Rc<Made>) -> Field {
    let mut options = vec![("this status".to_string(), "this status".to_string())];
    options.extend(m.statuses.iter().cloned());
    select("spendsStack", form::owned(options)).none("no").read_write(
        |v| match v {
            Value::Bool(true) => Some("this status".into()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        },
        |s| if s == "this status" { json!(true) } else { json!(s) },
    )
}

/// Whether an effect is a summon that brings a creature as adds.
fn brings_creature(e: &Obj) -> bool {
    word(e, "type") == "summon" && !word(e, "creature").is_empty()
}

fn spread(e: &Obj) -> bool {
    matches!(word(e, "affects").as_str(), "enemies" | "allies")
}

const WHO: &str = "who it lands on";
const WHEN_IT: &str = "when it happens";
const HOW: &str = "how much";
const OTHER: &str = "other";
const AREA: &str = "the area";

/// Two numbers kept as a [first, second] pair under `key`, edited as `a` and `b`; neither or both.
fn number_pair(key: &str, a: &'static str, b: &'static str) -> Field {
    group(key, move || vec![number(a), number(b)]).group_read_write(
        move |v| {
            let v = v.and_then(Value::as_array);
            let at = |i: usize| v.and_then(|v| v.get(i)).cloned();
            let mut o = Obj::new();
            for (k, n) in [(a, at(0)), (b, at(1))] {
                if let Some(n) = n.filter(Value::is_number) {
                    o.insert(k.into(), n);
                }
            }
            o
        },
        move |o| match (o.get(a).and_then(Value::as_f64), o.get(b).and_then(Value::as_f64)) {
            (None, None) => Value::Null,
            (x, y) => json!([number_value(x.unwrap_or(0.0)), number_value(y.unwrap_or(0.0))]),
        },
    )
}

/// An effect area's path: its points as rows, each so many feet along and across, in order.
fn area_path() -> Field {
    list(
        "path",
        "point",
        || vec![number("along").label("along ft"), number("across").label("across ft")],
        |_| Some(obj(json!({"along": 10, "across": 0}))),
    )
    .ordered()
    .hint("where it goes once it lands, at its speed: each point from where it landed, along the way it faces and across to its right")
    .list_read_write(
        |v| {
            v.and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|p| obj(json!({"along": p.get(0), "across": p.get(1)})))
                .collect()
        },
        |items| {
            json!(
                items
                    .into_iter()
                    .map(|p| {
                        let n = |k: &str| number_value(p.get(k).and_then(Value::as_f64).unwrap_or(0.0));
                        json!([n("along"), n("across")])
                    })
                    .collect::<Vec<_>>()
            )
        },
    )
}

fn is_area(e: &Obj) -> bool {
    word(e, "type") == "effectArea"
}

/// An effect area's shape, size over its life, motion and look.
fn area_fields() -> Vec<Field> {
    let moves = |e: &Obj| is_area(e) && (e.contains_key("path") || e.contains_key("chases"));
    vec![
        select("form", schema_opts("common", &format!("{EFFECT}/form/enum")))
            .none("circle")
            .label("shape")
            .show(is_area)
            .adv(AREA),
        number("width")
            .label("width ft")
            .min(0.0)
            .show(|e| is_area(e) && word(e, "form") == "tube" && !e.contains_key("line"))
            .adv(AREA),
        number_pair("grows", "at first", "at the end")
            .label("grows")
            .hint("its size when it lands and when it ends, as shares of its radius and width")
            .show(is_area)
            .adv(AREA),
        select("growth", schema_opts("common", &format!("{EFFECT}/growth/enum")))
            .none("even")
            .hint("how it goes from the first size to the second")
            .show(|e| is_area(e) && e.contains_key("grows"))
            .adv(AREA),
        number_pair("from", "along", "across")
            .label("lands from")
            .hint("feet along the way it faces and across to its right from where its ability lands")
            .show(is_area)
            .adv(AREA),
        number("turn")
            .label("turned °")
            .min(-180.0)
            .max(180.0)
            .hint("degrees to the right of the way it faces: 180 behind, 90 or -90 beside")
            .show(is_area)
            .adv(AREA),
        area_path().show(is_area).adv(AREA),
        check("chases").label("chases its target").show(is_area).adv(AREA),
        number("speed").label("speed ft/s").min(0.0).show(moves).adv(AREA),
        number("warning")
            .label("warning s")
            .min(0.0)
            .hint("shown faintly this long before it lands, doing nothing")
            .show(is_area)
            .adv(AREA),
        check("sight")
            .label("needs sight")
            .hint("reaches only those its middle can see, so they can hide")
            .show(is_area)
            .adv(AREA),
        select(
            "harmful",
            form::named(&[("true", "harms"), ("false", "doesn't harm")]),
        )
        .none("as its effects say")
        .hint("drawn as a place to keep out of")
        .read_write(|v| v.as_bool().map(|b| b.to_string()), |s| json!(s == "true"))
        .show(is_area)
        .adv(AREA),
        check("mobsAvoid")
            .label("mobs avoid it")
            .hint("mobs it harms keep out of it and walk out of it")
            .show(is_area)
            .adv(AREA),
        color("areaColor").label("colour").show(is_area).adv(AREA),
        select(
            "areaLook",
            schema_opts("common", &format!("{EFFECT}/areaLook/enum")),
        )
        .none("as it harms or helps")
        .label("look")
        .show(is_area)
        .adv(AREA),
    ]
}

/// An effect inside another, under `key`, folded till it's opened.
fn inner_effect(m: &Rc<Made>, key: &str) -> Field {
    let m = m.clone();
    group(key, move || effect_fields(&m, true)).collapsed()
}

/// An ability's effect. A `nested` one holds no effects of its own.
pub(super) fn effect_fields(m: &Rc<Made>, nested: bool) -> Vec<Field> {
    let e = |k: &str| format!("{EFFECT}/{k}/enum");
    let (types, more_types) = split(
        "common",
        &e("type"),
        &[
            "damage",
            "heal",
            "status",
            "resource",
            "move",
            "dispel",
            "interrupt",
            "effectArea",
        ],
    );
    let resource_left = |e: &Obj| matches!(word(e, "kind").as_str(), "knockback" | "blink" | "dash");
    let mut f = vec![
        select("type", types).more(more_types),
        select("affects", schema_opts("common", &e("affects"))),
        amount_field(m, "amount").show(is(&["damage", "heal", "resource"])),
        select("school", schools())
            .none("the ability's")
            .show(is(&["damage"])),
        select("resource", m.resources.clone())
            .none("pick one")
            .show(is(&["resource"])),
        select("status", m.statuses.clone())
            .none("pick one")
            .show(is(&["status", "consume"])),
        select("status", m.statuses.clone())
            .none("none")
            .show(is(&["extend"])),
        select("status", m.statuses.clone())
            .label("those inside have")
            .none("none")
            .show(is(&["effectArea"])),
        number("duration")
            .label("duration s")
            .min(0.0)
            .hint("how long it lasts")
            .show(is(&["status", "taunt", "mark"])),
        whole("stacks")
            .min(1.0)
            .hint("all of them by default")
            .show(is(&["consume"])),
        number("seconds").show(is(&["extend", "consume"])),
        number("lockout")
            .label("lockout s")
            .min(0.0)
            .show(is(&["interrupt"])),
        select("kind", schema_opts("common", &e("kind"))).show(is(&["move"])),
        select("to", opts(&["self", "target", "ground", "mark"]))
            .none("plain")
            .show(is(&["move"])),
        number("distance")
            .label("distance ft")
            .min(0.0)
            .show(move |e| word(e, "type") == "move" && resource_left(e)),
        number("speed")
            .label("speed ft/s")
            .min(0.0)
            .show(|e| word(e, "type") == "move" && word(e, "kind") == "charge"),
        multi(
            "dispels",
            schema_opts("common", &format!("{EFFECT}/dispels/items/enum")),
        )
        .label("removes")
        .show(is(&["dispel"])),
        whole("count")
            .label("how many")
            .min(1.0)
            .show(is(&["dispel", "makeItem"])),
        text("item").hint("the item's id").show(is(&["makeItem"])),
        defaulted(
            select("around", opts(&["target", "ground", "holders", "random"])).none("self"),
            "self",
        )
        .show(is(&["effectArea"])),
        number("radius").label("radius ft").min(0.0).show(|e| {
            spread(e)
                || matches!(
                    word(e, "type").as_str(),
                    "extraTargets" | "castAbility" | "effectArea"
                )
                || brings_creature(e)
        }),
        number("lasts")
            .label("lasts s")
            .min(0.0)
            .show(is(&["effectArea"])),
        number("every")
            .label("every s")
            .min(0.0)
            .show(is(&["effectArea"])),
    ];
    if !nested {
        f.push(
            inner_effect(m, "effect")
                .label("each time")
                .show(is(&["effectArea"])),
        );
    }
    if !m.creatures.is_empty() {
        f.push(
            select("creature", m.creatures.clone())
                .none("pick one")
                .hint("brought as adds into its fight")
                .show(is(&["summon"])),
        );
        f.push(
            check("skipRewards")
                .label("worth nothing")
                .hint("killing them gives no loot, experience, reputation or quest credit")
                .default(true)
                .show(brings_creature),
        );
        f.push(
            words("at")
                .label("at spots")
                .hint("named spots on its summoner's placement, one add at each in turn")
                .show(brings_creature),
        );
        f.push(
            check("again")
                .label("again each use")
                .hint("brings them each time it's used, its cooldown setting the pace, not once a fight")
                .show(brings_creature),
        );
    }
    f.extend([
        select("unit", m.units.clone())
            .none("pick one")
            .show(|e| word(e, "type") == "summon" && !brings_creature(e)),
        whole("count").min(1.0).show(is(&["summon"])),
        number("lasts")
            .label("lasts s")
            .min(0.0)
            .hint("left out, until it dies or is dismissed")
            .show(is(&["summon"])),
        select("ability", m.abilities.clone())
            .none("pick one")
            .show(is(&["command", "castAbility"])),
        check("free").show(is(&["castAbility"])),
        number("strength").min(0.0).show(is(&["castAbility"])),
        multi("abilities", m.abilities.clone()).show(is(&["cooldown"])),
        number("by").label("seconds off").min(0.0).show(is(&["cooldown"])),
        check("reset").label("make ready").show(is(&["cooldown"])),
        whole("max").label("at most").min(1.0).show(is(&["extraTargets"])),
        number("share").show(is(&["extraTargets"])),
        check("clear").label("wipes it").show(is(&["threat"])),
        number("multiply").show(is(&["threat"])),
        number("health")
            .label("health %")
            .min(0.0)
            .show(is(&["resurrect"])),
        defaulted(
            select(
                "around",
                opts(&["target", "ground", "holders", "random", "summon", "landing"]),
            )
            .none("self"),
            "self",
        )
        .show(|e| spread(e) && word(e, "type") != "effectArea")
        .adv(WHO),
        whole("max")
            .label("at most")
            .min(1.0)
            .hint("how many it hits")
            .show(|e| spread(e) || matches!(word(e, "type").as_str(), "castAbility" | "status"))
            .adv(WHO),
        whole("max")
            .label("at most out")
            .min(1.0)
            .show(is(&["summon"]))
            .adv(WHO),
        defaulted(
            select("prefers", opts(&["injured", "farthest", "lowestHealth"])).none("nearest"),
            "nearest",
        )
        .show(|e| e.contains_key("max"))
        .adv(WHO),
        check("exceptTarget")
            .label("not the target")
            .show(spread)
            .adv(WHO),
        multi("holding", m.statuses.clone())
            .hint("only those holding one of these from you")
            .show(spread)
            .adv(WHO),
        select("attacking", opts(&["target"]))
            .label("only attacking")
            .none("anyone")
            .show(spread)
            .adv(WHO),
        multi("creatureTypes", creature_types()).label("only on").adv(WHO),
        number("height")
            .label("height ft")
            .min(0.0)
            .hint("above and below its center, 15 by default")
            .show(|e| word(e, "type") != "move" && spread(e))
            .adv(WHO),
        number("cone")
            .label("cone °")
            .min(0.0)
            .hint("a slice in front of you, around yourself only")
            .show(spread)
            .adv(WHO),
        check("line")
            .label("in a line")
            .show(|e| word(e, "type") == "effectArea" || spread(e))
            .adv(WHO),
        number("width").min(0.0).show(|e| e.contains_key("line")).adv(WHO),
        select("along", opts(&["path", "ground"]))
            .none("facing")
            .show(|e| e.contains_key("line"))
            .adv(WHO),
        multi("units", m.units.clone())
            .show(|e| {
                matches!(word(e, "type").as_str(), "command" | "consume") || word(e, "affects") == "summons"
            })
            .adv(WHO),
        conditions(m, "when", 2).adv(WHEN_IT),
        number("chance")
            .min(0.0)
            .hint("0 to 1, 1 by default")
            .adv(WHEN_IT),
        number("chancePerSpent")
            .label("chance per point")
            .min(0.0)
            .adv(WHEN_IT),
        amount_field(m, "amount").show(is(&["status"])).adv(HOW),
        whole("stacks").min(1.0).show(is(&["status"])).adv(HOW),
        per_count(m)
            .show(is(&[
                "damage", "heal", "resource", "status", "extend", "cooldown",
            ]))
            .adv(HOW),
        number_or("perTargetHit", json!(true), "or once each")
            .label("per target hit")
            .show(is(&["damage", "heal", "resource", "cooldown"]))
            .adv(HOW),
        number("maxTotal")
            .label("at most in all")
            .min(0.0)
            .show(|e| word(e, "type") == "extend" || e.contains_key("perTargetHit"))
            .adv(HOW),
        whole("softCap")
            .label("soft cap")
            .min(1.0)
            .hint("past this many hit, they share this many's worth")
            .show(is(&["damage", "heal", "status", "extraTargets", "effectArea"]))
            .adv(HOW),
        check("split")
            .hint("those hit share the amount")
            .show(is(&["damage", "heal", "status"]))
            .adv(HOW),
        number("others")
            .min(0.0)
            .hint("those besides the main target take this share")
            .show(is(&["damage", "heal"]))
            .adv(HOW),
        number("drain")
            .hint("heals you by this share of what it does")
            .show(is(&["damage"]))
            .adv(HOW),
        number("byExtraSpent")
            .label("times as much for spending extra")
            .min(0.0)
            .show(is(&["damage", "heal"]))
            .adv(HOW),
        number("durationPerSpent")
            .label("s per point spent")
            .min(0.0)
            .hint("more for each point the ability spends")
            .show(is(&["status"]))
            .adv(HOW),
        check("alwaysCrit")
            .label("always crits")
            .show(is(&["damage", "heal"]))
            .adv(HOW),
        conditions(m, "alwaysCritWhen", 2)
            .label("always crits when")
            .show(is(&["damage", "heal"]))
            .adv(HOW),
        number("critMultiplier")
            .label("crits do this many times")
            .min(0.0)
            .show(is(&["damage", "heal"]))
            .adv(HOW),
        check("scalesWithCrit")
            .label("more with crit chance")
            .show(is(&["damage", "heal"]))
            .adv(HOW),
        multi("schools", school_lists())
            .label("or schools")
            .show(is(&["damage"]))
            .adv(OTHER),
        text("param")
            .label("named")
            .hint("a name other things can change this number by")
            .adv(OTHER),
        text("category")
            .hint("a word like bleed or disease that stats and triggers can look for")
            .show(is(&["damage", "heal"]))
            .adv(OTHER),
        select("source", opts(&["summons"]))
            .label("done by")
            .none("the caster")
            .show(is(&["damage", "heal"]))
            .adv(OTHER),
        multi("statuses", m.statuses.clone())
            .show(is(&["extend", "consume"]))
            .adv(OTHER),
        number("perSpent")
            .label("s per point spent")
            .show(is(&["extend"]))
            .adv(OTHER),
        number("maxShare")
            .label("at most, share of full")
            .min(0.0)
            .show(is(&["extend"]))
            .adv(OTHER),
        check("refresh")
            .label("start it over")
            .show(is(&["extend"]))
            .adv(OTHER),
        check("apply")
            .label("apply if missing")
            .show(is(&["extend"]))
            .adv(OTHER),
        number("dealsLeft")
            .label("does this share of what's left")
            .show(is(&["consume"]))
            .adv(OTHER),
        check("keeps")
            .label("leaves it on")
            .show(|e| word(e, "type") == "consume" && e.contains_key("dealsLeft"))
            .adv(OTHER),
    ]);
    if !nested {
        f.push(
            inner_effect(m, "perStack")
                .label("for each stack taken")
                .show(is(&["consume"]))
                .adv(OTHER),
        );
    }
    f.extend(area_fields());
    f.extend([
        check("overlaps")
            .label("copies each work")
            .show(is(&["effectArea"]))
            .adv(OTHER),
        check("followsTarget")
            .label("follows its target")
            .show(is(&["effectArea"]))
            .adv(OTHER),
        whole("limit")
            .label("at most out")
            .min(1.0)
            .show(is(&["effectArea"]))
            .adv(OTHER),
    ]);
    if !nested {
        let inner = m.clone();
        f.push(
            inner_effect(m, "onEnter")
                .label("on entering")
                .show(is(&["effectArea"]))
                .adv(OTHER),
        );
        f.push(
            list(
                "effects",
                "effect",
                move || effect_fields(&inner, true),
                |_| Some(obj(json!({"type": "damage", "affects": "self"}))),
            )
            .label("several each time")
            .show(is(&["effectArea"]))
            .adv(OTHER),
        );
    }
    f.extend([
        number("height")
            .label("arc ft")
            .min(0.0)
            .show(|e| word(e, "type") == "move" && matches!(word(e, "kind").as_str(), "leap" | "knockback"))
            .adv(OTHER),
        check("flying").show(is(&["move"])).adv(OTHER),
        words("tags").label("with tags").show(is(&["dispel"])).adv(OTHER),
        check("obeys").show(is(&["summon"])).adv(OTHER),
        multi("statuses", m.statuses.clone())
            .label("arrives with")
            .show(is(&["summon"]))
            .adv(OTHER),
        whole("level")
            .label("at empowered level")
            .min(1.0)
            .show(is(&["castAbility"]))
            .adv(OTHER),
        text("tag").label("or tag").show(is(&["cooldown"])).adv(OTHER),
        whole("charges")
            .label("charges back")
            .min(1.0)
            .show(is(&["cooldown"]))
            .adv(OTHER),
        spends_stack(m)
            .label("takes a stack each time")
            .show(is(&["extraTargets"]))
            .adv(OTHER),
        select(
            "hit",
            schema_opts("status", "/properties/effects/items/properties/hit/enum"),
        )
        .label("only for hits")
        .none("any")
        .show(is(&["extraTargets"]))
        .adv(OTHER),
    ]);
    f
}

/// The visual and sound timings a cast has.
fn whens(pointer: &str) -> Opts {
    schema_opts("common", pointer)
}

/// How a swing feels and looks.
pub(super) fn feel_fields() -> Vec<Field> {
    vec![
        number("clipSpeed")
            .label("clip speed")
            .min(0.0)
            .hint("1 by default"),
        number("lunge")
            .label("lunge ft")
            .min(0.0)
            .hint("a melee swing has one by default, 0 is none"),
        number("pause")
            .label("pause on contact s")
            .min(0.0)
            .hint("a melee swing has one by default, 0 is none"),
        number("shake")
            .label("camera shake ft")
            .min(0.0)
            .hint("a big melee swing has some by default, 0 is none"),
    ]
}

/// The tuning a visual can have past its stock look, each left out for the stock's.
fn tuning_fields() -> Vec<Field> {
    let tune = "tuning";
    let mut out: Vec<Field> = [
        ("count", "at once"),
        ("rate", "per second"),
        ("lifetime", "each lasts"),
        ("speed", "speed"),
        ("spread", "spread degrees"),
        ("gravity", "gravity"),
        ("drag", "drag"),
        ("size", "size"),
        ("sizeEnd", "end size"),
        ("radius", "radius"),
        ("stretch", "stretch"),
        ("spin", "spin"),
        ("opacity", "opacity"),
        ("length", "trail seconds"),
        ("width", "width ft"),
        ("scroll", "scroll up"),
        ("scrollAcross", "scroll around"),
        ("repeat", "repeats up"),
        ("repeatAcross", "repeats around"),
    ]
    .into_iter()
    .map(|(k, l)| number(k).label(l).adv(tune))
    .collect();
    out.extend([
        number_or("duration", json!("cast"), "or the whole cast")
            .label("for seconds")
            .min(0.0)
            .adv(tune),
        check("follow").label("follows who it's on").adv(tune),
        select("direction", opts(&["up", "forward"]))
            .none("stock")
            .adv(tune),
        select("blend", opts(&["glow", "solid"])).none("stock").adv(tune),
        select("at", opts(&["feet", "chest"])).none("stock").adv(tune),
        select("facing", opts(&["camera", "ground"]))
            .none("stock")
            .adv(tune),
        select(
            "shape",
            schema_opts("common", "/$defs/visual/properties/shape/enum"),
        )
        .none("stock")
        .adv(tune),
        select(
            "fade",
            schema_opts("common", "/$defs/visual/properties/fade/enum"),
        )
        .none("stock")
        .adv(tune),
        text("texture")
            .hint("a texture by name; stock when left out")
            .adv(tune),
    ]);
    out
}

/// A list of visuals, under `key`.
pub(super) fn visuals() -> Field {
    list(
        "visuals",
        "visual",
        || {
            let mut f = vec![
                text("effect").hint("a stock visual by name, such as fireball"),
                select("when", whens("/$defs/visual/properties/when/enum")),
                select("on", opts(&["caster", "target", "ground"])).none("by when"),
                words("colors").hint("main, trim: two #rrggbb colors"),
                number("scale").min(0.0),
            ];
            f.extend(tuning_fields());
            f
        },
        |_| Some(obj(json!({"effect": "", "when": "impact"}))),
    )
}

/// An ability's text by specialization, said after its description: a box for each of the class's
/// specializations and one for anyone else. Only a class with specializations has it.
pub(super) fn spec_text(m: &Rc<Made>) -> Field {
    let specs = m.specializations.clone();
    let any = !specs.is_empty();
    group("specializations", move || {
        let mut f: Vec<Field> = specs.iter().map(|(id, name)| area(id).label(name)).collect();
        f.push(
            area("none")
                .label("anyone else")
                .hint("said to those with no specialization yet, or one not listed"),
        );
        f
    })
    .label("by specialization")
    .collapsed()
    .show(move |_| any)
}

/// An ability's fields.
pub(super) fn ability_fields(m: &Rc<Made>) -> Vec<Field> {
    let (animations, more_animations) = split(
        "ability",
        "/properties/animation/enum",
        &["attack", "bigAttack", "shoot", "cast", "castBig", "castChannel"],
    );
    let aimed = |a: &Obj| !matches!(word(a, "target").as_str(), "self" | "none");
    let kit = !m.creatures.is_empty();
    let channel = {
        let m = m.clone();
        group("channel", move || {
            let cost = m.clone();
            vec![
                number("duration").label("duration s").min(0.0),
                whole("ticks").min(1.0),
                check("hasted").default(true).adv(""),
                group("costPerTick", move || {
                    vec![
                        select("resource", cost.resources.clone()).none("pick one"),
                        number("amount").min(0.0),
                    ]
                })
                .label("cost per tick")
                .collapsed()
                .adv(""),
                inner_effect(&m, "effect").label("each tick").adv(""),
            ]
        })
        .collapsed()
        .adv("casting")
    };
    let cost = {
        let m = m.clone();
        let mut spends = (*m.resources).clone();
        spends.push(("health".to_string(), "Health".to_string()));
        let spends = Rc::new(spends);
        list(
            "cost",
            "cost",
            move || {
                let health = |c: &Obj| word(c, "resource") == "health";
                vec![
                    select("resource", spends.clone()).none("pick one"),
                    number("amount").min(0.0),
                    number("percent").label("or % of base").min(0.0),
                    number("floor")
                        .label("not below %")
                        .min(0.0)
                        .max(100.0)
                        .hint("the share of your most health it can't take you below")
                        .show(health),
                    check("all")
                        .label("spends all")
                        .hint("needs at least that much, and spends all you have")
                        .adv(""),
                    number("upTo")
                        .label("up to")
                        .min(0.0)
                        .hint("spends more if you have it, up to this much in all")
                        .adv(""),
                    number("perSecond").label("or per second").min(0.0).adv(""),
                    conditions(&m, "when", 2).label("only when").adv(""),
                ]
            },
            |_| Some(Obj::new()),
        )
    };
    let effects = {
        let m = m.clone();
        list(
            "effects",
            "effect",
            move || effect_fields(&m, false),
            |_| Some(obj(json!({"type": "damage", "affects": "target"}))),
        )
    };
    let sounds = {
        let m = m.clone();
        list(
            "sounds",
            "sound",
            move || {
                vec![
                    text("sound").hint("a sound by name"),
                    select("when", whens("/$defs/sound/properties/when/enum")),
                    select("on", opts(&["caster", "target", "ground"])).none("by when"),
                    number("volume").min(0.0),
                    number("pitch").min(0.0),
                    number("pitchVariation")
                        .label("pitch variation")
                        .min(0.0)
                        .hint("how far off it can land each time, as a share: 0.1 is up to 10% either way"),
                    number("delay").label("delay s").min(0.0),
                    check("loop").label("loops until the cast or channel ends"),
                    conditions(&m, "if", 2).label("only if").adv(""),
                ]
            },
            |_| Some(obj(json!({"sound": "", "when": "cast"}))),
        )
        .adv("look and sound")
    };
    let mut f =
        vec![
        text("name"),
        whole("level").min(1.0),
        area("description"),
        spec_text(m),
        text("icon").hint("an icon by name"),
        form::color_pair("iconColors")
            .label("icon colors")
            .hint("one or two colors to draw its icon and border in, two in a gradient"),
        select("school", schools()).none("none"),
        select("target", schema_opts("ability", "/properties/target/enum")).then(|a| {
            if matches!(word(a, "target").as_str(), "self" | "none") {
                a.remove("range");
            }
        }),
        number_or("range", json!("melee"), "or melee")
            .label("range ft")
            .min(0.0)
            .show(move |a| aimed(a) || a.contains_key("range")),
        number("castTime").label("cast s").min(0.0).hint("0 is instant"),
        number("cooldown").label("cooldown s").min(0.0),
        cost,
        effects,
        multi("schools", school_lists())
            .label("or schools")
            .adv("targeting"),
        number("minRange")
            .label("min range")
            .min(0.0)
            .show(aimed)
            .adv("targeting"),
        check("facing")
            .label("must face")
            .default(true)
            .show(|a| word(a, "target") == "enemy" || a.contains_key("facing"))
            .adv("targeting"),
        number("speed")
            .label("projectile ft/s")
            .min(0.0)
            .hint("leave it out for one that lands at once")
            .adv("targeting"),
        multi("creatureTypes", creature_types())
            .label("only on")
            .adv("targeting"),
        select(
            "aim",
            form::named(&[
                ("summoner", "its summoner"),
                ("hurt", "the most hurt"),
                ("creature", "a creature"),
                ("notTank", "a foe not its tank"),
                ("farthest", "the farthest foe"),
            ]),
        )
        .none("its target")
        .hint("a creature's ability: who it goes on, walking into range first; the first three are for allies, the last two foes")
        .show(move |a| kit && matches!(word(a, "target").as_str(), "ally" | "enemy"))
        .adv("targeting"),
        select("aimCreature", m.creatures.clone())
            .none("pick one")
            .label("aim at")
            .show(move |a| kit && word(a, "aim") == "creature")
            .adv("targeting"),
        conditions(m, "requires", 2).adv("targeting"),
        channel,
        check("castWhileMoving").label("cast moving").adv("casting"),
        check("uninterruptible").label("can't be interrupted").adv("casting"),
        check("whileCasting").label("use while casting").adv("casting"),
        check("keepsStealth").label("keeps stealth").adv("casting"),
        check("noCrit").label("never crits").adv("casting"),
        number("gcd")
            .label("GCD s")
            .min(0.0)
            .hint("1.5 by default, 0 is off it")
            .adv("casting"),
        check("gcdHasted")
            .label("GCD hasted")
            .default(true)
            .adv("casting"),
        whole("charges").min(1.0).adv("casting"),
        check("cooldownHasted").label("cooldown hasted").adv("casting"),
        check("whileControlled").label("while controlled").adv("casting"),
        text("cooldownGroup")
            .label("cooldown group")
            .hint("abilities in one group share a cooldown")
            .adv("casting"),
        select("replaces", m.abilities.clone())
            .none("nothing")
            .adv("casting"),
        check("byQuest")
            .label("taught by a quest")
            .hint("known only once a quest that teaches it is handed in, or from its level if no quest does")
            .adv("casting"),
        level_curve("levelCurve").adv("scaling"),
        select("animation", animations)
            .none("by its range and school")
            .more(more_animations)
            .adv("look and sound"),
    ];
    f.extend(feel_fields().into_iter().map(|x| x.adv("look and sound")));
    f.push(visuals().adv("look and sound"));
    f.push(sounds);
    f.push(words("tags").adv("notes"));
    f.push(area("notes").adv("notes"));
    f
}

const ONLY: &str = "only for";
const RULES: &str = "rules";

/// Where a status effect's `type` is one of these, and `on` one of `events`.
fn trigger_on(events: &'static [&'static str]) -> impl Fn(&Obj) -> bool + 'static {
    move |e| word(e, "type") == "trigger" && events.contains(&word(e, "on").as_str())
}

/// The fields of the abilities or statuses an override names that it leaves alone.
const OVERRIDES_LEAVE_OUT: [&str; 7] = [
    "name",
    "level",
    "description",
    "icon",
    "iconColors",
    "tags",
    "notes",
];

/// What a modify replaces in the abilities or statuses it changes: their own fields, every one
/// showing, and which of `removable` it takes away.
fn overrides(
    kind: &str,
    fields_of: impl Fn() -> Vec<Field> + 'static,
    removable: &'static [&'static str],
) -> Field {
    const GONE: &str = "takes away";
    group("overrides", move || {
        let mut f = vec![multi(GONE, opts(removable))];
        f.extend(
            fields_of()
                .into_iter()
                .filter(|f| !OVERRIDES_LEAVE_OUT.contains(&f.key.as_str()))
                .map(|f| f.always().or_none("unchanged")),
        );
        f
    })
    .label(&format!("replaces settings of those {kind}"))
    .collapsed()
    .group_read_write(
        |held| {
            let held = held.and_then(Value::as_object).cloned().unwrap_or_default();
            let gone: Vec<String> = held
                .iter()
                .filter(|(_, v)| v.is_null())
                .map(|(k, _)| k.clone())
                .collect();
            let mut out: Obj = held.into_iter().filter(|(_, v)| !v.is_null()).collect();
            if !gone.is_empty() {
                out.insert(GONE.into(), json!(gone));
            }
            out
        },
        |mut edited| {
            let gone = edited.remove(GONE);
            for k in gone.as_ref().and_then(Value::as_array).into_iter().flatten() {
                if let Some(k) = k.as_str() {
                    edited.insert(k.to_string(), Value::Null);
                }
            }
            Value::Object(edited)
        },
    )
}

fn stats() -> (Opts, Opts) {
    split(
        "common",
        "/$defs/anyStat/enum",
        &[
            "strength",
            "agility",
            "intellect",
            "stamina",
            "armor",
            "attackPower",
            "spellPower",
            "maxHealth",
            "critChance",
            "haste",
            "movementSpeed",
            "damageDone",
            "healingDone",
            "damageTaken",
        ],
    )
}

/// What a modify can change: the built-in values, and every param the abilities and statuses name.
fn changes() -> Opts {
    opts(&[
        "cost",
        "cooldown",
        "amount",
        "absorb",
        "lockout",
        "cone",
        "distance",
        "limit",
        "uses",
        "delay",
        "cooldownRate",
        "tickRate",
        "channelDuration",
        "channelTicks",
        "castTime",
        "charges",
        "range",
        "radius",
        "maxTargets",
        "duration",
        "damage",
        "healing",
        "critChance",
        "critDamage",
        "critHealing",
        "resourceGain",
        "byExtraSpent",
        "maxStacks",
        "mastery",
        "every",
        "others",
        "stacks",
    ])
}

fn status_effect_type(e: &Obj) -> String {
    word(e, "type")
}

/// A status's effect. A `nested` one holds no status effects of its own.
pub(super) fn status_effect_fields(m: &Rc<Made>, nested: bool) -> Vec<Field> {
    const SE: &str = "/properties/effects/items/properties";
    let se = |k: &str| schema_opts("status", &format!("{SE}/{k}/enum"));
    let (types, more_types) = split(
        "status",
        &format!("{SE}/type/enum"),
        &["stat", "periodic", "absorb", "control", "trigger", "modify"],
    );
    let (common_triggers, more_triggers) = split(
        "status",
        &format!("{SE}/on/enum"),
        &[
            "dealDamage",
            "takeDamage",
            "heal",
            "crit",
            "cast",
            "kill",
            "healthBelow",
            "statusGained",
            "statusEnds",
        ],
    );
    let (common_stats, more_stats) = stats();
    let t = status_effect_type;
    let has_list = |e: &Obj, k: &str| e.get(k).and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    let modify_change = move |e: &Obj| t(e) == "modify" && e.contains_key("change");
    let effects = |m: &Rc<Made>, key: &str| {
        let m = m.clone();
        group(key, move || effect_fields(&m, false))
    };
    let mut f = vec![select("type", types).more(more_types)];
    f.extend(feel_fields().into_iter().map(|x| x.show(is(&["swing"]))));
    f.extend([
        visuals().show(is(&["swing"])),
        text("profession")
            .hint("a profession's id")
            .show(is(&["knack", "revealGathering"])),
        number("skill").label("skill more").min(0.0).show(is(&["knack"])),
        number("speed")
            .label("share quicker")
            .min(0.0)
            .max(0.9)
            .show(is(&["knack"])),
        select("stat", common_stats)
            .none("pick one")
            .more(more_stats)
            .show(is(&["stat"])),
        select("resource", m.resources.clone())
            .none("pick one")
            .show(move |e| {
                (t(e) == "periodic" && word(e, "does") == "resource")
                    || (t(e) == "stat" && word(e, "stat").starts_with("resource"))
            }),
        select("does", opts(&["damage", "heal", "resource"])).show(is(&["periodic"])),
        number("every")
            .label("every s")
            .min(0.0)
            .show(is(&["periodic", "aura"])),
        amount_field(m, "amount").show(is(&["periodic", "absorb"])),
        select("school", schools()).none("any").show(is(&["periodic"])),
        select("control", se("control")).show(is(&["control"])),
        select("on", common_triggers)
            .more(more_triggers)
            .show(is(&["trigger"])),
        number("threshold").label("below %").min(0.0).show(trigger_on(&[
            "healthBelow",
            "allyHealthBelow",
            "wouldFallBelow",
        ])),
        select("change", changes())
            .none("adds effects")
            .show(is(&["modify"])),
        multi("abilities", m.abilities.clone()).show(is(&["modify"])),
        number("set").show(move |e| modify_change(e) || (t(e) == "stat" && e.contains_key("set"))),
        number("add").show(move |e| t(e) == "stat" || modify_change(e)),
        number("multiply").show(move |e| matches!(t(e).as_str(), "stat" | "size") || modify_change(e)),
        level_curve("multiplyByLevel")
            .label("multiply by level")
            .show(move |e| t(e) == "stat" || modify_change(e))
            .adv(HOW),
        {
            let m = m.clone();
            list(
                "addEffects",
                "effect",
                move || effect_fields(&m, false),
                |_| Some(obj(json!({"type": "damage", "affects": "target"}))),
            )
            .label("adds effects")
            .show(move |e| t(e) == "modify" && !e.contains_key("change") && !has_list(e, "statuses"))
        },
    ]);
    if !nested {
        let inner = m.clone();
        f.push(
            list(
                "statusEffects",
                "effect",
                move || status_effect_fields(&inner, true),
                |_| Some(obj(json!({"type": "stat"}))),
            )
            .label("adds status effects")
            .show(move |e| t(e) == "modify" && !e.contains_key("change") && has_list(e, "statuses")),
        );
    }
    f.extend([
        multi("controls", se("controls/items")).show(is(&["immune"])),
        number("radius")
            .label("radius ft")
            .min(0.0)
            .show(is(&["aura", "extraTargets"])),
        select("affects", opts(&["enemies", "allies"])).show(is(&["aura"])),
        select("status", m.statuses.clone())
            .none("none")
            .show(is(&["aura"])),
        select("on", opts(&["dealDamage", "heal", "crit"]))
            .label("keeps")
            .show(is(&["store"])),
        number("share").show(move |e| {
            matches!(t(e).as_str(), "store" | "extraTargets" | "smooth")
                || (matches!(t(e).as_str(), "stat" | "modify") && e.contains_key("fromStat"))
        }),
        select("into", m.units.clone())
            .label("looks like")
            .none("pick one")
            .show(is(&["transform"])),
        words("allows").show(is(&["gear"])),
        number("seconds").min(0.0).show(is(&[
            "stealthLinger",
            "stealthProtected",
            "redirectThreat",
            "smooth",
        ])),
        defaulted(select("to", opts(&["caster"])).none("target"), "target").show(is(&["redirectThreat"])),
        number("afterSeconds")
            .label("after s")
            .min(0.0)
            .show(is(&["untargetable"])),
        number("onlyBelow")
            .label("only under health %")
            .min(0.0)
            .show(is(&["untargetable"])),
        effects(m, "effect").show(is(&["trigger"])),
        effects(m, "effect").collapsed().show(is(&["aura"])),
        multi("abilities", m.abilities.clone())
            .show(is(&["trigger", "stat", "store", "extraTargets"]))
            .adv(ONLY),
        text("tag")
            .label("or tag")
            .show(is(&["modify", "trigger", "stat"]))
            .adv(ONLY),
        multi("statuses", m.statuses.clone())
            .show(is(&["modify", "trigger", "stat"]))
            .adv(ONLY),
        select("school", schools())
            .none("any")
            .show(is(&["stat", "trigger", "modify"]))
            .adv(ONLY),
        multi("schools", school_lists())
            .show(is(&["absorb", "trigger", "stat", "immune", "periodic", "modify"]))
            .adv(ONLY),
        select("hit", se("hit"))
            .none("any")
            .show(is(&["trigger", "stat", "modify", "extraTargets"]))
            .adv(ONLY),
        text("category")
            .hint("a word like bleed or disease")
            .show(is(&["stat", "trigger", "periodic"]))
            .adv(ONLY),
        words("categories")
            .label("or categories")
            .show(is(&["stat", "trigger"]))
            .adv(ONLY),
        whole("atTargets")
            .label("at targets hit")
            .min(2.0)
            .show(is(&["trigger", "modify"]))
            .adv(ONLY),
        whole("atStacks")
            .label("at stacks")
            .min(1.0)
            .show(trigger_on(&["statusGained", "statusConsumed"]))
            .adv(ONLY),
        check("atMax")
            .label("at max stacks")
            .show(trigger_on(&["statusGained"]))
            .adv(ONLY),
        check("full")
            .label("whole channel")
            .show(trigger_on(&["channelEnd"]))
            .adv(ONLY),
        text("pickup").show(trigger_on(&["pickup", "overheal"])).adv(ONLY),
        select("resource", m.resources.clone())
            .none("any")
            .show(move |e| trigger_on(&["spend"])(e) || (t(e) == "modify" && word(e, "change") == "cost"))
            .adv(ONLY),
        check("casterOnly")
            .label("only with its caster")
            .show(is(&["trigger", "stat"]))
            .adv(ONLY),
        select("source", opts(&["summons", "both"]))
            .none("the holder")
            .show(is(&["trigger", "stat"]))
            .adv(ONLY),
        multi("units", m.units.clone())
            .show(|e| matches!(word(e, "source").as_str(), "summons" | "both"))
            .adv(ONLY),
        select("of", opts(&["caster"]))
            .label("watches")
            .none("the holder")
            .show(is(&["trigger"]))
            .adv(ONLY),
        check("notOnHolder")
            .label("not on the holder")
            .show(is(&["trigger"]))
            .adv(ONLY),
        select(
            "otherIs",
            crate::form::named(&[("caster", "the caster"), ("notCaster", "anyone but the caster")]),
        )
        .label("only with")
        .none("anyone")
        .show(is(&["trigger"]))
        .adv(ONLY),
        conditions(m, "when", 2).adv(WHEN_IT),
        number("chance")
            .min(0.0)
            .hint("0 to 1, 1 by default")
            .show(is(&["trigger", "modify", "periodic"]))
            .adv(WHEN_IT),
        check("pseudoRandom")
            .label("pseudo-random: grows each miss")
            .show(move |e| matches!(t(e).as_str(), "trigger" | "periodic") && e.contains_key("chance"))
            .adv(WHEN_IT),
        number("chancePerSpent")
            .label("chance per point")
            .min(0.0)
            .show(is(&["trigger"]))
            .adv(WHEN_IT),
        number("cooldown")
            .label("cooldown s")
            .min(0.0)
            .show(is(&["trigger"]))
            .adv(WHEN_IT),
        number("every")
            .label("every nth")
            .min(1.0)
            .hint("fires only on every this-many-th time, or for spend every this many points")
            .show(is(&["trigger"]))
            .adv(WHEN_IT),
        select("resetOn", se("on"))
            .label("starts over on")
            .none("never")
            .show(move |e| t(e) == "trigger" && e.contains_key("every"))
            .adv(WHEN_IT),
        check("resets")
            .label("takes the stacks off")
            .show(move |e| t(e) == "trigger" && (e.contains_key("atMax") || e.contains_key("atStacks")))
            .adv(WHEN_IT),
        spends_stack(m)
            .label("takes a stack each time")
            .show(is(&["trigger", "extraTargets"]))
            .adv(WHEN_IT),
        {
            let mut from = enum_of("common", "/$defs/anyStat/enum");
            from.push("primary".into());
            let from = form::owned(from.into_iter().map(|w| (w.clone(), w)).collect());
            select("fromStat", from)
                .label("from stat")
                .none("none")
                .show(move |e| matches!(t(e).as_str(), "stat" | "trigger") || modify_change(e))
                .adv(HOW)
        },
        check("ofCaster")
            .label("of whoever applied it")
            .show(move |e| t(e) == "stat" && e.contains_key("fromStat"))
            .adv(HOW),
        number("mastery")
            .label("per point of mastery")
            .hint("percent more for each point of mastery percentage; on a trigger, percent more chance")
            .show(move |e| matches!(t(e).as_str(), "stat" | "trigger") || modify_change(e))
            .adv(HOW),
        by_missing_health()
            .show(move |e| matches!(t(e).as_str(), "stat" | "modify"))
            .adv(HOW),
        per_count(m)
            .show(is(&["stat", "trigger", "modify", "periodic"]))
            .adv(HOW),
        number("addPerSpent")
            .label("add per point spent")
            .show(is(&["stat"]))
            .adv(HOW),
        number("multiplyPerSpent")
            .label("multiply per point spent")
            .show(is(&["stat"]))
            .adv(HOW),
        number("perTargetHit")
            .label("more per target hit")
            .show(modify_change)
            .adv(HOW),
        number("maxTotal")
            .label("at most")
            .min(0.0)
            .show(modify_change)
            .adv(HOW),
        amount_field(m, "addAmount")
            .label("adds an amount")
            .show(is(&["modify"]))
            .adv(HOW),
        whole("softCap")
            .label("soft cap")
            .min(1.0)
            .show(is(&["periodic", "extraTargets"]))
            .adv(HOW),
        number("drain")
            .hint("heals the caster by this share of what it does")
            .show(is(&["periodic"]))
            .adv(HOW),
        check("spendsStored")
            .label("spends what's stored")
            .show(is(&["periodic"]))
            .adv(HOW),
        whole("max")
            .label("at most")
            .min(1.0)
            .show(is(&["aura", "extraTargets", "periodic"]))
            .adv(HOW),
        select("affects", opts(&["enemies", "allies"]))
            .none("the holder")
            .show(is(&["periodic"]))
            .adv(OTHER),
        number("radius")
            .label("radius ft")
            .min(0.0)
            .show(is(&["periodic"]))
            .adv(OTHER),
        select("becomes", m.abilities.clone())
            .none("none")
            .show(move |e| t(e) == "modify" && has_list(e, "abilities"))
            .adv(RULES),
        multi("ignores", opts(&["cooldown", "requires"]))
            .show(move |e| t(e) == "modify" && has_list(e, "abilities"))
            .adv(RULES),
        words("addTags")
            .label("adds tags")
            .show(move |e| t(e) == "modify" && !e.contains_key("change"))
            .adv(RULES),
        check("alwaysCrit")
            .label("always crits")
            .show(is(&["modify"]))
            .adv(RULES),
        check("scalesWithCrit")
            .label("more with crit chance")
            .show(is(&["modify"]))
            .adv(RULES),
        number_or("spentAs", json!("max"), "or the most")
            .label("counts as spending")
            .show(is(&["modify"]))
            .adv(RULES),
        number("spendsUpTo")
            .label("can spend more")
            .min(0.0)
            .show(is(&["modify"]))
            .adv(RULES),
        number("byExtraSpent")
            .label("times as much for spending it")
            .min(0.0)
            .show(is(&["modify"]))
            .adv(RULES),
        {
            let m = m.clone();
            overrides(
                "abilities",
                move || ability_fields(&m),
                &[
                    "castTime",
                    "cooldown",
                    "charges",
                    "cost",
                    "requires",
                    "range",
                    "minRange",
                    "channel",
                    "speed",
                    "creatureTypes",
                ],
            )
            .show(move |e| t(e) == "modify" && !has_list(e, "statuses"))
            .adv(RULES)
        },
        {
            let m = m.clone();
            overrides(
                "statuses",
                move || status_fields(&m),
                &[
                    "duration",
                    "maxStacks",
                    "dispel",
                    "breaksOn",
                    "keptBy",
                    "consumedBy",
                    "limit",
                    "group",
                    "leash",
                    "pose",
                    "aura",
                ],
            )
            .show(move |e| t(e) == "modify" && has_list(e, "statuses"))
            .adv(RULES)
        },
        check("all").label("all damage").show(is(&["immune"])).adv(OTHER),
        check("harmful")
            .label("harmful statuses")
            .show(is(&["immune"]))
            .adv(OTHER),
        select("from", opts(&["holder", "casterOnHolder"]))
            .none("caster")
            .show(is(&["store"]))
            .adv(OTHER),
        text("param")
            .label("named")
            .hint("a name other things can change this number by")
            .show(is(&["stat", "periodic", "absorb", "trigger", "aura"]))
            .adv(OTHER),
    ]);
    f
}

/// A status's fields.
pub(super) fn status_fields(m: &Rc<Made>) -> Vec<Field> {
    let effects = {
        let m = m.clone();
        list(
            "effects",
            "effect",
            move || status_effect_fields(&m, false),
            |_| Some(obj(json!({"type": "stat"}))),
        )
    };
    let kept_by = {
        let m = m.clone();
        group("keptBy", move || {
            vec![
                multi("abilities", m.abilities.clone()),
                words("tags").label("or tags"),
            ]
        })
        .label("kept by")
        .show(|s| {
            s.get("breaksOn")
                .and_then(Value::as_array)
                .is_some_and(|b| b.contains(&json!("action")))
        })
        .adv(RULES)
    };
    let consumed_by = {
        let m = m.clone();
        group("consumedBy", move || {
            vec![
                multi("abilities", m.abilities.clone()),
                text("tag").label("or tag"),
                whole("uses")
                    .min(1.0)
                    .hint("how many uses it lasts, 1 by default"),
                whole("stacks")
                    .min(1.0)
                    .hint("takes this many stacks each use, instead of ending"),
            ]
        })
        .label("used up by")
        .collapsed()
        .adv(RULES)
    };
    let aura = group("aura", || {
        let mut f = vec![
            text("effect").hint("a stock visual by name"),
            words("colors").hint("main, trim: two #rrggbb colors"),
            number("scale").min(0.0),
        ];
        f.extend(tuning_fields().into_iter().map(|x| {
            if x.key == "duration" {
                number_or("duration", json!("status"), "or as long as the status")
                    .label("for seconds")
                    .adv("tuning")
            } else {
                x
            }
        }));
        f
    })
    .collapsed()
    .adv("look");
    vec![
        text("name"),
        area("description"),
        text("icon").hint("an icon by name"),
        form::color_pair("iconColors")
            .label("icon colors")
            .hint("one or two colors to draw its icon and border in, two in a gradient"),
        form::color_pair("frameBar")
            .label("frame bar")
            .hint("one or two colors for a bar along the top of your own frame while you hold it"),
        select("kind", opts(&["buff", "debuff", "hidden"])),
        number("duration")
            .label("duration s")
            .min(0.0)
            .hint("leave it out for one that lasts until removed"),
        select("stacking", opts(&["refresh", "stack"])).none("replace"),
        whole("maxStacks")
            .label("max stacks")
            .min(1.0)
            .show(|s| word(s, "stacking") == "stack"),
        effects,
        select("dispel", schema_opts("status", "/properties/dispel/enum"))
            .none("can't be")
            .adv(RULES),
        multi("breaksOn", opts(&["move", "damage", "action"]))
            .label("breaks on")
            .adv(RULES),
        kept_by,
        consumed_by,
        whole("limit").label("how many can hold it").min(1.0).adv(RULES),
        text("group")
            .hint("only one status of a group at a time; a new one replaces the old")
            .adv(RULES),
        number("leash").label("ends past ft").min(0.0).adv(RULES),
        check("noCrit")
            .label("never crits")
            .hint("its periodic damage and heals")
            .adv(RULES),
        check("keptThroughDeath")
            .label("kept through death")
            .hint("stays on when its holder dies, as a flask does")
            .adv(RULES),
        select("pose", opts(&["sit"])).none("none").adv("look"),
        aura,
        words("tags").adv("notes"),
        area("notes").adv("notes"),
    ]
}

/// A status a new one in `statuses` can take, its id free among them.
pub(super) fn new_status(statuses: &[Obj]) -> Obj {
    let taken: Vec<&str> = statuses.iter().filter_map(|s| s.get("id")?.as_str()).collect();
    let id = (1..)
        .map(|n| format!("status-{n}"))
        .find(|id| !taken.contains(&id.as_str()))
        .expect("a free id");
    obj(json!({"id": id, "name": "", "kind": "buff", "effects": []}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(m: &Rc<Made>) -> Vec<String> {
        effect_fields(m, false).into_iter().map(|f| f.key).collect()
    }

    #[test]
    fn every_effect_area_field_has_a_control_shown_on_an_effect_area() {
        let schema: Value =
            serde_json::from_str(include_str!("../../../../../schema/common.schema.json")).unwrap();
        let props = schema["$defs"]["effect"]["properties"].as_object().unwrap();
        let area = json!({"type": "effectArea", "affects": "enemies", "grows": [1, 2], "path": [[1, 0]],
            "form": "tube"});
        let area = area.as_object().unwrap();
        let shown: Vec<String> = effect_fields(&Made::of(&Obj::new()), false)
            .into_iter()
            .filter(|f| f.shows(area))
            .map(|f| f.key)
            .collect();
        for (key, p) in props {
            let about = p["description"].as_str().unwrap_or_default();
            if about.starts_with("effectArea:") {
                assert!(shown.contains(key), "{key} has no control");
            }
        }
    }

    #[test]
    fn an_areas_pairs_and_path_read_and_write_as_the_file_keeps_them() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;
        let fields = || vec![number_pair("grows", "at first", "at the end"), area_path()];
        let start = json!({"grows": [0.5, 2], "path": [[10, 0]]})
            .as_object()
            .unwrap()
            .clone();
        let mut h = Harness::builder()
            .with_size(egui::vec2(800.0, 800.0))
            .build_ui_state(
                |ui, value: &mut Obj| {
                    crate::theme::install(ui.ctx());
                    form::draw(ui, egui::Id::unique("area"), &fields(), value);
                },
                start,
            );
        h.run();
        h.get_by_label("Grows").click();
        h.run();
        h.get_by_label("At the end").click();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.get_by_label("At the end").type_text("3");
        h.run();
        h.key_press(egui::Key::Tab);
        h.run();
        assert_eq!(h.state()["grows"], json!([0.5, 3]));
        h.get_by_label("Add point").click();
        h.run();
        assert_eq!(h.state()["path"], json!([[10, 0], [10, 0]]));
    }

    #[test]
    fn a_status_condition_says_whose_status_counts_and_keeps_it() {
        let c = json!({"kind": "status", "status": "called", "on": "self", "from": "anyone"});
        let c = c.as_object().unwrap().clone();
        let shown: Vec<String> = simple_condition_fields(&Made::of(&Obj::new()), false)
            .into_iter()
            .filter(|f| f.shows(&c))
            .map(|f| f.key)
            .collect();
        assert!(shown.contains(&"from".to_string()), "from has no control");
        assert_eq!(
            write_condition(c),
            json!({"status": "called", "on": "self", "from": "anyone"})
        );
    }

    #[test]
    fn only_a_creatures_ally_ability_says_who_it_aims_at() {
        let shown = |m: &Rc<Made>, a: serde_json::Value| -> Vec<String> {
            let a = a.as_object().unwrap().clone();
            ability_fields(m)
                .into_iter()
                .filter(|f| f.shows(&a))
                .map(|f| f.key)
                .collect()
        };
        let creatures = form::owned(vec![("imp".into(), "Imp".into())]);
        let kit = Made::of_kit(&Obj::new(), creatures);
        let aim = |s: &Vec<String>, key: &str| s.contains(&key.to_string());
        let ally = shown(&kit, json!({"target": "ally"}));
        assert!(aim(&ally, "aim") && !aim(&ally, "aimCreature"));
        assert!(aim(
            &shown(&kit, json!({"target": "ally", "aim": "creature"})),
            "aimCreature"
        ));
        assert!(
            aim(&shown(&kit, json!({"target": "enemy"})), "aim"),
            "an enemy ability doesn't aim"
        );
        let class = shown(&Made::of(&Obj::new()), json!({"target": "ally"}));
        assert!(!aim(&class, "aim"), "a class's ability aims");
    }

    #[test]
    fn only_a_creatures_summon_can_bring_a_creature() {
        let creatures = form::owned(vec![("imp".into(), "Imp".into())]);
        let kit = keys(&Made::of_kit(&Obj::new(), creatures));
        assert!(kit.contains(&"creature".to_string()));
        assert!(kit.contains(&"skipRewards".to_string()));
        assert!(kit.contains(&"again".to_string()));
        assert!(kit.contains(&"at".to_string()));
        let class = keys(&Made::of(&Obj::new()));
        assert!(
            !class.contains(&"creature".to_string()),
            "a class's summon offers creatures"
        );
    }
}
