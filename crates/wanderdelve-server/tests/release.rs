//! Releasing a package from its repo into the repo's registry.

use std::path::{Path, PathBuf};
use std::process::Command;

use wanderdelve_game::registry::Registry;
use wanderdelve_server::release::{Releasing, by_hand, release};

const ADDRESS: &str = "https://example.com/{tag}/{file}";

/// The packages folder in `dir`, with what the fixture builds on.
fn packages(dir: &Path) -> PathBuf {
    let packages = dir.join("packages");
    let test_set = wanderdelve_source::testing::folder();
    for source in [
        wanderdelve_source::testing::stock_folder().join("stock-gameplay"),
        test_set.join("stock-audio"),
        test_set.join("stock-objects"),
    ] {
        wanderdelve_source::release::build(&source)
            .unwrap()
            .write_to(&packages)
            .unwrap();
    }
    packages
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy(&from, &to);
        } else {
            std::fs::copy(&from, &to).unwrap();
        }
    }
}

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(repo).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A git repo in `dir` with the package source fixture, a World, in `worlds/fixture`.
fn repo(dir: &Path) -> (PathBuf, PathBuf) {
    let repo = dir.join("repo");
    let package = repo.join("worlds/fixture");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    copy(&fixture, &package);
    git(dir, &["init", "-q", "repo"]);
    for setting in [["user.name", "Tester"], ["user.email", "tester@example.com"]] {
        git(&repo, &["config", setting[0], setting[1]]);
    }
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "The fixture"]);
    (repo, package)
}

#[test]
fn a_release_is_built_listed_in_the_registry_and_committed_once() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, package) = repo(dir.path());
    let (out, packages) = (dir.path().join("out"), packages(dir.path()));
    let how = |address| Releasing {
        package: &package,
        repo: None,
        out: &out,
        packages: &packages,
        address,
    };
    let unaddressed = release(&how(None), &by_hand).err().unwrap();
    assert!(unaddressed.contains("--address"), "{unaddressed}");

    let published = std::cell::RefCell::new(Vec::new());
    let publish = |_: &Path, _: &Path, tag: &str, zip: &Path| {
        published.borrow_mut().push((tag.to_string(), zip.to_path_buf()));
        Ok(())
    };
    let done = release(&how(Some(ADDRESS)), &publish).unwrap();
    assert_eq!(done.tag, "worlds/fixture-0.1");
    assert!(done.zip.starts_with(&out) && done.zip.is_file());
    assert_eq!(*published.borrow(), [(done.tag.clone(), done.zip.clone())]);
    let file = done.zip.file_name().unwrap().to_str().unwrap();
    assert_eq!(done.url, format!("https://example.com/worlds/fixture-0.1/{file}"));

    let registry = Registry::read(&std::fs::read(repo.join("registry.json")).unwrap()).unwrap();
    assert_eq!(registry.address, ADDRESS);
    let listed = &registry.packages[0];
    assert_eq!(
        (&listed.url, &listed.hash, listed.size),
        (&done.url, &done.hash, done.size)
    );
    assert_eq!(
        git(&repo, &["log", "-1", "--format=%s"]).trim(),
        "Release worlds/fixture-0.1"
    );
    assert_eq!(git(&repo, &["status", "--porcelain"]), "");

    let again = release(&how(None), &by_hand).err().unwrap();
    assert!(again.contains("released already"), "{again}");
}

#[test]
fn a_release_that_cant_be_published_isnt_listed() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, package) = repo(dir.path());
    let (out, packages) = (dir.path().join("out"), packages(dir.path()));
    let how = Releasing {
        package: &package,
        repo: Some(&repo),
        out: &out,
        packages: &packages,
        address: Some(ADDRESS),
    };
    let failing = |_: &Path, _: &Path, _: &str, _: &Path| Err("the host's down".to_string());
    assert_eq!(release(&how, &failing).err().unwrap(), "the host's down");
    assert!(!repo.join("registry.json").exists());
}

#[test]
fn a_package_out_of_its_type_folder_isnt_released() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, package) = repo(dir.path());
    let moved = repo.join("lands/fixture");
    std::fs::create_dir_all(repo.join("lands")).unwrap();
    std::fs::rename(&package, &moved).unwrap();
    let (out, packages) = (dir.path().join("out"), packages(dir.path()));
    let how = Releasing {
        package: &moved,
        repo: None,
        out: &out,
        packages: &packages,
        address: Some(ADDRESS),
    };
    let refused = release(&how, &by_hand).err().unwrap();
    assert!(refused.contains("kept in worlds"), "{refused}");
}
