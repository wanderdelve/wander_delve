use serde_json::{Value, json};
use wanderdelve_source::{Manifest, Package, Records};

use crate::catalog::Catalog;
use crate::catalog_items_tests::catalog;
use crate::testing::fields;

#[test]
fn factions_are_named_linked_and_close_areas_checked() {
    let (_dir, mut c) = catalog();
    let guild = c.add_faction("Millers' Guild").unwrap();
    assert_eq!(guild.len(), 8);
    let league = c.add_faction("River League").unwrap();
    assert!(
        c.add_faction("river league")
            .unwrap_err()
            .contains("another faction")
    );
    let linked = c
        .change_faction(
            &guild,
            &fields(json!({"start": "friendly", "links": [{"faction": league, "share": 0.5}]})),
        )
        .unwrap();
    assert_eq!(linked["start"], "friendly");
    assert_eq!(
        c.factions().iter().find(|f| f.id == guild).unwrap().start,
        "Friendly"
    );
    let bad = |c: &mut Catalog, v| c.change_faction(&guild, &fields(v)).unwrap_err();
    assert!(bad(&mut c, json!({"links": [{"faction": guild, "share": 1}]})).contains("itself"));
    assert!(bad(&mut c, json!({"links": [{"faction": league, "share": 0}]})).contains("shares nothing"));
    assert!(bad(&mut c, json!({"start": "adored"})).contains("no standing"));
    assert!(bad(&mut c, json!({"start": 99999})).contains("points"));
    assert!(
        bad(
            &mut c,
            json!({"closes": [{"continent": "moon", "area": "tunnel", "below": "friendly"}]})
        )
        .contains("moon")
    );
    assert!(bad(&mut c, json!({"colour": "red"})).contains("no field"));
    c.change_faction(&guild, &fields(json!({"start": null, "peaceful": false})))
        .unwrap();
    assert!(c.faction(&guild).unwrap().get("start").is_none());
    assert!(
        c.remove_faction(&league, false)
            .unwrap_err()
            .contains("1 factions"),
        "the guild links to it"
    );
    c.remove_faction(&guild, false).unwrap();
    c.remove_faction(&league, false).unwrap();
}

#[test]
fn a_faction_closes_areas_on_the_package_s_lands() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    let mut land = wanderdelve_source::land::Land::new("main").unwrap();
    land.records
        .insert("regions", "tunnel", fields(json!({"id": "tunnel", "points": []})))
        .unwrap();
    land.records
        .insert(
            "spawns",
            "mob1",
            fields(json!({"id": "mob1", "creature": "wolf", "faction": "pending0"})),
        )
        .unwrap();
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    let id = c.add_faction("Delvers").unwrap();
    let closes =
        |area: &str| fields(json!({"closes": [{"continent": "main", "area": area, "below": "neutral"}]}));
    assert!(
        c.change_faction(&id, &closes("mine"))
            .unwrap_err()
            .contains("isn't on main")
    );
    c.change_faction(&id, &closes("tunnel")).unwrap();
    assert_eq!(c.faction_uses(&id).unwrap().mobs, 0);
    c.save().unwrap();
    let f = wanderdelve_source::files::Folder::open(dir.path()).unwrap();
    assert!(
        Records::read(&f, "records")
            .unwrap()
            .get("factions", &id)
            .is_some()
    );
}

#[test]
fn another_package_s_factions_are_named_with_their_package() {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    let mut base = Package::new(Manifest::new("base", "Base"));
    for (id, r) in [
        ("guild001", json!({"id": "guild001", "name": "Guild"})),
        // It links to one of its own, whose id the vale has one of too.
        (
            "order001",
            json!({"id": "order001", "name": "Order", "links": [{"faction": "guild001", "share": 1}]}),
        ),
    ] {
        base.records.insert("factions", id, fields(r)).unwrap();
    }
    base.write(&installed.join("base")).unwrap();
    let mut manifest = Manifest::new("vale", "Vale");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "base".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    let mut package = Package::new(manifest);
    package
        .records
        .insert(
            "factions",
            "guild001",
            fields(json!({"id": "guild001", "name": "Millers"})),
        )
        .unwrap();
    package.write(&dir.path().join("vale")).unwrap();
    let mut c = Catalog::open(&dir.path().join("vale")).unwrap();
    c.read_among(&[installed]).unwrap();
    let names = c.faction_names();
    assert_eq!(
        names
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect::<Vec<_>>(),
        [
            ("base:guild001", "Guild"),
            ("base:order001", "Order"),
            ("guild001", "Millers")
        ]
    );
    let link = |to: &str| fields(json!({"links": [{"faction": to, "share": 1}]}));
    c.change_faction("guild001", &link("base:order001")).unwrap();
    let bare = c.change_faction("guild001", &link("order001")).unwrap_err();
    assert!(bare.contains("isn't there"), "{bare}");
    assert_eq!(c.faction_uses("guild001").unwrap().factions, 0);
}

#[test]
fn npcs_and_professions_naming_a_faction_keep_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    let mut put = |kind: &str, id: &str, r: Value| package.records.insert(kind, id, fields(r)).unwrap();
    put("factions", "guild001", json!({"id": "guild001", "name": "Guild"}));
    put("factions", "order001", json!({"id": "order001", "name": "Order"}));
    put(
        "npcs",
        "smith001",
        json!({"id": "smith001", "name": "Smith", "faction": "guild001"}),
    );
    let need = json!({"faction": "order001", "standing": "honored"});
    let smithing = json!({"id": "smithing", "name": "Smithing", "ranks": [{"requiresStanding": need}]});
    put("professions", "smithing", smithing);
    package.write(dir.path()).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    assert_eq!(c.faction_uses("guild001").unwrap().creatures, 1);
    assert_eq!(c.faction_uses("order001").unwrap().professions, 1);
    for id in ["guild001", "order001"] {
        assert!(c.remove_faction(id, false).is_err(), "{id}");
        c.remove_faction(id, true).unwrap();
    }
}

#[test]
fn a_creature_picks_its_boss_track_from_the_packages_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    Package::new(Manifest::new("tunes", "Tunes"))
        .write(&installed.join("tunes"))
        .unwrap();
    let bosses = installed.join("tunes/assets/bosses");
    std::fs::create_dir_all(bosses.join("knight")).unwrap();
    std::fs::write(
        bosses.join("knight.json"),
        r#"{"name": "Black knight", "file": "knight.boss.json"}"#,
    )
    .unwrap();
    std::fs::write(bosses.join("knight.boss.json"), "{}").unwrap();
    std::fs::write(bosses.join("knight/phase-1.json"), r#"{"file": "phase-1.mid"}"#).unwrap();
    let mut manifest = Manifest::new("vale", "Vale");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "tunes".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    Package::new(manifest).write(&dir.path().join("vale")).unwrap();
    let mut c = Catalog::open(&dir.path().join("vale")).unwrap();
    c.read_among(&[installed]).unwrap();
    let tracks = &c.unit_choices()["bossTracks"];
    assert_eq!(
        *tracks,
        json!([{"id": "tunes:knight", "name": "Black knight"}]),
        "not its parts"
    );
}
