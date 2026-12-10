//! A world's files, from its folder or a zip, read by their paths in the world (`world.json`,
//! `places/continents/main/layout.json`).
//!
//! Worlds come from anyone, so neither kind reads outside the world: paths with `..`, absolute paths
//! and links out of the folder are refused, and a zip's files are read only up to a size cap whatever
//! the zip says they hold, so a zip bomb can't fill memory.

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use zip::ZipArchive;

/// The most one file may hold, unpacked.
pub const MAX_FILE: u64 = 256 << 20;
/// The most files a zip may hold.
pub const MAX_ENTRIES: usize = 200_000;

#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("{0}: {1}")]
    Zip(String, zip::result::ZipError),
    #[error("{0} isn't a path inside the world")]
    Outside(String),
    #[error("{0} holds more than {MAX_FILE} bytes")]
    TooBig(String),
    #[error("the zip holds more than {MAX_ENTRIES} files")]
    TooMany,
    #[error("there's no world.json in {0}")]
    NoWorld(String),
}

/// A world's files.
pub enum Files {
    Folder(PathBuf),
    Zip {
        archive: Mutex<ZipArchive<File>>,
        /// Each file's index in the archive, by its path in the world.
        index: HashMap<String, usize>,
    },
}

impl Files {
    /// Opens a world's folder, or a zip of it: with world.json at the top or in one folder at the top,
    /// as GitHub's zips have it. A package's release zip opens too, its package.json at the top.
    pub fn open(path: &Path) -> Result<Self, FilesError> {
        let shown = path.display().to_string();
        if path.is_dir() {
            let root = path
                .canonicalize()
                .map_err(|e| FilesError::Io(shown.clone(), e))?;
            if !root.join("world.json").is_file() {
                return Err(FilesError::NoWorld(shown));
            }
            return Ok(Files::Folder(root));
        }
        let file = File::open(path).map_err(|e| FilesError::Io(shown.clone(), e))?;
        let archive = ZipArchive::new(file).map_err(|e| FilesError::Zip(shown.clone(), e))?;
        if archive.len() > MAX_ENTRIES {
            return Err(FilesError::TooMany);
        }
        let mut names = Vec::new();
        for i in 0..archive.len() {
            let Some(Ok(name)) = archive.name_for_index(i) else {
                continue;
            };
            if name.ends_with('/') {
                continue;
            }
            if let Some(clean) = clean(&name) {
                names.push((clean, i));
            }
        }
        let prefix = if names
            .iter()
            .any(|(n, _)| n == "world.json" || n == "package.json")
        {
            String::new()
        } else {
            let top = names
                .iter()
                .find_map(|(n, _)| n.strip_suffix("/world.json").filter(|t| !t.contains('/')));
            match top {
                Some(top) => format!("{top}/"),
                None => return Err(FilesError::NoWorld(shown)),
            }
        };
        let index = names
            .into_iter()
            .filter_map(|(n, i)| n.strip_prefix(&prefix).map(|rest| (rest.to_string(), i)))
            .collect();
        Ok(Files::Zip {
            archive: Mutex::new(archive),
            index,
        })
    }

    /// A file's bytes, or None when the world hasn't got it.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, FilesError> {
        let clean = clean(name).ok_or_else(|| FilesError::Outside(name.to_string()))?;
        match self {
            Files::Folder(root) => {
                let path = root.join(&clean);
                if !path.exists() {
                    return Ok(None);
                }
                let real = path
                    .canonicalize()
                    .map_err(|e| FilesError::Io(name.to_string(), e))?;
                if !real.starts_with(root) {
                    return Err(FilesError::Outside(name.to_string()));
                }
                if !real.is_file() {
                    return Ok(None);
                }
                let file = File::open(&real).map_err(|e| FilesError::Io(name.to_string(), e))?;
                read_capped(file, name, MAX_FILE).map(Some)
            }
            Files::Zip { archive, index } => {
                let Some(&i) = index.get(&clean) else {
                    return Ok(None);
                };
                let mut archive = archive.lock().unwrap_or_else(|e| e.into_inner());
                let entry = archive
                    .by_index(i)
                    .map_err(|e| FilesError::Zip(name.to_string(), e))?;
                read_capped(entry, name, MAX_FILE).map(Some)
            }
        }
    }

    /// The paths of the files right in a folder of the world (`classes` gives `classes/a.json`),
    /// in order; none when it hasn't got the folder.
    pub fn list(&self, dir: &str) -> Result<Vec<String>, FilesError> {
        let clean = clean(dir).ok_or_else(|| FilesError::Outside(dir.to_string()))?;
        let mut out = match self {
            Files::Folder(root) => {
                let path = root.join(&clean);
                if !path.is_dir() {
                    return Ok(Vec::new());
                }
                let real = path
                    .canonicalize()
                    .map_err(|e| FilesError::Io(dir.to_string(), e))?;
                if !real.starts_with(root) {
                    return Err(FilesError::Outside(dir.to_string()));
                }
                let entries = std::fs::read_dir(&real).map_err(|e| FilesError::Io(dir.to_string(), e))?;
                let mut out = Vec::new();
                for e in entries {
                    let e = e.map_err(|e| FilesError::Io(dir.to_string(), e))?;
                    if let Some(name) = e.file_name().to_str()
                        && e.path().is_file()
                    {
                        out.push(format!("{clean}/{name}"));
                    }
                }
                out
            }
            Files::Zip { index, .. } => {
                let prefix = format!("{clean}/");
                index
                    .keys()
                    .filter(|n| n.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('/')))
                    .cloned()
                    .collect()
            }
        };
        out.sort();
        Ok(out)
    }

    /// Every file's path in the world, in order, leaving out hidden ones (`.git`) in a folder.
    pub fn all(&self) -> Result<Vec<String>, FilesError> {
        let mut out = match self {
            Files::Folder(root) => {
                let mut out = Vec::new();
                let mut dirs = vec![(root.clone(), String::new())];
                while let Some((dir, prefix)) = dirs.pop() {
                    let shown = dir.display().to_string();
                    for e in std::fs::read_dir(&dir).map_err(|e| FilesError::Io(shown.clone(), e))? {
                        let e = e.map_err(|e| FilesError::Io(shown.clone(), e))?;
                        let Some(name) = e.file_name().to_str().map(str::to_string) else {
                            continue;
                        };
                        let kind = e.file_type().map_err(|e| FilesError::Io(shown.clone(), e))?;
                        if name.starts_with('.') || kind.is_symlink() && !e.path().is_file() {
                            continue;
                        }
                        let path = format!("{prefix}{name}");
                        if kind.is_dir() {
                            dirs.push((e.path(), format!("{path}/")));
                        } else {
                            out.push(path);
                        }
                    }
                }
                out
            }
            Files::Zip { index, .. } => index.keys().cloned().collect(),
        };
        out.sort();
        Ok(out)
    }

    /// A hash of the world's files, their paths and bytes, the same for a folder and a zip of it:
    /// what a client and a server check to know they have the same world. Hex SHA-256.
    pub fn hash(&self) -> Result<String, FilesError> {
        let mut h = Sha256::new();
        for path in self.all()? {
            let bytes = self.read(&path)?.unwrap_or_default();
            h.update(path.as_bytes());
            h.update([0]);
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(&bytes);
        }
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    /// A JSON file, read into `T`, or None when the world hasn't got it.
    pub fn json<T: serde::de::DeserializeOwned>(&self, name: &str) -> Result<Option<T>, crate::Error> {
        match self.read(name)? {
            None => Ok(None),
            Some(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| crate::Error::Json(name.to_string(), e)),
        }
    }
}

/// A path inside the world, with `/` between its parts, or None for one that leaves it.
fn clean(name: &str) -> Option<String> {
    let mut parts = Vec::new();
    for c in Path::new(name).components() {
        match c {
            Component::Normal(p) => parts.push(p.to_str()?),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn read_capped(r: impl Read, name: &str, cap: u64) -> Result<Vec<u8>, FilesError> {
    let mut out = Vec::new();
    r.take(cap + 1)
        .read_to_end(&mut out)
        .map_err(|e| FilesError::Io(name.to_string(), e))?;
    if out.len() as u64 > cap {
        return Err(FilesError::TooBig(name.to_string()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zip_of(files: &[(&str, &str)]) -> tempfile::NamedTempFile {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut z = zip::ZipWriter::new(tmp.reopen().unwrap());
        for (name, body) in files {
            z.start_file(*name, SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        tmp
    }

    #[test]
    fn a_folder_and_a_zip_of_it_hash_the_same() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::fs::create_dir_all(dir.path().join("places/deep")).unwrap();
        std::fs::write(dir.path().join("places/deep/a.json"), "[1]").unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join(".git/HEAD"), "ref").unwrap();
        let folder = Files::open(dir.path()).unwrap();
        assert_eq!(folder.all().unwrap(), ["places/deep/a.json", "world.json"]);
        let zip = zip_of(&[("top/world.json", "{}"), ("top/places/deep/a.json", "[1]")]);
        let zipped = Files::open(zip.path()).unwrap();
        let hash = folder.hash().unwrap();
        assert_eq!(hash.len(), 64);
        assert_eq!(zipped.hash().unwrap(), hash);
        let other = zip_of(&[("world.json", "{}"), ("places/deep/a.json", "[2]")]);
        assert_ne!(Files::open(other.path()).unwrap().hash().unwrap(), hash);
    }

    #[test]
    fn cleans_paths() {
        assert_eq!(clean("a/./b.json").as_deref(), Some("a/b.json"));
        assert_eq!(clean("../etc/passwd"), None);
        assert_eq!(clean("/etc/passwd"), None);
        assert_eq!(clean("a/../../b"), None);
        assert_eq!(clean(""), None);
    }

    #[test]
    fn reads_a_folder_and_refuses_paths_out_of_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::fs::create_dir(dir.path().join("places")).unwrap();
        std::fs::write(dir.path().join("places/a.json"), "[1]").unwrap();
        let files = Files::open(dir.path()).unwrap();
        assert_eq!(files.read("places/a.json").unwrap().unwrap(), b"[1]");
        assert_eq!(files.read("places/none.json").unwrap(), None);
        assert_eq!(files.read("places").unwrap(), None);
        assert!(matches!(files.read("../x"), Err(FilesError::Outside(_))));
        assert_eq!(files.list("places").unwrap(), vec!["places/a.json"]);
        assert!(files.list("none").unwrap().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_link_out_of_the_folder() {
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret"), "x").unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret"), dir.path().join("link")).unwrap();
        let files = Files::open(dir.path()).unwrap();
        assert!(matches!(files.read("link"), Err(FilesError::Outside(_))));
    }

    #[test]
    fn a_folder_needs_world_json() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(Files::open(dir.path()), Err(FilesError::NoWorld(_))));
    }

    #[test]
    fn reads_a_zip_with_world_json_at_the_top() {
        let z = zip_of(&[("world.json", "{}"), ("a/b.json", "2")]);
        let files = Files::open(z.path()).unwrap();
        assert_eq!(files.read("a/b.json").unwrap().unwrap(), b"2");
    }

    #[test]
    fn reads_a_zip_in_one_folder_as_github_makes_them() {
        let z = zip_of(&[
            ("repo-abc123/world.json", "{}"),
            ("repo-abc123/a/b.json", "2"),
            ("other.txt", "x"),
        ]);
        let files = Files::open(z.path()).unwrap();
        assert_eq!(files.read("world.json").unwrap().unwrap(), b"{}");
        assert_eq!(files.read("a/b.json").unwrap().unwrap(), b"2");
        assert_eq!(files.read("other.txt").unwrap(), None);
        assert_eq!(files.list("a").unwrap(), vec!["a/b.json"]);
    }

    #[test]
    fn a_zip_needs_world_json_and_skips_paths_out_of_it() {
        let z = zip_of(&[("a/b/world.json", "{}")]);
        assert!(matches!(Files::open(z.path()), Err(FilesError::NoWorld(_))));
        let z = zip_of(&[("world.json", "{}"), ("../evil.json", "1")]);
        let files = Files::open(z.path()).unwrap();
        assert!(matches!(files.read("../evil.json"), Err(FilesError::Outside(_))));
    }

    #[test]
    fn caps_what_a_file_may_hold() {
        assert_eq!(read_capped(&[1u8; 10][..], "x", 10).unwrap().len(), 10);
        let more = std::io::repeat(0).take(11);
        assert!(matches!(read_capped(more, "x", 10), Err(FilesError::TooBig(_))));
    }
}
