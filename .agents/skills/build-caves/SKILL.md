---
name: build-caves
description: Design and carve a cave network with delvedit, such as a lair, a mine, a camp's burrow or a way through a hill, with its mouths, caverns, passages, stone and dressing, then check and render it. Use when asked for a cave, mine or tunnel, or when a zone's plan calls for one, working with the author or alone.
---

# Build a cave

[edit-world](../edit-world/SKILL.md) has the commands and how to work safely. Cave changes are operations in a `delvedit run` file. A network is one connected cave, named by a slug, and what's stored is its air: the description you carve from isn't kept. So commit before each carve, and keep your operations file beside the package till the cave's done.

## Settle the idea first

With an author, ask these one at a time, and skip what its note already says. Alone, decide them from the zone's plan.

1. **What's it for?** A camp's home, a boss's lair, a mine, a way through, a place to find something.
2. **Who made it?** Water and time, or hands. That picks natural or hewn, and the theme of its stone.
3. **How do players move through it?** In and out the same way, round a loop, or out the far side. A loop back to the mouth saves a walk once it's cleared.
4. **What's at the end?** The boss, the prize, or the view.

Write the answers in the cave's note: `delvedit note change $W --id caves/den --fields '{"name": "The den", "what": "...", "inside": "..."}'`.

## Lay it out

- Give it a spine from the mouth to the end, with a side way or two off it. Caverns are the places, and passages the pauses between them.
- Vary the caverns. Follow a low one with a high one, and don't use one shape twice running.
- Bend the passages. A passage you can see right down is dull, and about 120 ft is as far as a player should see in one.
- Put fights in caverns and wide passages, never in a squeeze.
- Where a floor drops too far to climb, leave a way round.
- Small caves have 2 or 3 caverns, a camp's home 4 to 6, a big mine more.

## Give it mouths

A mouth needs a slope to open into. An entrance doesn't reshape the hill, so shape its face first ([landform](../landform/SKILL.md)). Then see what fits there:

```sh
delvedit check entrance $W --at 8600,3400 --width 20
```

It tries every 15°, level and down, and lists the fits. No fits usually means the slope's too gentle or the rock too thin: go further up the hill, or steepen the face. Copy the fit you want into a `caveEntrance`. Every `yaw` the cave operations take or print is in degrees, clockwise from above, with 0 facing south (+z) and 90 facing west, as delvedit counts every turn. An entrance is 16 to 24 ft wide and 16, 32, 48 or 64 ft long, in the `natural` or `mine` style. Its id is an `e` and a number, such as `e1`, its own on the whole Land.

## Carve it

```json
[
  {"op": "caveEntrance", "net": "den", "id": "e1", "at": [8600, 3400], "mouth": [8600, 39, 3410],
   "yaw": 180, "width": 20, "length": 64, "slope": "down", "style": "natural"},
  {"op": "caveRoughOut", "net": "den", "seed": 5, "density": 0.3,
   "caverns": [
     {"id": "hall", "shape": "split", "at": [8600, 16, 3180], "size": [144, 40, 96]},
     {"id": "shrine", "shape": "grotto", "at": [8480, 4, 2960], "size": [80, 32, 80]}],
   "connections": [{"from": "e1", "to": "hall"}, {"from": "hall", "to": "shrine", "style": "ramped"}]},
  {"op": "caveDress", "id": "e1"}
]
```

The result gives where the entrance's tube ends, how each passage went, and warnings. Start caverns from where the tube ends: their `at` is the middle of their floor.

| Cavern | For |
|---|---|
| dome, grotto, crescent | ordinary rooms |
| hall, pillared, gallery, cathedral | big rooms, a boss or a camp |
| split, funnel, twin | rooms on two levels, or two rooms in one |
| shaft, chasm | a drop, or a bridge over one |

A chasm leaves ledges up its walls that no one can reach, which `check ready` lists as unreached. For a descent you walk, use a funnel with a ramped connection down into it.
| square, hewnShaft, timbered, track | a mine's rooms, stair and drifts |

- `size` is width, height and depth, 16 to 400 ft. Each shape has one that suits it, used when you leave `size` out. `yaw` turns it and `mirror` flips it.
- A connection joins caverns, entrances or points by id. Styles: `winding` is 40 to 48 ft wide, `wide` 56 to 72, `ramped` climbs up to 1 in 2, `hewn` is a mine's square drift, and `squeeze` is 8 to 10 ft wide, for 64 ft at most.
- `density`, 0 to 1, adds side pockets and dead ends. Keep it under 0.4, or the way on gets hard to find. The same `seed` gives the same cave.
- A connection with no way through is left out, with a warning. Move a cavern or try another style.
- For one plain tube, use `{"op": "cavePassage", "from": "e1", "to": [8600, 8, 3200], "id": "p1", "width": 24, "height": 20}`.
- To try another layout, go back and carve again. Carving twice only adds air.

## Draft it from masses

A dungeon flow's cave masses can be drafted into a network in one go: `{"op": "caveDraft", "net": "warren", "seed": 1}`, with the flow open: `delvedit run $W ops.json --flow ID`. Each cave mass becomes a cavern filling it, in the shape `mass set --cavern` names, or the kit's shape nearest its size. Its markings become ways by kind: a door a winding passage, stairs a ramped one, a gap a squeeze, and a hole or stacked ladder a 16 ft shaft. A marking to a structure mass becomes a join from the doorway of the structure standing there, so draft and place the structures first. Stairs or a door to a surface mass become a join opening onto it. Each cavern's kept as a cave point named for its mass, with the mass's graph space, for passages to aim at. It drafts into a new network only. What it couldn't lay is listed under `unsettled`.

## Shape the rooms

- `{"op": "caveStamp", "net": "den", "kind": "pillar", "at": [8620, 16, 3180], "yaw": 90}` puts in one piece. Ledge, alcove, niche, shelf, overhang and pillar break up a wall or floor. Switchback, spiral and cutStair climb. A cutStair has to be at least as deep as it is high, or nobody can climb it. Arch, squeeze, stepDown and sinkhole change how you pass. Most go on the floor at `at`, facing `yaw`, and `size` is width, height and depth.
- `{"op": "caveBrush", "net": "den", "work": "smooth", "shape": "sphere", "at": [8600, 20, 3180], "radius": 12}` touches up by hand. `work` is carve, fill, smooth or flatten, which takes a `level`. `shape` is sphere, cylinder, box or block. `radius` is 4 to 64 ft: build a bigger mound, such as a hoard's pile of gold, from rings of overlapping fills, then smooth it. Filling under a ledge makes a new floor higher up, not a slope.
- Carving or flattening beside a ledge cuts sheer sides. Anyone who steps off the ledge lands below it, and that's a trap unless the floor below has a way back up somewhere. Don't fill or cut at the spot `check ready` names. That spot is only where you land, and the place may be the whole floor below. Give it a way back up: a ramp, or a cut through the lower side of what you dropped from.
- `{"op": "caveHewn", "net": "den", "hewn": true}` and `{"op": "caveTheme", "net": "den", "theme": "stock-objects:jagged"}` set its rock, one of stock-objects' `cave-themes`. `caveScore` sets its music.
- A package's own theme goes in its `assets/cave-themes/`, a `<id>.cave-theme.json` with a `<id>.json` metadata file beside it, and is named `<package>:<id>` in `caveTheme` and `caveRegion`. Check each field's type against `schema/cave-theme.schema.json`: one that's wrong, such as `"fine": true` where a share goes, leaves the theme out with no error from validate, and `check ready` says only that the region's theme isn't there.
- A cave theme (a `cave-themes` asset) is a network's whole rock: `rock` and `floor` colours, `grain`, textures, and how the rock varies. `strata` bands it (`color`, `every` ft, `strength`), as basalt flows or sandstone do. `streaks` run down its walls from seeps (`color`, `strength`). `patches` blot it with lichen, soot or salt (`color`, `size` ft, `share`). `veins` line the cracks between blocks of it (`color`, `strength`, `size` ft, `width`, `fine`), and with a `glow` (`color`, `share`) they shine by themselves, as lava seams or glowing crystal do. Glowing veins don't light what's near them. `contrast`, `wear` and `sheen` change how its textures, worn floors and wet shine show. `floors`, `walls` and `ceilings` each set apart any of that on rock facing that way: `color`, `grain`, `texture`, and any of strata, streaks, patches, veins, contrast, wear and sheen, in place of the theme's own, blended by how the rock faces. Use them to keep a floor quieter than its walls, such as lava seams that glow on the walls but only faintly underfoot.
- A region draws part of a network in a theme of its own: `{"op": "caveRegion", "net": "den", "theme": "stock-objects:basalt", "sphere": {"at": [x, y, z], "radius": 30}}`, or a `prism`, a level polygon standing between two heights: `{"points": [[x, z], ...], "low": y, "high": y}`. Give `"cavern": "hall"`, a mass's id or a drafted cave point's, to take in that whole cavern, out past its walls and up past its roof. Each new region goes last, and where regions overlap the last one's drawn, over the network's own theme. A region blends into what's round it over 8 ft at its edge. Its theme's scatters, decals and clutter fill it too. Give `id` to change one in its place, and `"remove": true` to take it away. Use them for a stretch of wall, a hot room in a cool cave, or a cavern that looks apart; keep a network's lights and fog the same throughout, or make it its own network, joined on. `check ready` lists a region whose theme isn't there.
- A theme's `scatters` fill its networks as a biome's fill the ground: `objects`, `spacing`, `scale`, `stands` (feet across, so each set grows in patches of its own, mixing only at their edges, rather than as confetti), and `where` with `surface` (`floor`, `ledge`, `wall`, `ceiling`) and bands in feet for `headroom`, `width`, `wall`, `mouth`, `cliffTop`, `cliffFoot`, `lava` and `water`. `lava` and `water` count along the floor from the nearest pool's edge, 0 in it, and a pool down a drop of 16 ft or less has its edge at the drop's top. A ceiling's things take the bands of the floor under them, so drips can hang over lava. `{"op": "caveScatter", "net": "den", "seed": 3}` places them, or "Scatter its theme's things" in the cave's panel. It replaces what it scattered before and keeps what you placed. Things stand on the floor, hang from the ceiling with their pieces at y 0 or below, or sit on a wall with their back at x 0 facing +x. A ledge is a floor 12 ft wide or less beside a drop of 8 ft or more.
- A theme's `decals` are laid by the same fill: `marks` (`seams`, `runes`, `fungus`, `embers`, `cracks`, `soot`, `damp`, `moss`), `spacing`, `size` in feet, 4 to 8 if left out, and `where` as a scatter's. Each lies on the rock and follows its shape, its picture the mark's on that surface. Seams, runes, fungus and embers glow. They're kept in `caves/<network>.decals.jsonl`.
- Lay one by hand with `{"op": "caveDecal", "net": "den", "mark": "runes", "at": [x, y, z]}`, a spot on the rock. It faces down onto a floor unless you give `facing`, the way into the rock: `[0, 1, 0]` up into a ceiling, or level into a wall, where it stands upright. Give `size` in feet, or `[across, up]`, 6 if left out, and `up` to turn its picture. Give `id` to change one, and `"remove": true` to take it away. The fill leaves those laid by hand.
- A theme's `clutter` grows walk-through things on its floors as a biome's clutter grows on the ground, never stored: `kind`, `per` to a 4 ft square, and `patches`. It grows on every floor up to 50 degrees, each level on its own. Use it for grit, pebbles and small fungus, and `scatters` for anything a player would notice or bump into.
- Pools put water or lava in a network: `{"op": "cavePool", "net": "den", "at": [x, y, z], "level": 12, "liquid": "water"}`, with `"flow": {"way": 90, "speed": 3}` for moving water, `"id"` to change one, and `"remove": true` to take it away. Its `at` must be in the cave's air, a foot or two over the floor, not on the floor itself. A pool floods all the air joined to its spot below its level, held in by the rock, and never air open to the sky at a mouth. A low level makes a pool, a high one a lake, and one over a passage's ceiling fills it, a sump you swim through with no air. Make a river a chain of pools, each a little lower than the last. Characters swim and drown in water as in a Land's, and mobs keep to their `water` rules. A moving pool spills over its lip as a fall into a lower pool within 12 ft down its flow. Lava glows, holds you up 3 ft into it, slows you to a wade, and burns 5% of your health each second; mobs never go in it. It lights the rock round it warm, farther the bigger it is, in patches that roll slowly; set `"light": {"on": false}` to light nothing, `reach` or `strength` to scale it, or `"steady": true` to hold it still. Light a lava cave with its lava before placing lamps.
- Swimming starts at 4.5 ft deep, and deep water breaks a fall. A pool meant to catch a jump needs its floor well under the bed round it: flatten its bowl with `caveBrush`'s `flatten` and a low `level`. That also clears the small pockets a carved bowl leaves under the water, which `check ready` flags as unreached.

## Join it to another

A join is a piece you walk through from one network into another, or into one from a building's cellar or the open. It has its own look and isn't meant to match either side, so each network keeps its own rock and music. Two networks can have any number of joins, at any heights.

```json
{"op": "caveJoin", "net": "den", "at": [8600, 16, 3180], "to": [8720, 12, 3180], "style": "crack", "width": 10, "height": 12}
```

- `at` is near the floor of the cave it starts in. Give `to`, a point in the other cave, or `yaw`, the way to go till it meets one. It finds both walls, and clears the rock in front of each end.
- For a cellar, give `structure`, the placed structure's id, in place of `net`. The cellar needs a doorway in its outside wall, under the ground. It goes straight out of the doorway. With more than one such doorway, give `at` too.
- For a way in from the open, give `"open": true` in place of `net`, with `at` on the ground, a slab or a structure's floor, and `to` or `yaw`. Where its block stands bare of the ground, from where the ground first comes up over its bottom to where it covers its top by a foot, the ground gives way round it, as round a cellar, and you can stand on its top. Use it for a dungeon's way out of a cave onto a hall's floor or a courtyard, or a mouth in a hillside.
- Styles: `crack` narrows upward, `arch` is dressed stone, `timbered` is a mine's. `theme` names a cave theme to draw it in instead.
- It's 6 to 32 ft wide, 8 to 32 tall, and goes through 96 ft of rock at most, no steeper than 50°. Run a passage nearer first for a longer way. It needs 3 ft of ground over its way through, so one out of a 12 ft cellar can be 9 ft tall.
- `caveJoinSet` changes its `width`, `height`, `style` or `theme`, in `fields`. `caveRemove` takes its `id`.
- A network with no mouth is fine when it's joined to one that has one.

## Dress and fill it

- `caveDress` puts stones or timbers round a mouth that suit its style and slope. Run it last, since moving the entrance means dressing it again. Give `join` in place of `id` to dress a join's open end: a crack or arch is dressed as a natural mouth, a timbered one as a mine's, its lintel on the rim where the ground first covers the join.
- Place objects at heights of their own, just over the floor: `delvedit object place $W --kind stock-objects:ID --at 8600,3180 --y 16`. Light the way on and the things worth seeing, and leave corners dark.
- Place mobs with `unit place` and a `--y`, a floor's height from `details`, whose `ground` lists `cave_floors` under the point, lowest first, each with its height, how steep it is and whether a character walks it; or give a spawn area a `cave` naming the network, and its mobs scatter over that cave's walkable floors, every level its outline holds, in place of the ground above.
- Hold a boss to its room with a leash: `delvedit unit change $W --id ID --set '{"leash": {"corners": [[X, Z], ...], "heights": [LOW, HIGH]}}' --packages $P`. Once the boss stands outside it, it goes home and heals, wherever its target is. Leave out `heights` for any height. Heights count its feet: on a cave's floor they're at the floor, and swimming they're about 4 ft under the water's top, so a room with a pond needs heights reaching below it. Without a leash, a mob gives up 150 ft from home. Moving the boss leaves the leash where it is, and `unit check` points out a boss standing outside its own.

## Change it

- `caveSet` changes an entrance's `fields`, such as `width`, `yaw` or `mouth`, and carves it again.
- `caveMove` moves a whole network `by` [x, y, z], a multiple of 8 ft across and 4 up or down. It lifts the ground to cover it, and warns where it can't.
- `caveRename` takes `net` and `to`. `caveRemove` takes an entrance's or a join's `id`, or a `net` to take it all.
- A network's joins go with it as it's renamed. Moving it lays them again, and `unjoined` says which no longer reach and are gone. Removing it removes them.
- Moving a building leaves its join where it was. `check ready` says so: take the join away and place it again.
- `{"op": "caveLock", "id": "e1", "locked": true}` keeps the ground at a mouth as it is.
- A structure can stand in a cave. Place it with its ground floor on a cavern's floor. One 8 ft or more under the ground at its anchor is buried, so the ground over it stays. `{"op": "caveSink", "net": "den", "structure": "hall"}` opens its space in the network's rock, 2 ft round its floors and over its top. Use it for a hall sunk into a cavern's wall with its open end facing the cavern, or for one standing where the roof is too low.
- A change to the ground that would open a cave's roof or bury its mouth is refused. Networks keep 12 ft of rock between them, and from other networks' joins.

## Check it

1. `delvedit check traps $W --at 8600,3200 --radius 400 --packages $P` finds floors you can't get back from.
2. `delvedit check ready $W --packages $P` finds parts cut off from a mouth, places you can get into but not out of, and joins whose ends open onto rock or aren't at a doorway. It walks the floors the game bakes, a foot at a time, so where it and `check traps` disagree about a cave, go by it. Each place you can't get out of comes with its floor in square feet, the edge you get in from and where you land. One the size of a room or more means a whole floor with no way back up. Gaps too small for a person, as between objects, are left out. To test it, block a way in a copy of the package and see the far side come up unreached.
3. `delvedit check path $W --from 1860,-108,1790 --to 1870,12,1986 --packages $P` finds the way a walker takes between two points, climbing and dropping as play does, but not up ladders. Give each point the height of the floor you mean. It exits 1 when there's no way. Use it to find where a way breaks: probe from inside a stuck place to past its edge, then shorter legs until one fails, and read the floors along that leg with `details --at`. Over a few hundred feet it can miss a way that's there, so trust a short leg that fails over a long one. It walks a point, not a body, so it slips through gaps between objects and under overhangs too low for a person: where it finds a way out that `check ready` doesn't, look at what's placed there before trusting it.
4. Render it: the mouth from where players come, each cavern from where they enter it, and its far end looking back. Give each camera a height of its own, about 6 ft over the floor and clear of the walls, or it looks out from inside the rock.
5. Read the renders as a player would. Is the way on clear? Does each room look unlike the last?
6. To see the floors a character walks, render with `--caves walkable` from over the cave, looking down. The ground's left out, so the floors read as a plan: green where a character walks, amber where only a mob climbs, and red along each lip a character drops off and can't walk back up. Fix a red lip with a ramp, or a way round.

For a sea cave open to the sea, see [landform](../landform/SKILL.md).
