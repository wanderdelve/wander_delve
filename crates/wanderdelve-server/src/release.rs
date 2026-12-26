//! Releasing a package from its repo: compacted, published, and listed in the repo's registry
//! (`wanderdelve_game::registry`), which is committed.

use std::path::{Path, PathBuf};
use std::process::Command;

use wanderdelve_game::registry::{Place, REGISTRY, Registry};

/// What to release, and how.
pub struct Releasing<'a> {
    /// The package's source folder, a `TYPE/NAME` folder in its repo.
    pub package: &'a Path,
    /// The repo, or None for the nearest folder over the package holding a registry or `.git`.
    pub repo: Option<&'a Path>,
    /// Where its zip's kept here too, as `compact` keeps it.
    pub out: &'a Path,
    /// The installed packages it's checked among.
    pub packages: &'a Path,
    /// Where the repo's releases are served, for a registry that isn't there yet or is moving.
    pub address: Option<&'a str>,
}

/// What a release came to.
pub struct Released {
    pub tag: String,
    pub zip: PathBuf,
    pub url: String,
    pub hash: String,
    pub size: u64,
}

/// How a release's zip is put where its address says: given the repo, the package's folder, its
/// tag and its zip. Nothing's listed if it fails.
pub type Publish<'a> = &'a dyn Fn(&Path, &Path, &str, &Path) -> Result<(), String>;

/// Releases the package in `how.package`: checks and builds it as `compact` does, refusing on any
/// problem, puts it where its address says with `publish`, then lists it in the repo's registry
/// and commits that, if the repo's in git.
pub fn release(how: &Releasing, publish: Publish) -> Result<Released, String> {
    let shown = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let package = how.package.canonicalize().map_err(|e| shown(how.package, e))?;
    let repo = match how.repo {
        Some(repo) => repo.canonicalize().map_err(|e| shown(repo, e))?,
        None => repo_of(&package)?,
    };
    let compacted = crate::compact::compact(&package, how.packages);
    if !compacted.problems.is_empty() {
        return Err(compacted.problems.join("\n"));
    }
    let release = compacted.release.ok_or("no release was built")?;
    let place = Place::of(&repo, &package, &release.manifest)?;
    let kept = repo.join(REGISTRY);
    let mut registry = match std::fs::read(&kept) {
        Ok(bytes) => Registry::read(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Registry::default(),
        Err(e) => return Err(shown(&kept, e)),
    };
    if let Some(address) = how.address {
        registry.address = address.into();
    }
    if registry.address.is_empty() {
        return Err(format!("{} has no registry yet: give --address", repo.display()));
    }
    let tag = place.tag(release.manifest.version);
    let size = release.bytes.len() as u64;
    // Listed before it's published, so a release that can't be listed isn't published.
    let url = registry
        .list(&place, release.manifest.clone(), &release.hash, size)?
        .url
        .clone();
    let zip = release.write_to(how.out).map_err(|e| e.to_string())?;
    publish(&repo, &package, &tag, &zip)?;
    std::fs::write(&kept, registry.text()).map_err(|e| shown(&kept, e))?;
    if repo.join(".git").exists() {
        git(&repo, &["add", REGISTRY])?;
        git(
            &repo,
            &["commit", "-q", "-m", &format!("Release {tag}"), "--", REGISTRY],
        )?;
    }
    Ok(Released {
        tag,
        zip,
        url,
        hash: release.hash,
        size,
    })
}

/// Publishes nowhere: for a release served from wherever its address says, put there by hand.
pub fn by_hand(_: &Path, _: &Path, _: &str, _: &Path) -> Result<(), String> {
    Ok(())
}

/// Publishes a release on GitHub with `gh`: a release tagged `tag` at the repo's commit, with the
/// zip attached. Refused if the package has changes not committed, since the tag marks the source
/// it was built from; that commit has to be pushed.
pub fn on_github(repo: &Path, package: &Path, tag: &str, zip: &Path) -> Result<(), String> {
    let folder = package.to_str().ok_or("the package's folder isn't UTF-8")?;
    let changes = git(repo, &["status", "--porcelain", "--", folder])?;
    if !changes.trim().is_empty() {
        return Err(format!(
            "{folder} has changes not committed: commit and push them first"
        ));
    }
    let commit = git(repo, &["rev-parse", "HEAD"])?;
    let zip = zip.to_str().ok_or("the zip's path isn't UTF-8")?;
    run(
        repo,
        "gh",
        &[
            "release",
            "create",
            tag,
            zip,
            "--target",
            commit.trim(),
            "--title",
            tag,
            "--notes",
            "",
        ],
    )
    .map(|_| ())
}

/// The repo the package at `package` is in: the nearest folder over it with a registry or `.git`.
fn repo_of(package: &Path) -> Result<PathBuf, String> {
    package
        .ancestors()
        .skip(1)
        .find(|dir| dir.join(REGISTRY).is_file() || dir.join(".git").exists())
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("{} isn't in a repo: give --repo", package.display()))
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    run(repo, "git", args)
}

/// Runs `program` in `dir`, giving back what it printed, or what went wrong.
fn run(dir: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{program} {}: {}", args.join(" "), said.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
