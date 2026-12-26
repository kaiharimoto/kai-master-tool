#!/usr/bin/env python3
"""Compares what two apps made of the same duels of long ago: long-ago-compare.py <folder> <as> <as> [how many kinds to show].

Each duel is read a step at a time: whether the step was refused, the table after it, and its words for everyone, the first
player and the second. What differs is counted by its kind, with the first place of each, and an ending of 1 when anything did.
"""
import json
import pathlib
import re
import sys
from collections import Counter

folder, one, two = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
SAID = ["to everyone", "to the first player", "to the second"]


def leaves(v, at=""):
    if isinstance(v, dict):
        for k, x in v.items():
            yield from leaves(x, f"{at}.{k}" if not re.fullmatch(r"-?\d+", k) else f"{at}.#")
        if not v:
            yield at, "{}"
    elif isinstance(v, list):
        for x in v:
            yield from leaves(x, at + "[]")
    else:
        yield at, v


def apart(a, b):
    x, y = Counter(leaves(json.loads(a))), Counter(leaves(json.loads(b)))
    return sorted({k for k, _ in (x - y) + (y - x)})


kinds, first = Counter(), {}


def note(kind, where):
    kinds[kind] += 1
    first.setdefault(kind, where)


duels = steps = 0
for f in sorted(folder.glob("*.duel"), key=lambda p: int(p.stem)):
    n = f.stem
    duels += 1
    a, b = ((folder / f"{n}.{w}").read_text().split("\n") for w in (one, two))
    entries = json.loads(f.read_text())["entries"]
    if len(a) != len(b) or a[0].startswith("threw") or b[0].startswith("threw") or "unread" in (a[0], b[0]):
        note("one of them did not open it, or not as many steps", f"{n}: {a[0][:200]} | {b[0][:200]}")
        continue
    if a[0] != b[0]:
        note("written again: " + ", ".join(apart(a[0], b[0]) or ["the order of it"]), n)
    if a[1] != b[1]:
        note("the table it opens at", n)
    for i, (x, y) in enumerate(zip(a[2:], b[2:])):
        if x == y:
            steps += 1
            continue
        if x.startswith("combo"):
            note("the line kept as a combo", f"{n}: {x}\n    {y}")
            continue
        x, y = x.split("\t"), y.split("\t")
        kind = entries[i - 1]["action"]["t"] if i else "the deal"
        steps += 1
        if x[1] != y[1]:
            note(f"{kind}: {x[1] or 'made'} and {y[1] or 'made'}", f"{n} step {i}")
        if x[2] != y[2]:
            note(f"{kind}: the table, {', '.join(apart(x[2], y[2])) or 'the order of it'}", f"{n} step {i}")
        for who, p, q in zip(SAID, x[3:], y[3:]):
            if p != q:
                note(f"{kind}: the words {who}", f"{n} step {i}: {p} | {q}")
    p, q = ((folder / f"{n}.plays-{w}").read_text() for w in (one, two))
    if p != q:
        p, q = p.split("\n"), q.split("\n")
        k = next((k for k in range(min(len(p), len(q))) if p[k] != q[k]), 0)
        note("the combo played", f"{n} step {k + 1}: {p[k][:300]} | {q[k][:300]}")
print(f"{folder.name}: {duels} duels, {steps} steps, {one} against {two}: {sum(kinds.values())} differences")
shown = int(sys.argv[4]) if len(sys.argv) > 4 else None
for kind, many in kinds.most_common(shown):
    print(f"  {many} × {kind}\n      first in {first[kind]}")
if shown and len(kinds) > shown:
    print(f"  and {len(kinds) - shown} kinds more")
sys.exit(1 if kinds or not duels else 0)
