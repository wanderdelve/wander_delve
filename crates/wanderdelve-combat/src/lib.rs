//! The combat engine, as the Go game server's: abilities, casts and channels, statuses, hits,
//! auto-attacks, effect areas, triggers, stealth, breath and training dummies, over a state the
//! server owns.
//!
//! Combat owns the units, keyed by id; what holds one keeps its id, and casts, statuses and effect
//! areas have serials and keys of their own where Go held pointers. What it does to the world
//! outside it, telling clients, moving players and the rest, goes through [`CombatState`]. Its
//! clock and dice are given to it, so a test or the simulator can drive them.
//!
//! Mobs are placed for a world's creatures and NPCs (`placed.rs`), and think each tick: they
//! wander, walk their patrols, notice players, chase them on paths, fight by threat and tactics,
//! and go home when led too far (`minds.rs`, `threat.rs`, `tactics.rs`, `patrol.rs`). They die and
//! come back (`mobs.rs`), and players die, lie dead, turn ghost and come back (`death.rs`). Kills
//! give experience (`xp.rs`) and loot, and lootable objects hold it too (`loot.rs`, `lootables.rs`).
//! Summons, spirits and pets fight for whoever summoned them (`summons.rs`). What's left to come
//! comes in through hooks on the state or on combat, marked where they are.

mod adds;
mod allies;
mod amounts;
pub mod bags;
mod casting;
mod climbing;
#[cfg(test)]
mod climbing_tests;
mod combat;
pub mod combatlog;
pub(crate) mod consumables;
pub mod crafting;
pub mod death;
mod durability;
mod effect_areas;
mod effects;
mod facts;
mod falls;
mod fighter;
pub mod fishing;
pub mod gathering;
pub mod gear;
mod hits;
mod inventory;
pub mod keeping;
pub mod loot;
pub mod lootables;
pub mod lore;
mod minds;
mod mobs;
mod moves;
mod numbers;
#[cfg(test)]
mod numbers_tests;
mod patrol;
pub mod phases;
mod placed;
mod places;
pub mod professions;
mod pushback;
pub mod questobjects;
pub mod quests;
mod queue;
mod reputation;
mod respawn;
#[cfg(test)]
mod respawn_tests;
pub mod sharing;
mod sight;
pub mod sim;
pub mod sim_heals;
mod solo;
mod state;
mod statuses;
mod stealth;
mod suits;
mod summons;
mod swings;
pub mod switches;
mod tactics;
mod talk;
mod threat;
pub mod time;
mod triggers;
pub mod typical;
mod unit;
mod vendor;
mod water;
pub mod xp;

#[cfg(test)]
mod adds_tests;
#[cfg(test)]
mod allies_tests;
#[cfg(test)]
mod amounts_tests;
#[cfg(test)]
mod bags_tests;
#[cfg(test)]
mod boss_tests;
#[cfg(test)]
mod casting_tests;
#[cfg(test)]
mod combat_tests;
#[cfg(test)]
mod combatlog_tests;
#[cfg(test)]
mod consumables_tests;
#[cfg(test)]
mod death_tests;
#[cfg(test)]
mod durability_tests;
#[cfg(test)]
mod effect_areas_tests;
#[cfg(test)]
mod effects_tests;
#[cfg(test)]
mod falls_tests;
#[cfg(test)]
mod harness;
#[cfg(test)]
mod leash_tests;
#[cfg(test)]
mod lifetimes_tests;
#[cfg(test)]
mod loot_tests;
#[cfg(test)]
mod lore_tests;
#[cfg(test)]
mod minds_tests;
#[cfg(test)]
mod moves_tests;
#[cfg(test)]
mod patrol_tests;
#[cfg(test)]
mod phases_tests;
#[cfg(test)]
mod placed_tests;
#[cfg(test)]
mod professions_tests;
#[cfg(test)]
mod pushback_tests;
#[cfg(test)]
mod questobjects_tests;
#[cfg(test)]
mod queue_tests;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod recovering_tests;
#[cfg(test)]
mod sharing_tests;
#[cfg(test)]
mod sight_tests;
#[cfg(test)]
mod solo_tests;
#[cfg(test)]
mod stats_tests;
#[cfg(test)]
mod stealth_tests;
#[cfg(test)]
mod summons_tests;
#[cfg(test)]
mod switches_tests;
#[cfg(test)]
mod tactics_tests;
#[cfg(test)]
mod threat_tests;
#[cfg(test)]
mod walk_tests;
#[cfg(test)]
mod water_tests;
#[cfg(test)]
mod xp_tests;

pub use climbing::{CLIMB_S, Climb};
pub use combat::{
    CANT_SEE, COMBAT_TICK, Combat, DUMMY_FORGETS, DUMMY_HEALTH, DUMMY_RESET_IDLE, MAX_CAST_DEPTH,
    REFRESH_KEEPS, RESOURCE_EVERY, SPAR_SHARE, STRIKE_DELAY, distance, facing, plain_stats, within_cone,
};
pub use effect_areas::{Center, EffectArea, EffectShape, RANDOM_EFFECT_AREA_FT, Reach};
pub use falls::{DEADLY_FALL_FT, SAFE_FALL_FT, fall_share};
pub use fighter::{Entering, REGEN_EVERY, STANDING_REGEN, enter_fight, shown_resource};
pub use hits::{AVOID_WEAR_CHANCE, RECENT_DAMAGE_LASTS, SMOOTH_MOST, WEAR_CHANCE, smoothed_left};
pub use minds::{
    AGGRO_FT, AGGRO_MOST_FT, DETOUR_SLACK_FT, DETOUR_SPEEDUP, GROUP_FT, HOME_SPEEDUP, LEASH_FT,
    PATH_SEARCHES_PER_TICK, REPATH_EVERY, REPATH_FT, SAY_MOVES_EVERY, SEE_FT, WANDER_EVERY, WANDER_FT,
    aggro_radius, creature_aggro, nearby,
};
pub use mobs::RESPAWN_SECONDS;
pub use moves::{BEHIND_FT, LEAST_ARC, MOVE_STOP_FT, MoveKind, move_kind};
pub use patrol::{
    OFFSET_FORGOTTEN, PATROL_BEHIND, PATROL_LEG_LEAST, PATROL_OFFSCREEN, Patrolling, WALK_FT, seed_of,
};
pub use placed::{
    MOB_SWING, PLACE_SLACK_FT, ZoneGroup, class_damage, class_health, creature_health, creature_swing,
    group_of, leaning, mob_base, mob_fighter, mob_gear, on_ground, placed_at, radius_of, reaction_of,
    stride_of,
};
pub use places::PlaceObjects;
pub use pushback::{PUSHBACK_S, PUSHBACKS};
pub use queue::{QUEUE_LASTS, QUEUE_WINDOW};
pub use state::{CombatState, Seen};
pub use stealth::{DETECT_BEHIND, DETECT_FT, SHADE_HIDDEN, SHADE_SEEN, effect_of, sees_stealth};
pub use summons::{
    HARMED_LASTS, KeptSummon, OBEYING_AREA_TAKEN, QUEUED_LASTS, SUMMON_BODY_LIES, SUMMON_CATCH_FT,
    SUMMON_FIGHT_FT, SUMMON_FOLLOW_FT, SUMMON_REFIT, Summoned, summon_share,
};
pub use threat::{HEAL_THREAT, MELEE_SWITCH, RANGE_SWITCH};
pub use time::{Duration, MILLISECOND, SECOND, Time};
pub use triggers::FIRING_DEPTH;
pub use unit::{
    AirBar, Airs, Body, Casting, Creature, Fighter, Held, Mind, MobPart, Placed, Smoothed, StatusKey,
    StatusRef, Taken, Unit, Use, WaitingUse,
};
pub use water::{BREATH_S, FATIGUE_S, UNDER_FT};
