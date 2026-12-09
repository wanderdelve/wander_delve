// Dumps a world in today's format (plates v14, seeds v2, caves v4) decoded by the old repo's own
// decoders, for wanderdelve-convert to write as package source (#54). A plate becomes one 4,096 ft
// chunk, so each plate's dump is that chunk's layers whole. Short-lived: it goes once both worlds
// are converted.
//
//   node tools/convert-54/dump.mjs <old delve checkout> <world folder> <out folder>
//
// Writes, for each continent:
//
//   <out>/<continent>/plates/<px>_<pz>.json   { tiles, heights, terrain, seeds, paint, water,
//                                              flows, placements, mouths }
//   <out>/<continent>/caves/<net>.json        { origin, box, columns, objects }
//
// heights: 513 x 513 corners in quarter feet, or null where a tile is missing (its corners too).
// terrain and seeds: biome id * 16 + sub-biome. paint: 64 x 64 chunks of { looks, patches,
// weights (3 looks of 81 points) } or null, and maps [[cell, 16 spots], ...], the cell in the
// chunk's 512 x 512. water: 64 x 64 of [kind, level in quarter feet, wet as 64 0/1] or null.
// flows: [[water chunk, 64 codes], ...] as the plate keeps them. seams: how many far-edge corners
// differed from the next tile's own, which were kept.

import { mkdirSync, readFileSync, readdirSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [old, world, out] = process.argv.slice(2);
if (!out) {
  console.error("usage: node tools/convert-54/dump.mjs <old delve checkout> <world folder> <out folder>");
  process.exit(2);
}
const load = (name) => import(pathToFileURL(join(old, "client/src/v2", name)).href);
const { decodePlate } = await load("plate.js");
const { decodeSeeds } = await load("seeds.js");
const { decodeNetwork } = await load("caveNetwork.js");
const { decodeCaveObjects } = await load("caveObjects.js");
const { readDigits } = await load("digits.js");
const { BIOME_NUMBER, TERRAIN_NUMBER } = await load("biomes.js");
const { loadZipper } = await load("zstd.js");
await loadZipper();

const TILES = 8; // a plate's tiles a side
const TILE = 64; // a tile's cells a side
const CELLS = TILES * TILE; // 512
const CORNERS = CELLS + 1;
const CHUNKS = CELLS / 8; // 64 ft chunks a side, 64
const TURNS = 64;

const terrainOf = (v) => BIOME_NUMBER[v] * 16 + TERRAIN_NUMBER[v];

function placement(p, [ox, oy, oz] = [0, 0, 0]) {
  const turn = Math.round((p.yaw / (2 * Math.PI)) * TURNS) % TURNS;
  const out = { kind: p.kind, x: p.at[0] - ox, z: p.at[1] - oz, turn, scale: p.scale, hand: p.hand };
  if (p.y !== undefined) out.y = p.y - oy;
  else out.lift = p.lift ?? 0;
  if (p.blocking) out.blocking = p.blocking;
  if (p.id) [out.id, out.settings] = [p.id, p.settings];
  return out;
}

function dumpPlate(text, seedsText) {
  const bytes = new TextEncoder().encode(text);
  const plate = decodePlate(bytes);
  const heights = new Array(CORNERS * CORNERS).fill(null);
  const terrain = new Array(CELLS * CELLS).fill(0);
  const paint = new Array(CHUNKS * CHUNKS).fill(null);
  const maps = [];
  const water = new Array(CHUNKS * CHUNKS).fill(null);
  const flows = [];
  const placements = [];
  const mouths = [];
  // A tile's own corners are its first 64 x 64; its far edge copies the next tile's, which wins
  // where they differ.
  let seams = 0;
  for (const own of [true, false])
    for (const [index, tile] of plate.tiles) {
      const [ti, tj] = [index % TILES, Math.floor(index / TILES)];
      for (let r = 0; r <= TILE; r++)
        for (let c = 0; c <= TILE; c++) {
          if (own !== (r < TILE && c < TILE)) continue;
          const at = (tj * TILE + r) * CORNERS + ti * TILE + c;
          const q = Math.round(tile.heights[r * (TILE + 1) + c] * 4);
          if (heights[at] === null) heights[at] = q;
          else if (heights[at] !== q && !own) seams++;
        }
    }
  for (const [index, tile] of plate.tiles) {
    const [ti, tj] = [index % TILES, Math.floor(index / TILES)];
    for (let r = 0; r < TILE; r++)
      for (let c = 0; c < TILE; c++) terrain[(tj * TILE + r) * CELLS + ti * TILE + c] = terrainOf(tile.biome[r * TILE + c]);
    if (tile.paint) {
      tile.paint.chunks.forEach((ch, n) => {
        const [ci, cj] = [ti * 8 + (n % 8), tj * 8 + Math.floor(n / 8)];
        const weights = [0, 1, 2].map((l) => Array.from({ length: 81 }, (_, p) => (ch.weights ? ch.weights[p * 3 + l] : 0)));
        paint[cj * CHUNKS + ci] = { looks: ch.looks, patches: ch.patches ?? [0, 0, 0], weights };
      });
      for (const [cell, spots] of tile.paint.maps) {
        const [cx, cz] = [ti * TILE + (cell % TILE), tj * TILE + Math.floor(cell / TILE)];
        maps.push([cz * CELLS + cx, Array.from({ length: 16 }, (_, s) => spots[s * 3] + 16 * spots[s * 3 + 1] + 256 * spots[s * 3 + 2])]);
      }
    }
    for (const p of tile.placements) placements.push(placement(p));
    for (const m of tile.mouths ?? []) mouths.push({ net: m.net, entrance: m.entrance, locked: !!m.locked });
  }
  // Water and flows read from the lines themselves, so their codes carry over exactly.
  const lines = text.split("\n");
  let index = null;
  for (const line of lines) {
    if (line.startsWith("tile ")) index = Number(line.slice(5));
    if (index === null) continue;
    const [ti, tj] = [index % TILES, Math.floor(index / TILES)];
    const at = (chunk) => (tj * 8 + Math.floor(chunk / 8)) * CHUNKS + ti * 8 + (chunk % 8);
    if (line.startsWith("w all ")) {
      const [kind, level] = [readDigits(line, 6, 1), readDigits(line, 7, 3) - 32768];
      for (let c = 0; c < 64; c++) water[at(c)] = [kind + 1, level, new Array(64).fill(1)];
    } else if (line.startsWith("w ")) {
      const c = readDigits(line, 2, 2);
      const [kind, level] = [readDigits(line, 5, 1), readDigits(line, 6, 3) - 32768];
      const wet = Array.from({ length: 64 }, (_, n) => (line.length > 9 ? (readDigits(line, 9 + Math.floor(n / 6), 1) >> n % 6) & 1 : 1));
      water[at(c)] = [kind + 1, level, wet];
    } else if (line.startsWith("v ")) {
      const c = readDigits(line, 2, 2);
      const wet = water[at(c)]?.[2];
      const codes = Array.from({ length: 64 }, (_, n) => (wet?.[n] ? readDigits(line, 5 + 2 * n, 2) : 0));
      if (codes.some((v) => v & 63)) flows.push([at(c), codes]);
    }
  }
  flows.sort((a, b) => a[0] - b[0]);
  maps.sort((a, b) => a[0] - b[0]);
  const seeds = seedsText ? Array.from(decodeSeeds(seedsText), terrainOf) : new Array(CHUNKS * CHUNKS).fill(0);
  return { coords: plate.coords, seams, tiles: [...plate.tiles.keys()].sort((a, b) => a - b), heights, terrain, seeds, paint, maps, water, flows, placements, mouths };
}

function dumpCave(cave, objects) {
  const net = decodeNetwork(cave);
  const columns = net.columns.map((col) => (col ?? []).map((s) => [s.floor, s.ceiling, s.open ? 1 : 0]));
  const placed = objects ? decodeCaveObjects(objects, { origin: net.origin }).map((p) => placement(p, net.origin)) : [];
  return { origin: net.origin, box: net.box, columns, objects: placed };
}

const continents = join(world, "places/continents");
for (const continent of readdirSync(continents)) {
  const dir = join(continents, continent);
  const to = join(out, continent);
  mkdirSync(join(to, "plates"), { recursive: true });
  let plates = 0;
  for (const name of existsSync(join(dir, "plates")) ? readdirSync(join(dir, "plates")) : []) {
    const m = name.match(/^(-?\d+)_(-?\d+)\.plate$/);
    if (!m) throw new Error(`${continent}/plates/${name} isn't a plate`);
    const seedsPath = join(dir, "seeds", `${m[1]}_${m[2]}.seeds`);
    const dump = dumpPlate(readFileSync(join(dir, "plates", name), "utf8"), existsSync(seedsPath) ? readFileSync(seedsPath, "utf8") : null);
    writeFileSync(join(to, "plates", `${m[1]}_${m[2]}.json`), JSON.stringify(dump));
    plates++;
  }
  for (const name of existsSync(join(dir, "seeds")) ? readdirSync(join(dir, "seeds")) : []) {
    if (!existsSync(join(dir, "plates", name.replace(/\.seeds$/, ".plate")))) throw new Error(`${continent}/seeds/${name} has no plate`);
  }
  let caves = 0;
  if (existsSync(join(dir, "caves"))) {
    mkdirSync(join(to, "caves"), { recursive: true });
    for (const name of readdirSync(join(dir, "caves"))) {
      if (!name.endsWith(".cave")) continue;
      const slug = name.slice(0, -5);
      const objectsPath = join(dir, "caves", `${slug}.objects`);
      const dump = dumpCave(readFileSync(join(dir, "caves", name)), existsSync(objectsPath) ? readFileSync(objectsPath) : null);
      writeFileSync(join(to, "caves", `${slug}.json`), JSON.stringify(dump));
      caves++;
    }
  }
  console.log(`${continent}: ${plates} plates, ${caves} cave networks`);
}
