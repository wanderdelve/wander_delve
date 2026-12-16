# The land

Steps 1 to 5 of [building a zone](SKILL.md). Nothing has to be right the first time.

## 1. Outline

```sh
delvedit zone add $W --name "Millvale" --point 2000,2000 --point 9000,2200 --point 8600,9000 --point 2200,8600
delvedit zone change $W --id ZONE --levels 4,10 --beyond '[{"from": [2000,2000], "to": [9000,2200], "label": "the Saltmarsh", "level": 12, "note": "the coast road runs on"}]'
```

- Pick a size, and an outline in its range, from [zone sizes](../../../docs/zones.md). An acre is about 209 ft square.
- Follow natural borders, such as a ridge, a river or a coast, and don't repeat the neighbours' shapes.
- Say what's past each stretch of its edge in `beyond`, the two spots in the order its outline runs. A stretch along another zone needs none.

## 2. Parts and hub spots

Settle these before shaping any ground, since the ground is shaped to suit them. Write the parts and barriers in the zone's note, a line each.

**Parts.** Split the zone into 4 to 6, each with its own feel and one or two ways on to the next. Barriers between them stop players picking a direction and walking straight across.

- The theme picks hard or soft. Mountains, canyons, cliffs and lakes are hard, with passes, fords and bridges through them. Low ridges, marsh, rivers with fords and thick woods are soft. With no clue, go soft.
- On open ground with nothing to use, a line of tough camps is the barrier.
- Put openings where the land would: a gap, a ford, a saddle. Leave some off the main road, for short cuts to find.
- Walking across should cost about 1.1 times the straight line in an open zone, and up to 1.4 in a hard one.

**Hub spots.** Give each spot two reasons, and write them in its note as `site` and `situation`:

- Site, what's on the spot: fresh water, dry raised ground above it, and some flat to build on.
- Situation, why there: a ford, a meeting of rivers, a pass, a crossroads, a falls, a harbour, or the edge between two kinds of land.

Spread them like this:

- inland, about 40% of the way from the edge to the zone's deepest point, except on a coast
- one within a third of the way from the middle
- low, in valleys and basins and not on ridges
- most within 700 ft of water
- each out of sight of the others, behind a ridge, a wood or a bend, so the next one is found
- never strung along one border or one straight line

Pin each with a working name: `delvedit pin add $W --kind hubs --name "ford hub" --at X,Z --fields '{"type": "outpost"}'`. Types are `town`, `front`, `outpost` and `dwelling`.

## 3. Ground and water

Shape the zone and 2,000 ft past its border, so ridges run on and rivers come from somewhere. Where a neighbour is built, run its shapes on into this zone and leave its ground alone.

1. **Pick the relief**, highest ground less lowest: under 100 ft for plains, 300 to 500 for hills, 500 to 1,000 for high hills, over 1,000 for uplands. Most zones want 300 to 1,000. A flat zone is a choice, not a default.
2. **Decide the drainage.** Where water leaves the zone, the main valley, and which hub spots sit at its fords and falls.
3. **Shape it in three sizes**, each 3 to 5 times smaller than the last, with [landform](../landform/SKILL.md): 1 to 3 ranges, plateaus or basins, off-centre, for the hard barriers; then spurs, hills and benches for the soft ones, and to hide each hub from the next; then small rises, and flat ground at the hub spots.
4. **One landmark**, a peak, mesa or spire, seen from most of the zone.
5. **Water**, from the heights down. See what `map --flow` draws, dig and fill along it, and leave no big hollow that neither holds a lake nor drains.

Then check:

- `map` over the zone gives its lowest and highest ground, for the relief.
- `zone check` estimates the walkable ground. Aim for 55 to 80% of the land, up to 85% in an open zone. Too much: raise ridges and cliffs, along the border first. Too little: smooth or lower them.
- `check hubs` for spots that see each other, and `check heights` that each is low.
- `walk` from the way in to the far side and through each opening. Its `way.ft` over the straight line is what the barrier costs.
- Render from each hub spot and along the main way at eye height. Each stretch should show something new.

## 4. Biomes

Set the climates first, then paint 4 to 7 kinds over them ([how](../edit-world/SKILL.md#biomes-and-what-grows)).

- Wetter and denser on slopes facing north and in hollows, drier and sparser facing south and on crests.
- Rock or heath on the tops, wood on the slopes, meadow or marsh at the foot.
- A strip of riverside or shore along all water, wider downstream.
- One or two that show where each force has taken hold.
- Borders follow the land, never a straight line or a plain circle. `biome paint` takes `--slope`, `--height` and `--near-water` for that.

Three or more kinds crowded together read as noise. Leave `fill` till the hubs and roads are in, since it plants over where they'll go.

## 5. Hubs and roads

- Move each pin onto flat, dry ground near its spot with `pin change`, and give it a real name. If its reasons no longer hold there, find somewhere they do.
- One hub for every 150 to 250 acres of walkable ground, closer together at the start of the zone, where levels go fast.
- One `town`, the main one. `outpost`s and `dwelling`s for the rest, and a `front` where a force pushes hardest.
- A road from the way in, through the hubs in the order players reach them, to the way out. Trails and footpaths to the rest, and toward where quests send players.
- Pin roads along valleys and round ridges, and cross barriers only at their openings.
- Run `road check` after each one. Too steep: add pins to take it along the slope, or smooth the ground and route it again. Over a gap: it needs a [bridge](../edit-world/SKILL.md#roads).
- Give a spot you can't fix two tries, then log it and go on.
