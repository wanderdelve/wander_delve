//! A Game's export (plans/export-game-80.md): one zip that moves a stopped Game to another data
//! folder, such as a server's. It's laid out as a data folder is: `games/<folder>/game.toml`,
//! `games/<folder>/save.sqlite`, and `packages/` holding the release of each package the Game pins.
//! What only means something on the machine it came from, its lock, its admin token and the app's
//! name for you, stays behind.
//!
//! An export comes from anyone, so unpacking one checks it as it goes: only those names, each
//! stored plainly, none too big, and every release one its Game pins, checked by its hash as any
//! install is. A Game folder that's there already is never written over.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use wanderdelve_game::installed::Packages;
use wanderdelve_game::{GAME_FILE, Game, SAVE_FILE, free_folder, game_folders, games_dir, packages_dir};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The most a save file in an export may hold.
pub const MAX_SAVE: u64 = 8 << 30;

/// The most a game.toml in an export may hold.
const MAX_GAME_FILE: u64 = 1 << 20;

/// Writes the stopped Game at `folder`, with its packages from packages folder `packages`, as an
/// export at `out`, replacing what's there. Refused while it's running or missing a package.
pub fn write(folder: &Path, packages: &Path, out: &Path) -> Result<(), String> {
    crate::manage::with_stopped(folder, |game| write_stopped(game, folder, packages, out))
}

/// Writes stopped Game `game`, in `folder`, as `write` does.
fn write_stopped(game: &Game, folder: &Path, packages: &Path, out: &Path) -> Result<(), String> {
    let releases = game.releases(packages).map_err(|e| e.to_string())?;
    let name = folder_name(folder)?;
    let part = out.with_extension("zip.part");
    let save = out.with_extension("save.part");
    let _ = std::fs::remove_file(&save);
    let written = (|| {
        let saves = wanderdelve_saves::Saves::open(game.save()).map_err(|e| e.to_string())?;
        saves.copy_to(&save).map_err(|e| e.to_string())?;
        drop(saves);
        let file = File::create(&part).map_err(|e| format!("couldn't write {}: {e}", part.display()))?;
        let mut zip = ZipWriter::new(file);
        let deflated = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true);
        let stored = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(true);
        let mut put = |entry: String, from: &Path, options| -> Result<(), String> {
            zip.start_file(entry, options).map_err(|e| e.to_string())?;
            let mut file = File::open(from).map_err(|e| format!("couldn't read {}: {e}", from.display()))?;
            std::io::copy(&mut file, &mut zip).map_err(|e| e.to_string())?;
            Ok(())
        };
        put(
            format!("games/{name}/{GAME_FILE}"),
            &folder.join(GAME_FILE),
            deflated,
        )?;
        put(format!("games/{name}/{SAVE_FILE}"), &save, deflated)?;
        for release in &releases {
            let file = folder_name(release)?;
            put(format!("packages/{file}"), release, stored)?;
        }
        zip.finish()
            .map_err(|e| e.to_string())?
            .flush()
            .map_err(|e| e.to_string())?;
        std::fs::rename(&part, out).map_err(|e| format!("couldn't write {}: {e}", out.display()))
    })();
    let _ = std::fs::remove_file(&save);
    let _ = std::fs::remove_file(&part);
    written
}

/// What unpacking an export did.
#[derive(Debug, Clone, PartialEq)]
pub enum Unpacked {
    /// Its Game is in this folder now.
    New(PathBuf),
    /// Its Game's folder was there already, so nothing was written.
    There(PathBuf),
}

/// Unpacks the export at `zip` into data folder `root`: its Game into `games/`, and the releases
/// it hasn't got into `packages/`. A Game folder of the same name is left as it is.
pub fn unpack(root: &Path, zip: &Path) -> Result<Unpacked, String> {
    unpack_at(root, zip, false)
}

/// Unpacks the export at `zip` into data folder `root` as `unpack` does, giving its Game's folder.
/// Where a Game has its folder or its name already, it goes beside it, numbered: `mine-2`, called
/// "Mine (2)".
pub fn unpack_beside(root: &Path, zip: &Path) -> Result<PathBuf, String> {
    match unpack_at(root, zip, true)? {
        Unpacked::New(folder) | Unpacked::There(folder) => Ok(folder),
    }
}

/// Unpacks the export at `zip` into data folder `root`. A Game there already is left as it is, and
/// with `beside` the export's goes beside it.
fn unpack_at(root: &Path, zip: &Path, beside: bool) -> Result<Unpacked, String> {
    let shown = zip.display().to_string();
    let file = File::open(zip).map_err(|e| format!("couldn't read {shown}: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("{shown} isn't a zip: {e}"))?;
    let entries = entries(&mut archive).map_err(|why| format!("{shown} isn't a Game's export: {why}"))?;
    let mut folder = games_dir(root).join(&entries.game);
    let _turn = crate::manage::turn();
    if folder.exists() && !beside {
        return Ok(Unpacked::There(folder));
    }
    let making = games_dir(root).join(format!(".{}.unpacking", entries.game));
    let _ = std::fs::remove_dir_all(&making);
    let made = (|| {
        std::fs::create_dir_all(&making).map_err(|e| format!("couldn't make {}: {e}", making.display()))?;
        extract(
            &mut archive,
            entries.game_file,
            &making.join(GAME_FILE),
            MAX_GAME_FILE,
        )?;
        extract(&mut archive, entries.save, &making.join(SAVE_FILE), MAX_SAVE)?;
        let mut game = Game::read(&making).map_err(|e| e.to_string())?;
        if beside {
            let name = free_name(root, &game.file.name);
            if folder.exists() {
                folder = free_folder(&games_dir(root), unnumbered(&game.file.name));
            }
            if name != game.file.name {
                game.file.name = name;
                game.write().map_err(|e| e.to_string())?;
            }
        }
        wanderdelve_saves::Saves::open(game.save())
            .map_err(|e| format!("its save file doesn't read: {e}"))?;
        let packages = Packages::new(packages_dir(root));
        for index in entries.releases {
            let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
            let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
            let mut bytes = Vec::new();
            (&mut entry)
                .take(wanderdelve_source::zipped::MAX_RELEASE + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| format!("{name}: {e}"))?;
            let hash = wanderdelve_source::release::hash_of_bytes(&bytes);
            if !game.file.packages.iter().any(|pin| pin.hash == hash) {
                return Err(format!("{name} isn't one of the packages its Game is made from"));
            }
            packages
                .install(&bytes, Some(&hash))
                .map_err(|e| format!("{name}: {e}"))?;
        }
        std::fs::rename(&making, &folder).map_err(|e| format!("couldn't make {}: {e}", folder.display()))?;
        Ok(folder)
    })();
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&making);
    }
    made.map(Unpacked::New)
}

/// `name`, or where a Game in data folder `root` has it already, the first of "`name` (2)",
/// "`name` (3)" and so on that none has.
fn free_name(root: &Path, name: &str) -> String {
    let taken: Vec<String> = game_folders(&games_dir(root))
        .iter()
        .filter_map(|folder| Some(Game::read(folder).ok()?.file.name))
        .collect();
    let mut free = name.to_string();
    let mut n = 2;
    while taken.contains(&free) {
        free = format!("{} ({n})", unnumbered(name));
        n += 1;
    }
    free
}

/// `name` without a number that `free_name` put after it.
fn unnumbered(name: &str) -> &str {
    name.strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(base, n)| !base.is_empty() && n.parse::<u32>().is_ok())
        .map_or(name, |(base, _)| base)
}

/// The folder of the Game in the export at `zip`, once it's in data folder `root`: unpacked the
/// first time, and left as it is after that, so a server run on an export again keeps its save.
pub fn ready(root: &Path, zip: &Path) -> Result<PathBuf, String> {
    match unpack(root, zip)? {
        Unpacked::New(folder) => {
            tracing::info!(game = %folder.display(), "unpacked the Game's export");
            Ok(folder)
        }
        Unpacked::There(folder) => {
            tracing::info!(
                game = %folder.display(),
                "the export's Game is there already, so it's run as it is, not unpacked again"
            );
            Ok(folder)
        }
    }
}

/// An export's entries, by their index in the zip.
struct Entries {
    /// The Game's folder name.
    game: String,
    game_file: usize,
    save: usize,
    releases: Vec<usize>,
}

/// Whether the zip at `zip` is laid out as an export is.
pub fn is_one(zip: &Path) -> bool {
    File::open(zip)
        .ok()
        .and_then(|file| ZipArchive::new(file).ok())
        .is_some_and(|mut archive| entries(&mut archive).is_ok())
}

/// Checks every entry in an export, giving where each part is.
fn entries(archive: &mut ZipArchive<File>) -> Result<Entries, String> {
    let (mut game, mut game_file, mut save, mut releases) = (None::<String>, None, None, Vec::new());
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|e| format!("entry {i}: {e}"))?;
        let name = std::str::from_utf8(entry.name_raw())
            .map_err(|_| format!("entry {i}'s name isn't UTF-8"))?
            .to_string();
        if entry.is_dir() {
            continue;
        }
        if entry.is_symlink()
            || entry.encrypted()
            || !matches!(
                entry.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(format!("{name} is stored in a way an export can't be"));
        }
        let parts: Vec<&str> = name.split('/').collect();
        match parts.as_slice() {
            ["packages", file] if plain(file) && file.ends_with(".zip") => releases.push(i),
            ["games", folder, file] if plain(folder) && (*file == GAME_FILE || *file == SAVE_FILE) => {
                if game.as_deref().is_some_and(|g| g != *folder) {
                    return Err("it holds more than one Game".into());
                }
                game = Some(folder.to_string());
                let slot = if *file == GAME_FILE {
                    &mut game_file
                } else {
                    &mut save
                };
                if slot.replace(i).is_some() {
                    return Err(format!("it holds {name} twice"));
                }
            }
            _ => return Err(format!("{name} isn't part of a Game's export")),
        }
    }
    match (game, game_file, save) {
        (Some(game), Some(game_file), Some(save)) => Ok(Entries {
            game,
            game_file,
            save,
            releases,
        }),
        _ => Err("it holds no Game, with its game.toml and save.sqlite".into()),
    }
}

/// Whether `name` is a plain file or folder name: no dots in front, and nothing that reaches
/// elsewhere.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Writes entry `index` to `to`, refusing one past `max` bytes, whatever it says it holds.
fn extract(archive: &mut ZipArchive<File>, index: usize, to: &Path, max: u64) -> Result<(), String> {
    let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
    let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
    if entry.size() > max {
        return Err(format!("{name} is bigger than an export may hold"));
    }
    let mut out = File::create(to).map_err(|e| format!("couldn't write {}: {e}", to.display()))?;
    let copied =
        std::io::copy(&mut (&mut entry).take(max + 1), &mut out).map_err(|e| format!("{name}: {e}"))?;
    if copied > max {
        return Err(format!("{name} is bigger than an export may hold"));
    }
    Ok(())
}

/// The last part of `path`, as a plain name.
fn folder_name(path: &Path) -> Result<String, String> {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| plain(n))
        .ok_or_else(|| format!("{} hasn't a plain name", path.display()))
}
