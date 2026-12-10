// Builds the stock-sounds asset package from the old repo's stock sounds, till #131 publishes
// it: each sound's recordings as assets/sounds/<name>-<n>.mp3, beside assets/sounds/<name>.json
// naming them, with the credits of what they're made from.
//
//   node tools/stock-sounds/build.mjs <old repo> <package folder>
//
// The package folder is made, or its sounds replaced. Nothing here goes into wander_delve.

import fs from "node:fs";
import path from "node:path";

const [from, to] = process.argv.slice(2);
if (!from || !to) {
  console.error("usage: node tools/stock-sounds/build.mjs <old repo> <package folder>");
  process.exit(1);
}

const read = (file) => JSON.parse(fs.readFileSync(path.join(from, file), "utf8"));
const stock = read("client/src/abilities/stockSounds.json");
const files = read("client/src/abilities/soundFiles.json");
// The sounds the old client played by itself, from recordings (client/src/abilities/sounds.js).
const recorded = {
  footstep: { kind: "footstep", from: "freesound" },
  "level-up": { kind: "ui", from: "freesound" },
  "ui-click": { kind: "ui", from: "freesound" },
  "ui-open": { kind: "ui", from: "freesound" },
  "ui-close": { kind: "ui", from: "freesound" },
  "ui-error": { kind: "ui", from: "freesound" },
  "low-rush": { kind: "ui", from: "freesound" },
};

// Each sound's recordings, in order, from "<name>-<n>" keys.
const sounds = new Map();
for (const [key, file] of Object.entries(files)) {
  const [, name, n] = key.match(/^(.*)-(\d+)$/);
  if (!sounds.has(name)) sounds.set(name, []);
  sounds.get(name).push([Number(n), file]);
}

const out = path.join(to, "assets", "sounds");
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
fs.writeFileSync(
  path.join(to, "package.json"),
  JSON.stringify({ slug: "stock-sounds", kind: "assets", name: "Stock sounds", version: "0.1.0", format: 1, dependencies: [] }, null, 2) + "\n",
);
for (const [name, list] of [...sounds].sort(([a], [b]) => a.localeCompare(b))) {
  list.sort(([a], [b]) => a - b);
  const kept = list.map(([n, file]) => {
    const own = `${name}-${n}.mp3`;
    fs.copyFileSync(path.join(from, "public/sounds", file), path.join(out, own));
    return own;
  });
  const about = stock[name] ?? recorded[name] ?? {};
  const meta = { name, kind: about.kind ?? "other", from: about.from ?? "unknown", files: kept };
  fs.writeFileSync(path.join(out, `${name}.json`), JSON.stringify(meta, null, 2) + "\n");
}

// The credits for the sounds: the old repo's ATTRIBUTIONS.md sections whose files are sounds.
const credits = fs
  .readFileSync(path.join(from, "ATTRIBUTIONS.md"), "utf8")
  .split(/\n(?=## )/)
  .filter((section) => section.startsWith("## ") && section.includes("public/sounds"))
  .map((section) => section.replaceAll("public/sounds/", "assets/sounds/").trim());
fs.writeFileSync(path.join(to, "ATTRIBUTIONS.md"), `# Attributions\n\n${credits.join("\n\n")}\n`);
console.log(`${sounds.size} sounds, ${Object.keys(files).length} recordings, into ${to}`);
