// Prints some of the old client's ground noise and its patch cuts, as expected.json holds them.
// Run from the old repo's root: node <this file> > expected.json
import { pathToFileURL } from "node:url";

const { valueNoise, gradientNoise } = await import(pathToFileURL(`${process.cwd()}/client/src/render/groundMaterial.js`).href);
const { patchCuts } = await import(pathToFileURL(`${process.cwd()}/client/src/render/groundPaint.js`).href);

const SIZE = 256;
const blotch = valueNoise(SIZE, [8, 16, 32], 0x9e3779b9);
const speck = valueNoise(SIZE, [32, 64, 128], 0x85ebca6b);
const patches = gradientNoise(SIZE, [8, 16, 32], 0x27d4eb2f);
const bytes = new Uint8Array(SIZE * SIZE * 4);
for (let k = 0; k < SIZE * SIZE; k++) {
  bytes[k * 4] = speck[k] * 255;
  bytes[k * 4 + 1] = blotch[k] * 255;
  bytes[k * 4 + 2] = patches[k] * 255;
  bytes[k * 4 + 3] = 255;
}
const pixels = [0, 1, 255, 256, 4097, 30000, 65535];
console.log(
  JSON.stringify({
    pixels: pixels.map((k) => [k, Array.from(bytes.slice(k * 4, k * 4 + 4))]),
    cuts: patchCuts(bytes, 4, 2),
  }),
);
