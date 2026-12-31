# Workflows

## Checks

```sh
bin/check
```

It runs `cargo fmt --check`, checks that `crates/workspace-hack` is up to date (below), then `cargo clippy --all-targets -- -D warnings`, `cargo check --workspace`, which builds the programs without the `testing` features so shipped code can't lean on them, and the tests with `cargo nextest run --all-targets`, as CI does on Linux, macOS and Windows. All of it has to pass before a commit. Nextest ([cargo-nextest](https://nexte.st), `cargo install cargo-nextest --locked`) runs every test however many fail, and stops any test past its limit (`.config/nextest.toml`), so a hung test fails rather than holding up the check. Unit tests sit beside the code. Most take well under a second, and they're reported slow past 5 s and stopped at two minutes. Integration tests, those that run a server, the whole app or every one of the stock packages' things, live in each crate's `tests/`, one binary a crate (`tests/integration/main.rs`), and are stopped at 300 s. A test that needs a crate's test helpers gets them from its `testing` module, behind the crate's `testing` feature. `bin/check --unit` runs only the unit tests. On a Mac, a test that does too much work fails, however fast it went: over 6 s of work for a unit test, 20 s for an integration test. Work is counted in instructions, which a busy machine barely changes (`bin/timed-test`). `bin/check` ends with the tests that ran long, each with its time, its work and the machine's load: make the `SLOW` ones do less, and leave the `slowed` ones, which a busy machine held up. `cargo test -p <crate>` runs one crate's tests.

## Changing dependencies

`crates/workspace-hack` is written by [cargo-hakari](https://docs.rs/cargo-hakari) (`cargo install cargo-hakari --locked`). It turns on the library features the whole workspace uses, and every crate depends on it, so building one crate with `-p` reuses the libraries the whole workspace's build made. No code uses it. After adding, removing or updating a dependency or its features, or adding a crate, run:

```sh
cargo hakari generate              # rewrites crates/workspace-hack/Cargo.toml
cargo hakari manage-deps --yes     # has every crate depend on it
```

`bin/check` and CI fail while either is out of date. Don't edit the generated part by hand. A conflict there in a merge is settled by running the two again. Its settings, with the platforms it covers, are in `.config/hakari.toml`.

## Running the app

```sh
cargo run -p wanderdelve
```

It opens a window on the start screen. `RUST_LOG` sets how much it logs (`info` by default). It keeps its files in the standard folder for the OS, such as `~/Library/Application Support/WanderDelve`; `--data-dir <folder>` or `WANDERDELVE_DATA_DIR` moves them, as for a portable install or a test. Play lists the Games in its `games/` folder, each with its World's cover; a Game's save file is in its folder. Enter plays the character picked alone, running the Game's World in the app, loaded from the releases it pins, on that save file. With no Games, Play is off.

The game's sounds and music, its scores and boss tracks, come from the stock-audio asset package, played through stock-soundfonts, the font. The cluster keeps them in its `packages/` folder as release zips. Ground paint's textures come from stock-grounds: `cargo run --release -p wanderdelve-render --bin stock-grounds -- <sources> <folder>` builds it from the textures' CC0 sources, which the cluster keeps in `research/ground-textures/sources`.

`--edit <folder>` opens the editor on the package source in that folder, at its only Land or the one `--land <key>` names. It shows the Land's terrain alone in 3D, and you in it, over your shoulder, walking, flying and turning with the keys it names; scrolled all the way in, you see from your own eyes. You fly faster the higher you are. A key pressed twice and held goes faster, and up or down so goes through whatever's there, into the rock too: there everything's dark but the ground overhead and the caves, drawn as outlines to show their whole shape. It has Undo, Redo and Save, which writes only what changed. A drag with the left button swings the camera round you, unless the tool works by dragging or the drag starts on something it moves, and with the right button it turns you too. The ground brushes run with the left button: raise, lower, smooth and flatten while it's held, a stroke undoing whole, and ramp by two clicks. The Ridge tool lays a ridge by clicks, one point each, till a right click or Escape: its ends sit on the ground and the points between rise 100 ft over it, with 60° sides. A click on a point selects it; dragging moves it, onto a neighbour takes it away, and a click on a crest adds a point there. A selected point's ring grows a crest from it, extending an end or branching, three crests at most to a point. A selected peak has a handle over it for its height and a pair of handles on each of its crests, at each side's foot, to steepen or soften that side there. The ridge's ground is raised again each time a handle's let go, and it becomes plain ground, one stroke to undo, on Done, another tool, a new ridge, undo or saving. The tools are in a panel down the right, grouped by what they're for: planning, shaping, caves, detail, building, mobs and quests, and review. Under them are the settings of the one chosen and how it works. Fill water floods still water from a click at the Level set, which starts 10 ft over the ground in the middle of the view, and Drain water takes away the water clicked. Valleys and Erode run `delvedit valleys` and `erode` over a polygon laid on the ground (`editor/polygon.rs`, for any tool that works on an area: a click lays a point, a point dragged moves, a press on an edge adds one there, and a right click or Escape takes back the last), or over the Whole Land, by an Amount, Erode in a Style too. A run goes on a thread of its own, with a progress bar and Stop, which puts the ground back; the ground's shown as it stands every few seconds, nothing else may change it till it's done, and it's one stroke to undo. Flow shows where water runs, as `map --flow` does, over the ground within 4,000 ft of where the view looks: each basin tinted, streams as blue ribbons wider the more drains, and pits red, worked out again on a thread of its own after each change. Biomes paints a biome on the Land's 64 ft squares, or None to give them back to their climate, sparse if ticked, with a brush while the left button's held, over a polygon laid as erosion's is, or as a fill from a click over the squares painted as that one is, kept to the slope, height or nearness to water ticked under Only where; the cells round what's painted are worked out again when the stroke ends, and the view draws each cell's biome, read from the Land's packages when it opens. Climates sets the Land's climate, opens a table of each climate's biome for each kind of ground to pick from the biomes tagged to fit, and adds an area of another climate over a polygon laid the same way, outlining the areas there are in their climates' colours, each with a button to take it away; a change to climates works the cells it reaches out again, outside undo. Paint paints a look on the ground while the left button's held, from a list with the looks of the biome under the cursor first, at the size and strength set, or with Erase takes painting by hand away; the view draws paint by hand, and the ground's own looks elsewhere. Grow fills a polygon laid the same way, or the region of the biome clicked, with what its biomes grow, as `delvedit fill` does, on a thread of its own with a progress bar, one stroke to undo; Regrow grows the last area again another way. The view draws the trees and objects placed on the Land, as they change. As any stroke reshapes the ground, the cells round it are worked out again, so ground nobody painted takes the biome its new shape calls for. The panel's foot says the ground's height and any water's level under the cursor. Their size, kept in feet, runs from a thirtieth to a third of the ground on screen. Ground steeper than the 50° walkable limit shows red, and the view has no fog unless it's asked for. Play-test saves, then plays the Land in the app among the packages in the data folder's `packages/`, as a throwaway character standing where you are, on a save file in memory. A dungeon's plays in a copy of it, at the lowest level it lets in, starting inside its first portal if you're flying.

`delvedit` is the editor on the command line, on package source in a folder. `cargo run -p wanderdelve-edit --bin delvedit -- --help` lists its commands, and each command's `--help` its options. The [edit-world](skills/edit-world/SKILL.md) skill says which to use for what and how to work safely, and the other [skills](../AGENTS.md#skills) build on it. Commands print JSON, save as they finish, and save nothing when they refuse. The checks exit 1 when something's wrong. A test parses every `delvedit` command the skills show in their shell examples, and another follows every link in `.agents/`, `docs/` and `AGENTS.md`, so change them along with the commands.

To look the screens over without a window, `cargo test -p wanderdelve-client -- --ignored pictures` draws each one on the GPU into `target/screens/`.

Tests that draw on the GPU are ignored, since CI has none: run `cargo test -p wanderdelve-render -- --include-ignored` after changing the renderer. Tests that reach outside this machine, the real mDNS round trip and the OS keychain, are ignored too: run `cargo test -p wanderdelve-client -- --ignored lan_tests keychain` after changing them.

To see how one object, building, template, creature or NPC looks, draw it with `delvedit picture`, straight from the package's source, so a changed definition shows with no compacting. `$W` is the source's folder, and `$P` the folder of installed packages:

```sh
delvedit picture $W object:barrel creature:wolf --person --out row.png --packages $P
delvedit picture $W template:camp --angles 4 --night --out camp.png --packages $P
```

They stand in a row on Build's lawn at true scale, and it prints how big each is in feet. An id from another package is `object:<slug>:<id>`, and `character:<file>` is a player character from a JSON look. `--angles N` puts N sides on one sheet, `--person` stands someone 6 ft tall by them, `--far` draws objects as from afar, `--pose` has units idle, walk, run, sneak, sit, busy using something or lie dead, and `--ref <image>` puts a picture beside the render to compare with. The package has to need stock-models for its creatures to have bodies.

To see what the renderer draws, give it a views file, the same JSON list the old repo's `bin/delvedit render` takes (`at`, `above`, `heading`, `tilt`, `fov`, `name`, in feet and degrees):

```sh
cargo run -p wanderdelve-render -- views <World package> views.json --packages <folder> --out target/views [--size 1280x720] [--no-fog]
```

`--continent` names the continent, or a dungeon by its id to draw inside it. `--settings` draws at other graphics settings than High's, as JSON, such as `'{"baked_ground": true, "render_scale": 0.35}'`. `--times` also says how long each view takes on the GPU: the whole frame as play draws it, then each part of it. Build with `--release` and give your screen's full size. In play, `WANDERDELVE_GPU_TIMES=1` logs the parts' times.

`--packages <folder>` (or `DELVE_PACKAGES`) draws the objects the world places from the packages in that folder, such as the cluster's `packages/`, which holds stock-objects. Play reads them from the same variable, or else the data folder's `packages/`, the newest release of each package there that the others accept. As it starts, the app copies into `packages/` the releases bundled beside it in `bundled/` (or `Resources/bundled/` in a macOS app, or the folder `DELVE_BUNDLED` names) that it hasn't got. A World no Game is made from yet gets a first Game in `games/`. A release of the same version as one a Game pins, as dev bundles make, takes its place in the Game. A newer version is only installed, and Play points to Manage to upgrade to it. Join downloads a Game server's packages you lack into `packages/` too, and Get a World downloads a published World with what it needs, or imports package zips you have, offering a Game of each new World and an upgrade of each Game they move on.

The app finds published Worlds through each package's registry, as `registries.json` at the top of this repo names them (`Sources` in `wanderdelve-game`'s `sources.rs`), or as the file `--sources <file>` (or `DELVE_SOURCES`) names, in the same shape. Get a World offers the newest of each World they list, and Manage offers a newer release of a Game's World than any installed, to download and then upgrade to. `cargo run --release -p wanderdelve-server -- publish <folder of release zips> <out folder>` lays out a folder of releases with an `index.json`, for a plain web server.

`--beside <old repo>` (or `DELVE_RAILS_REPO`) draws the same views with the old client's `bin/delvedit render` too, in a headless browser, and saves each pair as `<name>.beside.png`, ours on the left. That's how the renderer's look is checked against the old client's.

## Building for Android

```sh
WD_BUNDLED=<folder of release zips> bin/android-apk <out.apk>
```

It builds the app for 64-bit ARM phones with Android 11 or later, and signs it. It's the `android` profile, without Build: that's the `editor` feature of `wanderdelve-client` and `wanderdelve`, on unless it's turned off. It doesn't need a phone attached. Without `WD_BUNDLED` the APK holds no packages, and the app offers to download a World when it has none. The releases in `WD_BUNDLED` go in the APK, and the app installs them when it first opens, making a Game of each World.

The only Java in the app is `GameActivity`, over the OS's native activity, which `bin/android-apk` compiles too. It's for what only an activity's told, such as the files picked.

It needs a JDK, Rust's target (`rustup target add aarch64-linux-android`), and the Android SDK in `ANDROID_HOME` (`~/Library/Android/sdk` by default) with a platform, build-tools and the NDK, from its `sdkmanager`.

It signs with the key in `WD_KEYSTORE`, `~/.config/wanderdelve/android-trial.jks` by default, and makes one there if there's none. Android installs an update only over an app signed with the same key, so keep the key and its password file, and never commit them.

With Options' Frame rate and Measure on, a line at the top of the screen shows the frame rate, what the slowest frame took and the memory in use. Tapping it shares the log. After a crash, the next start shows what went wrong, with a button to share it. The app has no names in it, so `bin/android-names <out>.names <report>` says what each step of a crash was, with the file `bin/android-apk` left beside that build's APK: keep it as long as the APK's in use. In a World, Measure beside it finds what's slow: for a minute or two it draws the view at a few settings, then without each part in turn, and shares how long a frame took each way. Stand still meanwhile. They show on a desktop too, where the results go to the log, and `WANDERDELVE_READOUT=1` shows them whatever Options says.

## Releasing the app

```sh
bin/release v<version> [--publish <notes.md>]
```

It builds the app at the version in `crates/wanderdelve/Cargo.toml` into `target/release-builds/v<version>/`: a `.dmg` with one Mac app for Apple silicon and Intel, signed ad hoc so macOS offers Open Anyway; the Android APK; and a `.tar.gz` of `wanderdelve-server` for x86_64 Linux, to host a Game on, with a README on starting one. None holds packages: the app downloads what a World needs. Bump the version first.

The server is cross-built with `cargo zigbuild` against glibc 2.35, and needs `zig`, `cargo-zigbuild` and the `x86_64-unknown-linux-gnu` target. The Linux app stays out of releases until it's been tried on Linux. `bin/linux-app` cross-builds it on the Mac with `cargo zigbuild`, against glibc 2.35. It links ALSA and libdbus from Ubuntu 22.04's packages, which it fetches once into `target/linux-sysroot` and checks by hash. It also needs `zstd`. The Mac app needs `cargo-packager` and both Mac targets.

`--publish` needs a clean tree. It tags HEAD `v<version>`, pushes the tag, and makes a GitHub pre-release of it with the builds and the notes. The APK's names, for reading its crashes, stay in `target/release-builds/android-v<version>.names`. Publishing pushes, so ask first.

## Running the server

Export the characters, import them into a save file, and serve a World package's folder or release, with the packages it needs:

```sh
cargo run -p wanderdelve-server -- import-characters characters.jsonl --saves tmp/saves.sqlite
cargo run -p wanderdelve-server -- serve --world <World package> --packages <folder> --saves tmp/saves.sqlite --port <port>
```

A World package plays the same way, from its source folder or its release zip, among only the packages in `--packages` it needs (`PackageSet::among`). A Game plays with `serve --game games/<name> --hostname <name> [--packages <folder>]`, its save in its folder and its packages by default in the `packages/` beside `games/`. Serving a Game over TLS needs `--hostname` (or `DELVE_HOSTNAME`), the name friends reach the server by, which its invites carry. An agent serving a Game passes the machine's IP address, or `127.0.0.1` for one only it plays on. `--no-tls` and `--world` runs don't need it. Check a package and build its release with `cargo run --release -p wanderdelve-server -- compact <source folder> <out folder> [--packages <folder>]`: it prints every problem it finds, with where, and builds nothing till there are none. Turn a release back into its source with `cargo run --release -p wanderdelve-server -- unpack <release zip> <out folder>`.

On a server without the app, such as a VPS reached over SSH, the `game` command does what Manage does, in the data folder `--root` names (by default the current one), holding `games/` and `packages/`. It changes a Game only while it's stopped, and leaves deleting one to Manage:

```sh
wanderdelve-server game list                              # each Game, running or stopped, its World, missing packages
wanderdelve-server game new "Our world" --world <slug or release zip>   # refused, saying which, if the packages don't fit together
wanderdelve-server game show <game>                       # a Game's pinned packages, installed or missing
wanderdelve-server game upgrade <game> [--yes]            # says what moving it to the newest installed World does, and with --yes does it
wanderdelve-server game supply <game> <release zip>       # installs one of its missing packages
wanderdelve-server game export <game> <zip>               # the Game and every package it uses, as one zip
wanderdelve-server game import <zip>                      # unpacks an export, never over a Game that's there
wanderdelve-server game warm <game>                       # makes every plate's navmesh into the cache, so play never waits
wanderdelve-server game state <game>                      # running, stopping, stopped or starting, on its server
wanderdelve-server game stop <game> [--in <secs>]         # warns everyone playing (60 s by default), then stops it
wanderdelve-server game start <game>                      # reads it afresh and runs it again
```

A Game stays on the packages it was made with till it's upgraded, with `game upgrade` or Manage's Upgrade. That moves it to the newest installed version of its World and of each package that needs, so a Land's new release reaches it even when its World hasn't changed. A Game in an older format has `game upgrade` bring it to this app's formats first, in the same run. First it says what it would do to the characters, worked out on a copy of the save; `--yes`, or Manage's confirm, does it. Its save is matched against the new World: what the World no longer has is set aside in the save's `hidden` table, and comes back once a later release has it again; each package's `upgrades` records newer than the release the Game had turn old ids into what replaced them; talent picks that don't fit are dropped, bar buttons for what's gone are emptied, and characters where the World has no place go home. The save notes the release it was matched against, and a server refuses a save matched against another release than its Game's, saying to upgrade it. It's refused if the packages don't fit together or the world they make doesn't load. A copy of the Game's `game.toml` and save as they were goes in its `before-upgrade/`, in place of the last one: to go back, stop the Game, delete its `save.sqlite-wal` and `save.sqlite-shm` if they're there, and put both files back.

To move a Game to a server, export it (Manage's Export…, or `game export`), copy the zip over, and run `serve --export <zip> [--root <data folder>]`. The first run unpacks it into the data folder and serves it. Later runs serve the Game it unpacked as it is, so a restart keeps its save. The export leaves out what belongs to the machine it came from: the Game's lock, its `admin.json` and the app's `you.toml`. Its save carries the Game's admins and its TLS certificate.

A Game's server keeps listening while its Game's stopped, and lets go of the Game's lock, so the commands above and Manage can change it. Starting reads the Game and its packages again. `stop` and `start` reach the server through admin routes it serves to its own machine alone, on a port and with a token it writes into the Game's `admin.json`, which only the folder's owner can read. SIGTERM and Ctrl-C still end the server itself. Over TLS, the server's own port serves the same routes to the Game's admins (`players admin`), who log in with their name and password whatever the Game's joining mode. After 5 failed logins in a row a name waits 30 seconds before its next try, doubling with each failure up to 15 minutes. While the Game's stopped, those routes also manage it as the app's Manage does a Game on its machine, take a release of up to 256 MB for one of its missing packages (`POST /admin/packages`), checked by its hash as any install is, and make an invite (`POST /admin/invites`), whose link carries the server's `--hostname` and port, and the app's Manage lists a saved server's Game where your remembered login is an admin's. A player who gives their right password but isn't an admin hears so, and isn't made to wait. With `--no-tls` admins manage only from the server's own machine.

`players` does what Manage's Users and characters tab does, on a stopped Game in the same data folder:

```sh
wanderdelve-server players list <game>                         # how players join, each player with their marks, and the invites
wanderdelve-server players characters <game> <player>          # each character with its number
wanderdelve-server players ban|unban|delete|restore|reset-password <game> <player>
wanderdelve-server players delete-character|restore-character <game> <number>
wanderdelve-server players admin <game> <player>             # adds them if new; makes up a password and prints it if they have none, or takes --password
wanderdelve-server players unadmin <game> <player>
wanderdelve-server players joining <game> trusted
wanderdelve-server players joining <game> open                 # makes up a shared password and prints it, or takes --shared-password
wanderdelve-server players joining <game> invite               # newcomers join with an invite's code
wanderdelve-server players revoke-invite <game> <invite>       # takes back one not yet claimed; a claimed one's player is banned instead
```

What's slow to derive from a Game's ground, each plate's navmesh, is kept in the data folder's `cache/derived`, keyed by the hashes of the releases the Game pins and by the version of how it's derived (`wanderdelve_ground::derived`). The app and `serve --game` read it and add to it as they play, and clean it as they start: they take away what no Game in `games/` needs, what's derived at an old version, and past 2 GB the least recently used. Options' Storage clears it in the app; `wanderdelve-server cache size|clean|clear` on a server. Clearing it is always safe. When how plate meshes are made changes, `a_change_to_plate_meshes_bumps_their_version` fails until `derived::PLATE_MESH`'s version goes up.

`logins`, `password` and `invite` work on a save file (`--saves`), for a server run with `--world`.

The export comes from Rails, in the old repo: `bin/rails 'native:export_characters[owner/repo,tmp/characters.jsonl]'`.

`serve` listens on `127.0.0.1` unless `--host` says otherwise, since while logins are trusted, anyone who can reach it can play as anyone. Set how players log in while it's stopped:

```sh
cargo run -p wanderdelve-server -- logins --saves tmp/saves.sqlite --mode open    # asks for the shared password, or reads WANDERDELVE_SHARED_PASSWORD
cargo run -p wanderdelve-server -- logins --saves tmp/saves.sqlite --mode invite
cargo run -p wanderdelve-server -- invite --saves tmp/saves.sqlite --address <host:port>
cargo run -p wanderdelve-server -- password --saves tmp/saves.sqlite --player <name>   # makes one up and prints it, or takes --password
```

On a trusted server a player can give a password, and their name needs it from then on. Switching to open or invite locks those who never did: warn players to set one first, and give the rest one with `password`.

The server speaks TLS with its own certificate, made the first time and kept in the save file. It logs the start of the certificate's fingerprint as it starts, and `invite` puts the whole of it in the invite. Listening beyond this machine (`--host 0.0.0.0`), the server announces itself on the local network and logs the addresses players can type; `--no-announce` keeps it quiet. It hands out its world to players who lack it unless given `--no-downloads`; keep the save file outside the world's folder, since the world's files are hashed. `--no-tls` serves plain HTTP and WebSockets instead, for the browser client and the load test, which don't speak TLS to it.

Join asks your name and password on such a server, and on an open one the server's password the first time; `--password` and `--shared-password` (or `WANDERDELVE_PASSWORD` and `WANDERDELVE_SHARED_PASSWORD`) fill them in. An invite pasted into Connect to address fills in its code and trusts the server's certificate. The browser client logs in by name, so it plays only on a trusted server. Its port is `--port`, or `DELVE_GAME_PORT`, 8090 by default, which an address typed in the app without a port goes to.

To play it in the app, serve a Game (`serve --game`), and open Join. A server running a World from its folder can't be joined. It lists the servers on the network, the ones saved in `servers.toml`, and any typed in with Connect to address. `--server 127.0.0.1:<port>` (or `WANDERDELVE_SERVER`) lists and picks that one. Join checks that you have the releases the server runs, by their hashes, and then lists your characters on the server, to Enter or make another.

To play it in the browser, you need the old repo: start its Rails with `DELVE_LOCAL_WORLD` set to the same world's folder and open `/play-local?name=<character>&port=<port>`, with the server started with `--no-tls`. The port defaults to `DELVE_NATIVE_PORT`, or the one after `DELVE_GAME_PORT`. The page reads the world's files from the folder through Rails and keeps nothing it changes (keys, the chat filter).

`wanderdelve-bot` plays one of your characters on a server as a bot, logging in as the app does, with any of `wanderdelve-bots`' strategies: null, follow, chat, fight, or route, which walks a list of points. It reads the world from `--world`, or the app's copy of the one the server runs. `--help` lists its options:

```sh
cargo run -p wanderdelve-client --bin wanderdelve-bot -- --server localhost:<port> --player Nev \
  --strategy route --config '{"to": [[300, 60], [320, 80]], "loop": true}'
```

## Schemas

After a schema in `schema/` changes, run `cargo run -p wanderdelve-codegen` to rewrite `wanderdelve-protocol`'s types. `wanderdelve-codegen`'s test fails while they're stale. If the class schema changes, `wanderdelve-rules`' `class_refs_are_current` fails until `data/stock/class-refs.json` is rewritten from it.

## Changing the package format

The package format's version is `FORMAT` in `wanderdelve-source`, `major.minor`. What defines it is the record schemas in `schema/` (less their descriptions), the tables of a release's records file and the manifest's fields. `the_format_moves_with_what_defines_it` fails when any of that changes and `FORMAT` hasn't moved.

- A change that only adds, such as a new field, record kind or table, bumps the minor. Older releases read as they are.
- A change that renames, takes away or changes the meaning of something bumps the major. It ships with a step in `wanderdelve-formats` (`steps.rs`) from the major before, kept for good. The step reads the release raw and keeps its own types for what it changes, never the app's.
- Package sources aren't upgraded by a step. Till every package repo has moved, have `Manifest::read` read a source of the major before as the new one, refusing one that holds what the new major took away, and release each repo's packages in the new format; then take that out. The 2.0 move did it so in #745.
- A new major needs its fixture in `testdata/formats/`, named for its format. `cargo test -p wanderdelve-formats --test fixtures -- --ignored` writes it. A fixture is never changed once written.
- Then set `FORMAT_HASH` to the new format and the hash the test gives.
- Any bump, minor or major, bumps `PROTOCOL_VERSION` too, so apps on different formats don't join each other. `the_protocol_moves_with_the_package_format` checks it, and fails on any bump of either till its `FORMAT_PROTOCOL` is set to the new pair.
- The commit says plainly what changed, from what to what.

A Game's `game.toml` has a format of its own, `GAME_FORMAT` in `wanderdelve-formats`, a whole number. `the_game_file_format_moves_with_its_fields` fails when its fields change and it hasn't moved. Each new format ships with a step from the one before (`game_file.rs`) and a fixture `testdata/games/<format>.toml`, kept for good.

A save grows by migrations in `wanderdelve-saves`, each kept for good. A new save gets them all as it's made, but an older one isn't opened till Manage upgrades it (`Saves::upgrade`). A new migration needs its version's fixture in `testdata/saves/`, which `cargo test -p wanderdelve-saves fixture_tests -- --ignored` writes, and `this_save_version_has_a_fixture` fails without it. A fixture is never changed once written.

## Simulating damage

`cargo run -p wanderdelve-combat --bin wanderdelve-sim -- config.json` works out a class's damage on the native combat engine. It reads the Go server's `cmd/sim` config, and rolls the same dice. `--help` lists its options.

`scripts/sim-compare.py` holds it to the Go server's sim: for every Go-era class kept in `crates/wanderdelve-combat/testdata/go-classes`, each specialization and rotation, at each level asked for, it runs both with the same setup and seeds and compares their damage a second. It builds Go's sim from the old repo, so it needs `DELVE_GO_REPO` set to a checkout of `nevinera/delve`, and skips without it:

```sh
DELVE_GO_REPO=~/src/nev/delve scripts/sim-compare.py [--levels 10,30,60] [--runs 4x60s] [--class knight] [--details]
```

`stock_rotations_do_what_gos_sim_does`, in `wanderdelve-combat`, checks three rotations against numbers stored from Go's sim, so it runs without the old repo.

## Simulating play

`wanderdelve-sim` plays whole fights headless, with bots on the game itself. Each command's `--help` lists its options:

```sh
cargo run --release -p wanderdelve-sim --bin wanderdelve-botsim -- --runs 50 setup.json   # spreads, comparisons, sweeps, weights
cargo run --release -p wanderdelve-sim --bin wanderdelve-fight -- --world WORLD            # the stock group fights in fights/
cargo run --release -p wanderdelve-sim --bin wanderdelve-balance -- --world WORLD           # the balance matrix, diffed against the last run
cargo run --release -p wanderdelve-sim --bin wanderdelve-sweep -- --world WORLD             # ranks each damage specialization's rotations (class-sweeps.md)
cargo run --release -p wanderdelve-sim --bin wanderdelve-combatcompare -- --log combat.jsonl --world WORLD
```

A World offers another package's classes only when its settings list them in `classes`.
