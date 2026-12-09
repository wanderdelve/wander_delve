// Prints some of each slab preset's picture as the old client paints it, as expected.json holds
// them. Run from the old repo's root: node <this file> > expected.json
import { pathToFileURL } from "node:url";

const { presetPixels } = await import(pathToFileURL(`${process.cwd()}/client/src/render/slabTextures.js`).href);
const { SLAB_PRESETS } = await import(pathToFileURL(`${process.cwd()}/client/src/world/slabs.js`).href);

const out = {};
for (const name of Object.keys(SLAB_PRESETS)) {
  const { size, rgba, feet } = presetPixels(name);
  const pixels = [0, 1, 777, 4097, 12345, size * size - 1].map((k) => [k, Array.from(rgba.slice(k * 4, k * 4 + 3))]);
  let sum = 0;
  for (let k = 0; k < size * size; k++) sum += rgba[k * 4] + rgba[k * 4 + 1] + rgba[k * 4 + 2];
  out[name] = { size, feet, pixels, sum };
}
// One painted in a colour of its own.
const brick = presetPixels("brick", "#336699");
out["brick/#336699"] = { size: brick.size, feet: brick.feet, pixels: [[4097, Array.from(brick.rgba.slice(4097 * 4, 4097 * 4 + 3))]], sum: 0 };
console.log(JSON.stringify(out));
