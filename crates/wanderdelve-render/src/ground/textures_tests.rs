use std::path::Path;

use super::textures::{GroundTextures, LEVELS, PX};
use crate::looks::LOOKS;

/// A package `slug` in `dir` with ground textures `textures`, each its id, metadata and a picture
/// `side` pixels across.
fn package(dir: &Path, slug: &str, textures: &[(&str, serde_json::Value, u32)]) {
    let root = dir.join(slug);
    let grounds = root.join("assets/grounds");
    std::fs::create_dir_all(&grounds).unwrap();
    let manifest =
        serde_json::json!({"slug": slug, "kind": "assets", "name": slug, "version": "0.1", "format": 2});
    std::fs::write(root.join("package.json"), manifest.to_string()).unwrap();
    for (id, meta, side) in textures {
        let mut meta = meta.clone();
        meta["file"] = format!("{id}.png").into();
        std::fs::write(grounds.join(format!("{id}.json")), meta.to_string()).unwrap();
        image::RgbaImage::from_pixel(*side, *side, image::Rgba([10, 20, 30, 200]))
            .save(grounds.join(format!("{id}.png")))
            .unwrap();
    }
}

fn at(name: &str) -> usize {
    LOOKS.textures.iter().position(|t| t == name).unwrap()
}

#[test]
fn ground_textures_come_from_the_packages_by_the_names_the_looks_use() {
    let dir = tempfile::tempdir().unwrap();
    package(
        dir.path(),
        "my-grounds",
        &[
            (
                "grass",
                serde_json::json!({"ft": 14, "tint": [1.0, 0.5, 0.25]}),
                8,
            ),
            ("sand", serde_json::json!({"ft": 16}), PX),
            ("nothing-looks-use", serde_json::json!({"ft": 3}), 8),
            ("snow", serde_json::json!({}), 8),
        ],
    );
    let set = wanderdelve_source::PackageSet::in_folder(dir.path()).unwrap();
    let read = GroundTextures::read(&set).unwrap();
    assert_eq!(read.textures.len(), LOOKS.textures.len());
    let grass = read.textures[at("grass")].as_ref().unwrap();
    assert_eq!((grass.ft, grass.tint), (14.0, [1.0, 0.5, 0.25]));
    assert_eq!(grass.levels.len(), LEVELS as usize);
    assert_eq!(
        grass.levels[0].len(),
        (PX * PX * 4) as usize,
        "made as big as the rest"
    );
    assert_eq!(grass.levels.last().unwrap(), &vec![10, 20, 30, 200]);
    assert_eq!(read.textures[at("sand")].as_ref().unwrap().tint, [1.0; 3]);
    assert!(read.textures[at("snow")].is_none(), "one with no ft is left out");
    assert!(read.textures[at("mud")].is_none());
    assert!(read.any());
    assert!(!GroundTextures::default().any());
}

#[test]
fn where_two_packages_have_a_texture_the_first_is_used() {
    let dir = tempfile::tempdir().unwrap();
    package(
        dir.path(),
        "a-grounds",
        &[("mud", serde_json::json!({"ft": 1}), 8)],
    );
    package(
        dir.path(),
        "b-grounds",
        &[("mud", serde_json::json!({"ft": 2}), 8)],
    );
    let set = wanderdelve_source::PackageSet::in_folder(dir.path()).unwrap();
    let read = GroundTextures::read(&set).unwrap();
    assert_eq!(read.textures[at("mud")].as_ref().unwrap().ft, 1.0);
}

#[test]
fn ground_veins_come_from_the_packages_by_the_looks_they_are_drawn_on() {
    let dir = tempfile::tempdir().unwrap();
    package(dir.path(), "a-grounds", &[]);
    package(dir.path(), "b-grounds", &[]);
    let veins = |slug: &str, id: &str, meta: serde_json::Value| {
        let folder = dir.path().join(slug).join("assets/ground-veins");
        std::fs::create_dir_all(&folder).unwrap();
        let file = format!("{id}.ground-veins.json");
        let about = serde_json::json!({"name": id, "file": file});
        std::fs::write(folder.join(format!("{id}.json")), about.to_string()).unwrap();
        std::fs::write(folder.join(file), meta.to_string()).unwrap();
    };
    let lava = serde_json::json!({"color": [120, 30, 10], "glow": {"color": [255, 110, 30]}});
    veins("a-grounds", "basalt", lava);
    veins("b-grounds", "basalt", serde_json::json!({"color": [1, 2, 3]}));
    veins(
        "b-grounds",
        "glow-moss",
        serde_json::json!({"color": [40, 200, 180], "size": 6}),
    );
    veins(
        "b-grounds",
        "no-such-look",
        serde_json::json!({"color": [1, 2, 3]}),
    );
    veins("b-grounds", "cinder", serde_json::json!({"size": 6}));
    let set = wanderdelve_source::PackageSet::in_folder(dir.path()).unwrap();
    let read = GroundTextures::read(&set).unwrap();
    let of = |look: &str| read.veins[usize::from(LOOKS.id(look).unwrap())].as_ref();
    let basalt = of("basalt").unwrap();
    assert_eq!(basalt.color, [120, 30, 10], "the first package's");
    assert_eq!(basalt.glow.as_ref().unwrap().color, [255, 110, 30]);
    assert_eq!(of("glowMoss").unwrap().size, 6.0);
    assert!(of("cinder").is_none(), "one with no colour is left out");
    assert!(of("grass").is_none());
    assert!(read.any(), "veins alone are something to draw");
}
