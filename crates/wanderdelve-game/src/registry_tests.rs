use std::path::Path;

use super::*;

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const GITHUB: &str = "https://github.com/owner/repo/releases/download/{tag}/{file}";

fn manifest(slug: &str, version: &str, world: bool) -> Manifest {
    let records: &[&str] = if world { &["world"] } else { &[] };
    serde_json::from_value(serde_json::json!({
        "slug": slug, "name": slug, "version": version, "format": wanderdelve_source::FORMAT,
        "dependencies": [{"slug": "stock-gameplay", "version": "1.6"}],
        "holds": {"records": records, "lands": [], "assets": []},
    }))
    .unwrap()
}

#[test]
fn a_package_is_kept_in_a_type_and_name_folder_named_for_it() {
    let repo = Path::new("/r");
    let world = manifest("fragment", "0.17", true);
    let place = Place::of(repo, &repo.join("worlds/fragment"), &world).unwrap();
    assert_eq!(place.tag(world.version), "worlds/fragment-0.17");
    let castle = manifest("wizards-castle", "0.2", false);
    let at = |path: &str, m: &Manifest| Place::of(repo, &repo.join(path), m).unwrap_err();
    assert!(at("dungeons/castle", &castle).contains("named for it"));
    assert!(at("castles/wizards-castle", &castle).contains("isn't a kind"));
    assert!(at("wizards-castle", &castle).contains("TYPE/NAME"));
    assert!(at("a/dungeons/wizards-castle", &castle).contains("TYPE/NAME"));
    assert!(at("worlds/wizards-castle", &castle).contains("holds no World"));
    assert!(at("lands/fragment", &world).contains("kept in worlds"));
    let outside = Place::of(repo, Path::new("/elsewhere/worlds/fragment"), &world).unwrap_err();
    assert!(outside.contains("isn't in the repo"));
}

#[test]
fn a_release_is_listed_once_at_its_address_and_reads_as_an_index() {
    let mut registry = Registry {
        address: GITHUB.into(),
        ..Registry::default()
    };
    let place = Place {
        kind: "worlds".into(),
        name: "fragment".into(),
    };
    let listed = registry
        .list(&place, manifest("fragment", "0.17", true), HASH, 700)
        .unwrap();
    assert_eq!(
        listed.url,
        "https://github.com/owner/repo/releases/download/worlds/fragment-0.17/fragment-0.17-01234567.zip"
    );
    let again = registry.list(&place, manifest("fragment", "0.17", true), HASH, 700);
    assert!(again.unwrap_err().contains("released already"));
    registry
        .list(&place, manifest("fragment", "0.18", true), HASH, 800)
        .unwrap();

    let text = registry.text();
    assert_eq!(Registry::read(text.as_bytes()).unwrap(), registry);
    let index = crate::index::Index::read(text.as_bytes()).unwrap();
    assert_eq!(index.worlds()[0].manifest.version.to_string(), "0.18");
    assert_eq!(index.packages[0].manifest.dependencies[0].slug, "stock-gameplay");
}

#[test]
fn an_address_with_no_file_in_it_is_refused() {
    let mut registry = Registry {
        address: "https://example.com/releases/".into(),
        ..Registry::default()
    };
    let place = Place {
        kind: "kits".into(),
        name: "stock-objects".into(),
    };
    let refused = registry.list(&place, manifest("stock-objects", "1.8", false), HASH, 1);
    assert!(refused.unwrap_err().contains("{file}"));
}
