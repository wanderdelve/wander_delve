---
name: restyle-objects
description: Rebuild a stock-objects collection to the style guide with tools/stock-objects, review it on sheets, and release the package when the session's done. Use when asked to restyle stock objects, a collection of them, or to carry on the restyle.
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
