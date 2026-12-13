//! The fields of abilities, their effects and the conditions they hang on, as the Records screen's
//! forms show them, by the formats in `schema/`. Lists of options come from the schema where it
//! has them. Fields that pick a status, an ability, a unit or a resource take their options from
//! what holds them: a class, or an item.

use std::rc::Rc;
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::form::{
    self, Field, Obj, Opts, amount, area, check, group, list, multi, number, number_or, opts, select, text,
    whole, words,
};

/// What a class or an item holds that its parts name, as options.
#[derive(Default)]
pub(super) struct Made {
    pub abilities: Opts,
    pub statuses: Opts,
    pub units: Opts,
    pub specializations: Opts,
    pub resources: Opts,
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
            specializations: listed(holder, "specializations", "id"),
            resources: listed(holder, "resources", "key"),
        })
    }
}

/// A schema file, read once.
fn schema(file: &str) -> &'static Value {
    static COMMON: OnceLock<Value> = OnceLock::new();
    static ABILITY: OnceLock<Value> = OnceLock::new();
    static STATUS: OnceLock<Value> = OnceLock::new();
    static CLASS: OnceLock<Value> = OnceLock::new();
    let (cell, text) = match file {
        "ability" => (
            &ABILITY,
            include_str!("../../../../../schema/ability.schema.json"),
        ),
        "status" => (&STATUS, include_str!("../../../../../schema/status.schema.json")),
        "class" => (&CLASS, include_str!("../../../../../schema/class.schema.json")),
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
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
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
        _ => return None,
    })
}

const PLAIN_KINDS: [&str; 16] = [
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
            for k in ["stacks", "endsWithin"] {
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
        whole("stacks")
            .label("at stacks")
            .min(1.0)
            .show(kind_is(&["status"])),
        number("endsWithin")
            .label("ending within s")
            .min(0.0)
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

fn spread(e: &Obj) -> bool {
    matches!(word(e, "affects").as_str(), "enemies" | "allies")
}

const WHO: &str = "who it lands on";
const WHEN_IT: &str = "when it happens";
const HOW: &str = "how much";
const OTHER: &str = "other";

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
            .show(is(&["status", "taunt"])),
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
        select("to", opts(&["self", "target", "ground"]))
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
        whole("count").label("how many").min(1.0).show(is(&["dispel"])),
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
    f.extend([
        select("unit", m.units.clone())
            .none("pick one")
            .show(is(&["summon"])),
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
                opts(&["target", "ground", "holders", "random", "summon"]),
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
    let channel = {
        let m = m.clone();
        group("channel", move || {
            let cost = m.clone();
            vec![
                number("duration").label("duration s").min(0.0),
                whole("ticks").min(1.0),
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
        list(
            "cost",
            "cost",
            move || {
                vec![
                    select("resource", m.resources.clone()).none("pick one"),
                    number("amount").min(0.0),
                    number("percent").label("or % of base").min(0.0),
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
        multi("schools", school_lists()).label("or schools").adv("targeting"),
        number("minRange").label("min range").min(0.0).show(aimed).adv("targeting"),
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
        multi("creatureTypes", creature_types()).label("only on").adv("targeting"),
        conditions(m, "requires", 2).adv("targeting"),
        channel,
        check("castWhileMoving").label("cast moving").adv("casting"),
        check("whileCasting").label("use while casting").adv("casting"),
        check("keepsStealth").label("keeps stealth").adv("casting"),
        check("noCrit").label("never crits").adv("casting"),
        number("gcd").label("GCD s").min(0.0).hint("1.5 by default, 0 is off it").adv("casting"),
        check("gcdHasted").label("GCD hasted").default(true).adv("casting"),
        whole("charges").min(1.0).adv("casting"),
        check("cooldownHasted").label("cooldown hasted").adv("casting"),
        text("cooldownGroup")
            .label("cooldown group")
            .hint("abilities in one group share a cooldown")
            .adv("casting"),
        select("replaces", m.abilities.clone()).none("nothing").adv("casting"),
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
