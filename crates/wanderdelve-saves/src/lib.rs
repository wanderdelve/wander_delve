//! A server's save file: SQLite, one row per thing, for the one world the server runs.
//!
//! The schema grows by migrations, run in order as the file opens; `PRAGMA user_version` counts how
//! many have run. Characters come in from Rails' export for now (`import_character`); the server
//! itself only updates them: where they are, their build, level and experience, their death, the
//! summons that stay with them, what they wear and carry and the lootable objects they've looted.

mod admin;
#[cfg(test)]
mod fixture_tests;
mod hidden;
mod hirelings;
mod kept;
mod keys;
mod listing;
mod mail;
mod package_ids;
mod records;
mod reports;
pub use hidden::{Hidden, HiddenThing, Rematched};
pub use hirelings::{KeptHired, KeptHireling};
mod social;
mod spots;

pub use admin::{Barred, InviteRow, ManagedCharacter, PlayerRow};
pub use listing::{Listed, ReadOnly};
pub use mail::KeptLetter;
pub use reports::Report;
pub use social::{PLAYER_PERSONAS, People, Person, Seen, persona_of};

use rusqlite::{Connection, OptionalExtension, Row, params};
use std::path::Path;
use wanderdelve_protocol::create::NewCharacter;
use wanderdelve_protocol::rails::{
    Bag, Character, Corpse, Death, Entry, Gear, Kept, KnownProfession, LootedObject, Position, QuestProgress,
    Standing, Summon,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("the save file is from a newer server: it has {have} migrations, this server knows {know}")]
    Newer { have: usize, know: usize },
    #[error(
        "the save file is from an older server: it has {have} migrations, this server knows {know}. Upgrade its Game in Manage to open it"
    )]
    Older { have: usize, know: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

/// The migrations, oldest first. Never change one that's shipped: add another.
const MIGRATIONS: &[&str] = &[
    // 1: characters, with what the walking skeleton plays with. Lists (quests, allies, gear and the
    // rest) get their own tables as the server comes to them.
    "CREATE TABLE characters (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL DEFAULT 0,
        persona_id INTEGER NOT NULL DEFAULT 0,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        handle TEXT NOT NULL DEFAULT '',
        look TEXT NOT NULL DEFAULT '{}',
        origin TEXT,
        start INTEGER,
        class TEXT,
        level INTEGER NOT NULL DEFAULT 1,
        xp INTEGER NOT NULL DEFAULT 0,
        rested REAL NOT NULL DEFAULT 0,
        resting INTEGER NOT NULL DEFAULT 0,
        rested_at TEXT,
        specialization TEXT,
        talents TEXT NOT NULL DEFAULT '{}',
        bars TEXT,
        phone_bars TEXT,
        continent TEXT,
        x REAL,
        y REAL,
        z REAL,
        yaw REAL NOT NULL DEFAULT 0,
        home TEXT,
        gold INTEGER NOT NULL DEFAULT 0,
        title TEXT NOT NULL DEFAULT '',
        system_admin INTEGER NOT NULL DEFAULT 0,
        starting_given INTEGER NOT NULL DEFAULT 0,
        achievements_version TEXT NOT NULL DEFAULT ''
    ) STRICT",
    // 2: what fighting mobs keeps: a character's death and where its body lies, the summons that
    // stay with it, what it carries in its backpack's slots, and when it last looted each lootable
    // placed object.
    "ALTER TABLE characters ADD COLUMN death_state TEXT NOT NULL DEFAULT '';
    ALTER TABLE characters ADD COLUMN died_at TEXT NOT NULL DEFAULT '';
    ALTER TABLE characters ADD COLUMN corpse_continent TEXT;
    ALTER TABLE characters ADD COLUMN corpse_x REAL;
    ALTER TABLE characters ADD COLUMN corpse_y REAL;
    ALTER TABLE characters ADD COLUMN corpse_z REAL;
    ALTER TABLE characters ADD COLUMN summons TEXT NOT NULL DEFAULT '[]';
    CREATE TABLE backpack (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        slot INTEGER NOT NULL,
        entry TEXT NOT NULL,
        PRIMARY KEY (character_id, slot)
    ) STRICT;
    CREATE TABLE looted (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        object TEXT NOT NULL,
        at TEXT NOT NULL,
        PRIMARY KEY (character_id, object)
    ) STRICT;",
    // 3: what a character wears, by equipment slot, the bags in its bag slots, and what's in each
    // bag's slots.
    "CREATE TABLE equipment (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        slot TEXT NOT NULL,
        entry TEXT NOT NULL,
        PRIMARY KEY (character_id, slot)
    ) STRICT;
    CREATE TABLE bags (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        bag_slot INTEGER NOT NULL,
        item TEXT NOT NULL,
        size INTEGER NOT NULL,
        PRIMARY KEY (character_id, bag_slot)
    ) STRICT;
    CREATE TABLE bag_items (
        character_id INTEGER NOT NULL,
        bag_slot INTEGER NOT NULL,
        slot INTEGER NOT NULL,
        entry TEXT NOT NULL,
        PRIMARY KEY (character_id, bag_slot, slot),
        FOREIGN KEY (character_id, bag_slot) REFERENCES bags (character_id, bag_slot) ON DELETE CASCADE
    ) STRICT;",
    // 4: the quests a character is on or has finished, a row each with its objectives' counts,
    // and its standing with each faction it's met.
    "CREATE TABLE quests (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        quest TEXT NOT NULL,
        objectives TEXT NOT NULL,
        completed INTEGER NOT NULL,
        failed INTEGER NOT NULL,
        PRIMARY KEY (character_id, quest)
    ) STRICT;
    CREATE TABLE standings (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        faction TEXT NOT NULL,
        points INTEGER NOT NULL,
        at_war INTEGER NOT NULL,
        inactive INTEGER NOT NULL,
        watched INTEGER NOT NULL,
        PRIMARY KEY (character_id, faction)
    ) STRICT;",
    // 5: the professions a character has, a row each with its skill, rank and moments of
    // inspiration, and the recipes it knows in each, a row each.
    "CREATE TABLE professions (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        profession TEXT NOT NULL,
        skill INTEGER NOT NULL,
        rank TEXT NOT NULL,
        inspiration INTEGER NOT NULL,
        inspiration_at TEXT,
        PRIMARY KEY (character_id, profession)
    ) STRICT;
    CREATE TABLE known_recipes (
        character_id INTEGER NOT NULL,
        profession TEXT NOT NULL,
        recipe TEXT NOT NULL,
        PRIMARY KEY (character_id, profession, recipe),
        FOREIGN KEY (character_id, profession) REFERENCES professions (character_id, profession) ON DELETE CASCADE
    ) STRICT;",
    // 6: who each persona ignores and keeps as allies, oldest first, by the other's persona with its
    // name; which accounts are friends, each pair both ways, and which have asked; and where each
    // account was last seen playing.
    "CREATE TABLE ignores (
        persona INTEGER NOT NULL,
        other INTEGER NOT NULL,
        name TEXT NOT NULL,
        PRIMARY KEY (persona, other)
    ) STRICT;
    CREATE TABLE allies (
        persona INTEGER NOT NULL,
        other INTEGER NOT NULL,
        name TEXT NOT NULL,
        note TEXT NOT NULL,
        PRIMARY KEY (persona, other)
    ) STRICT;
    CREATE TABLE friends (
        user_id INTEGER NOT NULL,
        other INTEGER NOT NULL,
        PRIMARY KEY (user_id, other)
    ) STRICT;
    CREATE TABLE friend_asks (
        user_id INTEGER NOT NULL,
        other INTEGER NOT NULL,
        PRIMARY KEY (user_id, other)
    ) STRICT;
    CREATE TABLE seen (
        user_id INTEGER PRIMARY KEY,
        character TEXT NOT NULL,
        zone TEXT NOT NULL,
        level INTEGER NOT NULL,
        seen_at TEXT NOT NULL
    ) STRICT;",
    // 7: letters, between characters or from an NPC by name, each item on one a row; guilds of
    // accounts, their members and who's applied, in order, and their chat lines.
    "CREATE TABLE letters (
        id INTEGER PRIMARY KEY,
        key TEXT NOT NULL UNIQUE,
        sender INTEGER NOT NULL,
        from_name TEXT NOT NULL,
        recipient INTEGER NOT NULL,
        subject TEXT NOT NULL,
        body TEXT NOT NULL,
        gold INTEGER NOT NULL,
        cod INTEGER NOT NULL,
        read INTEGER NOT NULL,
        returned INTEGER NOT NULL,
        payment INTEGER NOT NULL,
        sent_at TEXT NOT NULL,
        expires_at TEXT NOT NULL
    ) STRICT;
    CREATE TABLE letter_items (
        letter INTEGER NOT NULL REFERENCES letters (id) ON DELETE CASCADE,
        slot INTEGER NOT NULL,
        entry TEXT NOT NULL,
        PRIMARY KEY (letter, slot)
    ) STRICT;
    CREATE TABLE guilds (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        name_key TEXT NOT NULL UNIQUE,
        leader INTEGER NOT NULL,
        leader_since TEXT NOT NULL
    ) STRICT;
    CREATE TABLE guild_members (
        user_id INTEGER PRIMARY KEY,
        guild INTEGER NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE guild_applications (
        guild INTEGER NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
        user_id INTEGER NOT NULL,
        place INTEGER NOT NULL,
        PRIMARY KEY (guild, user_id)
    ) STRICT;
    CREATE TABLE guild_lines (
        id INTEGER PRIMARY KEY,
        guild INTEGER NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
        user_id INTEGER NOT NULL,
        character INTEGER NOT NULL,
        name TEXT NOT NULL,
        text TEXT NOT NULL,
        at TEXT NOT NULL
    ) STRICT;",
    // 8: the locations a character has discovered, the texts it has read and the secrets it has
    // found, each with the zone it was in, oldest first, and where it stands with each achievement.
    "CREATE TABLE discovered (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        location TEXT NOT NULL,
        PRIMARY KEY (character_id, location)
    ) STRICT;
    CREATE TABLE read_texts (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        readable TEXT NOT NULL,
        zone TEXT NOT NULL,
        PRIMARY KEY (character_id, readable)
    ) STRICT;
    CREATE TABLE found_secrets (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        secret TEXT NOT NULL,
        zone TEXT NOT NULL,
        PRIMARY KEY (character_id, secret)
    ) STRICT;
    CREATE TABLE achievements (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        achievement TEXT NOT NULL,
        count INTEGER NOT NULL,
        parts TEXT NOT NULL,
        earned_at TEXT,
        PRIMARY KEY (character_id, achievement)
    ) STRICT;",
    // 9: what's kept of a character between visits beyond its death and summons: when, its health
    // and its cooldowns by ability, and the statuses it put on itself, a row each in order.
    "ALTER TABLE characters ADD COLUMN kept_at TEXT NOT NULL DEFAULT '';
    ALTER TABLE characters ADD COLUMN health REAL NOT NULL DEFAULT 0;
    ALTER TABLE characters ADD COLUMN cooldowns TEXT NOT NULL DEFAULT '{}';
    CREATE TABLE kept_statuses (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        status TEXT NOT NULL,
        class TEXT NOT NULL,
        since TEXT NOT NULL,
        until TEXT,
        stacks INTEGER NOT NULL,
        uses INTEGER NOT NULL,
        spent REAL NOT NULL,
        ability TEXT NOT NULL,
        absorb REAL NOT NULL,
        stored REAL NOT NULL,
        ticks TEXT NOT NULL,
        fired TEXT NOT NULL,
        counts TEXT NOT NULL,
        PRIMARY KEY (character_id, position)
    ) STRICT;",
    // Players: the people characters belong to, by their name in the Game. A character's user_id
    // is its player's id. Characters exported from Rails become their accounts' by handle.
    "CREATE TABLE players (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE
    ) STRICT;
    INSERT OR IGNORE INTO players (id, name)
        SELECT user_id, handle FROM characters
        WHERE user_id != 0 AND handle != '' GROUP BY user_id;",
    // Logins: each player's password, as an argon2id hash, the server's settings, among them how
    // players log in, and the invites the host has handed out, each claimed by the first to use it.
    "ALTER TABLE players ADD COLUMN password TEXT;
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) STRICT;
    CREATE TABLE invites (
        id INTEGER PRIMARY KEY,
        code TEXT NOT NULL,
        made_at TEXT NOT NULL,
        player_id INTEGER REFERENCES players (id)
    ) STRICT;",
    // Players' personas: a character made for a player goes by its player's persona,
    // PLAYER_PERSONAS past the player's id, so who it ignores and keeps as allies, and who ignores
    // it, hold for all its player's characters.
    "CREATE TEMP TABLE moved AS SELECT -id AS old, 1099511627776 + user_id AS new FROM characters
        WHERE persona_id = 0 AND user_id != 0 AND name LIKE '#%';
    UPDATE characters SET persona_id = 1099511627776 + user_id
        WHERE persona_id = 0 AND user_id != 0 AND name LIKE '#%';
    UPDATE OR IGNORE ignores SET persona = (SELECT new FROM moved WHERE old = persona)
        WHERE persona IN (SELECT old FROM moved);
    UPDATE OR IGNORE ignores SET other = (SELECT new FROM moved WHERE old = other)
        WHERE other IN (SELECT old FROM moved);
    DELETE FROM ignores WHERE persona IN (SELECT old FROM moved) OR other IN (SELECT old FROM moved);
    UPDATE OR IGNORE allies SET persona = (SELECT new FROM moved WHERE old = persona)
        WHERE persona IN (SELECT old FROM moved);
    UPDATE OR IGNORE allies SET other = (SELECT new FROM moved WHERE old = other)
        WHERE other IN (SELECT old FROM moved);
    DELETE FROM allies WHERE persona IN (SELECT old FROM moved) OR other IN (SELECT old FROM moved);
    DROP TABLE moved;",
    // Characters' own keys: a character that keeps its own has own_keys set, and a row for each
    // action whose key isn't its default. One without plays with the player's keys, which the
    // app keeps.
    "ALTER TABLE characters ADD COLUMN own_keys INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE character_keys (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        action TEXT NOT NULL,
        combo TEXT NOT NULL,
        PRIMARY KEY (character_id, action)
    ) STRICT;",
    // Grid spots: the statuses a character picked for the spots round each party grid cell, a
    // row each, with a colour (empty for the status's own) and how it shows.
    "CREATE TABLE grid_spots (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        spot TEXT NOT NULL,
        status TEXT NOT NULL,
        color TEXT NOT NULL,
        show TEXT NOT NULL,
        PRIMARY KEY (character_id, spot)
    ) STRICT;",
    // No guilds: they and all that was kept of them go.
    "DROP TABLE IF EXISTS guild_lines;
    DROP TABLE IF EXISTS guild_applications;
    DROP TABLE IF EXISTS guild_members;
    DROP TABLE IF EXISTS guilds;",
    // Deleted and banned: a player or character deleted keeps its rows and name, and can be
    // restored; a banned player can't log in.
    "ALTER TABLE players ADD COLUMN deleted_at TEXT;
    ALTER TABLE players ADD COLUMN banned_at TEXT;
    ALTER TABLE characters ADD COLUMN deleted_at TEXT;",
    // Problem reports players file from play, a row each, with its screenshot, a JPEG, if any.
    // The player is kept by name, so a report outlives them.
    "CREATE TABLE problem_reports (
        id INTEGER PRIMARY KEY,
        filed_at TEXT NOT NULL,
        done_at TEXT,
        player TEXT NOT NULL,
        character_id INTEGER,
        kind TEXT NOT NULL,
        note TEXT NOT NULL,
        build TEXT NOT NULL,
        world TEXT NOT NULL,
        release_hash TEXT NOT NULL,
        place TEXT NOT NULL,
        facing REAL NOT NULL,
        camera TEXT NOT NULL,
        target TEXT NOT NULL,
        log TEXT NOT NULL,
        screenshot BLOB
    ) STRICT;
    CREATE INDEX problem_reports_by_player ON problem_reports (player, filed_at);",
    // Packages: the stock items, classes, origins and professions come from packages now, named
    // with them, as stock-gameplay:oat-cake, stock-gameplay:knight and stock-gameplay:tailoring/linen-sash,
    // and an item's status is item:<item>#<status>, since item ids can have a colon
    // (package_ids.rs).
    "UPDATE backpack SET entry = package_ids(entry);
    UPDATE equipment SET entry = package_ids(entry);
    UPDATE bag_items SET entry = package_ids(entry);
    UPDATE letter_items SET entry = package_ids(entry);
    UPDATE bags SET item = package_id(item);
    UPDATE characters SET class = package_id(class), origin = package_id(origin),
        cooldowns = package_ids(cooldowns), summons = package_ids(summons),
        bars = package_ids(bars), phone_bars = package_ids(phone_bars),
        title = REPLACE(title, 'stock/class/stock/', 'stock/class/stock-gameplay:');
    UPDATE kept_statuses SET status = package_id(status), ability = package_id(ability),
        class = package_id(class);
    UPDATE grid_spots SET status = package_id(status);
    UPDATE achievements SET achievement = REPLACE(achievement, 'stock/class/stock/', 'stock/class/stock-gameplay:'),
        parts = REPLACE(parts, 'stock/class/stock/', 'stock/class/stock-gameplay:');",
    // Admins: a player can be an admin of the Game, which gives each of their characters the
    // admin commands in play. A character brought over as a system admin makes its player one.
    "ALTER TABLE players ADD COLUMN admin INTEGER NOT NULL DEFAULT 0;
    UPDATE players SET admin = 1 WHERE id IN (SELECT user_id FROM characters WHERE system_admin != 0);
    ALTER TABLE characters DROP COLUMN system_admin;",
    // A character has its own keys still while it plays with its player's: has_keys says it has
    // some, and own_keys that it plays with them.
    "ALTER TABLE characters ADD COLUMN has_keys INTEGER NOT NULL DEFAULT 0;
    UPDATE characters SET has_keys = own_keys;",
    // The way a character most recently came into a dungeon.
    "ALTER TABLE characters ADD COLUMN came_in_dungeon TEXT;
    ALTER TABLE characters ADD COLUMN came_in_way TEXT;",
    // Whether that way's a Linkstone, and the last Linkstone a character used out in the world.
    "ALTER TABLE characters ADD COLUMN came_in_by_stone INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE characters ADD COLUMN return_stone TEXT;",
    // The flags a character has: what the game remembers of it.
    "CREATE TABLE character_flags (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        flag TEXT NOT NULL,
        PRIMARY KEY (character_id, flag)
    ) STRICT;",
    // What the Game's World no longer defines, kept out of play: a row per thing a character had,
    // with its kind, the id it names and the thing as the game sees it, as JSON.
    "CREATE TABLE IF NOT EXISTS hidden (
        id INTEGER PRIMARY KEY,
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        thing TEXT NOT NULL,
        value TEXT NOT NULL
    ) STRICT;",
    // The Taverns whose rosters the game has made, and the hirelings it made for each, by the
    // Tavern, `<continent>/<id>`, and their place in its roster.
    "CREATE TABLE IF NOT EXISTS rosters (
        tavern TEXT PRIMARY KEY
    ) STRICT;
    CREATE TABLE IF NOT EXISTS hirelings (
        tavern TEXT NOT NULL REFERENCES rosters (tavern) ON DELETE CASCADE,
        place INTEGER NOT NULL,
        name TEXT NOT NULL,
        origin TEXT NOT NULL,
        class TEXT NOT NULL,
        specialization TEXT NOT NULL,
        look TEXT NOT NULL DEFAULT '{}',
        PRIMARY KEY (tavern, place)
    ) STRICT;",
    // The hirelings each character manages as its party's leader, kept to come back with it, in
    // the order they were hired: each by the Tavern it came from and its place there, and who
    // it is.
    "CREATE TABLE IF NOT EXISTS hired (
        character_id INTEGER NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
        slot INTEGER NOT NULL,
        tavern TEXT NOT NULL,
        place INTEGER NOT NULL,
        name TEXT NOT NULL,
        origin TEXT NOT NULL,
        class TEXT NOT NULL,
        specialization TEXT NOT NULL,
        look TEXT NOT NULL DEFAULT '{}',
        PRIMARY KEY (character_id, slot)
    ) STRICT;",
];

/// A way into a dungeon: a portal by its id there, or a Linkstone by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameIn {
    pub dungeon: String,
    pub way: String,
    /// Whether it's a Linkstone.
    pub stone: bool,
}

/// A character's level and experience, as the game keeps them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub level: i64,
    pub xp: i64,
    pub rested: f64,
    pub resting: bool,
    /// When rested was worked out.
    pub rested_at: String,
}

/// An open save file.
pub struct Saves {
    conn: Connection,
}

impl Saves {
    /// Opens the save file at `path`, making it if there's none, and brings its schema up to date.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::setup(Connection::open(path)?)
    }

    /// Copies the whole save file to `path`, as one file however much of it is still in its
    /// write-ahead log. `path` mustn't be there yet.
    pub fn copy_to(&self, path: &Path) -> Result<()> {
        self.conn
            .execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// A save file in memory, for tests.
    pub fn in_memory() -> Result<Self> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(conn: Connection) -> Result<Self> {
        // WAL lets the server read while the saver writes; NORMAL sync is safe with WAL.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        package_ids::register(&conn)?;
        let mut saves = Saves { conn };
        // A new file has no migrations yet, and gets them all. One that has some but not all
        // is upgraded only in Manage, which keeps it as it was first.
        let have = saves.version()?;
        if have > 0 && have < MIGRATIONS.len() {
            return Err(Error::Older {
                have,
                know: MIGRATIONS.len(),
            });
        }
        saves.migrate()?;
        Ok(saves)
    }

    /// Upgrades the save file at `path` to this version, running every migration it hasn't had:
    /// how many ran. Manage does this, once it's kept the file as it was. One from a newer server
    /// is refused.
    pub fn upgrade(path: impl AsRef<Path>) -> Result<usize> {
        let conn = Connection::open(path)?;
        package_ids::register(&conn)?;
        let mut saves = Saves { conn };
        let have = saves.version()?;
        saves.migrate()?;
        Ok(MIGRATIONS.len() - have)
    }

    /// Whether the save file at `path` is from an older server, and has to be upgraded before
    /// it's opened. A new or missing file isn't.
    pub fn needs_upgrade(path: impl AsRef<Path>) -> Result<bool> {
        if !path.as_ref().exists() {
            return Ok(false);
        }
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let have: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let have = usize::try_from(have).unwrap_or(usize::MAX);
        Ok(have > 0 && have < MIGRATIONS.len())
    }

    /// Copies the save file at `from` to `to`, which mustn't be there yet, as one file however
    /// much of it is still in its write-ahead log, as it is: an older one isn't upgraded.
    pub fn copy_file(from: impl AsRef<Path>, to: &Path) -> Result<()> {
        let conn = Connection::open_with_flags(from, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.execute("VACUUM INTO ?1", [to.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// How many migrations the file's had.
    fn version(&self) -> Result<usize> {
        let have: i64 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        Ok(usize::try_from(have).unwrap_or(usize::MAX))
    }

    fn migrate(&mut self) -> Result<()> {
        let have: i64 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let have = usize::try_from(have).unwrap_or(usize::MAX);
        if have > MIGRATIONS.len() {
            return Err(Error::Newer {
                have,
                know: MIGRATIONS.len(),
            });
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(have) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i64::try_from(i + 1).unwrap_or(i64::MAX))?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Adds a character from Rails' export, or updates the one with its id. A name another character
    /// has already is an error.
    pub fn import_character(&self, c: &Character) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        import(&tx, c)?;
        tx.commit()?;
        Ok(())
    }

    /// Imports characters from Rails' export all at once: if one fails, none are kept.
    pub fn import_characters(&mut self, characters: &[Character]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        for c in characters {
            import(&tx, c)?;
        }
        tx.commit()?;
        Ok(characters.len())
    }

    /// The character with this name, whatever its case, if there is one.
    pub fn character_by_name(&self, name: &str) -> Result<Option<Character>> {
        let row = self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM characters WHERE name = ?1"),
                [name],
                read_row,
            )
            .optional()?;
        self.whole(row)
    }

    /// The character with this id, if there is one.
    pub fn character(&self, id: i64) -> Result<Option<Character>> {
        let row = self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM characters WHERE id = ?1"),
                [id],
                read_row,
            )
            .optional()?;
        self.whole(row)
    }

    /// The player's character with this id, to play, going by its player's name. None if there's
    /// no such character, it isn't that player's, or it or its player is deleted.
    pub fn to_play(&self, player: &str, id: i64) -> Result<Option<Character>> {
        let Some(mut c) = self.character(id)? else {
            return Ok(None);
        };
        let deleted: bool = self.conn.query_row(
            "SELECT c.deleted_at IS NOT NULL OR p.deleted_at IS NOT NULL
             FROM characters c LEFT JOIN players p ON p.id = c.user_id WHERE c.id = ?1",
            [id],
            |r| Ok(r.get::<_, Option<bool>>(0)?.unwrap_or(false)),
        )?;
        if deleted {
            return Ok(None);
        }
        match self.player_name(c.user_id)? {
            Some(name) if name.eq_ignore_ascii_case(player.trim()) => {
                c.name = name;
                Ok(Some(c))
            }
            _ => Ok(None),
        }
    }

    /// A player's characters, highest level first.
    pub fn characters_of(&self, player: &str) -> Result<Vec<Listed>> {
        listing::characters_of(&self.conn, player)
    }

    /// The player with this name, whatever its case: their id and password hash, if they've set one.
    pub fn player(&self, name: &str) -> Result<Option<(i64, Option<String>)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, password FROM players WHERE name = ?1",
                [name.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// The player with this name, added if they're new, by id.
    pub fn add_player(&self, name: &str) -> Result<i64> {
        add_player(&self.conn, name)
    }

    /// Sets a player's password hash, adding the player if they're new, and gives their id.
    pub fn set_password(&self, name: &str, hash: &str) -> Result<i64> {
        let tx = self.conn.unchecked_transaction()?;
        let id = add_player(&tx, name)?;
        tx.execute(
            "UPDATE players SET password = ?2 WHERE id = ?1",
            params![id, hash],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Gives every player who has no password `hash`, so none can be claimed by name. Gives how
    /// many it locked.
    pub fn lock_passwordless(&self, hash: &str) -> Result<usize> {
        Ok(self
            .conn
            .execute("UPDATE players SET password = ?1 WHERE password IS NULL", [hash])?)
    }

    /// A server setting, if it's set.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    /// Sets a server setting, or clears it.
    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?,
            None => self.conn.execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    /// Keeps an invite, by its code's hash, made at `made_at`, and gives its id.
    pub fn add_invite(&self, code: &str, made_at: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO invites (code, made_at) VALUES (?1, ?2)",
            params![code, made_at],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// The invites no one has claimed: their ids and codes' hashes.
    pub fn open_invites(&self) -> Result<Vec<(i64, String)>> {
        let mut q = self
            .conn
            .prepare("SELECT id, code FROM invites WHERE player_id IS NULL ORDER BY id")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Gives an invite to a player, unless someone has it already. Says whether they got it.
    pub fn claim_invite(&self, id: i64, player_id: i64) -> Result<bool> {
        let changed = self.conn.execute(
            "UPDATE invites SET player_id = ?2 WHERE id = ?1 AND player_id IS NULL",
            params![id, player_id],
        )?;
        Ok(changed == 1)
    }

    /// The name of the player with this id, if there is one.
    pub fn player_name(&self, id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT name FROM players WHERE id = ?1", [id], |r| r.get(0))
            .optional()?)
    }

    /// Makes a character from a player's choices, and the player if they're new here, and gives
    /// its id. It's level 1 with nothing, and enters where its origin starts. The game checks the
    /// choices against the world first.
    pub fn create_character(&self, new: &NewCharacter) -> Result<i64> {
        let tx = self.conn.unchecked_transaction()?;
        let player_id = add_player(&tx, &new.player)?;
        let player: String = tx.query_row("SELECT name FROM players WHERE id = ?1", [player_id], |r| {
            r.get(0)
        })?;
        let id: i64 = tx.query_row("SELECT COALESCE(MAX(id), 0) + 1 FROM characters", [], |r| {
            r.get(0)
        })?;
        // Characters go by their player's name; the one the file keeps only has to be its own.
        tx.execute(
            "INSERT INTO characters (id, user_id, persona_id, name, handle, look, origin, class)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                player_id,
                PLAYER_PERSONAS + player_id,
                format!("#{id}"),
                player,
                serde_json::to_string(&new.look)?,
                new.origin,
                (!new.class.is_empty()).then_some(&new.class)
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// A character from its row, with what it wears and carries and what it has looted.
    fn whole(&self, row: Option<CharacterRow>) -> Result<Option<Character>> {
        let Some(row) = row else { return Ok(None) };
        let mut c = row.into_character()?;
        let mut q = self
            .conn
            .prepare("SELECT slot, entry FROM backpack WHERE character_id = ?1 ORDER BY slot")?;
        for r in q.query_map([c.id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (slot, entry) = r?;
            put_in(&mut c.backpack, slot, serde_json::from_str(&entry)?);
        }
        let mut q = self
            .conn
            .prepare("SELECT slot, entry FROM equipment WHERE character_id = ?1 ORDER BY slot")?;
        for r in q.query_map([c.id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (slot, entry) = r?;
            c.equipment.insert(slot, serde_json::from_str(&entry)?);
        }
        let mut q = self
            .conn
            .prepare("SELECT bag_slot, item, size FROM bags WHERE character_id = ?1 ORDER BY bag_slot")?;
        for r in q.query_map([c.id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })? {
            let (k, item, size) = r?;
            let bag = Bag {
                item: serde_json::from_str(&item)?,
                slots: vec![None; usize::try_from(size).unwrap_or(0)],
            };
            put_in(&mut c.bags, k, bag);
        }
        let mut q = self.conn.prepare(
            "SELECT bag_slot, slot, entry FROM bag_items WHERE character_id = ?1 ORDER BY bag_slot, slot",
        )?;
        for r in q.query_map([c.id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))
        })? {
            let (k, slot, entry) = r?;
            let bag = usize::try_from(k).ok().and_then(|k| c.bags.get_mut(k)?.as_mut());
            if let Some(bag) = bag {
                put_in(&mut bag.slots, slot, serde_json::from_str(&entry)?);
            }
        }
        let mut q = self
            .conn
            .prepare("SELECT object, at FROM looted WHERE character_id = ?1 ORDER BY object")?;
        for r in q.query_map([c.id], |r| {
            Ok(LootedObject {
                object: r.get(0)?,
                at: r.get(1)?,
            })
        })? {
            c.looted.push(r?);
        }
        let mut q = self.conn.prepare(
            "SELECT quest, objectives, completed, failed FROM quests WHERE character_id = ?1 ORDER BY quest",
        )?;
        for r in q.query_map([c.id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get(2)?,
                r.get(3)?,
            ))
        })? {
            let (quest, objectives, completed, failed) = r?;
            c.quests.push(QuestProgress {
                quest,
                objectives: serde_json::from_str(&objectives)?,
                completed,
                failed,
            });
        }
        let mut q = self.conn.prepare(
            "SELECT faction, points, at_war, inactive, watched FROM standings WHERE character_id = ?1
             ORDER BY faction",
        )?;
        for r in q.query_map([c.id], |r| {
            Ok(Standing {
                faction: r.get(0)?,
                points: r.get(1)?,
                at_war: r.get(2)?,
                inactive: r.get(3)?,
                watched: r.get(4)?,
            })
        })? {
            c.standings.push(r?);
        }
        let mut q = self.conn.prepare(
            "SELECT profession, skill, rank, inspiration, inspiration_at FROM professions
             WHERE character_id = ?1 ORDER BY profession",
        )?;
        for r in q.query_map([c.id], |r| {
            Ok(KnownProfession {
                id: r.get(0)?,
                skill: r.get(1)?,
                rank: r.get(2)?,
                inspiration: r.get(3)?,
                inspiration_at: r.get(4)?,
                recipes: Vec::new(),
            })
        })? {
            c.professions.push(r?);
        }
        let mut q = self.conn.prepare(
            "SELECT recipe FROM known_recipes WHERE character_id = ?1 AND profession = ?2 ORDER BY recipe",
        )?;
        for p in &mut c.professions {
            for r in q.query_map(params![c.id, p.id], |r| r.get::<_, String>(0))? {
                p.recipes.push(r?);
            }
        }
        self.social_of(&mut c)?;
        self.records_of(&mut c)?;
        self.kept_of(&mut c)?;
        c.grid_spots = self.grid_spots(c.id)?;
        Ok(Some(c))
    }

    /// Keeps where a character is with a quest, in place of what was kept.
    pub fn save_quest(&self, id: i64, p: &QuestProgress) -> Result<()> {
        save_quest(&self.conn, id, p)
    }

    /// Forgets a quest a character dropped.
    pub fn drop_quest(&self, id: i64, quest: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM quests WHERE character_id = ?1 AND quest = ?2",
            params![id, quest],
        )?;
        Ok(())
    }

    /// Keeps a profession a character has, by its id, in place of what was kept, or forgets it
    /// with None.
    pub fn save_profession(&mut self, id: i64, profession: &str, k: Option<&KnownProfession>) -> Result<()> {
        let tx = self.conn.transaction()?;
        save_profession(&tx, id, profession, k)?;
        tx.commit()?;
        Ok(())
    }

    /// Keeps a character's standing with a faction.
    pub fn save_standing(&self, id: i64, s: &Standing) -> Result<()> {
        save_standing(&self.conn, id, s)
    }

    /// Keeps a character's level and experience. Says whether there was such a character.
    pub fn save_progress(&self, id: i64, p: &Progress) -> Result<bool> {
        let n = self.conn.execute(
            "UPDATE characters SET level = ?2, xp = ?3, rested = ?4, resting = ?5, rested_at = ?6 WHERE id = ?1",
            params![id, p.level.max(1), p.xp, p.rested, p.resting, p.rested_at],
        )?;
        Ok(n == 1)
    }

    /// Keeps a character's death, or that it's alive with None. Says whether there was such a
    /// character.
    pub fn save_death(&self, id: i64, d: Option<&Death>) -> Result<bool> {
        let corpse = d.and_then(|d| d.corpse.as_ref());
        let n = self.conn.execute(
            "UPDATE characters SET death_state = ?2, died_at = ?3, corpse_continent = ?4, corpse_x = ?5,
                corpse_y = ?6, corpse_z = ?7 WHERE id = ?1",
            params![
                id,
                d.map_or("", |d| d.state.as_str()),
                d.map_or("", |d| d.died_at.as_str()),
                corpse.map(|c| c.continent.as_str()),
                corpse.map(|c| c.at[0]),
                corpse.map(|c| c.at[1]),
                corpse.map(|c| c.at[2]),
            ],
        )?;
        Ok(n == 1)
    }

    /// Keeps the innkeeper a character calls home, or none.
    /// Keeps the class a character chose.
    pub fn save_class(&self, id: i64, class: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET class = ?2 WHERE id = ?1",
            params![id, class],
        )?;
        Ok(())
    }

    pub fn save_home(&self, id: i64, home: &str) -> Result<()> {
        let home = (!home.is_empty()).then_some(home);
        self.conn
            .execute("UPDATE characters SET home = ?2 WHERE id = ?1", params![id, home])?;
        Ok(())
    }

    /// The way each character that's been in a dungeon most recently came into one.
    pub fn ways_in(&self) -> Result<Vec<(i64, CameIn)>> {
        let mut q = self.conn.prepare(
            "SELECT id, came_in_dungeon, came_in_way, came_in_by_stone FROM characters
             WHERE came_in_dungeon IS NOT NULL AND came_in_way IS NOT NULL ORDER BY id",
        )?;
        let rows = q.query_map([], |r| {
            let (dungeon, way, stone) = (r.get(1)?, r.get(2)?, r.get(3)?);
            Ok((r.get(0)?, CameIn { dungeon, way, stone }))
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Keeps the way a character most recently came into a dungeon.
    pub fn save_came_in(&self, id: i64, w: &CameIn) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET came_in_dungeon = ?2, came_in_way = ?3, came_in_by_stone = ?4
             WHERE id = ?1",
            params![id, w.dungeon, w.way, w.stone],
        )?;
        Ok(())
    }

    /// The last Linkstone each character used out in the world, by name, for those that have.
    pub fn return_stones(&self) -> Result<Vec<(i64, String)>> {
        let mut q = self
            .conn
            .prepare("SELECT id, return_stone FROM characters WHERE return_stone IS NOT NULL ORDER BY id")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Keeps the last Linkstone a character used out in the world.
    pub fn save_return_stone(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET return_stone = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    /// Keeps the summons that stay with a character. Says whether there was such a character.
    pub fn save_summons(&self, id: i64, summons: &[Summon]) -> Result<bool> {
        let n = self.conn.execute(
            "UPDATE characters SET summons = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(summons)?],
        )?;
        Ok(n == 1)
    }

    /// Keeps what a character wears and carries, its gold and whether it's had its starting gear,
    /// all at once. Says whether there was such a character.
    pub fn save_gear(&self, id: i64, gear: &Gear) -> Result<bool> {
        let tx = self.conn.unchecked_transaction()?;
        let n = save_gear(&tx, id, gear)?;
        tx.commit()?;
        Ok(n)
    }

    /// Keeps when a character last looted a lootable placed object, by its key.
    pub fn save_looted(&self, id: i64, looted: &LootedObject) -> Result<()> {
        self.conn.execute(
            "INSERT INTO looted (character_id, object, at) VALUES (?1, ?2, ?3)
             ON CONFLICT (character_id, object) DO UPDATE SET at = excluded.at",
            params![id, looted.object, looted.at],
        )?;
        Ok(())
    }

    /// Keeps where a character is. Says whether there was such a character.
    pub fn save_position(&self, id: i64, pos: &Position) -> Result<bool> {
        let n = self.conn.execute(
            "UPDATE characters SET continent = ?2, x = ?3, y = ?4, z = ?5, yaw = ?6 WHERE id = ?1",
            params![id, pos.continent, pos.at[0], pos.at[1], pos.at[2], pos.yaw],
        )?;
        Ok(n == 1)
    }

    /// Keeps a character's specialization and talents. Says whether there was such a character.
    pub fn save_build(
        &self,
        id: i64,
        specialization: &str,
        talents: &std::collections::BTreeMap<String, String>,
    ) -> Result<bool> {
        let spec = Some(specialization).filter(|s| !s.is_empty());
        let n = self.conn.execute(
            "UPDATE characters SET specialization = ?2, talents = ?3 WHERE id = ?1",
            params![id, spec, serde_json::to_string(talents)?],
        )?;
        Ok(n == 1)
    }

    /// How many characters there are.
    pub fn character_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM characters", [], |r| r.get(0))?)
    }
}

/// Adds or updates one character from Rails' export.
/// The player with this name, added if they're new, by id. A new player's id is past every
/// account's, so no character from Rails is taken for theirs.
fn add_player(conn: &Connection, name: &str) -> Result<i64> {
    let name = name.trim();
    conn.execute(
        "INSERT OR IGNORE INTO players (id, name) VALUES (
            (SELECT MAX(COALESCE((SELECT MAX(id) FROM players), 0),
                        COALESCE((SELECT MAX(user_id) FROM characters), 0)) + 1),
            ?1)",
        [name],
    )?;
    Ok(conn.query_row("SELECT id FROM players WHERE name = ?1", [name], |r| r.get(0))?)
}

fn import(conn: &Connection, c: &Character) -> Result<()> {
    let pos = c.position.as_ref();
    conn.execute(
        "INSERT INTO characters (id, user_id, persona_id, name, handle, look, origin, start,
            class, level, xp, rested, resting, rested_at, specialization, talents, bars, phone_bars,
            continent, x, y, z, yaw, home, gold, title, starting_given, achievements_version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28)
         ON CONFLICT (id) DO UPDATE SET
            user_id = excluded.user_id,
            persona_id = excluded.persona_id,
            name = excluded.name,
            handle = excluded.handle,
            look = excluded.look,
            origin = excluded.origin,
            start = excluded.start,
            class = excluded.class,
            level = excluded.level,
            xp = excluded.xp,
            rested = excluded.rested,
            resting = excluded.resting,
            rested_at = excluded.rested_at,
            specialization = excluded.specialization,
            talents = excluded.talents,
            bars = excluded.bars,
            phone_bars = excluded.phone_bars,
            continent = excluded.continent,
            x = excluded.x,
            y = excluded.y,
            z = excluded.z,
            yaw = excluded.yaw,
            home = excluded.home,
            gold = excluded.gold,
            title = excluded.title,
            starting_given = excluded.starting_given,
            achievements_version = excluded.achievements_version",
        params![
            c.id,
            c.user_id,
            c.persona_id,
            c.name,
            c.handle,
            serde_json::to_string(&c.look)?,
            c.origin,
            c.start,
            c.class,
            c.level.max(1),
            c.xp,
            c.rested,
            c.resting,
            c.rested_at,
            c.specialization,
            serde_json::to_string(&c.talents)?,
            c.bars.as_ref().map(serde_json::to_string).transpose()?,
            c.phone_bars.as_ref().map(serde_json::to_string).transpose()?,
            pos.map(|p| p.continent.as_str()),
            pos.map(|p| p.at[0]),
            pos.map(|p| p.at[1]),
            pos.map(|p| p.at[2]),
            pos.map_or(0.0, |p| p.yaw),
            c.home,
            c.gold,
            c.title,
            c.starting_given,
            c.achievements_version,
        ],
    )?;
    if c.system_admin {
        conn.execute("UPDATE players SET admin = 1 WHERE id = ?1", [c.user_id])?;
    }
    let kept = c.kept.as_ref();
    let death = kept.and_then(|k| k.death.as_ref());
    let corpse = death.and_then(|d| d.corpse.as_ref());
    conn.execute(
        "UPDATE characters SET death_state = ?2, died_at = ?3, corpse_continent = ?4, corpse_x = ?5,
            corpse_y = ?6, corpse_z = ?7, summons = ?8 WHERE id = ?1",
        params![
            c.id,
            death.map_or("", |d| d.state.as_str()),
            death.map_or("", |d| d.died_at.as_str()),
            corpse.map(|c| c.continent.as_str()),
            corpse.map(|c| c.at[0]),
            corpse.map(|c| c.at[1]),
            corpse.map(|c| c.at[2]),
            serde_json::to_string(&kept.map_or(&[][..], |k| &k.summons[..]))?,
        ],
    )?;
    save_gear(
        conn,
        c.id,
        &Gear {
            equipment: c.equipment.clone(),
            backpack: c.backpack.clone(),
            bags: c.bags.clone(),
            gold: c.gold,
            starting_given: c.starting_given,
        },
    )?;
    conn.execute("DELETE FROM quests WHERE character_id = ?1", [c.id])?;
    for p in &c.quests {
        save_quest(conn, c.id, p)?;
    }
    conn.execute("DELETE FROM standings WHERE character_id = ?1", [c.id])?;
    for s in &c.standings {
        save_standing(conn, c.id, s)?;
    }
    conn.execute("DELETE FROM professions WHERE character_id = ?1", [c.id])?;
    for p in &c.professions {
        save_profession(conn, c.id, &p.id, Some(p))?;
    }
    social::import_social(conn, c)?;
    records::import_records(conn, c)?;
    let kept = c.kept.clone().filter(|k| !k.at.is_empty()).unwrap_or_default();
    kept::save_kept(conn, c.id, &kept)?;
    conn.execute("DELETE FROM looted WHERE character_id = ?1", [c.id])?;
    for l in &c.looted {
        conn.execute(
            "INSERT INTO looted (character_id, object, at) VALUES (?1, ?2, ?3)",
            params![c.id, l.object, l.at],
        )?;
    }
    Ok(())
}

fn save_quest(conn: &Connection, id: i64, p: &QuestProgress) -> Result<()> {
    conn.execute(
        "INSERT INTO quests (character_id, quest, objectives, completed, failed) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (character_id, quest) DO UPDATE SET objectives = excluded.objectives,
            completed = excluded.completed, failed = excluded.failed",
        params![
            id,
            p.quest,
            serde_json::to_string(&p.objectives)?,
            p.completed,
            p.failed
        ],
    )?;
    Ok(())
}

fn save_profession(conn: &Connection, id: i64, profession: &str, k: Option<&KnownProfession>) -> Result<()> {
    conn.execute(
        "DELETE FROM professions WHERE character_id = ?1 AND profession = ?2",
        params![id, profession],
    )?;
    let Some(k) = k else { return Ok(()) };
    conn.execute(
        "INSERT INTO professions (character_id, profession, skill, rank, inspiration, inspiration_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, profession, k.skill, k.rank, k.inspiration, k.inspiration_at],
    )?;
    let mut q = conn.prepare(
        "INSERT OR IGNORE INTO known_recipes (character_id, profession, recipe) VALUES (?1, ?2, ?3)",
    )?;
    for r in &k.recipes {
        q.execute(params![id, profession, r])?;
    }
    Ok(())
}

fn save_standing(conn: &Connection, id: i64, s: &Standing) -> Result<()> {
    conn.execute(
        "INSERT INTO standings (character_id, faction, points, at_war, inactive, watched)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (character_id, faction) DO UPDATE SET points = excluded.points,
            at_war = excluded.at_war, inactive = excluded.inactive, watched = excluded.watched",
        params![id, s.faction, s.points, s.at_war, s.inactive, s.watched],
    )?;
    Ok(())
}

/// Puts what a character wears and carries in place of what was there.
pub(crate) fn save_gear(conn: &Connection, id: i64, g: &Gear) -> Result<bool> {
    let n = conn.execute(
        "UPDATE characters SET gold = ?2, starting_given = ?3 WHERE id = ?1",
        params![id, g.gold, g.starting_given],
    )?;
    if n != 1 {
        return Ok(false);
    }
    conn.execute("DELETE FROM backpack WHERE character_id = ?1", [id])?;
    conn.execute("DELETE FROM equipment WHERE character_id = ?1", [id])?;
    conn.execute("DELETE FROM bags WHERE character_id = ?1", [id])?;
    save_backpack(conn, id, &g.backpack)?;
    for (slot, e) in &g.equipment {
        conn.execute(
            "INSERT INTO equipment (character_id, slot, entry) VALUES (?1, ?2, ?3)",
            params![id, slot, serde_json::to_string(e)?],
        )?;
    }
    for (k, bag) in g.bags.iter().enumerate() {
        let Some(bag) = bag else { continue };
        conn.execute(
            "INSERT INTO bags (character_id, bag_slot, item, size) VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                k as i64,
                serde_json::to_string(&bag.item)?,
                bag.slots.len() as i64
            ],
        )?;
        for (slot, e) in bag.slots.iter().enumerate() {
            if let Some(e) = e {
                conn.execute(
                    "INSERT INTO bag_items (character_id, bag_slot, slot, entry) VALUES (?1, ?2, ?3, ?4)",
                    params![id, k as i64, slot as i64, serde_json::to_string(e)?],
                )?;
            }
        }
    }
    Ok(true)
}

/// Adds rows for a backpack's slots, into a backpack emptied first.
fn save_backpack(conn: &Connection, id: i64, backpack: &[Option<Entry>]) -> Result<()> {
    for (slot, e) in backpack.iter().enumerate() {
        if let Some(e) = e {
            conn.execute(
                "INSERT INTO backpack (character_id, slot, entry) VALUES (?1, ?2, ?3)",
                params![id, slot as i64, serde_json::to_string(e)?],
            )?;
        }
    }
    Ok(())
}

/// Puts a thing at a place in a list, growing it with empty places to reach it.
fn put_in<T: Clone>(list: &mut Vec<Option<T>>, at: i64, t: T) {
    let at = usize::try_from(at).unwrap_or(0);
    if list.len() <= at {
        list.resize(at + 1, None);
    }
    list[at] = Some(t);
}

/// A character's columns, with `system_admin` saying whether its player is an admin.
const COLUMNS: &str = "id, user_id, persona_id, name, handle, look, origin, start, class, level, xp, rested,
    resting, rested_at, specialization, talents, bars, phone_bars, continent, x, y, z, yaw, home, gold, title,
    COALESCE((SELECT admin FROM players WHERE players.id = characters.user_id), 0) AS system_admin, starting_given, achievements_version, death_state, died_at, corpse_continent, corpse_x,
    corpse_y, corpse_z, summons";

/// A characters row as read, before its JSON columns are parsed.
struct CharacterRow {
    c: Character,
    look: String,
    talents: String,
    bars: Option<String>,
    phone_bars: Option<String>,
    death: Option<Death>,
    summons: String,
}

fn read_row(r: &Row) -> rusqlite::Result<CharacterRow> {
    let continent: Option<String> = r.get("continent")?;
    let (x, y, z): (Option<f64>, Option<f64>, Option<f64>) = (r.get("x")?, r.get("y")?, r.get("z")?);
    let position = match (continent, x, y, z) {
        (Some(continent), Some(x), Some(y), Some(z)) => Some(Position {
            continent,
            at: [x, y, z],
            yaw: r.get("yaw")?,
        }),
        _ => None,
    };
    let c = Character {
        id: r.get("id")?,
        user_id: r.get("user_id")?,
        persona_id: r.get("persona_id")?,
        name: r.get("name")?,
        handle: r.get("handle")?,
        origin: r.get("origin")?,
        start: r.get("start")?,
        class: r.get("class")?,
        level: r.get("level")?,
        xp: r.get("xp")?,
        rested: r.get("rested")?,
        resting: r.get("resting")?,
        rested_at: r.get("rested_at")?,
        specialization: r.get("specialization")?,
        position,
        home: r.get("home")?,
        gold: r.get("gold")?,
        title: r.get("title")?,
        system_admin: r.get("system_admin")?,
        starting_given: r.get("starting_given")?,
        achievements_version: r.get("achievements_version")?,
        ..Default::default()
    };
    let state: String = r.get("death_state")?;
    let corpse = match (
        r.get::<_, Option<String>>("corpse_continent")?,
        r.get::<_, Option<f64>>("corpse_x")?,
        r.get::<_, Option<f64>>("corpse_y")?,
        r.get::<_, Option<f64>>("corpse_z")?,
    ) {
        (Some(continent), Some(x), Some(y), Some(z)) => Some(Corpse {
            continent,
            at: [x, y, z],
        }),
        _ => None,
    };
    let death = (!state.is_empty()).then(|| -> rusqlite::Result<Death> {
        Ok(Death {
            state,
            died_at: r.get("died_at")?,
            corpse,
        })
    });
    Ok(CharacterRow {
        death: death.transpose()?,
        summons: r.get("summons")?,
        c,
        look: r.get("look")?,
        talents: r.get("talents")?,
        bars: r.get("bars")?,
        phone_bars: r.get("phone_bars")?,
    })
}

impl CharacterRow {
    fn into_character(self) -> Result<Character> {
        let mut c = self.c;
        c.look = serde_json::from_str(&self.look)?;
        c.talents = serde_json::from_str(&self.talents)?;
        c.bars = self.bars.as_deref().map(serde_json::from_str).transpose()?;
        c.phone_bars = self.phone_bars.as_deref().map(serde_json::from_str).transpose()?;
        let summons: Vec<Summon> = serde_json::from_str(&self.summons)?;
        if self.death.is_some() || !summons.is_empty() {
            c.kept = Some(Kept {
                death: self.death,
                summons,
                ..Kept::default()
            });
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ada() -> Character {
        Character {
            id: 7,
            persona_id: 3,
            user_id: 1,
            name: "Ada".into(),
            look: json!({"hair": "red"}),
            class: Some("knight".into()),
            level: 4,
            talents: [("a".to_string(), "b".to_string())].into(),
            bars: Some(vec![vec!["strike".into()]]),
            position: Some(Position {
                continent: "north".into(),
                at: [1.0, 2.0, 3.0],
                yaw: 0.5,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn a_player_makes_characters_that_go_by_their_name() {
        let saves = Saves::in_memory().unwrap();
        saves.import_character(&ada()).unwrap();
        let new = NewCharacter {
            player: " Nev ".into(),
            origin: "stock/human".into(),
            class: "stock/knight".into(),
            look: json!({"hair": "red"}).as_object().unwrap().clone(),
        };
        let first = saves.create_character(&new).unwrap();
        let second = saves
            .create_character(&NewCharacter {
                player: "NEV".into(),
                ..new.clone()
            })
            .unwrap();
        assert_eq!((first, second), (8, 9));

        let c = saves.to_play("nev", first).unwrap().unwrap();
        assert_eq!(c.name, "Nev");
        assert_eq!(c.handle, "Nev");
        assert_eq!(c.origin.as_deref(), Some("stock/human"));
        assert_eq!(c.class.as_deref(), Some("stock/knight"));
        assert_eq!(c.look, json!({"hair": "red"}));
        assert_eq!(c.level, 1);
        assert_eq!(c.position, None);
        assert_eq!(saves.to_play("Nev", second).unwrap().unwrap().user_id, c.user_id);
        assert_eq!(c.persona_id, PLAYER_PERSONAS + c.user_id);
        let people = saves.people().unwrap();
        let nevs: Vec<_> = people
            .characters
            .iter()
            .filter(|p| p.user_id == c.user_id)
            .collect();
        assert_eq!(nevs.len(), 2);
        assert!(nevs.iter().all(|p| p.name == "Nev" && p.persona == c.persona_id));
        let ada = people.characters.iter().find(|p| p.id == 7).unwrap();
        assert_eq!(ada.name, "Ada", "a character from Rails keeps its own name");

        assert_eq!(saves.to_play("someone", first).unwrap(), None);
        assert_eq!(saves.to_play("Nev", 7).unwrap(), None, "Ada has no player");
        assert_eq!(saves.to_play("Nev", 99).unwrap(), None);
    }

    #[test]
    fn players_keep_passwords_and_invites_go_to_the_first_to_claim_them() {
        let saves = Saves::in_memory().unwrap();
        assert_eq!(saves.player("Nev").unwrap(), None);
        let nev = saves.set_password(" Nev ", "hash1").unwrap();
        assert_eq!(saves.player("NEV").unwrap(), Some((nev, Some("hash1".into()))));
        assert_eq!(saves.set_password("nev", "hash2").unwrap(), nev);
        assert_eq!(saves.player("Nev").unwrap(), Some((nev, Some("hash2".into()))));
        let ada = saves.add_player("Ada").unwrap();
        assert_eq!(saves.lock_passwordless("locked").unwrap(), 1);
        assert_eq!(saves.player("Ada").unwrap(), Some((ada, Some("locked".into()))));
        assert_eq!(saves.player("Nev").unwrap(), Some((nev, Some("hash2".into()))));

        assert_eq!(saves.setting("login").unwrap(), None);
        saves.set_setting("login", Some("open")).unwrap();
        saves.set_setting("login", Some("invite")).unwrap();
        assert_eq!(saves.setting("login").unwrap().as_deref(), Some("invite"));
        saves.set_setting("login", None).unwrap();
        assert_eq!(saves.setting("login").unwrap(), None);

        let first = saves.add_invite("code1", "2026-12-09").unwrap();
        let second = saves.add_invite("code2", "2026-12-09").unwrap();
        assert!(saves.claim_invite(first, nev).unwrap());
        assert!(!saves.claim_invite(first, nev).unwrap());
        assert_eq!(saves.open_invites().unwrap(), [(second, "code2".to_string())]);
    }

    #[test]
    fn a_save_from_before_packages_names_its_stock_ids_with_their_packages() {
        let mut saves = Saves::in_memory().unwrap();
        let id = saves
            .create_character(&NewCharacter {
                player: "Ada".into(),
                origin: "stock/human".into(),
                class: "stock/knight".into(),
                ..Default::default()
            })
            .unwrap();
        saves
            .conn
            .execute_batch(&format!(
                r#"INSERT INTO backpack VALUES ({id}, 0, '{{"item":"stock/oat-cake","count":3}}');
                INSERT INTO bags VALUES ({id}, 0, 'tailoring/linen-bag', 6);
                UPDATE characters SET cooldowns = '{{"item:stock/oat-cake":12.5}}',
                    title = 'stock/class/stock/knight' WHERE id = {id};
                INSERT INTO grid_spots VALUES ({id}, 'top', 'item:stock/oat-cake:fed', '', 'icon');
                INSERT INTO achievements VALUES ({id}, 'stock/class/stock/knight', 1, '[]', NULL),
                    ({id}, 'stock/kills/10', 10, '[]', NULL);"#
            ))
            .unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("package_ids(entry)"))
            .unwrap();
        unmake_admins(&saves);
        saves.conn.pragma_update(None, "user_version", at as i64).unwrap();
        saves.migrate().unwrap();
        let one = |sql: &str| -> String { saves.conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            one("SELECT class || ' ' || origin || ' ' || cooldowns || ' ' || title FROM characters"),
            r#"stock-gameplay:knight stock-gameplay:human {"item:stock-gameplay:oat-cake":12.5} stock/class/stock-gameplay:knight"#
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&one("SELECT entry FROM backpack")).unwrap(),
            serde_json::json!({"item": "stock-gameplay:oat-cake", "count": 3})
        );
        assert_eq!(one("SELECT item FROM bags"), "stock-gameplay:tailoring/linen-bag");
        assert_eq!(
            one("SELECT status FROM grid_spots"),
            "item:stock-gameplay:oat-cake#fed"
        );
        assert_eq!(
            one(
                "SELECT group_concat(achievement, ' ') FROM (SELECT achievement FROM achievements ORDER BY 1)"
            ),
            "stock/class/stock-gameplay:knight stock/kills/10"
        );
    }

    /// Undoes the admins migration and those after it, so they can run again.
    fn unmake_admins(saves: &Saves) {
        saves
            .conn
            .execute_batch(
                "DROP TABLE character_flags;
                 ALTER TABLE characters DROP COLUMN came_in_by_stone;
 ALTER TABLE characters DROP COLUMN return_stone;
 ALTER TABLE characters DROP COLUMN came_in_dungeon;
                 ALTER TABLE characters DROP COLUMN came_in_way;
                 ALTER TABLE characters DROP COLUMN has_keys;
                 ALTER TABLE players DROP COLUMN admin;
                 ALTER TABLE characters ADD COLUMN system_admin INTEGER NOT NULL DEFAULT 0;",
            )
            .unwrap();
    }

    /// Has a save file migrate again from the migration that holds `marker`, undoing those after it
    /// that would fail run twice.
    fn rewind_to(saves: &Saves, marker: &str) {
        let at = MIGRATIONS.iter().position(|m| m.contains(marker)).unwrap();
        saves
            .conn
            .execute_batch(
                "DROP TABLE problem_reports;
                 ALTER TABLE characters DROP COLUMN deleted_at;
                 DROP TABLE grid_spots; DROP TABLE character_keys; ALTER TABLE characters DROP COLUMN own_keys;",
            )
            .unwrap();
        let players: bool = saves
            .conn
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'players'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        if players {
            saves
                .conn
                .execute_batch(
                    "ALTER TABLE players DROP COLUMN banned_at; ALTER TABLE players DROP COLUMN deleted_at;",
                )
                .unwrap();
            unmake_admins(saves);
        } else {
            saves
                .conn
                .execute_batch(
                    "DROP TABLE character_flags;
                 ALTER TABLE characters DROP COLUMN came_in_by_stone;
 ALTER TABLE characters DROP COLUMN return_stone;
 ALTER TABLE characters DROP COLUMN came_in_dungeon;
                     ALTER TABLE characters DROP COLUMN came_in_way;
                     ALTER TABLE characters DROP COLUMN has_keys;
                     ALTER TABLE characters ADD COLUMN system_admin INTEGER NOT NULL DEFAULT 0;",
                )
                .unwrap();
        }
        saves.conn.pragma_update(None, "user_version", at as i64).unwrap();
    }

    #[test]
    fn a_character_that_kept_its_own_keys_has_them_still() {
        let mut saves = Saves::in_memory().unwrap();
        let ada = saves.add_player("Ada").unwrap();
        unmake_admins(&saves);
        saves
            .conn
            .execute_batch(&format!(
                "INSERT INTO characters (id, user_id, name, look, own_keys) VALUES
                    (1, {ada}, 'Ada', '{{}}', 1), (2, {ada}, 'Bea', '{{}}', 0);
                 INSERT INTO character_keys VALUES (1, 'jump', 'KeyF');"
            ))
            .unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("ADD COLUMN admin"))
            .unwrap();
        saves.conn.pragma_update(None, "user_version", at as i64).unwrap();
        saves.migrate().unwrap();
        let kept = saves.character_keys(1).unwrap();
        assert!(kept.own);
        assert_eq!(kept.keys.unwrap()["jump"], "KeyF");
        assert_eq!(saves.character_keys(2).unwrap(), Default::default());
    }

    #[test]
    fn a_system_admin_character_makes_its_player_an_admin() {
        let saves = Saves::in_memory().unwrap();
        let ada = saves.add_player("Ada").unwrap();
        let bob = saves.add_player("Bob").unwrap();
        unmake_admins(&saves);
        saves
            .conn
            .execute_batch(&format!(
                "INSERT INTO characters (id, user_id, name, look, system_admin) VALUES
                    (1, {ada}, 'Ada', '{{}}', 1), (2, {bob}, 'Bob', '{{}}', 0)"
            ))
            .unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("ADD COLUMN admin"))
            .unwrap();
        saves.conn.pragma_update(None, "user_version", at as i64).unwrap();
        let mut saves = saves;
        saves.migrate().unwrap();
        assert!(saves.is_admin(ada).unwrap());
        assert!(!saves.is_admin(bob).unwrap());

        let carl = saves.add_player("Carl").unwrap();
        saves
            .import_character(&Character {
                id: 3,
                user_id: carl,
                name: "Carl".into(),
                system_admin: true,
                ..Default::default()
            })
            .unwrap();
        assert!(saves.is_admin(carl).unwrap(), "brought over as a system admin");
    }

    #[test]
    fn a_save_file_keeps_no_guilds() {
        let saves = Saves::in_memory().unwrap();
        let guilds: i64 = saves
            .conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name LIKE 'guild%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(guilds, 0);
    }

    #[test]
    fn players_characters_made_before_personas_take_their_players() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        let saves = Saves::open(&path).unwrap();
        let new = NewCharacter {
            player: "Nev".into(),
            origin: "stock/human".into(),
            ..Default::default()
        };
        let id = saves.create_character(&new).unwrap();
        let player = saves.character(id).unwrap().unwrap().user_id;
        saves
            .conn
            .execute_batch(&format!(
                "UPDATE characters SET persona_id = 0;
                 INSERT INTO ignores (persona, other, name) VALUES (-{id}, 5, 'Bo');
                 INSERT INTO allies (persona, other, name, note) VALUES (9, -{id}, '#{id}', '');"
            ))
            .unwrap();
        rewind_to(&saves, "CREATE TEMP TABLE moved");
        drop(saves);
        Saves::upgrade(&path).unwrap();
        let saves = Saves::open(&path).unwrap();
        let persona = PLAYER_PERSONAS + player;
        assert_eq!(saves.character(id).unwrap().unwrap().persona_id, persona);
        let ignore: (i64, i64) = saves
            .conn
            .query_row("SELECT persona, other FROM ignores", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(ignore, (persona, 5));
        let other: i64 = saves
            .conn
            .query_row("SELECT other FROM allies", [], |r| r.get(0))
            .unwrap();
        assert_eq!(other, persona);
    }

    #[test]
    fn rails_accounts_become_players_by_handle() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        let saves = Saves::open(&path).unwrap();
        saves
            .conn
            .execute_batch("DROP TABLE invites; DROP TABLE settings; DROP TABLE players;")
            .unwrap();
        saves
            .import_character(&Character {
                user_id: 3,
                handle: "Nev".into(),
                ..ada()
            })
            .unwrap();
        rewind_to(&saves, "CREATE TABLE players");
        drop(saves);
        Saves::upgrade(&path).unwrap();
        let saves = Saves::open(&path).unwrap();
        assert_eq!(saves.player_name(3).unwrap().as_deref(), Some("Nev"));
        assert_eq!(saves.to_play("nev", 7).unwrap().unwrap().name, "Nev");
    }

    #[test]
    fn a_character_comes_back_as_it_went_in() {
        let saves = Saves::in_memory().unwrap();
        saves.import_character(&ada()).unwrap();
        assert_eq!(saves.character_by_name("ada").unwrap(), Some(ada()));
        assert_eq!(saves.character(7).unwrap(), Some(ada()));
        assert_eq!(saves.character_by_name("Bob").unwrap(), None);
    }

    #[test]
    fn importing_many_keeps_none_if_one_fails() {
        let mut saves = Saves::in_memory().unwrap();
        let bob = Character {
            id: 8,
            name: "Bob".into(),
            ..ada()
        };
        assert_eq!(saves.import_characters(&[ada(), bob]).unwrap(), 2);
        let clash = Character {
            id: 9,
            name: "bob".into(),
            ..ada()
        };
        let cy = Character {
            id: 10,
            name: "Cy".into(),
            ..ada()
        };
        assert!(saves.import_characters(&[cy, clash]).is_err());
        assert_eq!(saves.character_count().unwrap(), 2);
    }

    #[test]
    fn a_character_with_no_position_has_none() {
        let saves = Saves::in_memory().unwrap();
        saves
            .import_character(&Character {
                position: None,
                ..ada()
            })
            .unwrap();
        assert_eq!(saves.character(7).unwrap().unwrap().position, None);
    }

    #[test]
    fn importing_again_replaces_and_names_stay_unique() {
        let saves = Saves::in_memory().unwrap();
        saves.import_character(&ada()).unwrap();
        saves.import_character(&Character { level: 5, ..ada() }).unwrap();
        assert_eq!(saves.character_count().unwrap(), 1);
        assert_eq!(saves.character(7).unwrap().unwrap().level, 5);
        let other = Character {
            id: 8,
            name: "ADA".into(),
            ..ada()
        };
        assert!(saves.import_character(&other).is_err());
    }

    #[test]
    fn keeps_a_build() {
        let saves = Saves::in_memory().unwrap();
        saves.import_character(&ada()).unwrap();
        let talents = std::collections::BTreeMap::from([("t1".to_string(), "a".to_string())]);
        assert!(saves.save_build(7, "holy", &talents).unwrap());
        let c = saves.character(7).unwrap().unwrap();
        assert_eq!((c.specialization.as_deref(), c.talents), (Some("holy"), talents));
        assert!(saves.save_build(7, "", &Default::default()).unwrap());
        assert_eq!(saves.character(7).unwrap().unwrap().specialization, None);
        assert!(!saves.save_build(99, "", &Default::default()).unwrap());
    }

    #[test]
    fn keeps_the_way_a_character_last_came_into_a_dungeon() {
        let saves = Saves::in_memory().unwrap();
        saves.import_character(&ada()).unwrap();
        assert_eq!(saves.ways_in().unwrap(), []);
        let by = |way: &str| CameIn {
            dungeon: "cellar".into(),
            way: way.into(),
            stone: way == "deep",
        };
        saves.save_came_in(7, &by("door")).unwrap();
        saves.save_came_in(7, &by("window")).unwrap();
        assert_eq!(saves.ways_in().unwrap(), [(7, by("window"))]);
        saves.save_came_in(7, &by("deep")).unwrap();
        assert!(saves.ways_in().unwrap()[0].1.stone);
        assert_eq!(saves.return_stones().unwrap(), []);
        saves.save_return_stone(7, "town").unwrap();
        assert_eq!(saves.return_stones().unwrap(), [(7, "town".to_string())]);
    }

    #[test]
    fn positions_are_kept_across_opening_the_file_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        {
            let saves = Saves::open(&path).unwrap();
            saves.import_character(&ada()).unwrap();
            let moved = Position {
                continent: "south".into(),
                at: [9.0, 8.0, 7.0],
                yaw: 1.0,
            };
            assert!(saves.save_position(7, &moved).unwrap());
            assert!(!saves.save_position(99, &moved).unwrap());
        }
        let saves = Saves::open(&path).unwrap();
        let pos = saves.character(7).unwrap().unwrap().position.unwrap();
        assert_eq!(pos.continent, "south");
        assert_eq!(pos.at, [9.0, 8.0, 7.0]);
    }

    #[test]
    fn keeps_progress_death_summons_gear_and_what_it_looted() {
        let saves = Saves::in_memory().unwrap();
        saves.import_character(&ada()).unwrap();
        let progress = Progress {
            level: 6,
            xp: 120,
            rested: 40.0,
            resting: true,
            rested_at: "2027-01-02T03:04:05Z".into(),
        };
        assert!(saves.save_progress(7, &progress).unwrap());
        let death = Death {
            state: "ghost".into(),
            died_at: "2027-01-02T03:04:05Z".into(),
            corpse: Some(Corpse {
                continent: "north".into(),
                at: [1.0, 2.0, 3.0],
            }),
        };
        assert!(saves.save_death(7, Some(&death)).unwrap());
        let wolf = Summon {
            unit: "wolf".into(),
            health: 0.5,
            ..Summon::default()
        };
        assert!(saves.save_summons(7, std::slice::from_ref(&wolf)).unwrap());
        let cake = Entry {
            item: "stock-gameplay:oat-cake".into(),
            count: 3,
            ..Entry::default()
        };
        let sword = Entry {
            item: "stock-gameplay:trainee-sword".into(),
            worn: 4,
            ..Entry::default()
        };
        let sack = Entry {
            item: "stock/sack".into(),
            ..Entry::default()
        };
        let gear = Gear {
            equipment: [("mainHand".to_string(), sword)].into(),
            backpack: vec![None, Some(cake.clone())],
            bags: vec![
                None,
                Some(Bag {
                    item: sack,
                    slots: vec![None, Some(cake.clone()), None],
                }),
            ],
            gold: 250,
            starting_given: true,
        };
        assert!(saves.save_gear(7, &gear).unwrap());
        assert!(!saves.save_gear(99, &gear).unwrap());
        let looted = LootedObject {
            object: "object:main:obj00001".into(),
            at: "2027-01-02T03:04:05Z".into(),
        };
        saves.save_looted(7, &looted).unwrap();
        saves.save_looted(7, &looted).unwrap();
        let c = saves.character(7).unwrap().unwrap();
        assert_eq!((c.level, c.xp, c.rested, c.resting), (6, 120, 40.0, true));
        let kept = c.kept.clone().unwrap();
        assert_eq!(kept.death, Some(death));
        assert_eq!(kept.summons, vec![wolf]);
        assert_eq!((c.gold, c.backpack.clone()), (250, vec![None, Some(cake)]));
        assert_eq!((&c.equipment, &c.bags), (&gear.equipment, &gear.bags));
        assert!(c.starting_given);
        assert_eq!(c.looted, vec![looted]);
        // Coming back to life, and the summons going, leave nothing kept.
        saves.save_death(7, None).unwrap();
        saves.save_summons(7, &[]).unwrap();
        saves.save_gear(7, &Gear::default()).unwrap();
        let c = saves.character(7).unwrap().unwrap();
        assert!(c.kept.is_none() && c.backpack.is_empty() && c.bags.is_empty());
        assert!(c.equipment.is_empty() && !c.starting_given);
        // And importing brings what Rails kept.
        saves
            .import_character(&Character {
                kept: Some(kept.clone()),
                ..ada()
            })
            .unwrap();
        assert_eq!(saves.character(7).unwrap().unwrap().kept, Some(kept));
    }

    #[test]
    fn quests_and_standings_are_kept_and_imported() {
        let saves = Saves::in_memory().unwrap();
        let on = QuestProgress {
            quest: "rats0001".into(),
            objectives: [("kills:rat00001".to_string(), 3)].into(),
            ..Default::default()
        };
        let known = Standing {
            faction: "facttimb".into(),
            points: 250,
            watched: true,
            ..Default::default()
        };
        saves
            .import_character(&Character {
                quests: vec![on.clone()],
                standings: vec![known.clone()],
                ..ada()
            })
            .unwrap();
        let c = saves.character(7).unwrap().unwrap();
        assert_eq!((c.quests, c.standings), (vec![on.clone()], vec![known]));
        let done = QuestProgress {
            completed: true,
            objectives: Default::default(),
            ..on
        };
        saves.save_quest(7, &done).unwrap();
        let other = QuestProgress {
            quest: "wolf0001".into(),
            failed: true,
            ..Default::default()
        };
        saves.save_quest(7, &other).unwrap();
        saves.drop_quest(7, "wolf0001").unwrap();
        let war = Standing {
            faction: "facttimb".into(),
            points: -100,
            at_war: true,
            ..Default::default()
        };
        saves.save_standing(7, &war).unwrap();
        let c = saves.character(7).unwrap().unwrap();
        assert_eq!((c.quests, c.standings), (vec![done], vec![war]));
    }

    #[test]
    fn professions_and_their_recipes_are_kept_and_imported() {
        let mut saves = Saves::in_memory().unwrap();
        let mining = KnownProfession {
            id: "mining".into(),
            skill: 40,
            rank: "Apprentice".into(),
            recipes: vec!["smelt-copper".into()],
            ..Default::default()
        };
        saves
            .import_character(&Character {
                professions: vec![mining.clone()],
                ..ada()
            })
            .unwrap();
        assert_eq!(
            saves.character(7).unwrap().unwrap().professions,
            vec![mining.clone()]
        );
        let smithing = KnownProfession {
            id: "blacksmithing".into(),
            skill: 1,
            rank: "Apprentice".into(),
            recipes: vec!["b".into(), "a".into()],
            inspiration: 1,
            inspiration_at: Some("2026-12-09T05:00:00Z".into()),
        };
        saves
            .save_profession(7, "blacksmithing", Some(&smithing))
            .unwrap();
        saves.save_profession(7, "mining", None).unwrap();
        let kept = saves.character(7).unwrap().unwrap().professions;
        let sorted = KnownProfession {
            recipes: vec!["a".into(), "b".into()],
            ..smithing
        };
        assert_eq!(kept, vec![sorted]);
    }

    #[test]
    fn refuses_a_file_from_a_newer_server() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        drop(Saves::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        drop(conn);
        assert!(matches!(Saves::open(&path), Err(Error::Newer { have: 999, .. })));
        assert!(Saves::upgrade(&path).is_err());
    }

    #[test]
    fn a_file_from_an_older_server_opens_only_once_it_s_upgraded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        assert!(!Saves::needs_upgrade(&path).unwrap(), "a new file isn't old");
        let saves = Saves::open(&path).unwrap();
        // As a file from before players were kept, as rails_accounts_become_players_by_handle has it.
        saves
            .conn
            .execute_batch("DROP TABLE invites; DROP TABLE settings; DROP TABLE players;")
            .unwrap();
        saves.import_character(&ada()).unwrap();
        rewind_to(&saves, "CREATE TABLE players");
        drop(saves);
        assert!(Saves::needs_upgrade(&path).unwrap());
        let e = Saves::open(&path).err().unwrap();
        assert!(matches!(e, Error::Older { .. }));
        assert!(e.to_string().contains("Upgrade its Game in Manage"), "{e}");
        assert!(Saves::upgrade(&path).unwrap() > 0);
        assert!(!Saves::needs_upgrade(&path).unwrap());
        assert_eq!(Saves::upgrade(&path).unwrap(), 0);
        assert!(Saves::open(&path).unwrap().character(7).unwrap().is_some());
    }
}
