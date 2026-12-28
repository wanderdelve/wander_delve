//! A set of packages played together, such as the packages folder's: each package's manifest read
//! and checked, and the set refused when two share a slug or one's dependency isn't there in a
//! version that meets it (`Version::meets`). Nothing more is read till it's asked for. Ids reach
//! across the set: a bare id is the same package's thing, and `<slug>:<id>` the package `<slug>`'s.

use std::path::{Path, PathBuf};

use crate::Error;
use crate::assets::{self, Assets, Listed};
use crate::files::Folder;
use crate::manifest::{Dependency, MANIFEST, Manifest, Version};
use std::collections::{BTreeMap, BTreeSet};

/// A package in a set: its manifest and its folder.
#[derive(Debug, Clone)]
pub struct Member {
    pub manifest: Manifest,
    pub folder: Folder,
}

impl Member {
    pub fn slug(&self) -> &str {
        &self.manifest.slug
    }

    /// Whether it's a World: whether it holds a `world` record, as a release's manifest says or a
    /// source folder's `records/world/` has.
    pub fn is_world(&self) -> bool {
        match &self.manifest.holds {
            Some(_) => self.manifest.holds_world(),
            None => Manifest::source_is_world(&self.folder),
        }
    }
}

/// Which of `candidates`, packages of several versions each, to play together, one version of
/// each: for each package, the newest that meets what the others chosen need of it, or else the
/// newest. With `needs`, only what they need and what that needs in turn, so another package's
/// needs can't change the choice. Without, every package, less those needing what no version
/// chosen meets. Where two candidates are the same version of a package, the first counts.
pub fn choose(candidates: Vec<(Manifest, PathBuf)>, needs: Option<&[Dependency]>) -> Vec<PathBuf> {
    let mut versions: BTreeMap<String, Vec<(Manifest, PathBuf)>> = BTreeMap::new();
    for (manifest, path) in candidates {
        let of = versions.entry(manifest.slug.clone()).or_default();
        if !of.iter().any(|(m, _)| m.version == manifest.version) {
            of.push((manifest, path));
        }
    }
    for of in versions.values_mut() {
        of.sort_by_key(|(m, _)| m.version);
    }
    let roots: &[Dependency] = needs.unwrap_or_default();
    let manifest = |chosen: &BTreeMap<String, usize>, slug: &str| -> Option<&Manifest> {
        Some(&versions.get(slug)?[*chosen.get(slug)?].0)
    };
    // What's played: every package, or what `needs` reach through the versions chosen.
    let played = |chosen: &BTreeMap<String, usize>| -> BTreeSet<String> {
        let Some(roots) = needs else {
            return versions.keys().cloned().collect();
        };
        let mut out: BTreeSet<String> = BTreeSet::new();
        let mut todo: Vec<String> = roots.iter().map(|d| d.slug.clone()).collect();
        while let Some(slug) = todo.pop() {
            if versions.contains_key(&slug) && out.insert(slug.clone()) {
                todo.extend(
                    manifest(chosen, &slug)
                        .into_iter()
                        .flat_map(|m| &m.dependencies)
                        .map(|d| d.slug.clone()),
                );
            }
        }
        out
    };
    // Start from the newest of each and choose again till nothing changes. A choice only ever
    // moves to an older version, so it settles.
    let mut chosen: BTreeMap<String, usize> = versions
        .iter()
        .map(|(slug, of)| (slug.clone(), of.len() - 1))
        .collect();
    loop {
        let playing = played(&chosen);
        let mut next = chosen.clone();
        for (slug, of) in &versions {
            let least: Vec<Version> = roots
                .iter()
                .chain(
                    playing
                        .iter()
                        .filter_map(|s| manifest(&chosen, s))
                        .flat_map(|m| &m.dependencies),
                )
                .filter(|d| &d.slug == slug)
                .filter_map(|d| d.version)
                .collect();
            let fits = of
                .iter()
                .rposition(|(m, _)| least.iter().all(|l| m.version.meets(*l)));
            next.insert(slug.clone(), fits.unwrap_or(of.len() - 1).min(chosen[slug]));
        }
        if next == chosen {
            break;
        }
        chosen = next;
    }
    let mut kept = played(&chosen);
    if needs.is_none() {
        // Leave out each package needing what isn't met, then what needs that, and so on.
        loop {
            let met = |d: &Dependency| {
                kept.contains(&d.slug)
                    && manifest(&chosen, &d.slug)
                        .is_some_and(|m| d.version.is_none_or(|least| m.version.meets(least)))
            };
            let unmet: Vec<String> = kept
                .iter()
                .filter(|s| manifest(&chosen, s).is_some_and(|m| !m.dependencies.iter().all(met)))
                .cloned()
                .collect();
            if unmet.is_empty() {
                break;
            }
            for s in unmet {
                kept.remove(&s);
            }
        }
    }
    kept.iter().map(|s| versions[s][chosen[s]].1.clone()).collect()
}

/// Each package in folder `dir`, a folder with a package.json or a release zip, with its manifest,
/// in order of path. None when the folder isn't there. A release whose manifest doesn't read, such
/// as one made in an older format, is left out, since a release never changes; a folder's is
/// refused, to be put right.
fn candidates_in(dir: &Path) -> Result<Vec<(Manifest, PathBuf)>, Error> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.join(MANIFEST).is_file()
                || p.extension().is_some_and(|e| e == "zip") && crate::files::is_package(p)
        })
        .collect();
    found.sort();
    let mut candidates = Vec::new();
    for path in found {
        let manifest = match Manifest::read(&Folder::open(&path)?) {
            Ok(manifest) => manifest,
            Err(_) if path.is_file() => continue,
            Err(e) => return Err(Error::Invalid(path.display().to_string(), e.to_string())),
        };
        candidates.push((manifest, path));
    }
    Ok(candidates)
}

/// Packages played together, in order of slug.
#[derive(Debug, Clone, Default)]
pub struct PackageSet {
    members: Vec<Member>,
}

impl PackageSet {
    /// The packages in folder `dir`: each folder in it with a package.json, and each release zip,
    /// one version of each package where it has several (`choose`). A package needing what no
    /// version here meets is left out. None when the folder isn't there.
    pub fn in_folder(dir: &Path) -> Result<PackageSet, Error> {
        PackageSet::open(&choose(candidates_in(dir)?, None))
    }

    /// The packages package `own`, a folder or release zip, is played among: itself, and from
    /// folders `dirs` what it needs and what that needs in turn, one version of each (`choose`).
    /// No other package in them is.
    pub fn among(own: &Path, dirs: &[PathBuf]) -> Result<PackageSet, Error> {
        let manifest = Manifest::read(&Folder::open(own)?)
            .map_err(|e| Error::Invalid(own.display().to_string(), e.to_string()))?;
        let mut candidates = Vec::new();
        for dir in dirs {
            candidates.extend(
                candidates_in(dir)?
                    .into_iter()
                    .filter(|(m, _)| m.slug != manifest.slug),
            );
        }
        let mut paths = choose(candidates, Some(&manifest.dependencies));
        paths.push(own.to_path_buf());
        PackageSet::open(&paths)
    }

    /// The packages in folders `paths`, checked together.
    pub fn open(paths: &[PathBuf]) -> Result<PackageSet, Error> {
        let mut members = Vec::new();
        for path in paths {
            let folder = Folder::open(path)?;
            let manifest = Manifest::read(&folder)
                .map_err(|e| Error::Invalid(path.display().to_string(), e.to_string()))?;
            members.push(Member { manifest, folder });
        }
        members.sort_by(|a, b| a.slug().cmp(b.slug()));
        let set = PackageSet { members };
        set.check()?;
        Ok(set)
    }

    /// What's wrong with the set as a whole: two packages of one slug, or a dependency missing or
    /// in a version that doesn't meet it. A package pinned by hash is checked by slug alone, since a
    /// source folder has no zip to hash.
    fn check(&self) -> Result<(), Error> {
        let mut problems = Vec::new();
        for pair in self.members.windows(2) {
            if pair[0].slug() == pair[1].slug() {
                problems.push(format!(
                    "{} and {} are both package {}",
                    pair[0].folder.root().display(),
                    pair[1].folder.root().display(),
                    pair[0].slug()
                ));
            }
        }
        for m in &self.members {
            for d in &m.manifest.dependencies {
                match (self.get(&d.slug), d.version) {
                    (None, _) => problems.push(format!("{} needs {}, which isn't here", m.slug(), d.slug)),
                    (Some(there), Some(least)) if !there.manifest.version.meets(least) => {
                        problems.push(format!(
                            "{} needs {} {least} or a later {}, and {} is here",
                            m.slug(),
                            d.slug,
                            least.series(),
                            there.manifest.version
                        ))
                    }
                    _ => {}
                }
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(Error::Invalid("the packages".into(), problems.join("; ")))
        }
    }

    /// Its packages, in order of slug.
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// The package `slug`.
    pub fn get(&self, slug: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.slug() == slug)
    }

    /// The packages `slug` needs, those they need in turn and so on, in order of slug: the ones
    /// it's played among. Another package in the set that it doesn't need isn't one.
    pub fn needed_by(&self, slug: &str) -> Vec<&Member> {
        let mut todo = vec![slug];
        let mut needed: Vec<&str> = Vec::new();
        while let Some(slug) = todo.pop() {
            for d in self.get(slug).into_iter().flat_map(|m| &m.manifest.dependencies) {
                if !needed.contains(&d.slug.as_str()) {
                    needed.push(&d.slug);
                    todo.push(&d.slug);
                }
            }
        }
        self.members
            .iter()
            .filter(|m| m.slug() != slug && needed.contains(&m.slug()))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Which package's thing `id` is, as package `from` names it, and its id there: `<slug>:<id>`
    /// is package `<slug>`'s, which has to be in the set, and a bare id `from`'s own.
    pub fn resolve<'a>(&self, from: &'a str, id: &'a str) -> Result<(&'a str, &'a str), Error> {
        match crate::names::package_of(id) {
            Some(slug) if self.get(slug).is_some() => Ok((slug, crate::names::own_id(id))),
            Some(slug) => Err(Error::Invalid(
                format!("{from}: {id}"),
                format!("there's no package {slug} here"),
            )),
            None => Ok((from, id)),
        }
    }

    /// Every package's assets of kind `kind`, their files unread, by package in order of slug.
    pub fn list(&self, kind: &str) -> Result<Vec<(&Member, Listed)>, Error> {
        let mut out = Vec::new();
        for m in &self.members {
            let listed = assets::list(&m.folder, kind)
                .map_err(|e| Error::Invalid(m.slug().to_string(), e.to_string()))?;
            out.extend(listed.into_iter().map(|l| (m, l)));
        }
        Ok(out)
    }

    /// Package `slug`'s assets of kinds `kinds`, files and all; none for a package not here.
    pub fn assets(&self, slug: &str, kinds: &[&str]) -> Result<Assets, Error> {
        match self.get(slug) {
            Some(m) => Assets::read_kinds(&m.folder, kinds)
                .map_err(|e| Error::Invalid(slug.to_string(), e.to_string())),
            None => Ok(Assets::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Dependency, Version};

    fn package(root: &Path, slug: &str, version: u32, dependencies: Vec<Dependency>) -> PathBuf {
        package_at(root, slug, slug, &format!("{version}.0"), dependencies)
    }

    /// Package `slug` at version `version` in folder `dir` of `root`.
    fn package_at(
        root: &Path,
        dir: &str,
        slug: &str,
        version: &str,
        dependencies: Vec<Dependency>,
    ) -> PathBuf {
        let path = root.join(dir);
        let folder = Folder::create(&path).unwrap();
        let mut manifest = Manifest::new(slug, slug);
        manifest.version = version.parse().unwrap();
        manifest.dependencies = dependencies;
        manifest.write(&folder).unwrap();
        path
    }

    /// A need of package `slug` at version `major`.0.0 or later, up to the next major.
    fn needs(slug: &str, major: u32) -> Dependency {
        Dependency {
            slug: slug.into(),
            version: Some(Version { major, minor: 0 }),
            hash: None,
        }
    }

    #[test]
    fn a_set_reads_its_packages_manifests_in_order_of_slug() {
        let dir = tempfile::tempdir().unwrap();
        package(dir.path(), "stock-music", 1, vec![needs("stock-fonts", 2)]);
        package(dir.path(), "stock-fonts", 2, vec![]);
        std::fs::create_dir(dir.path().join("not-a-package")).unwrap();
        let set = PackageSet::in_folder(dir.path()).unwrap();
        let slugs: Vec<_> = set.members().iter().map(Member::slug).collect();
        assert_eq!(slugs, ["stock-fonts", "stock-music"]);
        assert_eq!(set.get("stock-fonts").unwrap().manifest.version.major, 2);
        assert!(
            PackageSet::in_folder(&dir.path().join("none"))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_folder_s_set_leaves_out_a_release_that_wont_read_but_not_a_source_folder() {
        let dir = tempfile::tempdir().unwrap();
        package(dir.path(), "stock-fonts", 2, vec![]);
        let old = dir.path().join("stock-fonts-0.1.0-00000000.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&old).unwrap());
        zip.start_file("package.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(
            &mut zip,
            br#"{"slug":"stock-fonts","name":"F","version":"0.1.0","format":2}"#,
        )
        .unwrap();
        zip.finish().unwrap();
        let set = PackageSet::in_folder(dir.path()).unwrap();
        assert_eq!(set.get("stock-fonts").unwrap().manifest.version.major, 2);

        std::fs::write(dir.path().join("stock-fonts/package.json"), "{ not json").unwrap();
        assert!(
            PackageSet::in_folder(dir.path()).is_err(),
            "a source folder is put right"
        );
    }

    #[test]
    fn a_folder_s_set_takes_the_newest_version_the_others_need() {
        let dir = tempfile::tempdir().unwrap();
        package_at(dir.path(), "fonts-a", "stock-fonts", "2.0", vec![]);
        package_at(dir.path(), "fonts-b", "stock-fonts", "2.1", vec![]);
        package_at(dir.path(), "fonts-c", "stock-fonts", "3.0", vec![]);
        let version = |set: &PackageSet| set.get("stock-fonts").unwrap().manifest.version.to_string();
        assert_eq!(version(&PackageSet::in_folder(dir.path()).unwrap()), "3.0");
        package(dir.path(), "stock-music", 1, vec![needs("stock-fonts", 2)]);
        assert_eq!(version(&PackageSet::in_folder(dir.path()).unwrap()), "2.1");
        package(dir.path(), "stock-sounds", 1, vec![needs("stock-fonts", 3)]);
        let set = PackageSet::in_folder(dir.path()).unwrap();
        assert_eq!(version(&set), "3.0", "no version meets both, so the newest");
        let slugs: Vec<_> = set.members().iter().map(Member::slug).collect();
        assert_eq!(
            slugs,
            ["stock-fonts", "stock-sounds"],
            "and stock-music is left out"
        );
    }

    #[test]
    fn a_package_is_played_among_only_what_it_needs_from_the_folders() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = dir.path().join("packages");
        package_at(
            &shelf,
            "system",
            "stock-system",
            "2.0",
            vec![needs("stock-items", 1)],
        );
        package_at(&shelf, "items-1", "stock-items", "1.0", vec![]);
        package_at(&shelf, "items-2", "stock-items", "2.0", vec![]);
        package_at(&shelf, "music", "stock-music", "1.0", vec![]);
        package_at(
            &shelf,
            "other",
            "other-world",
            "1.0",
            vec![needs("stock-music", 1)],
        );
        package_at(&shelf, "mine-old", "mine", "0.1", vec![]);
        let own = package_at(dir.path(), "mine", "mine", "1.0", vec![needs("stock-system", 2)]);

        let set = PackageSet::among(&own, &[shelf]).unwrap();
        let slugs: Vec<_> = set.members().iter().map(Member::slug).collect();
        assert_eq!(slugs, ["mine", "stock-items", "stock-system"]);
        assert_eq!(
            set.get("mine").unwrap().folder.root(),
            own.canonicalize().unwrap()
        );
        assert_eq!(
            set.get("stock-items").unwrap().manifest.version.to_string(),
            "1.0",
            "the newest that meets what's needed"
        );
    }

    #[test]
    fn a_choice_for_needs_takes_only_what_they_reach() {
        let dir = tempfile::tempdir().unwrap();
        let paths = vec![
            package_at(
                dir.path(),
                "system-1",
                "stock-system",
                "1.0",
                vec![needs("stock-items", 1)],
            ),
            package_at(
                dir.path(),
                "system-2",
                "stock-system",
                "2.0",
                vec![needs("stock-items", 2)],
            ),
            package_at(dir.path(), "items-1", "stock-items", "1.0", vec![]),
            package_at(dir.path(), "items-2", "stock-items", "2.0", vec![]),
            package_at(
                dir.path(),
                "other",
                "other-world",
                "1.0",
                vec![needs("stock-system", 2)],
            ),
        ];
        let found = paths
            .into_iter()
            .map(|p| (Manifest::read(&Folder::open(&p).unwrap()).unwrap(), p))
            .collect();
        let chosen = choose(found, Some(&[needs("stock-system", 1)]));
        let names: Vec<_> = chosen
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["items-1", "system-1"],
            "the older System's own needs count, another World's don't"
        );
    }

    #[test]
    fn a_package_needs_what_it_and_its_dependencies_depend_on() {
        let dir = tempfile::tempdir().unwrap();
        package(dir.path(), "world", 1, vec![needs("stock-system", 1)]);
        package(dir.path(), "stock-system", 1, vec![needs("stock-items", 1)]);
        package(dir.path(), "stock-items", 1, vec![]);
        package(dir.path(), "other-world", 1, vec![needs("stock-items", 1)]);
        let set = PackageSet::in_folder(dir.path()).unwrap();
        let slugs = |slug| {
            set.needed_by(slug)
                .into_iter()
                .map(Member::slug)
                .collect::<Vec<_>>()
        };
        assert_eq!(slugs("world"), ["stock-items", "stock-system"]);
        assert!(slugs("stock-items").is_empty());
    }

    #[test]
    fn a_set_with_a_missing_or_old_dependency_or_two_of_a_slug_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let music = package(dir.path(), "stock-music", 1, vec![needs("stock-fonts", 3)]);
        let old = package(dir.path(), "stock-fonts", 2, vec![]);
        let err = PackageSet::open(std::slice::from_ref(&music))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("stock-music needs stock-fonts, which isn't here"),
            "{err}"
        );
        let err = PackageSet::open(&[music.clone(), old.clone()])
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("needs stock-fonts 3.0 or a later 3.x, and 2.0 is here"),
            "{err}"
        );
        let new = package_at(dir.path(), "fonts-new", "stock-fonts", "4.0", vec![]);
        let err = PackageSet::open(&[music.clone(), new]).unwrap_err().to_string();
        assert!(
            err.contains("needs stock-fonts 3.0 or a later 3.x, and 4.0 is here"),
            "{err}"
        );
        let other = tempfile::tempdir().unwrap();
        let twin = package(other.path(), "stock-fonts", 4, vec![]);
        let err = PackageSet::open(&[old, twin]).unwrap_err().to_string();
        assert!(err.contains("are both package stock-fonts"), "{err}");
        let broken = dir.path().join("broken");
        std::fs::create_dir(&broken).unwrap();
        std::fs::write(broken.join(MANIFEST), "{}").unwrap();
        assert!(PackageSet::in_folder(dir.path()).is_err());
    }

    #[test]
    fn ids_reach_across_the_set_by_slug() {
        let dir = tempfile::tempdir().unwrap();
        let a = package(dir.path(), "emberwake", 1, vec![]);
        let b = package(dir.path(), "stock-music", 1, vec![]);
        let set = PackageSet::open(&[a, b]).unwrap();
        assert_eq!(set.resolve("emberwake", "glade").unwrap(), ("emberwake", "glade"));
        assert_eq!(
            set.resolve("emberwake", "stock-music:glade").unwrap(),
            ("stock-music", "glade")
        );
        let err = set.resolve("emberwake", "lost:glade").unwrap_err().to_string();
        assert!(err.contains("there's no package lost here"), "{err}");
    }

    #[test]
    fn a_set_lists_a_kind_of_asset_and_reads_only_the_kinds_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let a = package(dir.path(), "alpha", 1, vec![]);
        let b = package(dir.path(), "beta", 1, vec![]);
        let put = |p: &Path, path: &str, bytes: &[u8]| {
            let at = p.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, bytes).unwrap();
        };
        put(
            &a,
            "assets/sounds/whoosh-1.json",
            br#"{"sound": "whoosh", "file": "whoosh-1.ogg"}"#,
        );
        put(&a, "assets/sounds/whoosh-1.ogg", b"ogg");
        put(&b, "assets/sounds/deep/thud.json", br#"{"file": "thud.ogg"}"#);
        put(&b, "assets/sounds/deep/thud.ogg", b"thud");
        put(&b, "assets/fonts/big.json", br#"{"file": "big.sf2"}"#);
        put(&b, "assets/fonts/big.sf2", b"font");
        let set = PackageSet::open(&[a, b]).unwrap();
        let sounds: Vec<_> = set
            .list("sounds")
            .unwrap()
            .into_iter()
            .map(|(m, l)| (m.slug().to_string(), l.id, l.path))
            .collect();
        assert_eq!(
            sounds,
            [
                (
                    "alpha".into(),
                    "whoosh-1".into(),
                    "assets/sounds/whoosh-1.ogg".into()
                ),
                (
                    "beta".into(),
                    "deep/thud".into(),
                    "assets/sounds/deep/thud.ogg".into()
                ),
            ]
        );
        let (m, l) = &set.list("sounds").unwrap()[1];
        assert_eq!(m.folder.read(&l.path).unwrap().unwrap(), b"thud");
        let top = super::assets::list_top(&set.get("beta").unwrap().folder, "sounds").unwrap();
        assert!(top.is_empty(), "deep/thud is in a folder");
        let fonts = super::assets::list_top(&set.get("beta").unwrap().folder, "fonts").unwrap();
        assert_eq!(fonts[0].id, "big");
        let beta = set.assets("beta", &["sounds"]).unwrap();
        assert_eq!(beta.len(), 1, "fonts not read");
        assert!(set.assets("gamma", &["sounds"]).unwrap().is_empty());
        put(&dir.path().join("beta"), "assets/sounds/stray.ogg", b"?");
        assert!(set.list("sounds").is_err(), "a file no metadata names");
    }
}
