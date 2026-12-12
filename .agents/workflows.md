# Workflows

## Checks

```sh
bin/check
```

It runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, then the tests with `cargo nextest run --all-targets`, as CI does on Linux, macOS and Windows. All of it has to pass before a commit. Nextest ([cargo-nextest](https://nexte.st), `cargo install cargo-nextest --locked`) runs every test however many fail, and stops any test past its limit (`.config/nextest.toml`), so a hung test fails rather than holding up the check. Unit tests sit beside the code and are stopped at 10 s, though most take well under a second. Integration tests, those that run a server, the whole app or every one of the stock packages' things, live in each crate's `tests/`, one binary a crate (`tests/integration/main.rs`), and are stopped at 300 s. A test that needs a crate's test helpers gets them from its `testing` module, behind the crate's `testing` feature. `bin/check --unit` runs only the unit tests. `cargo test -p <crate>` runs one crate's tests.

## Running the app

```sh
cargo run -p wanderdelve
```

It opens a window on the start screen. `RUST_LOG` sets how much it logs (`info` by default). It keeps its files in the standard folder for the OS, such as `~/Library/Application Support/WanderDelve`; `--data-dir <folder>` or `WANDERDELVE_DATA_DIR` moves them, as for a portable install or a test. Play lists the Games in its `games/` folder, each with its World's cover; a Game's save file is in its folder. Enter plays the character picked alone, running the Game's World in the app, loaded from the releases it pins, on that save file. With no Games, Play is off.

The game's sounds come from the stock-sounds asset package, and its music from stock-music, its scores and boss tracks, and stock-soundfonts, the font they play through. The cluster keeps them in its `packages/` folder as release zips. Ground paint's textures come from stock-grounds: `cargo run --release -p wanderdelve-render --bin stock-grounds -- <sources> <folder>` builds it from the textures' CC0 sources, which the cluster keeps in `research/ground-textures/sources`.

`--edit <folder>` opens the editor on the package source in that folder, at its only Land or the one `--land <key>` names. It shows the Land's terrain alone in 3D, to fly over with the keys it names, with Undo, Redo and Save, which writes only what changed. The ground brushes run with the left button: raise, lower, smooth and flatten while it's held, a stroke undoing whole, and ramp by two clicks. The Ridge tool lays a ridge by clicks, one point each, till a right click or Escape: its ends sit on the ground and the points between rise 100 ft over it, with 60° sides. A click on a point selects it; dragging moves it, onto a neighbour takes it away, and a click on a crest adds a point there. A selected point's ring grows a crest from it, extending an end or branching, three crests at most to a point. A selected peak has a handle over it for its height and a pair of handles on each of its crests, at each side's foot, to steepen or soften that side there. The ridge's ground is raised again each time a handle's let go, and it becomes plain ground, one stroke to undo, on Done, another tool, a new ridge, undo or saving. A pane in the view's lower right says how the tool works. Fill water floods still water from a click at the Level set, which starts 10 ft over the ground in the middle of the view, and Drain water takes away the water clicked. Valleys and Erode run `delvedit valleys` and `erode` over a polygon laid on the ground (`editor/polygon.rs`, for any tool that works on an area: a click lays a point, a point dragged moves, a press on an edge adds one there, and a right click or Escape takes back the last), or over the Whole Land, by an Amount, Erode in a Style too. A run goes on a thread of its own, with a progress bar and Stop, which puts the ground back; the ground's shown as it stands every few seconds, nothing else may change it till it's done, and it's one stroke to undo. Flow shows where water runs, as `map --flow` does, over the ground within 4,000 ft of where the view looks: each basin tinted, streams as blue ribbons wider the more drains, and pits red, worked out again on a thread of its own after each change. Biomes paints a biome on the Land's 64 ft squares, or None to give them back to their climate, sparse if ticked, with a brush while the left button's held, over a polygon laid as erosion's is, or as a fill from a click over the squares painted as that one is, kept to the slope, height or nearness to water ticked under Only where; the cells round what's painted are worked out again when the stroke ends, and the view draws each cell's biome, read from the Land's packages when it opens. Climates sets the Land's climate, opens a table of each climate's biome for each kind of ground to pick from the biomes tagged to fit, and adds an area of another climate over a polygon laid the same way, outlining the areas there are in their climates' colours, each with a button to take it away; a change to climates works the cells it reaches out again, outside undo. Paint paints a look on the ground while the left button's held, from a list with the looks of the biome under the cursor first, at the size and strength set, or with Erase takes painting by hand away; the view draws paint by hand, and the ground's own looks elsewhere. Grow fills a polygon laid the same way, or the region of the biome clicked, with what its biomes grow, as `delvedit fill` does, on a thread of its own with a progress bar, one stroke to undo; Regrow grows the last area again another way. The view draws the trees and objects placed on the Land, as they change. As any stroke reshapes the ground, the cells round it are worked out again, so ground nobody painted takes the biome its new shape calls for. The tools row says the ground's height and any water's level under the cursor. Their size, kept in feet, runs from a thirtieth to a third of the ground on screen. Ground steeper than the 50° walkable limit shows red, and the view has no fog unless it's asked for. Play-test saves, then plays the Land in the app among the packages in the data folder's `packages/`, as a throwaway character standing under the camera, on a save file in memory.

`delvedit` is the editor on the command line, on package source in a folder; `cargo run -p wanderdelve-edit --bin delvedit -- --help` lists its commands. `get <folder> [kind] [id] [--land KEY]` prints what the package holds as JSON: the kinds it and its Lands hold, a kind's ids, a record, its manifest (`package`) or a Land's settings (`land`). `validate <folder> [--packages <folder>]` checks it as the compactor does and prints its problems, exiting 1 when there are any. `render <folder> <views.json> --out <folder> [--land KEY] [--size WxH] [--no-fog] [--night] [--packages <folder>]` draws views of a Land into PNGs, as the renderer's views tool does. `map <folder> --from X,Z --to X,Z --out <file> [--ft-per-px N] [--land KEY] [--flow]` draws a top-down map of an area: dry ground coloured by height and hill-shaded from the northwest, water blue, darker deeper. `--flow` routes water over the whole Land on 32 ft cells and draws it over the map: each basin draining a million square feet or more tinted its own colour, streams as blue lines, wider the more drains, and pits 4 ft deep or more as red dots, and says how many basins and pits there are. `details <folder> --at X,Z --radius FT [--land KEY] [--packages DIR]` prints, as JSON nearest first, what's within a mile at most of a point as the game reads it: the ground, zones and locations, trees and objects placed in tiles, structures, slabs, creatures and NPCs, gathering points, graveyards and spawns, cave entrances, and other records with a place or an area. The ground brushes change a Land and save it: `raise` and `lower` (`--at X,Z --radius FT --height FT`), `smooth` (`--share 0-1`), `flatten` (`--to FT`) and `ramp` (`--from X,Z --to X,Z --width FT [--from-height] [--to-height]`). `ridge <folder> --point X,Z --point X,Z,HEIGHT[,LEFT,RIGHT[,FROM_LEFT,FROM_RIGHT]][:N] ... [--roughness 0-10] [--seed N]` raises a ridge, a tree of crests: each point joins the one before it, or point N with `:N`, three crests at most meeting at a point. The angles after a point are its crest's sides' at that point and at the point it joins, looking from there; an end leaves its height empty to give them (`X,Z,,LEFT,RIGHT`). Its ends, the points only one other joins, sit on the ground, and every other point's height above sea level has to be above the ground there. Each side falls at its angle, 60° unless given and turning from one end of a crest to the other, until it meets the ground; the higher wins where it meets other ground, so crossing ridges merge. Roughness makes each crest jagged: split into sections near 200 ft long, each joint pulled down by a random share of the crest's height above the ground, up to that percent, never at the points. `water fill <folder> --at X,Z --level FT [--kind lake|pond|swamp]` floods still water out from a point over the ground joined to it below the level, refusing water that would spill off the ground, spread more than a mile, or share a 64 ft square with water at another level; `water drain <folder> --at X,Z` takes away the water joined to a point. `erode <folder> (--area X,Z --area X,Z ... | --all) [--amount STEPS] [--style mountains|hills]` erodes an area, or all the Land's dry ground: drops of rain wear rills, then running water cuts valleys that join downhill and creep rounds them. Each step is a storm, mostly weak and now and then several times the average, raining harder in some places than others. Water's way down is drawn among the lower neighbours, likelier the steeper, so streams follow the slope rather than running straight along the grid. Rock's hardness varies by place at two scales, in thick layers tilted and folded differently from place to place. Hard rock stands steeper, up to cliffs, and creeps slower. The change eases in over 200 ft inside the area's edge and the sea left. Only the ground's sea water counts as sea: low ground it doesn't cover erodes, and water pools in it and spills on. Ground the run cuts under the sea's level that the sea reaches becomes sea, in the same undo step, so river mouths can drown into inlets; ground that was already under it stays land. It works on 16 ft cells, each drainage basin on its own thread: a whole continent takes about half a minute and 3.5 GB. It says how far along it is on stderr. `valleys <folder> (--area X,Z ... | --all) [--amount STEPS]` carves the main valleys, about 1,000 to 3,000 ft across, with ridges between, on 128 ft cells, and gives the ground that surface softened and pushed about a little, so its valleys wind rather than running straight along its cells and its smaller shapes go: run `erode` after it for the gullies and rills. A whole continent takes about 5 seconds. `biome paint <folder> (--biome NAME [--sparse] | --erase) (--at X,Z --radius FT | --area X,Z ... | --fill X,Z) [--slope MIN,MAX] [--height MIN,MAX] [--near-water FT | --far-from-water FT] [--packages DIR]` paints a biome on the Land's 64 ft squares, or takes it away, in a circle, an outline, or a fill over the squares painted as the one at a point is, jumping gaps of a square or two, kept to ground of that slope, height or nearness to water, and works the cells within reach out again: painted biomes meet in wide borders that wobble and interleave in fingers, as the old browser editor works them out, cell for cell. Ground nobody painted takes its climate's biome for its kind of ground, flat, steep, wet, shore or high, with narrow borders that keep it on that ground. `biome bake <folder>` works every cell out again, about 3 seconds for a continent: the ground commands leave the cells as they were, so run it after them. `climate show <folder>` prints the Land's climate, its areas of other climates, and each climate's biome for each kind of ground with the biomes tagged to fit; `climate set --climate cold|temperate|hot|dry`, `climate pick --climate C --kind K --biome NAME`, `climate area --climate C --area X,Z ...` and `climate remove --id ID` change them, working the cells they reach out again. Reading a Land's biomes picks one for each climate and kind that has none, at random among those that fit, and saving keeps it. `paint <folder> (--look NAME | --erase) (--at X,Z --radius FT | --area X,Z ...) [--strength 0-1] [--fade FT] [--packages DIR]` paints a look from `grounds.json`, such as grass, rock or sand, on the ground, or takes painting by hand away, as the old browser editor's paint brush did: every 8 ft at the chunks' points, and in 2 ft blend maps for detail finer than a cell. Ground nobody painted shows the look its biome gives its kind of ground, so a square painted back to that is left unpainted. `fill <folder> (--area X,Z ... | --biome-at X,Z) [--seed N] [--packages DIR]` fills an outline, or the region of the biome at a point (its 64 ft chunks joined to the one there, across gaps of a chunk, as far as 4 miles across round it; an outline may be no wider), with what its biomes grow, as the old browser editor's scatter fill did: each biome's `scatters` place their objects at random, an object to each spacing square on average, by bands of slope, height over the valley floor, nearness to water, the biome's edge and cliffs, and sub-biome shares, big things first, their footprints never overlapping. What the editor placed there before goes, what was placed by hand stays, and the same area, biomes and seed give the same layout. It keeps off ground the Land hasn't, but not yet off structures, slabs or roads. `clear-scatter <folder> --at X,Z [--radius FT] [--trees-only | --objects-only]` takes away what stands within a radius, or the nearest within 4 ft. `run <folder> <ops.json>` runs a JSON list of these, each with `op` (`raise`, `lower`, `smooth`, `flatten`, `ramp`, `ridge`, `erode`, `valleys`, `fill` or `drain`) and the same options in snake case, checking them all first. `check steepness --at X,Z --radius FT` lists cells steeper than the 50° walkable limit, and `check heights X,Z...` gives the ground's height and any water at points.

To look the screens over without a window, `cargo test -p wanderdelve-client -- --ignored pictures` draws each one on the GPU into `target/screens/`.

Tests that draw on the GPU are ignored, since CI has none: run `cargo test -p wanderdelve-render -- --include-ignored` after changing the renderer. Tests that reach outside this machine, the real mDNS round trip and the OS keychain, are ignored too: run `cargo test -p wanderdelve-client -- --ignored lan_tests keychain` after changing them.

To see what the renderer draws, give it a views file, the same JSON list the old repo's `bin/delvedit render` takes (`at`, `above`, `heading`, `tilt`, `fov`, `name`, in feet and degrees):

```sh
cargo run -p wanderdelve-render -- views <World package> views.json --packages <folder> --out target/views [--size 1280x720] [--no-fog]
```

`--packages <folder>` (or `DELVE_PACKAGES`) draws the objects the world places from the packages in that folder, such as the cluster's `packages/`, which holds stock-objects and stock-trees. Play reads them from the same variable, or else the data folder's `packages/`, the newest release of each package there that the others accept. As it starts, the app copies into `packages/` the releases bundled beside it in `bundled/` (or `Resources/bundled/` in a macOS app, or the folder `DELVE_BUNDLED` names) that it hasn't got. A World no Game is made from yet gets a first Game in `games/`. A release of the same version as one a Game pins, as dev bundles make, takes its place in the Game. A newer version is only installed, and Play points to Manage to upgrade to it. Join downloads a Game server's packages you lack into `packages/` too.

`--beside <old repo>` (or `DELVE_RAILS_REPO`) draws the same views with the old client's `bin/delvedit render` too, in a headless browser, and saves each pair as `<name>.beside.png`, ours on the left. That's how the renderer's look is checked against the old client's.

## Running the server

Export the characters, import them into a save file, and serve a World package's folder or release, with the packages it needs:

```sh
cargo run -p wanderdelve-server -- import-characters characters.jsonl --saves tmp/saves.sqlite
cargo run -p wanderdelve-server -- serve --world <World package> --packages <folder> --saves tmp/saves.sqlite --port <port>
```

A World package plays the same way, from its source folder or its release zip, among only the packages in `--packages` it needs (`PackageSet::among`). A Game plays with `serve --game games/<name> --hostname <name> [--packages <folder>]`, its save in its folder and its packages by default in the `packages/` beside `games/`. Serving a Game over TLS needs `--hostname` (or `DELVE_HOSTNAME`), the name friends reach the server by, which its invites carry. An agent serving a Game passes the machine's IP address, or `127.0.0.1` for one only it plays on. `--no-tls` and `--world` runs don't need it. Check a package and build its release with `cargo run --release -p wanderdelve-server -- compact <source folder> <out folder> [--packages <folder>]`: it prints every problem it finds, with where, and builds nothing till there are none. Turn a release back into its source with `cargo run --release -p wanderdelve-server -- unpack <release zip> <out folder>`.

On a server without the app, such as a VPS reached over SSH, the `game` command does what Manage does, in the data folder `--root` names (by default the current one), holding `games/` and `packages/`. It changes a Game only while it's stopped:

```sh
wanderdelve-server game list                              # each Game, running or stopped, its World, missing packages
wanderdelve-server game new "Our world" --world <slug or release zip>
wanderdelve-server game show <game>                       # a Game's pinned packages, installed or missing
wanderdelve-server game supply <game> <release zip>       # installs one of its missing packages
wanderdelve-server game export <game> <zip>               # the Game and every package it uses, as one zip
wanderdelve-server game import <zip>                      # unpacks an export, never over a Game that's there
wanderdelve-server game warm <game>                       # makes every plate's navmesh into the cache, so play never waits
wanderdelve-server game state <game>                      # running, stopping, stopped or starting, on its server
wanderdelve-server game stop <game> [--in <secs>]         # warns everyone playing (60 s by default), then stops it
wanderdelve-server game start <game>                      # reads it afresh and runs it again
```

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

Join asks your name and password on such a server, and on an open one the server's password the first time; `--password` and `--shared-password` (or `WANDERDELVE_PASSWORD` and `WANDERDELVE_SHARED_PASSWORD`) fill them in. An invite pasted into Connect to address fills in its code and trusts the server's certificate. The browser client logs in by name, so it plays only on a trusted server. Its port is `--port`, or `DELVE_GAME_PORT`.

To play it in the app, serve a Game (`serve --game`), and open Join. A server running a World from its folder can't be joined. It lists the servers on the network, the ones saved in `servers.toml`, and any typed in with Connect to address. `--server 127.0.0.1:<port>` (or `WANDERDELVE_SERVER`) lists and picks that one. Join checks that you have the releases the server runs, by their hashes, and then lists your characters on the server, to Enter or make another.

To play it in the browser, you need the old repo: start its Rails with `DELVE_LOCAL_WORLD` set to the same world's folder and open `/play-local?name=<character>&port=<port>`, with the server started with `--no-tls`. The port defaults to `DELVE_NATIVE_PORT`, or the one after `DELVE_GAME_PORT`. The page reads the world's files from the folder through Rails and keeps nothing it changes (keys, the chat filter).

`wanderdelve-bot` plays one of your characters on a server as a bot, logging in as the app does, with any of `wanderdelve-bots`' strategies: null, follow, chat, fight, or route, which walks a list of points. It reads the world from `--world`, or the app's copy of the one the server runs. `--help` lists its options:

```sh
cargo run -p wanderdelve-client --bin wanderdelve-bot -- --server localhost:<port> --player Nev \
  --strategy route --config '{"to": [[300, 60], [320, 80]], "loop": true}'
```

## Schemas

After a schema in `schema/` changes, run `cargo run -p wanderdelve-codegen` to rewrite `wanderdelve-protocol`'s types. `wanderdelve-codegen`'s test fails while they're stale. If the class schema changes, `wanderdelve-rules`' `class_refs_are_current` fails until `data/stock/class-refs.json` is rewritten from it.

## Simulating damage

`cargo run -p wanderdelve-combat --bin wanderdelve-sim -- config.json` works out a class's damage on the native combat engine. It reads the Go server's `cmd/sim` config, and rolls the same dice. `--help` lists its options.

`scripts/sim-compare.py` holds it to the Go server's sim: for every stock class, specialization and rotation, at each level asked for, it runs both with the same setup and seeds and compares their damage a second. It builds Go's sim from the old repo, so it needs `DELVE_GO_REPO` set to a checkout of `nevinera/delve`, and skips without it:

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
cargo run --release -p wanderdelve-sim --bin wanderdelve-combatcompare -- --log combat.jsonl --world WORLD
```

A world offers the stock classes only when its `world.json` names them in `stockClasses`.
