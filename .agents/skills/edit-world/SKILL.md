---
name: edit-world
description: Change a package's source with delvedit, the editor on the command line. It covers the ground, water, biomes, roads, zones, hubs, buildings, objects, creatures, NPCs, spawn areas, quests, dialogue, items, notes and lore, and draws maps and renders to look at. Use it whenever you change or check a World or a Land, before writing JSON by hand.
---

# Edit a World

`delvedit` changes a package's source in a folder. It fills in ids, checks each change, and saves nothing when it refuses one. [Package source](../../package-source.md) says what's in the folder.

```sh
cargo build -p wanderdelve-edit --bin delvedit     # then target/debug/delvedit
delvedit --help                                    # every command
delvedit water river --help                        # every option of one
```

In the examples here and in the other skills:

- `$W` is the package's folder, and `$P` the folder of installed packages. Give `--packages $P` to any command that has it, or other packages' creatures, objects and structures aren't found. Every package it depends on has to be there, and `validate` reads only release zips.
- A package with several Lands needs `--land KEY` too. `get` and `lore link` need it for anything on a Land, even when there's only one.
- Places are `X,Z` in feet, x east and z south. Heights are feet over the sea. Turns and slopes are degrees.
- A bare id is the package's own thing. Another package's is `<package>:<id>`, such as `stock-gameplay:wolf`.

## Work safely

Each command saves as it finishes, and the command line has no undo. So keep the package in git, on a branch, and commit before each step you might want back. `git restore` and `git clean` on the folder then undo a bad one. Push only when the author says to.

Start from a release zip with `wanderdelve-server unpack`, and make a new one with `wanderdelve-server compact`. Never change a zip.

## Start a new World

```sh
delvedit new worlds "Old Keep"                          # makes worlds/old-keep, an empty package
delvedit depend add $W stock-gameplay --packages $P       # the newest installed
delvedit land add $W "Keep Isle" --squares 2x2          # flat ground, 10 ft over the sea
delvedit world make $W
delvedit world change $W --fields '{"levelCap": 10, "classes": ["stock-gameplay:warrior"]}' --packages $P
```

- Add every package it uses things from, such as `stock-objects` and `stock-gameplay`. `--version` takes an older one, and `--exact` only that release.
- A Land starts as 1 to 8 squares each way. No command adds or removes squares yet.
- Every `--turn` and `--yaw` counts clockwise from above, and commands print turns the same way. 0 faces south (+z).
- Objects and structures turn in 64ths of a turn, 5.625°. A bend that a row of them follows, such as a bridge's, should be a multiple of that: 11.25°, not 12°.
- A World needs an arrival and an origin offered there before anyone can play it: `arrival add`, then `origin offer`.

## Change several things at once

Put a step's changes in a JSON list and give it to `run`, rather than running a command for each. They run in order in one process, and it prints what each did. Any command can be an operation: its words go in `op` and its options are the other keys, without their dashes. A list of numbers is a place such as X,Z, a list of anything else gives the option again for each, and JSON fields are written as JSON. The folder, `--land`, `--flow` and `--packages` you give `run` go to every operation that takes them.

```json
[
  {"op": "raise", "at": [800, 800], "radius": 300, "height": 60},
  {"op": "smooth", "at": [800, 800], "radius": 340, "share": 0.5},
  {"op": "locationSet", "id": "east", "points": [[300, 100], [400, 100], [400, 200], [300, 200]]},
  {"op": "graveyard add", "name": "Hill Yard", "at": [820, 760]},
  {"op": "item add", "name": "Wolf Pelt", "fields": {"itemLevel": 5}},
  {"op": "quest change", "id": "q1", "fields": {"title": "Wolves at the Fold"}}
]
```

```sh
delvedit run $W ops.json --packages $P
```

`fill` in a list is the biomes' fill, as on the command line; fill water with `water fill`. The ground, water, cave and location operations work on one copy of the Land, saved when the list ends or another command comes. Nothing's saved of those if one of them fails. The other commands save as they go, so a failure stops the list with what came before it done. It prints what each operation before it did, such as the ids of records made, lists those that went unsaved with the copy under `unsaved`, and says which failed and why. Fix that one and run the rest, with the unsaved ones.

For a big step, such as a street of houses or a wing's pulls, write the list from a short Python script and run it. It's quick to change and run again. Run `delvedit` from bash scripts, not zsh: under zsh a variable holding several flags stays one word.

A change to many things at once can match nothing and say nothing. After one, list what it changed and count it, such as units by creature and classification.

`locationAdd`, `locationSet` and `locationRemove` only have to leave outlines that fit together when the copy's saved, so use them to move neighbours at once.

## Look

```sh
delvedit map $W --plan --zone vale --out plan.png                     # hubs, camps, locations and forces, named
delvedit map $W --from 0,0 --to 8000,8000 --ft-per-px 16 --flow --out flow.png
delvedit map $W --from 0,0 --to 4000,4000 --ft-per-px 4 --aggro --packages $P --out aggro.png  # each mob's aggro, blue for stealth seers
delvedit details $W --at 800,800 --radius 200 --packages $P           # everything there
delvedit render $W views.json --out renders --packages $P           # with its people and creatures; --no-units leaves them out
delvedit render $W views.json --out renders --packages $P --land KEY   # another Land, such as an instanced one, with its creatures
delvedit render $W views.json --out renders --packages $P --time dusk --sky overcast   # at a time of day, under a kind of sky; an instanced Land is drawn at its own time and atmosphere unless given, anywhere else at midday
delvedit render $W views.json --out renders --packages $P --caves walkable   # caves as their floors only, the ground left out: green where a character walks, amber where only a mob climbs, red along lips you can't walk back up; --caves floors leaves out the colours
delvedit picture $W object:ID creature:ID --person --out row.png --packages $P   # by themselves, on a lawn
```

`--flow` draws the streams that would run, the basins they drain and the pits water can't leave. The map's JSON lists the names that didn't fit.

A views file is a list of cameras. `above` is feet over the ground, `heading` is 0 south, 90 east, 180 north and 270 west, and a negative `tilt` looks down:

```json
[
  {"name": "over", "at": [800, 1000], "above": 100, "heading": 180, "tilt": -35},
  {"name": "arrive", "at": [400, 800], "above": 6, "heading": 90, "tilt": 0},
  {"name": "inside", "at": [800, 22, 800], "heading": 90, "tilt": 0}
]
```

`at` with three numbers places the camera itself, not your feet. In a cave, put it a few feet over the floor. A camera in rock or under the ground sees the rock as holed, and `render` warns about it, but not where a structure or slab could make a basement.

Renders draw the ground in full within about 2,500 ft. `--no-fog` clears the air and draws the rest of the Land too, in plain colours with no trees or buildings, so a camera high up shows all of it, and `--night` draws midnight, for lights. Open every picture you make and look at it. A camera inside a building goes near its door facing into the room, not into a wall.

## Change

| To change | Use |
|---|---|
| What the package is, builds on and holds | `new`, `depend`, `land`, `world`, above |
| Ground | `raise`, `lower`, `smooth`, `flatten`, `ramp`, `ridge`, `valleys`, `erode`. [landform](../landform/SKILL.md) says which makes what |
| Water | `water river`, `water lake`, `water pools`, `water dig` and the rest, below |
| Caves | `run`, as [build-caves](../build-caves/SKILL.md) says |
| Biomes and looks | `climate`, `biome`, `fill`, `clear-scatter`, `paint`, below |
| Roads | `road route`, `road check`, `road level`, below |
| Zones and their plan | `zone`, `pin`, `route`, `location`, `region`, `force`, `note`, `quest-plan`, `npc-plan` |
| Buildings and objects | `structure`, `template`, `object`, `slab`. [make-scene](../make-scene/SKILL.md) puts them together |
| Creatures and NPCs, placed | `unit`, `spawn-area`, `npc-plan place` |
| Where characters start, and ghosts go | `arrival`, `graveyard` |
| Instanced Lands, dungeons played on ground of their own | `land instanced $W NAME`, from a setup: `--size WIDTHxDEPTH` for its boundary (600x600 unless given), `--levels LOW,HIGH` (1,5), `--players` (1), the most characters in a copy of the one size it starts in, and `--shape`: `flat` (the default), `rolling` hills under 15°, a `basin` ringed by hills that rise from about the boundary, or a `gorge` running north to south between steep walls just past its sides; `--biome` painted over all its ground, from the `--packages` it depends on; and `--sky` (`normal`, `overcast` or `black`), `--time` and `--scenery` as `land dungeon` takes them. Its boundary is a lumpy oval. A portal end named for its key stands on level ground inside its south edge, 40 ft in or 140 ft in a basin, or with `--way-in cave` in a first cavern under its middle, its floor `--depth` ft down (80 unless given, 56 at least). Place the other end outside with `portal add`; either end can be moved. `land dungeon $W --land KEY` changes its settings afterwards: `--levels`, `--sizes 1,3,5` (the sizes it comes in; `dungeon add-size --land KEY --size 3 --from 1` adds one with a copy of each unit in another, to rework for it), `--sight`, `--sky`, `--time`, `--scenery`, `--resettable`, `--wall-width` (how far apart its flows' drafts put masses) and `--respawn SECONDS`, how long its mobs stay dead where a mob doesn't say: 7200 (2 hours) unless given, about four times a competent group's run without wiping |
| A Land's flows, each a dungeon's stages at a point in it | `flow add --name NAME --at X,Z` (or `X,Y,Z`), `flow change`, `flow move` (only while it holds just a graph), `flow remove` (only when empty) and `flow list`. A flow starts empty: map its graph and masses to take in what's already there. The graph commands work in one with `--flow ID` |
| A dungeon's graph, its first design stage | `graph section`, `graph space`, `graph path` and `graph route`, each `add`, `change` and `remove`, all with `--flow`; `graph show` prints it as an outline, and `graph picture --out FILE.png` draws it |
| A dungeon's masses, its second design stage | `mass add`, `change`, `remove` and `list`, each `--type structure\|cave\|surface` (structure unless given): structure and cave masses need `--height`, and a surface mass, such as a clearing, has none since it's open to the sky. `--at X,Z` stands a mass on the ground; `--at X,Y,Z` gives its floor's height, which for a surface mass lifts it there to say the ground is to come up to it, and check ready lists one the ground is more than 20 ft from. For a raised deck or platform, use a structure mass with a `--height`. A box with `--size W,D` or a round with `--radius`, `--cut TOWARD,AT` keeping what's within AT ft of its middle toward TOWARD degrees (negative AT keeps the far strip; empty takes it away), so a round splits into a room and the strip behind it, each from a graph `--space`, or with none for a spare room, and `--structure NAME` to draft it into a structure of its own; `mass mark add --from MASS:X,Y,Z --to MASS:X,Y,Z --kind door\|stairs\|ladder\|hole\|gap --path ID` marks where a way between two goes, stairs, ladders and holes only between a mass and one under it, but from a surface mass stairs and ladders climb a cliff to anywhere, a door leads only into a structure mass and a hole only into a cave mass; `mass picture --at X,Y,Z --yaw DEG --out FILE.png` draws them from behind a person standing there, on the Land's ground, each surface mass an outline; `mass overview --out FOLDER` draws them all from above at each corner and from straight over, each labelled; `mass viewer --out FILE.html` writes a page to turn, pan and zoom round them in a browser; `mass draft` drafts structure plans from the structure masses, its third stage (a ladder cuts its hole and is put up by hand), and says what it couldn't settle (`--replace` drafts again over changes). Check ready then lists drafted rooms out of step with their masses, what the draft couldn't settle (`mass settled --id ID` once it's seen to by hand) and masses no room records. `floor-plan overview --out FOLDER` and `floor-plan viewer --out FILE.html` show every structure drafted for the flow the same two ways: each floor's plan at its height, walls low with gaps at their openings, rooms labelled and coloured by their masses' spaces, and stairs as stepped ribbons; `floor-plan picture --at X,Y,Z --yaw DEG --out FILE.png` draws the structures empty, nothing in them, from behind a person standing there. The mass and floor-plan commands work in a flow with `--flow ID`. A flow's draft is named for it, stands on its Land, and shows on its own in the floor-plan views, among the Land's ground and structures; a door or gap from a structure mass to any mass outside its structure, such as a surface mass, opens its outer wall. On an instanced Land, `land dungeon --wall-width` sets how far apart masses go by default |
| A dungeon's groups and patrols, its fourth design stage | `group add --at X,Y,Z` (or `X,Z` on the ground) sets out where a fight will be, before any unit: `--difficulty easy\|normal\|hard\|deadly` (for one player at the dungeon's level), `--radius FT` its aggro radius (40 unless given), `--tags TAG,TAG` from `group tags` (roles, creature families, kinds of fight: solo, large, tough, varied, swarm, dangerous, healing, mixed; any other tag fails the group, and the units placed in it after fail too, so check each result), `--note`, and `--path X,Y,Z;X,Y,Z` to make it a patrol walking there and back. It keeps the mass it stands in, or every mass a patrol crosses, and is named for them ("Courtyard 2", "Chapel-barracks patrol 1", "Wide patrol 1" past three) till `--name` gives it one; an empty `--name` goes back. `group change --id`, `remove` and `list`; give `--packages` for the families. A unit goes in a group with `unit place --group ID` or `unit change --id ID --group ID`, with `--flow ID` too (an empty `--group` takes it out), refused for a group the dungeon hasn't got, and `unit list --group ID` lists a group's. In a dungeon of more than one size each unit is in one: `unit place --size N`, `unit change --id ID --size N` and `unit list --size N`, the smallest where none is given; check ready fails a group with no units in a size, or whose boss is missing from one. `dungeon tuning --flow ID [--size N]` guesses, with no sim, which groups are likely under or over-tuned for each size: each unit weighs as many elites as its classification makes it (trivial 0.25, normal 0.5, elite 1, a solo pull 2.5, a healer 0.5 more), against 2.5 for a normal group for one, a quarter more for each player past one, times 0.6, 1, 1.4 or 2 for easy to deadly; under 0.7 or over 1.4 times that is off, and check ready notes it. Boss groups are left to tune-fight. The numbers are placeholders, set right by sims and play. Check ready lists groups out of their masses, spaces whose masses hold more or fewer groups than their `encounters`, and units naming no group; it notes, without failing, creatures their group's tags leave out unless it's tagged mixed. A dungeon's pulls are elite: `unit change --id ID --set '{"classification":"elite"}'` classes a unit in place of its creature (`trivial`, `normal`, `elite` or `boss`; null for its creature's own), and check ready notes an instanced Land whose mobs that come for players, bosses aside, are under half elite. Mobs left normal only dress it. A one-off named mob, such as a tamer called Mudscale, is its kind placed with `unit place --name NAME` or `--set '{"name": NAME}'`, shown over it in place of its kind's name. The masses and floor-plan viewers show each group as a disc coloured by difficulty, and each patrol's path with a faint band. All in a flow with `--flow ID`, where `--at X,Z` and `--path X,Z;X,Z` stand on the Land's ground |
| An instanced Land's switches, which each copy keeps | `switch add --land KEY --when CONDITION` adds one, all off in a new copy and on for good once its condition holds; `--name` gives it a name and its id, and `--fight GROUP` makes it last only that boss's group's fight, off again on a wipe or leash. A switch names groups, never units, since a group is the same in every size of a dungeon: a boss is a group. A condition is JSON: `{"groupDead": GROUP}` (the units' `group` setting), `{"used": OBJECT}` (a placed object's id, which players then click once to use), `{"entered": [[X,Z],...]}`, `{"phase": {"group": GROUP, "phase": NAME}}` (a named phase or intermission of its boss), `{"switch": ID}`, or `{"and"\|"or"\|"xor": [...]}` and `{"not": ...}` over others. `switch change --id`, `remove` and `list`. What goes by them: an object's `present` setting takes `"on": [SWITCH]`, `"off": [SWITCH]` and `"during": GROUP`, present only while a unit of that group, a boss's, fights, a door shut for its fight on any Land (`object change --pick X,Z FOLDER '{"settings": {"present": {...}}}'`); a mob's `"appears": SWITCH` keeps it out till that switch turns on (`unit change --set`). Creatures take no notice of what's present by them, so a gate stops players only. A structure's own door leaves can't be switched: place a gate or portcullis object in the doorway. Check ready lists a condition naming what the Land hasn't got, and units and objects going by a switch or fight it hasn't got |
| Where a dungeon's stages stand | `dungeon stages --flow ID --packages DIR` sums up each stage, graph, masses, floor plans, groups, units and play: whether it's started, how many things it holds, and how many aren't ready or are noted; a flow's units are those in its groups. Each item `check ready` lists of a flow's stages carries its `stage` and its `flow`, each flow's listed together after the rest of the Land. On a Land, a creature standing in a flow's masses needs one of its groups once any unit's in one |
| Ways into a dungeon | `portal add` once on a Land and once with `--land` on the instanced Land, both with the same `--name`; `portal list`, `change` and `remove` |
| A dungeon in a package of its own | `portal add` or `linkstone add` with `--open true` in the dungeon's package, which then needs no other end; in the World that plays it, `world join add $W <its end or stone> <package>:<the dungeon's end>`, both open, a portal end joined to a stone bringing you out beside it; `world join list` and `remove` |
| Linkstones, the glowing spheres you travel between | `linkstone add --name`, on any Land, an instanced one too, then `linkstone connect --id --to NAME`; `--title` is what players see it called, and `--arrive` the way they face there; `linkstone list`, `change`, `disconnect` and `remove` |
| A place's light and fog, its atmosphere | `atmosphere set --set JSON` on the Land's own, or with `--place zone:ID`, `location:ID` (inside its outline), `region:ID` (the rest of its region), `cave:NAME` or `world`; `atmosphere show` prints it. The JSON names any of `light` and `fog` ("#rrggbb"), `strength`, `shade` ([down, up]), `fogFt` ([start, end]) and `share`; null takes it away. In a cave, and under a black sky, it's all the light there is, a cave's cool dark (#585d72, fog #0c0d12 from 20 to 160 ft) filling in what it leaves out; on the surface it tints only what it names of the day's light and fog, by its share (0.5), so day and night still turn. Play takes the most specific: a cave network's, else its cave theme's; on the surface a location's, its region's, the zone's, the biome's under the camera, the Land's, the World's. A cave theme's and a biome's are an `atmosphere` in their assets. Swamp fog: `{"fog": "#5a6650", "fogFt": [60, 500], "share": 0.7}`; a lava cave: `{"light": "#ff7a3a", "strength": 1.6, "fog": "#2a0c04"}` |
| Outlines that quests and inns name | `area`, below |
| Squares, yards and camp floors | `worn`, below |
| Gathering points | `gather` |
| Quests and dialogue | `quest`, `dialogue` |
| Readables, loot and secrets on objects | `finds`, `loot`, `object change` |
| What a placed sign says | `object change`, its `texts`, with `--packages` for another package's sign |
| Kinds of creature and NPC | `creature`, `npc`, `unit-choices`. [make-creature](../make-creature/SKILL.md) |
| Kinds of object, structure and template, and images | `object-kind`, `image`, `structure-plan`, `structure-collection`, `template-plan`. [make-structure](../make-structure/SKILL.md) |
| Items and loot tables | `item`, `loot-table` |
| Classes, professions, origins, factions, achievements | `class`, `profession`, `origin`, `faction`, `achievement` |
| Character flags, what the game remembers of a character | `flag` |
| Lore | `lore`. [world-lore](../world-lore/SKILL.md) |

Most take `list`, `show`, `add`, `change` and `remove`. `change` takes JSON fields, and `null` takes one away. Print any record with `delvedit get $W KIND ID`.

## Water

The sea follows the ground: ground lowered beside it floods, and ground raised out of it dries. Other water you set, on ground you've shaped for it:

```sh
delvedit water dig $W --point 1000,200 --point 1400,900 --depth 6
delvedit water river $W --point 1000,200 --point 1400,900 --level 34 --bed 4 --plan
delvedit water lake $W --point 1300,900 --point 1700,900 --point 1500,1300 --level 28
```

- `--plan` says how the water would measure up and changes nothing. Try that first.
- Each 64 ft square holds water at one level. A river is stretches, each a little lower than the one before, drawn from upstream on into the water it ends in.
- `--fall plunge --packages $P` puts a waterfall where a stretch drops. Its lip stands behind its foot, 37 ft for a fall 200 ft tall, so bring the cliff's edge out to it, with the river's bed 2 or 3 ft under the water there and banks over its ends. `review` lists falls and water left hanging in the air.
- A lake needs a hollow. Water that would spill is refused.

## Biomes and what grows

Ground nobody painted takes its climate's biome for its kind of ground: flat, steep, wet, shore or high. So set the climates first, and paint only what should differ.

```sh
delvedit climate show $W --packages $P
delvedit biome paint $W --biome stock-objects:forest --at 900,900 --radius 400 --slope 0,35 --packages $P
delvedit biome bake $W --packages $P
delvedit fill $W --area 500,500 --area 1300,500 --area 1300,1300 --area 500,1300 --packages $P
delvedit clear-scatter $W --at 900,900 --radius 40 --packages $P
```

- Paint with plain shapes. Borders mix on their own.
- The ground commands leave biomes as they were, so `biome bake` after you reshape.
- `biome bake` works out every cell of the Land, which can change built zones, and warns of each zone it changed much of. On a Land with built zones, bake only the one you're working in, with `--zone ID`, or an area with `--area ID`. Either blends into the ground round it across a 64 ft band on its edge.
- `fill` places trees and rocks. It clears what it placed there before and keeps what was placed by hand. It doesn't keep off roads, structures or slabs, so fill before you build, or clear after.
- `paint` puts down one look, such as rock or sand, over what the biome gives. Paint last.

## Roads

```sh
delvedit road route $W --pin 300,300 --pin 1500,900 --kind road
delvedit road check $W
delvedit road level $W --at 900,600 --radius 60
```

A road is routed over the ground between its pins, keeping to its grade where it can. Add pins to steer it, and route it again with `--id`. `road check` says where it's too steep or needs a bridge. A road's grade is 0.15 at most, and a steep stretch downhill is flagged as a "wide gap": ease the ridge it crosses over a long slope, then `road level` it. A few tiny spots just over are fine. Reshaping the ground leaves portals where they were, floating or buried: put each back on the ground with `portal change --at`. A bridge is a template or slabs you place: put it square across the narrowest channel, its ends on the banks, and bend the road to meet it.

## Areas and worn ground

```sh
delvedit area add $W --point 820,600 --point 900,600 --point 900,680 --point 820,680 --notes "Round the inn."
delvedit worn add $W --point 820,600 --point 900,600 --point 900,680 --point 820,680 --surface cobbles
```

- An area is an outline that a quest objective, its marks on the map, an innkeeper's `restArea` or a faction names by id. `area list` says what names each, and one that's named isn't taken away.
- Worn ground is `earth`, `trodden` grass or `cobbles`. It goes over roads and never moves the ground. Its edge wanders 2 ft in and out, or its record's `fray`, 0 to 8.

## Check

| Command | What it finds |
|---|---|
| `validate $W --packages $P` | Anything that would stop the package being built |
| `check ready $W --packages $P` | What can't work as it is: roads, units, caves you can't leave, joins you can't walk through, portals and Linkstones joined to nothing that aren't open, a dungeon's rooms and mobs you can't walk to its graph's broken routes, and its spaces with no mass and paths with no marking, mobs that could attack you where a portal or Linkstone brings you, broken lore links, origins that can't be played, World joins that can't be |
| `review $W --zone ID --packages $P` | What's wrong in a zone, each with what to do about it. With `--show` it lists its hubs and mobs as they're judged, and with `--professions` whether each profession can level there |
| `zone check $W --id ID` | A zone's size, hubs and camps against [zone sizes](../../../docs/zones.md), and its neighbours |
| `check hubs $W --zone ID` | Hubs that can see each other over the ground |
| `check traps $W --zone ID --packages $P` | Places a character gets into and not out of |
| `walk $W --from X,Z --to X,Z` | The shortest way on foot or swimming, over the ground alone |
| `check profile $W --from X,Z --to X,Z` | Height and slope along a line |
| `check steepness`, `check heights` | Ground too steep to walk in a circle, and heights at points |
| `unit check $W --packages $P` | Units standing where they can't, or at the wrong levels |
| `lights $W --packages $P` | Lights that look wrong because too many kinds meet |

`validate`, `review`, `walk`, `check ready`, `check hubs` and `check traps` exit 1 when something's wrong. Run `validate` and `check ready` before you call any change done.
