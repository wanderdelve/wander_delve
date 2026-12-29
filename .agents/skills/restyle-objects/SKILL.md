---
name: restyle-objects
description: Rebuild or add stock-objects collections with tools/stock-objects, make props blend into the ground and glow, give a place its small dressing, review on sheets, and release the package when the session's done. Use when asked to restyle or add stock objects, a collection of them, or to carry on the restyle.
---

# Restyle stock objects

Stock objects are rebuilt to [.agents/style.md](../../style.md) one collection at a time. Each
collection is a recipe module in `tools/stock-objects/`, listed in its `collections.rs`. The tool
writes what the recipes make over an unpacked stock-objects package, by name, so every object keeps
its id and worlds that place it get the new look.

## Set up once a session

Unpack the newest stock-objects release twice, into empty folders outside the repo: one to work in,
one to compare against.

```sh
wanderdelve-server unpack <packages>/stock-objects-<version>-<hash>.zip <work>
wanderdelve-server unpack <packages>/stock-objects-<version>-<hash>.zip <before>
```

Keep working in the same folder for the whole session, so each collection's changes add up.

## A collection

1. **Read what's there.** `delvedit sheet <before> <collection> --person --out <sheets>/<collection>-old.jpg`
   draws each object as it is. Read the old object files too, for sizes, sets, tags and lights, and
   note what each object is for.
2. **Gather references.** Pictures of the real kind of thing, or of a scene with it in, named
   `<object id>.png` or `.jpg`, go in a private folder outside the repo. Objects without one go by
   the guide alone.
3. **Write the recipes.** One module, `tools/stock-objects/<collection>.rs`, listed in
   `collections.rs`. Make every object the collection has, by its name, and a variant set as one
   `set` call. Prefer one builder function that a set's variants or similar objects share, with
   parameters, over a function an object. Keep what makes it work in play: its size, how it blocks,
   its lights, its lo-fi rendition.
4. **Build it.** `cargo run -p wanderdelve-edit --bin stock-objects -- <work> <collection>`. It
   lists what of the collection has no recipe yet. Leave nothing out.
5. **Look once, small.** Draw the sheets, and look at one page shrunk, enough to catch a broken
   object, not to judge the look:
   `delvedit sheet <work> <collection> --before <before> --refs <refs> --person --out <sheets>/<collection>.jpg`.
   Fix what's broken.
6. **Send the sheets** to the maintainer, every page, and wait for them to approve or ask for
   changes. Change only what they ask for.
7. **Commit** the collection's recipes once they approve, with `bin/check` passing, a commit for each
   collection. Then ask before starting the next collection.

## New objects

A new collection, or new objects in one, are built the same way with `--add`: each object the
package doesn't have yet gets a new id, the same each build, and metadata naming its collection,
its set (its name without a variant's number) and the tags its recipe gives with `tagged`. Without
`--add`, an object with nothing to replace stops the build.

```sh
cargo run -p wanderdelve-edit --bin stock-objects -- <work> <collection> --add
```

## Collections with no recipes

`stones`, `flora`, `trees`, `fallen`, `fires` and `farm` have no module in `tools/stock-objects/`:
they live only as object files in the package. Change them by editing
`<work>/assets/objects/<id>.object.json` directly, keep a copy of each original outside the repo,
and list the ids you changed, since git won't. A rebuild leaves them alone.

## Where an object meets the ground

A prop that carries its own patch of ground (a flat disc, a flattened dome, a pad of soil or ash
under it) looks like an object standing in a second object on the real ground. Pieces have three
fields for this instead, and none of them takes a fixed ground colour:

- `ground: true`: drawn as the surface beneath (terrain, a slab, a cave's floor), keeping its own
  shape and shading. For a swell of floor that something grows out of: a stalagmite's or a crystal
  cluster's foot, a mushroom's soil, a tree knee's mound.
- `mark: true`: a stain lying on the surface beneath, its colour fading out into it through a
  ragged edge. For anything flat: soot, scorch, ash dusting, wet rings, moss, spilled sand, blood.
- `blend: <feet>`: keeps the piece's own colour and texture but fades its foot into whatever's
  beneath, marks included, over that height. For a real lump of its own stuff: a mud hump, an ash
  or slag heap, a sand drift, a coal bed.

The rules:

- A lump that's significantly a lump keeps a real hump: sink it a little, blend 0.3 to 0.5 ft, and
  put a mark round it, a shade paler or darker than the lump so the two don't merge.
- Blending is opt-in. A crate, a plinth, a rug, a carved pool rim or a tomb just sits on the
  ground and stays crisp. Only pieces that stand for ground change.
- No lip: sink a ground piece so its outline is under the surface, or make it a mark.
- A ground piece covers any mark beneath it; a blended piece doesn't. A hole doesn't cut a blended
  piece, so keep a hole's rim a plain piece.
- An object with any of these pieces follows a slope: those pieces tilt with it, flat pools and
  puddles tilt too, and the rest stands upright along it, so a moss cap or a coal sits on its
  hump instead of sinking in.
- Structure floors take none of this: things stand on them, they don't grow out of them.

Check every reworked object on more than grass: `--ground dirt`, `--ground rock` (any stock ground
look) and `--slope 18`, on `delvedit picture` or `sheet`.

## Glow

Any piece, pictured parts included, shines by its `glow` share (0 to 1) by day, by night and in
caves; ground pieces never do, and an object whose light is out loses its glow. Kit paints carry
a default glow (Glow and Molten 0.85, Lava 0.8, Coals 0.95, Slime and Ichor 0.3), and
`Paint::Shining(hex, percent)` gives a collection's own glowing colour. Glow only reads if the
colour is bright: a dark red that shines looks like one that's lit, which is why coals are a hot
orange. Coals have to read as glowing at midday. Give glow only to what really shines: lamp glass,
coals and embers, lava, molten metal, glowing fungi and slime, runes, magic crystals.

An object with no `light` whose pieces glow 0.5 or more over 16 sq ft or more of their broadest
sides lights what's round it in their colour, as far as their size reaches: a lava basin or a bed
of glowing fungus lights its surroundings with no lamp. Lava rolls and flames flicker. Set
`glowLight` to `{"on": false}` where it shouldn't, or scale its `reach` and `strength`. Give an
object a `light` only where one point shines, as a lamp does.

## Small things

A room's mood comes as much from hand-sized things as from its big pieces. A collection for a place
needs both: its hero pieces, and about as many small ones that show time and use (cluster
`research/dungeon-dressing/small-dressing.md`):

- scatter clumps, 1 to 4 ft across and under 0.5 ft tall, shaped by `Steady`: denser at one side or
  the middle, never a uniform spray;
- edge strips against a wall or in a corner, their wall at x = 0 or z = 0 and reaching into +x or
  +z, which the doc comment says;
- things hanging from a ceiling, every piece at y = 0 or below;
- worn or just-used hand items: chipped, rusted, wax-pooled, half-eaten, still dripping.

Pieces can't be thinner than 0.1 ft, so the tiniest bits are that size and lean on colour and
count. Sheets raise a thing that hangs wholly below its place onto the lawn, so all of it shows. They
turn a wall thing (back at x = 0, facing +x) to face the front. Small things vanish beside a person, so look at
them close too: `--tilt 35` without `--person`.

## Usage

The restyle is long, and pictures cost the most. Look at sheets only to check that something
built, and leave judging them to the maintainer. Do one collection at a time, and don't start the
next until they say so.

## Release

When the maintainer says the day's or week's work is done, release the work folder once. Bump its
`package.json` version's minor number, then compact it into the packages folder:

```sh
wanderdelve-server compact <work> <packages> --packages <packages>
```

A release zip is never overwritten. Worlds pinned to the old version need their own new releases
to take it up.
