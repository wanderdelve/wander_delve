---
name: landform
description: Shape single landforms that read as real, such as hills, ranges, valleys, cliffs, mesas, canyons, rivers and shores, with delvedit's ground commands, walkable where play needs it and walled on purpose where not, then check them by profile and by renders. Use whenever you raise, dig or carve a landform, alone or while laying out a zone.
---

# Shape a landform

The job is one landform at a time, so it looks like the real thing up close. [edit-world](../edit-world/SKILL.md) has the commands and how to work safely.

## How to work

1. **Say what it is.** Its size and height in feet, and how players meet it: crossed, climbed, walked round, or seen from far.
2. **Build the big form first.** Real land and terrain artists both go main shape, then what cuts it, then detail at a third to a fifth of the size. Detail won't save a form that's wrong at its size. Here that's `ridge`, then `valleys`, then `erode`, then the small brushes.
3. **Check by numbers.** Run a profile across it at each place that matters. `walls` lists the stretches over 50°, and `percent` shares the line between bands of slope. Keep the step at 16 ft or less across a cliff, since a longer one averages it down.
   ```sh
   delvedit check profile $W --from 800,200 --to 800,1800 --step 16
   delvedit check steepness $W --at 800,900 --radius 300
   ```
4. **Check by eye.** Render one view from above, tilted down 25 to 40°, and one at eye level from where players come at it. Renders draw about 2,500 ft out, so stay close, and map anything wider. Judge height by the profile, not the picture.
5. **Go back rather than pile on fixes.** Commit before each form, and restore when one goes wrong.

## Walkable on purpose

- Characters walk up to 50°. Steeper is a wall: use it where you mean to stop travel, and nowhere else.
- Real slopes sit well under that. Soft hills are 15 to 30°, steep land 30 to 35°, scree 32 to 36°. Ground over 40° that isn't rock reads wrong.
- A wall longer than about 1,000 ft needs a way up: a gap, a gully or a scree slope.
- Check each crossing with `delvedit walk` after a change. Hub spots, roads and openings have to stay walkable.

## The ridge command

Most high ground starts as a `ridge`: a crest through points, its two ends on the ground, each side falling at its own angle till it meets the ground.

```sh
delvedit ridge $W --roughness 5 --point 400,2000 \
  --point 1500,1700,500,28,32,28,32 \
  --point 2600,2100,340,28,32,28,32 \
  --point 3800,1800,620,28,32,28,32 \
  --point 5000,2000,,28,32,28,32
```

- A point is `X,Z,HEIGHT`, the height over the sea, not over the ground.
- The four angles are the sides at this point, left then right looking along the crest, and the sides at the point it joins. **Give all four.** A side left out is 60°, a wall.
- An end has no height: `X,Z,,LEFT,RIGHT,LEFT,RIGHT`. The first point takes no angles.
- `:N` joins a point to point N, to branch. Three crests at most meet at a point.
- Joined points are up to a mile apart. Where ridges cross, the higher ground wins.
- How far a side reaches is its height over the tangent of its angle: 500 ft at 30° runs 870 ft out.

## Landforms

### Hills

- A real hillside is convex at the top, straight in the middle and concave at the foot. Cones, domes, and hills all one size read fake.
- Small hills: several `raise` brushes of different sizes, overlapping, longer than they're wide. `raise` gives a soft dome, steepest halfway out: 220 ft over a 500 ft radius peaks near 34°.
- Bigger ones: a low `ridge` with sides of 12 to 20°, then `erode --style hills`.
- Neighbours should differ in height and footprint by a quarter or more.

### Ranges

- A crest's height varies along it, with a saddle between every two peaks. Give a pass its own low point, and vary the others by a quarter or more.
- Spurs leave the crest at 45 to 75°, about half the range's half-width apart, with valleys between. Branch them with `:N`, or draw each as a ridge that starts on the crest.
- Make one flank gentler than the other.
- Then cut it. `valleys` carves the main valleys and softens everything, and `erode` cuts the gullies. Take in the range and the ground its water runs to:
  ```sh
  delvedit valleys $W --area 200,500 --area 5200,500 --area 5200,3500 --area 200,3500
  delvedit erode $W --area 200,500 --area 5200,500 --area 5200,3500 --area 200,3500 --style mountains
  ```
- Both lower the peaks, so draw them taller than you want them.
- Checked: flanks under 35° but where you mean rock, and each pass walkable all the way.

### Valleys

- A stream's valley is a V with 25 to 35° sides, narrow at its head and widening to a flat floor. A glacier's is a U with walls over 40° and side valleys hanging over it. Both fall fastest near the head.
- Most valleys are the low ground between what you raised. Raise the sides and let `valleys` join them.
- A stream's valley winds between spurs, so you can't see far along it. A straight trough over 1,000 ft reads cut.
- Checked: `map --flow` shows one stream down it and no pit on its floor.

### Cliffs and scarps

- A real cliff is a face over 50° standing on a scree slope of 32 to 36°. A wall straight onto flat ground reads fake.
- Draw a scarp as a lopsided ridge, its face 70 to 80° and its back 10 to 20°:
  ```sh
  delvedit ridge $W --point 400,900 --point 800,1000,240,78,15,78,15 \
    --point 1300,850,250,78,15,78,15 --point 1700,1050,245,78,15,78,15 \
    --point 2200,900,,78,15,78,15
  ```
- Wander the points in and out every 300 to 500 ft, for bays and headlands. Keep the tops within a few feet of each other, since a cliff is one band of rock.
- Add the scree as low ridges or raises along the foot, reaching a third to half of the way up.
- Leave the way up as a gap between two scarps, or a `ramp` through one.
- A sea cliff has no scree. Stand it on a flat rock shelf.

### Mesas and buttes

- A flat top, a rim of cliff, and scree below. A mesa is wider than it's tall, a butte narrower. Buttes stand in front of the main scarp, smaller further out, at the same height.
- `flatten` makes both the top and the walls. It brings the ground to its height over its inner half, and eases to the ground round it over the rest. Overlapping ones at the same height never stack, so lay one big one for the middle and smaller ones all the way round it for a steep, uneven rim. A few of them:
  ```json
  [
    {"op": "flatten", "at": [8500, 3000], "radius": 700, "to": 230},
    {"op": "flatten", "at": [8950, 2950], "radius": 260, "to": 230},
    {"op": "flatten", "at": [8600, 3400], "radius": 280, "to": 230},
    {"op": "flatten", "at": [8080, 3020], "radius": 260, "to": 230}
  ]
  ```
- The wall is half the radius wide, so how steep it is goes with the drop. A radius under twice the drop makes a wall of over 55°. Four times the drop makes a slope you can walk up.
- Lay scree round the foot.

### Canyons

- In layered rock the walls step: cliff, bench, cliff, each band the same height on both sides.
- Dig into high ground, or the floor ends up under the sea.
- Work down with lines of `flatten` brushes 90 ft apart along the canyon, as for a mesa. First rows of them across the whole width at the top bench's height, then fewer rows at the next, then one row at the floor. Each brush's radius is twice the drop or less. Write the list with a short script, since a canyon takes a couple of hundred.
- Wander the line, and taper both ends.
- Checked: 340 ft ground with benches at 240 and 150 and a floor at 60, radii 200, 180 and 150, gave six walls across it, each with a flat bench or the floor below.
- `water dig` then cuts the stream's channel along the floor.
- Leave a way down: a side gully, or a `ramp` through each band.

### Rivers

- A river bends every 10 to 14 channel widths, no two bends alike. Steep reaches run nearly straight, and bends belong on low ground.
- Shape land that already drains, see where `map --flow` puts the stream, and set the river there with `water river`, a stretch at a level.
- Valleys widen downstream. Where a stream leaves high ground for flat land it spreads a fan, 5 to 10° at its top and 1 to 3° at its foot.

### Shores

- Sand runs 2 to 6° into the water, gravel 7 to 12°. Bays curve tight behind a headland and straighten further along.
- Grade a beach with `ramp` across the shoreline, or `smooth`. `water shallows` shelves the sea floor up without moving the coast.

### A sea cave

Raise the headland. Make a scarp at its tip with no scree, and put the cave's mouth at the cliff's foot where the scarp eases into a beach, so it's reached on foot. Caves hold no water yet. [build-caves](../build-caves/SKILL.md) does the rest.

## What gives a fake away

- Every slope the same angle: the profile's percents all in one band.
- Straight edges or crests over about 300 ft.
- Mirror symmetry across a ridge, valley or bay, or neighbours the same size.
- A steep face with nothing below it: no scree, fan or bar.
- A round outline from a single brush.
