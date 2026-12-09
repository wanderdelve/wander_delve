# Platter

`-1_0.platter` is a platter file from the testbed world. `expected.json` is what the old client's
`decodePlatter` (`client/src/v2/platter.js`) makes of it: each tile's and plate's rendition heights
and its parts' highest points. `expected.mjs` makes it: run it from the old repo's root,
`node <path>/expected.mjs <path>/-1_0.platter > expected.json`.
