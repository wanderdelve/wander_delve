// Prints what the old client's skyline makes of a platter seen from an eye, as expected.json holds
// it. Run from the old repo's root: node <this file> <platter> > expected.json
import fs from "node:fs";
import { pathToFileURL } from "node:url";

const at = (path) => import(pathToFileURL(`${process.cwd()}/client/src/${path}`).href);
const { decodePlatter, indexIn, platterOf } = await at("v2/platter.js");
const { farSkyline, horizonProfiles, insideNear, nearSkyline, profileFaces } = await at("render/skyline.js");

const platter = decodePlatter(fs.readFileSync(process.argv[2]));
const key = platter.coords.join(",");
const eye = [-2500, 40, 6400];
const centre = [Math.floor(eye[0] / 512), Math.floor(eye[2] / 512)];
const reach = 6;
const read = (x, z) => (platterOf(x, z).join(",") === key ? platter.tiles.get(indexIn(x, z)) ?? null : null);
const near = nearSkyline(read, centre, reach);
const far = farSkyline([platter], insideNear(centre, reach));
const profiles = horizonProfiles([{ positions: near.positions, step: 128 }, { positions: far.positions, step: 512 }], eye);
const faces = profileFaces(profiles, eye);
const round = (v) => (Number.isFinite(v) ? Math.round(v * 1e6) / 1e6 : null);
console.log(
  JSON.stringify({
    eye,
    near: Array.from(near.positions),
    far: Array.from(far.positions),
    slope: Array.from(profiles.slope, round),
    height: Array.from(profiles.slope, (s, k) => round(eye[1] + s * profiles.far[k])),
    faces: faces.length / 3,
  }),
);
