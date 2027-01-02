# WanderDelve's game server

The game server for WanderDelve, a 3D MMO in tiled, height-mapped worlds. It's a Rust port of the Go game server in `nevinera/delve`, run on one Game or World package, with its characters in a SQLite save file. It grows slice by slice toward doing all the Go server does.

## Where everything is

- [.agents/architecture.md](.agents/architecture.md): the crates, what each does, and where the game's data and fixtures live.
- [.agents/workflows.md](.agents/workflows.md): building, checking, running the server and comparing it with the Go one.
- [.agents/parity.md](.agents/parity.md): what of the Go server isn't ported yet, and what's ported differently.
- [.agents/load-test.md](.agents/load-test.md): running the load test, and what it found.
- [.agents/class-sweeps.md](.agents/class-sweeps.md): ranking each damage specialization's rotations, and reading the pages.
- [.agents/package-source.md](.agents/package-source.md): the package source format, what authors keep in git.
- [.agents/glossary.md](.agents/glossary.md): what our words mean, creature name endings, and words to avoid.
- [.agents/style.md](.agents/style.md): how stock objects look: proportions, colours, materials, and checking one.
- [docs/balance.md](docs/balance.md), [docs/class-design.md](docs/class-design.md), [docs/zones.md](docs/zones.md) and [docs/structures.md](docs/structures.md): what to aim for in combat, classes, zones and buildings.
- [README.md](README.md): what this is, and how to build and test it.

## Skills

Each is a folder in `.agents/skills/`. Read its `SKILL.md` before you do that work.

- [edit-world](.agents/skills/edit-world/SKILL.md): change anything in a package with `delvedit`. The rest build on it.
- [landform](.agents/skills/landform/SKILL.md): shape hills, ranges, cliffs, valleys and shores that read as real.
- [build-caves](.agents/skills/build-caves/SKILL.md): design, carve and dress caves and mines.
- [build-zone](.agents/skills/build-zone/SKILL.md): plan, build, fill and check a zone, beside an author or alone.
- [build-dungeon](.agents/skills/build-dungeon/SKILL.md): build a whole dungeon alone from a short interview, running the five below in order.
  - [dungeon-layout](.agents/skills/dungeon-layout/SKILL.md): turn an outline into a site and a route of wings.
  - [dungeon-cast](.agents/skills/dungeon-cast/SKILL.md): make a dungeon's family, trash and bosses.
  - [build-wing](.agents/skills/build-wing/SKILL.md): build one wing to done.
  - [tune-fight](.agents/skills/tune-fight/SKILL.md): sim a boss or pull and tune it to the targets.
  - [finish-dungeon](.agents/skills/finish-dungeon/SKILL.md): walk the whole route, join it to its World, and report.
- [make-scene](.agents/skills/make-scene/SKILL.md): build a village, camp or ruin from its note.
- [make-structure](.agents/skills/make-structure/SKILL.md): draw buildings and ships, and furnish them as templates.
- [restyle-objects](.agents/skills/restyle-objects/SKILL.md): rebuild or add stock object collections, blend props into the ground, and review them on sheets.
- [write-prose](.agents/skills/write-prose/SKILL.md): write what NPCs say, quest text and dialogue, in whole, varied sentences, and check it.
- [make-creature](.agents/skills/make-creature/SKILL.md): make creatures and kinds of NPC.
- [make-class](.agents/skills/make-class/SKILL.md): design, build, tune and dress a class.
- [class-review](.agents/skills/class-review/SKILL.md): pick the classes apart as an optimizer would.
- [world-lore](.agents/skills/world-lore/SKILL.md): build up a World's lore with its author.
- [check-ip](.agents/skills/check-ip/SKILL.md): check names and designs against other people's works.

The world formats and the game protocol are still documented in the old repo, `nevinera/delve`: `.agents/formats.md` there, and the JSON Schemas copied here into `schema/`.

## Hard rules

- Don't name or compare us to other games in anything committed or on GitHub. Describe the rule itself.
- The game server owns character state. The client never writes position, status or flags.
- The walkable slope limit for characters is 50°, measured on the ground's face. Mobs walk up to 70° and step up 4 ft.
- Signed credentials for entering the game are "tokens", never "tickets".
- Keep the files in `data/` and the `testdata/` folders byte for byte as the client and the Go server have them. Tests read them as they are. `data/stock/builtins.json` is ours to change.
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
