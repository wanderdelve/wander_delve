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

It tries every 15°, level and down, and lists the fits. No fits usually means the slope's too gentle or the rock too thin: go further up the hill, or steepen the face. Copy the fit you want into a `caveEntrance`. An entrance is 16 to 24 ft wide and 16, 32, 48 or 64 ft long, in the `natural` or `mine` style. Its id is its own on the whole Land.

## Carve it

```json
[
  {"op": "caveEntrance", "net": "den", "id": "denmouth", "at": [8600, 3400], "mouth": [8600, 39, 3410],
   "yaw": 180, "width": 20, "length": 64, "slope": "down", "style": "natural"},
  {"op": "caveRoughOut", "net": "den", "seed": 5, "density": 0.3,
   "caverns": [
     {"id": "hall", "shape": "split", "at": [8600, 16, 3180], "size": [144, 40, 96]},
     {"id": "shrine", "shape": "grotto", "at": [8480, 4, 2960], "size": [80, 32, 80]}],
   "connections": [{"from": "denmouth", "to": "hall"}, {"from": "hall", "to": "shrine", "style": "ramped"}]},
  {"op": "caveDress", "id": "denmouth"}
]
```

The result gives where the entrance's tube ends, how each passage went, and warnings. Start caverns from where the tube ends: their `at` is the middle of their floor.

| Cavern | For |
|---|---|
| dome, grotto, crescent | ordinary rooms |
| hall, pillared, gallery, cathedral | big rooms, a boss or a camp |
| split, funnel, twin | rooms on two levels, or two rooms in one |
| shaft, chasm | a drop, or a bridge over one |
| square, hewnShaft, timbered, track | a mine's rooms, stair and drifts |

- `size` is width, height and depth, 16 to 400 ft. Each shape has one that suits it, used when you leave `size` out. `yaw` turns it and `mirror` flips it.
- A connection joins caverns, entrances or points by id. Styles: `winding` is 40 to 48 ft wide, `wide` 56 to 72, `ramped` climbs up to 1 in 2, `hewn` is a mine's square drift, and `squeeze` is 8 to 10 ft wide, for 64 ft at most.
- `density`, 0 to 1, adds side pockets and dead ends. Keep it under 0.4, or the way on gets hard to find. The same `seed` gives the same cave.
- A connection with no way through is left out, with a warning. Move a cavern or try another style.
- For one plain tube, use `{"op": "cavePassage", "from": "denmouth", "to": [8600, 8, 3200], "id": "p1", "width": 24, "height": 20}`.
- To try another layout, go back and carve again. Carving twice only adds air.

## Shape the rooms

- `{"op": "caveStamp", "net": "den", "kind": "pillar", "at": [8620, 16, 3180], "yaw": 90}` puts in one piece. Ledge, alcove, niche, shelf, overhang and pillar break up a wall or floor. Switchback, spiral and cutStair climb. Arch, squeeze, stepDown and sinkhole change how you pass. Most go on the floor at `at`, facing `yaw`, and `size` is width, height and depth.
- `{"op": "caveBrush", "net": "den", "work": "smooth", "shape": "sphere", "at": [8600, 20, 3180], "radius": 12}` touches up by hand. `work` is carve, fill, smooth or flatten, which takes a `level`. `shape` is sphere, cylinder, box or block.
- `{"op": "caveHewn", "net": "den", "hewn": true}` and `{"op": "caveTheme", "net": "den", "theme": "stock-grounds:jagged"}` set its rock. `caveScore` sets its music.

## Dress and fill it

- `caveDress` puts stones or timbers round a mouth that suit its style and slope. Run it last, since moving the entrance means dressing it again.
- Place objects at heights of their own, just over the floor: `delvedit object place $W --kind stock-objects:ID --at 8600,3180 --y 16`. Light the way on and the things worth seeing, and leave corners dark.
- Place mobs with `unit place` and a `--y`. Spawn areas scatter over the ground above, so they don't reach a cave.

## Change it

- `caveSet` changes an entrance's `fields`, such as `width`, `yaw` or `mouth`, and carves it again.
- `caveMove` moves a whole network `by` [x, y, z], a multiple of 8 ft across and 4 up or down. It lifts the ground to cover it, and warns where it can't.
- `caveRename` takes `net` and `to`. `caveRemove` takes an entrance's `id`, or a `net` to take it all.
- `{"op": "caveLock", "id": "denmouth", "locked": true}` keeps the ground at a mouth as it is.
- A change to the ground that would open a cave's roof or bury its mouth is refused. Networks keep 12 ft of rock between them.

## Check it

1. `delvedit check traps $W --at 8600,3200 --radius 400 --packages $P` finds floors you can't get back from.
2. `delvedit check ready $W --packages $P` finds parts cut off from a mouth.
3. Render it: the mouth from where players come, each cavern from where they enter it, and its far end looking back. Give each camera a height of its own, about 6 ft over the floor and clear of the walls, or it looks out from inside the rock.
4. Read the renders as a player would. Is the way on clear? Does each room look unlike the last?

Caves hold no water yet. For a sea cave, see [landform](../landform/SKILL.md).
