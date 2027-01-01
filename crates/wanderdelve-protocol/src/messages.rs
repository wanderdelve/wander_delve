//! Written by `cargo run -p wanderdelve-codegen`, from schema/messages.schema.json. Don't edit it: change the
//! schema.

#![allow(clippy::large_enum_variant)]

use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::collections::BTreeMap;

/// `channel`: How an ability channels, as modify left it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    #[serde(default, rename = "costPerTick")]
    pub cost_per_tick: Cost,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub ticks: i64,
}

/// `character`: A character as others see it. Training dummies have dummy true and negative ids.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Character {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    /// an NPC's, shown under its name, such as Guard
    #[serde(default, skip_serializing_if = "is_default")]
    pub title: String,
    /// an NPC: friendly or neutral, and never fought
    #[serde(default, skip_serializing_if = "is_default")]
    pub npc: bool,
    /// an NPC with a shop, which the cursor shows over it
    #[serde(default, skip_serializing_if = "is_default")]
    pub vendor: bool,
    #[serde(default)]
    pub look: serde_json::Value,
    /// the look its statuses give it for now, such as a newt's, drawn over its own look, which it goes back
    /// to as they end; left out while it has its own
    #[serde(default, skip_serializing_if = "is_default")]
    pub form: serde_json::Value,
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub r#move: Move,
    #[serde(default, skip_serializing_if = "is_default")]
    pub class: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub dummy: bool,
    /// a mob's: how it takes to players, which colors its nameplate
    #[serde(default, skip_serializing_if = "is_default")]
    pub reaction: String,
    /// a mob's creature type, such as beast, for its tooltip
    #[serde(default, rename = "creatureType", skip_serializing_if = "is_default")]
    pub creature_type: String,
    /// a mob's classification, for its tooltip
    #[serde(default, skip_serializing_if = "is_default")]
    pub classification: String,
    /// a rare mob, for its tooltip
    #[serde(default, skip_serializing_if = "is_default")]
    pub rare: bool,
    /// a mob that sees through stealth, which shows a mark over it while you're stealthed
    #[serde(default, rename = "seesStealth", skip_serializing_if = "is_default")]
    pub sees_stealth: bool,
    /// a mob's: how many looks its creature has, 8 when left out. It looks like one of them, by its id.
    #[serde(default, skip_serializing_if = "is_default")]
    pub variants: i64,
    /// a mob that has died, or a player lying dead, where it fell
    #[serde(default, skip_serializing_if = "is_default")]
    pub dead: bool,
    /// a mob's body that can still be skinned
    #[serde(default, skip_serializing_if = "is_default")]
    pub skinnable: bool,
    /// a mob that yielded where it would have died, kneeling beaten, with dead too
    #[serde(default, skip_serializing_if = "is_default")]
    pub yielded: bool,
    /// a player's ghost, on its way back to its body
    #[serde(default, skip_serializing_if = "is_default")]
    pub ghost: bool,
    #[serde(default)]
    pub health: f64,
    #[serde(default, rename = "maxHealth")]
    pub max_health: f64,
    /// What it holds, as it comes into view
    #[serde(default, skip_serializing_if = "is_default")]
    pub statuses: Vec<ShownStatus>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub untargetable: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub absorb: f64,
    /// how much bigger or smaller its statuses make it, 1 or left out being its own size
    #[serde(default, skip_serializing_if = "is_default")]
    pub size: f64,
    /// how far its body reaches from its center at its own size, in feet, 4.5 (a player's) when left out
    #[serde(default, skip_serializing_if = "is_default")]
    pub reach: f64,
    /// seen, while it's stealthed. You don't get one you can't see at all.
    #[serde(default, skip_serializing_if = "is_default")]
    pub stealth: String,
    /// true while it's busy using an object, gathering or making something, which it's shown doing
    #[serde(default, skip_serializing_if = "is_default")]
    pub using: bool,
    /// a summon's: the character who summoned it
    #[serde(default, skip_serializing_if = "is_default")]
    pub owner: i64,
    /// a player's: who it has targeted, left out for no one
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: i64,
    /// a player's: the origin it was made as, whose abilities it has beside its class's; left out for one
    /// made before origins, which plays as the world's first
    #[serde(default, skip_serializing_if = "is_default")]
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<NpcTalk>,
}

/// `clientMove`: How the character is moving. Fields left out count as 0, false or none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ClientMove {
    #[serde(default, skip_serializing_if = "is_default")]
    pub forward: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub gait: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub jump: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub strafe: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub swim: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub turn: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub sit: bool,
}

/// `cost`: What using an ability spends, as modify left it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    #[serde(default)]
    pub all: bool,
    #[serde(default)]
    pub amount: f64,
    #[serde(default, rename = "perSecond")]
    pub per_second: f64,
    #[serde(default)]
    pub percent: f64,
    #[serde(default)]
    pub resource: String,
    #[serde(default, rename = "upTo")]
    pub up_to: f64,
    /// Conditions, as in class.schema.json.
    #[serde(default, skip_serializing_if = "is_default")]
    pub when: Vec<serde_json::Value>,
}

/// `move`: How a character is moving, so others can carry it on between messages: forward and strafe are -1,
/// 0 or 1 (strafe 1 is left), turn is -1 (right), 0 or 1 (left), gait is walk or run, and jump is true as it
/// leaves the ground, and sit is true while the character sits on the ground.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Move {
    #[serde(default)]
    pub forward: i64,
    #[serde(default)]
    pub strafe: i64,
    #[serde(default)]
    pub turn: i64,
    #[serde(default)]
    pub gait: String,
    #[serde(default)]
    pub swim: bool,
    #[serde(default)]
    pub jump: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub sit: bool,
    /// from the server: the share of the usual speed for its gait it goes at now, as when slowed; left out at
    /// the usual speed
    #[serde(default, skip_serializing_if = "is_default")]
    pub pace: f64,
}

/// `namedSpot`: A place on your continent where ghosts go, at standing on the ground.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NamedSpot {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub at: [f64; 3],
}

/// `corpse`: Where a ghost's body lies
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Corpse {
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
}

/// `shownStatus`: A status a unit holds, for its frame. lasts is seconds left, if it runs out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownStatus {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub stacks: i64,
    /// Seconds left, if it runs out
    #[serde(default, skip_serializing_if = "is_default")]
    pub lasts: f64,
}

/// `shownPet`: A summon that obeys you, for your pet bar
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownPet {
    #[serde(default)]
    pub id: i64,
    /// which of your class's units it is
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub stance: String,
    #[serde(default)]
    pub order: String,
    #[serde(default)]
    pub abilities: Vec<String>,
    /// those of its abilities it uses on its own
    #[serde(default)]
    pub autocast: Vec<String>,
    /// seconds until it goes, for one that doesn't stay
    #[serde(default, skip_serializing_if = "is_default")]
    pub until: f64,
}

/// `shownItem`: An item you have, worked out from what's in the slot: a written item's file, or rolled gear's
/// template, level, quality and stats. lost is true when the world no longer has what it names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownItem {
    /// an equipment slot (head, neck, shoulders, back, chest, wrists, hands, waist, legs, feet, finger1,
    /// finger2, trinket1, trinket2, mainHand or offHand), or a carried slot, bag:0 and up (the backpack's 20,
    /// then each bag's), a bag slot, bags:0 to bags:3, or on a body, a loot slot loot:0 and up, or at a
    /// vendor, a vendor slot vendor:0 and up, or in a letter, a letter slot mail:0 and up, or among a quest's
    /// rewards, reward:0 and up, each list counted on its own
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default, rename = "itemLevel")]
    pub item_level: i64,
    #[serde(default, rename = "requiredLevel", skip_serializing_if = "is_default")]
    pub required_level: i64,
    /// where it's worn, as items/<id>.json has it; absent for an item you don't wear
    #[serde(default, skip_serializing_if = "is_default")]
    pub slot: String,
    #[serde(default, rename = "armorType", skip_serializing_if = "is_default")]
    pub armor_type: String,
    #[serde(default, rename = "weaponType", skip_serializing_if = "is_default")]
    pub weapon_type: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: String,
    /// the one or two colors its icon is drawn in, two in a gradient from top left to bottom right; absent
    /// for the usual, white, or grey for a poor item
    #[serde(default, rename = "iconColors", skip_serializing_if = "is_default")]
    pub icon_colors: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub description: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stats: BTreeMap<String, f64>,
    /// the armor it gives, its level's and its stats' together
    #[serde(default, skip_serializing_if = "is_default")]
    pub armor: f64,
    /// a weapon's damage a swing, [min, max]
    #[serde(default)]
    pub damage: [f64; 2],
    /// a weapon's swing time
    #[serde(default, skip_serializing_if = "is_default")]
    pub speed: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub colors: Vec<String>,
    /// copper
    #[serde(default, skip_serializing_if = "is_default")]
    pub price: i64,
    /// copper a vendor pays for one
    #[serde(default, rename = "sellPrice", skip_serializing_if = "is_default")]
    pub sell_price: i64,
    /// for a bag, how many slots it adds
    #[serde(default, skip_serializing_if = "is_default")]
    pub slots: i64,
    /// for gear that wears, [left, most]
    #[serde(default)]
    pub durability: [i64; 2],
    /// copper a vendor that repairs charges to mend what it's lost
    #[serde(default, rename = "repairCost", skip_serializing_if = "is_default")]
    pub repair_cost: i64,
    /// for gear whose primary stat follows the wearer's specialization: the other primary stats the wearer's
    /// class's specializations use, which it gives them at the same amount
    #[serde(default, rename = "otherPrimaries", skip_serializing_if = "is_default")]
    pub other_primaries: Vec<String>,
    /// how much of its stats follows the wearer's specialization, as followsAs
    #[serde(default, skip_serializing_if = "is_default")]
    pub following: f64,
    /// the stat its following amount is for the wearer now
    #[serde(default, rename = "followsAs", skip_serializing_if = "is_default")]
    pub follows_as: String,
    /// how many fit in a bag slot
    #[serde(default, skip_serializing_if = "is_default")]
    pub stack: i64,
    /// the ability using it casts, by id
    #[serde(default, skip_serializing_if = "is_default")]
    pub r#use: String,
    /// what using it does, from the ability's description
    #[serde(default, rename = "useText", skip_serializing_if = "is_default")]
    pub use_text: String,
    /// using it spends one
    #[serde(default, skip_serializing_if = "is_default")]
    pub consumed: bool,
    /// using it from your bags offers a quest
    #[serde(default, rename = "startsQuest", skip_serializing_if = "is_default")]
    pub starts_quest: bool,
    /// using it from your bags reads it
    #[serde(default, skip_serializing_if = "is_default")]
    pub readable: bool,
    /// a quest you're on wants more of it: you're to bring more than you hold, or it's a source item you hold
    /// too few of
    #[serde(default, skip_serializing_if = "is_default")]
    pub wanted: bool,
    /// what sort of thing it is, for sorting and filtering bags: gear to wear, a gathering tool, something
    /// you use up, something a quest defines, a material a recipe uses, a recipe, a bag, anything else, or
    /// poor junk
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: String,
    /// using it from your bags makes another item, as useText says
    #[serde(default, skip_serializing_if = "is_default")]
    pub makes: bool,
    #[serde(default)]
    pub count: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub lost: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teaches: Option<ShownTeaches>,
    /// the profession skill you need to use or wear it
    #[serde(
        default,
        rename = "requiresProfession",
        skip_serializing_if = "Option::is_none"
    )]
    pub requires_profession: Option<ShownProfessionNeed>,
    /// on gear, the enchant on it: the scroll's name and the stats it adds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchanted: Option<ShownEnchant>,
    /// on a scroll, the enchant using it works onto your gear: where and the stats, for your class
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchant: Option<ShownEnchant>,
    /// the standing with a faction you need to buy, use or wear it
    #[serde(default, rename = "requiresStanding", skip_serializing_if = "Option::is_none")]
    pub requires_standing: Option<ShownStandingNeed>,
}

/// `shownProfessionNeed`: A profession's skill an item needs: the profession's name, the skill, and whether
/// you have it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownProfessionNeed {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub ready: bool,
}

/// `shownEnchant`: An enchant: on gear, the scroll's name and what it adds; on a scroll, where it goes
/// (chest, back, wrists, hands, feet, weapon, twoHand, ranged or shield) and what it adds
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownEnchant {
    #[serde(default, skip_serializing_if = "is_default")]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub slot: String,
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
}

/// `shownTeaches`: The recipe a recipe item teaches: its name, its profession's name, the skill it needs,
/// whether you know it, and whether you can learn it now
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownTeaches {
    #[serde(default)]
    pub recipe: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub profession: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub known: bool,
    #[serde(default)]
    pub ready: bool,
}

/// `client.attack`: You start auto-attacking `target`, or stop with 0
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AttackFromClient {
    #[serde(default)]
    pub target: i64,
}

/// `client.target`: You targeted `target`, or no one with 0. The server sends `targeted` to those near you,
/// and doesn't check it: it only shows on their target-of-target frames
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TargetFromClient {
    #[serde(default)]
    pub target: i64,
}

/// `client.bars`: You've set your action bars: up to 6 lists of up to 12 ability ids, `""` for an empty slot:
/// four along the bottom, then two down the right. With `phone`, a phone's bars instead, up to 10
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BarsFromClient {
    #[serde(default)]
    pub bars: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub phone: bool,
}

/// `client.build`: You ask for this specialization and these talents, out of combat: the server keeps what's
/// allowed and answers with `build`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub specialization: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub talents: BTreeMap<String, String>,
}

/// `client.command`: You typed a line starting with `/`. The server answers with `log`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandFromClient {
    #[serde(default)]
    pub line: String,
}

/// `client.emote`: You show an expression on your face for a while: smile, grin, smirk or frown. Those near
/// enough to hear you say something see it, and their say log tells it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmoteFromClient {
    #[serde(default)]
    pub expression: String,
}

/// `client.chat`: You said something. kind is say (heard within 180 ft by those on your layer), yell (within
/// 900 ft), zone (by everyone in your zone, if you're in one), world (by everyone in the world) or whisper
/// (by the character named to, if they're in this world). Zone, world and whisper chat reach every layer of
/// the world. The server sends chat to everyone who hears it, you too
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChatFromClient {
    /// say, yell, zone, world, party or whisper
    #[serde(default)]
    pub kind: String,
    /// cut to 255 characters
    #[serde(default)]
    pub text: String,
    /// whisper's: the name of the character it's for, in any case
    #[serde(default, skip_serializing_if = "is_default")]
    pub to: String,
}

/// `client.heartbeat`: Twice a second while moving or turning, once a second otherwise
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HeartbeatFromClient {
    #[serde(default, skip_serializing_if = "is_default")]
    pub t: f64,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default, skip_serializing_if = "is_default")]
    pub yaw: f64,
}

/// `client.ping`: Asks the server to answer pong, to see that the connection still works, as when the page
/// comes back into view
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PingFromClient {}

/// `client.cancelLogOff`: You call off logging off
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CancelLogOffFromClient {}

/// `client.abilityNumbers`: You ask what one of your abilities comes to for you now, for its tooltip
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AbilityNumbersFromClient {
    #[serde(default)]
    pub ability: String,
}

/// `abilityNumber`: One number of an ability's, as it comes to for you now: kind damage or heal for what it
/// does at once, status for a status it puts on, with its duration, and periodic or absorb for what that
/// status does, with status naming it. min and max are what one hit, tick or absorb comes to, before crits
/// and the target's own stats. A periodic's every is seconds between ticks and ticks how many there are, for
/// a total of ticks times min to max. param is the effect's, for a description to name it by
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AbilityNumber {
    /// damage, heal, status, periodic or absorb
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub min: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub max: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub school: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub status: String,
    /// a status's name
    #[serde(default, skip_serializing_if = "is_default")]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub duration: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub every: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ticks: i64,
    /// what a periodic does: damage or heal
    #[serde(default, skip_serializing_if = "is_default")]
    pub does: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub param: String,
}

/// `server.abilityNumbers`: What an ability comes to for you now, answering abilityNumbers: its numbers in
/// the order its effects go, with your stats, level and talents counted, and none for one you don't have
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AbilityNumbersFromServer {
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub numbers: Vec<AbilityNumber>,
}

/// `client.findPath`: You ask for the way to a place, from where the server has you now, for your character's
/// size. The server answers with `path`. It searches no further than 200 ft from you, and only so often:
/// about once a second, with a few at once to start
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FindPathFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    /// the place to go to
    #[serde(default)]
    pub spot: [f64; 3],
    /// how far short of spot the way may end, in feet; 0 when it's left out
    #[serde(default, skip_serializing_if = "is_default")]
    pub short: f64,
}

/// `server.path`: The way to a place, answering findPath: the places to walk through in straight lines from
/// where you are, the last where you asked for. With none, why says why not: there's no way within reach,
/// it's too far, or you asked too often. The server doesn't walk you along it: you walk it with `move`s as
/// ever
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PathFromServer {
    #[serde(default)]
    pub spot: [f64; 3],
    #[serde(default)]
    pub places: Vec<[f64; 3]>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub why: String,
}

/// `client.logOff`: You ask to log off
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LogOffFromClient {}

/// `client.release`: Dead, you let go of your body and go to the nearest graveyard as a ghost
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReleaseFromClient {}

/// `client.resurrect`: A ghost, you come back to life: within 120 ft of your body, or at a graveyard's spirit
/// healer with `healer`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResurrectFromClient {
    /// Resurrect's: at a graveyard's spirit healer
    #[serde(default, skip_serializing_if = "is_default")]
    pub healer: bool,
}

/// `client.acceptResurrect`: You accept, or with `accept` false turn down, the latest offer to bring you back
/// to life
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AcceptResurrectFromClient {
    /// AcceptResurrect's: whether you accept
    #[serde(default)]
    pub accept: bool,
}

/// `client.pet`: You tell a summon that obeys you, or all of them, what to do: attack `target`, follow you,
/// stay where it is, moveTo `spot`, dismiss it, take a `stance`, turn `autocast` of an `ability` `on` or off,
/// or use an `ability` on `target`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PetFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub order: String,
    /// the summon it's for, or 0 for all that obey you
    #[serde(default, skip_serializing_if = "is_default")]
    pub pet: i64,
    /// attack and use: who at
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: i64,
    /// moveTo: where
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot: Option<[f64; 3]>,
    /// stance: which
    #[serde(default, skip_serializing_if = "is_default")]
    pub stance: String,
    /// autocast and use: which of its abilities
    #[serde(default, skip_serializing_if = "is_default")]
    pub ability: String,
    /// autocast: whether it uses that on its own
    #[serde(default, skip_serializing_if = "is_default")]
    pub on: bool,
}

/// `client.move`: Whenever its movement changes: starting, stopping, turning, jumping, changing gait
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MoveFromClient {
    #[serde(default, skip_serializing_if = "is_default")]
    pub t: f64,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub r#move: Option<ClientMove>,
}

/// `client.pick`: You choose from `pickClass`. Send `heartbeat`s while you decide; the server ignores all
/// else until `pick`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PickFromClient {
    #[serde(default)]
    pub class: String,
}

/// `client.stop`: You stop what you're casting or channelling
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StopFromClient {}

/// `client.use`: You ask to use an ability: `target` is who it's aimed at, 0 for no one, and `spot` is `[x,
/// y, z]` for one aimed at the ground
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UseFromClient {
    #[serde(default)]
    pub ability: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot: Option<[f64; 3]>,
}

/// `server.absorb`: What someone near you can still soak up changed. A character carries `absorb` too
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AbsorbFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub absorb: f64,
}

/// `server.size`: Unit `id`'s statuses change its size: `size` times its own, 1 being its own
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SizeFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub size: f64,
}

/// `server.appear`: Someone comes near you. A character carries the `statuses` it holds then, each with
/// `status`, `from`, `class`, `stacks` and `lasts`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppearFromServer {
    #[serde(default)]
    pub character: Character,
}

/// `server.died`: A mob died, and lies where it fell, or with `yielded`, gave up and kneels there
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DiedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub yielded: bool,
}

/// `server.death`: Whether you're alive, dead where you fell or a ghost, as you enter and as it changes.
/// `corpse` is where your body lies once you've let go of it, and `releaseIn` how many seconds until you're
/// let go of it anyway
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeathFromServer {
    #[serde(default)]
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpse: Option<Corpse>,
    #[serde(default, rename = "releaseIn", skip_serializing_if = "is_default")]
    pub release_in: f64,
}

/// `server.resurrectOffer`: Someone's bringing you back to life, dead or a ghost: you have `expiresIn`
/// seconds to accept
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResurrectOfferFromServer {
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "expiresIn")]
    pub expires_in: f64,
}

/// `server.effectArea`: An effect area went down on your continent. `dir` is the way a line runs, and
/// `follows` is who it moves with
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectAreaFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub affects: String,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub radius: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub line: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub width: f64,
    #[serde(default)]
    pub dir: [f64; 2],
    #[serde(default)]
    pub lasts: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub follows: i64,
    /// it harms those it affects, so they keep out of it
    #[serde(default, skip_serializing_if = "is_default")]
    pub harmful: bool,
    /// its shape: a circle where it's left out, or a line with line
    #[serde(default, skip_serializing_if = "is_default")]
    pub form: String,
    /// how far a circle, line or cone reaches up and down from at, 10 ft where it's 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub height: f64,
    /// how wide a cone opens, in degrees
    #[serde(default, skip_serializing_if = "is_default")]
    pub cone: f64,
    /// seconds till it lands, shown faintly as a warning till then; lasts counts from now, so takes these in
    #[serde(default, skip_serializing_if = "is_default")]
    pub warning: f64,
    /// the colour it's drawn in, #rrggbb, or the standard one for harm or help where it's left out
    #[serde(default, skip_serializing_if = "is_default")]
    pub color: String,
    /// how it's drawn: flames, mist, sparks or ripples, or the standard one where it's left out
    #[serde(default, skip_serializing_if = "is_default")]
    pub look: String,
}

/// `server.effectAreaGone`: An effect area ended
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectAreaGoneFromServer {
    #[serde(default)]
    pub id: i64,
}

/// `server.attacking`: Who you're auto-attacking now, 0 for no one. A mob that hurts you while you're
/// attacking no one starts you attacking it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AttackingFromServer {
    #[serde(default)]
    pub target: i64,
}

/// `server.bars`: The action bars you set, as you enter, if you ever have: one for your desktop bars and one
/// with `phone` for your phone's
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BarsFromServer {
    #[serde(default)]
    pub bars: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub phone: bool,
}

/// `server.build`: What you've chosen, after you enter and whenever it changes
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildFromServer {
    #[serde(default)]
    pub specialization: String,
    #[serde(default)]
    pub talents: BTreeMap<String, String>,
}

/// `server.controls`: What's holding you now, a list of `control` words
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ControlsFromServer {
    #[serde(default)]
    pub controls: Vec<String>,
}

/// `server.cooldown`: An ability of yours can't be used for this long, 0 once it can
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CooldownFromServer {
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub seconds: f64,
}

/// `server.correct`: Your last report didn't add up: you're back at `at`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CorrectFromServer {
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
}

/// `server.error`: Before the server closes the connection
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ErrorFromServer {
    #[serde(default)]
    pub message: String,
}

/// `server.forced`: An effect moved you or someone near you. It's at `at` already, and clients play the trip
/// over `seconds`, arcing `height` ft up. The server ignores your reports until then
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ForcedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub from: [f64; 3],
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub height: f64,
}

/// `server.gear`: What someone near you holds changed, and `look` is their own look with it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GearFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub look: serde_json::Value,
}

/// `server.health`: Your health or most health changed other than by a hit: a new level, or a status changing
/// your most health
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealthFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub health: f64,
    #[serde(default, rename = "maxHealth")]
    pub max_health: f64,
}

/// `server.hit`: One of an ability's effects landed on someone near you
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HitFromServer {
    #[serde(default)]
    pub from: i64,
    /// None for an auto-attack
    #[serde(default, skip_serializing_if = "is_default")]
    pub ability: String,
    #[serde(default)]
    pub on: i64,
    #[serde(default)]
    pub effect: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub amount: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub crit: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub missed: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub resource: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub status: String,
    /// Dodge or parry, along with missed
    #[serde(default, skip_serializing_if = "is_default")]
    pub avoided: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub blocked: bool,
    /// The status whose periodic effect this was
    #[serde(default, skip_serializing_if = "is_default")]
    pub ticked: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub absorbed: f64,
    /// Of a heal's amount, what went past full health
    #[serde(default, skip_serializing_if = "is_default")]
    pub overhealed: f64,
    /// The status a dispel took off
    #[serde(default, skip_serializing_if = "is_default")]
    pub removed: String,
    /// The ability an interrupt stopped
    #[serde(default, skip_serializing_if = "is_default")]
    pub stopped: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub class: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub lasts: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stacks: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub dps: f64,
    /// what hurt it, for a hit from no one: running out of breath, tiring in the open sea, landing from a
    /// fall, or standing in a cave's lava
    #[serde(default, skip_serializing_if = "is_default")]
    pub environment: String,
    #[serde(default)]
    pub health: f64,
    #[serde(default, rename = "maxHealth")]
    pub max_health: f64,
}

/// `server.breath`: Your breath under water, or your fatigue in the open sea, changed how it's going. It goes
/// on at `rate` a second from `left` till it's told otherwise; full and not changing, its bar goes away
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BreathFromServer {
    #[serde(default)]
    pub kind: String,
    /// seconds
    #[serde(default)]
    pub left: f64,
    /// seconds
    #[serde(default)]
    pub most: f64,
    /// seconds a second: -1 running out, more than 0 filling, 0 full
    #[serde(default)]
    pub rate: f64,
}

/// `server.home`: As you enter with a home, and when you make an innkeeper your home: its id, and its
/// continent and `at`, standing on the ground. `home` is `""` when your home is gone
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HomeFromServer {
    #[serde(default)]
    pub home: String,
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
}

/// `server.level`: Someone's level changed
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LevelFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub level: i64,
}

/// `server.xp`: Your experience: how far into your level you are, what the level takes (0 at the world's
/// level cap), your rested experience, and what you just gained and how much of that was rested
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct XpFromServer {
    #[serde(default)]
    pub xp: i64,
    #[serde(default)]
    pub next: i64,
    #[serde(default)]
    pub rested: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub gained: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub bonus: i64,
}

/// `server.lockout`: An interrupt locked you out of this school
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LockoutFromServer {
    #[serde(default)]
    pub school: String,
    #[serde(default)]
    pub seconds: f64,
}

/// `server.log`: A line for your log
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LogFromServer {
    /// reply (an answer to what you typed or did), status (what's happened to you), error (errors and
    /// warnings) or debug
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub text: String,
}

/// `server.emote`: Character id, named name, shows expression on their face for `seconds`, then goes back to
/// their look's resting one. A new emote replaces one still showing
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmoteFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub expression: String,
    #[serde(default)]
    pub seconds: f64,
}

/// `server.chat`: Character id, named name, said text, as kind say, yell, zone, world, party or whisper
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChatFromServer {
    /// say, yell, zone, world, party or whisper
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    /// whisper's: the name of the character it's for, as they have it
    #[serde(default, skip_serializing_if = "is_default")]
    pub to: String,
}

/// `server.zone`: The zone and location you're in now, on entering one and whenever either changes: each
/// one's id and name, empty outside every zone or location. Zone chat reaches everyone in the zone, and play
/// names a zone or location as you walk into it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ZoneFromServer {
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub location: String,
    #[serde(default, rename = "locationName", skip_serializing_if = "is_default")]
    pub location_name: String,
}

/// `server.discovered`: Locations you've discovered in this world by walking into them: every one, on
/// entering having discovered any, and then each new one as you walk into it, with its name. Play's map shows
/// the region round each one, and fogs the rest of each zone
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DiscoveredFromServer {
    #[serde(default)]
    pub locations: Vec<String>,
    /// the name of the one just discovered, left out on entering
    #[serde(default, skip_serializing_if = "is_default")]
    pub name: String,
}

/// `server.readText`: A readable you've just read, an item from your bags or a placed object you clicked: its
/// pages to show in a reading window in its look. The game server keeps that you've read it, for the Library
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadTextFromServer {
    /// its key: item:<item id>, or object:<continent>:<object id>
    #[serde(default)]
    pub readable: String,
    /// the id of the item read, for its quest's Accept, or left out for an object
    #[serde(default, skip_serializing_if = "is_default")]
    pub item: String,
    /// the key of the placed object read, as questObjects gives it, for its quest's Accept, sent with quest
    #[serde(default, skip_serializing_if = "is_default")]
    pub object: String,
    /// the type of the placed object read, for play to name it by when it has no label
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: String,
    /// what it's called, the window's title: an item's name, or an object's label, or empty for play to name
    /// it by its kind
    #[serde(default)]
    pub name: String,
    /// its text, the small Markdown readables use (.agents/formats.md, Items): never HTML, and shown only as
    /// words
    #[serde(default)]
    pub text: String,
    /// how its window looks
    #[serde(default)]
    pub look: String,
    /// the quest it starts that you can take now, for Accept under its last page, or left out
    #[serde(default, skip_serializing_if = "is_default")]
    pub quest: String,
}

/// `server.readables`: As you enter or change continent, in a world with readable placed objects, those on
/// your continent: each `{ key, at }`, `at` being `[x, z]`. Clicking one, or the use key ahead of it, sends
/// `useObject` with its key, `read:<object id>`, which reads it within 15 ft of its edge
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadablesFromServer {
    #[serde(default)]
    pub readables: Vec<ReadableSpot>,
}

/// `server.ladders`: As you enter or change continent, in a world with ladders, those on your continent: each
/// `{ key, foot, top }`, its foot's middle and its top's. Clicking one sends `useObject` with its key,
/// `ladder:<placement id or where it stands>`, which climbs it from the end you're within 8 ft of to the
/// other, in 3 seconds
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LaddersFromServer {
    #[serde(default)]
    pub ladders: Vec<LadderSpot>,
}

/// `server.lootables`: As you enter or change continent, in a world with lootable placed objects, those on
/// your continent: each `{ key, at }`, `at` being `[x, z]`. Clicking one sends `openLoot` with its key,
/// loot:<object id>. Whether it holds anything for you now, the server says as you open it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootablesFromServer {
    #[serde(default)]
    pub lootables: Vec<LootableSpot>,
}

/// `server.secrets`: As you enter or change continent, in a world with secrets, those on your continent: each
/// `{ id, at, y, found }`, `at` being `[x, z]`, `y` its height when it has one and `found` whether you've
/// found it. Play shimmers those you haven't, close up. Opening one's loot, or reading one with only text,
/// finds it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SecretsFromServer {
    #[serde(default)]
    pub secrets: Vec<SecretSpot>,
}

/// `server.secretFound`: You've just found a secret on your continent, `id` its placed object's, for the
/// first time
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SecretFoundFromServer {
    #[serde(default)]
    pub id: String,
}

/// `targetMark`: A mark over a target, which the whole party sees: 1 to 9, the kill order; attack, the
/// leader's order to attack it; or skull, cross, star, ring, moon or flame, for players to talk with
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TargetMark {
    #[serde(default)]
    pub mark: String,
    #[serde(default)]
    pub target: i64,
}

/// `server.marks`: The marks over targets your party sees, or you see alone, whole: as you enter or join or
/// leave a party, and whenever one's set or cleared, or its target dies or goes
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MarksFromServer {
    #[serde(default)]
    pub marks: Vec<TargetMark>,
}

/// `server.tavern`: A Tavern's roster, as you ask NPC `npc` who's for hire: its hirelings in order of place,
/// 2 tanks, 2 healers and 4 damage dealers, leaving out a place the World has no one for
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TavernFromServer {
    #[serde(default)]
    pub npc: i64,
    /// the NPC's name
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub hirelings: Vec<TavernHireling>,
}

/// `tavernHireling`: A hireling in a Tavern's roster: its place, its role, its name, and its origin, class
/// and specialization by name
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TavernHireling {
    #[serde(default)]
    pub place: i64,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub specialization: String,
}

/// `server.copies`: Your copies of dungeons, yours or your party's, as you asked or as one's reset, as play's
/// Dungeons window shows them
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CopiesFromServer {
    #[serde(default)]
    pub copies: Vec<ShownCopy>,
}

/// `server.foundSecrets`: The secrets you've found in this world, as you asked, by zone: each zone you've
/// found one in, by name, with how many of its counted secrets you've found
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundSecretsFromServer {
    #[serde(default)]
    pub zones: Vec<FoundZone>,
}

/// `server.library`: Your Library: what you've read that's kept in it, each as the world has it now, and how
/// much of each set it gathers you've read
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryFromServer {
    #[serde(default)]
    pub readables: Vec<LibraryEntry>,
    #[serde(default)]
    pub sets: Vec<LibrarySet>,
}

/// `server.ignores`: Who you ignore, in every world, by name in alphabetical order: on entering, and whenever
/// it changes. The social panel lists them
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IgnoresFromServer {
    #[serde(default)]
    pub names: Vec<String>,
}

/// `server.friends`: Your account's friends, oldest first: on entering, when one comes online, goes offline,
/// changes zone or levels, and when you ask. Friends are asked, answered and removed on the /friends page,
/// not in the game
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FriendsFromServer {
    #[serde(default)]
    pub friends: Vec<FriendRow>,
}

/// `server.gridSpots`: The statuses you've picked for the spots round each party grid cell, as you enter and
/// after you set them
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GridSpotsFromServer {
    #[serde(default)]
    pub spots: Vec<GridSpot>,
}

/// `server.linkstone`: Where the Linkstone you used goes: an empty list when it's connected to nothing. why
/// says why you can't go anywhere by it now, or is empty when you can
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LinkstoneFromServer {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub places: Vec<LinkPlace>,
    #[serde(default)]
    pub why: String,
}

/// `linkPlace`: Somewhere a Linkstone goes: the key of the Linkstone there, what it's called, more about it,
/// such as a dungeon's levels, and why you can't go there now, or empty when you can
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LinkPlace {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub why: String,
}

/// `server.portals`: The portals on your continent that won't have you now, as that changes: every other one
/// will. None are shut as you come to a continent, till it says
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PortalsFromServer {
    #[serde(default)]
    pub shut: Vec<ShutPortal>,
}

/// `shutPortal`: A portal that won't have you: its dungeon, its own id there, and why, as you're told when
/// you walk into it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShutPortal {
    #[serde(default)]
    pub dungeon: String,
    #[serde(default)]
    pub portal: String,
    #[serde(default)]
    pub why: String,
}

/// `gridSpot`: A spot round a party grid cell and the status of yours it shows. spot is top, topRight, right,
/// bottomRight, bottom, bottomLeft or left; color a #rrggbb colour, or empty for the status's own; show dot
/// or number, its seconds left
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GridSpot {
    #[serde(default)]
    pub spot: String,
    #[serde(default)]
    pub status: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub color: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub show: String,
}

/// `server.allies`: Your allies, in every world, oldest first: on entering, when the list changes, when one
/// comes online or goes offline, and when you ask. One who ignores you shows as offline
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AlliesFromServer {
    #[serde(default)]
    pub allies: Vec<AllyRow>,
}

/// `server.mail`: Your mail, open at a mailbox or an NPC that handles it, or with open false, closed, as you
/// walk away or close it: your letters, newest first, after you open it and after each change. A letter's
/// items are at mail:0 and up, and `expiresAt` is when it goes back to whoever sent it, or for one that's
/// come back, is deleted
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MailFromServer {
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub letters: Vec<MailLetter>,
    /// the letter you were writing has just gone
    #[serde(default, skip_serializing_if = "is_default")]
    pub sent: bool,
}

/// `mailLetter`: A letter in your mail: who sent it, by name, what it says, and what's still on it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MailLetter {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub gold: i64,
    #[serde(default)]
    pub items: Vec<ShownItem>,
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub returned: bool,
    #[serde(default, rename = "sentAt")]
    pub sent_at: String,
    #[serde(default, rename = "expiresAt")]
    pub expires_at: String,
    /// from an NPC, such as a quest's reward, so it can't be sent back
    #[serde(default, rename = "fromNpc")]
    pub from_npc: bool,
    /// copper you pay to take its items, cash on delivery, or 0
    #[serde(default)]
    pub cod: i64,
}

/// `server.newMail`: How many unread letters you have: as you enter when you have any, when one arrives, and
/// after you read one
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewMailFromServer {
    #[serde(default)]
    pub unread: i64,
}

/// `server.mailboxes`: As you enter, the mailboxes on your continent, if it has any: each `{ key, at }`, `at`
/// being `[x, z]`. Clicking one, or the use key ahead of it, sends `useObject` with its key
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MailboxesFromServer {
    #[serde(default)]
    pub mailboxes: Vec<Mailbox>,
}

/// `mailbox`: A mailbox: its key for useObject, and where it stands
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mailbox {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub at: [f64; 2],
}

/// `readableSpot`: A readable placed object: its key for useObject, read:<object id>, and where it stands
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadableSpot {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub at: [f64; 2],
}

/// `ladderSpot`: A ladder: its key for useObject, and where its foot's and its top's middles are
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LadderSpot {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub foot: [f64; 3],
    #[serde(default)]
    pub top: [f64; 3],
}

/// `secretSpot`: A secret placed object: its id, where it stands, its height when it has one, as in a cave or
/// on a slab, and whether you've found it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SecretSpot {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default)]
    pub found: bool,
}

/// `lootableSpot`: A lootable placed object: its key for openLoot, loot:<object id>, and where it stands
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootableSpot {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub at: [f64; 2],
}

/// `libraryEntry`: A readable in your Library, as the world has it now
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryEntry {
    /// its key: item:<item id>, or object:<continent>:<object id>
    #[serde(default)]
    pub readable: String,
    /// the name of the zone it's filed under, where an item was first read or where an object stands, or
    /// empty for none
    #[serde(default)]
    pub zone: String,
    /// what it's called: an item's name, or an object's label, or empty for play to name it by its kind
    #[serde(default)]
    pub name: String,
    /// the type of a placed object, for play to name it by when it has no label
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: String,
    /// its Markdown pages
    #[serde(default)]
    pub text: String,
    /// how its window looks
    #[serde(default)]
    pub look: String,
    /// the set it's gathered into, or left out
    #[serde(default, skip_serializing_if = "is_default")]
    pub set: String,
}

/// `shownCopy`: A copy of a dungeon that's yours or your party's: the dungeon by id and name, whether
/// anyone's in it, how many seconds till it expires if no one goes in (0 while someone's in it), and whether
/// it can be reset
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownCopy {
    #[serde(default)]
    pub dungeon: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub occupied: bool,
    #[serde(default)]
    pub expires: f64,
    #[serde(default)]
    pub resettable: bool,
}

/// `foundZone`: A zone you've found secrets in: its name, or empty for none, how many of its counted secrets
/// you've found and how many it has, and the secrets you've found there, as the world has them now
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundZone {
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub found: i64,
    #[serde(default)]
    pub of: i64,
    #[serde(default)]
    pub secrets: Vec<FoundEntry>,
}

/// `foundEntry`: A secret you've found, as the world has it now
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundEntry {
    /// its key, object:<continent>:<object id>
    #[serde(default)]
    pub secret: String,
    /// its placed object's label, or empty for play to name it by its kind
    #[serde(default)]
    pub name: String,
    /// its placed object's type
    #[serde(default)]
    pub kind: String,
    /// whether it counts toward its zone's found and of
    #[serde(default)]
    pub counted: bool,
    /// the items it gave
    #[serde(default)]
    pub items: Vec<FoundItem>,
    /// its text, when it has some, as the Library has it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readable: Option<LibraryEntry>,
}

/// `foundItem`: An item a secret gave: its id, name and quality, and how many
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundItem {
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub count: i64,
}

/// `librarySet`: A Library set you've read some of: its name, how many of it you've read, and how many it
/// gathers
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibrarySet {
    /// the set's name
    #[serde(default)]
    pub name: String,
    /// how many of it you've read
    #[serde(default)]
    pub read: i64,
    /// how many readables it gathers
    #[serde(default)]
    pub of: i64,
}

/// `friendRow`: One of your friends: their handle, your note on them, and the character they're playing, its
/// world, zone and level; or with online false, those when they were last on, and when (seenAt, empty if
/// they've never played). `here` says they're in your world
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FriendRow {
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub character: String,
    #[serde(default)]
    pub world: String,
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub here: bool,
    #[serde(default, rename = "seenAt")]
    pub seen_at: String,
}

/// `allyRow`: An ally: who they are, your note on them, and while they're online, where they are and what
/// they are. world is the world's name, zone the zone's name or empty, and class the class's name or empty
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AllyRow {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub online: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub world: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub zone: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub class: String,
    /// whether they're in your world, so you can invite them to a party
    #[serde(default, skip_serializing_if = "is_default")]
    pub here: bool,
}

/// `server.logOffStopped`: Logging off was called off
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LogOffStoppedFromServer {
    #[serde(default)]
    pub why: String,
}

/// `server.loggedOff`: You're logged off, and the server closes the connection
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LoggedOffFromServer {}

/// `server.loggingOff`: You'll be logged off in this long
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LoggingOffFromServer {
    #[serde(default)]
    pub seconds: f64,
}

/// `server.look`: Someone near you started or stopped looking like something else. Without a `look`, they
/// went back to their own
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LookFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub look: serde_json::Value,
}

/// `server.moved`: Someone near you sent `move` or `heartbeat`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MovedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub r#move: Move,
}

/// `server.pets`: The summons that obey you, as they change: when one comes or goes, or its stance, order or
/// autocast changes
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PetsFromServer {
    #[serde(default)]
    pub pets: Vec<ShownPet>,
}

/// `server.pickClass`: Before `welcome`, to a character that has to choose. Each is `classes/<id>.json` in
/// the world
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PickClassFromServer {
    #[serde(default)]
    pub classes: Vec<String>,
}

/// `server.pong`: The answer to ping
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PongFromServer {}

/// `server.restarting`: The game server restarts in this many seconds, said at 60 and 30 and each of the last
/// 10
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RestartingFromServer {
    #[serde(default)]
    pub r#in: i64,
}

/// `server.queued`: The ability you pressed that waits to fire as soon as it can, or "" once it's fired or
/// given up. A press that's refused only because your global cooldown, cast or the ability's cooldown ends
/// within 400 ms, or because you're short of what it costs, waits up to 2 s. A later press takes its place.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QueuedFromServer {
    #[serde(default)]
    pub ability: String,
}

/// `server.refused`: You can't use that now
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RefusedFromServer {
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub why: String,
}

/// `server.resources`: How much of each resource you have and can hold, by key, at most twice a second
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResourcesFromServer {
    #[serde(default)]
    pub resources: BTreeMap<String, f64>,
    #[serde(default)]
    pub max: BTreeMap<String, f64>,
}

/// `server.graveyards`: As you enter, if the world has graveyards: where ghosts on your continent go, as `{
/// id, name, at }`, `at` standing on the ground, or the spawn point when your continent has none
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GraveyardsFromServer {
    #[serde(default)]
    pub graveyards: Vec<NamedSpot>,
}

/// `server.snapshot`: Once, after `welcome`: everyone near you
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SnapshotFromServer {
    #[serde(default)]
    pub characters: Vec<Character>,
}

/// `server.speed`: How fast you go now, 100 being plain
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpeedFromServer {
    #[serde(default, rename = "movementSpeed")]
    pub movement_speed: f64,
    /// how fast you swim, on top of movementSpeed
    #[serde(default, rename = "swimSpeed")]
    pub swim_speed: f64,
}

/// `server.statusChanged`: The copy of a status that `from` put on `id` has different stacks or time left
/// now. `lasts` is seconds left, or 0 if it stays until removed
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatusChangedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub stacks: i64,
    /// Seconds left, or 0 if it stays until removed
    #[serde(default)]
    pub lasts: f64,
}

/// `server.statusGone`: The copy of a status that `from` put on `id` ran out or something took it off
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatusGoneFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub from: i64,
}

/// `server.statusOn`: A status went on someone near you, or a dummy
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatusOnFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub stacks: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub lasts: f64,
}

/// `server.pushedBack`: Someone was hit while casting: their cast lets go seconds later, or their channel
/// ends seconds sooner
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PushedBackFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub seconds: f64,
}

/// `server.stopped`: Someone's cast or channel ended early
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StoppedFromServer {
    #[serde(default)]
    pub id: i64,
}

/// `server.swung`: Someone near you started an auto-attack swing
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SwungFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub target: i64,
}

/// `server.aggro`: A mob near you is fighting someone else now, 0 for no one
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AggroFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub target: i64,
}

/// `server.targeted`: A player near you targeted someone else now, 0 for no one. A character carries the
/// `target` it has as it comes into view
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TargetedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub target: i64,
}

/// `server.targetable`: Someone near you became targetable or stopped being. A character carries
/// `untargetable` while it can't be
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TargetableFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub targetable: bool,
}

/// `server.stealth`: How someone near you who's stealthed shows changed: seen, or none once they're out of
/// stealth. You get it about yourself too. Someone you stop seeing vanishes, and appears again once you do.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StealthFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub shown: String,
}

/// `server.using`: Someone near you started or stopped using an object, gathering or making something, for as
/// long as it takes, which they're shown doing. You get it about yourself too.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsingFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub using: bool,
}

/// `server.teleport`: The server moved you there. On another continent, the client loads it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TeleportFromServer {
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
}

/// `server.used`: Someone near you started using an ability, with those numbers as `modify` left them:
/// clients play its timeline from this
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub ability: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot: Option<[f64; 3]>,
    #[serde(default)]
    pub gcd: f64,
    /// The ability as it's being used, with what changes it counted.
    #[serde(default, rename = "castTime")]
    pub cast_time: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<Channel>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub cost: Vec<Cost>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub school: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub schools: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub animation: String,
}

/// `server.vanish`: Someone leaves your area, or the game
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VanishFromServer {
    #[serde(default)]
    pub id: i64,
}

/// `server.welcome`: Once, on entering
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WelcomeFromServer {
    #[serde(default)]
    pub you: Character,
    #[serde(default)]
    pub layer: i64,
    #[serde(default)]
    pub day: DayClock,
}

/// `client.moveItem`: You move what's at `from` to `to`: wearing it, taking it off, or moving it in your
/// backpack. What's at `to` goes back to `from`, and the same items stack. `count` moves that many of a stack
/// to an empty backpack slot.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MoveItemFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    /// an equipment slot (head, neck, shoulders, back, chest, wrists, hands, waist, legs, feet, finger1,
    /// finger2, trinket1, trinket2, mainHand or offHand), or a carried slot, bag:0 and up (the backpack's 20,
    /// then each bag's), or a bag slot, bags:0 to bags:3
    #[serde(default)]
    pub from: String,
    /// an equipment slot (head, neck, shoulders, back, chest, wrists, hands, waist, legs, feet, finger1,
    /// finger2, trinket1, trinket2, mainHand or offHand), or a carried slot, bag:0 and up (the backpack's 20,
    /// then each bag's), or a bag slot, bags:0 to bags:3
    #[serde(default)]
    pub to: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub count: i64,
}

/// `client.destroyItem`: You destroy what's in `slot`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DestroyItemFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    /// an equipment slot (head, neck, shoulders, back, chest, wrists, hands, waist, legs, feet, finger1,
    /// finger2, trinket1, trinket2, mainHand or offHand), or a carried slot, bag:0 and up (the backpack's 20,
    /// then each bag's), or a bag slot, bags:0 to bags:3
    #[serde(default)]
    pub slot: String,
}

/// `server.inventory`: What you're wearing and carrying, and your gold in copper: after you enter and
/// whenever it changes
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InventoryFromServer {
    #[serde(default)]
    pub items: Vec<ShownItem>,
    #[serde(default)]
    pub gold: i64,
}

/// `client.openLoot`: You open a body `id` to see what it and the bodies within 45 ft of it hold for you, or
/// with `key`, a lootable placed object from `lootables`, what it holds for you, within 20 ft of its edge
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenLootFromClient {
    #[serde(default, skip_serializing_if = "is_default")]
    pub id: i64,
    /// a lootable placed object's key, loot:<object id>, instead of a body's id
    #[serde(default, skip_serializing_if = "is_default")]
    pub key: String,
}

/// `client.takeLoot`: You take something from the bodies you opened, `id` the first, or from the placed
/// object `key`, into your backpack
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TakeLootFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub id: i64,
    /// a lootable placed object's key, loot:<object id>, instead of a body's id
    #[serde(default, skip_serializing_if = "is_default")]
    pub key: String,
    /// gold, a loot slot loot:0 and up, or all
    #[serde(default)]
    pub slot: String,
}

/// `server.asking`: The server is starting on the request the client numbered `ask`: what it sends from here
/// to that request's `answered` is what came of it, along with anything else that happened meanwhile
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AskingFromServer {
    #[serde(default)]
    pub ask: i64,
}

/// `server.answered`: The server is done with the request the client numbered `ask`, and has sent what came
/// of it. `refused` says it didn't do it, and the log says why
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AnsweredFromServer {
    #[serde(default)]
    pub ask: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub refused: bool,
}

/// `server.lootable`: Body `id`, or with `key` a placed object (and `id` 0), holds something for you, or with
/// has false, no longer does
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootableFromServer {
    #[serde(default)]
    pub id: i64,
    /// a lootable placed object's key, loot:<object id>
    #[serde(default, skip_serializing_if = "is_default")]
    pub key: String,
    #[serde(default)]
    pub has: bool,
}

/// `server.loot`: What the bodies you opened, or the placed object `key` (and `id` 0), hold for you, and
/// their gold in copper, `id` being the first still holding something: when you open them and after you take
/// something, if anything's left. Each item's `at` is a loot slot, loot:0 and up.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootFromServer {
    #[serde(default)]
    pub id: i64,
    /// the placed object's key, loot:<object id>, when it's one
    #[serde(default, skip_serializing_if = "is_default")]
    pub key: String,
    #[serde(default)]
    pub items: Vec<ShownItem>,
    #[serde(default)]
    pub gold: i64,
}

/// `client.useItem`: You use what's in `slot`: the ability its `use` names, on `target` when it's used on
/// someone, spending one if it's `consumed`. An item that starts a quest shows you the quest instead.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UseItemFromClient {
    /// a carried slot, bag:0 and up
    #[serde(default)]
    pub slot: String,
    /// who to use it on, your target; left out, or for an item used on yourself, it's you
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: i64,
}

/// `client.talk`: You talk to NPC `id`, from within 20 ft, or with `id` 0 stop talking
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TalkFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
}

/// `client.talkDo`: You ask NPC `id`, which you're talking to, to do what a choice of its talk does: open its
/// shop (vendor) or its training (train), open your mail, make it your home, show a Tavern's hirelings, or
/// restore you, which only an NPC whose dialogue has a choice that restores does
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TalkDoFromClient {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub r#do: String,
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
}

/// `client.hire`: You hire the hireling in place `place` of the roster of Tavern `npc`, near you, into the
/// party you lead, or into one you start with it. Any number of parties can hire the same hireling, each its
/// own copy
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HireFromClient {
    #[serde(default)]
    pub npc: i64,
    #[serde(default)]
    pub place: i64,
}

/// `client.dismiss`: You dismiss hireling `id` from the party you lead
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DismissFromClient {
    #[serde(default)]
    pub id: i64,
}

/// `client.hireling`: You order hireling `id` in the party you lead. follow: it follows you again. stop: it
/// stands where it is and fights nothing. goThere: it goes to `spot` and waits there, fighting from it. use:
/// it goes to the object `key`, standing at `spot`, uses it once and waits by it. attack: it attacks mob
/// `target`, whatever the marks say, or with target 0 goes back to the party's. cc: its symbol goes over mob
/// `target`, which it keeps crowd-controlled. revive: dead in the dungeon you're in, it's brought back for
/// coin
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HirelingFromClient {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub order: String,
    /// where goThere sends it, or where the object use names stands
    #[serde(default)]
    pub spot: [f64; 3],
    /// the object use has it use, as useObject names it
    #[serde(default, skip_serializing_if = "is_default")]
    pub key: String,
    /// the mob attack or cc picks
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: i64,
}

/// `server.dialogue`: The placed object `object` you're dealing with shows you its quests, with `npc` 0. Play
/// walks an NPC's talk itself, from its `talk`, so `text` and `choices` are empty
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DialogueFromServer {
    #[serde(default)]
    pub npc: i64,
    /// the key of the placed object you're dealing with instead, with npc 0; empty for an NPC
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub choices: Vec<String>,
    /// the quests it has for you, shown above choices
    #[serde(default)]
    pub quests: Vec<NpcQuest>,
}

/// `server.dialogueEnd`: Your talk with NPC `npc` is over: you said goodbye, walked off, or it was cut short
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DialogueEndFromServer {
    #[serde(default)]
    pub npc: i64,
}

/// `client.buy`: You buy what's at `slot` from vendor `id`, which you're talking to and has its shop open:
/// `count` of it, 1 by default, at its price each
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuyFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    /// a vendor slot, vendor:0 and up
    #[serde(default)]
    pub slot: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub count: i64,
}

/// `client.repair`: Vendor `id`, which you're talking to and has its shop open, and repairs, mends the
/// durability your gear has lost: what's at `slot`, or everything you wear and carry, for what `repairCost`
/// says
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RepairFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    /// an equipment slot or carried slot; left out, everything
    #[serde(default, skip_serializing_if = "is_default")]
    pub slot: String,
}

/// `client.sell`: You sell what's at backpack `slot` to vendor `id`, which you're talking to and has its shop
/// open: the whole stack, for a quarter of its price each. With `slot` junk, you sell every poor item in your
/// backpack
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SellFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    /// a carried slot, bag:0 and up, or junk
    #[serde(default)]
    pub slot: String,
}

/// `client.sortBags`: You sort what you carry: stacks of the same item join, and everything goes in order by
/// kind, then quality and item level, highest first, then name, from the backpack's first slot on
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SortBagsFromClient {}

/// `client.allies`: You ask for your allies as they are now, as the social panel shows them. The server
/// answers with `allies`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AlliesFromClient {}

/// `client.friends`: You ask for your friends as they are now, as the social panel shows them, which also
/// reads them again from your account. The server answers with `friends`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FriendsFromClient {}

/// `client.gridSpots`: You set the statuses shown in the spots round each party grid cell, all of them at
/// once, up to 7. The server keeps them on your character and answers with `gridSpots`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GridSpotsFromClient {
    #[serde(default)]
    pub spots: Vec<GridSpot>,
}

/// `client.sendMail`: You send a letter from the mail you have open, to a character in this world by name: a
/// subject, a body, copper, and the items in your bags at `items`, up to 12, which leave your bags. With
/// `cod`, the letter carries no copper and asks that much for its items, cash on delivery. Postage is 30
/// copper, and 30 more for each item after the first. The server answers in the log, and with `mail`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SendMailFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub gold: i64,
    #[serde(default)]
    pub items: Vec<String>,
    /// copper the recipient pays to take its items, cash on delivery; it needs items, and no gold
    #[serde(default, skip_serializing_if = "is_default")]
    pub cod: i64,
}

/// `client.takeMail`: You take from letter `id` in the mail you have open: `gold`, an item at `mail:N`, or
/// `all`, which stops at the first item that doesn't fit. The server answers with `mail`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TakeMailFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub take: String,
}

/// `client.mailLetter`: You do something with letter `id` in the mail you have open: `read` marks it read,
/// `pay` pays what it asks cash on delivery, `return` sends it back to whoever sent it, with what's on it,
/// and `delete` deletes it once nothing's on it. The server answers with `mail`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MailLetterFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub r#do: String,
}

/// `client.closeMail`: You close your mail
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CloseMailFromClient {}

/// `client.train`: You learn from the trainer `id`, from its training window: a rank of its profession by the
/// rank's name, or one of its recipes by the recipe's id. The first rank makes the profession yours, and each
/// after raises the most skill it can have. The server answers with `professions` and `trainer`, or logs why
/// not
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrainFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub rank: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub recipe: String,
}

/// `client.unlearn`: You give up a profession, with its skill and the recipes it knows, for good
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UnlearnFromClient {
    #[serde(default)]
    pub profession: String,
}

/// `client.craftOpen`: You open the crafting window of a profession you have, by its id, or close it with an
/// empty one. The server answers with `crafting`, and sends it again as your bags or skill change while it's
/// open
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftOpenFromClient {
    #[serde(default)]
    pub profession: String,
}

/// `client.craft`: You make `count` of a recipe you know, `<profession>/<recipe id>`, one after another, each
/// taking the recipe's time, or break down the gear at `slot` with a recipe that breaks gear down. Moving
/// stops it. The server says why not in the log
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftFromClient {
    #[serde(default)]
    pub recipe: String,
    #[serde(default)]
    pub count: i64,
    /// for a recipe that breaks gear down, the carried slot, bag:0 and up, of the gear; it breaks down one
    #[serde(default, skip_serializing_if = "is_default")]
    pub slot: String,
}

/// `server.vendor`: NPC `npc` opens its shop to you: what it sells, each with its `at` a vendor slot,
/// vendor:0 and up, and its price, and whether it repairs
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VendorFromServer {
    #[serde(default)]
    pub npc: i64,
    #[serde(default)]
    pub items: Vec<ShownItem>,
    /// it mends gear's durability
    #[serde(default, skip_serializing_if = "is_default")]
    pub repairs: bool,
}

/// `server.professions`: The professions you have in this world, on entering when you have any and whenever
/// they change
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfessionsFromServer {
    #[serde(default)]
    pub professions: Vec<ShownProfession>,
}

/// `server.trainer`: NPC `npc` opens its training to you: the profession it trains, your skill in it (0
/// without it), the ranks it teaches, and the recipes it teaches for a cost
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrainerFromServer {
    #[serde(default)]
    pub npc: i64,
    #[serde(default)]
    pub profession: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub ranks: Vec<TrainerRank>,
    #[serde(default)]
    pub recipes: Vec<TrainerRecipe>,
}

/// `server.crafting`: The crafting window of one of your professions: its name, your skill and the most your
/// rank allows, the recipes you know, and your moments of inspiration for those that cost one
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftingFromServer {
    #[serde(default)]
    pub profession: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub max: i64,
    #[serde(default)]
    pub recipes: Vec<CraftRecipe>,
    /// the moments of inspiration you have for this profession
    #[serde(default)]
    pub inspiration: i64,
    /// the most you can hold
    #[serde(default, rename = "inspirationMax")]
    pub inspiration_max: i64,
    /// seconds till the next comes, 0 while you hold the most
    #[serde(default, rename = "nextInspiration")]
    pub next_inspiration: f64,
}

/// `npcQuest`: A quest an NPC has for you. state: offer, it'll give it to you; active, you're on it and
/// haven't finished; ready, you can hand it in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcQuest {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub state: String,
}

/// `questObjective`: An objective as you see it: how many you have of how many it needs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestObjective {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub have: i64,
    #[serde(default)]
    pub need: i64,
}

/// `questMail`: What a quest sends you by mail as you hand it in: who from, its copper and items, and how
/// many seconds after it comes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMail {
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub money: i64,
    #[serde(default)]
    pub items: Vec<ShownItem>,
    #[serde(default)]
    pub delay: i64,
}

/// `questEntry`: A quest you're on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub objectives: Vec<QuestObjective>,
    /// the copper handing it in takes, or 0
    #[serde(default)]
    pub cost: i64,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub text: String,
    /// the name of who takes it, or empty when they aren't known
    #[serde(default, rename = "turnIn")]
    pub turn_in: String,
    /// the type of the placed object that takes it, or empty when an NPC does
    #[serde(default, rename = "turnInObject")]
    pub turn_in_object: String,
    /// the experience it pays you, or 0 at the level cap
    #[serde(default)]
    pub xp: i64,
    /// the copper it pays you
    #[serde(default)]
    pub money: i64,
    #[serde(default)]
    pub items: Vec<ShownItem>,
    #[serde(default)]
    pub choice: Vec<ShownItem>,
    /// what it sends you by mail, if anything
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<QuestMail>,
    /// the id of its zone, or empty when it has none
    #[serde(default)]
    pub zone: String,
    #[serde(default, rename = "zoneName")]
    pub zone_name: String,
    #[serde(default)]
    pub map: QuestMap,
    /// seconds left to hand it in before it fails, as this was sent; 0 for no limit, or once it's failed
    #[serde(default, rename = "timeLeft")]
    pub time_left: f64,
    #[serde(default)]
    pub failed: bool,
    /// what handing it in does to your standing with factions
    #[serde(default, skip_serializing_if = "is_default")]
    pub reputation: Vec<ShownStandingReward>,
}

/// `ware`: A vendor's item as its shop shows it to no one in particular, and what play needs to show it to
/// you: the standing it needs, the profession whose skill it needs, and the recipe it teaches
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ware {
    #[serde(default)]
    pub item: ShownItem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<NeedStanding>,
    /// the id of the profession requiresProfession names
    #[serde(default, skip_serializing_if = "is_default")]
    pub profession: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teaches: Option<RecipeNeed>,
}

/// `needStanding`: A standing with a faction something needs, as words, such as Friendly with the Wardens,
/// and `start`, the standing you have with that faction before you meet it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NeedStanding {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub faction: String,
    #[serde(default)]
    pub standing: String,
    #[serde(default)]
    pub start: String,
}

/// `recipeNeed`: What learning a recipe takes: its profession's id, the recipe's id, its cost from a trainer,
/// if it has one, and the standing it needs
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RecipeNeed {
    #[serde(default)]
    pub profession: String,
    #[serde(default)]
    pub recipe: String,
    #[serde(default)]
    pub learn: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<NeedStanding>,
}

/// `npcTraining`: What a trainer teaches, for play to show you: its profession's name and kind, all its
/// ranks, as what you know counts by them, and the recipes it teaches for a cost
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcTraining {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub ranks: Vec<TrainingRank>,
    #[serde(default)]
    pub recipes: Vec<RecipeNeedNamed>,
}

/// `trainingRank`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrainingRank {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub max: i64,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub cost: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<NeedStanding>,
}

/// `recipeNeedNamed`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RecipeNeedNamed {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub learn: i64,
    #[serde(default)]
    pub cost: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<NeedStanding>,
}

/// `npcTalk`: What play needs to talk to an NPC itself: the dialogue it walks, what it says with none, and
/// what it offers
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcTalk {
    /// the id of its dialogue, dialogues/<id>.json in the world
    #[serde(default, skip_serializing_if = "is_default")]
    pub dialogue: String,
    /// its kind's says, one of which it says at random with no dialogue
    #[serde(default, skip_serializing_if = "is_default")]
    pub says: Vec<String>,
    /// what it offers with no dialogue, as your choices: its shop, its training, your mail, making it your
    /// home, a Tavern's hirelings
    #[serde(default, skip_serializing_if = "is_default")]
    pub offers: Vec<NpcOffer>,
    /// a vendor's stock, by item id, in its shop's order
    #[serde(default, skip_serializing_if = "is_default")]
    pub sells: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub repairs: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trains: Option<NpcTrains>,
    /// the faction whose standing sets its prices
    #[serde(default, skip_serializing_if = "is_default")]
    pub faction: String,
    /// the standing you have with its faction before you meet it
    #[serde(default, rename = "factionStart", skip_serializing_if = "is_default")]
    pub faction_start: String,
    /// a vendor's shop, each at its vendor slot, as `vendor` sends it, but for no one in particular
    #[serde(default, skip_serializing_if = "is_default")]
    pub wares: Vec<Ware>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub training: Option<NpcTraining>,
}

/// `npcOffer`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcOffer {
    #[serde(default)]
    pub r#do: String,
    #[serde(default)]
    pub text: String,
}

/// `npcTrains`: The profession a trainer teaches, and the index of the last rank it teaches
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcTrains {
    #[serde(default)]
    pub profession: String,
    #[serde(default, rename = "upTo")]
    pub up_to: i64,
}

/// `questMark`: What an NPC shows over its head for you: offer, it has a quest for you; active, you're on one
/// it takes; ready, you can hand one in. repeat and repeatReady are offer and ready for a repeatable quest
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMark {
    #[serde(default)]
    pub npc: i64,
    #[serde(default)]
    pub mark: String,
    /// what it has for you, ready first, then new, then those under way, by name: what its talk shows above
    /// your choices
    #[serde(default, skip_serializing_if = "is_default")]
    pub quests: Vec<NpcQuest>,
    /// where it stands, for the maps: the continent, and at, x and z in feet
    #[serde(default, skip_serializing_if = "is_default")]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 2],
}

/// `client.questOpen`: You ask NPC `id`, who you're talking to, about quest `quest`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestOpenFromClient {
    #[serde(default)]
    pub id: i64,
    /// the key of a placed object you're dealing with instead of an NPC, with id 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub object: String,
    /// the id of an item in your bags that starts the quest, with id 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub item: String,
    #[serde(default)]
    pub quest: String,
}

/// `client.questAccept`: You take quest `quest` from NPC `id`, who you're talking to
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestAcceptFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    /// the key of a placed object you're dealing with instead of an NPC, with id 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub object: String,
    /// the id of an item in your bags that starts the quest, with id 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub item: String,
    #[serde(default)]
    pub quest: String,
}

/// `client.questHandIn`: You hand quest `quest` in to NPC `id`, who you're talking to, taking reward `choice`
/// of its choice, counted from 0
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestHandInFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub id: i64,
    /// the key of a placed object you're dealing with instead of an NPC, with id 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub object: String,
    /// the id of an item in your bags that starts the quest, with id 0
    #[serde(default, skip_serializing_if = "is_default")]
    pub item: String,
    #[serde(default)]
    pub quest: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub choice: i64,
}

/// `client.questAbandon`: You give up quest `quest`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestAbandonFromClient {
    /// the client's number for this request, when it shows what comes of it before the server answers,
    /// counting up from 1. The server says `asking` with it as it starts on the request and `answered` once
    /// it's done
    #[serde(default, skip_serializing_if = "is_default")]
    pub ask: i64,
    #[serde(default)]
    pub quest: String,
}

/// `server.quest`: What NPC `npc` says about quest `id`, as you ask about it. state is as in dialogue's
/// quests
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestFromServer {
    #[serde(default)]
    pub npc: i64,
    /// the key of the placed object that gives or takes it instead, with npc 0
    #[serde(default)]
    pub object: String,
    /// the id of the item in your bags that starts it instead, with npc 0
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub objectives: Vec<QuestObjective>,
    /// the copper handing it in takes, or 0
    #[serde(default)]
    pub cost: i64,
    /// the experience it pays you, or 0 at the level cap
    #[serde(default)]
    pub xp: i64,
    /// the copper it pays you
    #[serde(default)]
    pub money: i64,
    #[serde(default)]
    pub items: Vec<ShownItem>,
    #[serde(default)]
    pub choice: Vec<ShownItem>,
    /// what it sends you by mail, if anything
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<QuestMail>,
    /// what handing it in does to your standing with factions
    #[serde(default, skip_serializing_if = "is_default")]
    pub reputation: Vec<ShownStandingReward>,
}

/// `server.questMoment`: A moment to show as one of your objectives is done: its `doneText`, under the
/// quest's name
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMomentFromServer {
    #[serde(default)]
    pub quest: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
}

/// `server.questLog`: The quests you're on, whole, as you enter and whenever one changes
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestLogFromServer {
    #[serde(default)]
    pub quests: Vec<QuestEntry>,
    /// the ids of the quests you've finished, at least once for a repeatable one, which dialogue's `when`
    /// asks about
    #[serde(default, skip_serializing_if = "is_default")]
    pub finished: Vec<String>,
}

/// `server.questMarks`: What each NPC shows over its head for you, whole, as you enter and whenever it
/// changes. An NPC not listed shows nothing
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMarksFromServer {
    #[serde(default)]
    pub marks: Vec<QuestMark>,
}

/// `questObject`: A placed object you can use for a quest you're on. key is what useObject names it by; time
/// is how many seconds using it takes, 0 for instant; reach is how near its middle, across the ground, you
/// have to be to use it, ft
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestObject {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub at: [f64; 2],
    #[serde(default)]
    pub time: f64,
    #[serde(default)]
    pub label: String,
    /// it's for an objective that lights it, so play draws its light out until you've used it
    #[serde(default, skip_serializing_if = "is_default")]
    pub unlit: bool,
    #[serde(default)]
    pub reach: f64,
    /// for an object that gives or takes quests, what it has for you, as a quest mark's, which play shows the
    /// moment you click it
    #[serde(default, skip_serializing_if = "is_default")]
    pub quests: Vec<NpcQuest>,
}

/// `poolObject`: One of a quest's own objects that you see while you're on it, drawn where a placed object
/// would be: key is what useObject names it by, and y, yaw, scale and colors are as a placed object's
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PoolObject {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub scale: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub colors: serde_json::Value,
}

/// `client.travel`: You go from the Linkstone with key `from`, which you're by, to the one with key `to`,
/// which it's connected to
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TravelFromClient {
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
}

/// `client.useObject`: You use the placed object named `key` in questObjects, gather the node named `key` in
/// nodes, skin body <id> with key skin:<id>, or ask where a Linkstone goes with key linkstone:<name>
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UseObjectFromClient {
    #[serde(default)]
    pub key: String,
}

/// `client.copies`: You ask for your copies of dungeons, as play's Dungeons window shows them. The server
/// answers with `copies`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CopiesFromClient {}

/// `client.resetCopy`: You reset your copy of dungeon `dungeon`, so the next time you go in it's a fresh one.
/// Refused while anyone's in it, or if the dungeon's copies can't be reset. The server answers with `copies`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResetCopyFromClient {
    #[serde(default)]
    pub dungeon: String,
}

/// `client.mark`: You put mark `mark` over `target`, moving it off any other target, and replacing the mark
/// it had. An empty mark clears the target's mark, and an empty mark on target 0 clears them all. Only the
/// party's leader can set attack. The server answers your party with `marks`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MarkFromClient {
    #[serde(default)]
    pub target: i64,
    #[serde(default)]
    pub mark: String,
}

/// `client.foundSecrets`: You ask for the secrets you've found, as play's Secrets found window shows them.
/// The server answers with `foundSecrets`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundSecretsFromClient {}

/// `client.library`: You ask for your Library, as play's Library window shows it. The server answers with
/// `library`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryFromClient {}

/// `server.questObjects`: The placed objects you can use for your quests and the quests' own objects you see,
/// whole, when they change
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestObjectsFromServer {
    #[serde(default)]
    pub objects: Vec<QuestObject>,
    #[serde(default)]
    pub pooled: Vec<PoolObject>,
}

/// `client.reel`: You reel in your line, catching what's biting
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReelFromClient {}

/// `server.fishing`: Your line is in the water, its bobber `at` where it floats, and `bite` true while
/// something's biting; with no `at`, you've stopped fishing
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FishingFromServer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub bite: bool,
}

/// `gatherNode`: A gathering node near you that you haven't gathered: key is what useObject names it by, node
/// its kind and name its name, of `profession`; it's drawn as a placed object of `type` at `at`, on the
/// ground or at `y`. Gathering it takes `time` seconds within `reach` ft of its middle, and `need` skill
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GatherNode {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub profession: String,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default)]
    pub reach: f64,
    #[serde(default)]
    pub time: f64,
    #[serde(default)]
    pub need: i64,
    /// a status you have reveals its profession's nodes this far off (Stonesense), so the map marks it
    #[serde(default, skip_serializing_if = "is_default")]
    pub revealed: bool,
}

/// `server.nodes`: The gathering nodes near you that you haven't gathered, whole, when they change or you
/// move to another tile
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NodesFromServer {
    #[serde(default)]
    pub nodes: Vec<GatherNode>,
}

/// `server.skinnable`: Body `id` can be skinned, or with has false, no longer can
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SkinnableFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub has: bool,
}

/// `server.objectUsing`: You're using an object, or crafting, for `time` seconds, shown as `label`. time 0:
/// you've stopped
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ObjectUsingFromServer {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub time: f64,
}

/// `server.learned`: the byQuest abilities you know (quests have taught you, or no quest teaches), whole, as
/// you enter if you have any and when you learn one
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LearnedFromServer {
    #[serde(default)]
    pub abilities: Vec<String>,
}

/// `questMap`: Where the map shows a quest: its areas of interest, and the spots where it's given and handed
/// in
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMap {
    #[serde(default)]
    pub areas: Vec<QuestMapArea>,
    #[serde(default)]
    pub spots: Vec<QuestMapSpot>,
}

/// `questMapArea`: An area of interest: a polygon of [x, z] in continent feet, which the map draws smoothed
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMapArea {
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub points: Vec<Vec<f64>>,
}

/// `questMapSpot`: Where a quest is given or handed in
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestMapSpot {
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: Vec<f64>,
    #[serde(default)]
    pub kind: String,
}

/// `shownProfession`: A profession you have: its name, whether it's `primary` or `secondary`, your skill in
/// it, the rank you're trained to and the most skill that rank allows, and the ids of the recipes you know
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownProfession {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    /// where it gathers from, for a gathering profession
    #[serde(default, skip_serializing_if = "is_default")]
    pub gathers: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub max: i64,
    #[serde(default)]
    pub rank: String,
    #[serde(default)]
    pub recipes: Vec<String>,
    /// the skill your knacks add in it, which counts toward learning recipes
    #[serde(default, skip_serializing_if = "is_default")]
    pub knack: i64,
}

/// `dayClock`: The game server's time of day: `at`, the days since its clock began, the fraction the time of
/// day, and `length`, a day and night's length in seconds, for the client to run the clock on from
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DayClock {
    #[serde(default)]
    pub at: f64,
    #[serde(default)]
    pub length: i64,
}

/// `trainerRank`: A rank a trainer teaches: its name, the most skill it allows, the character level and
/// copper it takes, whether you have it, why you can't learn it yet, empty when you can, and what's in the
/// way
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrainerRank {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub max: i64,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub cost: i64,
    #[serde(default)]
    pub known: bool,
    #[serde(default)]
    pub why: String,
    /// what stops you learning it: your level, its cost, or something else, such as an earlier rank or your
    /// skill, or empty when you can or know it
    #[serde(default, rename = "blockedBy")]
    pub blocked_by: String,
}

/// `trainerRecipe`: A recipe a trainer teaches: its id, its name, the skill and copper it takes, whether you
/// know it, why you can't learn it yet, empty when you can, and what's in the way
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrainerRecipe {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub learn: i64,
    #[serde(default)]
    pub cost: i64,
    #[serde(default)]
    pub known: bool,
    #[serde(default)]
    pub why: String,
    /// what stops you learning it: your skill, its cost, or something else, such as not having the
    /// profession, or empty when you can or know it
    #[serde(default, rename = "blockedBy")]
    pub blocked_by: String,
}

/// `craftRecipe`: A recipe you know, in the crafting window: its id, name, and what it makes, its `color` for
/// the skill it gives (orange, yellow, green or gray), its reagents, its tool and station, and how many you
/// could make now
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftRecipe {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub makes: i64,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub reagents: Vec<CraftReagent>,
    /// the tool's name, empty without one
    #[serde(default)]
    pub tool: String,
    #[serde(default, rename = "toolHave")]
    pub tool_have: bool,
    /// the station's tag, empty without one
    #[serde(default)]
    pub station: String,
    #[serde(default, rename = "stationNear")]
    pub station_near: bool,
    #[serde(default)]
    pub can: i64,
    /// it breaks gear down rather than making an item
    #[serde(default, rename = "breaksDown", skip_serializing_if = "is_default")]
    pub breaks_down: bool,
    /// for a recipe that breaks gear down, the gear in your backpack it can break down
    #[serde(default, skip_serializing_if = "is_default")]
    pub breaks: Vec<CraftBreak>,
    /// making it costs a moment of inspiration
    #[serde(default, skip_serializing_if = "is_default")]
    pub inspiration: bool,
}

/// `craftBreak`: Gear a recipe can break down: its backpack slot, name, icon and quality, the skill it needs,
/// whether you have it, and its color for the skill it gives
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftBreak {
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub color: String,
}

/// `craftReagent`: A reagent of a recipe: its item's name and icon, how many one takes, and how many you have
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftReagent {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub count: i64,
    #[serde(default)]
    pub have: i64,
}

/// `partyMember`: One of a party's members, in the order they joined.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyMember {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    /// whether they're playing now; members stay in the party while they're away
    #[serde(default)]
    pub online: bool,
    /// a hireling, which follows its party's leader and has a body only inside dungeons; the leader can
    /// dismiss it
    #[serde(default, skip_serializing_if = "is_default")]
    pub hireling: bool,
    /// for a hireling, the symbol mark it keeps crowd-controlled while its party fights, its own in the
    /// party; "" for none
    #[serde(default, skip_serializing_if = "is_default")]
    pub holds: String,
    /// for a hireling, what its leader has it do: stop, goThere or use; "" while it follows
    #[serde(default, skip_serializing_if = "is_default")]
    pub order: String,
    /// for a hireling, the mob its leader told it to attack, or 0 for the party's target
    #[serde(default, skip_serializing_if = "is_default")]
    pub attacking: i64,
    /// for a dead hireling, what reviving it costs in copper; 0 while it's alive
    #[serde(default, rename = "reviveCost", skip_serializing_if = "is_default")]
    pub revive_cost: i64,
}

/// `server.party`: Your party: on entering, and whenever who's in it, who's online or who leads changes. No
/// members means you're in none: you left, were kicked or it broke up
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyFromServer {
    /// the leader's character id, or 0 for no party
    #[serde(default, skip_serializing_if = "is_default")]
    pub leader: i64,
    #[serde(default)]
    pub members: Vec<PartyMember>,
    /// how the party shares loot: free-for-all, round-robin, or group loot, which is round-robin under the
    /// threshold and rolls at and over it
    #[serde(default, skip_serializing_if = "is_default")]
    pub loot: String,
    /// under group loot, the quality items are rolled for at and over
    #[serde(default, skip_serializing_if = "is_default")]
    pub threshold: String,
}

/// `server.partyInvite`: Someone invites you to their party, or to start one with them. Answer with /accept
/// or /decline within `seconds`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyInviteFromServer {
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub seconds: f64,
}

/// `partyResource`: A party member's main resource: the first of their class's that isn't points.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyResource {
    #[serde(default)]
    pub key: String,
    /// the resource's kind, such as mana, rage or energy, which the frame colors it by
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub have: f64,
    #[serde(default)]
    pub max: f64,
}

/// `server.partyStatus`: How a member of your party is: when they come online or join, and then at most twice
/// a second while it changes. The party frames show it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyStatusFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub level: i64,
    /// their class's id, or empty for none
    #[serde(default, skip_serializing_if = "is_default")]
    pub class: String,
    #[serde(default)]
    pub health: f64,
    #[serde(default, rename = "maxHealth")]
    pub max_health: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<PartyResource>,
    /// dead or ghost, or empty while they're alive
    #[serde(default, skip_serializing_if = "is_default")]
    pub death: String,
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
    /// the name of the zone they're in, or empty outside every zone
    #[serde(default, skip_serializing_if = "is_default")]
    pub zone: String,
    /// the number of the layer they're on
    #[serde(default)]
    pub layer: i64,
}

/// `server.lootRoll`: Your party's group loot rolls for an item from a kill: answer with lootRoll within
/// `seconds`, or you pass
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootRollFromServer {
    #[serde(default)]
    pub roll: i64,
    #[serde(default)]
    pub item: ShownItem,
    #[serde(default)]
    pub seconds: f64,
    /// whether you can roll need: you can, unless it's gear you can't equip
    #[serde(default)]
    pub need: bool,
}

/// `server.lootRollEnd`: A roll is over: everyone's answered or its time ran out. A log line says who won
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootRollEndFromServer {
    #[serde(default)]
    pub roll: i64,
}

/// `client.lootRoll`: Your answer to a group loot roll: need, greed or pass. Need beats greed, and the
/// highest roll from 1 to 100 wins among those who chose the same
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootRollFromClient {
    #[serde(default)]
    pub roll: i64,
    #[serde(default)]
    pub want: String,
}

/// `server.newLayer`: You're moving to another layer of the world, to join your party's leader or as yours
/// merges with another. Forget what the server's told you: a welcome and everything after it follow, as after
/// reconnecting
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewLayerFromServer {
    /// the new layer's number
    #[serde(default)]
    pub layer: i64,
}

/// `shownStanding`: Your standing with a reputation faction you've met: the faction, your points with it, 0
/// at the bottom of Neutral, the standing they put you at, and how you keep it in the reputation panel
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownStanding {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub text: String,
    /// the heading it's under in the panel, or empty for Other
    #[serde(default, skip_serializing_if = "is_default")]
    pub group: String,
    #[serde(default)]
    pub points: i64,
    /// the id of the standing the points are at, hated to exalted
    #[serde(default)]
    pub standing: String,
    /// its NPCs can be fought: you set it so, or you're Hostile or worse with it
    #[serde(default, rename = "atWar", skip_serializing_if = "is_default")]
    pub at_war: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub inactive: bool,
    /// shown in place of experience
    #[serde(default, skip_serializing_if = "is_default")]
    pub watched: bool,
    /// it can't be set at war
    #[serde(default, skip_serializing_if = "is_default")]
    pub peaceful: bool,
}

/// `server.flags`: The character flags you have, by id, on entering if you have any and whenever one's given
/// or taken: what placed objects are there for you goes by them
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FlagsFromServer {
    #[serde(default)]
    pub flags: Vec<String>,
}

/// `server.standings`: Your standing with each reputation faction you've met in this world, in the world's
/// order, on entering when you've met any and whenever one's kept differently
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StandingsFromServer {
    #[serde(default)]
    pub standings: Vec<ShownStanding>,
}

/// `server.standing`: Your standing with a faction changed by `gained` points, less for a loss, and `reached`
/// is the standing it moved into, when it moved
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StandingFromServer {
    #[serde(default)]
    pub standing: ShownStanding,
    #[serde(default)]
    pub gained: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub reached: String,
}

/// `client.keepStanding`: You keep a faction you've met differently in the reputation panel: `flag` atWar
/// (its NPCs can be fought; not for a peaceful faction, and always on at Hostile or worse), inactive (it's
/// moved to the bottom) or watched (it shows in place of experience; only one is), `on` or off. The server
/// answers with `standings`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeepStandingFromClient {
    #[serde(default)]
    pub faction: String,
    #[serde(default)]
    pub flag: String,
    #[serde(default)]
    pub on: bool,
}

/// `shownStandingReward`: Standing a quest's hand-in gives with a faction, or takes below 0
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownStandingReward {
    #[serde(default)]
    pub faction: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub amount: i64,
}

/// `server.reaction`: How a mob or NPC of a reputation faction reacts to you now, hostile, neutral or
/// friendly, after your standing with its faction or your war with it changed
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReactionFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub reaction: String,
}

/// `shownStandingNeed`: A standing with a faction an item needs to buy, use or wear, as `text` such as
/// "Honored with Timberfolk", and whether you have it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownStandingNeed {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub ready: bool,
}

/// `server.achievement`: An achievement you've just earned, which play shows as a toast
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AchievementFromServer {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: String,
}

/// `server.achievementsCaughtUp`: How many achievements a check against a new version of the world's
/// achievements just granted you, quietly, all at once
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AchievementsCaughtUpFromServer {
    #[serde(default)]
    pub count: i64,
}

/// `client.achievements`: You ask for the world's achievements as they stand for this character, or with view
/// account, for every character of your account in the world, or with recent, the latest your account's
/// characters in the world earned, newest first. The server answers with `achievements`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AchievementsFromClient {
    /// character, account or recent
    #[serde(default)]
    pub view: String,
}

/// `shownAchievement`: One of the world's achievements as the achievements panel shows it: how much of it's
/// done, have of goal, and when it was earned, and in the account view by whom, left out until it is
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownAchievement {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub have: i64,
    #[serde(default)]
    pub goal: i64,
    #[serde(default, rename = "earnedAt", skip_serializing_if = "is_default")]
    pub earned_at: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub by: String,
    /// the title earning it lets a character pick
    #[serde(default, skip_serializing_if = "is_default")]
    pub title: String,
}

/// `server.achievements`: The world's achievements as they stand for you, in the order the panel lists them,
/// as you asked: for this character, or for every character of your account in the world, an achievement
/// earned if any of them earned it, by the first, and a count as far as the furthest; or for recent, the
/// latest 20 they earned, newest first, which only you see
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AchievementsFromServer {
    /// character, account or recent
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub achievements: Vec<ShownAchievement>,
    /// the achievement whose title you picked, or empty for none
    #[serde(default)]
    pub title: String,
}

/// `server.inspected`: What another player near you shows to anyone, as you asked with /inspect: their name,
/// level, class by name, the title they picked, and what they wear
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InspectedFromServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub level: i64,
    /// their class's name, or empty
    #[serde(default)]
    pub class: String,
    /// the title they picked from an achievement, or empty
    #[serde(default)]
    pub title: String,
    /// what they wear, at its equipment slot, without what only its owner sees: price, sell price, durability
    /// and repair cost
    #[serde(default)]
    pub items: Vec<ShownItem>,
}

/// `client.title`: You pick the title of an achievement you've earned, by its id, or with an empty one, none.
/// The server answers with `achievements`, this character's
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TitleFromClient {
    #[serde(default)]
    pub achievement: String,
}

/// `fightSource`: Damage from one source in a fight: an ability, or `swing` for auto-attacks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FightSource {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub amount: f64,
}

/// `server.fightSummary`: How a fight you were in went, sent as it ends, only when the server runs its combat
/// meter (COMBAT_METER, on dev): its seconds from the first hit to the end, `killed` or `reset`, the damage
/// you took and dealt with their top sources, your health and resources at the start and end, and the seconds
/// since your fight before, 0 for none
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FightSummaryFromServer {
    #[serde(default)]
    pub fight: i64,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub mobs: Vec<String>,
    #[serde(default)]
    pub taken: f64,
    #[serde(default)]
    pub dealt: f64,
    #[serde(default, rename = "takenFrom")]
    pub taken_from: Vec<FightSource>,
    #[serde(default, rename = "dealtWith")]
    pub dealt_with: Vec<FightSource>,
    #[serde(default, rename = "healthStart")]
    pub health_start: f64,
    #[serde(default, rename = "healthEnd")]
    pub health_end: f64,
    #[serde(default, rename = "maxHealth")]
    pub max_health: f64,
    #[serde(default, rename = "resourcesStart")]
    pub resources_start: BTreeMap<String, f64>,
    #[serde(default, rename = "resourcesEnd")]
    pub resources_end: BTreeMap<String, f64>,
    #[serde(default)]
    pub downtime: f64,
}

/// `server.bossFight`: A boss with a boss track near you is fighting: sent as its fight starts and as it goes
/// into each later phase, with the phase it's in, 0 its first, and as the fight ends, `won` as it dies or
/// `wiped` as it resets. The client plays the track in place of the place's music
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BossFightFromServer {
    /// the boss
    #[serde(default)]
    pub id: i64,
    /// its boss track, <package>:<name>
    #[serde(default)]
    pub track: String,
    #[serde(default)]
    pub phase: i64,
    /// how the fight ended, won or wiped, or empty while it goes on
    #[serde(default)]
    pub end: String,
}

/// `fromServer`: A message the game server sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerMessage {
    #[serde(rename = "pickClass")]
    PickClass(PickClassFromServer),
    #[serde(rename = "welcome")]
    Welcome(WelcomeFromServer),
    #[serde(rename = "snapshot")]
    Snapshot(SnapshotFromServer),
    #[serde(rename = "appear")]
    Appear(AppearFromServer),
    #[serde(rename = "vanish")]
    Vanish(VanishFromServer),
    #[serde(rename = "died")]
    Died(DiedFromServer),
    #[serde(rename = "moved")]
    Moved(MovedFromServer),
    #[serde(rename = "statusOn")]
    StatusOn(StatusOnFromServer),
    #[serde(rename = "forced")]
    Forced(ForcedFromServer),
    #[serde(rename = "correct")]
    Correct(CorrectFromServer),
    #[serde(rename = "used")]
    Used(UsedFromServer),
    #[serde(rename = "swung")]
    Swung(SwungFromServer),
    #[serde(rename = "aggro")]
    Aggro(AggroFromServer),
    #[serde(rename = "targeted")]
    Targeted(TargetedFromServer),
    #[serde(rename = "attacking")]
    Attacking(AttackingFromServer),
    #[serde(rename = "stopped")]
    Stopped(StoppedFromServer),
    #[serde(rename = "pushedBack")]
    PushedBack(PushedBackFromServer),
    #[serde(rename = "refused")]
    Refused(RefusedFromServer),
    #[serde(rename = "queued")]
    Queued(QueuedFromServer),
    #[serde(rename = "pong")]
    Pong(PongFromServer),
    #[serde(rename = "restarting")]
    Restarting(RestartingFromServer),
    #[serde(rename = "cooldown")]
    Cooldown(CooldownFromServer),
    #[serde(rename = "lockout")]
    Lockout(LockoutFromServer),
    #[serde(rename = "hit")]
    Hit(HitFromServer),
    #[serde(rename = "breath")]
    Breath(BreathFromServer),
    #[serde(rename = "health")]
    Health(HealthFromServer),
    #[serde(rename = "home")]
    Home(HomeFromServer),
    #[serde(rename = "loggingOff")]
    LoggingOff(LoggingOffFromServer),
    #[serde(rename = "logOffStopped")]
    LogOffStopped(LogOffStoppedFromServer),
    #[serde(rename = "abilityNumbers")]
    AbilityNumbers(AbilityNumbersFromServer),
    #[serde(rename = "path")]
    Path(PathFromServer),
    #[serde(rename = "loggedOff")]
    LoggedOff(LoggedOffFromServer),
    #[serde(rename = "level")]
    Level(LevelFromServer),
    #[serde(rename = "xp")]
    Xp(XpFromServer),
    #[serde(rename = "bars")]
    Bars(BarsFromServer),
    #[serde(rename = "build")]
    Build(BuildFromServer),
    #[serde(rename = "effectArea")]
    EffectArea(EffectAreaFromServer),
    #[serde(rename = "effectAreaGone")]
    EffectAreaGone(EffectAreaGoneFromServer),
    #[serde(rename = "absorb")]
    Absorb(AbsorbFromServer),
    #[serde(rename = "look")]
    Look(LookFromServer),
    #[serde(rename = "gear")]
    Gear(GearFromServer),
    #[serde(rename = "targetable")]
    Targetable(TargetableFromServer),
    #[serde(rename = "stealth")]
    Stealth(StealthFromServer),
    #[serde(rename = "using")]
    Using(UsingFromServer),
    #[serde(rename = "controls")]
    Controls(ControlsFromServer),
    #[serde(rename = "speed")]
    Speed(SpeedFromServer),
    #[serde(rename = "statusChanged")]
    StatusChanged(StatusChangedFromServer),
    #[serde(rename = "statusGone")]
    StatusGone(StatusGoneFromServer),
    #[serde(rename = "resources")]
    Resources(ResourcesFromServer),
    #[serde(rename = "log")]
    Log(LogFromServer),
    #[serde(rename = "chat")]
    Chat(ChatFromServer),
    #[serde(rename = "emote")]
    Emote(EmoteFromServer),
    #[serde(rename = "zone")]
    Zone(ZoneFromServer),
    #[serde(rename = "discovered")]
    Discovered(DiscoveredFromServer),
    #[serde(rename = "readText")]
    ReadText(ReadTextFromServer),
    #[serde(rename = "readables")]
    Readables(ReadablesFromServer),
    #[serde(rename = "ladders")]
    Ladders(LaddersFromServer),
    #[serde(rename = "lootables")]
    Lootables(LootablesFromServer),
    #[serde(rename = "secrets")]
    Secrets(SecretsFromServer),
    #[serde(rename = "secretFound")]
    SecretFound(SecretFoundFromServer),
    #[serde(rename = "library")]
    Library(LibraryFromServer),
    #[serde(rename = "foundSecrets")]
    FoundSecrets(FoundSecretsFromServer),
    #[serde(rename = "copies")]
    Copies(CopiesFromServer),
    #[serde(rename = "marks")]
    Marks(MarksFromServer),
    #[serde(rename = "tavern")]
    Tavern(TavernFromServer),
    #[serde(rename = "ignores")]
    Ignores(IgnoresFromServer),
    #[serde(rename = "allies")]
    Allies(AlliesFromServer),
    #[serde(rename = "friends")]
    Friends(FriendsFromServer),
    #[serde(rename = "gridSpots")]
    GridSpots(GridSpotsFromServer),
    #[serde(rename = "portals")]
    Portals(PortalsFromServer),
    #[serde(rename = "linkstone")]
    Linkstone(LinkstoneFromServer),
    #[serde(rename = "mail")]
    Mail(MailFromServer),
    #[serde(rename = "newMail")]
    NewMail(NewMailFromServer),
    #[serde(rename = "mailboxes")]
    Mailboxes(MailboxesFromServer),
    #[serde(rename = "teleport")]
    Teleport(TeleportFromServer),
    #[serde(rename = "error")]
    Error(ErrorFromServer),
    #[serde(rename = "graveyards")]
    Graveyards(GraveyardsFromServer),
    #[serde(rename = "death")]
    Death(DeathFromServer),
    #[serde(rename = "resurrectOffer")]
    ResurrectOffer(ResurrectOfferFromServer),
    #[serde(rename = "pets")]
    Pets(PetsFromServer),
    #[serde(rename = "inventory")]
    Inventory(InventoryFromServer),
    #[serde(rename = "asking")]
    Asking(AskingFromServer),
    #[serde(rename = "answered")]
    Answered(AnsweredFromServer),
    #[serde(rename = "lootable")]
    Lootable(LootableFromServer),
    #[serde(rename = "loot")]
    Loot(LootFromServer),
    #[serde(rename = "dialogue")]
    Dialogue(DialogueFromServer),
    #[serde(rename = "dialogueEnd")]
    DialogueEnd(DialogueEndFromServer),
    #[serde(rename = "vendor")]
    Vendor(VendorFromServer),
    #[serde(rename = "quest")]
    Quest(QuestFromServer),
    #[serde(rename = "questMoment")]
    QuestMoment(QuestMomentFromServer),
    #[serde(rename = "questLog")]
    QuestLog(QuestLogFromServer),
    #[serde(rename = "questMarks")]
    QuestMarks(QuestMarksFromServer),
    #[serde(rename = "questObjects")]
    QuestObjects(QuestObjectsFromServer),
    #[serde(rename = "objectUsing")]
    ObjectUsing(ObjectUsingFromServer),
    #[serde(rename = "fishing")]
    Fishing(FishingFromServer),
    #[serde(rename = "learned")]
    Learned(LearnedFromServer),
    #[serde(rename = "professions")]
    Professions(ProfessionsFromServer),
    #[serde(rename = "trainer")]
    Trainer(TrainerFromServer),
    #[serde(rename = "crafting")]
    Crafting(CraftingFromServer),
    #[serde(rename = "size")]
    Size(SizeFromServer),
    #[serde(rename = "nodes")]
    Nodes(NodesFromServer),
    #[serde(rename = "skinnable")]
    Skinnable(SkinnableFromServer),
    #[serde(rename = "party")]
    Party(PartyFromServer),
    #[serde(rename = "partyInvite")]
    PartyInvite(PartyInviteFromServer),
    #[serde(rename = "partyStatus")]
    PartyStatus(PartyStatusFromServer),
    #[serde(rename = "lootRoll")]
    LootRoll(LootRollFromServer),
    #[serde(rename = "lootRollEnd")]
    LootRollEnd(LootRollEndFromServer),
    #[serde(rename = "newLayer")]
    NewLayer(NewLayerFromServer),
    #[serde(rename = "standings")]
    Standings(StandingsFromServer),
    #[serde(rename = "flags")]
    Flags(FlagsFromServer),
    #[serde(rename = "standing")]
    Standing(StandingFromServer),
    #[serde(rename = "reaction")]
    Reaction(ReactionFromServer),
    #[serde(rename = "achievement")]
    Achievement(AchievementFromServer),
    #[serde(rename = "achievementsCaughtUp")]
    AchievementsCaughtUp(AchievementsCaughtUpFromServer),
    #[serde(rename = "achievements")]
    Achievements(AchievementsFromServer),
    #[serde(rename = "inspected")]
    Inspected(InspectedFromServer),
    #[serde(rename = "fightSummary")]
    FightSummary(FightSummaryFromServer),
    #[serde(rename = "bossFight")]
    BossFight(BossFightFromServer),
}

/// `fromClient`: A message a client sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMessage {
    #[serde(rename = "pick")]
    Pick(PickFromClient),
    #[serde(rename = "move")]
    Move(MoveFromClient),
    #[serde(rename = "heartbeat")]
    Heartbeat(HeartbeatFromClient),
    #[serde(rename = "ping")]
    Ping(PingFromClient),
    #[serde(rename = "use")]
    Use(UseFromClient),
    #[serde(rename = "bars")]
    Bars(BarsFromClient),
    #[serde(rename = "build")]
    Build(BuildFromClient),
    #[serde(rename = "stop")]
    Stop(StopFromClient),
    #[serde(rename = "logOff")]
    LogOff(LogOffFromClient),
    #[serde(rename = "cancelLogOff")]
    CancelLogOff(CancelLogOffFromClient),
    #[serde(rename = "abilityNumbers")]
    AbilityNumbers(AbilityNumbersFromClient),
    #[serde(rename = "findPath")]
    FindPath(FindPathFromClient),
    #[serde(rename = "attack")]
    Attack(AttackFromClient),
    #[serde(rename = "target")]
    Target(TargetFromClient),
    #[serde(rename = "command")]
    Command(CommandFromClient),
    #[serde(rename = "chat")]
    Chat(ChatFromClient),
    #[serde(rename = "emote")]
    Emote(EmoteFromClient),
    #[serde(rename = "release")]
    Release(ReleaseFromClient),
    #[serde(rename = "resurrect")]
    Resurrect(ResurrectFromClient),
    #[serde(rename = "acceptResurrect")]
    AcceptResurrect(AcceptResurrectFromClient),
    #[serde(rename = "pet")]
    Pet(PetFromClient),
    #[serde(rename = "moveItem")]
    MoveItem(MoveItemFromClient),
    #[serde(rename = "destroyItem")]
    DestroyItem(DestroyItemFromClient),
    #[serde(rename = "useItem")]
    UseItem(UseItemFromClient),
    #[serde(rename = "openLoot")]
    OpenLoot(OpenLootFromClient),
    #[serde(rename = "takeLoot")]
    TakeLoot(TakeLootFromClient),
    #[serde(rename = "talk")]
    Talk(TalkFromClient),
    #[serde(rename = "talkDo")]
    TalkDo(TalkDoFromClient),
    #[serde(rename = "hire")]
    Hire(HireFromClient),
    #[serde(rename = "dismiss")]
    Dismiss(DismissFromClient),
    #[serde(rename = "hireling")]
    Hireling(HirelingFromClient),
    #[serde(rename = "buy")]
    Buy(BuyFromClient),
    #[serde(rename = "repair")]
    Repair(RepairFromClient),
    #[serde(rename = "sell")]
    Sell(SellFromClient),
    #[serde(rename = "sortBags")]
    SortBags(SortBagsFromClient),
    #[serde(rename = "allies")]
    Allies(AlliesFromClient),
    #[serde(rename = "friends")]
    Friends(FriendsFromClient),
    #[serde(rename = "gridSpots")]
    GridSpots(GridSpotsFromClient),
    #[serde(rename = "sendMail")]
    SendMail(SendMailFromClient),
    #[serde(rename = "takeMail")]
    TakeMail(TakeMailFromClient),
    #[serde(rename = "mailLetter")]
    MailLetter(MailLetterFromClient),
    #[serde(rename = "closeMail")]
    CloseMail(CloseMailFromClient),
    #[serde(rename = "questOpen")]
    QuestOpen(QuestOpenFromClient),
    #[serde(rename = "questAccept")]
    QuestAccept(QuestAcceptFromClient),
    #[serde(rename = "questHandIn")]
    QuestHandIn(QuestHandInFromClient),
    #[serde(rename = "questAbandon")]
    QuestAbandon(QuestAbandonFromClient),
    #[serde(rename = "useObject")]
    UseObject(UseObjectFromClient),
    #[serde(rename = "travel")]
    Travel(TravelFromClient),
    #[serde(rename = "library")]
    Library(LibraryFromClient),
    #[serde(rename = "foundSecrets")]
    FoundSecrets(FoundSecretsFromClient),
    #[serde(rename = "copies")]
    Copies(CopiesFromClient),
    #[serde(rename = "resetCopy")]
    ResetCopy(ResetCopyFromClient),
    #[serde(rename = "mark")]
    Mark(MarkFromClient),
    #[serde(rename = "train")]
    Train(TrainFromClient),
    #[serde(rename = "unlearn")]
    Unlearn(UnlearnFromClient),
    #[serde(rename = "craftOpen")]
    CraftOpen(CraftOpenFromClient),
    #[serde(rename = "craft")]
    Craft(CraftFromClient),
    #[serde(rename = "reel")]
    Reel(ReelFromClient),
    #[serde(rename = "lootRoll")]
    LootRoll(LootRollFromClient),
    #[serde(rename = "keepStanding")]
    KeepStanding(KeepStandingFromClient),
    #[serde(rename = "achievements")]
    Achievements(AchievementsFromClient),
    #[serde(rename = "title")]
    Title(TitleFromClient),
}

/// Whether a field holds its type's default, which an optional field leaves out.
#[allow(dead_code)]
fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
