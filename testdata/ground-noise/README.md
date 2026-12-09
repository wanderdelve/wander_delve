# Ground noise

`expected.json` holds some pixels of the old client's ground noise (`valueNoise` and
`gradientNoise` in `client/src/render/groundMaterial.js`) and its patch cuts (`patchCuts` in
`client/src/render/groundPaint.js`). `expected.mjs` makes it: run it from the old repo's root,
`node <path>/expected.mjs > expected.json`.
