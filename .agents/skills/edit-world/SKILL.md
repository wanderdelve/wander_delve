---
name: edit-world
description: Review a Land's zone plan, check hub sight and traps, and batch location and cave edits with delvedit.
---

# Review a zone

Use a package source folder for FOLDER. Add `--land KEY` for a package with several Lands. Coordinates and distances are in feet.

- `delvedit map FOLDER --plan --zone ID --out plan.png` draws the zone's hubs, camps, locations, regions and forces. Combine it with `--flow` to see drainage. Use `--from X,Z --to X,Z` to crop or `--ft-per-px 4` to zoom in. The JSON lists names that didn't fit in `plan.unplacedLabels`.
- `delvedit check hubs FOLDER --zone ID` tests each pair in both directions, from 6 ft above the ground to a 20 ft roof. Only terrain blocks sight. A visible pair in either direction gives exit status 1.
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
- `{"op":"caveMove","net":"den","by":[16,4,-8]}` moves a whole network, a multiple of 8 ft across and 4 up or down, with its objects, entrances and points. The ground stays as it is. The result warns of each entrance that no longer fits it.
- `caveRename` (`net`, `to`), `caveScore` (`net`, `score`), `caveTheme` (`net`, `theme`) and `caveHewn` (`net`, `hewn`) change a network's name and look. A null score or theme takes it away.
- `{"op":"caveRemove","net":"den"}` takes away a whole network with its entrances, points and objects.
- `{"op":"caveNetworks"}` lists the networks with their entrances and points.
