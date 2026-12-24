---
name: make-scene
description: Build a place on a Land from its note, such as a hub's village, a camp or a ruin. Plan its buildings and props, place them with delvedit, check and render them, then fix what the user points out. Use when asked to build, dress, furnish or lay out a place, or to change a scene built already.
---

# Make a scene

You build a first pass, check it, and hand it over. The user walks it in the editor or looks at your renders, and says what's wrong. [edit-world](../edit-world/SKILL.md) has the commands and how to work safely.

## Ask first

One at a time, skipping what the request or the place's note answers:

1. Which place?
2. Who lives or works there, what's happened to it, and how big is it?
3. How far to go: buildings only, or yards, props and furniture too?

## Read what's there

```sh
delvedit get $W notes hubs/HUB --land KEY                                   # or camps/CAMP
delvedit lore show $W --id SLUG                                  # what the note links
delvedit details $W --at X,Z --radius 250 --packages $P
delvedit map $W --from X,Z --to X,Z --ft-per-px 2 --out here.png
delvedit check steepness $W --at X,Z --radius 250
delvedit structure library $W --packages $P
delvedit template list $W --packages $P
```

Find where the roads run, where it's flat, and where the water is. What there is to place differs from World to World, so pick from the lists. If a building it needs isn't there, [make it](../make-structure/SKILL.md), or say so.

## Plan it

Write the plan in the place's note as `scene` before you place anything. For each building: what it's for, what you'll place, and what it faces. Lay it out as villages grow:

- Roads come first. Route a lane, or lay a square with `worn add`, before the buildings.
- Buildings face the road or square, their fronts 10 to 20 ft back from it.
- Leave 20 ft or more between them. They're about twice real size, and the gaps need to be too.
- The busiest, an inn, a shrine or a market, go where roads meet. Trades and farms go to the edges.
- Stand them on flat ground, out of water. Turn neighbours in line with the road, in steps of 15°.
- A camp faces inward, round a fire, with one clear way in and something at its back.

## Place it

Commit first. Then, for each building:

```sh
delvedit flatten $W --at 812,640 --radius 60 --to 41
delvedit structure place $W --structure ID --at 812,640 --turn 90 --packages $P
delvedit template stamp $W --template ID --at 812,640 --turn 90 --packages $P
delvedit clear-scatter $W --at 812,640 --radius 45 --packages $P
delvedit object place $W --kind stock-objects:ID --at 830,655 --turn 20
```

- A placing that would overlap another structure is refused. Move it and try again.
- `objectsInside` lists things poking into the walls. Clear or move them.
- To put something indoors or on a table, give `object place` a `--y`. `details` gives a floor's height.
- To lean or tip something over, give `object place` a `--tilt`, degrees forward the way it faces, and a `--spin` about its own upright: a fallen log, a post leaning on a wall, a cart on its side. `object change` sets them later.
- A fence, a low wall or a ladder repeats a segment: give `object place` a `--segments` for how many panels, lengths or rungs. `object change` takes `segments` too.
- Stand a ladder with `object place --reach X,Y,Z`, the top it reaches, from its foot at `--at`. It faces away from its lean, so climbers stand out from the wall. `--foot` and `--top` move where it puts climbers. `check ready` flags one with nowhere to stand by an end.
- Give each yard what its people use: a woodpile by a door, nets by a boat, tools at a forge. Group props in threes and fours, at different turns, and leave the ways through clear.
- Every light should have a reason to be there.

## Check it

1. `delvedit structure near $W --at X,Z --radius 250 --packages $P` and `details` for what stands where.
2. `delvedit structure inside $W --id ID --packages $P` for each building.
3. `delvedit road check $W`, and `walk` from the road to just outside each front. `walk` doesn't see buildings, so look at the way in the renders.
4. `delvedit lights $W --packages $P`, and `check traps --at X,Z --radius 250`.
5. Render it and look at each view yourself: from 80 to 120 ft up at 35° down, from eye height where players first come in, inside the main building, and at night. Look for buildings facing the wrong way or hanging over a slope, a floor with ground coming through, props in doorways, and corners that are crowded or bare.

## Hand it over

In a few lines, say what you built and what each building is for, and send the renders.

## Change it

- Change only what the user asks for. They may have moved or placed things by hand.
- `structure move` turns several together about their middle, and `object near` finds the ones to move with them.
- Keep the note's `scene` up to date. Check and render again.
