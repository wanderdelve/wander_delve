//! A package's folder, read and written only inside it.
//!
//! Packages come from anyone, so a path is only ever a run of plain names (lowercase letters, digits,
//! `-`, `_` and `.`, not starting with `.`), links that lead out of the folder are refused, and a file
//! is read only up to a size cap.
//!
//! A released package is its zip, read in place the same way and never written (zipped.rs).

use crate::Error;
use crate::zipped::Zipped;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most one file may hold.
pub const MAX_FILE: u64 = 256 << 20;
/// The most files a walk of a folder may find.
pub const MAX_FILES: usize = 500_000;

/// A package's folder, or its release zip.
#[derive(Debug, Clone)]
pub struct Folder {
    root: PathBuf,
    zip: Option<std::sync::Arc<Zipped>>,
}

impl Folder {
    /// The package in folder `path`, or in the release zip at `path`, which has to be there.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let root = path.canonicalize().map_err(|e| io(path, e))?;
        if root.is_file() {
            let zip = Zipped::open(&root)?;
            return Ok(Folder {
                root,
                zip: Some(std::sync::Arc::new(zip)),
            });
        }
        if !root.is_dir() {
            return Err(Error::Invalid(shown(path), "isn't a folder".to_string()));
        }
        Ok(Folder { root, zip: None })
    }

    /// What a release zip's records file holds; None for a package's source folder.
    pub fn release_contents(&self) -> Option<Result<std::sync::Arc<crate::release_db::Stored>, Error>> {
        self.zip.as_ref().map(|zip| zip.contents())
    }

    /// Every file in a release zip, by path, in order, its records file's contents unread; None
    /// for a package's source folder.
    pub fn zip_files(&self) -> Option<Vec<String>> {
        self.zip.as_ref().map(|zip| zip.names())
    }

    /// Whether it's a release zip, which can't be changed.
    pub fn is_release(&self) -> bool {
        self.zip.is_some()
    }

    /// An error for changing `name` in a release zip, which can't be.
    fn unchangeable(&self, name: &str) -> Result<(), Error> {
        match &self.zip {
            Some(zip) => Err(Error::Invalid(
                format!("{}: {name}", zip.path().display()),
                "is in a release, which can't be changed".into(),
            )),
            None => Ok(()),
        }
    }

    /// Makes folder `path` if it isn't there, and opens it.
    pub fn create(path: &Path) -> Result<Self, Error> {
        std::fs::create_dir_all(path).map_err(|e| io(path, e))?;
        Self::open(path)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A file's bytes, or None when the package hasn't got it.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        if let Some(zip) = &self.zip {
            return zip.read(name);
        }
        let Some(real) = self.existing(name)? else {
            return Ok(None);
        };
        if !real.is_file() {
            return Ok(None);
        }
        let file = File::open(&real).map_err(|e| Error::Io(name.to_string(), e))?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Io(name.to_string(), e))?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(Error::TooBig(name.to_string(), MAX_FILE));
        }
        Ok(Some(bytes))
    }

    /// Writes a file, making the folders it's in.
    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.unchangeable(name)?;
        let path = self.path(name)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::Io(name.to_string(), e))?;
            let real = dir.canonicalize().map_err(|e| Error::Io(name.to_string(), e))?;
            if !real.starts_with(&self.root) {
                return Err(Error::Outside(name.to_string()));
            }
        }
        if path.is_symlink() {
            return Err(Error::Outside(name.to_string()));
        }
        std::fs::write(&path, bytes).map_err(|e| Error::Io(name.to_string(), e))
    }

    /// Takes a file away, if it's there.
    pub fn remove(&self, name: &str) -> Result<(), Error> {
        self.unchangeable(name)?;
        if let Some(real) = self.existing(name)?
            && real.is_file()
        {
            std::fs::remove_file(&real).map_err(|e| Error::Io(name.to_string(), e))?;
        }
        Ok(())
    }

    /// Takes away folder `dir` and everything in it, if it's there.
    pub fn remove_folder(&self, dir: &str) -> Result<(), Error> {
        self.unchangeable(dir)?;
        let path = self.path(dir)?;
        if path.is_symlink() {
            return Err(Error::Outside(dir.to_string()));
        }
        if let Some(real) = self.existing(dir)?
            && real.is_dir()
        {
            std::fs::remove_dir_all(&real).map_err(|e| Error::Io(dir.to_string(), e))?;
        }
        Ok(())
    }

    /// Takes away the empty folders under folder `dir`, and `dir` itself if it's left empty.
    pub fn prune(&self, dir: &str) -> Result<(), Error> {
        self.unchangeable(dir)?;
        for sub in self.folders(dir)? {
            self.prune(&join(dir, &sub))?;
        }
        if dir.is_empty() {
            return Ok(());
        }
        if let Some(real) = self.existing(dir)?
            && real.is_dir()
            && std::fs::read_dir(&real)
                .map_err(|e| Error::Io(dir.to_string(), e))?
                .next()
                .is_none()
        {
            std::fs::remove_dir(&real).map_err(|e| Error::Io(dir.to_string(), e))?;
        }
        Ok(())
    }

    /// The names of the files right in folder `dir` (`""` for the top), without the folder, in
    /// order; none when it hasn't got the folder.
    pub fn files(&self, dir: &str) -> Result<Vec<String>, Error> {
        self.entries(dir, false)
    }

    /// The names of the folders right in folder `dir`, in order.
    pub fn folders(&self, dir: &str) -> Result<Vec<String>, Error> {
        self.entries(dir, true)
    }

    /// The paths of every file under folder `dir`, from it (`a/b.json`), in order.
    pub fn walk(&self, dir: &str) -> Result<Vec<String>, Error> {
        let mut out = Vec::new();
        let mut todo = vec![String::new()];
        while let Some(sub) = todo.pop() {
            let at = join(dir, &sub);
            for f in self.files(&at)? {
                out.push(join(&sub, &f));
                if out.len() > MAX_FILES {
                    return Err(Error::TooMany(dir.to_string(), MAX_FILES));
                }
            }
            for d in self.folders(&at)? {
                todo.push(join(&sub, &d));
            }
        }
        out.sort();
        Ok(out)
    }

    fn entries(&self, dir: &str, folders: bool) -> Result<Vec<String>, Error> {
        if let Some(zip) = &self.zip {
            return zip.entries(dir, folders);
        }
        let real = if dir.is_empty() {
            Some(self.root.clone())
        } else {
            self.existing(dir)?
        };
        let Some(real) = real.filter(|r| r.is_dir()) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for e in std::fs::read_dir(&real).map_err(|e| Error::Io(dir.to_string(), e))? {
            let e = e.map_err(|e| Error::Io(dir.to_string(), e))?;
            let Some(name) = e.file_name().to_str().map(str::to_string) else {
                continue;
            };
            // Hidden files (.git, .DS_Store) and names a package can't have aren't the package's.
            if !is_name(&name) {
                continue;
            }
            let kind = e.file_type().map_err(|e| Error::Io(dir.to_string(), e))?;
            let wanted = if folders { kind.is_dir() } else { kind.is_file() };
            if wanted {
                out.push(name);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Where `name` is on disk, without following anything.
    fn path(&self, name: &str) -> Result<PathBuf, Error> {
        if !is_path(name) {
            return Err(Error::Name(name.to_string()));
        }
        Ok(name.split('/').fold(self.root.clone(), |p, part| p.join(part)))
    }

    /// Where `name` really is, or None when it isn't there; an error when it leads out of the folder.
    fn existing(&self, name: &str) -> Result<Option<PathBuf>, Error> {
        let path = self.path(name)?;
        if !path.exists() {
            return Ok(None);
        }
        let real = path.canonicalize().map_err(|e| Error::Io(name.to_string(), e))?;
        if !real.starts_with(&self.root) {
            return Err(Error::Outside(name.to_string()));
        }
        Ok(Some(real))
    }
}

/// Whether `path` is a package: a folder, or a release zip, with a manifest that's there to read.
pub fn is_package(path: &Path) -> bool {
    Folder::open(path).is_ok_and(|f| f.read(crate::manifest::MANIFEST).is_ok_and(|m| m.is_some()))
}

/// Whether `name` is one a package's file or folder may have: lowercase letters, digits, `-`, `_`
/// and `.`, not starting with `.`.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.'))
}

/// Whether `path` is names joined by `/`.
pub fn is_path(path: &str) -> bool {
    path.split('/').all(is_name)
}

fn join(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a}/{b}"),
    }
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::Io(shown(path), e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain() {
        for good in ["a", "-1_2.heights", "custom_items", "iron-ring.json", "b0mt8cr7"] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", ".", "..", ".git", "A.json", "a b", "a/b", "a\\b", "é"] {
            assert!(!is_name(bad), "{bad}");
        }
        assert!(is_path("records/items/custom_items/iron-ring.json"));
        assert!(!is_path("records/../x"));
        assert!(!is_path("/etc/passwd"));
        assert!(!is_path("records//x"));
    }

    #[test]
    fn reads_and_writes_inside_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        f.write("records/items/a/b.json", b"{}").unwrap();
        assert_eq!(f.read("records/items/a/b.json").unwrap().unwrap(), b"{}");
        assert!(f.read("records/items/none.json").unwrap().is_none());
        assert_eq!(f.walk("records").unwrap(), vec!["items/a/b.json"]);
        assert_eq!(f.folders("records").unwrap(), vec!["items"]);
        assert!(f.files("records/none").unwrap().is_empty());
        f.remove("records/items/a/b.json").unwrap();
        assert!(f.read("records/items/a/b.json").unwrap().is_none());
        f.write("records/lore/c.json", b"{}").unwrap();
        f.prune("records").unwrap();
        assert_eq!(f.folders("records").unwrap(), vec!["lore"]);
        f.remove_folder("records").unwrap();
        assert!(f.folders("").unwrap().is_empty());
        f.remove_folder("records").unwrap();
        assert!(matches!(f.read("../x"), Err(Error::Name(_))));
        assert!(matches!(f.write("a/../../x", b""), Err(Error::Name(_))));
    }

    #[test]
    fn hidden_files_are_not_the_packages() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join(".git/config"), "").unwrap();
        std::fs::write(dir.path().join("Readme.MD"), "").unwrap();
        std::fs::write(dir.path().join("package.json"), "").unwrap();
        let f = Folder::open(dir.path()).unwrap();
        assert_eq!(f.walk("").unwrap(), vec!["package.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn links_out_of_the_folder_are_refused() {
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret"), "x").unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("out")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret"), dir.path().join("secret")).unwrap();
        let f = Folder::open(dir.path()).unwrap();
        assert!(matches!(f.read("out/secret"), Err(Error::Outside(_))));
        assert!(matches!(f.read("secret"), Err(Error::Outside(_))));
        assert!(matches!(f.write("out/new", b"x"), Err(Error::Outside(_))));
        assert!(matches!(f.write("secret", b"x"), Err(Error::Outside(_))));
        assert!(matches!(f.remove_folder("out"), Err(Error::Outside(_))));
        assert!(outside.path().join("secret").exists());
        assert!(!outside.path().join("new").exists());
        assert_eq!(
            std::fs::read_to_string(outside.path().join("secret")).unwrap(),
            "x"
        );
    }
}
