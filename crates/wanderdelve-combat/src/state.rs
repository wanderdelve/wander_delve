//! What combat asks of the world outside it, as the Go server's `combatState` (units.go): telling
//! clients, the ground, moving players, presence, parties, wear and standing. Combat owns the
//! units; the server owns the players' connections and where they are.

use std::sync::Arc;

use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{Move, RefusedFromServer, ServerMessage};
use wanderdelve_rules::combat::{Ability, Status};
use wanderdelve_rules::items::Entry;
use wanderdelve_world::Lootable;

use crate::death::{Corpse, Death, Graveyard};
use crate::time::Time;
use crate::xp::SavedProgress;

/// A unit as those who might see it need to know it, to tell them of it.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    pub id: i64,
    /// It's a player, who hears of itself too.
    pub player: bool,
    pub continent: &'a str,
    pub at: [f64; 3],
}

/// The world combat works in. Methods with a body are hooks that do nothing until the server, or
/// a later slice, needs them.
pub trait CombatState {
    /// Tells a message about a unit to those who can see it: the player it is, if it's one, and
    /// those near it who aren't left not seeing it (Layer.tellOf).
    fn tell_of(&mut self, about: &Seen, m: &ServerMessage);
    /// Tells everyone on a continent (Layer.tellContinent).
    fn tell_continent(&mut self, continent: &str, m: &ServerMessage);
    /// Tells a player alone (unit.send).
    fn send(&mut self, player: i64, m: &ServerMessage);
    /// Tells a player it can't do what it asked, against the request being answered (Player.refuse).
    fn refuse(&mut self, player: i64, ability: &str, why: &str) {
        self.send(
            player,
            &ServerMessage::Refused(RefusedFromServer {
                ability: ability.to_string(),
                why: why.to_string(),
            }),
        );
    }
    /// Whether a player has combat debug on, for the lines combat logs about it.
    fn debugs(&self, _player: i64) -> bool {
        false
    }
    /// The ground of a continent, or None where it isn't known.
    fn ground(&self, continent: &str) -> Option<Arc<dyn NavGround>>;

    /// A player was put somewhere else by a move effect: combat has moved its unit already, and
    /// this tells it (`own`) and those near (`seen`), and moves it where the server keeps it.
    fn relocate(
        &mut self,
        _id: i64,
        _continent: &str,
        _at: [f64; 3],
        _own: &ServerMessage,
        _seen: &ServerMessage,
    ) {
    }
    /// A player did something, which calls off its logging off.
    fn acted(&mut self, _id: i64, _why: &str) {}
    /// A player used its way home.
    fn send_home(&mut self, _id: i64) {}
    /// A player asked an innkeeper, placed as `placed`, to make its place the player's home.
    fn make_home(&mut self, _id: i64, _placed: &str) {}
    /// The players of a party, `id` among them, or `id` alone.
    fn party_of(&self, id: i64) -> Vec<i64> {
        vec![id]
    }
    /// How a player's party shares loot: its rule and the quality it rolls at and over.
    fn loot_rule(&self, _id: i64) -> (String, String) {
        (String::new(), String::new())
    }
    /// Whose turn it is to loot under round-robin, of those sharing a kill: the next of them
    /// after the last to have a turn, in the party's order.
    fn loot_turn(&mut self, id: i64, sharing: &[i64]) -> i64 {
        sharing.first().copied().unwrap_or(id)
    }
    /// A unit's ability went off at a target, for what counts uses (quests).
    fn cast_on(&mut self, _id: i64, _ability: &Ability, _target: i64) {}
    /// How a mob of a faction stands to a unit on the players' side: whether they're enemies, and
    /// whether it attacks on sight, or None where no faction has a say (reputation.go).
    /// Keeps where a player is with a quest, or forgets it with None.
    fn save_quest(
        &mut self,
        _id: i64,
        _quest: &str,
        _progress: Option<&wanderdelve_protocol::rails::QuestProgress>,
    ) {
    }
    /// Keeps a player's standing with a faction.
    fn save_standing(&mut self, _id: i64, _standing: &wanderdelve_protocol::rails::Standing) {}
    /// Keeps that a player has a flag, or with `on` false that it hasn't.
    fn save_flag(&mut self, _id: i64, _flag: &str, _on: bool) {}
    /// Sends the letter a quest just handed in mails a player (mail comes with its own slice).
    fn mail_reward(&mut self, _id: i64, _mail: &wanderdelve_world::quests::RewardMail) {}
    /// A player asks an NPC that handles mail to open its mail.
    fn open_mail(&mut self, _id: i64, _npc: i64) {}
    /// A player asks a Tavern who's for hire.
    fn open_tavern(&mut self, _id: i64, _npc: i64) {}
    /// A player handed in a quest, for what counts them.
    fn quest_done(&mut self, _id: i64, _quest: &str) {}

    // A player's motion, as its reports are checked.
    /// Whether it's moving as it was told to.
    fn motion_settled(&self, _id: i64) -> bool {
        true
    }
    /// Sets how fast it may go, as shares of plain, and says whether that changed it.
    fn set_speed(&mut self, _id: i64, _speed: f64, _swim: f64, _now: Time) -> bool {
        false
    }
    /// A move effect put it somewhere; its reports count again from `until`.
    fn teleported(&mut self, _id: i64, _until: Time) {}
    /// Whether it's slowed.
    fn slowed(&self, _id: i64) -> bool {
        false
    }
    /// Whether it's in the air.
    fn aloft(&self, _id: i64) -> bool {
        false
    }
    /// A status came onto a player or went off it, for what it changes outside combat: the nodes
    /// it sees. Combat counts the gear it may wear again itself.
    fn status_changed(&mut self, _id: i64, _status: &Status) {}

    // Death and coming back (death.go). Combat keeps whether a player's alive, dead or a ghost,
    // and where its body lies; the server keeps the graveyards, how players are shown and saving.
    /// The server's part of a player lying dead, once combat has laid it down and told it: the
    /// quests that fail on death fail (failQuestsOnDeath).
    fn fall_dead(&mut self, _id: i64, _now: Time) {}
    /// A player's death changed, to dead where it fell, a ghost or alive again: the server shows
    /// it so from now on (its character's dead and ghost) and keeps it (Layer.save's deathKept).
    /// It comes before the player's put anywhere, so those it comes near see it as it is.
    fn death_changed(&mut self, _id: i64, _death: &Death) {}
    /// The graveyards on a player's continent, standing on the ground: the world's own, or else
    /// its spawn point when that's there (Layer.graveyardsOn). With neither, a ghost stays where
    /// it died.
    fn graveyards(&self, _id: i64) -> Vec<Graveyard> {
        Vec::new()
    }
    /// Where one lying dead comes back to life when it lets go of its body, and the way it faces, as by
    /// the Linkstone it came into a dungeon by: it's never a ghost. None for one that is.
    fn revives_at(&self, _id: i64) -> Option<(String, [f64; 3], f64)> {
        None
    }
    /// The continent and graveyard a ghost goes to when it isn't one where the player died, as
    /// from a dungeon.
    fn releases_to(&self, _id: i64) -> Option<(String, Graveyard)> {
        None
    }
    /// Where a player arriving at `at` on a continent lands: somewhere within `within` feet of it
    /// that it can stand, so those arriving together don't stand in each other, or `at` itself.
    fn arrival(&mut self, _continent: &str, at: [f64; 3], _within: f64) -> [f64; 3] {
        at
    }
    /// Draws a player afresh for those near it, as it's turned ghost or come back (Layer.reshow).
    fn reshow(&mut self, _id: i64) {}
    /// Shows a ghost's body, lying where it fell, to those near it, or with `gone` takes it away
    /// from them (Layer.showBody). Its id is death.rs's corpse_id.
    fn show_body(&mut self, _id: i64, _corpse: &Corpse, _gone: bool) {}
    /// A placed mob was killed, by those who share the kill. Loot and experience are combat's;
    /// this is the server's part of what a kill does, skinning (killed's canBeSkinned).
    fn killed(&mut self, _mob: i64, _by: &[i64], _now: Time) {}
    /// Players who share a placed mob's kill, a group of them: the server's part, before they
    /// get its experience, is quest credit, kills counted and standing (killed's creditKill,
    /// countKill and changeStandings).
    fn kill_shared(&mut self, _mob: i64, _players: &[i64], _now: Time) {}
    /// Players who shared a kill killed a creature where it fell, for what counts kills
    /// (achievements' countKill).
    fn counted_kill(
        &mut self,
        _players: &[i64],
        _creature: &wanderdelve_world::creatures::Creature,
        _continent: &str,
        _at: [f64; 3],
    ) {
    }

    // Loot and bags (loot.go, lootables.go, bags.go). Combat keeps what players wear and carry.
    /// What a player wears or carries changed: the server tells it and keeps it (Layer.bagsChanged).
    fn carried_changed(&mut self, _id: i64) {}
    /// A player was given copper, for what counts coin (achievements).
    fn counted_coin(&mut self, _id: i64, _copper: i64) {}
    /// A player gathered, "gather", or made, "craft", something with a profession, and for a node
    /// gathered, its kind, for what counts work (achievements).
    fn worked(&mut self, _id: i64, _kind: &str, _profession: &str, _node: &str) {}

    // What items ask of a player outside combat: a standing with a faction (reputation.go) and a
    // profession's skill (professions.go). Those come with their slices; until then, a player
    // has neither.
    /// Whether a player's been left not seeing a unit, so it can't aim at it.
    fn hides_from(&self, _id: i64, _from: i64) -> bool {
        false
    }
    /// Keeps a profession a player has, or forgets it with None.
    fn save_profession(&mut self, _id: i64, _profession: &str, _known: Option<&crate::professions::Known>) {}
    /// The quest items a player's quests have a mob drop for it (Layer.questDrops).
    fn quest_drops(&mut self, _mob: i64, _player: i64) -> Vec<Entry> {
        Vec::new()
    }
    /// Whether a player may open a lootable object: any it may, unless a quest's objective points
    /// at it, when only those with that objective unfinished may (questGate).
    fn may_open(&self, _id: i64, _continent: &str, _lootable: &Lootable) -> bool {
        true
    }
    /// A player opened a lootable object, full for it: the server keeps when, by its looted key,
    /// finds it when it's a secret, and uses it for the quest that points at it (fill).
    fn opened(&mut self, _id: i64, _continent: &str, _lootable: &Lootable, _now: Time) {}
    /// When a player last opened a lootable object, by its looted key, if it has.
    fn looted_at(&self, _id: i64, _key: &str) -> Option<Time> {
        None
    }
    /// A lootable object with text: with `show`, the player's shown its text, as it holds nothing
    /// for it (readObject); without, it's kept as read as it opens (noteRead).
    fn read_object(&mut self, _id: i64, _continent: &str, _object: &str, _show: bool) {}
    /// A player's read a readable, by its key: item:<id> or object:<continent>:<id>.
    fn note_read(&mut self, _id: i64, _readable: &str) {}
    /// A player's opened a secret lootable object, which finds it.
    fn found_secret(&mut self, _id: i64, _continent: &str, _object: &str) {}

    // Experience (xp.go). Combat keeps each player's; the server says what it needs and keeps it.
    /// The highest level a character reaches in this world.
    fn level_cap(&self) -> i64 {
        wanderdelve_rules::combat::MAX_LEVEL
    }
    /// Whether a player's resting in a rest area, which builds its rested experience.
    fn resting(&self, _id: i64) -> bool {
        false
    }
    /// Whether a player's in a copy of a dungeon for one, which gives it the solo buffs.
    fn solo(&self, _id: i64) -> bool {
        false
    }
    /// Keeps a player's level and experience, which have changed.
    fn save_progress(&mut self, _id: i64, _progress: &SavedProgress) {}
    /// A player went up a level, which combat has done: the server's part is its quest marks,
    /// achievements and friends hearing (Layer.setLevel).
    fn levelled(&mut self, _id: i64, _level: i64) {}
    /// A dead mob came back, placed afresh where it was placed: those near it see it, and those
    /// near only where it fell, at `fell` on `fell_on`, see its body go (Layer.comeBack).
    fn came_back(&mut self, _mob: &Seen, _fell_on: &str, _fell: [f64; 3]) {}
    /// A mob moved from `from` to where it is now, on its continent, for those it's come near to
    /// see it, and those it's left to lose it. With `say`, those who still see it hear how it's
    /// moving (Layer.placeMob). Combat has moved it already.
    fn place_mob(&mut self, _mob: &Seen, _from: [f64; 3], _yaw: f64, _mv: &Move, _say: bool) {}
    /// A new mob's id, below every other mob's (Layer.newMobID).
    fn new_mob_id(&mut self) -> i64 {
        0
    }
    /// A summon came into combat, or was put back beside its summoner: those near see it
    /// (Layer.addSummon).
    fn add_summon(&mut self, _mob: &crate::Unit) {}
    /// A summon went, or was taken up to be put back beside its summoner: those near lose it
    /// (Layer.removeSummon).
    fn remove_summon(&mut self, _mob: &Seen) {}
}
