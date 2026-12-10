use std::path::Path;
use std::sync::Arc;

#[test]
fn the_packages_object_definitions_are_read_once_and_kept() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let first = crate::packages::catalogue(&dir);
    assert_eq!(first.recipes.len(), 41);
    assert!(first.recipes.contains_key("built:bfarm001"));
    assert!(Arc::ptr_eq(&first, &crate::packages::catalogue(&dir)), "kept");
    let none = crate::packages::catalogue(&dir.join("nowhere"));
    assert!(none.recipes.is_empty());
}

#[test]
fn a_worlds_own_objects_are_laid_over_the_packages() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let world = tempfile::tempdir().unwrap();
    std::fs::write(world.path().join("world.json"), "{}").unwrap();
    std::fs::create_dir(world.path().join("objects")).unwrap();
    let recipe = dir.join("stock-sample/assets/objects/bfarm001.object.json");
    std::fs::copy(&recipe, world.path().join("objects/mine0001.json")).unwrap();
    let files = wanderdelve_world::files::Files::open(world.path()).unwrap();
    assert!(Arc::ptr_eq(
        &crate::packages::catalogue_with(&dir, None),
        &crate::packages::catalogue(&dir)
    ));
    let both = crate::packages::catalogue_with(&dir, Some(&files));
    assert_eq!(both.recipes.len(), 42);
    assert!(both.recipes.contains_key("built:mine0001"));
    std::fs::write(world.path().join("objects/broken01.json"), "{").unwrap();
    let files = wanderdelve_world::files::Files::open(world.path()).unwrap();
    assert_eq!(
        crate::packages::catalogue_with(&dir, Some(&files)).recipes.len(),
        41,
        "the packages' alone"
    );
}
