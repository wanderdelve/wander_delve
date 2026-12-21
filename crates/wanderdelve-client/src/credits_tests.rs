use std::path::{Path, PathBuf};

use egui_kittest::kittest::Queryable;

use crate::App;
use crate::screens::credits::PackageCredits;
use crate::screens::start::Start;
use crate::testing::{self, click};

/// Writes package `slug`'s source under `dir`, with `notices` its notice files and their text.
fn source(dir: &Path, slug: &str, notices: &[(&str, &str)]) -> PathBuf {
    use wanderdelve_source::{Manifest, Package};
    let src = dir.join("src").join(slug);
    Package::new(Manifest::new(slug, "Old Songs"))
        .write(&src)
        .unwrap();
    for (file, text) in notices {
        std::fs::write(src.join(file), text).unwrap();
    }
    src
}

const THANKS: &str = "# Attributions\n\n## Tunes\n\nWhistled by Ada.\n";
const TERMS: &str = "# License\n\nSing them anywhere.\n";

#[test]
fn credits_open_from_start_with_the_games_own_then_each_installed_package() {
    let (_dir, shared) = testing::fresh();
    let src = source(
        shared.folders.root(),
        "songs",
        &[("attributions.md", THANKS), ("license.md", TERMS)],
    );
    let release = wanderdelve_source::release::build(&src).unwrap();
    release.write_to(&shared.folders.packages()).unwrap();
    let mut harness = testing::harness(App::new(Start::default(), shared));
    click(&mut harness, "Credits");
    assert_eq!(harness.state().titles(), ["WanderDelve", "Credits"]);
    assert!(
        harness.query_by_label("Effect textures").is_some(),
        "the game's own credits"
    );
    assert!(
        harness.query_by_label("Attributions").is_none(),
        "its title is the screen's"
    );

    click(&mut harness, "Old Songs 0.1");
    assert_eq!(
        harness.state().titles(),
        ["WanderDelve", "Credits", "Old Songs 0.1"]
    );
    assert!(harness.query_by_label("Tunes").is_some());
    assert!(harness.query_by_label_contains("Whistled by Ada.").is_some());
    assert!(
        harness.query_by_label_contains("Sing them anywhere.").is_none(),
        "the license is folded away under its credits"
    );
    click(&mut harness, "LICENSE");
    assert!(harness.query_by_label_contains("Sing them anywhere.").is_some());
}

#[test]
fn a_package_without_notices_says_so() {
    let (_dir, shared) = testing::fresh();
    let src = source(shared.folders.root(), "bare", &[]);
    let mut harness = testing::harness(App::new(PackageCredits::new(&src), shared));
    testing::settle(&mut harness);
    assert!(harness.query_by_label("It credits no one else.").is_some());
    assert!(
        harness
            .query_by_label("It doesn't say what terms it's under.")
            .is_some()
    );
}

#[test]
fn a_package_that_doesnt_read_says_why() {
    let (dir, shared) = testing::fresh();
    let mut harness = testing::harness(App::new(PackageCredits::new(&dir.path().join("gone")), shared));
    testing::settle(&mut harness);
    assert!(harness.query_by_label_contains("It doesn't read").is_some());
}
