# Paint

`tile.txt` is one tile's paint lines, its `g` and `p` lines, from the testbed world's verdant
continent. `expected.json` is what the old client's `readPaint` makes of them, and some cells' colours from afar by its `paintedColors`, and what `paintTextures` gives the shader to draw it near, with one blend map
line (`m`) added, since no world has one yet. Remake it from the old repo's root:

```sh
node <this repo>/testdata/paint/expected.mjs <this repo>/testdata/paint/tile.txt > <this repo>/testdata/paint/expected.json
```

`expected.mjs` imports `client/src/v2/paint.js` relative to the old repo's root, so run it from there.
