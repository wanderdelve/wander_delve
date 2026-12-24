//! What Manage does for the Games in a data folder, the app's or a server's: one that holds a
//! `games/` and a `packages/`. It lists each Game with its World and packages, and the Worlds a new
//! one can be made of; makes one; upgrades one; deletes one; supplies a missing package's zip; and lists and changes a Game's
//! players and characters. The app's Manage screen and the server's command line both use it. It
//! never changes a running Game.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use wanderdelve_game::installed::{Installed, Packages};
use wanderdelve_game::matching::{Defined, Mailing, Matched, match_save};
use wanderdelve_game::{BEFORE_UPGRADE, FormatUpgrade, GAME_FILE, Game, Moved, Pin, SAVE_FILE, Upgrade};

/// A Game on this machine, as Manage lists it.
#[derive(Debug, Clone)]
pub struct GameRow {
    pub folder: PathBuf,
    /// Its name, or its folder's where it doesn't read.
    pub name: String,
    /// The Game, or a sentence on why it or its save doesn't read.
    pub game: Result<Game, String>,
    pub running: bool,
    /// Each package it pins, and whether it's installed.
    pub packages: Vec<(Pin, bool)>,
    /// A newer version of its World that's installed, for it to be upgraded to.
    pub newer_world: Option<wanderdelve_source::manifest::Version>,
    /// What of it is in an older format, to be upgraded before it's played.
    pub format_upgrade: Option<FormatUpgrade>,
}

impl GameRow {
    /// Its World's pin, if it reads.
    pub fn world(&self) -> Option<&Pin> {
        self.game.as_ref().ok()?.world_pin()
    }

    /// A line on how it stands: running or stopped, with its World and version.
    pub fn summary(&self) -> String {
        let state = if self.running { "Running" } else { "Stopped" };
        match (&self.game, self.world()) {
            (Err(_), _) => "Doesn't read".into(),
            (Ok(_), Some(world)) => format!("{state} · {} {}", world.slug, world.version),
            (Ok(_), None) => state.into(),
        }
    }

    /// How many of its packages are missing.
    pub fn missing(&self) -> usize {
        self.packages.iter().filter(|(_, have)| !have).count()
    }
}

pub use wanderdelve_game::{games_dir, packages_dir};

/// The Games in data folder `root`, by name.
pub fn games(root: &Path) -> Vec<GameRow> {
    let mut rows: Vec<GameRow> = wanderdelve_game::game_folders(&games_dir(root))
        .iter()
        .map(|folder| row(root, folder))
        .collect();
    rows.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.folder.cmp(&b.folder))
    });
    rows
}

/// The Game in `folder`, as Manage lists it.
pub fn row(root: &Path, folder: &Path) -> GameRow {
    let shown = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let installed = Packages::new(packages_dir(root));
    match Game::read_any(folder) {
        Ok(read) => {
            let format_upgrade = match read.format_upgrade(&installed) {
                Ok(up) => up,
                // A save that won't read is shown, not found out later by another error.
                Err(e) => {
                    return GameRow {
                        folder: folder.to_path_buf(),
                        name: read.game.file.name.clone(),
                        game: Err(format!("Its save doesn't read: {e}")),
                        running: false,
                        packages: Vec::new(),
                        newer_world: None,
                        format_upgrade: None,
                    };
                }
            };
            let game = read.game;
            // A release in an older format is there, to be upgraded.
            let old: Vec<&str> = format_upgrade
                .iter()
                .flat_map(|up| up.packages.iter())
                .filter_map(|o| game.file.packages.iter().find(|p| p.slug == o.slug))
                .map(|p| p.hash.as_str())
                .collect();
            let packages = game
                .pins_installed(installed.dir())
                .into_iter()
                .map(|(pin, have)| {
                    let have = have || old.contains(&pin.hash.as_str());
                    (pin, have)
                })
                .collect();
            GameRow {
                folder: folder.to_path_buf(),
                name: game.file.name.clone(),
                running: game.is_running(),
                packages,
                newer_world: game
                    .newer_world(installed.dir())
                    .map(|newer| newer.manifest.version),
                format_upgrade,
                game: Ok(game),
            }
        }
        Err(e) => GameRow {
            folder: folder.to_path_buf(),
            name: shown,
            game: Err(format!("Its game.toml doesn't read: {e}")),
            running: false,
            packages: Vec::new(),
            newer_world: None,
            format_upgrade: None,
        },
    }
}

/// The installed Worlds a Game can be made of, by name, newest version first.
pub fn worlds(root: &Path) -> Vec<Installed> {
    let mut worlds = Packages::new(packages_dir(root)).worlds();
    worlds.sort_by(|a, b| {
        a.manifest
            .name
            .to_lowercase()
            .cmp(&b.manifest.name.to_lowercase())
            .then(b.manifest.version.cmp(&a.manifest.version))
    });
    worlds
}

/// Makes a Game called `name` of the World release at `world`, pinned to it and the newest
/// installed of what it needs.
pub fn make(root: &Path, name: &str, world: &Path) -> Result<Game, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give it a name.".into());
    }
    let folder = wanderdelve_game::free_folder(&games_dir(root), name);
    let game = Game::of_world(&folder, name, world, &packages_dir(root)).map_err(|e| e.to_string())?;
    game.write().map_err(|e| e.to_string())?;
    Ok(game)
}

/// What upgrading the Game at `folder` would move, or None if it's made of the newest packages
/// installed in data folder `root` already. It's slow.
pub fn upgrade_of(root: &Path, folder: &Path) -> Result<Option<Upgrade>, String> {
    let game = Game::read(folder).map_err(|e| e.to_string())?;
    game.upgrade(&packages_dir(root)).map_err(|e| e.to_string())
}

/// What moving a Game to newer packages does: the packages that move, and what matching its
/// save against the new World does to each character it changes.
#[derive(Debug, Clone, Default)]
pub struct WorldUpgrade {
    pub moved: Vec<Moved>,
    pub matched: Vec<Matched>,
}

impl WorldUpgrade {
    /// What it does to the characters, a line each kind of change, or none when it changes none.
    pub fn summary(&self) -> Vec<String> {
        let count = |f: &dyn Fn(&Matched) -> bool| self.matched.iter().filter(|m| f(m)).count();
        let lines = [
            (
                count(&|m| !m.hidden.is_empty()),
                "What the new World doesn't have set aside, till it has it again",
            ),
            (
                count(&|m| !m.restored.is_empty()),
                "What was set aside before brought back",
            ),
            (
                count(&|m| !m.mapped.is_empty()),
                "Things turned into what the World has in their place",
            ),
            (
                count(&|m| m.mailed > 0),
                "Mailed what came back, with no room for it",
            ),
            (
                count(&|m| !m.dropped.is_empty()),
                "Talent picks that don't fit dropped, to pick again",
            ),
            (count(&|m| m.emptied > 0), "Bar buttons emptied"),
            (count(&|m| m.sent_home), "Sent home"),
        ];
        lines
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, what)| format!("{what}: {n} {}", if n == 1 { "character" } else { "characters" }))
            .collect()
    }
}

/// What it takes to match a save against World `world`, for a Game pinned to `pins` before.
fn defined_for(world: &wanderdelve_world::World, pins: &[Pin]) -> Defined {
    let had: BTreeMap<String, wanderdelve_source::manifest::Version> =
        pins.iter().map(|p| (p.slug.clone(), p.version)).collect();
    let mut d = Defined::of(world).after(&had);
    d.secrets = secrets_of(world);
    d
}

/// The secrets on each of `world`'s continents, by continent, each by the key a found one has.
/// It reads every continent's objects, so it's slow.
pub fn secrets_of(world: &wanderdelve_world::World) -> BTreeMap<String, BTreeSet<String>> {
    use wanderdelve_ground::lootables::{read_lootables, read_texts};
    let mut out = BTreeMap::new();
    for c in &world.continents {
        let ground = wanderdelve_ground::Ground::of(world.source.clone(), &c.key);
        let lootables = read_lootables(world, &ground);
        let (_, secrets) = read_texts(world, &ground, &lootables);
        let keys = secrets
            .iter()
            .map(|s| wanderdelve_world::dungeons::object_key(&c.key, &s.id));
        out.insert(c.key.clone(), keys.collect());
    }
    out
}

/// Who a letter of what came back with no room for it is from, and when it's sent.
fn mailing(world: &wanderdelve_world::World) -> Mailing {
    let now = crate::stamps::now();
    let expires = crate::stamps::parse_stamp(&now)
        .map(|t| crate::stamps::stamp(t.add(crate::game::LETTER_LIFETIME * wanderdelve_combat::SECOND)))
        .unwrap_or_default();
    Mailing {
        from: world.name.clone(),
        subject: "Kept for you".into(),
        body: "This was set aside for you while the world changed.".into(),
        sent_at: now,
        expires_at: expires,
    }
}

/// The World release a save matched against `game`'s World is matched against, as the save
/// keeps it.
pub fn matched_release(game: &Game) -> Option<String> {
    game.world_pin().map(|p| format!("{} {}", p.slug, p.version))
}

/// Whether `saves` can run as `game`'s save: matched against its World's release, or new to it,
/// which it's noted as matched against now. One matched against another release is refused,
/// saying to upgrade the Game, which matches it.
pub fn check_matched(game: &Game, saves: &wanderdelve_saves::Saves) -> Result<(), String> {
    let Some(release) = matched_release(game) else {
        return Ok(());
    };
    match saves.matched_world().map_err(|e| e.to_string())? {
        Some(had) if had == release => Ok(()),
        Some(had) => Err(format!(
            "its save was last matched against {had}, not {release}: upgrade {} in Manage to match it",
            game.file.name
        )),
        None => saves.set_matched_world(&release).map_err(|e| e.to_string()),
    }
}

/// What moving the Game at `folder` to the newest packages installed in data folder `root` would
/// do, worked out on a copy of its save. Refused when it's made of them already. It reads the
/// whole world, so it's slow.
pub fn upgrade_preview(root: &Path, folder: &Path) -> Result<WorldUpgrade, String> {
    let was = Game::read(folder).map_err(|e| e.to_string())?;
    let packages = packages_dir(root);
    let up = newer(&was, &packages)?;
    let world = up.game.load(&packages).map_err(|e| e.to_string())?;
    let mut matched = Vec::new();
    if was.save().is_file() {
        let copy = folder.join(PREVIEW_FILE);
        let forget = || {
            for end in ["", "-wal", "-shm", "-journal"] {
                let _ = std::fs::remove_file(format!("{}{end}", copy.display()));
            }
        };
        forget();
        let tried = (|| {
            wanderdelve_saves::Saves::copy_file(was.save(), &copy)?;
            let mut saves = wanderdelve_saves::Saves::open(&copy)?;
            let d = defined_for(&world, &was.file.packages);
            match_save(&mut saves, &d, &mailing(&world))
        })();
        forget();
        matched = tried.map_err(|e| e.to_string())?;
    }
    Ok(WorldUpgrade {
        moved: up.moved,
        matched,
    })
}

/// The copy of a Game's save a preview matches, in its folder, gone once it's done.
const PREVIEW_FILE: &str = ".upgrade-preview.sqlite";

fn newer(was: &Game, packages: &Path) -> Result<Upgrade, String> {
    was.upgrade(packages)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{} is made of the newest packages installed", was.file.name))
}

/// Moves the Game at `folder` to the newest packages installed in data folder `root`, and matches
/// its save against the new World, as `upgrade_preview` shows: what the World no longer has is
/// set aside, what it has again comes back, and characters where it has no place go home. A copy
/// of its save and game.toml as they were goes in its `before-upgrade/` first, in place of the
/// last. Refused while it's running, and left as it was if the new packages don't load or the
/// save can't be matched. It reads the whole world, so it's slow.
pub fn upgrade(root: &Path, folder: &Path) -> Result<WorldUpgrade, String> {
    let was = Game::read(folder).map_err(|e| e.to_string())?;
    if was.is_running() {
        return Err(wanderdelve_game::Error::Running(was.file.name).to_string());
    }
    let packages = packages_dir(root);
    let up = newer(&was, &packages)?;
    let world = up.game.load(&packages).map_err(|e| e.to_string())?;
    let matched = with_stopped(folder, |game| {
        if *game != was {
            return Err(format!("{} was changed meanwhile: try again", was.file.name));
        }
        keep_as_it_was(game)?;
        let matched = match_kept(game, &up.game, &world)?;
        up.game.write().map_err(|e| {
            restore_save(game);
            e.to_string()
        })?;
        Ok(matched)
    })?;
    Ok(WorldUpgrade {
        moved: up.moved,
        matched,
    })
}

/// Matches `game`'s save, kept as it was already, against `world`, the World of `to`, noting
/// that it's matched against it. One it can't match is put back as it was.
fn match_kept(game: &Game, to: &Game, world: &wanderdelve_world::World) -> Result<Vec<Matched>, String> {
    if !game.save().is_file() {
        return Ok(Vec::new());
    }
    let matched = (|| {
        let mut saves = wanderdelve_saves::Saves::open(game.save())?;
        let d = defined_for(world, &game.file.packages);
        let matched = match_save(&mut saves, &d, &mailing(world))?;
        if let Some(release) = matched_release(to) {
            saves.set_matched_world(&release)?;
        }
        Ok::<_, wanderdelve_saves::Error>(matched)
    })();
    matched.map_err(|e| {
        restore_save(game);
        format!("its save couldn't be matched against the new World: {e}")
    })
}

/// Puts `game`'s save back as `keep_as_it_was` kept it.
fn restore_save(game: &Game) {
    let kept = game.folder.join(BEFORE_UPGRADE).join(SAVE_FILE);
    if kept.is_file()
        && let Err(e) = std::fs::copy(&kept, game.save())
    {
        tracing::error!(err = %e, "putting a save back as it was");
    }
}

/// Upgrades the Game at `folder` in data folder `root` to this app's formats: each release it's
/// made from that's in an older one, and what that needs (each a new release beside the old,
/// which stays), its game.toml, pinned to the new releases, and its save. A copy of its game.toml
/// and save as they were goes in its `before-upgrade/` first, in place of the last. Refused while
/// it's running, and left as it was if the upgraded packages don't load. Gives what it upgraded.
pub fn upgrade_format(root: &Path, folder: &Path) -> Result<FormatUpgrade, String> {
    upgrade_format_with(&Packages::new(packages_dir(root)), folder)
}

/// As `upgrade_format`, with the packages in `installed`, which give the steps from older formats.
pub fn upgrade_format_with(installed: &Packages, folder: &Path) -> Result<FormatUpgrade, String> {
    let _turn = turn();
    let read = Game::read_any(folder).map_err(|e| e.to_string())?;
    let was = &read.game;
    let _running = was.lock().map_err(|e| e.to_string())?;
    let Some(up) = read.format_upgrade(installed).map_err(|e| e.to_string())? else {
        return Err(format!("{} is in this app's formats already", was.file.name));
    };
    let mut game = was.clone();
    game.file.format = wanderdelve_game::GAME_FORMAT;
    // The packages first: each is a new release beside the old, so nothing's lost if a later
    // step fails.
    for old in &up.packages {
        let done = installed.upgrade(&old.path).map_err(|e| e.to_string())?;
        let new = done
            .iter()
            .find(|u| u.from == old.path)
            .ok_or_else(|| format!("{} wasn't upgraded", old.path.display()))?;
        let hash = wanderdelve_source::release::hash_of(&new.to.path).map_err(|e| e.to_string())?;
        for pin in game.file.packages.iter_mut().filter(|p| p.slug == old.slug) {
            pin.hash = hash.clone();
        }
    }
    game.load(installed.dir()).map_err(|e| e.to_string())?;
    keep_as_it_was(was)?;
    if up.save
        && let Err(e) = wanderdelve_saves::Saves::upgrade(game.save())
    {
        // Put the save back as it was, from the copy just kept.
        let kept = was.folder.join(BEFORE_UPGRADE).join(SAVE_FILE);
        let _ = std::fs::copy(&kept, game.save());
        return Err(format!("its save wasn't upgraded: {e}"));
    }
    game.write().map_err(|e| e.to_string())?;
    Ok(up)
}

/// The releases installed in `installed` in an older format, to be upgraded before they're
/// played, each with whether it has been: whether a release of its version is installed in this
/// app's format, so the old one can go.
pub fn old_packages(installed: &Packages) -> Vec<(wanderdelve_game::installed::Old, bool)> {
    let current = installed.list();
    installed
        .old()
        .into_iter()
        .map(|o| {
            let upgraded = current
                .iter()
                .any(|p| p.manifest.slug == o.slug && p.manifest.version == o.version);
            (o, upgraded)
        })
        .collect()
}

/// Upgrades the release in an older format at `path` among `installed`, and first each old one it
/// needs, each a new release beside the old: what was upgraded, by slug and version.
pub fn upgrade_package(installed: &Packages, path: &Path) -> Result<Vec<String>, String> {
    let _turn = turn();
    let done = installed.upgrade(path).map_err(|e| e.to_string())?;
    Ok(done
        .iter()
        .map(|u| format!("{} {}", u.to.manifest.slug, u.to.manifest.version))
        .collect())
}

/// Removes the old releases an upgrade left in data folder `root`, those in `old`, but for any a
/// Game there is still made from: how many went.
pub fn remove_old(root: &Path, old: &[PathBuf]) -> Result<usize, String> {
    let _turn = turn();
    let installed = Packages::new(packages_dir(root));
    let games = games_dir(root);
    let pinned: Vec<String> = wanderdelve_game::game_folders(&games)
        .iter()
        .filter_map(|folder| Game::read_any(folder).ok())
        .flat_map(|read| read.game.file.packages.into_iter().map(|p| p.hash))
        .collect();
    let mut gone = 0;
    for path in old {
        let hash = wanderdelve_source::release::hash_of(path).map_err(|e| e.to_string())?;
        if pinned.contains(&hash) {
            continue;
        }
        installed.delete(path, &games).map_err(|e| e.to_string())?;
        gone += 1;
    }
    Ok(gone)
}

/// What to tell a host whose Game's packages were upgraded: players need the new releases, which
/// differ from the old ones by their hash though not their version.
pub fn players_need(up: &FormatUpgrade) -> Option<String> {
    let new: Vec<String> = up
        .packages
        .iter()
        .map(|o| format!("{} {}", o.slug, o.version))
        .collect();
    if new.is_empty() {
        return None;
    }
    Some(format!(
        "Players need the upgraded {}. A server that offers downloads hands them out; otherwise share the new zips from the packages folder.",
        new.join(", ")
    ))
}

/// Copies a stopped Game's game.toml and save into its `before-upgrade/`.
fn keep_as_it_was(game: &Game) -> Result<(), String> {
    let kept = game.folder.join(BEFORE_UPGRADE);
    let part = game.folder.join(format!(".{BEFORE_UPGRADE}.part"));
    let io = |e: std::io::Error| format!("couldn't keep a copy of it as it was: {e}");
    if part.exists() {
        std::fs::remove_dir_all(&part).map_err(io)?;
    }
    std::fs::create_dir_all(&part).map_err(io)?;
    std::fs::copy(game.folder.join(GAME_FILE), part.join(GAME_FILE)).map_err(io)?;
    // Looking mustn't make a save where there's none, and the copy is as it was, however old.
    if game.save().is_file() {
        wanderdelve_saves::Saves::copy_file(game.save(), &part.join(SAVE_FILE)).map_err(|e| e.to_string())?;
    }
    if kept.exists() {
        std::fs::remove_dir_all(&kept).map_err(io)?;
    }
    std::fs::rename(&part, &kept).map_err(io)
}

/// Deletes the Game at `folder` in data folder `root`, with its save and characters, for good.
/// Refused while it's running.
pub fn delete(root: &Path, folder: &Path) -> Result<(), String> {
    let _turn = turn();
    wanderdelve_game::delete(&games_dir(root), folder).map_err(|e| e.to_string())
}

/// Installs the zip at `zip` for one of the Game at `folder`'s missing packages. Refused while
/// it's running.
pub fn supply(root: &Path, folder: &Path, zip: &Path) -> Result<(), String> {
    let bytes = std::fs::read(zip).map_err(|e| format!("couldn't read {}: {e}", zip.display()))?;
    supply_release(&packages_dir(root), folder, &bytes)
}

/// Installs release `bytes` into packages folder `packages` for one of the Game at `folder`'s
/// missing packages, checked by its hash and as any release is. Refused while it's running.
pub fn supply_release(packages: &Path, folder: &Path, bytes: &[u8]) -> Result<(), String> {
    with_stopped(folder, |game| {
        game.supply(&Packages::new(packages), bytes)
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
}

/// A stopped Game's players, as its save file has them, how they join, and its invites.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Users {
    pub mode: wanderdelve_protocol::login::Mode,
    pub players: Vec<wanderdelve_saves::PlayerRow>,
    pub invites: Vec<wanderdelve_saves::InviteRow>,
}

/// Makes an invite for the stopped Game at `folder`: its code, which only this shows, as the
/// save keeps only its hash.
pub fn make_invite(folder: &Path) -> Result<String, String> {
    let now = crate::stamps::now();
    with_saves(folder, |saves| crate::auth::invite(saves, &now))
}

/// Makes an invite for the stopped Game at `folder`, served at `address`, host:port: the link to
/// hand a friend, with its code and the server's certificate's fingerprint.
pub fn make_invite_link(folder: &Path, address: &str) -> Result<String, String> {
    let now = crate::stamps::now();
    with_saves(folder, |saves| {
        let code = crate::auth::invite(saves, &now)?;
        let identity = crate::tls::identity(saves)?;
        Ok(crate::auth::invite_link(address, &code, &identity.fingerprint()))
    })
}

/// A change Manage makes to a stopped Game's players and characters.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    DeletePlayer(i64),
    RestorePlayer(i64),
    Ban(i64),
    Unban(i64),
    /// Clears a player's password, so they set a new one as they next log in.
    ResetPassword(i64),
    /// Makes a player who has a password an admin of the Game.
    MakeAdmin(i64),
    /// Stops a player being an admin of the Game.
    Unadmin(i64),
    DeleteCharacter(i64),
    RestoreCharacter(i64),
    /// Anyone joins by name alone.
    Trusted,
    /// Newcomers join with this shared password, then their own.
    Open(String),
    /// Newcomers join with an invite's code, which is their password after that.
    ByInvite,
    /// Takes back an invite no one has claimed.
    RevokeInvite(i64),
    /// Marks a problem report done, or not done again.
    ReportDone(i64),
    ReportOpen(i64),
}

/// Why a claimed invite can't be taken back.
pub const CLAIMED: &str = "that invite's been claimed: ban its player to keep them out";

/// Why a player without a password can't be made an admin.
pub const NEEDS_PASSWORD: &str = "an admin logs in with a password, and they haven't set one yet";

/// Held while a call here holds a Game's lock, so calls from threads of the same app or server
/// take turns, rather than one finding the Game locked by another and taking it as running.
static MANAGING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Takes this process's turn with Games' locks, as every call here does.
pub(crate) fn turn() -> std::sync::MutexGuard<'static, ()> {
    MANAGING.lock().unwrap_or_else(|e| e.into_inner())
}

/// The Game at `folder`, read and locked, so it isn't running, for as long as `then` takes, in
/// this process's turn.
pub(crate) fn with_stopped<T>(
    folder: &Path,
    then: impl FnOnce(&mut Game) -> Result<T, String>,
) -> Result<T, String> {
    let _turn = turn();
    let mut game = Game::read(folder).map_err(|e| e.to_string())?;
    let _running = game.lock().map_err(|e| e.to_string())?;
    then(&mut game)
}

/// The Game at `folder`'s save file, opened while the Game's locked, so it isn't running.
fn with_saves<T>(
    folder: &Path,
    then: impl FnOnce(&wanderdelve_saves::Saves) -> Result<T, String>,
) -> Result<T, String> {
    with_stopped(folder, |game| {
        let saves = wanderdelve_saves::Saves::open(game.save()).map_err(|e| e.to_string())?;
        then(&saves)
    })
}

/// The Game at `folder`'s players and how they join. Refused while it's running.
pub fn users(folder: &Path) -> Result<Users, String> {
    with_saves(folder, |saves| {
        Ok(Users {
            mode: crate::auth::mode(saves)?,
            players: saves.players().map_err(|e| e.to_string())?,
            invites: saves.invites().map_err(|e| e.to_string())?,
        })
    })
}

/// What's lost with the Game at `folder`, to say before it's deleted.
pub fn goes_with(folder: &Path) -> String {
    // Looking mustn't make a save where there's none.
    if !folder.join(wanderdelve_game::SAVE_FILE).is_file() {
        return "No one has played it yet. Its packages stay installed.".into();
    }
    let Ok(users) = users(folder) else {
        return "Its save goes with it, and every character in it. Its packages stay installed.".into();
    };
    let count = |n: i64, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    format!(
        "Its save goes with it: {} and {}. Its packages stay installed.",
        count(users.players.len() as i64, "player"),
        count(users.players.iter().map(|p| p.characters).sum(), "character"),
    )
}

/// A player's characters in the Game at `folder`. Refused while it's running.
pub fn characters(folder: &Path, player: i64) -> Result<Vec<wanderdelve_saves::ManagedCharacter>, String> {
    with_saves(folder, |saves| {
        saves.characters_of_player(player).map_err(|e| e.to_string())
    })
}

/// The problem reports filed in the Game at `folder`, those not done first. Refused while it's
/// running.
pub fn reports(folder: &Path) -> Result<Vec<wanderdelve_saves::Report>, String> {
    with_saves(folder, |saves| saves.reports().map_err(|e| e.to_string()))
}

/// Report `id`'s screenshot in the Game at `folder`, a JPEG, if it has one. Refused while it's
/// running.
pub fn report_screenshot(folder: &Path, id: i64) -> Result<Option<Vec<u8>>, String> {
    with_saves(folder, |saves| {
        saves.report_screenshot(id).map_err(|e| e.to_string())
    })
}

/// Makes the player `name` an admin of the Game at `folder`, as `auth::make_admin` does, giving
/// the password it made up, if it made one. Refused while it's running.
pub fn make_admin(folder: &Path, name: &str, password: Option<&str>) -> Result<Option<String>, String> {
    with_saves(folder, |saves| crate::auth::make_admin(saves, name, password))
}

/// Makes `change` to the Game at `folder`. Refused while it's running.
pub fn change(folder: &Path, change: &Change) -> Result<(), String> {
    let now = crate::stamps::now();
    with_saves(folder, |saves| {
        let done = match change {
            Change::DeletePlayer(id) => saves.set_player_deleted(*id, Some(&now)),
            Change::RestorePlayer(id) => saves.set_player_deleted(*id, None),
            Change::Ban(id) => saves.set_player_banned(*id, Some(&now)),
            Change::Unban(id) => saves.set_player_banned(*id, None),
            Change::ResetPassword(id) => saves.clear_password(*id),
            Change::MakeAdmin(id) => {
                let players = saves.players().map_err(|e| e.to_string())?;
                if !players.iter().any(|p| p.id == *id && p.has_password) {
                    return Err(NEEDS_PASSWORD.into());
                }
                saves.set_admin(*id, true)
            }
            Change::Unadmin(id) => saves.set_admin(*id, false),
            Change::DeleteCharacter(id) => saves.set_character_deleted(*id, Some(&now)),
            Change::RestoreCharacter(id) => saves.set_character_deleted(*id, None),
            Change::ReportDone(id) => saves.set_report_done(*id, Some(&now)),
            Change::ReportOpen(id) => saves.set_report_done(*id, None),
            Change::Trusted => {
                return crate::auth::set_mode(saves, wanderdelve_protocol::login::Mode::Trusted, None);
            }
            Change::Open(shared) => {
                return crate::auth::set_mode(saves, wanderdelve_protocol::login::Mode::Open, Some(shared));
            }
            Change::ByInvite => {
                return crate::auth::set_mode(saves, wanderdelve_protocol::login::Mode::Invite, None);
            }
            Change::RevokeInvite(id) => match saves.revoke_invite(*id) {
                Ok(true) => Ok(()),
                Ok(false) => return Err(CLAIMED.into()),
                Err(e) => Err(e),
            },
        };
        done.map_err(|e| e.to_string())
    })
}

/// A character's class, specialization and level, as Manage heads it.
pub fn character_title(c: &wanderdelve_saves::ManagedCharacter) -> String {
    let mut parts: Vec<String> = [&c.class, &c.specialization]
        .into_iter()
        .flatten()
        .map(|id| shown_id(id))
        .collect();
    parts.push(format!("level {}", c.level));
    parts.join(" · ")
}

/// Where a character stands, its money and how many items it has, and whether it's deleted.
pub fn character_line(c: &wanderdelve_saves::ManagedCharacter) -> String {
    let at = match (&c.continent, c.at) {
        (Some(continent), Some((x, z))) => format!("{continent} at {x:.0}, {z:.0}"),
        _ => "not entered yet".into(),
    };
    let mut line = format!("{at} · {} · {} items", money(c.copper), c.items);
    if c.deleted_at.is_some() {
        line.push_str(" · deleted");
    }
    line
}

/// An id as a name: its last part, capitalised, dashes as spaces.
fn shown_id(id: &str) -> String {
    let last = id.rsplit(['/', ':']).next().unwrap_or(id).replace('-', " ");
    let mut chars = last.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Copper as gold, silver and copper.
fn money(copper: i64) -> String {
    let (g, s, c) = (copper / 10_000, copper / 100 % 100, copper % 100);
    match (g, s) {
        (0, 0) => format!("{c}c"),
        (0, _) => format!("{s}s {c}c"),
        _ => format!("{g}g {s}s {c}c"),
    }
}

/// A size in bytes, as megabytes of 2^20 bytes, as it's shown everywhere.
pub fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1 << 20) as f64)
}

/// The most the derived-data cache in a data folder keeps, in bytes, before its least recently
/// used go.
pub const CACHE_CAP: u64 = 2 << 30;

/// The derived-data cache in data folder `root`: `cache/derived`.
pub fn cache_in(root: &Path) -> wanderdelve_ground::derived::Cache {
    wanderdelve_ground::derived::Cache::new(root.join("cache").join("derived"))
}

/// Where the Game `game` keeps what's derived from its packages, and the key it's under: the data
/// folder its `games/` is in, and its pins.
pub fn derived_of(game: &Game) -> (wanderdelve_ground::derived::Cache, String) {
    let root = game.data_folder();
    let key = wanderdelve_ground::derived::set_key(game.file.packages.iter().map(|p| p.hash.as_str()));
    (cache_in(&root), key)
}

/// The releases Game `game` pins, in packages folder `dir`, as a server running it hands them out,
/// and its World's release's hash.
pub fn served_of(game: &Game, dir: &Path) -> (Vec<crate::status::Served>, Option<String>) {
    let packages = game
        .file
        .packages
        .iter()
        .map(|pin| {
            let path = dir.join(pin.file_name());
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or_default();
            crate::status::Served {
                name: pin.slug.clone(),
                version: pin.version.to_string(),
                hash: pin.hash.clone(),
                size,
                path,
            }
        })
        .collect();
    (packages, game.world_pin().map(|p| p.hash.clone()))
}

/// Cleans the derived-data cache in data folder `root`: it keeps only what its Games' packages
/// need, at the versions derived now, up to `CACHE_CAP`.
pub fn clean_cache(root: &Path) -> std::io::Result<wanderdelve_ground::derived::Cleaned> {
    let keep = games(root)
        .iter()
        .filter_map(|row| row.game.as_ref().ok())
        .map(|game| derived_of(game).1)
        .collect();
    cache_in(root).clean(&keep, &wanderdelve_ground::derived::KINDS, CACHE_CAP)
}

/// Makes every plate's mesh of the stopped Game at `folder` into its derived-data cache, so its
/// server never waits on one: what's slowest the first time a place is played. Tells `progress`
/// each continent's plates made, of how many. Refused while it's running.
pub fn warm(folder: &Path, progress: &(dyn Fn(&str, usize, usize) + Sync)) -> Result<usize, String> {
    with_stopped(folder, |game| {
        let world = game.load(&game.default_packages()).map_err(|e| e.to_string())?;
        let (cache, key) = derived_of(game);
        let mut plates = 0;
        for continent in &world.continents {
            let ground = wanderdelve_ground::Ground::of(world.source.clone(), &continent.key);
            ground.keep_derived(cache.clone(), key.clone());
            let made = std::sync::atomic::AtomicUsize::new(0);
            ground
                .make_every_mesh(&|done, of| {
                    made.store(of, std::sync::atomic::Ordering::Relaxed);
                    progress(&continent.key, done, of);
                })
                .map_err(|e| format!("{}: {e}", continent.key))?;
            plates += made.into_inner();
        }
        Ok(plates)
    })
}
