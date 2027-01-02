# Package source

What authors keep in git: the source a package is built from. The compactor checks it and builds a release zip from it (Releases, at the end). What's derived from it, such as tiles and navmeshes, is worked out where it's played. Nothing in the source is derived: no tiles, plates, platters, bakes, navmeshes or road cells. `wanderdelve-source` reads and writes it.

Coordinates are feet in the Land, x east and z south, y up. Heights are quarter feet.

## The folder

```
package.json
cover.png
license.md
attributions.md
records/<kind>/<id>.json
lands/<land>/land.json
lands/<land>/biomes.json
lands/<land>/records/<kind>/<id>.json
lands/<land>/ground/<cx>_<cz>.<layer>
lands/<land>/placements/<cx>_<cz>.jsonl
lands/<land>/caves/<network>.voxels
lands/<land>/caves/<network>.objects.jsonl
lands/<land>/caves/<network>.decals.jsonl
lands/<land>/caves/<network>.regions.jsonl
assets/...
```

- `cover.png`, if there is one, is a World's picture, shown beside its Games in Play and while one starts.
- `license.md` gives the terms the package is under, and `attributions.md` the credits its sources ask for. Releases carry both as they are. Each stock package is CC0, and says so in its `license.md` with the CC0 1.0 legal code; a source under other terms, such as stock-soundfonts' font, has them there too.
- `records/` holds the package's own records: creatures, NPCs, dialogues, items, classes, professions, lore, structures, templates, notes and the rest.
- `records/names/<id>.json` gives an origin's people names, such as the hirelings a Tavern offers (`schema/names.schema.json`): the `origin` it's for, given names in `feminine`, `masculine` and `either`, and `family` names. Every record for an origin adds to its lists, so a World adds to a package's with a record of its own and replaces one's lists with `$overrides`. An origin with no given names gets the game's own. Format 2.20 added it.
- A class's specializations each carry `rotations`, the ways to play it, each with a `name` saying when it's played, the job it's `for`, and priority `lists` from `main` (`schema/class.schema.json`'s `rotation`). Hirelings play a specialization's `lean` rotation. Format 2.21 added it.
- A gable's or hip's roof can sweep its eaves up at its outside corners: `upsweep` feet at each corner, easing to none `upsweepReach` feet from it (`schema/structure.schema.json`'s `roof`). Format 2.22 added it.
- Its `horns`, feet long, curve up and out from each end of its ridge, in its theme's trim. Format 2.23 added it.
- Its `top`, feet up from the anchor, stops its slopes there, open above: a skirt round a story set back on it, or round a wall. Format 2.24 added it.
- A biome scatter's `stands`, feet across, grows each of its sets in its own stands rather than mixed evenly (`schema/biomes.schema.json`'s `scatter`). Format 2.25 added it.
- A placed NPC whose `hirelings` is `true` is a Tavern, offering a roster the game makes: 2 tanks, 2 healers and 4 damage dealers, from the World's specializations of each role, leaving out a place no specialization can fill. Its `hirelings` can instead list entries written by hand, each a `class` and `specialization` and, if it likes, a `name`, an `origin` and `look` settings over the one made for it; the game makes the rest of the roster. Format 2.20 added it.
- `records/colorations/<body>.json` gives the package's own looks for a body any package has, such as a Land's for a stock body (`schema/colorations.schema.json`): `patterns` the body lacks, by name, and `colorations` painting with them or the body's own. They join the body's wherever it's drawn, each worn only by creatures that name it, as weight 0, so they never turn up on other creatures. `validate` refuses one whose body no package has, one named as a coloration or pattern the body has, and one naming a pattern neither has. Format 3.14 added it; before, these records were kept but not drawn.
- `records/upgrades/<major>-<minor>.json` says what that release of the package changed the ids of, for characters to keep what they had (`schema/upgrades.schema.json`): its `version`, and `items`, `quests`, `flags` and `recipes` maps from an old id to what a character gets for it, items with a `count`, gold, a quest, a flag or a recipe. An empty list means it just goes. When a Game moves to a newer release, each package's upgrades newer than the release it had apply in order, as the save's matched against the World. Format 1.1 added it.
- A Land is a continent unless it's instanced. A World is played on its own Lands and those of every package it needs. Its own Lands' continents are their keys, and another package's are `<slug>:<key>`, as in `isles:north`, wherever the World or the game names them. `land.json` holds its own settings. Its `records/` hold what's placed in it or drawn on it: quests, spawns, regions, roads, worn areas, zones, gathering, slabs, structures placed, cave networks, climate areas, graveyards (`{id, name, at}`, where a ghost goes and its spirit healer stands) and arrivals (`{id, name, at, yaw}`, where characters start, which each of the World's origins picks among by id in its `arrivals`; the yaw is in radians, as a character's is). `land.json`'s `score` plays over the whole Land where no place names one, a score of the Land's package by its name alone or another's as `<package>:<name>`.
- A Land is instanced when its `land.json` has an `instanced` object, and then it's a dungeon. The object holds its settings: `levels` (`[lowest, highest]`, the lowest being the least you can be to go in), `players` (the most characters in one copy, 1 for a solo dungeon), `sight` (how far you see in it, in feet, if it's less than your own setting) and `sky`, what's seen over it and round it: `{kind, time, scenery}`. Its `kind` is `normal` (a Land's sky; `plain` in older packages reads as it), `overcast` (all grey cloud, no sun to be seen and no hard light) or `black` (the dark, with no scenery), its `time` `dawn`, `morning`, `noon`, `afternoon`, `dusk`, `midnight` or `world` (the World's own, as it runs), and its `scenery` what stands round it out to where it fades into the sky, none of it walked: `plain`, `mountains`, `pine-mountains`, `deep-forest` (hills under thick forest), `tiny-island` or `space-rock`. Without them it's a `normal` sky in the `afternoon` over a `plain`, and a name a game doesn't know of is the same. `resettable` false keeps players from resetting their copies of it, which they can unless it says. `respawn` is how long its mobs stay dead, in seconds, 7200 (2 hours) unless it says, about four times the run a competent group makes without wiping; a mob's own `respawn` still wins. `wallWidth` is how far apart its masses are put by default, in feet, 2 unless it says; nothing has to keep to it. Its name is the Land's own `name`. Its `boundary`, `[[x, z], ...]` with three points or more, is required, an outline nothing gets past: an invisible wall stops players, mobs and knockbacks at it, sight fog thickens hard from a fog line drawn 10 ft inside it, and a curtain of fog shows along that line up close. Its portal ends and Linkstones stand in it, and going in makes or joins your party's copy and leaving puts you at the door you came in by. It's played only in copies made per party, each copy on the Land's ground with its own mobs, loot and state. It's no continent and nobody starts there, so it has no arrivals, graveyards, zones or hubs, and it counts as one zone of its own, by its key, for chat, kills and the Library. Format 1.11 added it.
- `biomes.json` lists the biomes its cells keep, by name: `{"biomes": ["stock-objects:plains", "stock-objects:forest", null, ...]}`. A cell keeps a biome as its place in the list, so a name never moves once cells keep it; `null` marks a place no biome is at. A name is `<package>:<id>`, or a bare id for the World's own. A Land without one has no biomes.
- `ground/` holds its grids, a file a chunk and layer. `placements/` holds its trees and objects. `caves/` holds each cave network's air.
- A dungeon's graph is the first stage of designing it, kept in its `records/`. `graph-sections` are its sections, `{id, name, order, spaces, note}`, in `order` from 1, each holding its spaces' ids in order. `graph-spaces` are its spaces, `{id, name, kind, encounters, note}`: a room, a clearing, a ledge or a cavern, its `kind` `plain`, `boss`, `rest` or `event`, and `encounters` the number of groups it's to hold. `graph-paths` join two spaces, `{id, between, gate, note}`, `between` their two ids, either way, and `gate` true when it starts out not traversable. `graph-routes` are intended ways through, `{id, name, spaces, note}`, each step between two spaces a path joins. Play doesn't read them.
- A dungeon's masses are the second stage, kept in its `records/`: plain spaces at true scale, to stand in and feel its size. `masses` are `{id, name, space, structure, shape, at, size, radius, height, turn, cut, note}`: `space` the graph space it's made from, or none for a spare room, `structure` the name of the structure its draft floor plan goes in, or none for the dungeon's usual one, `shape` `box` (the usual, `size` its `[width, depth]` along x and z before it turns) or `round` (its `radius`), `at` the middle of its floor, `height` up to its ceiling and `turn` degrees about its middle, all in feet. `cut`, `{toward, at}`, cuts it along a straight line, keeping what's no further than `at` ft from its middle toward `toward` degrees (0 toward +z, 90 toward +x): a round with a strip cut off, or with a negative `at` the strip alone, the draft walling the gap between two such halves straight across. A short door or gap marking between masses that share no wall, as a round beside a box, drafts as a floor across the gap between them. Masses that overlap make one space. `mass-marks` show where a door, stairs, a hole or a gap between two masses will go: `{id, kind, path, from, to, note}`, `kind` `door`, `stairs`, `hole` or `gap`, `path` the graph path it stands for, and `from` and `to` each `{mass, at}`, a point in that mass or on its wall, floor or ceiling. Stairs and holes go only between a mass and one under it, the two overlapping seen from above. Play never shows them. The masses' own views do, standing on a mass's floor with its walls and ceiling see-through and no wall drawn inside another mass; a marking is a line, coloured by its kind. `delvedit mass draft` drafts structure plans from the masses, one for each `structure` they name, each anchored mid-south on its ground floor and placed in the dungeon: a floor for each height masses stand at, each wall as tall as the tallest mass beside it, and stairs always climbing at 40° along their markings, straight or else as a switchback, standing wholly in the mass below and under the mass above. A drafted plan keeps `draft`, `{dungeon, structure}`, and each room `mass`, the mass it came from, with `masses` where one space's overlapping masses make it, and `drafted`, what they were like when it was drafted. `draft` also keeps `unsettled`, what the draft couldn't settle, till it's seen to. The floor plan view, `delvedit floor-plan`, shows every structure placed in a dungeon whole, each floor at its height, and its picture stands in them empty, with no objects.
- A dungeon's groups and patrols are the stage after its floor plans, kept in its `records/` as `groups`: where each fight will be before any unit is placed. A group is `{id, name, named, masses, at, radius, difficulty, tags, path, note}`: `at` where it stands, `radius` how near it a player draws it (40 ft unless it says), `difficulty` `easy`, `normal` (the usual), `hard` or `deadly`, for one player at the dungeon's level, and `tags` roles (`melee`, `caster`, `archer`, `healer`), creature families, and kinds of fight (`solo`, `large`, `tough`, `varied`, `swarm`, `dangerous`, `healing`, `mixed`). A group with a `path`, the points it walks to from `at` and back, is a patrol. `masses` keeps the mass a group stands in, or every mass a patrol crosses in order, set again whenever it or a mass moves. Unless `named`, its `name` is made from them and a number: a group's mass's name ("Courtyard 2"), or a patrol's two end masses' ("Chapel-barracks patrol 1"), or "Wide patrol" past three masses. Play never shows them. A unit placed in a dungeon names its group in its `group` setting. `check ready` lists groups out of their masses, graph spaces whose masses hold more or fewer groups than their `encounters` (patrols aren't counted), and units naming a group there isn't; once a unit is in a group, groups with no units and creatures in no group too (NPCs need none). It lists as `noted`, without failing, creatures whose family or roles their group's tags leave out, unless the group is tagged `mixed`. Each of a dungeon's not-ready items carries its `stage`: `graph`, `masses`, `floor-plans`, `groups`, `units` or `play` (portals, Linkstones, ladders, the ways through it and where players arrive), and `check ready` lists them in that order. `delvedit dungeon stages` sums each stage up: whether it's started, how many things it holds, and how many aren't ready or are noted.
- A portal is two ends, each a `portals` record of the Land it stands in, and two ends of the same `name` are joined: one on a continent and one on an instanced Land. An end is `{id, name, at, yaw, width, height}`: an upright opening you walk into from the front, coming out 4 ft in front of the other. `at` is the middle of its foot, `[x, y, z]` in feet, `yaw` the way you face coming out of it, in radians, and `width` and `height` its size in feet, 8 by 10 unless it says. A name is its package's own, so an end joined to another package's is named `<package>:<name>`. An end can have a `pattern`, how its light moves: `welling-fog`, `opening-clouds`, `pool-rings`, `slow-breath`, `drawn-threads`, `deep-well` (the usual), `rising-motes` or `ink-veins`. It can have a `color`, `#rrggbb`: teal if neither end says for a dungeon for one, blue for up to 5 and red for more. An end without its own has the other's. An end with `open` true is a slot, for a World to join to another package's end: a package compacts with it joined to nothing, and it counts as its dungeon's way in. In play, an open end joined to nothing is dark and still, with no name, and stops you like a wall. A package with any other end that isn't joined doesn't compact.
- A Linkstone is a `linkstones` record of the Land or dungeon it stands in: `{id, name, at, yaw, title, arrive, holder, pattern, color, flow, links}`. `links` names the stones it's connected to, another package's as `<package>:<name>`, and either of two naming the other connects both. One with `open` true is a slot, as an open portal end is. In play, an open stone connected to nothing is unlit and can't be used. A package with any other stone connected to nothing doesn't compact.
- A World's `joins`, in its `world` record, join the slots of the packages it plays: each is two names, of open portal ends or open Linkstones, another package's as `<package>:<name>`, such as `["cavern-door", "castle:gate"]`. So a dungeon in a package of its own never names the Land it's reached from. A portal end takes one join and a Linkstone can take several. A join can't take an end already joined by its name, and an end takes only the first join it's in. A portal end joined to a Linkstone brings you out beside the stone, and the stone's list goes to the end, named for its place, putting you in front of it as if you'd walked through; leaving a dungeon's copy you came into that way puts you by the stone. Format 1.9 added `open` and `joins`.
- `assets/` holds files read as they are, such as object definitions, baked meshes, music and icons, each with a JSON metadata file beside it. See Assets below.

Folder and file names are lowercase letters, digits, `-`, `_` and `.`, and don't start with `.`. Readers skip any other name, such as `.git`, and refuse paths out of the folder. A chunk's name is its coordinates, which may be negative.

## package.json

```json
{
  "slug": "emberwake",
  "name": "Emberwake",
  "version": "0.1",
  "format": "1.4",
  "dependencies": []
}
```

- `slug` names the package everywhere: in ids from other packages (`<slug>:<id>`) and in its installed file's name. It's lowercase letters, digits and `-`, starting with a letter.
- A package has no kind, and any package may hold anything: records, Lands and assets. A package that holds a `world` record is a World. Small packages that each hold one sort of thing, such as a System's classes or a set of objects, are easier to share and reuse, but nothing makes a package keep to one. Releases made while packages had a `kind` still have it, and it's ignored.
- `version` is `major.minor`. A new minor version only adds to what the one before had: anything else, such as taking a thing away or changing what an id means, is a new major version.
- `format` is the source format's version, `major.minor`, now `3.1`. A new minor only adds to the format, so an app reads every older minor of its own major as it is. A new major renames, takes away or changes something, and a release in an older major has to be upgraded before it's read. A source in an older major isn't read. Format 2.0 took away the old dungeons, each a `dungeons/<id>/` folder: a dungeon is an instanced Land now. Format 3.0 reads a creature's eyes, body type and head from its body file's look, where 2 gave a creature on a person's skeleton glaring eyes, a smaller head and, with a bust, a woman's body. A source in format 2 without such a body is read as 3.0. A reader refuses a format newer than its own, minor included, saying to upgrade the app. A whole number, such as `1`, is that major's `.0`, as packages from before formats had a minor give it.
- Each dependency names a package it builds on by `slug`, with `version`, the lowest version it works with (it also works with later versions of the same major, since a new minor version only adds: `1.3` takes any 1.x from 1.3, and `0.2` any 0.x from 0.2), `hash`, its release zip's SHA-256 in 64 lowercase hex digits to pin exactly that release, or both. Only a World names a hash: another package that does isn't released, and its manifest can't be changed till the hash goes. A Game made from a World pins one release of each package, the newest that meets every need of it, whatever order they're listed in, and the World's hash where it gives one: where another package needs a later version than that, the Game is refused, saying which. A dependency pinned by both is pinned even when it isn't installed yet, to be supplied.

## Sets

Packages are played together as a set, such as every package in the packages folder (`PackageSet`). A set reads each package's manifest and nothing more till it's asked for, and it's refused when two packages share a slug or a dependency isn't there in a version that meets it. Where the folder has several versions of a package, the set takes the newest that meets what the others need of it, and leaves out a package needing what no version there meets, so two Worlds on different versions of the System don't stop each other loading. An asset package pinned by hash is checked by slug alone in a set of source folders, which have no zip to hash. Ids reach across a set: a bare id is always the same package's thing, and `<slug>:<id>` is package `<slug>`'s, so a World or the System names a stock sound `stock-audio:<id>`. The server names another package's bare sound `<slug>:<name>` as it reads that package's records, so the client hears each from the package it's from. A schema marks a field that names an asset `"x-refers": "asset:<kind>"`, and the compactor checks the asset's there (`World::has_asset`).

## Records

A record is a JSON object in a file of its own, `<kind>/<id>.json`. The kind is its folder. The id is its path under that, without `.json`, so an id can have folders in it (`items/custom_items/iron-ring.json` is item `custom_items/iron-ring`).

Records are written with 2 spaces of indent, fields in the order they were made, an array of plain values (numbers, strings, `true`, `false`, `null`) on one line, and a newline at the end, so a change shows as the lines it changed. A record's fields are its kind's schema in `schema/`, as today's worlds have them, with any packed encoding written out as plain fields.

What a record names, it names as its own package does: a bare id is its own package's. The schemas mark each field that names something with `x-refers`, and the game reads another package's records, its Lands' included, with those names made `<slug>:<id>`. A Land package's quests are `<slug>:<id>` too. A zone, and a placed NPC or object named without its continent, are the same Land's.

A record can change another package's record of its kind instead of being one of its own: `"$overrides": "stock-gameplay:wolf"` names the record it changes. Its fields are laid over that record's, a `null` taking one away, and everything that names `stock-gameplay:wolf` gets the changed one. The record's own id is only where it's kept; nothing names it. Creatures, classes and origins can be changed this way, and only by a World's records: a Land adds to what it's played among and changes none of it. A profession's change adds entries in place of those with their ids and lists what it takes away (`schema/profession-change.schema.json`).

A package's own items in a folder of `items/` are a collection of the folder's name, unless the World's record maps a collection to that folder. A package played with no World record, such as a Land read alone, has every class and profession its packages have, each profession by its own id.

A World's record names the classes and professions it has from other packages: `classes` lists them, such as `stock-gameplay:warrior`, beside the World's own, and `professions` maps each profession's name to one, such as `"mining": "stock-gameplay:mining"`, or to one of the World's own by id. Leaving one out leaves it out of the World. A profession's own items are named with it, such as `stock-gameplay:tailoring/linen-sash`.

A record's last field, `$written`, says which build of the app last changed it and when: `"$written": {"build": "0.1.0+abc1234", "at": "2026-12-10T07:30:00Z"}`. The build is the app's version and git commit, with `.dirty` after it for uncommitted changes, or `unknown` where the app doesn't know it. Reading takes it out, so the game never sees it. Writing keeps it while the record's content is the same and makes a fresh one once it changes, so an unchanged record's file stays as it was. A record with none gets one when it's next changed. An asset's metadata has one the same way; a Land's settings and the manifest don't. A release keeps each stamp in `records.sqlite`, in a `written` column beside its record or asset.

## Assets

An asset is a file read as it is, and its metadata. Under `assets/<kind>/`, `<id>.json` is asset `<id>`'s metadata, a JSON object written as a record is. Its `file` names the asset's file, in the same folder, usually named from the id: `assets/objects/barrel.json` names `barrel.object.json`. An id may have folders in it, as a record's may. Every other file under `assets/` is some asset's file, and an asset's file can't be named as metadata is.

```json
{
  "name": "Barrel",
  "tags": ["wood", "storage"],
  "file": "barrel.object.json"
}
```

The stock objects, trees among them, are a package of assets alone, each a definition per object kind under `assets/objects/`. A definition keeps the kind's footprint, height, `blocksSight` and solid recipe, which the server walks against. A ladder's says `ladder`: where it puts climbers at each end, `foot` from its foot and `top` from its top, as a placement's `spots` give them. Climbing one takes 3 s, from within 8 ft of either end; it's flagged as too long past 256 ft, too flat under 51° and with nowhere to stand by an end. It holds the stock structures too: themes under `assets/themes/`, opening styles under `assets/openings/`, hull shapes under `assets/hulls/` and structure templates under `assets/templates/`, each file a theme, style, hull or template as the old client's `world/structures/` had them. A package World's structures name them as `stock-objects:<id>`, and a structure whose theme isn't there wears plain. The stock objects hold cave themes too, under `assets/cave-themes/`, each file `<id>.cave-theme.json` a theme as `schema/cave-theme.schema.json` has it: its rock's colour, its walkable floors' and its stone's grain, and if it likes the ground textures on each, `rockTexture` and `floorTexture`, by the names ground paint's are known by; left out, its grain's are used. `floors`, `walls` and `ceilings` each set apart any of its look on rock facing that way. The stock grounds hold ground veins under `assets/ground-veins/`, each `<look>.ground-veins.json` as `schema/ground-veins.schema.json` has it: lines drawn in one look of ground paint, glowing or not, such as lava seams through basalt, the asset named as the look in lowercase words split by dashes, `glow-moss` for `glowMoss`. The stock biomes are one too, depending on stock objects and stock trees: each biome is an asset under `assets/biomes/`, its file `<id>.biome.json` a definition as `schema/biomes.schema.json` has it and its metadata its name. A sub-biome's `groundAs` and `clutterAs` name another biome, a scatter's objects name sets as `stock-objects:trees/<set>` or objects as `<package>:<id>`, and each clutter rule names its kind the same way, such as `stock-objects:clutter/fern`, with the water it grows by, if any. Clutter kinds are walk-through objects; those that lie along the slope say `lie`. The compactor reports a biome naming what no package has, and a Land listing a biome no package has. The stock sounds are one too: each recording is an asset under `assets/sounds/`, its metadata's `sound` naming the sound it's one of, as abilities name it. The stock music has each score's `score.json` as an asset under `assets/scores/` and each of its MIDI files as one under `assets/scores/<score>/`, where the score's `file`s find them, boss tracks the same under `assets/bosses/`. It depends on stock-soundfonts, whose `assets/soundfonts/orchestral` is the font scores ask for by name. A World package keeps its own scores the same way, and its lore under `assets/lore/`. Any package may hold icons under `assets/icons/`: each is a white shape on a clear ground, `<name>.json` naming `<name>.svg` and its `author`, and stock gameplay holds the stock ones, credited in its `attributions.md`. Items, item templates and professions name an icon in `icon`, and so do abilities and statuses, in classes and kits too. Icon names aren't a package's own: `<slug>:<name>` is that package's icon, and a bare name the World's own if it has one, or else the first other package's in order of slug, so a World can draw any icon in its own way. The compactor reports an icon no package has.

## Ground

A Land's ground is a grid of 8 ft cells, kept in chunks of 512 x 512 cells, 4,096 ft a side. Chunk `(cx, cz)` covers x from `cx * 4096` to `(cx + 1) * 4096`, and z the same. A Land has the chunks it has ground in; past them is open sea.

Each layer is a file a chunk, `<cx>_<cz>.<layer>`. Every file is uncompressed little-endian binary, so git keeps small deltas between saves. It starts with a 16-byte header:

| Bytes | |
| --- | --- |
| 0-3 | `WDGR` |
| 4-5 | format version, `1` |
| 6 | layer: 1 heights, 2 terrain, 3 paint, 4 seeds, 5 water |
| 7 | form: 0 every value, 1 one value throughout |
| 8-11 | `cx`, signed |
| 12-15 | `cz`, signed |

A reader refuses a file whose header doesn't match its name, or whose body isn't its layer's size. A chunk that's one value throughout is written in form 1, the header and that value once, so open sea costs a few bytes.

### Heights

`.heights`: the corners of the chunk's cells, 513 rows of 513, row by row from the north, each an `i32` of quarter feet. The last row and column repeat the first ones of the chunks to the south and east, so a chunk reads alone; writers keep them the same.

### Terrain

`.terrain`: each cell's terrain, 512 rows of 512, each a `u16`: the biome's place in the Land's `biomes.json` (0-4095) times 16, plus its sub-biome (0 for the biome's own ground, 1-15 for the sub-biome in the biome's list). Painting the seeds works the cells out again; tools may write a sub-biome into single cells.

### Paint

`.paint`: how the ground is painted, for each of the chunk's 64 x 64 paint chunks of 64 ft, row by row, 254 bytes each:

| Bytes | |
| --- | --- |
| 0-7 | its looks, up to 4 `u16` look ids, the base first; `0xFFFF` for none |
| 8-10 | each look over the base, its patches in 63rds (0 for none) |
| 11-253 | each look over the base, its 9 x 9 points' weights, 0-15, row by row |

Then the blend maps: a `u32` count, then each one's cell, a `u32` index in the chunk row by row, and its 4 x 4 spots, each a `u16` of the first look's weight plus 16 times the second's plus 256 times the third's. They're in order of cell.

### Seeds

`.seeds`: the biomes painted, for each of the 64 x 64 seed chunks of 64 ft, row by row, each a `u16` as terrain has it. `0xFFFF` is a square nobody painted, whose biome comes from the Land's climate there and the kind of ground it is.

The editor works each cell's terrain out from the seeds, the same every time. Painted biomes and the climates of squares nobody painted meet in wide borders that wobble and interleave in fingers. A cell that comes out a climate's takes that climate's biome for its kind of ground, with narrow borders, so it stays on the ground it suits. The kinds are steep (over 35°), shore (by the sea and no more than 10 ft over it), wet (where water pools or gathers, or by still water), high (800 ft over the lowest ground within 3,000 ft) and flat, the rest. A tile keeps at most 4 biomes.

`land.json`'s `climate` is the Land's climate where no area says another, `cold`, `temperate`, `hot` or `dry`, temperate if left out. Its `biomePicks` gives each climate's biome for each kind of ground, `{"cold": {"flat": "stock-objects:snowfield", ...}, ...}`. The editor picks each once, at random among the biomes tagged with both the climate and the kind, and keeps it. A kind with none takes its climate's flat biome. The Land's `climates` records are areas of other climates, each `{"climate", "points"}`, its outline's points `[x, z]` in feet. The last area holding a square gives its climate.

### Water

`.water`: for each of the 64 x 64 water chunks of 64 ft, row by row, 16 bytes:

| Bytes | |
| --- | --- |
| 0 | type: 0 none, 1 sea, 2 lake, 3 pond, 4 swamp, 5 river |
| 1-3 | 0 |
| 4-7 | level, an `i32` of quarter feet |
| 8-15 | its 8 x 8 cells' wet flags, a `u64`, bit `n` for cell `n` row by row |

Then the flows: a `u32` count, then each flowing water chunk's index, a `u32`, and its 64 cells' flows row by row, each a `u16`: its way times 64 plus its speed. The way is one of 64 steps round from east toward south, and the speed is in quarter feet a second, to 15.75. They're in order of index.

## Placements

`<cx>_<cz>.jsonl` holds the trees and objects standing in the chunk, by where they stand, a JSON object a line, ordered by z, then x, then kind, fields in the order below:

```json
{"kind":"stock-objects:b0mt8cr7","at":[12034.25,18220.5],"turn":90.0,"scale":1.0}
{"kind":"stock-objects:bfur0035","at":[12040.0,61.5,18226.0],"turn":0.0,"scale":1.0,"byHand":true,"id":"objpfz92","settings":{"template":"bfur0035","plain":false}}
```

- `kind`: another package's object, `<slug>:<id>`, or by bare id one of the package's own.
- `at`: `[x, z]` on the ground, or `[x, y, z]` at a height of its own. Feet, in quarter feet.
- `lift`: on the ground, how far over it it stands, feet, -8 to 7.75, left out for 0.
- `turn`: degrees counterclockwise from above, in 64ths of a turn (5.625°). A placed structure's `turn` goes clockwise, so `delvedit` and the editor count every turn and facing clockwise and turn the others about as they read and show them.
- `tilt`: degrees it leans about its own side-to-side axis, forward (the way it faces) for more than 0 and back for less, -180 to 180, left out for 0.
- `spin`: degrees counterclockwise about its own upright axis, 0 to under 360, left out for 0. An object is spun as built, then tilted, then turned, so turning it never changes how it leans. A template's and a structure's objects take `tilt` and `spin` the same way, in radians like their `yaw`.
- `segments`: how many segments a repeating object has, such as a fence's panels or a ladder's rungs, 1 to 256, left out for 1. Its kind's `step` is how far each segment is from the one before; its pieces marked `repeat: "each"` are put once a segment, and those marked `"end"` once past the last. A template's objects take `segments` the same way.
- `spots`: for a ladder, where it puts you at each end, in place of its kind's `ladder` spots: `foot`, feet [x, y, z] from its foot, and `top`, from its top past its last segment, both in its own axes at its scale and within 32 ft. You're put on the standable ground nearest each. A template's objects take `spots` the same way.
- `scale`: a factor of its kind's size as built, a quarter to 5.
- `byHand`: `true` where it was placed by hand, so tools that fill an area leave it alone.
- `blocking`: `none`, `low` or `full`, where it overrides its kind's.
- `id` and `settings`: where it has settings of its own. Its `present` setting is who it's there for, by their character flags: `{"if": ["cellar"], "unless": ["thanked"]}` is those with every flag of `if` and none of `unless`.

Objects placed in a cave network go in `caves/<network>.objects.jsonl` the same way, but from the network's origin, so moving a network changes only its origin. Decals laid on its rock go in `caves/<network>.decals.jsonl`, a line each in order of id, as `schema/cave-decal.schema.json` has them, also from its origin: a mark such as lava seams, runes or fungus, drawn over the rock in a box and following its shape, glowing where the mark glows. Regions drawn in a cave theme of their own go in `caves/<network>.regions.jsonl`, a line each in the order they were added, as `schema/cave-region.schema.json` has them, also from its origin: a sphere, or a prism standing on a level polygon, naming a theme. Where they overlap the later one's drawn, and any region over the network's own theme, blending into what's round it over 8 ft at its edge. The theme's fill places each spot's own theme's things.

## Cave networks

A network's record (`records/cave-networks/<network>.json`) holds its box, origin, entrances and score, as today's cave layout has them, and the cave theme its rock is drawn in, `theme`, as `<package>:<id>`. A network without one is plain grey, its grain mined where it's `hewn`, else jagged. Its air is `caves/<network>.voxels`: a 16-byte header as a grid chunk's, with layer 6 and its form 0, and `cx` and `cz` 0; then its origin, 3 `i32` feet, a multiple of 8 across and 4 up; its box from the origin, 6 `i32` feet (x, y, z of the low corner, then of the high one), multiples of 4; then for each 4 ft column in the box, row by row from the north, a `u8` count of its spans and each span lowest first, as 3 `u16`: its floor in voxels over the box's bottom, its height in voxels, and 1 where it's open to the sky, else 0. Spans in a column have rock between them, at least a voxel, and stay in the box. A box holds at most 2,048 x 2,048 columns.

The editor names the far ends of the passages it carves, so later ones can join them: `records/cave-points/<id>.json` holds a point's `id`, its network `net`, its floor `at`, and the passage's `width` and `height` there, in feet. The game doesn't read them. An entrance's record keeps what it last carved in `carved`. `locked`, true, keeps the editor from moving the ground at its mouth.

`records/cave-joins/<id>.json` is a join between two networks, or from a building into one: its `id`, its two `ends`, its way through's `width` and `height` in feet, its `style` (`crack`, `arch` or `timbered`) and the cave `theme` it's drawn in, if not its style's own look. An end has `at`, the middle of its floor, and `net`, the network it opens into, or `structure`, the placed structure whose doorway it stands at. Each network's rock stops at the join's block, which reaches 3 ft past its way through to each side and 2 ft over and under it.

## Releases

A release is one zip, what the client and server install and read in place: the compactor, `wanderdelve-server compact <source folder> <out folder> [--packages <folder>]`, builds it. It first loads the package as the game would, among the installed packages it depends on, the newest of each that meets its needs (by default in `packages/`): every record kind of a World, and every Land's ground, plate by plate. It also checks that what each record names is there: a quest's giver and the items it asks for, a spawn's creature or NPC, a loot table's items, and the rest the schemas mark with `x-refers` (`wanderdelve_world::references`). A package that isn't a World is loaded as a World of its own, with its own items, templates, classes and professions as they are and every recipe kept: its records are checked the same way, less the classes, origins and professions a World picks. A sound is named by what its recordings are of, their metadata's `sound`, and a bare name is always the naming package's own. It refuses a dungeon with no way in, a player limit under 1, an instanced Land with settings that don't read, no way in, no boundary or one of fewer than three points, a dungeon's name, or arrivals, graveyards, zones or hubs, a portal to a place that isn't there, a portal with no room to come out of it, or a structure or object that isn't. It refuses a World no one could play, one with no Land, its own or a package's it needs, or no class. It also refuses a record or placement naming something from a package it doesn't depend on itself, such as one only its System needs: a package names only its own things and those of the packages it lists. It prints every problem it finds, each saying where, and builds the release only when there are none. It holds:

- `package.json`, the manifest, with `holds` added: the kinds of its own records, its Lands' keys, its dungeons' ids and the kinds of its assets, each in order.
- `records.sqlite`: the package's records, each Land's settings and records, and every asset's metadata, in tables `records`, `lands`, `land_records` and `assets`, each record as its JSON. One with dungeons has their settings and records too, in `dungeons` and `dungeon_records`. Its `application_id` marks it, and its `user_version` is the format, its major in the high 16 bits and its minor in the low ones. A file from before formats had a minor gives the major alone.
- Every other file at its path in the source: the cover, each Land's ground, placements and caves, and each asset's file. No `land.json`, records or metadata files.

The same source always builds the same bytes: files in order of path, each with the same date (1980-01-01) and permissions, deflated alike, and the records file's rows put in in order and vacuumed. A release's hash is the zip's SHA-256, and it's installed as `<slug>-<version>-<hash8>.zip`.

`wanderdelve-server unpack <release zip> <out folder>` turns a release back into its source, in a folder that holds nothing yet: the manifest without `holds`, the records, Lands' settings and records and assets' metadata out of `records.sqlite`, each with its stamp, and every other file as it is. Compacting that folder gives the same release, byte for byte. What a release doesn't keep, such as a README, doesn't come back.

A package repo keeps each package in a `TYPE/NAME` folder at its top, `TYPE` one of `worlds`, `lands`, `dungeons`, `systems`, `kits`, `models` and `audio`, and `NAME` its slug; a package holding a World is kept in `worlds`. `wanderdelve-server release <package folder> [--address <address>] [--github]` releases one: it compacts it as `compact` does, publishes it, and lists it in the repo's registry, `registry.json` at its top, which it commits. The registry has the `address` releases are served at, with `{tag}` and `{file}` for a release's tag, `TYPE/NAME-VERSION`, and its zip's name, and every release: its manifest, with what it depends on, its hash, size and whole `url`. It reads as an index, as the app takes. `--address` sets where releases are served, needed the first time; `--github` publishes it as a GitHub release with `gh`, tagged at the repo's commit, which has to be pushed, with no changes to the package not committed. Without it, the zip goes where the address says by hand. A version that's listed already isn't released again. `registries.json` at the top of this repo gives each package's registry address, and nothing about versions; the app reads those registries, each for only the packages it's the source of, to offer Worlds and fetch one with what it needs. `wanderdelve --sources <file>` reads another such file.

A release comes from anyone. Opening one checks the whole zip first: plain paths only, no links, nothing encrypted or stored but plainly or deflated, no name twice, and caps on the count of files, each one's size and their total. Its records file is opened in memory and read-only, in SQLite's defensive mode with `trusted_schema` off, and checked whole before any query: the integrity check, its marks, and a schema of exactly our tables. A package or records file of a newer format than the app's isn't read, and says to upgrade the app.

