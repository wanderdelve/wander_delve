//! Which releases a Game pins for what its World needs, whatever order the needs are listed in:
//! every need of a package is gathered, its World's and the other packages', and one release is
//! picked that meets them all. A need that gives a hash is that release exactly, whoever gives it,
//! since a package may count on just what another release holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use wanderdelve_source::manifest::{Dependency, Manifest, Version};
use wanderdelve_source::release::hash_of;

use crate::installed::{Installed, Packages};
use crate::{Error, Pin, Result};

/// What package `who` needs of another, and whether it's the package being pinned for.
#[derive(Clone)]
struct Need {
    who: String,
    own: bool,
    of: Dependency,
}

impl Need {
    fn met_by(&self, version: Version) -> bool {
        self.of.version.is_none_or(|least| version.meets(least))
    }
}

/// The release picked for a package, and where it is in the list of those installed, if it is.
#[derive(Clone, PartialEq)]
struct Picked {
    version: Version,
    hash: String,
    installed: Option<usize>,
}

/// The installed releases, oldest first, with their hashes, worked out as they're asked for.
struct Releases {
    list: Vec<Installed>,
    hashes: BTreeMap<PathBuf, String>,
}

impl Releases {
    fn picked(&mut self, i: usize) -> Result<Picked> {
        let release = &self.list[i];
        let hash = match self.hashes.get(&release.path) {
            Some(hash) => hash.clone(),
            None => {
                let hash = hash_of(&release.path)?;
                self.hashes.insert(release.path.clone(), hash.clone());
                hash
            }
        };
        Ok(Picked {
            version: release.manifest.version,
            hash,
            installed: Some(i),
        })
    }

    /// The newest release of package `slug` whose version `fits`, and of hash `hash` if one's given.
    fn newest(
        &mut self,
        slug: &str,
        hash: Option<&str>,
        fits: impl Fn(Version) -> bool,
    ) -> Result<Option<Picked>> {
        for i in (0..self.list.len()).rev() {
            let m = &self.list[i].manifest;
            if m.slug != slug || !fits(m.version) {
                continue;
            }
            let found = self.picked(i)?;
            if hash.is_none_or(|h| h == found.hash) {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The release a need names by its hash: as it's installed, or by the version it gives.
    fn by_hash(&mut self, of: &Dependency) -> Result<Option<Picked>> {
        let Some(hash) = &of.hash else { return Ok(None) };
        let found = self.newest(&of.slug, Some(hash), |_| true)?;
        Ok(found.or_else(|| {
            of.version.map(|version| Picked {
                version,
                hash: hash.clone(),
                installed: None,
            })
        }))
    }

    /// The release of package `slug` to pin for `needs`, all there are of it, the package being
    /// pinned for's first. The first that gives a hash is met by that release and no other; any
    /// need it doesn't meet is told after. Otherwise it's the newest meeting every need, or where
    /// none does, one that meets the first. None when a need isn't met by anything installed.
    fn pick(&mut self, slug: &str, needs: &[Need]) -> Result<Option<Picked>> {
        let fits = |v: Version| needs.iter().all(|n| n.met_by(v));
        if let Some(n) = needs.iter().find(|n| n.of.hash.is_some()) {
            return self.by_hash(&n.of);
        }
        if let Some(found) = self.newest(slug, None, fits)? {
            return Ok(Some(found));
        }
        for n in needs {
            if self.newest(slug, None, |v| n.met_by(v))?.is_none() {
                return Ok(None);
            }
        }
        self.newest(slug, None, |v| needs[0].met_by(v))
    }
}

/// What `m` needs.
fn needs_of(m: &Manifest, own: bool) -> impl Iterator<Item = Need> {
    let who = format!("{} {}", m.slug, m.version);
    m.dependencies.iter().map(move |of| Need {
        who: who.clone(),
        own,
        of: of.clone(),
    })
}

/// Pins in `pins` what `of` needs, and what that needs in turn, one release of each package
/// (`Releases::pick`). What's pinned already stays. One pinned by its hash and version that isn't
/// installed is pinned as it is, missing till it's supplied, and what it needs is pinned then.
/// Gives a line for each package that needs another in a version its pin doesn't meet.
pub(crate) fn pin_needs(pins: &mut Vec<Pin>, of: &Manifest, installed: &Packages) -> Result<Vec<String>> {
    let mut releases = Releases {
        list: installed.list(),
        hashes: BTreeMap::new(),
    };
    let pinned: BTreeMap<String, (Version, String)> = pins
        .iter()
        .map(|p| (p.slug.clone(), (p.version, p.hash.clone())))
        .collect();
    let mut chosen: BTreeMap<String, Option<Picked>> = BTreeMap::new();
    // Each round picks again for every need of the releases the last one picked, till it picks the
    // same. Releases needing each other by turns might never settle, so there's an end to it, and
    // what still doesn't fit is told.
    let mut needs = gather(of, &chosen, &pinned, &releases);
    for _ in 0..releases.list.len() + 2 {
        let mut next = BTreeMap::new();
        for (slug, needs) in needs.iter().filter(|(slug, _)| !pinned.contains_key(*slug)) {
            next.insert(slug.clone(), releases.pick(slug, needs)?);
        }
        if next == chosen {
            break;
        }
        chosen = next;
        needs = gather(of, &chosen, &pinned, &releases);
    }
    let mut unfit = Vec::new();
    for (slug, needs) in &needs {
        let there = pinned
            .get(slug)
            .cloned()
            .or_else(|| chosen.get(slug)?.as_ref().map(|p| (p.version, p.hash.clone())));
        let Some((there, there_hash)) = there else {
            return Err(Error::Missing(
                slug.clone(),
                installed.dir().display().to_string(),
            ));
        };
        for n in needs {
            if let Some(least) = n.of.version.filter(|least| !there.meets(*least)) {
                unfit.push(format!(
                    "{} needs {slug} {least} or a later {}, and the others need {there}",
                    n.who,
                    least.series(),
                ));
            }
            if let Some(hash) = n.of.hash.as_ref().filter(|h| **h != there_hash) {
                unfit.push(format!(
                    "{} needs the {slug} release {}, and the others need {there} ({})",
                    n.who,
                    short(hash),
                    short(&there_hash),
                ));
            }
        }
    }
    for (slug, picked) in chosen {
        if let Some(Picked { version, hash, .. }) = picked {
            pins.push(Pin { slug, version, hash });
        }
    }
    pins.sort_by(|a, b| a.slug.cmp(&b.slug));
    Ok(unfit)
}

/// The start of hash `hash`, enough to tell releases apart.
fn short(hash: &str) -> &str {
    hash.get(..8).unwrap_or(hash)
}

/// Every need of `of` and of the releases `chosen` for what it needs, by the package needed: `of`'s
/// own first, then by who needs it, so the order they're listed in doesn't count.
fn gather(
    of: &Manifest,
    chosen: &BTreeMap<String, Option<Picked>>,
    pinned: &BTreeMap<String, (Version, String)>,
    releases: &Releases,
) -> BTreeMap<String, Vec<Need>> {
    let mut out: BTreeMap<String, Vec<Need>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut todo: Vec<Need> = needs_of(of, true).collect();
    while let Some(need) = todo.pop() {
        let slug = need.of.slug.clone();
        out.entry(slug.clone()).or_default().push(need);
        if pinned.contains_key(&slug) || !seen.insert(slug.clone()) {
            continue;
        }
        if let Some(Some(Picked {
            installed: Some(i), ..
        })) = chosen.get(&slug)
        {
            todo.extend(needs_of(&releases.list[*i].manifest, false));
        }
    }
    for needs in out.values_mut() {
        needs.sort_by(|a, b| (!a.own, &a.who).cmp(&(!b.own, &b.who)));
    }
    out
}
