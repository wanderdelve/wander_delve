// Prints the old client's broken cliff faces for a made-up wall, and how far it pushes some places,
// as expected.json holds them. Run from the old repo's root: node <this file> > expected.json
import { pathToFileURL } from "node:url";

const { cliffFaces, cliffPush } = await import(pathToFileURL(`${process.cwd()}/client/src/render/cliffFaces.js`).href);

const CELLS = 64;
const FT = 8;
const [X0, Z0] = [13 * 512, 24 * 512];

// A wall 120 ft tall, east to west, between rows 30 and 32, leaning a little, with a bump.
const height = (i, j) => {
  const top = 120 + 4 * Math.sin(i / 5);
  return j <= 30 ? top : j >= 32 ? 3 * Math.cos(i / 7) : top * (1 - (j - 30) / 2);
};
const side = CELLS + 1;
const position = new Float32Array(side * side * 3);
const color = new Float32Array(side * side * 3).fill(0.5);
const normal = new Float32Array(side * side * 3);
const h = (i, j) => Math.fround(height(Math.max(0, Math.min(CELLS, i)), Math.max(0, Math.min(CELLS, j))));
for (let j = 0; j < side; j++) {
  for (let i = 0; i < side; i++) {
    const v = (j * side + i) * 3;
    position.set([X0 + i * FT, h(i, j), Z0 + j * FT], v);
    const [nx, nz] = [(h(i - 1, j) - h(i + 1, j)) / (2 * FT), (h(i, j - 1) - h(i, j + 1)) / (2 * FT)];
    const length = Math.hypot(nx, 1, nz);
    normal.set([nx / length, 1 / length, nz / length], v);
  }
}
const faces = cliffFaces({ position, color, normal }, CELLS, FT, X0, Z0);
const heights = [];
for (let j = 0; j < side; j++) for (let i = 0; i < side; i++) heights.push(h(i, j));
const every = (array, step) => Array.from({ length: Math.ceil(array.length / 3 / step) }, (_, k) => [k * step, Array.from(array.slice(k * step * 3, k * step * 3 + 3))]);
console.log(
  JSON.stringify({
    origin: [X0, Z0],
    heights,
    cells: faces.cells,
    corners: faces.position.length / 3,
    positions: every(faces.position, 37),
    normals: every(faces.normal, 37),
    pushes: [
      [100, 50, 200],
      [6700, 80, 12300],
      [6705.5, 61, 12310],
      [-40, 12, 7],
      [3333, 333, 33],
    ].map(([x, y, z]) => [x, y, z, cliffPush(x, y, z)]),
  }),
);
