// Prints what the old client's platter reader makes of a platter file, as expected.json holds it.
// Run from the old repo's root: node <this file> <platter> > expected.json
import fs from "node:fs";
import { pathToFileURL } from "node:url";

const { decodePlatter } = await import(pathToFileURL(`${process.cwd()}/client/src/v2/platter.js`).href);
const platter = decodePlatter(fs.readFileSync(process.argv[2]));
const of = (map) => [...map].sort(([a], [b]) => a - b).map(([index, r]) => [index, Array.from(r.heights), r.peak ? Array.from(r.peak) : null]);
console.log(JSON.stringify({ coords: platter.coords, tiles: of(platter.tiles), plates: of(platter.plates) }));
