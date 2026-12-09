//! Written by `cargo run -p wanderdelve-codegen`, from schema/internal-api.schema.json. Don't edit it: change
//! the schema.

#![allow(clippy::large_enum_variant)]

use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::collections::BTreeMap;

/// `position`: Where a character was in a world.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Position {
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
}

/// `corpse`: Where a ghost's body lies.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Corpse {
    #[serde(default)]
    pub continent: String,
    #[serde(default)]
    pub at: [f64; 3],
}

/// `death`: A character that's dead: "dead" where it fell, since diedAt, or "ghost", with its body at corpse.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Death {
    #[serde(default)]
    pub state: String,
    #[serde(default, rename = "diedAt")]
    pub died_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpse: Option<Corpse>,
}

/// `status`: A status kept. until is when it runs out, left out for one held until something takes it off.
/// ticks and fired are when each of its periodic effects next ticks and each of its triggers last fired, by
/// their places in the status.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub since: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    #[serde(default)]
    pub stacks: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub uses: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub spent: f64,
    /// the class ability that applied it, whose level curve its ticks follow
    #[serde(default, skip_serializing_if = "is_default")]
    pub ability: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub absorb: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stored: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ticks: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub fired: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub counts: BTreeMap<String, f64>,
}

/// `summon`: A summon that stays, kept to come back with its summoner: which of its class's units it is, the
/// ability that summoned it, whether it obeys, the share of its health it had, and its stance and autocast.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summon {
    #[serde(default)]
    pub unit: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ability: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub obeys: bool,
    #[serde(default)]
    pub health: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stance: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub autocast: Vec<String>,
}

/// `kept`: What the game server keeps of a character between visits, as it stood at `at`: its health, when
/// each spent charge of its abilities comes back, by ability id, and the statuses it had put on itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    #[serde(default)]
    pub at: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub health: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub cooldowns: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub statuses: Option<Vec<Status>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death: Option<Death>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub summons: Vec<Summon>,
}

/// `entry`: What's in an equipment or backpack slot: a written item by id, or gear rolled from a template,
/// how many, the scroll gear was enchanted with, and the durability it's lost.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default, skip_serializing_if = "is_default")]
    pub item: String,
    /// the scroll item, by id, whose enchant the gear has
    #[serde(default, skip_serializing_if = "is_default")]
    pub enchant: String,
    #[serde(default)]
    pub rolled: EntryRolled,
    #[serde(default, skip_serializing_if = "is_default")]
    pub count: i64,
    /// how many points of durability gear has lost
    #[serde(default, skip_serializing_if = "is_default")]
    pub worn: i64,
}

/// `gear`: What a character wears and carries in a world: entries by equipment slot, the backpack's slots in
/// order (null where empty), its bags, gold in copper, and whether it's had its starting gear.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gear {
    #[serde(default)]
    pub equipment: BTreeMap<String, Entry>,
    #[serde(default)]
    pub backpack: Vec<Option<Entry>>,
    /// the 4 bag slots in order, null where empty
    #[serde(default)]
    pub bags: Vec<Option<Bag>>,
    #[serde(default)]
    pub gold: i64,
    #[serde(default, rename = "startingGiven")]
    pub starting_given: bool,
}

/// `character`: A character as it enters a world. origin is null for one made before characters had one, and
/// class is null until it picks one there, and position is null when it hasn't been there. level starts at 1.
/// systemAdmin says its owner has that role.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Character {
    /// the character's own id, which the game server knows it by, so one deleted and made again under the
    /// same persona isn't taken for the one before
    #[serde(default)]
    pub id: i64,
    /// its persona's id, which allies, ignores and guild chat go by
    #[serde(default, rename = "personaId")]
    pub persona_id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub look: serde_json::Value,
    /// the origin it was made as, null for one made before characters had one, which plays as the world's
    /// first
    #[serde(default)]
    pub origin: Option<String>,
    /// which of its origin's spawns it starts at, by its place in the list, or null for the first
    #[serde(default)]
    pub start: Option<i64>,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub xp: i64,
    #[serde(default)]
    pub rested: f64,
    /// it was resting when rested was saved
    #[serde(default)]
    pub resting: bool,
    /// when rested was saved
    #[serde(default, rename = "restedAt")]
    pub rested_at: Option<String>,
    #[serde(default)]
    pub specialization: Option<String>,
    #[serde(default)]
    pub talents: BTreeMap<String, String>,
    #[serde(default)]
    pub bars: Option<Vec<Vec<String>>>,
    #[serde(default, rename = "phoneBars")]
    pub phone_bars: Option<Vec<Vec<String>>>,
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub home: Option<String>,
    #[serde(default)]
    pub kept: Option<Kept>,
    #[serde(default, rename = "systemAdmin")]
    pub system_admin: bool,
    #[serde(default)]
    pub equipment: BTreeMap<String, Entry>,
    #[serde(default)]
    pub backpack: Vec<Option<Entry>>,
    /// the 4 bag slots in order, null where empty
    #[serde(default)]
    pub bags: Vec<Option<Bag>>,
    #[serde(default)]
    pub gold: i64,
    #[serde(default, rename = "startingGiven")]
    pub starting_given: bool,
    #[serde(default)]
    pub quests: Vec<QuestProgress>,
    /// the characters it ignores, in every world, oldest first
    #[serde(default)]
    pub ignores: Vec<Ignored>,
    /// the characters it keeps as allies, in every world, oldest first
    #[serde(default)]
    pub allies: Vec<Ally>,
    /// the world's name, as players see it
    #[serde(default, rename = "worldName")]
    pub world_name: String,
    /// how many unread letters it has in this world
    #[serde(default, rename = "unreadLetters")]
    pub unread_letters: i64,
    /// the professions it has in this world
    #[serde(default)]
    pub professions: Vec<KnownProfession>,
    /// the ids of the locations it has discovered in this world by walking into them, in order; play's map
    /// shows the region round each
    #[serde(default)]
    pub discovered: Vec<String>,
    /// the readables it has read in this world, each with the zone it first read it in, oldest first; play's
    /// Library shows those that are in it
    #[serde(default)]
    pub read: Vec<ReadText>,
    /// the lootable placed objects it has looted in this world, each with when it last looted it; the game
    /// server works out from each one's refill whether it's full again
    #[serde(default)]
    pub looted: Vec<LootedObject>,
    /// the secrets it has found in this world, each with the zone it found it in, oldest first; play's
    /// Secrets found shows them, with what each gave and says from the world
    #[serde(default)]
    pub found: Vec<FoundSecret>,
    /// its standing with each reputation faction it has met in this world, by faction id
    #[serde(default)]
    pub standings: Vec<Standing>,
    /// its account's id
    #[serde(default, rename = "userId")]
    pub user_id: i64,
    /// its account's handle, or empty without one
    #[serde(default)]
    pub handle: String,
    /// the achievements it has earned or is counting toward in this world, one each
    #[serde(default)]
    pub achievements: Vec<AchievementProgress>,
    /// the version of the world's achievements it was last checked against, empty before it ever was
    #[serde(default, rename = "achievementsVersion")]
    pub achievements_version: String,
    /// the id of the achievement whose title it picked in this world, or empty for none
    #[serde(default)]
    pub title: String,
    /// the statuses it picked for the spots round each party grid cell
    #[serde(default, rename = "gridSpots", skip_serializing_if = "is_default")]
    pub grid_spots: Vec<GridSpot>,
}

/// `progress`: A character's level, its experience into it, and its rested experience, with whether it's
/// resting where it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub xp: i64,
    #[serde(default)]
    pub rested: f64,
    #[serde(default)]
    pub resting: bool,
}

/// `build`: The specialization and talents a character chose in a world.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Build {
    #[serde(default)]
    pub specialization: String,
    #[serde(default)]
    pub talents: Option<BTreeMap<String, String>>,
}

/// `bars`: A character's action bars in a world, or with `phone`, its phone's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bars {
    #[serde(default)]
    pub bars: Option<Vec<Vec<String>>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub phone: bool,
}

/// `home`: The innkeeper a character has made its home in a world.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Home {
    #[serde(default)]
    pub home: String,
}

/// `classPick`: The class a character picked in a world.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ClassPick {
    #[serde(default)]
    pub class: String,
}

/// `questProgress`: A quest a character is on or has finished. objectives maps each objective, as
/// <id>:<target>, to how many it's done, each object used, as used:<object key>, to 1, done: to 1 for a
/// repeatable quest you're on again, and until: to when one with a time limit fails, in Unix seconds; a
/// finished quest has none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestProgress {
    #[serde(default)]
    pub quest: String,
    #[serde(default)]
    pub objectives: BTreeMap<String, i64>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub failed: bool,
}

/// `ignored`: A character another ignores, as the character endpoint and /unignore give it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ignored {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
}

/// `ignoreResult`: The character just ignored, and the names of those unignored to keep the list to 1000,
/// oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IgnoreResult {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub dropped: Vec<String>,
}

/// `gridSpot`: A spot round a party grid cell and the status of its character's it shows, as the gridSpots
/// message has it.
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

/// `ally`: A character another keeps as an ally, with its note, as the character endpoint, the allies
/// endpoint and /unally give it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ally {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
}

/// `letter`: A letter in a character's mail in a world, as the letters endpoint gives it: who sent it, by
/// name, or empty, and what's still on it. returned says it came back to its sender, who has it now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Letter {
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
    pub items: Vec<Entry>,
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub returned: bool,
    #[serde(default, rename = "sentAt")]
    pub sent_at: String,
    #[serde(default, rename = "expiresAt")]
    pub expires_at: String,
    /// from an NPC by name, such as a quest's reward, so it can't be sent back
    #[serde(default, rename = "fromNpc")]
    pub from_npc: bool,
    /// copper the recipient pays to take its items, cash on delivery, or 0
    #[serde(default)]
    pub cod: i64,
}

/// `letters`: A character's letters in a world, newest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Letters {
    #[serde(default)]
    pub letters: Vec<Letter>,
}

/// `newLetter`: A letter a character sends, to another in the same world by name, with what it wears and
/// carries once the letter's money and items are off, which Rails keeps in the same transaction.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewLetter {
    /// unique to this letter, so Rails delivers it once however often it's sent
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub gold: i64,
    #[serde(default)]
    pub items: Vec<Entry>,
    #[serde(default)]
    pub gear: Gear,
    /// copper the recipient pays to take its items, cash on delivery, or 0; it needs items, and no gold
    #[serde(default)]
    pub cod: i64,
}

/// `letterCheck`: Whether a character can send a letter to another in its world by name, before it does.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LetterCheck {
    #[serde(default)]
    pub to: String,
}

/// `checkedLetter`: The name of the character a letter can go to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckedLetter {
    #[serde(default)]
    pub to: String,
}

/// `sentLetter`: The letter just sent, and who it went to, or with returned, that it came back to its sender,
/// and why.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SentLetter {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub to: String,
    #[serde(default, rename = "toId")]
    pub to_id: i64,
    #[serde(default)]
    pub returned: bool,
    #[serde(default)]
    pub why: String,
}

/// `npcLetter`: A letter from an NPC by name to a character, such as a quest's reward: it comes after delay
/// seconds, past the cap on the character's mailbox, and goes once however often it's sent with the same key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcLetter {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub gold: i64,
    #[serde(default)]
    pub items: Vec<Entry>,
    #[serde(default)]
    pub delay: i64,
}

/// `letterPayment`: A character paying what a letter asks cash on delivery, with its gear once that's paid,
/// which Rails keeps in the same transaction. Paying again with the same key doesn't pay twice.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LetterPayment {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub gear: Gear,
    /// the copper paid, as the letter asked
    #[serde(default)]
    pub amount: i64,
}

/// `paidLetter`: Whether the letter was paid for, and its sender sent the copper, or, when it had gone, why,
/// and that the copper came back to the payer by mail.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PaidLetter {
    #[serde(default)]
    pub paid: bool,
    #[serde(default)]
    pub why: String,
    /// the sender paid, or 0
    #[serde(default, rename = "toId")]
    pub to_id: i64,
}

/// `presence`: Where a character's account is playing: online, in this world, with its zone's name and its
/// level; or not, that it's left.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Presence {
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub level: i64,
}

/// `friend`: One of an account's friends: its handle, the note on it, and where it's playing, or with online
/// false, where it was last and when (seenAt, empty when it's never played).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    #[serde(default, rename = "userId")]
    pub user_id: i64,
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
    #[serde(default, rename = "worldId")]
    pub world_id: i64,
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub level: i64,
    #[serde(default, rename = "seenAt")]
    pub seen_at: String,
}

/// `friends`: A character's account's friends, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Friends {
    #[serde(default)]
    pub friends: Vec<Friend>,
}

/// `letterContents`: The copper and items on a letter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LetterContents {
    #[serde(default)]
    pub gold: i64,
    #[serde(default)]
    pub items: Vec<Entry>,
}

/// `letterTake`: A character taking copper or items off one of its letters: what was on it, what's left, and
/// its gear with what it took, which Rails keeps in the same transaction. Taking again, when the letter
/// already has only what's left, keeps the gear again and changes nothing else.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LetterTake {
    #[serde(default)]
    pub had: LetterContents,
    #[serde(default)]
    pub left: LetterContents,
    #[serde(default)]
    pub gear: Gear,
}

/// `foundSecret`: A secret a character has found: its placed object, object:<continent>:<object id>, and the
/// id of the zone it found it in, empty outside any. The game server sends it to keep it, and keeping one
/// again changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundSecret {
    #[serde(default)]
    pub secret: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub zone: String,
}

/// `lootedObject`: A lootable placed object a character has looted, object:<continent>:<object id>, and when
/// it last looted it. The game server sends it to keep it, and keeping one again keeps the new time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootedObject {
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub at: String,
}

/// `readText`: A readable a character has read: item:<item id> for an item, or object:<continent>:<object id>
/// for a placed object, and the id of the zone it first read it in, empty outside any. The game server sends
/// it to keep it, and keeping one again changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadText {
    #[serde(default)]
    pub readable: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub zone: String,
}

/// `standing`: A character's standing with a reputation faction in a world: its points, 0 at the bottom of
/// Neutral, and whether it's at war with the faction, has put it among the inactive ones, or watches it in
/// place of experience. The game server sends it whole, without faction, to keep it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    #[serde(default, skip_serializing_if = "is_default")]
    pub faction: String,
    #[serde(default)]
    pub points: i64,
    #[serde(default, rename = "atWar", skip_serializing_if = "is_default")]
    pub at_war: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub inactive: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub watched: bool,
}

/// `knownProfession`: A profession a character has in a world: its skill, the rank it's trained to, whose max
/// caps the skill, the ids of the recipes it knows, and its moments of inspiration: how many it holds, and
/// since when the next has been coming. The game server sends it whole, without id, to keep it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KnownProfession {
    #[serde(default, skip_serializing_if = "is_default")]
    pub id: String,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub rank: String,
    #[serde(default)]
    pub recipes: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub inspiration: i64,
    /// when the next moment of inspiration started coming; none for one kept before there were any
    #[serde(default, rename = "inspirationAt", skip_serializing_if = "Option::is_none")]
    pub inspiration_at: Option<String>,
}

/// `bag`: A bag in a bag slot: the bag, and its slots in order (null where empty).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bag {
    #[serde(default)]
    pub item: Entry,
    #[serde(default)]
    pub slots: Vec<Option<Entry>>,
}

/// `achievementProgress`: Where a character stands with one achievement in a world: its count, for one that
/// counts events, the parts of a set it has done, and when it was earned, left out until it is. The game
/// server sends it whole, without id, to keep it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AchievementProgress {
    #[serde(default, skip_serializing_if = "is_default")]
    pub id: String,
    #[serde(default)]
    pub count: i64,
    /// what it has done of a set, such as the creatures of a killEach, each once
    #[serde(default)]
    pub parts: Vec<String>,
    #[serde(default, rename = "earnedAt", skip_serializing_if = "Option::is_none")]
    pub earned_at: Option<String>,
}

/// `accountAchievements`: Every character of a character's account that has played the world, itself among
/// them, oldest first, each with where it stands with the world's achievements.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AccountAchievements {
    #[serde(default)]
    pub characters: Vec<AccountCharacter>,
}

/// `achievementsVersion`: The version of the world's achievements a character has just been checked against.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AchievementsVersion {
    #[serde(default)]
    pub version: String,
}

/// `accountCharacter`: One of the account's characters, and where it stands with the world's achievements.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AccountCharacter {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub achievements: Vec<AchievementProgress>,
}

/// `titlePick`: The achievement whose title a character picked, by id, or empty for none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TitlePick {
    #[serde(default)]
    pub title: String,
}

/// `guildLine`: A line said in guild chat: by a member's character, or from the guild chat page as the
/// member's handle, with character 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildLine {
    #[serde(default)]
    pub id: i64,
    /// the account that said it
    #[serde(default, rename = "userId")]
    pub user_id: i64,
    /// the character that said it, or 0 from the guild chat page
    #[serde(default)]
    pub character: i64,
    /// the character's name, or the account's handle from the guild chat page
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    /// when it was said, ISO 8601
    #[serde(default)]
    pub at: String,
    /// whether it was said from the guild chat page
    #[serde(default, rename = "fromPage")]
    pub from_page: bool,
}

/// `guildLines`: An account's guild's latest lines, up to 100, oldest first; guild 0 and none when it's in no
/// guild.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildLines {
    /// the guild's id, or 0 for none
    #[serde(default)]
    pub guild: i64,
    /// the guild's name
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub lines: Vec<GuildLine>,
}

/// `guildSay`: A line an account says in its guild's chat, as its character, or with character 0 from the
/// guild chat page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildSay {
    /// the character saying it, or 0 from the guild chat page
    #[serde(default)]
    pub character: i64,
    #[serde(default)]
    pub text: String,
}

/// `guildSaid`: A line said in guild chat, as kept, and the accounts in the guild, who hear it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildSaid {
    #[serde(default)]
    pub guild: i64,
    /// the guild's members' accounts
    #[serde(default)]
    pub members: Vec<i64>,
    #[serde(default)]
    pub line: GuildLine,
}

/// `EntryRolled`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EntryRolled {
    #[serde(default)]
    pub template: String,
    #[serde(default, rename = "itemLevel")]
    pub item_level: i64,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub stats: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub name: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub colors: i64,
}

/// Whether a field holds its type's default, which an optional field leaves out.
#[allow(dead_code)]
fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
