//! What a condition can ask, for a theorycrafter's rotation: an Env answers each. Times are in
//! seconds and health in percent of most.
//!
//! Values:
//!
//! ```text
//! <resource>          how much of a resource the character has, by its key, as momentum
//! <resource>.max      its most
//! <resource>.deficit  how far short of its most it is
//! <resource>.percent  how full it is, 0 to 100
//! health              the character's health
//! target.health       its target's health
//! time                seconds since the fight began
//! in_melee            1 within melee reach of its target, else 0
//! gcd                 seconds till the global cooldown's done
//! casting             1 while it's casting, else 0
//! var.<name>          one of the rotation's variables
//! ```
//!
//! Calls, each on an ability or status id:
//!
//! ```text
//! has(status)                 1 when the status is on the character
//! stacks(status)              its stacks on the character, 0 when it's not on
//! remains(status)             seconds it has left on the character, 0 when it's not on
//! target.has(status)          the same on its target, for any status the character put there
//! target.stacks(status)
//! target.remains(status)
//! target.refreshable(status)  1 when it's not on its target or in its last 30%
//! ready(ability)              1 when its cooldown's done
//! cooldown(ability)           seconds till it's done
//! charges(ability)            how many uses it has ready
//! cast_time(ability)          how long it takes to cast, 0 for instant
//! enemies(ft)                 enemies within ft of its target, the target too
//! ```

use std::collections::BTreeMap;

use super::{Arg, Class, Expr};

const VALUES: &[&str] = &["health", "target.health", "time", "in_melee", "gcd", "casting"];

/// The calls, by name, with what their one argument is.
const CALLS: &[(&str, &str)] = &[
    ("cast_time", "ability"),
    ("charges", "ability"),
    ("cooldown", "ability"),
    ("enemies", "feet"),
    ("has", "status"),
    ("ready", "ability"),
    ("remains", "status"),
    ("stacks", "status"),
    ("target.has", "status"),
    ("target.refreshable", "status"),
    ("target.remains", "status"),
    ("target.stacks", "status"),
];

const RESOURCE_FIELDS: &[&str] = &["", "max", "deficit", "percent"];

/// The share of a status's duration left at most for target.refreshable.
pub const REFRESHABLE: f64 = 0.3;

/// Says what's wrong with a name or call a condition asks for, or "".
pub(super) fn known(
    n: &str,
    args: &[Arg],
    is_call: bool,
    c: &dyn Class,
    vars: &BTreeMap<String, Expr>,
) -> String {
    if is_call {
        let kind = call_kind(n);
        if kind.is_empty() {
            return format!("there's no call {n}");
        }
        if args.len() != 1 {
            return format!("{n} takes one argument, {kind}");
        }
        let a = &args[0];
        match kind {
            "status" if a.word.is_empty() || !c.has_status(&a.word) => {
                return format!("{n}({}): the class has no status {}", a.word, a.word);
            }
            "ability" if a.word.is_empty() || !c.has_ability(&a.word) => {
                return format!("{n}({}): the class has no ability {}", a.word, a.word);
            }
            "feet" if !a.word.is_empty() || a.number <= 0.0 => {
                return format!("{n} takes a distance in feet");
            }
            _ => {}
        }
        return String::new();
    }
    if let Some(k) = n.strip_prefix("var.") {
        if !vars.contains_key(k) {
            return format!("there's no variable {k}");
        }
        return String::new();
    }
    if VALUES.contains(&n) {
        return String::new();
    }
    let (key, field) = n.split_once('.').unwrap_or((n, ""));
    if RESOURCE_FIELDS.contains(&field) && c.has_resource(key) {
        return String::new();
    }
    format!("there's no {n}: it's not a resource of the class, a value or a variable")
}

/// What a call's argument is, "status", "ability" or "feet", or "" for no such call.
pub fn call_kind(n: &str) -> &'static str {
    CALLS
        .iter()
        .find(|(name, _)| *name == n)
        .map_or("", |(_, kind)| kind)
}
