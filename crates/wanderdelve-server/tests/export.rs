mod support;

use std::io::Write;
use std::path::Path;

use support::{game_in, players_in};
use wanderdelve_server::export::{self, Unpacked};
use wanderdelve_server::manage;

/// The names of the entries in zip `path`.
fn names(path: &Path) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
        .collect()
}

/// A zip at `path` of these entries.
fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, bytes) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn a_stopped_game_moves_to_another_data_folder_in_one_zip() {
    let here = tempfile::tempdir().unwrap();
    game_in(here.path(), "mine", "Mine");
    let folder = here.path().join("games/mine");
    players_in(&folder, &[("Ada", "stock-gameplay:warrior")]);
    std::fs::write(folder.join("admin.json"), "{}").unwrap();
    std::fs::write(folder.join("you.toml"), "name = \"Ada\"").unwrap();
    let out = here.path().join("mine.zip");

    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let running = game.lock().unwrap();
    let packages = here.path().join("packages");
    assert!(
        export::write(&folder, &packages, &out)
            .unwrap_err()
            .contains("running")
    );
    drop(running);
    export::write(&folder, &packages, &out).unwrap();
    let mut held = names(&out);
    held.sort();
    let release = game.world_pin().unwrap().file_name();
    assert_eq!(
        held,
        [
            "games/mine/game.toml".to_string(),
            "games/mine/save.sqlite".into(),
            format!("packages/{release}"),
        ],
        "what belongs to this machine stays behind"
    );

    let there = tempfile::tempdir().unwrap();
    let moved = there.path().join("games/mine");
    assert_eq!(
        export::unpack(there.path(), &out).unwrap(),
        Unpacked::New(moved.clone())
    );
    assert_eq!(manage::row(there.path(), &moved).missing(), 0);
    let users = manage::users(&moved).unwrap();
    assert_eq!(users.players[0].name, "Ada");
    assert_eq!(manage::characters(&moved, users.players[0].id).unwrap().len(), 1);

    manage::change(&moved, &manage::Change::Ban(users.players[0].id)).unwrap();
    assert_eq!(
        export::unpack(there.path(), &out).unwrap(),
        Unpacked::There(moved.clone()),
        "a Game that's there is left as it is"
    );
    assert!(manage::users(&moved).unwrap().players[0].banned_at.is_some());
}

#[test]
fn an_export_holds_only_its_games_parts_and_the_releases_it_pins() {
    let here = tempfile::tempdir().unwrap();
    game_in(here.path(), "mine", "Mine");
    let folder = here.path().join("games/mine");
    players_in(&folder, &[]);
    let game_file = std::fs::read(folder.join("game.toml")).unwrap();
    let save = std::fs::read(folder.join("save.sqlite")).unwrap();
    let bad = here.path().join("bad.zip");
    let refused = |entries: &[(&str, &[u8])]| {
        zip_of(&bad, entries);
        let there = tempfile::tempdir().unwrap();
        let why = export::unpack(there.path(), &bad).unwrap_err();
        let left = there.path().join("games").read_dir();
        assert!(
            !left.is_ok_and(|mut d| d.next().is_some()),
            "nothing's left of it"
        );
        why
    };

    let why = refused(&[
        ("games/mine/game.toml", &game_file),
        ("games/mine/save.sqlite", &save),
        ("games/mine/../../evil", b"x"),
    ]);
    assert!(why.contains("isn't part of a Game's export"), "{why}");
    let why = refused(&[("games/mine/game.toml", &game_file)]);
    assert!(why.contains("holds no Game"), "{why}");
    let why = refused(&[
        ("games/mine/game.toml", &game_file),
        ("games/mine/save.sqlite", &save),
        ("games/other/game.toml", &game_file),
    ]);
    assert!(why.contains("more than one Game"), "{why}");
    let why = refused(&[
        ("games/mine/game.toml", &game_file),
        ("games/mine/save.sqlite", &save),
        ("packages/stray-0.1-00000000.zip", b"not one it pins"),
    ]);
    assert!(why.contains("isn't one of the packages"), "{why}");
}

#[test]
fn serve_runs_an_export_unpacking_it_only_the_first_time() {
    use clap::Parser;
    use wanderdelve_server::cli::{Cli, Command};
    let parsed = Cli::try_parse_from([
        "wanderdelve-server",
        "serve",
        "--export",
        "mine.zip",
        "--root",
        "/srv",
    ])
    .unwrap();
    let Command::Serve(serve) = parsed.command else {
        panic!("serve");
    };
    assert_eq!(
        (serve.export.unwrap(), serve.root),
        ("mine.zip".into(), "/srv".into())
    );
    assert!(
        Cli::try_parse_from(["wanderdelve-server", "serve", "--export", "a.zip", "--game", "b"]).is_err()
    );

    let here = tempfile::tempdir().unwrap();
    game_in(here.path(), "mine", "Mine");
    players_in(
        &here.path().join("games/mine"),
        &[("Ada", "stock-gameplay:warrior")],
    );
    let out = here.path().join("mine.zip");
    export::write(
        &here.path().join("games/mine"),
        &here.path().join("packages"),
        &out,
    )
    .unwrap();
    let there = tempfile::tempdir().unwrap();
    let folder = export::ready(there.path(), &out).unwrap();
    assert_eq!(folder, there.path().join("games/mine"));
    let ada = manage::users(&folder).unwrap().players[0].id;
    manage::change(&folder, &manage::Change::Ban(ada)).unwrap();
    assert_eq!(export::ready(there.path(), &out).unwrap(), folder);
    assert!(
        manage::users(&folder).unwrap().players[0].banned_at.is_some(),
        "run again, it keeps what changed since"
    );
}

#[test]
fn an_export_opened_where_its_game_is_already_goes_beside_it_numbered() {
    let here = tempfile::tempdir().unwrap();
    game_in(here.path(), "mine", "Mine");
    let folder = here.path().join("games/mine");
    players_in(&folder, &[("Ada", "stock-gameplay:warrior")]);
    let was = std::fs::read(folder.join("game.toml")).unwrap();
    let out = here.path().join("mine.zip");
    let packages = here.path().join("packages");
    let name = |folder: &Path| wanderdelve_game::Game::read(folder).unwrap().file.name;

    export::write(&folder, &packages, &out).unwrap();
    let second = export::unpack_beside(here.path(), &out).unwrap();
    assert_eq!(second, here.path().join("games/mine-2"));
    assert_eq!(name(&second), "Mine (2)");
    assert_eq!(manage::users(&second).unwrap().players[0].name, "Ada");
    assert_eq!(
        std::fs::read(folder.join("game.toml")).unwrap(),
        was,
        "the one there is left as it is"
    );

    // A copy of a copy is numbered on, not twice.
    export::write(&second, &packages, &out).unwrap();
    let third = export::unpack_beside(here.path(), &out).unwrap();
    assert_eq!(third, here.path().join("games/mine-3"));
    assert_eq!(name(&third), "Mine (3)");

    // Where it's new, it keeps its folder and name.
    let there = tempfile::tempdir().unwrap();
    let moved = export::unpack_beside(there.path(), &out).unwrap();
    assert_eq!(moved, there.path().join("games/mine-2"));
    assert_eq!(name(&moved), "Mine (2)");
}
