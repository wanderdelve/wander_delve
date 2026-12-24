use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::create::NewCharacter;
use wanderdelve_saves::Saves;

use wanderdelve_client::App;
use wanderdelve_client::net::Login;
use wanderdelve_client::screens::join::JoinScreen;
use wanderdelve_client::screens::play::PlayScreen;
use wanderdelve_client::screens::playing::PlayingScreen;
use wanderdelve_client::testing::{self, Server, click, fresh, wait_for, wait_for_enabled};
use wanderdelve_client::worlds::{AppWorlds, Worlds};
use wanderdelve_source::Package;

/// The fixture World's Game's id among your worlds.
const FIXTURE: &str = "games/fixture";

/// The fixture World (`wanderdelve_source::testing`), to change.
fn fixture() -> Package {
    wanderdelve_source::testing::fixture()
}

/// Your worlds in data folder `dir`: its Games, of the releases installed in its packages.
fn worlds_in(dir: &Path) -> AppWorlds {
    AppWorlds::new(dir.join("games"), dir.join("packages"))
}

/// Your worlds in data folder `dir`, World `world` among them as the Game Fixture.
fn your_game(dir: &Path, world: &mut Package) -> AppWorlds {
    testing::game_of(dir, "fixture", "Fixture", world);
    worlds_in(dir)
}

/// What your worlds know the fixture World a server runs by, its release installed among them.
fn served_id(worlds: &AppWorlds) -> String {
    worlds
        .by_hash(&testing::world_release(&mut fixture()).hash)
        .expect("the fixture World's release installed")
}

/// The fixture World among your worlds, with a human of no class, yours as Nev.
fn your_worlds(dir: &Path) -> AppWorlds {
    let worlds = your_game(dir, &mut fixture());
    Saves::open(worlds.saves(FIXTURE).unwrap())
        .unwrap()
        .create_character(&NewCharacter {
            player: "Nev".into(),
            origin: "stock-gameplay:human".into(),
            ..Default::default()
        })
        .unwrap();
    worlds.set_player_name(FIXTURE, "Nev").unwrap();
    worlds
}

/// Runs frames, a frame at a time, till `done`.
fn run_until(harness: &mut Harness<'static, App>, what: &str, done: impl Fn(&Harness<'static, App>) -> bool) {
    let start = Instant::now();
    while !done(harness) {
        assert!(start.elapsed() < testing::WAIT, "never {what}");
        std::thread::sleep(Duration::from_millis(5));
        harness.step();
    }
}

/// Leaves from the menu, till Playing's gone. Messages may still be arriving, moving things
/// about, so a click can land where a button was a frame before: it opens the menu and clicks
/// Leave now each frame till one takes.
fn leave(harness: &mut Harness<'static, App>) {
    run_until(harness, "left", |h| {
        if h.query_by_label("World view").is_none() {
            return true;
        }
        let menu = h.query_by_role_and_label(Role::Button, "Menu");
        match (h.query_all_by_label("Leave now").next(), menu) {
            (Some(leave), _) => leave.click(),
            (None, Some(menu)) => menu.click(),
            (None, None) => {}
        }
        false
    });
}

/// Opens play's menu, if it isn't.
fn open_the_menu(harness: &mut Harness<'static, App>) {
    run_until(harness, "the menu opened", |h| {
        if h.query_by_label("Leave now").is_some() {
            return true;
        }
        if let Some(menu) = h.query_by_role_and_label(Role::Button, "Menu") {
            menu.click();
        }
        false
    });
}

/// Joins the server `shared` names as Nev, giving `password` if it asks, till it lists Nev's
/// characters there.
fn join_as_nev(shared: wanderdelve_client::Shared, password: &str) -> Harness<'static, App> {
    let mut harness = testing::harness(App::new(JoinScreen::default(), shared));
    wait_for(&mut harness, "Name");
    let name = harness.get_by_label("Name");
    name.focus();
    name.type_text("Nev");
    harness.run_steps(2);
    if !password.is_empty() {
        let field = harness.get_by_label("Password");
        field.focus();
        field.type_text(password);
        harness.run_steps(2);
    }
    testing::wait_for_enabled_button(&mut harness, "Join");
    harness.get_by_role_and_label(Role::Button, "Join").click();
    harness.step();
    run_until(&mut harness, "joined", |h| {
        h.query_by_label("YOUR CHARACTERS").is_some()
    });
    harness
}

/// Whether you're in the game: the world view knows where you are.
fn entered(harness: &Harness<'static, App>) -> bool {
    harness
        .query_by_label("World view")
        .is_some_and(|view| view.accesskit_node().value().is_some())
}

/// Picks Nev's character in Play and enters, till it's in the game.
fn enter_as_nev(harness: &mut Harness<'static, App>) {
    wait_for(harness, "Fixture");
    harness.get_by_label("Fixture").click();
    harness.step();
    wait_for(harness, "No class · level 1");
    click(harness, "No class · level 1");
    wait_for_enabled(harness, "Enter");
    // The next screen spins while it starts, so this runs a frame, not till still.
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(harness, "entered", entered);
}

#[test]
fn enter_plays_your_character_on_the_server_and_leave_leaves() {
    let server = Server::of_world(&mut fixture());
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    shared.server = Some(server.addr.clone());

    let mut harness = join_as_nev(shared, "");
    wait_for(&mut harness, "No class · level 1");
    click(&mut harness, "No class · level 1");
    wait_for_enabled(&mut harness, "Enter");
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(&mut harness, "entered", entered);
    // Only a game of your own opens to LAN.
    open_the_menu(&mut harness);
    assert!(harness.query_by_label("Multiplayer").is_none());
    leave(&mut harness);
    assert_eq!(harness.state().titles(), ["Join", "Test server"]);
}

#[test]
fn with_no_server_enter_plays_alone_and_leaving_saves() {
    let (dir, mut shared) = fresh();
    let worlds = your_worlds(dir.path());
    shared.worlds = Arc::new(worlds.clone());

    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);
    // Play has no Back: you leave from its menu.
    assert!(harness.query_by_label("‹ Back").is_none());
    leave(&mut harness);
    assert_eq!(harness.state().titles(), ["Play"]);

    // It never moved, so what's saved to the world's own save file is its health and when it was
    // last seen.
    let saved = Saves::open(worlds.saves(FIXTURE).unwrap())
        .unwrap()
        .character(1)
        .unwrap()
        .unwrap();
    assert!(saved.kept.is_some());
}

#[test]
fn alone_you_can_open_the_game_to_lan_and_close_it() {
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);
    open_the_menu(&mut harness);
    harness.get_by_label("Multiplayer").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label("FRIENDS").is_some());
    harness.get_by_label("Open to LAN").click();
    harness.step();
    run_until(&mut harness, "opened", |h| {
        h.query_by_label("Close to LAN").is_some()
    });
    assert!(harness.query_by_label_contains("Certificate ").is_some());
    // The menu centres itself again as what's in it changes, so a click can land where the
    // button was a frame before: it clicks each frame till one takes.
    run_until(&mut harness, "closed", |h| {
        if let Some(close) = h.query_by_label("Close to LAN") {
            close.click();
        }
        h.query_by_label("Open to LAN").is_some()
    });
    leave(&mut harness);
}

#[test]
fn walking_to_a_click_is_turned_on_from_the_menu_s_options_and_kept() {
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);
    open_the_menu(&mut harness);
    harness.get_by_label("Options…").click();
    run_until(&mut harness, "Options opened", |h| {
        h.query_by_label("Gameplay").is_some()
    });
    harness.get_by_label("Gameplay").click();
    run_until(&mut harness, "turned on", |h| {
        if !h.state().shared().options.gameplay.walk_to_click
            && let Some(walk) = h.query_by_label("Walk to a click")
        {
            walk.click();
        }
        h.state().shared().options.gameplay.walk_to_click
    });
    leave(&mut harness);
}

/// The fixture World, letting humans be warriors.
fn warriors_world() -> Package {
    let mut world = fixture();
    wanderdelve_source::testing::set_setting(
        &mut world,
        "classes",
        serde_json::json!(["stock-gameplay:warrior"]),
    );
    world
}

/// A World of sea, with the stock humans and warriors.
fn warriors_at_sea() -> Package {
    use wanderdelve_source::testing::{set_setting, set_starts};
    let mut world = wanderdelve_source::testing::bare();
    set_starts(&mut world, "stock-gameplay:human", &[("main", [10.0, 20.0])]);
    set_setting(
        &mut world,
        "classes",
        serde_json::json!(["stock-gameplay:warrior"]),
    );
    world
}

/// Makes a human warrior from Play, picking the fixture world first.
fn make_a_warrior_in_play(harness: &mut Harness<'static, App>) {
    wait_for(harness, "Fixture");
    harness.get_by_label("Fixture").click();
    harness.step();
    make_a_warrior(harness);
    assert_eq!(harness.state().titles(), ["Play"]);
}

/// Makes a human warrior, till the screen it was made from lists it.
fn make_a_warrior(harness: &mut Harness<'static, App>) {
    wait_for_enabled(harness, "New character");
    click(harness, "New character");
    harness.get_by_role_and_label(Role::Button, "Human").click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Warrior").click();
    harness.run();
    harness.get_by_label("Create").click();
    harness.step();
    run_until(harness, "listed the warrior", |h| {
        h.query_by_label("Warrior · level 1").is_some()
    });
}

#[test]
fn create_makes_a_character_alone_in_the_worlds_save_file() {
    let (dir, mut shared) = fresh();
    let worlds = your_game(dir.path(), &mut warriors_world());
    worlds.set_player_name(FIXTURE, "Nev").unwrap();
    shared.worlds = Arc::new(worlds.clone());

    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    make_a_warrior_in_play(&mut harness);
    let listed = worlds.characters(FIXTURE, "Nev").unwrap();
    assert_eq!(listed[0].class.as_deref(), Some("stock-gameplay:warrior"));
}

#[test]
fn create_makes_a_character_on_the_server() {
    let server = Server::of_world(&mut warriors_at_sea());
    let (data, mut shared) = fresh();
    let release = testing::install_releases(&shared.folders.packages(), &mut warriors_at_sea());
    let worlds = worlds_in(data.path());
    let id = release.file_stem().unwrap().to_str().unwrap().to_owned();
    shared.worlds = Arc::new(worlds.clone());
    shared.server = Some(server.addr.clone());

    let mut harness = join_as_nev(shared, "");
    make_a_warrior(&mut harness);
    assert_eq!(harness.state().titles(), ["Join", "Test server"]);
    // It's the server's, not in the save file beside your copy of the world.
    assert_eq!(worlds.characters(&id, "Nev"), Ok(Vec::new()));
}

#[test]
fn on_an_open_server_you_log_in_to_make_and_play_characters() {
    let server = Server::open_of_world(&mut warriors_at_sea());
    let (data, mut shared) = fresh();
    testing::install_releases(&shared.folders.packages(), &mut warriors_at_sea());
    let worlds = worlds_in(data.path());
    shared.worlds = Arc::new(worlds);
    shared.server = Some(server.addr.clone());

    // Join won't go without a password.
    let mut harness = testing::harness(App::new(JoinScreen::default(), shared));
    wait_for(&mut harness, "Password");
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Join")
            .accesskit_node()
            .is_disabled()
    );
    let mut shared = std::mem::replace(harness.state_mut().shared_mut(), testing::fileless());

    // A wrong server password, the first time, is refused.
    shared.shared_password = "wrong".into();
    let mut harness = join_as_nev(shared, "secret1");
    run_until(&mut harness, "refused", |h| {
        h.query_by_label_contains("give the server's password too")
            .is_some()
    });
    assert!(testing::disabled(&harness, "New character"));

    let mut shared = std::mem::replace(harness.state_mut().shared_mut(), testing::fileless());
    shared.shared_password = "letmein".into();
    let mut harness = join_as_nev(shared, "secret1");
    make_a_warrior(&mut harness);
    click(&mut harness, "Warrior · level 1");
    wait_for_enabled(&mut harness, "Enter");
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(&mut harness, "entered", entered);
    leave(&mut harness);

    // The login it took is remembered, and filled in next time.
    let mut shared = std::mem::replace(harness.state_mut().shared_mut(), testing::fileless());
    let remembered = shared.keychain.get(&server.addr).unwrap();
    assert_eq!(
        (remembered.name.as_str(), remembered.password.as_str()),
        ("Nev", "secret1")
    );
    shared.shared_password.clear();
    let mut harness = testing::harness(App::new(JoinScreen::default(), shared));
    testing::wait_for_enabled_button(&mut harness, "Join");
}

#[test]
fn a_server_running_a_world_you_dont_have_says_so() {
    let server = Server::at_sea();
    let (_dir, mut shared) = fresh();
    shared.server = Some(server.addr.clone());
    let playing = PlayingScreen::new(&server.addr, "fixture", Login::Named("Ada".into()), None);
    let mut harness = testing::harness(App::new(playing, shared));
    wait_for(&mut harness, "You're out of the game");
    assert!(harness.query_by_label_contains("Test server runs").is_some());
    assert!(harness.query_by_label_contains("which you don't have.").is_some());
}

#[test]
fn a_server_that_isnt_there_says_so() {
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let (_dir, shared) = fresh();
    let playing = PlayingScreen::new(&addr, "fixture", Login::Named("Ada".into()), None);
    let mut harness = testing::harness(App::new(playing, shared));
    wait_for(&mut harness, "You're out of the game");
    assert!(
        harness
            .query_by_label_contains(&format!("couldn't reach {addr}"))
            .is_some()
    );
}

/// The place the You label shows.
fn where_you_are(harness: &Harness<'static, App>) -> [f64; 3] {
    let view = harness.get_by_label("World view");
    let label = view.accesskit_node().value().expect("where you are");
    let parts: Vec<f64> = label
        .split(", ")
        .map(|part| part.split(' ').nth(1).unwrap().parse().unwrap())
        .collect();
    [parts[0], parts[1], parts[2]]
}

#[test]
#[ignore = "needs a GPU"]
fn alone_you_walk_with_the_keys_and_the_world_is_drawn_round_you() {
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);
    let from = where_you_are(&harness);

    harness.key_down(egui::Key::W);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        std::thread::sleep(Duration::from_millis(15));
        harness.step();
    }
    harness.key_up(egui::Key::W);
    harness.step();
    let to = where_you_are(&harness);
    let moved = (to[0] - from[0]).hypot(to[2] - from[2]);
    assert!(moved > 2.0, "{from:?} to {to:?}");
    // The server took it: still there after a moment to hear back.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(300) {
        std::thread::sleep(Duration::from_millis(15));
        harness.step();
    }
    assert_eq!(where_you_are(&harness), to, "corrected");

    // The view the screen asked for shows the ground under the sky.
    let view = harness
        .state_mut()
        .shared_mut()
        .view
        .take()
        .expect("a view asked for");
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    renderer.ground = view.ground.clone();
    renderer.sky = view.sky;
    // You're among the figures drawn.
    let figures = view.figures.clone().expect("figures");
    assert!(!figures.lock().unwrap().is_empty());
    renderer.figures = Some(figures);
    renderer.settle(&gpu, &view.camera);
    let picture = wanderdelve_render::Offscreen::new(&gpu, view.size.0, view.size.1);
    renderer.draw(&gpu, &view.camera, &picture.view(), view.size);
    let image = picture.read(&gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        image.save(path).unwrap();
    }
    let low = image.get_pixel(view.size.0 / 2, view.size.1 - 2).0;
    let high = image.get_pixel(view.size.0 / 2, 1).0;
    assert_ne!(low, high, "ground below the sky");
}

#[test]
fn alone_a_character_keeps_its_own_keys_and_has_them_next_time() {
    let (dir, mut shared) = fresh();
    let worlds = your_worlds(dir.path());
    shared.worlds = Arc::new(worlds.clone());
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);

    // K opens Key settings, where it plays with your keys till it keeps its own. Yours change
    // there as in Options, and are saved.
    harness.key_press(egui::Key::K);
    run_until(&mut harness, "opened Key settings", |h| {
        h.query_by_label("This character keeps its own keys").is_some()
    });
    run_until(&mut harness, "read its keys", |h| {
        h.query_by_label("Space").is_some()
    });
    harness.get_by_label("These are your keys, for every character that doesn't keep its own.");
    tap(&mut harness, "Space");
    harness.key_press(egui::Key::G);
    run_until(&mut harness, "bound G", |h| {
        h.state().shared().options.keys.key_of("jump") == "KeyG"
    });
    let saved =
        wanderdelve_client::options::Options::load(&harness.state().shared().folders.options()).options;
    assert_eq!(saved.keys.key_of("jump"), "KeyG");
    tap(&mut harness, "This character keeps its own keys");
    harness.get_by_label("These are this character's keys, for it alone.");
    tap(&mut harness, "G");
    harness.key_press(egui::Key::F);
    run_until(&mut harness, "bound F", |h| h.query_by_label("F").is_some());
    leave(&mut harness);

    // Yours are as you left them; the character's are kept with it.
    assert_eq!(harness.state().shared().options.keys.key_of("jump"), "KeyG");
    let saves = Saves::open(worlds.saves(FIXTURE).unwrap()).unwrap();
    let kept = saves.character_keys(1).unwrap();
    assert!(kept.own);
    assert_eq!(kept.keys.as_ref().unwrap()["jump"], "KeyF");
    drop(saves);

    // Play still has the world picked.
    wait_for(&mut harness, "No class · level 1");
    click(&mut harness, "No class · level 1");
    wait_for_enabled(&mut harness, "Enter");
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(&mut harness, "entered again", entered);
    harness.key_press(egui::Key::K);
    run_until(&mut harness, "had its keys", |h| h.query_by_label("F").is_some());
    tap(&mut harness, "This character keeps its own keys");
    run_until(&mut harness, "went back to yours", |h| {
        h.query_by_label("F").is_none()
    });
    // Its own come back as they were, and it has them still while it plays with yours.
    tap(&mut harness, "This character keeps its own keys");
    run_until(&mut harness, "had its own back", |h| {
        h.query_by_label("F").is_some()
    });
    tap(&mut harness, "This character keeps its own keys");
    leave(&mut harness);
    let saves = Saves::open(worlds.saves(FIXTURE).unwrap()).unwrap();
    let resting = wanderdelve_protocol::create::CharacterKeys { own: false, ..kept };
    assert_eq!(saves.character_keys(1).unwrap(), resting);
}

/// Clicks `label` in play, which never settles, and runs a frame.
fn tap(harness: &mut Harness<'static, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

#[test]
fn the_social_window_keeps_allies_and_a_party_invite_is_answered() {
    use wanderdelve_protocol::messages::{ClientMessage, CommandFromClient};
    let server = Server::of_world(&mut fixture());
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    shared.server = Some(server.addr.clone());
    let mut harness = join_as_nev(shared, "");
    wait_for(&mut harness, "No class · level 1");
    click(&mut harness, "No class · level 1");
    wait_for_enabled(&mut harness, "Enter");
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(&mut harness, "entered", entered);
    let pins = Arc::new(wanderdelve_client::pins::Pins::default());
    let ada = wanderdelve_client::net::connect(&server.addr, &pins, &Login::Named("Ada".into()), None, || {});

    // O opens Social, on Friends; Allies adds Ada by name.
    harness.key_press(egui::Key::O);
    run_until(&mut harness, "opened Social", |h| {
        h.query_by_label("Add friend").is_some()
    });
    tap(&mut harness, "Allies");
    harness.get_by_label("Name").focus();
    harness.get_by_label("Name").type_text("Ada");
    harness.step();
    tap(&mut harness, "Add ally");
    run_until(&mut harness, "added Ada", |h| {
        h.query_by_label("1 of 100").is_some()
    });
    let rows: Vec<String> = harness
        .query_all_by_label_contains("Ada · ")
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert!(rows.iter().any(|r| r.starts_with("Ada · Level 1")), "{rows:?}");

    // Ada invites Nev, who accepts, and the Party tab lists them both.
    ada.send(ClientMessage::Command(CommandFromClient {
        line: "/invite Nev".into(),
    }));
    run_until(&mut harness, "was invited", |h| {
        h.query_by_label_contains("Ada invites you to a party.").is_some()
    });
    tap(&mut harness, "Accept");
    harness
        .get_by_role_and_label(Role::Window, "Social")
        .get_by_label("Party")
        .click();
    harness.step();
    run_until(&mut harness, "joined Ada's party", |h| {
        h.query_by_label("Ada (leader)").is_some()
    });
    assert!(harness.query_by_label("Nev (you)").is_some());
    assert!(harness.query_by_label("Only the leader invites.").is_some());
    leave(&mut harness);
}

/// Drags with the left button from `from` to `to`, a few frames along the way.
fn drag(harness: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness.event(egui::Event::PointerMoved(from));
    harness.step();
    harness.event(button(from, true));
    harness.step();
    for k in 1..=8 {
        harness.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 8.0)));
        harness.step();
    }
    harness.event(button(to, false));
    harness.step();
}

/// Plays alone as a new warrior, Nev's, in the fixture world, with the app's files in `dir`:
/// the harness once you're in, the worlds, and the character's id.
fn enter_alone_as_a_warrior() -> (tempfile::TempDir, Harness<'static, App>, AppWorlds, i64) {
    enter_alone_as_a_warrior_in(warriors_world())
}

/// The fixture World for warriors, with humans arriving away from the goblins.
fn quiet_warriors_world() -> Package {
    let mut world = warriors_world();
    wanderdelve_source::testing::set_starts(&mut world, "stock-gameplay:human", &[("main", [150.0, 150.0])]);
    world
}

/// Enters `world` alone as a human warrior, as `enter_alone_as_a_warrior` does.
fn enter_alone_as_a_warrior_in(
    mut world: Package,
) -> (tempfile::TempDir, Harness<'static, App>, AppWorlds, i64) {
    let (dir, mut shared) = fresh();
    let worlds = your_game(dir.path(), &mut world);
    let id = Saves::open(worlds.saves(FIXTURE).unwrap())
        .unwrap()
        .create_character(&NewCharacter {
            player: "Nev".into(),
            origin: "stock-gameplay:human".into(),
            class: "stock-gameplay:warrior".into(),
            ..Default::default()
        })
        .unwrap();
    worlds.set_player_name(FIXTURE, "Nev").unwrap();
    shared.worlds = Arc::new(worlds.clone());
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    wait_for(&mut harness, "Fixture");
    harness.get_by_label("Fixture").click();
    harness.step();
    wait_for(&mut harness, "Warrior · level 1");
    click(&mut harness, "Warrior · level 1");
    wait_for_enabled(&mut harness, "Enter");
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(&mut harness, "entered", entered);
    (dir, harness, worlds, id)
}

#[test]
fn alone_you_drag_an_ability_from_the_spellbook_onto_your_bars_and_they_keep() {
    let (_dir, mut harness, worlds, id) = enter_alone_as_a_warrior();

    harness.key_press(egui::Key::P);
    run_until(&mut harness, "opened the spellbook", |h| {
        h.query_by_label("Jab").is_some()
    });
    let name = harness.get_by_label("Jab").rect();
    let tile = name.min + egui::vec2(-28.0, 12.0);
    // The bars' first slot, along the foot of the view.
    let view = harness.get_by_label("World view").rect();
    let slot = wanderdelve_client::hud::slot_rect(view, 0, 0).center();
    drag(&mut harness, tile, slot);
    // Then along the bar to its last slot, which was empty, so the first empties.
    drag(
        &mut harness,
        slot,
        wanderdelve_client::hud::slot_rect(view, 0, 11).center(),
    );
    leave(&mut harness);

    let saved = Saves::open(worlds.saves(FIXTURE).unwrap())
        .unwrap()
        .character(id)
        .unwrap()
        .unwrap();
    let bars = saved.bars.expect("the bars were kept");
    assert_eq!((bars[0][0].as_str(), bars[0][11].as_str()), ("", "jabxxwar"));
}

#[test]
fn alone_b_and_c_open_your_bags_and_what_you_wear() {
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);
    harness.key_press(egui::Key::B);
    run_until(&mut harness, "opened Bags", |h| {
        h.query_by_label("Sort").is_some()
    });
    assert_eq!(harness.query_all_by_label("Empty bag slot").count(), 4);
    harness.key_press(egui::Key::C);
    run_until(&mut harness, "opened Character", |h| {
        h.query_by_label("Main Hand").is_some()
    });
    harness.key_press(egui::Key::B);
    run_until(&mut harness, "closed Bags", |h| {
        h.query_by_label("Sort").is_none()
    });
    leave(&mut harness);
}

#[test]
fn what_you_type_in_the_log_is_kept_for_next_time() {
    let (dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior();
    harness.key_press(egui::Key::Enter);
    harness.step();
    // The log's box, which takes the keyboard as it opens.
    harness
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("the log's box is open")
        .type_text("hello there");
    harness.step();
    harness.key_press(egui::Key::Enter);
    harness.step();
    let kept = std::fs::read_to_string(dir.path().join("typed.txt")).unwrap_or_default();
    assert_eq!(kept, "hello there\n");
}

/// Right-clicks about the world, a place at a time from the bottom up, till `done`.
fn right_click_about(
    harness: &mut Harness<'static, App>,
    what: &str,
    done: impl Fn(&Harness<'static, App>) -> bool,
) {
    const APART: f32 = 45.0;
    let start = Instant::now();
    loop {
        let view = harness.get_by_label("World view").rect();
        let (across, up) = ((view.width() / APART) as i32, (view.height() / APART) as i32);
        for (row, col) in (1..up).flat_map(|row| (1..across).map(move |col| (row, col))) {
            let pos = view.left_bottom() + egui::vec2(col as f32, -row as f32) * APART;
            // Moved and pressed in one frame is a drag, which turns the camera.
            harness.event(egui::Event::PointerMoved(pos));
            harness.step();
            for pressed in [true, false] {
                harness.event(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                harness.step();
            }
            // What the click opened shows a frame later.
            harness.step();
            if done(harness) {
                return;
            }
        }
        assert!(start.elapsed() < testing::WAIT, "never {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Enters the fixture World alone as Nev, a warrior, with Captain Hollis by the spawn, in place of
/// its creatures, giving `quests`, a quest record each.
fn enter_by_the_captain(quests: &[serde_json::Value]) -> (tempfile::TempDir, Harness<'static, App>) {
    use serde_json::{Map, Value, json};
    let object = |v: Value| -> Map<String, Value> {
        let Value::Object(map) = v else {
            panic!("not an object")
        };
        map
    };
    let (dir, mut shared) = fresh();
    let mut world = warriors_world();
    let npc = json!({"id": "capt0001", "name": "Captain Hollis", "look": {"body": "human"}});
    world.records.insert("npcs", "capt0001", object(npc)).unwrap();
    let land = world.lands.get_mut("main").unwrap();
    let spawns: Vec<String> = land.records.of("spawns").map(|(id, _)| id.to_string()).collect();
    for id in spawns {
        land.records.remove("spawns", &id);
    }
    // He stands still, staying in talking reach however long the test takes.
    let hollis = json!({"id": "hols", "npc": "capt0001", "at": [260, 0, 55], "levels": 5, "wander": 0,
        "vendor": {"sells": ["stock-gameplay:small-health-potion"]}});
    land.records.insert("spawns", "hols", object(hollis)).unwrap();
    for quest in quests {
        let id = quest["id"].as_str().unwrap().to_owned();
        land.records.insert("quests", &id, object(quest.clone())).unwrap();
    }
    let worlds = your_game(dir.path(), &mut world);
    let saves = Saves::open(worlds.saves(FIXTURE).unwrap()).unwrap();
    let id = saves
        .create_character(&NewCharacter {
            player: "Nev".into(),
            origin: "stock-gameplay:human".into(),
            class: "stock-gameplay:warrior".into(),
            ..Default::default()
        })
        .unwrap();
    // Right on the fixture's spawn, by the captain, rather than anywhere arrivals there land.
    let spawn = wanderdelve_protocol::rails::Position {
        continent: "main".into(),
        at: [256.0, 44.15, 51.2],
        yaw: 0.0,
    };
    saves.save_position(id, &spawn).unwrap();
    worlds.set_player_name(FIXTURE, "Nev").unwrap();
    shared.worlds = Arc::new(worlds);
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    wait_for(&mut harness, "Fixture");
    harness.get_by_label("Fixture").click();
    harness.step();
    wait_for(&mut harness, "Warrior · level 1");
    click(&mut harness, "Warrior · level 1");
    wait_for_enabled(&mut harness, "Enter");
    harness.get_by_label("Enter").click();
    harness.step();
    run_until(&mut harness, "entered", entered);
    (dir, harness)
}

#[test]
fn alone_you_talk_to_an_npc_take_its_quest_and_see_it_in_your_log() {
    let quest = serde_json::json!({"id": "potn0001", "name": "A Potion for the Captain", "giver": "hols",
        "text": {"offer": "Bring me a potion.", "done": "Thanks."},
        "objectives": [{"id": "a", "bring": "stock-gameplay:small-health-potion", "count": 1}],
        "rewards": {"money": 500}});
    let (_dir, mut harness) = enter_by_the_captain(&[quest]);

    // The captain, standing by, has a quest for you.
    right_click_about(&mut harness, "talked to the captain", |h| {
        h.query_by_label("A Potion for the Captain (new)").is_some()
    });
    tap(&mut harness, "A Potion for the Captain (new)");
    run_until(&mut harness, "read the quest", |h| {
        h.query_by_label("Bring me a potion.").is_some()
    });
    tap(&mut harness, "Accept");

    // It's in your log, under way.
    run_until(&mut harness, "took the quest", |h| {
        h.query_by_label_contains("A Potion for the Captain (under way)")
            .is_some()
    });
    harness.key_press(egui::Key::L);
    run_until(&mut harness, "opened the log", |h| {
        h.query_by_label("Abandon").is_some()
    });
    leave(&mut harness);
}

#[test]
fn n_opens_your_professions() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior();
    harness.key_press(egui::Key::N);
    run_until(&mut harness, "opened the professions", |h| {
        h.query_by_label("You haven't learned a profession. Trainers teach them.")
            .is_some()
    });
    leave(&mut harness);
}

#[test]
fn m_opens_the_map() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior();
    harness.key_press(egui::Key::M);
    run_until(&mut harness, "opened the map", |h| {
        h.query_by_label("Whole continent").is_some()
    });
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "closed the map", |h| {
        h.query_by_label("Whole continent").is_none()
    });
    // Its own key closes it too, though the world's paused behind it.
    for (what, open) in [("opened it again", true), ("closed it by its key", false)] {
        harness.key_press(egui::Key::M);
        run_until(&mut harness, what, |h| {
            h.query_by_label("Whole continent").is_some() == open
        });
    }
    leave(&mut harness);
}

#[test]
fn y_opens_your_achievements_and_u_your_reputation() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior();
    harness.key_press(egui::Key::Y);
    run_until(&mut harness, "opened the achievements", |h| {
        h.query_by_label("Secrets found").is_some() && h.query_by_label("Asking…").is_none()
    });
    harness.key_press(egui::Key::U);
    run_until(&mut harness, "opened the reputation", |h| {
        h.query_by_label("You haven't met any factions yet.").is_some()
    });
    leave(&mut harness);
}

#[test]
fn alone_you_use_a_quests_object_in_reach() {
    let quest = serde_json::json!({"id": "herb0001", "name": "Herbs", "giver": "hols",
        "text": {"offer": "Pick me a herb.", "done": "Thanks."},
        "objectPools": [{"id": "herbs", "type": "herb", "show": 1, "spots": [{"at": [258, 53]}]}],
        "objectives": [{"id": "a", "use": "pool:herbs", "count": 1, "text": "Pick a herb",
            "doneText": "That's the one."}]});
    let (_dir, mut harness) = enter_by_the_captain(&[quest]);
    right_click_about(&mut harness, "talked to the captain", |h| {
        h.query_by_label("Herbs (new)").is_some()
    });
    tap(&mut harness, "Herbs (new)");
    run_until(&mut harness, "read the quest", |h| {
        h.query_by_label("Accept").is_some()
    });
    tap(&mut harness, "Accept");

    // The herb by the spawn shows for you once you're on the quest, and using it does it.
    run_until(&mut harness, "tracked the herb", |h| {
        h.query_by_label("  Pick a herb").is_some()
    });
    // The tracker follows it, under the minimap.
    let (tracked, objective) = (
        harness.get_by_label("Herbs"),
        harness.get_by_label("  Pick a herb"),
    );
    let minimap = harness.get_by_label("+").rect();
    assert!(tracked.rect().top() > minimap.bottom());
    assert!(objective.rect().top() > tracked.rect().top());
    right_click_about(&mut harness, "saw the moment and the tracker's word", |h| {
        h.query_by_label("That's the one.").is_some() && h.query_by_label("Herbs (ready)").is_some()
    });
    run_until(&mut harness, "picked the herb", |h| {
        h.query_by_label("Herbs is ready to hand in.").is_some()
    });
    leave(&mut harness);
}

#[test]
fn j_opens_your_library() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior();
    harness.key_press(egui::Key::J);
    run_until(&mut harness, "opened the library", |h| {
        h.query_by_label("You haven't read anything worth keeping yet.")
            .is_some()
    });
    leave(&mut harness);
}

#[test]
fn a_click_on_the_world_closes_the_windows_open_over_it() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    harness.key_press(egui::Key::B);
    run_until(&mut harness, "opened the bags", |h| {
        h.query_by_label("Sort").is_some()
    });
    let view = harness.get_by_label("World view").rect();
    // Clear of the bags, which open on the left.
    let at = view.right_center() - egui::vec2(view.width() / 4.0, 0.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    // Moved and pressed in one frame is a drag, which turns the camera.
    harness.event(egui::Event::PointerMoved(at));
    harness.step();
    harness.event(button(true));
    harness.step();
    harness.event(button(false));
    run_until(&mut harness, "closed the bags", |h| {
        h.query_by_label("Sort").is_none()
    });
    leave(&mut harness);
}

#[test]
fn escape_opens_the_menu_closes_windows_and_logging_off_can_be_called_off() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "opened the menu", |h| {
        h.query_by_label("Log off").is_some()
    });
    tap(&mut harness, "Journey");
    tap(&mut harness, "Quest log");
    run_until(&mut harness, "opened the quest log", |h| {
        h.query_by_label("You aren't on any quests.").is_some()
    });
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "closed the quest log", |h| {
        h.query_by_label("You aren't on any quests.").is_none()
    });
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "opened the menu again", |h| {
        h.query_by_label("Log off").is_some()
    });
    tap(&mut harness, "Log off");
    run_until(&mut harness, "started logging off", |h| {
        h.query_by_label_contains("Logging off in").is_some()
    });
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "stayed", |h| {
        h.query_by_label_contains("Logging off in").is_none()
    });
    leave(&mut harness);
}

#[test]
fn alone_leaving_the_window_pauses_till_you_close_the_menu() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    let paused = |h: &Harness<'static, App>| {
        h.query_by_label("The world's paused while this is open.")
            .is_some()
    };
    let place = |h: &Harness<'static, App>| h.get_by_label("World view").accesskit_node().value();
    harness.input_mut().focused = false;
    run_until(&mut harness, "paused", paused);
    harness.input_mut().focused = true;
    let from = place(&harness);
    harness.key_down(egui::Key::W);
    for _ in 0..20 {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(paused(&harness), "coming back, the menu's still open");
    assert_eq!(place(&harness), from, "you stand still");
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "walked on", |h| !paused(h) && place(h) != from);
    harness.key_up(egui::Key::W);
    leave(&mut harness);
}

#[test]
fn back_on_a_phone_closes_the_quick_map_and_chat_before_it_opens_the_menu() {
    use wanderdelve_client::{registers, touch};

    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    harness.state_mut().shared_mut().options.interface.phone = true;
    let quick_map = |h: &Harness<'static, App>| {
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("quick map"));
        h.ctx.memory(|m| m.areas().is_visible(&layer))
    };
    let typing = |h: &Harness<'static, App>| h.query_all_by_role(Role::TextInput).next().is_some();
    let menu = |h: &Harness<'static, App>| h.query_by_label("Log off").is_some();
    run_until(&mut harness, "showed the phone's controls", |h| {
        h.query_by_label("chat").is_some()
    });

    let at = touch::Layout::in_window(&harness.ctx).registers[registers::MORE];
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        harness.step();
    }
    run_until(&mut harness, "opened the quick map", quick_map);
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "closed the quick map", |h| !quick_map(h));
    assert!(!menu(&harness));

    harness.get_by_label("chat").click();
    run_until(&mut harness, "opened chat", typing);
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "closed chat", |h| !typing(h));
    assert!(!menu(&harness));

    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "opened the menu", menu);
    tap(&mut harness, "Leave now");
    run_until(&mut harness, "left", |h| h.query_by_label("World view").is_none());
}

#[test]
fn what_you_say_shows_in_the_log_and_over_your_head() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior();
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness.event(egui::Event::Text("hello there".into()));
    harness.step();
    harness.key_press(egui::Key::Enter);
    run_until(&mut harness, "said it", |h| {
        h.query_by_label_contains("says: hello there").is_some()
    });
    leave(&mut harness);
}

#[test]
fn entering_somewhere_else_puts_you_out_here_with_reconnect_not_a_retry() {
    let server = Server::of_world(&mut fixture());
    let enter = || {
        let (dir, mut shared) = fresh();
        let worlds = your_worlds(dir.path());
        let id = served_id(&worlds);
        shared.worlds = Arc::new(worlds);
        shared.server = Some(server.addr.clone());
        let playing = PlayingScreen::new(&server.addr, &id, Login::Named("Ada".into()), None);
        let mut harness = testing::harness(App::new(playing, shared));
        run_until(&mut harness, "entered", entered);
        (dir, harness)
    };
    let (_first_dir, mut first) = enter();
    let (_second_dir, second) = enter();
    run_until(&mut first, "was put out", |h| {
        h.query_by_label("You entered the game somewhere else.").is_some()
    });
    assert!(first.query_by_label("Reconnect").is_some());
    assert!(first.query_by_label("Reconnecting").is_none());
    assert!(entered(&second), "the second plays on");
}

#[test]
fn a_dropped_connection_tries_to_enter_again() {
    let server = Server::of_world(&mut fixture());
    let (dir, mut shared) = fresh();
    let worlds = your_worlds(dir.path());
    let id = served_id(&worlds);
    shared.worlds = Arc::new(worlds);
    shared.server = Some(server.addr.clone());
    let playing = PlayingScreen::new(&server.addr, &id, Login::Named("Ada".into()), None);
    let mut harness = testing::harness(App::new(playing, shared));
    run_until(&mut harness, "entered", entered);
    drop(server);
    run_until(&mut harness, "reconnecting", |h| {
        h.query_by_label("Reconnecting").is_some()
    });
    tap(&mut harness, "Back to Play");
}

#[test]
fn a_window_opening_turns_a_page_and_closing_shuts_a_book() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    let heard = |h: &Harness<'static, App>, sound: &str| h.state().shared().audio.asked().contains(&sound);
    harness.key_press(egui::Key::P);
    run_until(&mut harness, "turned a page", |h| heard(h, "ui-open"));
    assert!(!heard(&harness, "ui-close"));
    harness.key_press(egui::Key::Escape);
    run_until(&mut harness, "shut a book", |h| heard(h, "ui-close"));
    leave(&mut harness);
}

#[test]
fn the_servers_errors_say_no() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("the log's box is open")
        .type_text("/nosuch");
    harness.step();
    harness.key_press(egui::Key::Enter);
    run_until(&mut harness, "said no", |h| {
        h.state().shared().audio.asked().contains(&"ui-error")
    });
    leave(&mut harness);
}

#[test]
fn your_feet_step_as_you_walk() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    let steps = |h: &Harness<'static, App>| {
        h.state()
            .shared()
            .audio
            .asked()
            .iter()
            .filter(|s| **s == "stock-audio:footstep")
            .count()
    };
    assert_eq!(steps(&harness), 0);
    harness.key_down(egui::Key::W);
    run_until(&mut harness, "stepped twice", |h| steps(h) >= 2);
    harness.key_up(egui::Key::W);
    leave(&mut harness);
}

#[test]
fn abilities_sound_as_theyre_used() {
    let (_dir, mut harness, _worlds, _id) = enter_alone_as_a_warrior_in(quiet_warriors_world());
    harness.key_press(egui::Key::P);
    run_until(&mut harness, "opened the spellbook", |h| {
        h.query_by_label("Sprint").is_some()
    });
    let name = harness.get_by_label("Sprint").rect();
    let view = harness.get_by_label("World view").rect();
    drag(
        &mut harness,
        name.min + egui::vec2(-28.0, 12.0),
        wanderdelve_client::hud::slot_rect(view, 0, 0).center(),
    );
    harness.key_press(egui::Key::P);
    harness.key_press(egui::Key::Num1);
    run_until(&mut harness, "sprinted with a whoosh", |h| {
        h.state().shared().audio.asked().contains(&"stock-audio:whoosh")
    });
    leave(&mut harness);
}

#[test]
fn the_play_menu_s_options_mute_a_volume_and_keep_it() {
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_nev(&mut harness);
    open_the_menu(&mut harness);
    harness.get_by_label("Options…").click();
    run_until(&mut harness, "Options opened", |h| {
        h.query_by_label("Audio").is_some()
    });
    harness.get_by_label("Audio").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Storage").is_none(), "the app's own");
    assert!(
        harness.query_by_label("Keybindings").is_none(),
        "each character's own"
    );
    harness.get_all_by_label("Mute").next().unwrap().click();
    run_until(&mut harness, "muted", |h| {
        h.state().shared().options.audio.master_muted
    });
    run_until(&mut harness, "saved", |_| {
        wanderdelve_client::Options::load(&dir.path().join("options.toml"))
            .options
            .audio
            .master_muted
    });
    leave(&mut harness);
}

#[test]
fn alone_you_report_problems_from_chat_and_the_menu_and_the_save_file_keeps_them() {
    let (dir, mut harness, worlds, id) = enter_alone_as_a_warrior();
    let sent = |h: &Harness<'static, App>| h.query_all_by_label_contains("Your report's sent").count();

    // /bug with a note sends it at once.
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("the log's box is open")
        .type_text("/bug the door is stuck");
    harness.step();
    harness.key_press(egui::Key::Enter);
    run_until(&mut harness, "sent from chat", |h| sent(h) == 1);

    // The menu's Report a problem opens the window, which sends its kind and note.
    open_the_menu(&mut harness);
    tap(&mut harness, "Report a problem…");
    run_until(&mut harness, "opened the window", |h| {
        h.query_by_label("Report a problem").is_some()
    });
    harness.get_by_role(egui::accesskit::Role::ComboBox).click();
    harness.step();
    harness.step();
    tap(&mut harness, "The world looks wrong");
    let note = harness.get_by_role(egui::accesskit::Role::MultilineTextInput);
    note.focus();
    note.type_text("a tree floats");
    harness.step();
    tap(&mut harness, "Send");
    run_until(&mut harness, "sent from the window", |h| sent(h) == 2);
    assert!(
        harness.query_by_label("Report a problem").is_none(),
        "the window closes"
    );
    leave(&mut harness);

    let saves = Saves::open(worlds.saves(FIXTURE).unwrap()).unwrap();
    let reports = saves.reports().unwrap();
    let said: Vec<_> = reports
        .iter()
        .map(|r| (r.kind.as_str(), r.note.as_str()))
        .collect();
    assert_eq!(said, [("world", "a tree floats"), ("bug", "the door is stuck")]);
    let report = &reports[0];
    assert_eq!((report.player.as_str(), report.character), ("Nev", Some(id)));
    assert!(report.place.starts_with("main "), "{}", report.place);
    assert!(report.camera.starts_with("swung "), "{}", report.camera);
    drop(dir);
}

#[test]
fn a_world_built_twice_a_second_apart_is_the_same_release() {
    let first = testing::world_release(&mut warriors_at_sea()).hash;
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(testing::world_release(&mut warriors_at_sea()).hash, first);
}
