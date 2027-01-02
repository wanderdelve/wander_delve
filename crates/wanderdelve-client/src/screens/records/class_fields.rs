//! The fields of a class's own record and its parts, its abilities, statuses, units,
//! specializations, resources and talents, as the Classes tab's forms show them, by
//! `schema/class.schema.json`.

use std::rc::Rc;

use serde_json::{Value, json};
use wanderdelve_render::characters::look;

use super::fields::{
    Made, ability_fields, conditions, enum_of, level_curve, schema_opts, spec_text, status_fields,
};
use crate::form::{
    self, Field, Obj, area, check, color, group, list, multi, number, number_or, opts, select, text, whole,
    words,
};

fn obj(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

fn word(v: &Obj, key: &str) -> String {
    wanderdelve_edit::json::text(v, key).to_string()
}

/// A pick from a look's list, left out for its body's.
fn pick(key: &str, options: &[&str]) -> Field {
    select(key, opts(options)).none("its body's")
}

/// A 0 to 1 dial.
fn dial(key: &str, hint: &str, heading: &str) -> Field {
    number(key).min(0.0).max(1.0).hint(hint).adv(heading)
}

fn armor_fields() -> Vec<Field> {
    look::ARMOR_SLOTS
        .iter()
        .map(|slot| {
            group(slot, || {
                vec![
                    select("type", opts(&look::ARMOR_TYPES)).none("none"),
                    select("style", opts(&look::ARMOR_STYLES)).none("fine"),
                    words("colors").hint("main, trim: two #rrggbb colors"),
                ]
            })
            .collapsed()
        })
        .collect()
}

fn gear_fields(heading: Option<&str>) -> Vec<Field> {
    let at = |f: Field| match heading {
        Some(h) => f.adv(h),
        None => f,
    };
    vec![
        at(pick("weapon", &look::WEAPONS)),
        at(pick("offhand", &look::OFFHANDS)),
        at(pick("weaponStyle", &look::WEAPON_STYLES).label("weapon style")),
        at(pick("offhandStyle", &look::WEAPON_STYLES).label("off-hand style")),
        at(group("armor", armor_fields).collapsed()),
    ]
}

fn look_colors() -> Field {
    group("colors", || {
        [
            "skin",
            "hair",
            "eyes",
            "otherEye",
            "primary",
            "secondary",
            "metal",
            "steel",
            "wood",
            "paint",
            "horn",
            "leaf",
        ]
        .into_iter()
        .map(color)
        .collect()
    })
    .collapsed()
}

/// A character recipe's settings, for a unit's look. A setting left out comes from its body.
pub(in crate::screens) fn look_fields() -> Vec<Field> {
    const SIZE: &str = "size and build";
    const SHAPE: &str = "shape";
    const FACE: &str = "face and hair";
    const GEAR: &str = "gear";
    let humanoid = |l: &Obj| matches!(word(l, "body").as_str(), "" | "humanoid");
    let mut f = vec![
        text("body").hint("humanoid when left out, or a creature body by name"),
        select("lean", opts(&["feminine", "masculine"])).none("by chance"),
        number("height")
            .label("height ft")
            .min(0.0)
            .hint("to the top of the head")
            .show(humanoid),
        number("scale")
            .min(0.5)
            .max(4.0)
            .hint("a creature's size against its body's, 0.5 to 4; past 2 for a boss, such as a critter's")
            .show(move |l| !humanoid(l)),
        text("coloration")
            .hint("one of its body's colorations, by name")
            .show(move |l| !humanoid(l)),
        look_colors(),
    ];
    for (key, hint) in [
        ("build", "0 slight to 1 heavy"),
        ("limbs", "0 thin to 1 thick"),
        ("shoulders", "0 narrow to 1 broad"),
        ("waist", "0 narrow to 1 broad"),
        ("hips", "0 narrow to 1 broad"),
        ("arms", "0 short to 1 long"),
        ("legs", "0 short to 1 long"),
        ("head", "0 small to 1 large"),
        ("rear", "0 flat to 1 full"),
        ("feet", "0 small to 1 large"),
    ] {
        f.push(dial(key, hint, SIZE));
    }
    for (key, hint) in [
        ("jaw", "0 narrow to 1 broad"),
        ("faceLength", "0 squat to 1 long"),
        ("chin", "0 round to 1 pointed"),
        ("eyeSize", "0 small to 1 large"),
    ] {
        f.push(dial(key, hint, FACE));
    }
    f.extend([
        pick("bodyType", &look::BODY_TYPES).label("body type").adv(SIZE),
        pick("hair", &look::HAIR).adv(FACE),
        pick("beard", &look::BEARD).adv(FACE),
        pick("expression", &look::EXPRESSIONS)
            .label("resting expression")
            .adv(FACE),
        pick("lips", &look::LIPS).adv(FACE),
        pick("ears", &look::EARS).adv(FACE),
        pick("nose", &look::NOSE).adv(FACE),
        pick("tusks", &look::TUSKS).adv(FACE),
        multi("face", opts(&look::FACE)).adv(FACE),
        multi("jewelry", opts(&look::JEWELRY)).adv(FACE),
        pick("flesh", &look::FLESH).adv(SHAPE),
        pick("muzzle", &look::MUZZLE).adv(SHAPE),
        pick("horns", &look::HORNS).adv(SHAPE),
        dial("hornThickness", "0 slender to 1 heavy", SHAPE),
        dial("snout", "a dragon head's snout, 0 short to 1 long", SHAPE),
        dial("brow", "a dragon head's brows, 0 fine to 1 heavy", SHAPE),
        pick("crest", &look::CREST).adv(SHAPE),
        pick("tail", &look::TAIL).adv(SHAPE),
        pick("wings", &look::WINGS).adv(SHAPE),
        pick("hands", &look::HANDS).adv(SHAPE),
        pick("lowerArms", &look::LOWER_ARMS)
            .label("lower arms")
            .adv(SHAPE),
        pick("lower", &look::LOWER).label("below the waist").adv(SHAPE),
        pick("gait", &look::GAIT).adv(SHAPE),
        pick("unarmed", &look::UNARMED).adv(SHAPE),
    ]);
    f.extend(gear_fields(Some(GEAR)));
    f.push(check("sheathed").label("weapons put away").adv(GEAR));
    f.push(
        list(
            "loadouts",
            "outfit",
            || {
                let mut f = gear_fields(None);
                f.push(look_colors());
                f.push(
                    number("weight")
                        .min(0.0)
                        .hint("how often it's picked, 1 by default"),
                );
                f
            },
            |_| Some(Obj::new()),
        )
        .label("outfits to pick from")
        .adv(GEAR),
    );
    f
}

/// A summoned unit's fields, past its id.
pub(super) fn unit_fields(m: &Rc<Made>) -> Vec<Field> {
    vec![
        text("name"),
        group("power", || {
            ["attackPower", "spellPower", "health", "armor"]
                .into_iter()
                .map(|k| number(k).min(0.0).hint("a share of its summoner's"))
                .collect()
        }),
        multi("abilities", m.abilities.clone()),
        multi("autocast", m.abilities.clone()),
        number("areaDamageTaken")
            .label("area damage taken")
            .min(0.0)
            .max(1.0)
            .hint("a share: a tenth for one that obeys when left out")
            .adv(""),
        check("spirit").label("a spirit: can't die, and mobs never fight it"),
        area("description").adv(""),
        select("creatureType", schema_opts("common", "/$defs/creatureType/enum"))
            .label("creature type")
            .none("none")
            .adv(""),
        group("look", look_fields).collapsed().adv(""),
        number("speed").label("speed ft/s").min(0.0).adv(""),
        number("reach").label("reach ft").min(0.0).adv(""),
        group("attack", || {
            vec![
                number("speed").label("every s").min(0.0),
                number_or("range", json!("melee"), "or melee")
                    .label("range ft")
                    .min(0.0),
                select("school", schema_opts("common", "/$defs/school/enum")).none("physical"),
            ]
        })
        .collapsed()
        .adv(""),
        words("tags").adv(""),
        area("notes").adv(""),
    ]
}

/// A specialization's fields, past its id.
pub(super) fn spec_fields(m: &Rc<Made>) -> Vec<Field> {
    let offhands: Vec<&str> = look::OFFHANDS.iter().copied().filter(|o| *o != "none").collect();
    vec![
        text("name"),
        text("description"),
        select("role", opts(&["damage", "tank", "healer"]))
            .none("none")
            .hint("the job it's built for in a group"),
        select("status", m.statuses.clone()).none("none").adv(""),
        select("primaryStat", opts(&["strength", "agility", "intellect"]))
            .label("primary stat")
            .none("the class's first")
            .hint("what gear's primary stat becomes for it"),
        multi("abilities", m.abilities.clone()),
        multi("offhands", opts(&offhands))
            .label("off hands")
            .hint("what it can hold in its off hand; none picked, the class's off hands")
            .adv(""),
        whole("offhandsLevel")
            .label("off hands from level")
            .min(1.0)
            .show(|s| {
                s.get("offhands")
                    .and_then(Value::as_array)
                    .is_some_and(|o| !o.is_empty())
            })
            .adv(""),
        level_curve("levelCurve").adv(""),
        level_curve("healCurve").label("heal level curve").adv(""),
        group("mastery", {
            let statuses = m.statuses.clone();
            move || {
                vec![
                    text("name"),
                    area("description"),
                    select("status", statuses.clone()).none("pick one"),
                ]
            }
        })
        .label("its own mastery")
        .collapsed()
        .adv(""),
    ]
}

/// A resource's fields, past its key.
pub(super) fn resource_fields(m: &Rc<Made>) -> Vec<Field> {
    let points = |r: &Obj| word(r, "kind") == "points";
    let specs = m.specializations.clone();
    let any = !specs.is_empty();
    vec![
        text("name"),
        select(
            "kind",
            schema_opts("common", "/$defs/resource/properties/kind/enum"),
        ),
        color("color"),
        whole("max").min(1.0).show(points),
        number("regen").label("regen /s").min(0.0).show(points),
        number("hasteFactor")
            .label("haste speeds regen")
            .min(0.0)
            .max(1.0)
            .hint("0 for not at all, 1 for fully; left out, fully for energy and not at all for others")
            .show(|r| word(r, "kind") != "rage"),
        number("decay").label("decay /s").min(0.0).show(points),
        check("restsUp").label("keeps what's above its rest").show(points),
        multi("specializations", specs)
            .hint("only those who chose one of these have it; none picked, everyone does")
            .show(move |_| any),
    ]
}

/// A talent at `level`'s fields, past its id.
pub(super) fn talent_fields(m: &Rc<Made>, level: i64) -> Vec<Field> {
    let above = (level - 5).to_string();
    let above: Vec<(String, String)> = m
        .talents
        .get(&above)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let id = t.get("id")?.as_str()?.to_string();
            let name = t
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .unwrap_or(&id)
                .to_string();
            Some((id, name))
        })
        .collect();
    let made = m.clone();
    vec![
        text("name"),
        text("description"),
        spec_text(m),
        select("requires", form::owned(above)).none("nothing"),
        list(
            "grants",
            "grant",
            move || {
                vec![
                    select("status", made.statuses.clone()).none("none"),
                    select("ability", made.abilities.clone()).none("none"),
                    select("removes", made.abilities.clone())
                        .label("takes away")
                        .none("none"),
                    select("spec", made.specializations.clone())
                        .label("only for")
                        .none("every specialization"),
                ]
            },
            |_| Some(Obj::new()),
        ),
    ]
}

/// The fields of the parts in `list`, past their id or key.
pub(super) fn part_fields(list: &str, m: &Rc<Made>) -> Vec<Field> {
    match list {
        "abilities" => ability_fields(m),
        "statuses" => status_fields(m),
        "units" => unit_fields(m),
        "specializations" => spec_fields(m),
        _ => resource_fields(m),
    }
}

fn overlay_fields(m: &Rc<Made>) -> Vec<Field> {
    let rotate = form::named(&[
        ("90", "90° clockwise"),
        ("180", "180°"),
        ("270", "270° clockwise"),
    ]);
    let specs = m.specializations.clone();
    let any = !specs.is_empty();
    vec![
        conditions(m, "requires", 2).label("shows while"),
        select("art", schema_opts("class", "/$defs/overlay/properties/art/enum")),
        select(
            "slot",
            schema_opts("class", "/$defs/overlay/properties/slot/enum"),
        )
        .hint("one shows to a slot, the first listed winning"),
        check("mirror").label("mirrored"),
        select("rotate", rotate)
            .label("turned")
            .none("not turned")
            .read_write(
                |v| v.as_i64().filter(|n| *n != 0).map(|n| n.to_string()),
                |s| json!(s.parse::<i64>().unwrap_or(0)),
            ),
        form::color_pair("colors").hint("one or two, two a gradient from its outer end to its inner"),
        select("ability", m.abilities.clone())
            .none("none")
            .hint("glows on the bar while it shows"),
        select("spec", specs)
            .label("specialization")
            .none("every one")
            .show(move |_| any),
    ]
}

/// A class's own fields, those that aren't its parts or talents.
pub(super) fn class_fields(m: &Rc<Made>) -> Vec<Field> {
    let weapons: Vec<&str> = look::WEAPONS
        .iter()
        .copied()
        .filter(|w| !matches!(*w, "none" | "thrown"))
        .collect();
    let offhands: Vec<&str> = look::OFFHANDS.iter().copied().filter(|o| *o != "none").collect();
    let made = m.clone();
    let statuses = m.statuses.clone();
    let passives = m.statuses.clone();
    let primaries: Vec<String> = enum_of("class", "/properties/primaryStats/items/enum");
    let primaries: Vec<&str> = primaries.iter().map(String::as_str).collect();
    vec![
        text("name"),
        area("description"),
        group("colors", || vec![color("major"), color("minor")]),
        multi("primaryStats", opts(&primaries))
            .label("primary stats")
            .hint("gear rolled for the class uses the first"),
        list(
            "armor",
            "armor type",
            || {
                vec![
                    select("type", schema_opts("common", "/$defs/armorType/enum")),
                    whole("level").min(1.0),
                ]
            },
            |_| Some(obj(json!({"type": "cloth", "level": 1}))),
        ),
        multi("weapons", opts(&weapons)),
        multi("offhands", opts(&offhands)).label("off hands"),
        group("startingGear", || {
            vec![
                select("weapon", opts(&look::WEAPONS[1..])).none("first weapon"),
                select("offhand", opts(&look::OFFHANDS)).none("first off hand"),
            ]
        })
        .label("starting gear")
        .collapsed(),
        list(
            "passives",
            "passive",
            move || {
                vec![
                    select("status", passives.clone()).none("pick one"),
                    whole("level").min(1.0),
                ]
            },
            |_| Some(obj(json!({"status": "", "level": 1}))),
        ),
        group("mastery", move || {
            vec![
                text("name"),
                area("description"),
                select("status", statuses.clone()).none("pick one"),
            ]
        })
        .collapsed(),
        list(
            "overlays",
            "overlay",
            move || overlay_fields(&made),
            |_| Some(obj(json!({"art": "flame", "slot": "upperLeft"}))),
        )
        .adv("overlays"),
        level_curve("levelCurve").adv("scaling"),
        level_curve("healCurve").label("heal level curve").adv("scaling"),
        level_curve("autoAttackCurve")
            .label("auto-attack level curve")
            .adv("scaling"),
        words("tags").adv("notes"),
        area("notes").adv("notes"),
    ]
}
