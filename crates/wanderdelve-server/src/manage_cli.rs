//! What the `game` and `players` commands do, over `manage`, each giving back the text to print.

use std::path::{Path, PathBuf};

use crate::admin;
use crate::cli::{
    CacheAction, CacheArgs, GameAction, GameArgs, GameCharacter, GamePlayer, PlayersAction, PlayersArgs,
};
use crate::manage::{self, Change};
use wanderdelve_protocol::status::GameState;

/// Does a `game` command.
pub fn game(args: &GameArgs) -> Result<String, String> {
    let root = &args.root.root;
    match &args.action {
        GameAction::List => Ok(list(root)),
        GameAction::New { name, world } => {
            let world = world_release(root, world)?;
            let game = manage::make(root, name, &world)?;
            Ok(format!("Made {} in {}.", game.file.name, game.folder.display()))
        }
        GameAction::Show { game } => Ok(show(root, &game_folder(root, game)?)),
        GameAction::Warm { game } => {
            let folder = game_folder(root, game)?;
            let started = std::time::Instant::now();
            let plates = manage::warm(&folder, &|continent, done, of| {
                eprint!("\r{continent}: {done} of {of} plates");
                if done == of {
                    eprintln!();
                }
            })?;
            Ok(format!(
                "Made {plates} plates' meshes in {:.0}s; {} holds {}.",
                started.elapsed().as_secs_f64(),
                manage::cache_in(root).dir().display(),
                manage::megabytes(manage::cache_in(root).size())
            ))
        }
        GameAction::State { game } => {
            let folder = game_folder(root, game)?;
            Ok(admin::said(&admin::state_of(&folder)?))
        }
        GameAction::Stop { game, secs } => {
            let folder = game_folder(root, game)?;
            let shown = admin::stop(&folder, *secs)?;
            if shown.players > 0 && *secs > 0 {
                eprintln!("Stopping: {} playing have {secs}s.", shown.players);
            }
            Ok(admin::said(&admin::until(&folder, GameState::Stopped)?))
        }
        GameAction::Start { game } => {
            let folder = game_folder(root, game)?;
            admin::start(&folder)?;
            let shown = admin::until(&folder, GameState::Running)?;
            match shown.why.is_empty() {
                true => Ok(admin::said(&shown)),
                false => Err(admin::said(&shown)),
            }
        }
        GameAction::Export { game, zip } => {
            let folder = game_folder(root, game)?;
            crate::export::write(&folder, &manage::packages_dir(root), zip)?;
            Ok(format!("Wrote {} to {}.", game, zip.display()))
        }
        GameAction::Import { zip } => match crate::export::unpack(root, zip)? {
            crate::export::Unpacked::New(folder) => {
                Ok(format!("Imported it. {}", manage::row(root, &folder).summary()))
            }
            crate::export::Unpacked::There(folder) => Err(format!(
                "{} is there already; it's left as it is",
                folder.display()
            )),
        },
        GameAction::Upgrade { game, yes } => {
            let folder = game_folder(root, game)?;
            let installed = wanderdelve_game::installed::Packages::new(manage::packages_dir(root));
            upgrade(root, &installed, &folder, *yes)
        }
        GameAction::Supply { game, zip } => {
            let folder = game_folder(root, game)?;
            manage::supply(root, &folder, zip)?;
            Ok(format!("Supplied it. {}", manage::row(root, &folder).summary()))
        }
    }
}

/// Upgrades the Game at `folder` in data folder `root`: to this app's formats first, with the
/// steps `installed` gives, if it's in an older one, then to the newest World installed, which
/// only `yes` does and otherwise it says what that would do.
pub fn upgrade(
    root: &Path,
    installed: &wanderdelve_game::installed::Packages,
    folder: &Path,
    yes: bool,
) -> Result<String, String> {
    let kept = folder.join(wanderdelve_game::BEFORE_UPGRADE);
    let mut said = Vec::new();
    if manage::row(root, folder).format_upgrade.is_some() {
        let up = manage::upgrade_format_with(installed, folder)?;
        said.push(format!("Upgraded {up} to this app's formats."));
        if let Some(need) = manage::players_need(&up) {
            said.push(need);
        }
        let game = wanderdelve_game::Game::read(folder).map_err(|e| e.to_string())?;
        let newer = game
            .upgrade(installed.dir())
            .map_err(|e| e.to_string())?
            .is_some();
        // A World move keeps a copy of its own, in this one's place.
        if !yes || !newer {
            said.push(format!("It's kept as it was in {}.", kept.display()));
        }
        if !newer {
            return Ok(said.join("\n"));
        }
    }
    if !yes {
        let up = manage::upgrade_preview(root, folder)?;
        said.push(upgrade_said(&up, "It would move"));
        said.push("Run it again with --yes to upgrade it.".into());
        return Ok(said.join("\n"));
    }
    let up = manage::upgrade(root, folder)?;
    said.push(upgrade_said(&up, "Upgraded it"));
    said.push(format!("It's kept as it was in {}.", kept.display()));
    Ok(said.join("\n"))
}

/// What an upgrade moves and does to the characters, after `moves`.
fn upgrade_said(up: &manage::WorldUpgrade, moves: &str) -> String {
    let moved: Vec<String> = up.moved.iter().map(|m| format!("\n  {m}")).collect();
    let mut said = format!("{moves}:{}", moved.concat());
    match up.summary() {
        lines if lines.is_empty() => said.push_str("\nIts characters stay as they are."),
        lines => {
            said.push_str("\nIts characters:");
            for l in lines {
                said.push_str(&format!("\n  {l}"));
            }
        }
    }
    said
}

fn list(root: &Path) -> String {
    let rows = manage::games(root);
    if rows.is_empty() {
        return format!("No Games in {}.", manage::games_dir(root).display());
    }
    let mut out = String::new();
    for row in rows {
        let folder = row
            .folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push_str(&format!("{folder}: {} · {}", row.name, row.summary()));
        match row.missing() {
            0 => {}
            1 => out.push_str(" · missing 1 package"),
            n => out.push_str(&format!(" · missing {n} packages")),
        }
        if row.format_upgrade.is_some() {
            out.push_str(" · in an older format");
        }
        out.push('\n');
    }
    out.trim_end().to_string()
}

fn show(root: &Path, folder: &Path) -> String {
    let row = manage::row(root, folder);
    let mut out = format!("{}\n{}\n{}", row.name, folder.display(), row.summary());
    if let Err(why) = &row.game {
        out.push_str(&format!("\n{why}"));
    }
    if let Some(up) = &row.format_upgrade {
        out.push_str(&format!("\nIn an older format: upgrade it to upgrade {up}."));
    }
    for (pin, have) in &row.packages {
        let state = if *have { "installed" } else { "MISSING" };
        out.push_str(&format!(
            "\n  {} {} {} {state}",
            pin.slug,
            pin.version,
            &pin.hash[..pin.hash.len().min(8)]
        ));
    }
    out
}

/// The folder of Game `game`, a folder in `games/`.
pub fn game_folder(root: &Path, game: &str) -> Result<PathBuf, String> {
    let folder = manage::games_dir(root).join(game);
    let is_name = !game.is_empty() && !game.contains(['/', '\\']) && game != "." && game != "..";
    if is_name && folder.join(wanderdelve_game::GAME_FILE).is_file() {
        return Ok(folder);
    }
    let known: Vec<String> = manage::games(root)
        .iter()
        .filter_map(|r| r.folder.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    Err(if known.is_empty() {
        format!(
            "There's no Game {game}, nor any in {}.",
            manage::games_dir(root).display()
        )
    } else {
        format!("There's no Game {game}. The Games are: {}.", known.join(", "))
    })
}

/// The release of World `world`: an installed World's slug, its newest version, or a zip's path.
fn world_release(root: &Path, world: &str) -> Result<PathBuf, String> {
    let path = Path::new(world);
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    manage::worlds(root)
        .into_iter()
        .filter(|w| w.manifest.slug == world)
        .max_by(|a, b| a.manifest.version.cmp(&b.manifest.version))
        .map(|w| w.path)
        .ok_or_else(|| {
            format!(
                "There's no World {world} installed in {}.",
                manage::packages_dir(root).display()
            )
        })
}

/// Does a `players` command.
pub fn players(args: &PlayersArgs) -> Result<String, String> {
    let root = &args.root.root;
    let on_player = |p: &GamePlayer, change: fn(i64) -> Change, done: &str| {
        let folder = game_folder(root, &p.game)?;
        let player = player(&folder, &p.player)?;
        manage::change(&folder, &change(player.id))?;
        Ok(format!("{} {done}.", player.name))
    };
    let on_character = |c: &GameCharacter, change: fn(i64) -> Change, done: &str| {
        let folder = game_folder(root, &c.game)?;
        manage::change(&folder, &change(c.character))?;
        Ok(format!("Character {} {done}.", c.character))
    };
    match &args.action {
        PlayersAction::List { game } => list_players(&game_folder(root, game)?),
        PlayersAction::Characters(p) => {
            let folder = game_folder(root, &p.game)?;
            let player = player(&folder, &p.player)?;
            let characters = manage::characters(&folder, player.id)?;
            if characters.is_empty() {
                return Ok(format!("{} has no characters.", player.name));
            }
            Ok(characters
                .iter()
                .map(|c| {
                    format!(
                        "{}: {} · {}",
                        c.id,
                        manage::character_title(c),
                        manage::character_line(c)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        PlayersAction::Ban(p) => on_player(p, Change::Ban, "is banned"),
        PlayersAction::Unban(p) => on_player(p, Change::Unban, "isn't banned now"),
        PlayersAction::Delete(p) => on_player(p, Change::DeletePlayer, "is deleted"),
        PlayersAction::Restore(p) => on_player(p, Change::RestorePlayer, "is restored"),
        PlayersAction::ResetPassword(p) => on_player(
            p,
            Change::ResetPassword,
            "has no password now, and sets a new one as they next log in",
        ),
        PlayersAction::Admin { player, password } => {
            let folder = game_folder(root, &player.game)?;
            let name = player.player.trim();
            Ok(match manage::make_admin(&folder, name, password.as_deref())? {
                Some(made_up) => format!("{name} is an admin now, logging in with {made_up}."),
                None => format!("{name} is an admin now."),
            })
        }
        PlayersAction::Unadmin(p) => on_player(p, Change::Unadmin, "isn't an admin now"),
        PlayersAction::DeleteCharacter(c) => on_character(c, Change::DeleteCharacter, "is deleted"),
        PlayersAction::RestoreCharacter(c) => on_character(c, Change::RestoreCharacter, "is restored"),
        PlayersAction::RevokeInvite { game, invite } => {
            manage::change(&game_folder(root, game)?, &Change::RevokeInvite(*invite))?;
            Ok(format!("Took back invite {invite}."))
        }
        PlayersAction::Joining {
            game,
            mode,
            shared_password,
        } => {
            let folder = game_folder(root, game)?;
            if mode == "trusted" {
                manage::change(&folder, &Change::Trusted)?;
                return Ok("Anyone joins by name alone now.".into());
            }
            if mode == "invite" {
                manage::change(&folder, &Change::ByInvite)?;
                return Ok("Newcomers join with an invite's code now.".into());
            }
            let (shared, made_up) = match shared_password {
                Some(given) => (given.clone(), false),
                None => (crate::auth::passphrase()?, true),
            };
            manage::change(&folder, &Change::Open(shared.clone()))?;
            Ok(if made_up {
                format!("Newcomers join with the shared password {shared} now, then their own.")
            } else {
                "Newcomers join with the shared password now, then their own.".into()
            })
        }
    }
}

fn list_players(folder: &Path) -> Result<String, String> {
    use wanderdelve_protocol::login::Mode;
    let users = manage::users(folder)?;
    let mut out = match users.mode {
        Mode::Trusted => "Joining: trusted, by name alone".to_string(),
        Mode::Open => "Joining: open, newcomers give the shared password".to_string(),
        Mode::Invite => "Joining: by invite".to_string(),
    };
    if users.players.is_empty() {
        out.push_str("\nNo one has played yet.");
    }
    for p in &users.players {
        let characters = match p.characters {
            1 => "1 character".to_string(),
            n => format!("{n} characters"),
        };
        out.push_str(&format!("\n{} · {characters}", p.name));
        if p.admin {
            out.push_str(" · admin");
        }
        if p.banned_at.is_some() {
            out.push_str(" · banned");
        }
        if p.deleted_at.is_some() {
            out.push_str(" · deleted");
        }
        if !p.has_password {
            out.push_str(" · no password");
        }
    }
    for invite in &users.invites {
        let made = invite.made_at.get(..10).unwrap_or(&invite.made_at);
        let held = match &invite.claimed_by {
            Some(name) => format!("claimed by {name}"),
            None => "not claimed".into(),
        };
        out.push_str(&format!(
            "
Invite {} · made {made} · {held}",
            invite.id
        ));
    }
    Ok(out)
}

/// The Game in `folder`'s player named `name`, its case aside.
fn player(folder: &Path, name: &str) -> Result<wanderdelve_saves::PlayerRow, String> {
    let name = name.trim();
    let players = manage::users(folder)?.players;
    let mut found = players.iter().filter(|p| p.name.eq_ignore_ascii_case(name));
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one.clone()),
        (Some(_), Some(_)) => {
            players.iter().find(|p| p.name == name).cloned().ok_or_else(|| {
                format!("More than one player is called {name}; give their name's exact case.")
            })
        }
        _ => Err(format!("There's no player {name} in this Game.")),
    }
}

/// Does a `cache` command.
pub fn cache(args: &CacheArgs) -> Result<String, String> {
    let root = &args.root.root;
    let cache = manage::cache_in(root);
    let mb = manage::megabytes;
    match args.action {
        CacheAction::Size => Ok(format!("{} holds {}.", cache.dir().display(), mb(cache.size()))),
        CacheAction::Clean => {
            let cleaned = manage::clean_cache(root).map_err(|e| e.to_string())?;
            Ok(format!(
                "Took away {} and {} release sets; {} left.",
                mb(cleaned.bytes),
                cleaned.releases,
                mb(cache.size())
            ))
        }
        CacheAction::Clear => {
            cache.clear().map_err(|e| e.to_string())?;
            Ok(format!("Cleared {}.", cache.dir().display()))
        }
    }
}
