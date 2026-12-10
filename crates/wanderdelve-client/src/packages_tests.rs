use std::path::Path;
use std::sync::Arc;

#[test]
fn the_packages_object_definitions_are_read_once_and_kept() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let first = crate::packages::catalogue(&dir);
    assert_eq!(first.recipes.len(), 40);
    assert!(first.recipes.contains_key("built:bfarm001"));
    assert!(Arc::ptr_eq(&first, &crate::packages::catalogue(&dir)), "kept");
    let none = crate::packages::catalogue(&dir.join("nowhere"));
    assert!(none.recipes.is_empty());
}
