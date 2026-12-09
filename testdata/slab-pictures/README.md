# Slab pictures

`expected.json` holds some of the pictures the old client paints for each slab preset
(`presetPixels` in `client/src/render/slabTextures.js`): each one's size, how many feet it spans,
a few of its pixels and the sum of all its colours. `expected.mjs` makes it: run it from the old
repo's root, `node <path>/expected.mjs > expected.json`.
