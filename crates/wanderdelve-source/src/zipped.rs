//! A release zip, read as a package's folder is: in place, and only inside it.
//!
//! A zip comes from anyone, so it's checked whole as it opens. Every entry has a plain path (as
//! `files::is_path` has it), no entry is a link, encrypted or stored with a method other than
//! stored or deflated, no two entries share a name, there are at most `MAX_FILES` of them, none
//! says it holds more than `MAX_FILE` bytes, and all of them together at most `MAX_RELEASE`. A read
//! still stops at `MAX_FILE`, in case an entry's size lies.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use zip::{CompressionMethod, ZipArchive};

use crate::Error;
use crate::files::{MAX_FILE, MAX_FILES, is_path};
use crate::release_db::{self, Stored};

/// The most a release's files may hold, all together.
pub const MAX_RELEASE: u64 = 8 << 30;

/// A release zip, checked, its files by path.
pub struct Zipped {
    path: PathBuf,
    /// Each file's index in the zip, by its path.
    names: BTreeMap<String, usize>,
    archive: Mutex<ZipArchive<File>>,
    /// Its records file's contents, once read.
    contents: OnceLock<Arc<Stored>>,
}

impl std::fmt::Debug for Zipped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Zipped({})", self.path.display())
    }
}

impl Zipped {
    /// The release zip at `path`, checked.
    pub(crate) fn open(path: &Path) -> Result<Self, Error> {
        let shown = path.display().to_string();
        let bad = |why: String| Error::Invalid(shown.clone(), why);
        let file = File::open(path).map_err(|e| Error::Io(shown.clone(), e))?;
        let mut archive = ZipArchive::new(file).map_err(|e| bad(format!("isn't a zip: {e}")))?;
        if archive.len() > MAX_FILES {
            return Err(Error::TooMany(shown, MAX_FILES));
        }
        let (mut names, mut total) = (BTreeMap::new(), 0u64);
        for i in 0..archive.len() {
            let entry = archive
                .by_index_raw(i)
                .map_err(|e| bad(format!("entry {i}: {e}")))?;
            let name = std::str::from_utf8(entry.name_raw())
                .map_err(|_| bad(format!("entry {i}'s name isn't UTF-8")))?
                .to_string();
            if entry.is_dir() {
                continue;
            }
            if !is_path(&name) {
                return Err(Error::Name(name));
            }
            if entry.is_symlink() {
                return Err(Error::Outside(name));
            }
            if entry.encrypted()
                || !matches!(
                    entry.compression(),
                    CompressionMethod::Stored | CompressionMethod::Deflated
                )
            {
                return Err(Error::Invalid(
                    name,
                    "is stored in a way a release can't be".into(),
                ));
            }
            if entry.size() > MAX_FILE {
                return Err(Error::TooBig(name, MAX_FILE));
            }
            total += entry.size();
            if total > MAX_RELEASE {
                return Err(Error::TooBig(shown, MAX_RELEASE));
            }
            if names.insert(name.clone(), i).is_some() {
                return Err(Error::Invalid(name, "is in the zip twice".into()));
            }
        }
        if !names.contains_key(release_db::NAME) {
            return Err(bad(format!("isn't a release: it has no {}", release_db::NAME)));
        }
        Ok(Zipped {
            path: path.to_path_buf(),
            names,
            archive: Mutex::new(archive),
            contents: OnceLock::new(),
        })
    }

    /// What its records file holds, read and checked the first time it's asked for.
    pub(crate) fn contents(&self) -> Result<Arc<Stored>, Error> {
        if let Some(c) = self.contents.get() {
            return Ok(c.clone());
        }
        let bytes = self.read(release_db::NAME)?.ok_or_else(|| {
            Error::Invalid(
                self.path.display().to_string(),
                format!("has no {}", release_db::NAME),
            )
        })?;
        let read = Arc::new(release_db::read(&bytes)?);
        Ok(self.contents.get_or_init(|| read).clone())
    }

    /// Every file in the zip, by path, in order, as the zip has them: without reading its
    /// records file, whatever format that's in.
    pub(crate) fn names(&self) -> Vec<String> {
        self.names.keys().cloned().collect()
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// A file's bytes, or None when the zip hasn't got it.
    pub(crate) fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        if !is_path(name) {
            return Err(Error::Name(name.to_string()));
        }
        let Some(&i) = self.names.get(name) else {
            return Ok(None);
        };
        let mut archive = self.archive.lock().unwrap_or_else(|e| e.into_inner());
        let entry = archive
            .by_index(i)
            .map_err(|e| Error::Invalid(name.to_string(), e.to_string()))?;
        let mut bytes = Vec::new();
        entry
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Io(name.to_string(), e))?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(Error::TooBig(name.to_string(), MAX_FILE));
        }
        Ok(Some(bytes))
    }

    /// The names of the files, or of the folders, right in folder `dir` (`""` for the top), in
    /// order.
    pub(crate) fn entries(&self, dir: &str, folders: bool) -> Result<Vec<String>, Error> {
        if !dir.is_empty() && !is_path(dir) {
            return Err(Error::Name(dir.to_string()));
        }
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let mut out = BTreeSet::new();
        // Its Lands and dungeons are in its records file, whether or not they have files of their own.
        if folders && dir == "lands" {
            out.extend(self.contents()?.lands().map(str::to_string));
        }
        if folders && dir == crate::dungeon::DUNGEONS {
            out.extend(self.contents()?.dungeons().map(str::to_string));
        }
        for name in self
            .names
            .range(prefix.clone()..)
            .map(|(n, _)| n)
            .take_while(|n| n.starts_with(&prefix))
        {
            let rest = &name[prefix.len()..];
            match (rest.split_once('/'), folders) {
                (Some((folder, _)), true) => {
                    out.insert(folder.to_string());
                }
                (None, false) => {
                    out.insert(rest.to_string());
                }
                _ => {}
            }
        }
        Ok(out.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::{SimpleFileOptions, ZipWriter};

    use crate::Error;
    use crate::files::Folder;

    /// A zip at `dir/r.zip` of `files`, and `links` to paths.
    fn zipped(dir: &std::path::Path, files: &[(&str, &[u8])], links: &[(&str, &str)]) -> std::path::PathBuf {
        let path = dir.join("r.zip");
        let mut zip = ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = SimpleFileOptions::default();
        let records = crate::release_db::write(&Default::default()).unwrap();
        zip.start_file(crate::release_db::NAME, options).unwrap();
        zip.write_all(&records).unwrap();
        for (name, bytes) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        for (name, to) in links {
            zip.add_symlink(*name, *to, options).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn a_release_zip_reads_as_a_folder_does() {
        let dir = tempfile::tempdir().unwrap();
        let path = zipped(
            dir.path(),
            &[
                ("manifest.json", b"{}"),
                ("lands/main/ground/0_0.heights", b"h"),
                ("lands/main/land.json", b"{}"),
                ("lands/isle/land.json", b"{}"),
            ],
            &[],
        );
        let f = Folder::open(&path).unwrap();
        assert!(f.is_release());
        assert_eq!(f.read("lands/main/ground/0_0.heights").unwrap().unwrap(), b"h");
        assert!(f.read("lands/main/none").unwrap().is_none());
        assert_eq!(f.files("").unwrap(), ["manifest.json", "records.sqlite"]);
        assert_eq!(f.folders("lands").unwrap(), ["isle", "main"]);
        assert_eq!(f.files("lands/main").unwrap(), ["land.json"]);
        assert_eq!(f.walk("lands/main").unwrap(), ["ground/0_0.heights", "land.json"]);
        assert!(f.files("lands/none").unwrap().is_empty());
        assert!(matches!(f.read("../x"), Err(Error::Name(_))));
        for changed in [
            f.write("a.json", b"{}"),
            f.remove("manifest.json"),
            f.remove_folder("lands"),
            f.prune("lands"),
        ] {
            assert!(matches!(changed, Err(Error::Invalid(_, why)) if why.contains("can't be changed")));
        }
        assert_eq!(f.read("manifest.json").unwrap().unwrap(), b"{}");
    }

    #[test]
    fn a_zip_with_paths_out_of_it_or_links_is_refused() {
        for (files, links) in [
            (vec![("../escape.json", &b"{}"[..])], vec![]),
            (vec![("/etc/passwd", &b""[..])], vec![]),
            (vec![("Records/a.json", &b""[..])], vec![]),
            (vec![("a\\b.json", &b""[..])], vec![]),
            (vec![], vec![("lands", "/etc")]),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = zipped(dir.path(), &files, &links);
            let refused = Folder::open(&path).unwrap_err();
            assert!(
                matches!(refused, Error::Name(_) | Error::Outside(_)),
                "{files:?} {links:?}: {refused}"
            );
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("r.zip"), b"not a zip").unwrap();
        assert!(matches!(
            Folder::open(&dir.path().join("r.zip")),
            Err(Error::Invalid(_, _))
        ));
        let path = dir.path().join("world.zip");
        let mut zip = ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file("world.json", SimpleFileOptions::default())
            .unwrap();
        zip.finish().unwrap();
        let refused = Folder::open(&path).unwrap_err().to_string();
        assert!(refused.contains("isn't a release"), "{refused}");
    }
}
