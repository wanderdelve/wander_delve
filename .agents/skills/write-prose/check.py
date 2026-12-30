"""Measures what NPCs say against the write-prose skill: each text out of bounds, then the totals.

  python3 -I check.py FOLDER [--zone ZONE]

FOLDER holds quest records (each with a `text`) or dialogue records (each with `lines`). With
--zone, only quests in that zone are measured, or dialogues spoken by someone placed in it. Exits 1
when any text is out of bounds.
"""
import glob
import json
import os
import re
import statistics as st
import sys

# Words in each kind of text, and its most characters.
SIZES = {"offer": (55, 95, 511), "summary": (8, 24, 300), "waiting": (3, 20, 200), "done": (15, 50, 400), "line": (6, 40, 300)}
JOIN = r"\b(because|since|though|although|if|when|while|until|unless|before|after|once|which|who|whose|where|so|but)\b"


def sentences(text):
    text = re.sub(r"<[^>]*>", " ", text)
    return [s.strip() for s in re.split(r"(?<=[.!?])\s+|\n+", text) if re.search(r"\w", s)]


def words(s):
    return len(re.findall(r"[\w']+", s))


def faults(kind, text):
    lo, hi, most = SIZES[kind]
    out = []
    n = words(text)
    if not lo <= n <= hi:
        out.append(f"{n} words, wants {lo}-{hi}")
    if len(text) > most:
        out.append(f"{len(text)} characters, wants {most} at most")
    if kind == "offer" and len([p for p in text.split("\n\n") if p.strip()]) < 2:
        out.append("one paragraph, wants 2-4")
    ss = sentences(text)
    ls = [words(s) for s in ss]
    run = 0
    for i, l in enumerate(ls):
        run = run + 1 if l <= 6 else 0
        if run == 3:
            out.append(f"three short sentences in a row: \"{' '.join(ss[i - 2:i + 1])}\"")
    short = sum(1 for l in ls if l <= 4)
    if kind in ("offer", "line") and len(ss) >= 3 and short / len(ss) > 0.25:
        out.append(f"{short} of {len(ss)} sentences are 4 words or fewer")
    if kind == "done" and len(ss) >= 3 and short / len(ss) > 0.4:
        out.append(f"{short} of {len(ss)} sentences are 4 words or fewer")
    if kind == "offer" and len(ls) >= 3:
        if max(ls) < 17:
            out.append(f"its longest sentence is {max(ls)} words, wants one of 18 or more")
        if min(ls) > 8:
            out.append(f"its shortest sentence is {min(ls)} words, wants one of 7 or fewer")
        if st.pstdev(ls) < 3:
            out.append(f"its sentences are all about the same length (spread {st.pstdev(ls):.1f}, wants 3 or more)")
    commas = sum(s.count(",") for s in ss)
    if len(ss) >= 3 and commas / len(ss) > 0.9:
        out.append(f"{commas} commas in {len(ss)} sentences, wants about one in two")
    for s in ss:
        if words(s) > 32:
            out.append(f"a sentence of {words(s)} words")
    return out


def inside(point, outline):
    """Whether X,Z `point` is inside polygon `outline`."""
    x, z = point
    found = False
    for (x1, z1), (x2, z2) in zip(outline, outline[1:] + outline[:1]):
        if (z1 > z) != (z2 > z) and x < x1 + (z - z1) * (x2 - x1) / (z2 - z1):
            found = not found
    return found


def spoken_in(folder, zone):
    """The dialogues spoken by someone placed in `zone`, on the package's Lands round `folder`."""
    package = os.path.dirname(os.path.dirname(os.path.abspath(folder)))
    said = set()
    for land in glob.glob(os.path.join(package, "lands", "*", "records")):
        outline = os.path.join(land, "zones", f"{zone}.json")
        if not os.path.exists(outline):
            continue
        points = json.load(open(outline))["points"]
        for f in glob.glob(os.path.join(land, "spawns", "*.json")):
            spawn = json.load(open(f))
            at = spawn.get("at") or []
            if spawn.get("dialogue") and len(at) == 3 and inside((at[0], at[2]), points):
                said.add(spawn["dialogue"])
    return said


def texts(folder, zone):
    spoken = None
    for f in sorted(glob.glob(os.path.join(folder, "*.json"))):
        r = json.load(open(f))
        if "text" in r:
            if zone and r.get("zone") != zone:
                continue
            for k in ("offer", "summary", "waiting", "done"):
                if r["text"].get(k):
                    yield f"{r.get('id', os.path.basename(f))} {k}", k, r["text"][k]
        elif "lines" in r:
            if zone:
                spoken = spoken_in(folder, zone) if spoken is None else spoken
                if r.get("id", os.path.basename(f)[:-5]) not in spoken:
                    continue
            for key, line in r["lines"].items():
                if line.get("text"):
                    yield f"{r.get('id', os.path.basename(f))} {key}", "line", line["text"]


def main():
    args = sys.argv[1:]
    zone = args[args.index("--zone") + 1] if "--zone" in args else None
    folder = args[0]
    bad, every = 0, {}
    for name, kind, text in texts(folder, zone):
        every.setdefault(kind, []).append(text)
        f = faults(kind, text)
        if f:
            bad += 1
            print(f"{name}: " + "; ".join(f))
    print()
    for kind, ts in every.items():
        ss = [s for t in ts for s in sentences(t)]
        ls = [words(s) for s in ss]
        if not ls:
            continue
        joined = sum(1 for s in ss if re.search(JOIN, s, re.I))
        print(f"{kind}: {len(ts)} texts, median {st.median(words(t) for t in ts)} words; sentences median {st.median(ls)} words "
              f"(spread {st.pstdev(ls):.1f}), {100 * sum(1 for l in ls if l <= 4) / len(ls):.0f}% of 4 words or fewer, "
              f"{sum(s.count(',') for s in ss) / len(ss):.2f} commas each, {100 * joined / len(ss):.0f}% with a joining word")
    print("\ntargets: offers' sentences median 11-12 words, spread about 6.5, under 13% of 4 words or fewer, "
          "about 0.55 commas each, a fifth with a joining word; hand-ins' median 8-9, a quarter short")
    print(f"\n{bad} texts out of bounds")
    sys.exit(1 if bad else 0)


main()
