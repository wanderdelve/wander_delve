# WanderDelve's game server

The game server for WanderDelve, a 3D MMO in tiled, height-mapped worlds. It's a Rust port of the Go game server in `nevinera/delve`, run on one Game or World package, with its characters in a SQLite save file. It grows slice by slice toward doing all the Go server does.

## Where everything is

- [.agents/architecture.md](.agents/architecture.md): the crates, what each does, and where the game's data and fixtures live.
- [.agents/workflows.md](.agents/workflows.md): building, checking, running the server and comparing it with the Go one.
- [.agents/parity.md](.agents/parity.md): what of the Go server isn't ported yet, and what's ported differently.
- [.agents/load-test.md](.agents/load-test.md): running the load test, and what it found.
- [.agents/class-sweeps.md](.agents/class-sweeps.md): ranking each damage specialization's rotations, and reading the pages.
- [.agents/package-source.md](.agents/package-source.md): the package source format, what authors keep in git.
- [README.md](README.md): what this is, and how to build and test it.

The world formats and the game protocol are still documented in the old repo, `nevinera/delve`: `.agents/formats.md` there, and the JSON Schemas copied here into `schema/`.

## Hard rules

- Don't name or compare us to other games in anything committed or on GitHub. Describe the rule itself.
- The game server owns character state. The client never writes position, status or flags.
- The walkable slope limit for characters is 50°, measured on the ground's face. Mobs walk up to 70° and step up 4 ft.
- Signed credentials for entering the game are "tokens", never "tickets".
- Keep the files in `data/` and the `testdata/` folders byte for byte as the client and the Go server have them. Tests read them as they are.
- `schema/` is ours now, but change it only when there's no other way. Messages we add for the native client or drop are listed in `.agents/parity.md`.
- Small images built into the game, like the ability effects' textures, can live here, credited in `ATTRIBUTIONS.md`. Models, audio and large art live in their own repos.
- `bin/check` has to pass before a commit: formatting, clippy with warnings as errors, and every test.

## Writing

- Write the way you talk, in plain words and active voice.
- Say each thing once, one idea to a sentence.
- No em-dashes.
- Say what's true now, not how it got that way.

## Commits

- Write one sentence saying what the change does for the user, as the log's recent commits do.
- Don't add co-author lines.
