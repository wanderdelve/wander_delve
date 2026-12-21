# wander_delve

The game server for WanderDelve, a 3D MMO. It runs one Game or World package, keeps its characters in a SQLite file, and plays them over a WebSocket: movement on the world's real ground, paths, combat, mobs, death, experience, loot, gear and bags, NPCs and their shops, standing with factions, quests, professions: training, crafting, gathering, skinning and fishing, and playing together: chat, emotes, ignores, allies, friends, zones and parties that share loot, guilds, and mail.

It's a Rust port of the Go game server in `nevinera/delve`, and still growing toward all it does. The game app that plays it is starting here too: so far a window with its first screens.

## Build and test

You need [rustup](https://rustup.rs). It installs the version `rust-toolchain.toml` names.
`bin/check` needs two tools: `cargo install --locked cargo-nextest cargo-hakari`.
On Linux the game's sound needs ALSA's headers too: `sudo apt-get install libasound2-dev`.

```sh
cargo build
bin/check    # cargo fmt --check, cargo hakari's checks, cargo clippy --all-targets -D warnings, cargo check --workspace, cargo nextest run --all-targets
```

After changing a dependency, run `cargo hakari generate && cargo hakari manage-deps --yes`, or `bin/check` fails ([why](.agents/workflows.md#changing-dependencies)).

## Run

```sh
cargo run -p wanderdelve    # the game app
cargo run -p wanderdelve-server -- import-characters characters.jsonl --saves saves.sqlite
cargo run -p wanderdelve-server -- serve --world <World package> --packages <folder> --saves saves.sqlite --port 8090
```

See [.agents/workflows.md](.agents/workflows.md) for more, and [.agents/architecture.md](.agents/architecture.md) for how it's built.

## Layout

- `crates/`: the workspace's crates.
- `data/stock/`: the game's own data: the builtin abilities, class refs, gear rules, the person base, ground looks and effect textures.
- `stock/`: the source of the stock gameplay package, `stock-gameplay`: classes, origins, professions, items and creatures.
- `schema/`: the JSON Schemas for package records and assets and the game's messages.
- `testdata/`: fixture worlds and cases shared by several crates. A crate's own fixtures are in its `testdata/`.
- `scripts/`: tools that compare this server with the Go one.

## License

AGPL-3.0 or later. See [LICENSE](LICENSE).
