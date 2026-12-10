// Builds the stock-soundfonts and stock-music asset packages, till #131 publishes them.
//
//   node tools/stock-music/build.mjs <compositions> <soundfonts> <packages folder>
//
// <compositions> holds scores/<name>/score.json and bosses/<name>/boss.json, each with its MIDI
// files beside it. <soundfonts> holds GeneralUser-GS-2.0.3.sf2 and its licence. Into <packages
// folder> go:
// - stock-soundfonts: the orchestral font, assets/soundfonts/orchestral.json naming
//   orchestral.sf2, with its licence and credits.
// - stock-music, depending on stock-soundfonts: each score an asset, assets/scores/<name>.json
//   naming <name>.score.json, its score.json as it is, and each of its MIDI files an asset of its
//   own, assets/scores/<name>/<piece>.json naming <piece>.mid beside it, where the score's
//   `file`s find them. Boss tracks the same, under assets/bosses/.
// Nothing here goes into wander_delve.

import fs from "node:fs";
import path from "node:path";

const [compositions, soundfonts, to] = process.argv.slice(2);
if (!compositions || !soundfonts || !to) {
  console.error("usage: node tools/stock-music/build.mjs <compositions> <soundfonts> <packages folder>");
  process.exit(1);
}

const WORD = /^[a-z0-9][a-z0-9_-]*$/;
const json = (file, value) => fs.writeFileSync(file, JSON.stringify(value, null, 2) + "\n");
const manifest = (slug, name, dependencies = []) => ({ slug, kind: "assets", name, version: "0.1.0", format: 1, dependencies });

// The soundfont.
const FONT = "GeneralUser-GS-2.0.3";
const fonts = path.join(to, "stock-soundfonts");
fs.rmSync(path.join(fonts, "assets"), { recursive: true, force: true });
fs.mkdirSync(path.join(fonts, "assets", "soundfonts"), { recursive: true });
json(path.join(fonts, "package.json"), manifest("stock-soundfonts", "Stock soundfonts"));
fs.copyFileSync(path.join(soundfonts, `${FONT}.sf2`), path.join(fonts, "assets", "soundfonts", "orchestral.sf2"));
fs.copyFileSync(path.join(soundfonts, `${FONT}-LICENSE.txt`), path.join(fonts, `${FONT}-LICENSE.txt`));
json(path.join(fonts, "assets", "soundfonts", "orchestral.json"), {
  name: "orchestral",
  title: "GeneralUser GS 2.0.3",
  author: "S. Christian Collins",
  home: "https://schristiancollins.com/generaluser.php",
  file: "orchestral.sf2",
});
fs.writeFileSync(
  path.join(fonts, "ATTRIBUTIONS.md"),
  `# Attributions

## The orchestral soundfont

**Where:** \`assets/soundfonts/orchestral.sf2\`

**Source:** [GeneralUser GS 2.0.3](https://schristiancollins.com/generaluser.php) by S. Christian Collins, as it is.

**License:** its own, in \`${FONT}-LICENSE.txt\`: free to use, modify and pass on, in software too.
`,
);

// The scores and boss tracks.
const music = path.join(to, "stock-music");
fs.rmSync(path.join(music, "assets"), { recursive: true, force: true });
fs.mkdirSync(music, { recursive: true });
json(path.join(music, "package.json"), manifest("stock-music", "Stock music", [{ slug: "stock-soundfonts", version: "0.1.0" }]));
let counts = { scores: 0, bosses: 0, midi: 0 };
for (const [kind, own] of [["scores", "score.json"], ["bosses", "boss.json"]]) {
  const from = path.join(compositions, kind);
  for (const name of fs.readdirSync(from).sort()) {
    const dir = path.join(from, name);
    if (!fs.statSync(dir).isDirectory()) continue;
    if (!WORD.test(name)) throw new Error(`${kind}/${name} can't be an asset's id`);
    const about = JSON.parse(fs.readFileSync(path.join(dir, own), "utf8"));
    const out = path.join(music, "assets", kind);
    fs.mkdirSync(path.join(out, name), { recursive: true });
    const file = `${name}.${own}`;
    fs.copyFileSync(path.join(dir, own), path.join(out, file));
    json(path.join(out, `${name}.json`), { name: about.name, suits: about.suits ?? [], file });
    counts[kind]++;
    for (const mid of fs.readdirSync(dir).filter((f) => f.endsWith(".mid")).sort()) {
      const piece = mid.slice(0, -4);
      if (!WORD.test(piece)) throw new Error(`${kind}/${name}/${mid} can't be an asset's id`);
      fs.copyFileSync(path.join(dir, mid), path.join(out, name, mid));
      json(path.join(out, name, `${piece}.json`), { file: mid });
      counts.midi++;
    }
  }
}
fs.writeFileSync(
  path.join(music, "ATTRIBUTIONS.md"),
  `# Attributions

## Scores and boss tracks

**Where:** \`assets/scores/\` and \`assets/bosses/\`

**Source:** written for WanderDelve. They play through the orchestral soundfont, from stock-soundfonts.
`,
);
console.log(`${counts.scores} scores and ${counts.bosses} boss tracks, ${counts.midi} MIDI files, into ${music}; the orchestral font into ${fonts}`);
