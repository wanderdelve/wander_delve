//! What's derived from a release and kept on disk, so it's worked out once a machine: the cache of
//! derived data. An entry is keyed by its release set's key (`set_key`, a hash of every release's
//! hash it's derived from, which never change), and by its kind and
//! that kind's version, which goes up whenever how it's derived changes, so an entry is never stale.
//!
//! Nothing in it is the only copy of anything: an entry that's gone, damaged or unreadable is a
//! miss, and is derived again. Each is written to a file of its own beside where it goes and
//! renamed into place, so a crash never leaves half of one, and two programs writing the same entry
//! write the same bytes. Each starts with a mark, its length and a SHA-256 of what follows.
//!
//! Its layout: `<set key>/<kind>-v<version>/<key>.bin`, and `<set key>/used`, touched as
//! the set's entries are read, so the least recently used go first when it's over its cap.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

/// A plate's navmesh: its caves and slabs. Bump its version whenever how it's made changes; the
/// fingerprint test says when.
pub const PLATE_MESH: Kind = Kind {
    name: "plate-mesh",
    version: 1,
};

/// Every kind kept now, at its version: cleaning takes away the rest.
pub const KINDS: [Kind; 1] = [PLATE_MESH];

/// The key derived data is kept under for a set of packages: a SHA-256 of their releases' hashes,
/// in order. What's derived can depend on any of them.
pub fn set_key<'a>(hashes: impl IntoIterator<Item = &'a str>) -> String {
    let mut hashes: Vec<&str> = hashes.into_iter().collect();
    hashes.sort_unstable();
    hashes.dedup();
    let digest = Sha256::digest(hashes.join("\n"));
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// What starts every entry.
const MARK: &[u8; 4] = b"WDDC";
const HEAD: usize = 4 + 8 + 32;

/// The cache in a folder.
#[derive(Debug, Clone)]
pub struct Cache {
    dir: PathBuf,
}

/// What a kind of derived data is called, and its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub name: &'static str,
    pub version: u32,
}

impl Kind {
    fn folder(self) -> String {
        format!("{}-v{}", self.name, self.version)
    }
}

/// What cleaning took away.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cleaned {
    pub releases: usize,
    pub bytes: u64,
}

impl Cache {
    /// The cache in folder `dir`, made as it's written to.
    pub fn new(dir: impl Into<PathBuf>) -> Cache {
        Cache { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, release: &str, kind: Kind, key: &str) -> Option<PathBuf> {
        let plain = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        };
        (plain(release) && plain(key)).then(|| {
            self.dir
                .join(release)
                .join(kind.folder())
                .join(format!("{key}.bin"))
        })
    }

    /// Entry `key` of kind `kind` for release `release`, or None where it's missing or doesn't
    /// read.
    pub fn get<T: DeserializeOwned>(&self, release: &str, kind: Kind, key: &str) -> Option<T> {
        let bytes = std::fs::read(self.path(release, kind, key)?).ok()?;
        let body = checked(&bytes)?;
        let value = postcard::from_bytes(body).ok()?;
        let _ = touch(&self.dir.join(release).join("used"));
        Some(value)
    }

    /// Keeps `value` as entry `key` of kind `kind` for release `release`. A failure to keep it is
    /// only a later miss.
    pub fn put<T: Serialize>(&self, release: &str, kind: Kind, key: &str, value: &T) -> io::Result<()> {
        let Some(path) = self.path(release, kind, key) else {
            return Err(io::Error::other(format!("{release}/{key} isn't a plain name")));
        };
        let body = postcard::to_stdvec(value).map_err(io::Error::other)?;
        let mut bytes = Vec::with_capacity(HEAD + body.len());
        bytes.extend_from_slice(MARK);
        bytes.extend_from_slice(&(body.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&Sha256::digest(&body));
        bytes.extend_from_slice(&body);
        let dir = path.parent().expect("an entry is in a folder");
        std::fs::create_dir_all(dir)?;
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let temporary = dir.join(format!(
            ".{key}.{}.{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&temporary, &bytes)?;
        std::fs::rename(&temporary, &path).inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })?;
        touch(&self.dir.join(release).join("used"))
    }

    /// Takes away the entries of every release but those in `keep`, those of a kind not at a
    /// version in `current`, and then, while it's over `cap` bytes, the least recently used
    /// releases'.
    pub fn clean(&self, keep: &HashSet<String>, current: &[Kind], cap: u64) -> io::Result<Cleaned> {
        let mut cleaned = Cleaned::default();
        let Ok(read) = std::fs::read_dir(&self.dir) else {
            return Ok(cleaned);
        };
        let wanted: HashSet<String> = current.iter().map(|k| k.folder()).collect();
        let mut kept: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        for entry in read.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !path.is_dir() {
                continue;
            }
            if !keep.contains(&name) {
                cleaned.bytes += size(&path);
                cleaned.releases += 1;
                std::fs::remove_dir_all(&path)?;
                continue;
            }
            for kind in std::fs::read_dir(&path)?.flatten() {
                let kind_name = kind.file_name().to_string_lossy().into_owned();
                if kind.path().is_dir() && !wanted.contains(&kind_name) {
                    cleaned.bytes += size(&kind.path());
                    std::fs::remove_dir_all(kind.path())?;
                }
            }
            let used = std::fs::metadata(path.join("used"))
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            kept.push((used, size(&path), path));
        }
        kept.sort_by_key(|(used, _, _)| *used);
        let mut total: u64 = kept.iter().map(|(_, bytes, _)| bytes).sum();
        for (_, bytes, path) in kept {
            if total <= cap {
                break;
            }
            std::fs::remove_dir_all(&path)?;
            total -= bytes;
            cleaned.bytes += bytes;
            cleaned.releases += 1;
        }
        Ok(cleaned)
    }

    /// Takes away everything in it.
    pub fn clear(&self) -> io::Result<()> {
        match std::fs::remove_dir_all(&self.dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// How many bytes it holds.
    pub fn size(&self) -> u64 {
        size(&self.dir)
    }
}

/// An entry's body, where its mark, length and checksum say it's whole.
fn checked(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < HEAD || &bytes[..4] != MARK {
        return None;
    }
    let len = u64::from_le_bytes(bytes[4..12].try_into().ok()?) as usize;
    let body = &bytes[HEAD..];
    (body.len() == len && Sha256::digest(body)[..] == bytes[12..HEAD]).then_some(body)
}

fn touch(path: &Path) -> io::Result<()> {
    std::fs::File::options()
        .create(true)
        .append(true)
        .open(path)?
        .set_modified(SystemTime::now())
}

/// The bytes of every file under `path`.
fn size(path: &Path) -> u64 {
    let Ok(read) = std::fs::read_dir(path) else {
        return std::fs::metadata(path).map_or(0, |m| m.len());
    };
    read.flatten().map(|e| size(&e.path())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESH: Kind = Kind {
        name: "mesh",
        version: 1,
    };

    fn hash(c: char) -> String {
        std::iter::repeat_n(c, 64).collect()
    }

    #[test]
    fn an_entry_comes_back_as_it_was_kept() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        let (r, value) = (hash('a'), vec![(1i64, 2.5f64), (3, 4.0)]);
        assert_eq!(cache.get::<Vec<(i64, f64)>>(&r, MESH, "0_0"), None);
        cache.put(&r, MESH, "0_0", &value).unwrap();
        assert_eq!(cache.get(&r, MESH, "0_0"), Some(value));
        let newer = Kind { version: 2, ..MESH };
        assert_eq!(
            cache.get::<Vec<(i64, f64)>>(&r, newer, "0_0"),
            None,
            "another version misses"
        );
        assert!(
            cache.put(&r, MESH, "../out", &1u8).is_err(),
            "keys are plain names"
        );
        assert!(dir.path().join(&r).join("used").is_file());
        let leftovers = std::fs::read_dir(dir.path().join(&r).join("mesh-v1"))
            .unwrap()
            .count();
        assert_eq!(leftovers, 1, "no temporary files left");
    }

    #[test]
    fn a_damaged_entry_is_a_miss() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        let r = hash('b');
        cache.put(&r, MESH, "k", &vec![7u32; 100]).unwrap();
        let path = dir.path().join(&r).join("mesh-v1/k.bin");
        let mut bytes = std::fs::read(&path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(cache.get::<Vec<u32>>(&r, MESH, "k"), None);
        std::fs::write(&path, &bytes[..10]).unwrap();
        assert_eq!(cache.get::<Vec<u32>>(&r, MESH, "k"), None);
        std::fs::write(&path, b"").unwrap();
        assert_eq!(cache.get::<Vec<u32>>(&r, MESH, "k"), None);
    }

    #[test]
    fn cleaning_keeps_pinned_releases_current_kinds_and_the_recently_used_under_its_cap() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        let (old, pinned, recent, gone) = (hash('c'), hash('d'), hash('e'), hash('f'));
        let big = vec![0u8; 10_000];
        for r in [&old, &pinned, &recent, &gone] {
            cache.put(r, MESH, "k", &big).unwrap();
        }
        let stale = Kind { version: 0, ..MESH };
        cache.put(&pinned, stale, "k", &big).unwrap();
        let long_ago = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        for r in [&old, &pinned] {
            std::fs::File::options()
                .append(true)
                .open(dir.path().join(r).join("used"))
                .unwrap()
                .set_modified(long_ago)
                .unwrap();
        }
        let keep: HashSet<String> = [&old, &pinned, &recent].into_iter().cloned().collect();
        let cleaned = cache.clean(&keep, &[MESH], 25_000).unwrap();
        assert_eq!(cleaned.releases, 2, "the one nothing keeps, and one over the cap");
        assert!(!dir.path().join(&gone).exists());
        assert!(
            !dir.path().join(&pinned).join("mesh-v0").exists(),
            "old versions go"
        );
        assert!(dir.path().join(&recent).exists(), "the most recently used stays");
        let left = [&old, &pinned]
            .iter()
            .filter(|r| dir.path().join(r).exists())
            .count();
        assert_eq!(left, 1, "one of the two least recently used went");
        assert!(cache.size() <= 25_000);
        cache.clear().unwrap();
        assert!(!dir.path().exists());
        cache.clear().unwrap();
    }
}
