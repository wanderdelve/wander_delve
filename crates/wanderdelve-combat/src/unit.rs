//! Units: anyone combat acts on, a player's character or a mob, with what can be hurt and healed
//! and what it holds (combat.go's unit, activeStatus and fighter). Go's pointers between them are
//! ids here: combat keeps the units by id, and each status and cast has a serial of its own, so
//! what holds one can tell whether it's still the same.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_protocol::messages::Move;
use wanderdelve_rules::combat::{Ability, Build, Class, Mod, Pool, Stats, Status};
use wanderdelve_rules::items::Item;

pub use wanderdelve_world::{Creature, Placed};

use crate::death::Death;
use crate::patrol::Patrolling;
use crate::summons::{KeptSummon, Summoned};
use crate::time::Time;
use crate::xp::Progress;

/// One copy of a status: a unit holds one for each unit that put it on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StatusKey {
    pub id: String,
    pub from: i64,
}

impl StatusKey {
    pub fn new(id: &str, from: i64) -> StatusKey {
        StatusKey {
            id: id.to_string(),
            from,
        }
    }
}

/// A status on a unit, until it runs out. With no `until`, it stays until removed.
#[derive(Debug, Clone)]
pub struct Held {
    /// Which putting-on this is: one put on again is another.
    pub serial: u64,
    pub def: Arc<Status>,
    pub class: String,
    /// When it was last put on.
    pub since: Time,
    pub until: Time,
    pub stacks: i64,
    /// What's left of `consumedBy.uses`.
    pub uses: i64,
    /// When each of its triggers last fired, by its place in the status.
    pub fired: BTreeMap<usize, Time>,
    /// How far along each `every` is, by the same.
    pub counts: BTreeMap<usize, f64>,
    /// How many times running each pseudo-random chance has missed, by the same.
    pub misses: BTreeMap<usize, i64>,
    /// What the class gives for good: a passive, a mastery, a spec's or a talent's.
    pub granted: bool,
    /// When each of its periodic effects next ticks, by its place in the status.
    pub ticks: BTreeMap<usize, Time>,
    /// What the ability that applied it spent.
    pub spent: f64,
    /// The class ability that applied it, whose level curve it follows.
    pub ability: String,
    /// The target of the ability that applied it.
    pub aimed_at: i64,
    /// What its `absorb` has left.
    pub absorb: f64,
    /// What it holds for `stored` amounts.
    pub stored: f64,
    /// The effect area or aura keeping it on, if any.
    pub effect_area: Option<u64>,
    /// Its own auras, by their place in the status.
    pub effect_areas: BTreeMap<usize, u64>,
    /// The class it came from.
    pub owner: Option<Arc<Class>>,
}

impl Held {
    /// A status freshly put on at `since`, one stack and one use. Combat gives it its serial.
    pub fn new(def: Arc<Status>, class: &str, owner: Option<Arc<Class>>, since: Time) -> Held {
        Held {
            serial: 0,
            def,
            class: class.to_string(),
            since,
            until: Time::ZERO,
            stacks: 1,
            uses: 1,
            fired: BTreeMap::new(),
            counts: BTreeMap::new(),
            misses: BTreeMap::new(),
            granted: false,
            ticks: BTreeMap::new(),
            spent: 0.0,
            ability: String::new(),
            aimed_at: 0,
            absorb: 0.0,
            stored: 0.0,
            effect_area: None,
            effect_areas: BTreeMap::new(),
            owner,
        }
    }
}

/// Where a unit is and how it's seen: what combat reads of a Go character.
#[derive(Debug, Clone, Default)]
pub struct Body {
    pub name: String,
    pub continent: String,
    pub at: [f64; 3],
    pub yaw: f64,
    pub mv: Move,
    /// A mob lying dead.
    pub dead: bool,
    pub creature_type: String,
    pub level: i64,
}

/// Damage a unit took, or healing it had.
#[derive(Debug, Clone, Copy)]
pub struct Taken {
    pub at: Time,
    pub n: f64,
}

/// Part of a hit a `smooth` holds back, landing evenly over its seconds.
#[derive(Debug, Clone, Copy)]
pub struct Smoothed {
    pub from: Option<i64>,
    pub left: f64,
    /// A second.
    pub rate: f64,
    pub last: Time,
    pub until: Time,
}

/// Anyone combat acts on.
#[derive(Debug, Clone)]
pub struct Unit {
    pub id: i64,
    /// Which coming into combat this is: a player that leaves and comes back is another.
    pub serial: u64,
    /// It's a player's character.
    pub player: bool,
    pub body: Body,
    pub health: f64,
    pub max_health: f64,
    pub statuses: BTreeMap<StatusKey, Held>,
    /// What its class and level give it, before what it holds.
    pub base: Stats,

    /// As it's last been told.
    pub untargetable: bool,
    /// What a `transform` shows it as, as it's last been told.
    pub look_shown: Option<Value>,
    /// A status sits it down, as it's last been told.
    pub posed: bool,
    /// Its player sat it down.
    pub sat: bool,
    pub absorb_shown: f64,
    /// Who its player has targeted.
    pub targeted: i64,
    /// What its statuses make its size, as it's last been told; 0 is 1.
    pub size_shown: f64,
    /// How far its body reaches from its center at its own size, ft; 0 is a player's.
    pub reach: f64,
    /// Damage it's taken lately.
    pub recent: Vec<Taken>,
    /// Healing it's had lately, what of it wasn't overhealing.
    pub recent_healed: Vec<Taken>,
    /// Damage a `smooth` is spreading over the next few seconds.
    pub smoothing: Vec<Smoothed>,
    /// Landing smoothed damage, which isn't smoothed again.
    pub smoothing_now: bool,
    /// Its class's main stats.
    pub primary: Vec<String>,
    /// The stats of what it wears.
    pub gear: Vec<Mod>,
    /// How many times it's been put somewhere else.
    pub relocations: i64,
    /// How far, in feet, its last forced move took it, as a charge or a leap.
    pub last_moved: f64,
    /// A spot a `mark` effect noted, for a move back to it: till when, where, and on which
    /// continent.
    pub marked: Option<(Time, [f64; 3], String)>,

    /// Its side of casting: every player's, and a mob's that uses abilities.
    pub fighter: Option<Fighter>,
    /// What combat reads of a mob, for one that is.
    pub mob: Option<MobPart>,
    /// A player's death: alive, dead where it fell, or a ghost (death.rs).
    pub death: Death,
    /// A player's experience (xp.rs).
    pub progress: Progress,
}

impl Unit {
    /// A unit with nothing on it, at full health.
    pub fn new(id: i64, base: Stats, health: f64) -> Unit {
        Unit {
            id,
            serial: 0,
            player: false,
            body: Body::default(),
            health,
            max_health: health,
            statuses: BTreeMap::new(),
            base,
            untargetable: false,
            look_shown: None,
            posed: false,
            sat: false,
            absorb_shown: 0.0,
            targeted: 0,
            size_shown: 0.0,
            reach: 0.0,
            recent: Vec::new(),
            recent_healed: Vec::new(),
            smoothing: Vec::new(),
            smoothing_now: false,
            primary: Vec::new(),
            gear: Vec::new(),
            relocations: 0,
            last_moved: 0.0,
            marked: None,
            fighter: None,
            mob: None,
            death: Death::default(),
            progress: Progress::default(),
        }
    }

    /// Whether it fights on the mobs' side: a mob that isn't an NPC or anyone's summon, or a mob's
    /// summon.
    pub fn foe(&self) -> bool {
        self.mob
            .as_ref()
            .is_some_and(|m| !m.npc() && m.summon.as_ref().is_none_or(|s| s.owner_foe))
    }

    /// Its fighter's class, if it has one.
    pub fn class(&self) -> Option<&Arc<Class>> {
        self.fighter.as_ref().and_then(|f| f.class.as_ref())
    }
}

/// A mob: a training dummy, always at full health, that never fights back unless you spar with it
/// and tallies what hits it, or a creature or NPC placed by hand, which thinks for itself
/// (mobMinds.go). Go's mob, less what combat keeps on its unit.
#[derive(Debug, Clone, Default)]
pub struct MobPart {
    pub training: bool,
    /// What it is, if it was placed.
    pub creature: Option<Arc<Creature>>,
    /// Where it was placed, or where a patroller was led away from.
    pub home: [f64; 3],
    /// How it was placed, to come back the same way.
    pub placing: Placed,
    /// How many players it's sized for now, and as it was placed.
    pub group: i64,
    pub built: i64,
    /// Whether it grows for a bigger group that fights it.
    pub scales: bool,
    /// The reputation faction it belongs to, or "".
    pub faction: String,
    /// How much NPCs have hurt it since it was last at full health. Past half its health, its
    /// death gives no one experience or loot.
    pub npc_damage: f64,
    /// When it comes back, while it's dead.
    pub back_at: Time,
    /// What it's doing, if it was placed.
    pub mind: Mind,
    /// The way it walks at peace, if it has one (patrol.go).
    pub patrol: Patrolling,
    /// The act objectives it's counted toward while it lives, by player, quest and objective.
    pub acted_on: std::collections::BTreeSet<String>,
    /// Its body's been skinned.
    pub skinned: bool,
    /// The players talking to it, an NPC, each with when it started, counted in talks (talk.go).
    pub talkers: BTreeMap<i64, i64>,
    /// How many talks it's had, to tell which of those talking started last.
    pub talks: i64,
    /// The way it faced before it was talked to, to turn back to after.
    pub faced: Option<f64>,
    /// When it goes on with what it was doing, once the last talk's over.
    pub resume_at: Time,
    /// Whose it is and what it's told, if someone summoned it (summons.rs).
    pub summon: Option<Summoned>,
    /// Which mob brought it into its fight, if it's an add (adds.rs).
    pub add: Option<crate::adds::Add>,
    /// Killing it gives no loot, experience, reputation or quest credit.
    pub skip_rewards: bool,

    // How it's shown, as Go's mob.state has it beside what Body holds.
    pub title: String,
    pub look: Value,
    /// hostile, neutral or, for an NPC, friendly.
    pub reaction: String,
    pub rare: bool,
    pub variants: i64,
    /// An NPC that sells.
    pub vendor: bool,
    /// It gave up rather than dying, and kneels.
    pub yielded: bool,
    /// What its body holds for each player who shares its kill, by id (loot.rs).
    pub loot: BTreeMap<i64, crate::loot::LootBag>,

    // A training dummy's tally and table.
    pub first_hit: Time,
    pub last_hit: Time,
    pub damage: f64,
    /// Who's hit it, and when they last did.
    pub hit_by: BTreeMap<i64, Time>,
}

impl MobPart {
    /// Whether it's an NPC: on the players' side, never fighting them.
    pub fn npc(&self) -> bool {
        self.creature.as_ref().is_some_and(|c| c.npc)
    }

    /// Whether its creature gives up rather than dying.
    pub fn yields(&self) -> bool {
        self.creature.as_ref().is_some_and(|c| c.yields)
    }

    /// Whether it has a patrol to walk.
    pub fn patrols(&self) -> bool {
        !self.patrol.points.is_empty()
    }
}

/// What a placed mob is doing (mobMinds.go's mind).
#[derive(Debug, Clone, Default)]
pub struct Mind {
    /// "" (at peace), "fight" or "home".
    pub mode: String,
    pub target: i64,
    /// Who's fighting it, and how much it wants to hit each (threat.go).
    pub threat: BTreeMap<i64, f64>,
    /// Who taunted it, which it fights until taunt_to.
    pub taunt_by: i64,
    pub taunt_to: Time,
    /// Who those near last heard it's fighting.
    pub told: i64,
    pub swing_at: Time,
    pub wander_at: Time,
    /// Where it's wandering to.
    pub goal: Option<[f64; 3]>,
    /// When those near last heard how it's moving.
    pub said_at: Time,
    /// Where a rotation's up to (tactics.go).
    pub turn: usize,
    /// The places it's walking through, the last where it's going.
    pub path: Option<Vec<[f64; 3]>>,
    /// Where that path goes, and when it was found.
    pub path_to: [f64; 3],
    pub path_at: Time,
    /// Who it last found a way to in a fight, how much longer that way was than straight there,
    /// when, and how many times the target had been put somewhere else then.
    pub chase_of: i64,
    pub chase_ft: f64,
    pub chase_at: Time,
    pub chase_re: i64,
    /// Where it is in its creature's phases.
    pub phasing: crate::phases::Phasing,
    /// The creatures its summons have brought this fight, by id: each comes once a fight.
    pub summoned: BTreeSet<String>,
    /// The ally its tactics would aim at but can't reach, to walk to till it's this near, or 0.
    pub approach: i64,
    pub approach_ft: f64,
}

/// A player's breath and fatigue (water.go).
#[derive(Debug, Clone, Default)]
pub struct Airs {
    pub breath: AirBar,
    pub fatigue: AirBar,
    /// Seconds of breath it holds, its statuses' `breath` stat added, as last looked.
    pub breath_most: f64,
    pub started: bool,
    /// It's in the open sea, as last looked.
    pub open: bool,
    /// When to look again.
    pub open_at: Time,
    /// When lava it's in burns it next.
    pub burn_at: Time,
}

/// How much breath or fatigue a player has left, and what it was last told of it.
#[derive(Debug, Clone, Copy, Default)]
pub struct AirBar {
    pub left: f64,
    /// The rate it was last told: -1 running out, filling, or 0 full.
    pub told: f64,
    pub hurt_at: Time,
}

/// A press waiting to fire (queue.go).
#[derive(Debug, Clone)]
pub struct WaitingUse {
    pub m: Use,
    pub until: Time,
}

/// What a player asks to use: an ability, at a unit or a spot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Use {
    pub ability: String,
    pub target: i64,
    pub spot: Option<[f64; 3]>,
}

/// A unit's part in casting: every player's, and a mob's that uses abilities.
#[derive(Debug, Clone, Default)]
pub struct Fighter {
    /// A dummy in reach swings back at it.
    pub sparring: bool,
    /// The enemy it last hurt, for its summons to assist on.
    pub harmed: i64,
    /// Its summons that stay, gone while it's dead or away, to come back.
    pub away: Vec<KeptSummon>,
    pub harmed_at: Time,
    pub spar_at: Time,
    /// It holds what it picked, not what its class and build give it.
    pub own_weapons: bool,
    /// What it wears.
    pub gear: Vec<Item>,
    /// It was given its gear, as a sim's characters are, so its bags don't dress it.
    pub fixed_gear: bool,
    pub build: Build,
    /// The byQuest abilities it knows.
    pub learned: BTreeSet<String>,
    pub class: Option<Arc<Class>>,
    pub level: i64,
    pub stats: Stats,
    pub resources: BTreeMap<String, f64>,
    /// How each resource behaves, as of the last tick.
    pub pools: BTreeMap<String, Pool>,
    pub sent_at: Time,
    pub res_changed: bool,
    pub gcd_until: Time,
    pub queued: Option<WaitingUse>,
    /// When each spent charge of an ability comes back.
    pub cooldowns: BTreeMap<String, Vec<Time>>,
    /// When each school it's been locked out of comes back.
    pub lockouts: BTreeMap<String, Time>,
    /// The controls on it, as it's last been told.
    pub controls: Vec<String>,
    /// Its cast under way, by its key among combat's casts.
    pub cast: Option<u64>,
    /// Who it's auto-attacking, or 0.
    pub attacking: i64,
    pub swing_at: Time,
    pub off_swing_at: Time,
    /// Why it last couldn't swing, so it says so once.
    pub swing_why: String,
    /// When each thing a `since` condition asks about last happened.
    pub since: BTreeMap<String, Time>,
    pub air: Airs,
    /// The mobs that may have it on their tables, checked when asked.
    pub foes: BTreeSet<i64>,
    /// It doesn't start attacking what hurts it.
    pub holds_fire: bool,
    /// A player's look, with what its gear shows.
    pub look: Value,
}

impl Fighter {
    /// The class's resources it has, by its specialization.
    pub fn own_resources(&self) -> Vec<wanderdelve_rules::combat::Resource> {
        match &self.class {
            Some(c) => c.resources_for(&self.build.specialization),
            None => Vec::new(),
        }
    }
}

/// A cast or channel under way, or an ability landing at once.
pub struct Casting {
    pub ability: Arc<Ability>,
    pub target: i64,
    pub spot: Option<[f64; 3]>,
    /// When a cast lets go.
    pub release: Time,
    /// When it stops: the release, or the channel's end.
    pub ends: Time,
    pub channel: bool,
    pub released: bool,
    pub stopped: bool,
    /// What its costs came to.
    pub spent: f64,
    /// How many `castAbility`s got it here.
    pub depth: i64,
    /// The status behind what's landing, if it isn't an ability.
    pub status: Option<StatusRef>,
    /// What the last effect did.
    pub last_done: f64,
    pub landed: bool,
    pub crit: bool,
    pub survived: bool,
    /// Its costs include one that can spend more.
    pub spent_open: bool,
    /// How far past its least that one went, as a share.
    pub extra: f64,
    /// A dying mob's onDeath use, which lands though its caster's dead.
    pub last: bool,
    /// What it spends as it lets go, for an item's use: with none left, it stops.
    pub paid: Option<crate::consumables::UseUp>,
    /// Whether each enemy it's landed on resisted it, rolled the first time it lands on each.
    pub resisted: BTreeMap<i64, bool>,
    /// The health it cost.
    pub health_spent: f64,
    /// How many hits have pushed it back.
    pub pushed: u32,
    /// A channel hits have cut short: it ends at `ends`, before its last tick.
    pub cut: bool,
}

impl Casting {
    pub fn new(ability: Arc<Ability>, target: i64, spot: Option<[f64; 3]>) -> Casting {
        Casting {
            ability,
            target,
            spot,
            release: Time::ZERO,
            ends: Time::ZERO,
            channel: false,
            released: false,
            stopped: false,
            spent: 0.0,
            depth: 0,
            status: None,
            last_done: 0.0,
            landed: false,
            crit: false,
            survived: false,
            spent_open: false,
            extra: 0.0,
            last: false,
            paid: None,
            resisted: BTreeMap::new(),
            health_spent: 0.0,
            pushed: 0,
            cut: false,
        }
    }
}

/// The status a trigger's landing comes from: which, and what it held as it fired.
#[derive(Debug, Clone)]
pub struct StatusRef {
    pub serial: u64,
    pub stored: f64,
}
