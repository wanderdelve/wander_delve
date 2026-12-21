#!/usr/bin/env python3
"""Holds the native simulator (wanderdelve-sim) to the Go server's (cmd/sim).

For every stock class, specialization and rotation, at each level asked for, it runs both sims
with the same setup, fight lengths and seeds, and compares their mean damage a second. Rotations
for cleave fight a pack of 2 and those for aoe a pack of 5; the rest fight one mob. The two roll
the same dice, so most agree exactly; the tolerance is for what floating point still parts.

    DELVE_GO_REPO=~/src/nev/delve scripts/sim-compare.py [--levels 10,30,60] [--runs 4x60s]
        [--tolerance 0.02] [--class knight] [--details]

Go's sim lives in the old repo, nevinera/delve: DELVE_GO_REPO is its checkout. Without it, this
says so and skips.

It builds Go's sim with fused multiply-adds off (they round differently from Rust's separate ones
on arm64) and wanderdelve-sim in release. It exits 1 if any case is off by more than the tolerance.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
STOCK = os.path.join(ROOT, "stock", "stock-gameplay", "records", "classes")
ROTATIONS = os.path.join(ROOT, "data", "stock-gameplay", "rotations")
PACKS = {"cleave": 2, "aoe": 5}
# Classes the native engine can't play yet, and why: they're reported, but don't fail the check.
KNOWN = {}


def build(out, go_repo):
    go = os.path.join(out, "gosim")
    subprocess.run(
        ["go", "build", "-gcflags=all=-d=fmahash=n", "-o", go, "./cmd/sim"],
        cwd=os.path.join(go_repo, "game-server"),
        check=True,
        stderr=subprocess.DEVNULL,
    )
    subprocess.run(
        ["cargo", "build", "--release", "-q", "-p", "wanderdelve-combat", "--bin", "wanderdelve-sim"],
        cwd=ROOT,
        check=True,
    )
    return go, os.path.join(ROOT, "target", "release", "wanderdelve-sim")


def run(binary, config, rotations, level, pack, runs):
    args = [binary, "--json", "--runs", runs, "--level", str(level), "--rotations", rotations]
    if pack > 1:
        args += ["--pack", str(pack)]
    out = subprocess.run(args + [config], capture_output=True, text=True)
    if out.returncode != 0:
        return {"error": (out.stdout + out.stderr).strip()}
    return {r["strategy"]: r for r in json.loads(out.stdout)["results"]}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--levels", default="10,30,60")
    p.add_argument("--runs", default="4x60s")
    p.add_argument("--tolerance", type=float, default=0.02, help="the largest share apart, 0.02 for 2%%")
    p.add_argument("--class", dest="only", default="", help="only this stock class")
    p.add_argument("--details", action="store_true", help="each case's numbers, not just those off")
    a = p.parse_args()

    go_repo = os.environ.get("DELVE_GO_REPO")
    if not go_repo:
        print("skipped: set DELVE_GO_REPO to a checkout of nevinera/delve to build Go's sim from")
        return 0
    tmp = tempfile.mkdtemp(prefix="sim-compare-")
    go, rust = build(tmp, go_repo)
    jobs = []
    for name in sorted(os.listdir(STOCK)):
        if not name.endswith(".json") or (a.only and name != a.only + ".json"):
            continue
        cls = name[:-5]
        rotations = os.path.join(ROTATIONS, name)
        with open(rotations) as f:
            file = json.load(f)
        specs = {}
        for r in file["rotations"]:
            specs.setdefault(r.get("spec", ""), {})[r["name"]] = PACKS.get(r.get("for", ""), 1)
        for spec, packs in specs.items():
            config = os.path.join(tmp, f"{cls}-{spec}.json")
            with open(config, "w") as f:
                json.dump({"class": os.path.join(STOCK, name), "specialization": spec, "strategies": []}, f)
            for level in [int(n) for n in a.levels.split(",")]:
                for pack in sorted(set(packs.values())):
                    names = [n for n, k in packs.items() if k == pack]
                    jobs.append((cls, spec, level, pack, names, config, rotations))

    def one(job):
        cls, spec, level, pack, names, config, rotations = job
        g = run(go, config, rotations, level, pack, a.runs)
        r = run(rust, config, rotations, level, pack, a.runs)
        return job, g, r

    rows, off, failed = [], [], []
    with ThreadPoolExecutor(max_workers=max(1, (os.cpu_count() or 2) // 2)) as pool:
        for (cls, spec, level, pack, names, _, _), g, r in pool.map(one, jobs):
            if "error" in g or "error" in r:
                failed.append(f"{cls}/{spec} at {level}: go {g.get('error', 'ok')}; rust {r.get('error', 'ok')}")
                continue
            for n in names:
                key = "rotation " + n
                gd, rd = g[key]["meanDPS"], r[key]["meanDPS"]
                apart = abs(rd - gd) / gd if gd else (0.0 if rd == 0 else 1.0)
                row = (cls, spec, n, level, pack, gd, rd, apart)
                rows.append(row)
                if apart > a.tolerance and cls not in KNOWN:
                    off.append((row, g[key], r[key]))

    exact = sum(1 for row in rows if row[7] == 0)
    checked = [row for row in rows if row[0] not in KNOWN]
    worst = max(checked, key=lambda row: row[7]) if checked else None
    if a.details:
        for cls, spec, n, level, pack, gd, rd, apart in rows:
            print(f"{cls:7} {spec:11} {n:26} L{level:<3} pack {pack}  go {gd:10.2f}  rust {rd:10.2f}  {100 * apart:7.3f}%")
    print(f"{len(rows)} cases, {exact} exact, {len(off)} beyond {100 * a.tolerance:g}%")
    if worst:
        cls, spec, n, level, pack, gd, rd, apart = worst
        print(f"worst: {cls}/{spec}/{n} at level {level}, pack {pack}: go {gd:.2f}, rust {rd:.2f}, {100 * apart:.3f}% apart")
    for (cls, spec, n, level, pack, gd, rd, apart), gr, rr in off:
        print(f"OFF {cls}/{spec}/{n} at level {level}, pack {pack}: go {gd:.2f}, rust {rd:.2f} ({100 * apart:.1f}%)")
        if a.details:
            for k in sorted(set(gr["damageShares"]) | set(rr["damageShares"])):
                print(f"    {k:20} go {gr['damageShares'].get(k, 0):.3f}  rust {rr['damageShares'].get(k, 0):.3f}")
    for cls, why in KNOWN.items():
        known = [row for row in rows if row[0] == cls and row[7] > a.tolerance]
        if known:
            print(f"known: {len(known)} {cls} cases beyond {100 * a.tolerance:g}%, as {why}")
    for f in failed:
        print("FAILED " + f)
    return 1 if off or failed else 0


if __name__ == "__main__":
    sys.exit(main())
