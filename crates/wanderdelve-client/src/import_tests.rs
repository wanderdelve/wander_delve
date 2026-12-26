use std::path::{Path, PathBuf};
use std::sync::Arc;
use wanderdelve_game::sources::Sources;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::import::{Offer, import, take_up};
use crate::screens::get_worlds::GetWorlds;
use crate::testing::{self, click, fresh, wait_until_shows};
use crate::{App, Shared, manage};

/// A release zip of the World or package `slug`, at `version`, that needs `needs`, in a folder
/// under `dir`.
fn zip(dir: &Path, slug: &str, version: &str, world: bool, needs: &[&str]) -> PathBuf {
    built(dir, slug, version, world, needs, "Small world")
}

fn built(dir: &Path, slug: &str, version: &str, world: bool, needs: &[&str], called: &str) -> PathBuf {
    use wanderdelve_source::{Dependency, Manifest, Package};
    let mut manifest = Manifest::new(slug, slug);
    manifest.version = version.parse().unwrap();
    manifest.dependencies = needs
        .iter()
        .map(|slug| Dependency {
            slug: (*slug).into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        })
        .collect();
    let mut package = Package::new(manifest);
    if world {
        let serde_json::Value::Object(settings) = serde_json::json!({ "name": called }) else {
            unreachable!()
        };
        package.records.insert("world", "settings", settings).unwrap();
    }
    let src = dir.join("src").join(format!("{slug}-{version}-{called}"));
    package.write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    let path = dir.join(format!("{slug} {version} {called}.zip"));
    std::fs::write(&path, &release.bytes).unwrap();
    path
}

#[test]
fn a_new_world_is_offered_as_a_game_once_what_it_needs_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    let world = zip(dir.path(), "ember", "0.1", true, &["rocks", "trees"]);
    let rocks = zip(dir.path(), "rocks", "0.1", false, &["moss"]);
    let first = import(&root, &[world.clone(), rocks]);
    assert_eq!(first.installed, ["ember 0.1", "rocks 0.1"]);
    assert!(first.offers.is_empty());
    assert_eq!(
        first.problems,
        ["ember can't be played yet. Import what it needs too: moss 0.1, trees 0.1."]
    );
    let moss = zip(dir.path(), "moss", "0.1", false, &[]);
    let trees = zip(dir.path(), "trees", "0.3", false, &[]);
    let then = import(&root, &[trees, moss, world]);
    assert!(then.problems.is_empty(), "{:?}", then.problems);
    let [offer @ Offer::Make { .. }] = then.offers.as_slice() else {
        panic!("{:?}", then.offers);
    };
    assert!(
        manage::games(&root).is_empty(),
        "nothing's made till it's asked for"
    );
    assert_eq!(take_up(&root, offer).unwrap(), "ember is ready to play.");
    assert_eq!(manage::games(&root).len(), 1);
}

#[test]
fn a_game_is_offered_an_upgrade_to_what_moves_it_on() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    let old = import(&root, &[zip(dir.path(), "ember", "0.1", true, &[])]);
    take_up(&root, &old.offers[0]).unwrap();

    let unrelated = import(&root, &[zip(dir.path(), "rocks", "0.1", false, &[])]);
    assert!(unrelated.offers.is_empty() && unrelated.problems.is_empty());

    let rebuilt = built(dir.path(), "ember", "0.1", true, &[], "Another world");
    let same = import(&root, &[rebuilt]);
    assert!(same.offers.is_empty());
    assert!(
        same.problems[0].contains("another build of ember 0.1"),
        "{same:?}"
    );

    let lacking = import(&root, &[zip(dir.path(), "ember", "0.2", true, &["moss"])]);
    assert!(lacking.offers.is_empty());
    assert!(
        lacking.problems[0].ends_with("needs too: moss 0.1."),
        "{lacking:?}"
    );

    let newer = import(&root, &[zip(dir.path(), "ember", "0.3", true, &[])]);
    let [offer @ Offer::Upgrade { moved, .. }] = newer.offers.as_slice() else {
        panic!("{newer:?}");
    };
    assert_eq!(moved, &["ember 0.1 to 0.3"]);
    assert_eq!(take_up(&root, offer).unwrap(), "ember is upgraded.");
    let games = manage::games(&root);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].world().unwrap().version.to_string(), "0.3");
}

#[test]
fn what_isnt_a_package_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    let photo = dir.path().join("photo.zip");
    std::fs::write(&photo, "a photo").unwrap();
    let imported = import(&root, &[photo]);
    assert!(imported.installed.is_empty());
    assert!(
        imported.problems[0].starts_with("photo.zip isn't a package this app takes"),
        "{imported:?}"
    );

    let made = import(&root, &[zip(dir.path(), "ember", "0.1", true, &[])]);
    take_up(&root, &made.offers[0]).unwrap();
    let export = dir.path().join("mine.zip");
    let folder = manage::games(&root)[0].folder.clone();
    wanderdelve_server::export::write(&folder, &manage::packages_dir(&root), &export).unwrap();
    let imported = import(&root, &[export]);
    assert_eq!(
        imported.problems,
        ["mine.zip is an exported Game, not a package. Open it in Manage."]
    );
}

/// A phone's picker, which gives what it's set to.
struct Picked(Result<Vec<PathBuf>, String>);

impl crate::pick::Files for Picked {
    fn pick(&self, many: bool) -> Result<Vec<PathBuf>, String> {
        assert!(many);
        self.0.clone()
    }

    fn give(&self, _: &Path) -> Result<(), String> {
        unreachable!("importing gives nothing away")
    }
}

fn get_worlds(mut shared: Shared, picked: Result<Vec<PathBuf>, String>) -> Harness<'static, App> {
    shared.published = Sources::at("http://127.0.0.1:1/index.json", &["ember"]);
    shared.files = Some(Arc::new(Picked(picked)));
    testing::on_a_phone(Harness::builder(), GetWorlds::default(), shared)
}

#[test]
fn a_picked_world_is_made_a_game_and_played() {
    let dir = tempfile::tempdir().unwrap();
    let (_data, shared) = fresh();
    let world = zip(dir.path(), "ember", "0.1", true, &[]);
    let mut harness = get_worlds(shared, Ok(vec![world]));
    click(&mut harness, "Import packages…");
    wait_until_shows(&mut harness, "Installed ember 0.1.");
    click(&mut harness, "Make a Game of ember");
    wait_until_shows(&mut harness, "ember is ready to play.");
    click(&mut harness, "Play");
    testing::wait_for(&mut harness, "ember");
    assert_eq!(harness.state().titles(), ["Get a World", "Play"]);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screen over"]
fn picture_of_importing() {
    let dir = tempfile::tempdir().unwrap();
    let (_data, mut shared) = fresh();
    let ember = zip(dir.path(), "ember", "0.1", true, &[]);
    let ash = zip(dir.path(), "ash", "0.1", true, &["moss"]);
    shared.published = Sources::at("http://127.0.0.1:1/index.json", &["ember"]);
    shared.files = Some(Arc::new(Picked(Ok(vec![ember, ash]))));
    let mut harness = testing::on_a_phone(Harness::builder().wgpu(), GetWorlds::default(), shared);
    click(&mut harness, "Import packages…");
    wait_until_shows(&mut harness, "Make a Game of ember");
    wait_until_shows(&mut harness, "Try again");
    let image = harness.render().expect("the GPU draws the screen");
    image
        .save(testing::pictures_dir().join("phone-import.png"))
        .unwrap();
}

#[test]
fn a_picker_that_fails_says_why_and_one_closed_says_nothing() {
    let (_data, shared) = fresh();
    let mut harness = get_worlds(shared, Err("there's no app to pick with".into()));
    click(&mut harness, "Import packages…");
    wait_until_shows(&mut harness, "there's no app to pick with");
    let (_data, shared) = fresh();
    let mut harness = get_worlds(shared, Ok(Vec::new()));
    click(&mut harness, "Import packages…");
    testing::wait_for_enabled(&mut harness, "Import packages…");
    assert!(harness.query_by_label_contains("Installed").is_none());
}
