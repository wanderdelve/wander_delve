import fs from "node:fs";
import { pathToFileURL } from "node:url";

// Run from the old repo's root: it reads that repo's paint reader.
const { readPaint } = await import(pathToFileURL(`${process.cwd()}/client/src/v2/paint.js`).href);
const { paintedColors } = await import(pathToFileURL(`${process.cwd()}/client/src/v2/paintColors.js`).href);
const { paintTextures } = await import(pathToFileURL(`${process.cwd()}/client/src/render/groundPaint.js`).href);
const lines = fs.readFileSync(process.argv[2], "utf8").trim().split("\n");
const m = "m " + "BA" + "BAAABACAABAABBACAAAAAAAAAAAAAAAAAA".slice(0, 32);
const paint = readPaint(lines.find((l) => l.startsWith("g ")), lines.filter((l) => l.startsWith("p ")), [m]);
const sum = (c) => (c.weights ? Array.from(c.weights).reduce((a, b) => a + b, 0) : 0);
console.log(JSON.stringify({
  m,
  chunks: paint.chunks.map((c) => [c.looks, c.patches, sum(c)]),
  w5: paint.chunks.map((c) => (c.weights ? [c.weights[0], c.weights[40 * 3 + 1], c.weights[80 * 3]] : null)),
  map: Array.from(paint.maps.get(64)),
  // Some cells' colours from afar, cell 64 by its blend map.
  colors: [0, 7, 64, 65, 100, 1000, 2080, 4095].map((c) => [c, Array.from(paintedColors(paint).slice(c * 3, c * 3 + 3))]),
  // What the shader's given to draw it near: each chunk's looks and patches, and some of the
  // weights every 2 ft, as [texel, rgba].
  paintChunks: Array.from(paintTextures(paint).chunks.image.data),
  paintWeights: (() => {
    const data = paintTextures(paint).weights.image.data;
    const out = [];
    for (let k = 0; k < data.length / 4; k += 97) out.push([k, Array.from(data.slice(k * 4, k * 4 + 4))]);
    return out;
  })(),
}));
