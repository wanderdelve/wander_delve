---
name: make-structure
description: Design a building, ship or template with delvedit, as floor plans with walls, openings, stairs, roofs and fixtures sized for the game's camera, then furnish, place and render it. Use when asked for a new building, structure or template, or a set of them.
---

# Make a structure

Three things, from the biggest down:

- A **structure plan** is a building or ship drawn as floors. It's placed by reference, so a change to its plan can reach every copy.
- A **template** is a group placed together: structures by reference, objects and slabs copied in. A furnished cottage is a template, and so is a camp.
- An **object kind** is one prop, built from simple shapes.

[edit-world](../edit-world/SKILL.md) has the commands and how to work safely.

## Ask first

One at a time, skipping what the request answers:

1. What is it, who uses it, and where does it stand: a town, a farm, a roadside, a ruin?
2. How big, and how many floors? Offer a size from [building sizes](../../../docs/structures.md), about twice real ones so the camera fits.
3. What's inside? Is it whole or a ruin?

For a set, agree on the list first, then make 5 to 10 at a time in one collection.

## See what there is

```sh
delvedit structure library $W --packages $P        # structures to place
delvedit template list $W --packages $P
delvedit object-kind list $P/stock-objects          # fixtures and furniture
delvedit structure-plan show $W --id ID --packages $P
```

Read a plan close to yours before you draw. Copying one and changing it is the surest way to a sound plan.

## Draw it

`structure-plan add --name NAME --fields JSON` makes it. Then build it up with `change`, and with `part` for one list, such as `--path /floors/0/lines`. Each prints the plan's `trouble`.

- Feet from the anchor: x east, z south, y up. The anchor is the main entrance, on the ground floor's south edge, so the building reaches north, to negative z.
- A floor is shaped by `pieces`, each `{"op": "add", "rect": [x0, z0, x1, z1]}`, or `cut` or `hole`, or a `circle` or `outline`. Its `lines` are its walls, and each wall in `walls` holds `openings`: doorway, archway, window, slit or gap, `along` feet from the wall's start. A window with `translucent` lets light through and nothing be seen through it, and with `shines`, a color, it gives off that light by itself, day and night. Dungeons' windows are these, since there's nothing outside them.
- A `hole` with `"walkable": true` is drawn open but walked on as floor: put one where a ladder climbs up through a floor, so it shows through and no one falls down it.
- `connections` are the stairs, ramps and drops between floors. `roofs` cover outlines: gable, hip, shed, cone, dome, flat or balcony.
- `theme` sets what it's made of, for the whole structure, a floor or a room.

### What works

- Stories 13 to 16 ft apart in houses, 18 to 22 in halls. Stairs 5 or 6 ft wide in a house, at 35 to 48°.
- Ways through far larger than life, 16 to 24 ft wide, archways where they need no door. Small doors only into side rooms ([docs/structures.md](../../../docs/structures.md)).
- Stairs against a wall, in a corner where one fits, so they need few rails.
- Corners on whole feet, and an opening inside one wall segment.
- A landing past the head of each stair, and 4 ft clear at its foot.
- A door has floor at its height on both sides. One that swings into a wall takes `door`'s `side`, `hinge` or `open`.
- Fixtures, such as a hearth, altar or bar, go in the plan as its floors' `objects`. Furniture goes in a template.
- An object that reaches into a wall cuts through it, as a fireplace should. Keep the rest clear of the walls.
- Light a room with sconces on its walls, one each side of a doorway and every 40 ft or so between, never in rows across the floor, or with chandeliers and lamps where there's a ceiling or beam to hang them from. A candle needs an altar, a table or a ledge of the plan's own under it. Stand candles on furniture as objects, in the template.
- A theme's `fire` colours its fixtures' light, such as pale blue for a haunted manor or green for a plague crypt. Each fixture takes its room's theme, else its floor's. One with a `light` colour of its own keeps it, and placed objects keep their own flames.
- Lava seams, runes, glowing fungus and embers are marks that glow. A wall takes seams, runes and fungus, a floor seams, runes and embers, and a ceiling fungus. A theme scatters them as it does any mark, and its `scatter.glow` gives a kind another colour or share, or makes any kind glow. Glowing marks don't light what's near them.
- Porches, yards and roof walks are `rooms` with an open theme, so they get no indoor light.
- Shops stay plain: bare counters and shelves, so one serves any trade.
- A ship has `"kind": "ship"` and a `hull`, its anchor the middle of the waterline and its bow to the east. Decks are 14 ft apart.

## Check it

1. `delvedit structure-plan check $W --packages $P` lists errors and warnings. Fix every error, and every warning you can't explain.
2. `structure-plan show --id ID --at X,Z` gives the `footholds` at a spot, the heights you can stand at. Probe each floor, and past each door.
3. Place it on flat ground on a scratch copy, beside a placed NPC for size. Render it from each side, from the door at eye height, and from inside each room at 6 ft over its floor. Look for walls that don't meet, roofs over nothing, doors too small, and rooms with no space for the camera.

## Furnish it

Place the structure and its furniture on the scratch copy with `structure place` and `object place --y`, then keep the lot as a template:

```sh
delvedit template save $W --name "Cottage, furnished" --structure ID --pick 812,640 --pick 818,644 --packages $P
```

`structure inside --id ID` lists objects poking into its walls. Keep beds, benches and crates out of doorways and off stairs.

Look it over from every side before you place it: `delvedit picture $W structure:ID --angles 4 --person --out ID.png --packages $P`, or `template:ID` with its furniture.

A template needs tags to be found by: `template-plan change --id ID --fields '{"tags": ["house", "village"]}'`.

## Change one that's placed

Changing a plan keeps an older version for the copies already standing. `structure upgrade --id ID` puts a copy on the newest. Never reuse an id for something else.

Run names through [check-ip](../check-ip/SKILL.md). Say what you made, and send the renders.
