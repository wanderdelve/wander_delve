---
name: edit-world
description: Review a Land's zone plan, check hub sight and traps, and batch location and cave edits with delvedit.
---

# Review a zone

Use a package source folder for FOLDER. Add `--land KEY` for a package with several Lands. Coordinates and distances are in feet.

- `delvedit map FOLDER --plan --zone ID --out plan.png` draws the zone's hubs, camps, locations, regions and forces. Combine it with `--flow` to see drainage. Use `--from X,Z --to X,Z` to crop or `--ft-per-px 4` to zoom in. The JSON lists names that didn't fit in `plan.unplacedLabels`.
- `delvedit check hubs FOLDER --zone ID` tests each pair in both directions, from 6 ft above the ground to a 20 ft roof. Only terrain blocks sight. A visible pair in either direction gives exit status 1.
- `delvedit check ready FOLDER --packages DIR` lists what on the Land can't work as it is, such as roads too steep, units under the ground, caves with parts cut off and zones with no locations. It also checks the package's lore links and its origins. Anything listed gives exit status 1.
- `delvedit review FOLDER --zone ID --packages DIR` lists what's wrong in a zone, each with what to do about it: its hubs' levels and quests, mobs too high for it, packs too spread out, roads, caves, gear no quest rewards and secrets. Anything listed gives exit status 1.
- `delvedit review FOLDER --zone ID --professions --packages DIR` says how easily each profession gains skill through the zone's levels, green, yellow or red, and what to add where one can't. Any stretch of red gives exit status 1. `delvedit profession sources FOLDER --name ID --packages DIR` shows where what its recipes use comes from.
- `delvedit walk FOLDER --from X,Z --to X,Z` finds the shortest way on foot or swimming, over the ground alone.
- `delvedit check traps FOLDER --at X,Z --radius 500` looks for places a character can enter but can't leave. Use `--zone ID` for a whole zone. Supply `--packages DIR` for structures from other packages.

# Move neighboring locations

Read the outlines with `delvedit location list FOLDER --zone ID`. Each record includes its points and any region. Put changes together in a JSON file and run `delvedit run FOLDER ops.json`. The final outlines must fit together. Validation failures leave the folder alone.

```json
[
  {"op":"locationSet","id":"east","points":[[300,100],[400,100],[400,200],[300,200]]},
  {"op":"locationSet","id":"west","points":[[100,100],[300,100],[300,200],[100,200]]}
]
```

# Connect cave points

Use `delvedit check entrance FOLDER --at X,Z --width 18` to try the terrain every 15 degrees, level and down. Choose a fit and use its mouth, yaw, width, length, slope and style in a `caveEntrance` operation with a network slug. Entrances are 16–24 ft wide and 16, 32, 48 or 64 ft long. The Land also needs 12 ft of clearance from other networks.

A passage point is **16–64 ft wide and 16–48 ft high**. Both dimensions default to 16 ft. Either end of a passage can be an entrance ID, a named point ID or a floor position in [x,y,z]. Give `net` if both ends are coordinates. A new destination gets a point ID in `cave-points`. Use the same ID in later operations.

```json
[
  {"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1","width":20,"height":16},
  {"op":"cavePassage","from":"p1","to":"e2"}
]
```

Use `{"op":"caveRemove","id":"e1"}` to remove an entrance. The result says whether the tube remains. Passages beyond the inner end and named points remain. Check for dead ends with `check traps` after carving.

More cave operations, each refused whole when it can't be done:

- `{"op":"caveSet","id":"e1","fields":{"width":20,"mouth":[804,8,820]}}` changes an entrance's `style`, `width`, `length`, `slope`, `yaw` or `mouth`, fills its old tube and carves the new one.
- `caveStamp` puts a piece into a network's air or rock: `{"op":"caveStamp","net":"den","kind":"pillar","at":[900,8,800],"size":[10,40,10],"yaw":90,"mirror":false}`. The kinds are ledge, alcove, pillar, stepDown, squeeze, overhang, switchback, spiral, arch, sinkhole, shelf, niche, squarePillar and cutStair. `size` is width, height and depth, 2 to 200 ft, and each kind has its own when it's left out. `at` is on the floor for most. `cave_stamps.rs` says where it is for each.
- `{"op":"caveBrush","net":"den","work":"carve","shape":"sphere","at":[900,12,800],"radius":8}` polishes the rock by hand. `work` is carve, fill, smooth or flatten. `shape` is sphere, cylinder, box (with a `radius`, or a `size` of width, height and depth) or block, the one 4 ft voxel `at` is in. Flatten brings floors to `level`, or ceilings with `"face":"ceiling"`. A brush reaches 4 to 64 ft.
- `caveRoughOut` carves caverns and the passages between them, and makes the network if there's none. See below.
- `{"op":"caveMove","net":"den","by":[16,4,-8]}` moves a whole network, a multiple of 8 ft across and 4 up or down, with its objects, entrances and points. The ground is brought to its mouths and lifted to 2 ft over its air, by 32 ft at most. The result warns where that isn't enough, and lists the mouths it unlocked.
- `{"op":"caveLock","id":"e1","locked":true}` keeps the ground at an entrance's mouth, and the entrance, as they are till it's unlocked.
- `{"op":"caveDress","id":"e1"}` puts stones or timbers round an entrance's mouth, from a template tagged `mouth`, the entrance's style (`natural` or `mine`) and the ground's slope there (`gentle`, `sloped`, `steep` or `cliff`), or from the `template` it names. Give `run` `--packages` to use other packages' templates. They move with the cave, and dressing it again replaces them.
- `caveRename` (`net`, `to`), `caveScore` (`net`, `score`), `caveTheme` (`net`, `theme`) and `caveHewn` (`net`, `hewn`) change a network's name and look. A null score or theme takes it away.
- `{"op":"caveRemove","net":"den"}` takes away a whole network with its entrances, points and objects.
- `{"op":"caveNetworks"}` lists the networks with their entrances and points.

A change to the ground that would open a cave's roof, bury its mouth or run into it is refused, and so is one at a locked mouth. Erosion leaves the ground there as it was.

# Rough out a cave

```json
{"op":"caveRoughOut","net":"den","seed":5,"density":0.4,
 "caverns":[
   {"id":"hall","shape":"pillared","at":[1080,72,960],"size":[160,40,140],"yaw":20},
   {"id":"rift","shape":"chasm","at":[1340,60,1020],"size":[64,96,200],"mirror":true}],
 "connections":[{"from":"e1","to":"hall"},{"from":"hall","to":"rift","style":"wide"}]}
```

- A cavern's `at` is the middle of its floor. Its `size` is width, height and depth, 16 to 400 ft. The shapes are dome, hall, shaft, crescent, funnel, pillared, split, twin, grotto, gallery, chasm and cathedral, and square, hewnShaft, timbered and track for a mine. `cave_caverns.rs` says what each is and gives a size that suits it.
- A connection joins caverns, or one of the network's entrances or points, by id. Its style is winding, wide, squeeze, ramped or hewn. It finds its own way under the ground and clear of other networks. One with no way is left out, with a warning.
- `density`, 0 to 1, is how many side pockets and dead ends the passages get. The same `seed` gives the same cave.
- The air adds to what's there, and the description isn't kept. Undo, or remove the network, to try another.
- The result warns of places a character can't get to or out of. Fix those before going on.
