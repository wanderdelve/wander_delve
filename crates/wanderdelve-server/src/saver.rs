//! The saver: a thread of its own owning the save file, so a slow disk never holds up a tick.
//! Others ask it things over a channel; reads answer on a oneshot, writes don't wait.

use std::collections::BTreeMap;
use std::sync::mpsc;
use std::thread;
use tokio::sync::oneshot;
use wanderdelve_protocol::create::{CharacterKeys, NewCharacter, Owned};
use wanderdelve_protocol::login::Credentials;
use wanderdelve_protocol::rails::{
    AchievementProgress, Ally, Character, Death, FoundSecret, Gear, Ignored, Kept, KnownProfession,
    LootedObject, Position, QuestProgress, ReadText, Standing, Summon,
};
use wanderdelve_saves::{CameIn, KeptLetter, Progress, Report, Saves, Seen};

enum Ask {
    ByName(String, oneshot::Sender<Result<Option<Character>, String>>),
    ToPlay(String, i64, oneshot::Sender<Result<Option<Character>, String>>),
    Create(Box<NewCharacter>, oneshot::Sender<Result<i64, String>>),
    CharactersOf(String, oneshot::Sender<Result<Vec<Owned>, String>>),
    Keys(
        String,
        i64,
        Option<CharacterKeys>,
        oneshot::Sender<Result<CharacterKeys, String>>,
    ),
    LogIn(Box<Credentials>, oneshot::Sender<Result<i64, String>>),
    FileReport(
        Box<Report>,
        Option<Vec<u8>>,
        i64,
        oneshot::Sender<Result<i64, String>>,
    ),
    SavePosition(i64, Position),
    SaveBuild(i64, String, BTreeMap<String, String>),
    SaveProgress(i64, Progress),
    SaveDeath(i64, Option<Death>),
    SaveSummons(i64, Vec<Summon>),
    SaveKept(i64, Box<Kept>),
    SaveHome(i64, String),
    SaveCameIn(i64, CameIn),
    SaveReturnStone(i64, String),
    SaveClass(i64, String),
    SaveGear(i64, Box<Gear>),
    SaveLooted(i64, LootedObject),
    SaveQuest(i64, String, Option<QuestProgress>),
    SaveStanding(i64, Standing),
    SaveFlag(i64, String, bool),
    SaveProfession(i64, String, Option<KnownProfession>),
    SaveIgnore(i64, Ignored, bool),
    SaveAlly(i64, i64, Option<Ally>),
    SaveFriends(i64, i64, bool),
    SaveAskedFriend(i64, i64),
    SaveSeen(i64, Seen),
    SaveLetters(Vec<KeptLetter>, Option<(i64, Box<Gear>)>),
    DropLetter(i64),
    SaveRoster(String, Vec<wanderdelve_saves::KeptHireling>),
    SaveHired(i64, Vec<wanderdelve_saves::KeptHired>),
    SaveDiscovered(i64, String),
    SaveRead(i64, ReadText),
    SaveFound(i64, FoundSecret),
    SaveAchievement(i64, AchievementProgress),
    SaveAchievementsVersion(i64, String),
    SaveTitle(i64, String),
    SaveBars(i64, Option<Vec<Vec<String>>>, Option<Vec<Vec<String>>>),
    SaveGridSpots(i64, Vec<wanderdelve_protocol::rails::GridSpot>),
    /// Answers once everything asked before it is done.
    Flush(oneshot::Sender<()>),
}

/// A handle on the saver; cloned for each who needs it. The saver stops once every handle's gone.
#[derive(Clone)]
pub struct Saver {
    tx: mpsc::Sender<Ask>,
}

impl Saver {
    /// Starts the saver on its own thread.
    pub fn start(saves: Saves) -> Saver {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("saver".into())
            .spawn(move || run(saves, rx))
            .expect("starting the saver thread");
        Saver { tx }
    }

    /// The character with this name, any case.
    pub async fn by_name(&self, name: &str) -> Result<Option<Character>, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::ByName(name.to_string(), tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    /// The player's character with this id, going by its player's name, if it's theirs.
    pub async fn to_play(&self, player: &str, id: i64) -> Result<Option<Character>, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::ToPlay(player.to_string(), id, tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    /// Checks a login, claiming the name on a first join as the server's mode allows. Gives the
    /// player's id.
    pub async fn log_in(&self, who: Credentials) -> Result<i64, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::LogIn(Box::new(who), tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    /// The keys of a player's character, after setting them to `set` if given.
    pub async fn keys(
        &self,
        player: &str,
        id: i64,
        set: Option<CharacterKeys>,
    ) -> Result<CharacterKeys, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::Keys(player.to_string(), id, set, tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    /// Files `report`, with its screenshot, giving its id, unless its player has filed `per_hour`
    /// in the hour before it.
    pub async fn file_report(
        &self,
        report: Report,
        screenshot: Option<Vec<u8>>,
        per_hour: i64,
    ) -> Result<i64, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::FileReport(Box::new(report), screenshot, per_hour, tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    /// A player's characters, highest level first.
    pub async fn characters_of(&self, player: &str) -> Result<Vec<Owned>, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::CharactersOf(player.to_string(), tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    /// Makes a character from a player's choices, giving its id.
    pub async fn create(&self, new: NewCharacter) -> Result<i64, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(Ask::Create(Box::new(new), tx))
            .map_err(|_| "the saver has stopped".to_string())?;
        rx.await.map_err(|_| "the saver has stopped".to_string())?
    }

    pub fn save_position(&self, id: i64, pos: Position) {
        let _ = self.tx.send(Ask::SavePosition(id, pos));
    }

    /// Keeps a character's specialization and talents.
    pub fn save_build(&self, id: i64, specialization: String, talents: BTreeMap<String, String>) {
        let _ = self.tx.send(Ask::SaveBuild(id, specialization, talents));
    }

    /// Keeps a character's level and experience.
    pub fn save_progress(&self, id: i64, p: Progress) {
        let _ = self.tx.send(Ask::SaveProgress(id, p));
    }

    /// Keeps a character's death, or that it's alive.
    pub fn save_death(&self, id: i64, d: Option<Death>) {
        let _ = self.tx.send(Ask::SaveDeath(id, d));
    }

    /// Keeps the summons that stay with a character.
    /// Keeps a character's health, cooldowns and own statuses.
    pub fn save_kept(&self, id: i64, kept: Kept) {
        let _ = self.tx.send(Ask::SaveKept(id, Box::new(kept)));
    }

    /// Keeps the class a character chose.
    pub fn save_class(&self, id: i64, class: String) {
        let _ = self.tx.send(Ask::SaveClass(id, class));
    }

    pub fn save_home(&self, id: i64, home: String) {
        let _ = self.tx.send(Ask::SaveHome(id, home));
    }

    /// Keeps a Tavern's roster, in place of what it had.
    pub fn save_roster(&self, tavern: String, hirelings: Vec<wanderdelve_saves::KeptHireling>) {
        let _ = self.tx.send(Ask::SaveRoster(tavern, hirelings));
    }

    /// Keeps the hirelings a character manages, in place of what it had.
    pub fn save_hired(&self, id: i64, hired: Vec<wanderdelve_saves::KeptHired>) {
        let _ = self.tx.send(Ask::SaveHired(id, hired));
    }

    /// Keeps the way a character most recently came into a dungeon.
    pub fn save_came_in(&self, id: i64, w: CameIn) {
        let _ = self.tx.send(Ask::SaveCameIn(id, w));
    }

    /// Keeps the last Linkstone a character used out in the world.
    pub fn save_return_stone(&self, id: i64, name: String) {
        let _ = self.tx.send(Ask::SaveReturnStone(id, name));
    }

    pub fn save_summons(&self, id: i64, summons: Vec<Summon>) {
        let _ = self.tx.send(Ask::SaveSummons(id, summons));
    }

    /// Keeps what a character wears and carries, and its gold.
    pub fn save_gear(&self, id: i64, gear: Gear) {
        let _ = self.tx.send(Ask::SaveGear(id, Box::new(gear)));
    }

    /// Keeps when a character last looted a lootable placed object.
    pub fn save_looted(&self, id: i64, looted: LootedObject) {
        let _ = self.tx.send(Ask::SaveLooted(id, looted));
    }

    /// Keeps where a character is with a quest, or forgets it with None.
    pub fn save_quest(&self, id: i64, quest: &str, progress: Option<QuestProgress>) {
        let _ = self.tx.send(Ask::SaveQuest(id, quest.to_string(), progress));
    }

    /// Keeps a character's standing with a faction.
    pub fn save_standing(&self, id: i64, standing: Standing) {
        let _ = self.tx.send(Ask::SaveStanding(id, standing));
    }

    /// Keeps that a character has a flag, or with `on` false that it hasn't.
    pub fn save_flag(&self, id: i64, flag: &str, on: bool) {
        let _ = self.tx.send(Ask::SaveFlag(id, flag.to_string(), on));
    }

    /// Keeps a profession a character has, or forgets it with None.
    pub fn save_profession(&self, id: i64, profession: &str, known: Option<KnownProfession>) {
        let _ = self
            .tx
            .send(Ask::SaveProfession(id, profession.to_string(), known));
    }

    /// Keeps a persona ignoring another, or stops it with on false.
    pub fn save_ignore(&self, persona: i64, other: Ignored, on: bool) {
        let _ = self.tx.send(Ask::SaveIgnore(persona, other, on));
    }

    /// Keeps a persona's ally, with its note, or forgets it with None.
    pub fn save_ally(&self, persona: i64, other: i64, ally: Option<Ally>) {
        let _ = self.tx.send(Ask::SaveAlly(persona, other, ally));
    }

    /// Keeps two accounts as friends, or forgets they are.
    pub fn save_friends(&self, a: i64, b: i64, on: bool) {
        let _ = self.tx.send(Ask::SaveFriends(a, b, on));
    }

    /// Keeps an account asking another to be friends.
    pub fn save_friend_ask(&self, from: i64, to: i64) {
        let _ = self.tx.send(Ask::SaveAskedFriend(from, to));
    }

    /// Keeps where an account was last seen.
    pub fn save_seen(&self, user: i64, seen: Seen) {
        let _ = self.tx.send(Ask::SaveSeen(user, seen));
    }

    /// Keeps letters as they are now, with a character's gear, both or neither.
    pub fn save_letters(&self, letters: Vec<KeptLetter>, gear: Option<(i64, Gear)>) {
        let _ = self
            .tx
            .send(Ask::SaveLetters(letters, gear.map(|(id, g)| (id, Box::new(g)))));
    }

    pub fn drop_letter(&self, id: i64) {
        let _ = self.tx.send(Ask::DropLetter(id));
    }

    pub fn save_discovered(&self, id: i64, location: String) {
        let _ = self.tx.send(Ask::SaveDiscovered(id, location));
    }

    pub fn save_read(&self, id: i64, r: ReadText) {
        let _ = self.tx.send(Ask::SaveRead(id, r));
    }

    pub fn save_found(&self, id: i64, f: FoundSecret) {
        let _ = self.tx.send(Ask::SaveFound(id, f));
    }

    pub fn save_achievement(&self, id: i64, a: AchievementProgress) {
        let _ = self.tx.send(Ask::SaveAchievement(id, a));
    }

    pub fn save_achievements_version(&self, id: i64, version: String) {
        let _ = self.tx.send(Ask::SaveAchievementsVersion(id, version));
    }

    pub fn save_title(&self, id: i64, title: String) {
        let _ = self.tx.send(Ask::SaveTitle(id, title));
    }

    pub fn save_bars(&self, id: i64, bars: Option<Vec<Vec<String>>>, phone: Option<Vec<Vec<String>>>) {
        let _ = self.tx.send(Ask::SaveBars(id, bars, phone));
    }

    /// Keeps a character's grid spots.
    pub fn save_grid_spots(&self, id: i64, spots: Vec<wanderdelve_protocol::rails::GridSpot>) {
        let _ = self.tx.send(Ask::SaveGridSpots(id, spots));
    }

    /// Waits till everything asked so far is done.
    pub async fn flush(&self) {
        let (tx, rx) = oneshot::channel();
        if self.tx.send(Ask::Flush(tx)).is_ok() {
            let _ = rx.await;
        }
    }

    /// As flush, from a thread that isn't async.
    pub fn flush_blocking(&self) {
        let (tx, rx) = oneshot::channel();
        if self.tx.send(Ask::Flush(tx)).is_ok() {
            let _ = rx.blocking_recv();
        }
    }
}

/// A player's character's keys, after setting them to `set` if given.
fn keys(saves: &Saves, player: &str, id: i64, set: Option<CharacterKeys>) -> Result<CharacterKeys, String> {
    if saves.to_play(player, id).map_err(|e| e.to_string())?.is_none() {
        return Err(format!("{} has no such character here", player.trim()));
    }
    if let Some(set) = set {
        saves.set_character_keys(id, &set).map_err(|e| e.to_string())?;
    }
    saves.character_keys(id).map_err(|e| e.to_string())
}

fn file_report(
    saves: &Saves,
    report: &Report,
    screenshot: Option<&[u8]>,
    per_hour: i64,
) -> Result<i64, String> {
    let since = crate::reports::hour_before(&report.filed_at);
    let filed = saves
        .reports_since(&report.player, &since)
        .map_err(|e| e.to_string())?;
    if filed >= per_hour {
        return Err(format!(
            "you've sent {per_hour} reports this hour: try again later"
        ));
    }
    saves.file_report(report, screenshot).map_err(|e| e.to_string())
}

fn run(mut saves: Saves, rx: mpsc::Receiver<Ask>) {
    for ask in rx {
        // A hireling's body is kept with no character of its own.
        if ask.character().is_some_and(crate::game::is_hireling) {
            continue;
        }
        match ask {
            Ask::ByName(name, reply) => {
                let _ = reply.send(saves.character_by_name(&name).map_err(|e| e.to_string()));
            }
            Ask::ToPlay(player, id, reply) => {
                let _ = reply.send(saves.to_play(&player, id).map_err(|e| e.to_string()));
            }
            Ask::Keys(player, id, set, reply) => {
                let _ = reply.send(keys(&saves, &player, id, set));
            }
            Ask::FileReport(report, screenshot, per_hour, reply) => {
                let _ = reply.send(file_report(&saves, &report, screenshot.as_deref(), per_hour));
            }
            Ask::LogIn(who, reply) => {
                let _ = reply.send(crate::auth::log_in(&saves, &who));
            }
            Ask::CharactersOf(player, reply) => {
                let listed = saves.characters_of(&player).map_err(|e| e.to_string());
                let owned = listed.map(|listed| {
                    listed
                        .into_iter()
                        .map(|c| Owned {
                            id: c.id,
                            class: c.class,
                            specialization: c.specialization,
                            level: c.level,
                        })
                        .collect()
                });
                let _ = reply.send(owned);
            }
            Ask::Create(new, reply) => {
                let _ = reply.send(saves.create_character(&new).map_err(|e| e.to_string()));
            }
            Ask::SavePosition(id, pos) => {
                if let Err(e) = saves.save_position(id, &pos) {
                    tracing::error!(character = id, err = %e, "couldn't save a position");
                }
            }
            Ask::SaveBuild(id, spec, talents) => {
                if let Err(e) = saves.save_build(id, &spec, &talents) {
                    tracing::error!(character = id, err = %e, "couldn't save a build");
                }
            }
            Ask::SaveProgress(id, p) => report(id, "progress", saves.save_progress(id, &p)),
            Ask::SaveDeath(id, d) => report(id, "death", saves.save_death(id, d.as_ref())),
            Ask::SaveKept(id, k) => report(id, "health and statuses", saves.save_kept(id, &k).map(|_| true)),
            Ask::SaveHome(id, h) => report(id, "home", saves.save_home(id, &h).map(|_| true)),
            Ask::SaveCameIn(id, w) => report(id, "way in", saves.save_came_in(id, &w).map(|_| true)),
            Ask::SaveReturnStone(id, name) => report(
                id,
                "return stone",
                saves.save_return_stone(id, &name).map(|_| true),
            ),
            Ask::SaveClass(id, c) => report(id, "class", saves.save_class(id, &c).map(|_| true)),
            Ask::SaveSummons(id, list) => report(id, "summons", saves.save_summons(id, &list)),
            Ask::SaveGear(id, gear) => report(id, "what it wears and carries", saves.save_gear(id, &gear)),
            Ask::SaveLooted(id, l) => report(id, "what it looted", saves.save_looted(id, &l).map(|_| true)),
            Ask::SaveQuest(id, quest, p) => {
                let done = match p {
                    Some(p) => saves.save_quest(id, &p),
                    None => saves.drop_quest(id, &quest),
                };
                report(id, "a quest", done.map(|_| true))
            }
            Ask::SaveStanding(id, s) => report(id, "a standing", saves.save_standing(id, &s).map(|_| true)),
            Ask::SaveFlag(id, f, on) => report(id, "a flag", saves.save_flag(id, &f, on).map(|_| true)),
            Ask::SaveProfession(id, p, k) => {
                let done = saves.save_profession(id, &p, k.as_ref());
                report(id, "a profession", done.map(|_| true))
            }
            Ask::SaveIgnore(persona, o, on) => report(
                persona,
                "an ignore",
                saves.save_ignore(persona, &o, on).map(|_| true),
            ),
            Ask::SaveAlly(persona, other, a) => report(
                persona,
                "an ally",
                saves.save_ally(persona, other, a.as_ref()).map(|_| true),
            ),
            Ask::SaveFriends(a, b, on) => report(a, "a friend", saves.save_friends(a, b, on).map(|_| true)),
            Ask::SaveAskedFriend(a, b) => {
                report(a, "a friend's ask", saves.save_friend_ask(a, b).map(|_| true))
            }
            Ask::SaveSeen(user, seen) => report(
                user,
                "where it was seen",
                saves.save_seen(user, &seen).map(|_| true),
            ),
            Ask::SaveLetters(letters, gear) => report(
                gear.as_ref().map_or(0, |g| g.0),
                "letters",
                saves
                    .save_letters(&letters, gear.as_ref().map(|(id, g)| (*id, &**g)))
                    .map(|_| true),
            ),
            Ask::SaveDiscovered(id, l) => {
                report(id, "discovery", saves.save_discovered(id, &l).map(|_| true))
            }
            Ask::SaveRead(id, r) => report(id, "reading", saves.save_read(id, &r).map(|_| true)),
            Ask::SaveFound(id, f) => report(id, "find", saves.save_found(id, &f).map(|_| true)),
            Ask::SaveAchievement(id, a) => {
                report(id, "achievement", saves.save_achievement(id, &a).map(|_| true))
            }
            Ask::SaveAchievementsVersion(id, v) => report(
                id,
                "achievements' version",
                saves.save_achievements_version(id, &v).map(|_| true),
            ),
            Ask::SaveTitle(id, t) => report(id, "title", saves.save_title(id, &t).map(|_| true)),
            Ask::SaveBars(id, b, p) => report(
                id,
                "bars",
                saves.save_bars(id, b.as_ref(), p.as_ref()).map(|_| true),
            ),
            Ask::SaveGridSpots(id, spots) => {
                report(id, "grid spots", saves.set_grid_spots(id, &spots).map(|_| true))
            }
            Ask::DropLetter(id) => report(0, "a letter's going", saves.drop_letter(id).map(|_| true)),
            Ask::SaveRoster(tavern, hirelings) => {
                if let Err(e) = saves.set_roster(&tavern, &hirelings) {
                    tracing::error!(tavern, err = %e, "couldn't save a Tavern's roster");
                }
            }
            Ask::SaveHired(id, hired) => {
                if let Err(e) = saves.set_hired(id, &hired) {
                    tracing::error!(id, err = %e, "couldn't save a character's hirelings");
                }
            }
            Ask::Flush(reply) => {
                let _ = reply.send(());
            }
        }
    }
}

impl Ask {
    /// The character a save is of, where it's of one.
    fn character(&self) -> Option<i64> {
        use Ask::*;
        match self {
            SavePosition(id, ..)
            | SaveBuild(id, ..)
            | SaveProgress(id, ..)
            | SaveDeath(id, ..)
            | SaveSummons(id, ..)
            | SaveKept(id, ..)
            | SaveHome(id, ..)
            | SaveCameIn(id, ..)
            | SaveReturnStone(id, ..)
            | SaveClass(id, ..)
            | SaveGear(id, ..)
            | SaveLooted(id, ..)
            | SaveQuest(id, ..)
            | SaveStanding(id, ..)
            | SaveFlag(id, ..)
            | SaveProfession(id, ..)
            | SaveIgnore(id, ..)
            | SaveAlly(id, ..)
            | SaveFriends(id, ..)
            | SaveAskedFriend(id, ..)
            | SaveSeen(id, ..)
            | SaveHired(id, ..)
            | SaveDiscovered(id, ..)
            | SaveRead(id, ..)
            | SaveFound(id, ..)
            | SaveAchievement(id, ..)
            | SaveAchievementsVersion(id, ..)
            | SaveTitle(id, ..)
            | SaveBars(id, ..)
            | SaveGridSpots(id, ..) => Some(*id),
            _ => None,
        }
    }
}

/// Logs a save that failed.
fn report(id: i64, what: &str, r: wanderdelve_saves::Result<bool>) {
    if let Err(e) = r {
        tracing::error!(character = id, err = %e, "couldn't save its {what}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn finds_characters_and_saves_positions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        let saves = Saves::open(&path).unwrap();
        saves
            .import_character(&Character {
                id: 1,
                name: "Ada".into(),
                ..Default::default()
            })
            .unwrap();
        let saver = Saver::start(saves);
        assert_eq!(saver.by_name("ADA").await.unwrap().unwrap().id, 1);
        assert!(saver.by_name("Bob").await.unwrap().is_none());
        saver.save_position(
            1,
            Position {
                continent: "main".into(),
                at: [1.0, 2.0, 3.0],
                yaw: 0.0,
            },
        );
        saver.flush().await;
        let pos = Saves::open(&path)
            .unwrap()
            .character(1)
            .unwrap()
            .unwrap()
            .position
            .unwrap();
        assert_eq!(pos.at, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn a_hirelings_body_is_kept_with_no_character_of_its_own() {
        let body = crate::game::HIRELING_IDS + 1;
        let at = Position::default();
        assert!(
            Ask::SavePosition(body, at.clone())
                .character()
                .is_some_and(crate::game::is_hireling)
        );
        assert!(
            !Ask::SavePosition(7, at)
                .character()
                .is_some_and(crate::game::is_hireling)
        );
        assert_eq!(Ask::DropLetter(3).character(), None);
    }
}
